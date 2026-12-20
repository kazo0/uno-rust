//! Emit the folded member walk. A named child is activated into the component field
//! and then populated in document order, so field and namescope share one instance.
use super::{
    ident,
    value::{self, Literal},
};
use crate::CompileError;
use std::collections::BTreeSet;
use uno_meta::{
    dynamic_metadata::DYNAMIC_BASE,
    metadata_api::{self, PropertyIndex, TypeIndex},
    tables::*,
};
use uno_xaml::{
    DirectiveKind, SchemaContext,
    object_writer::{ObjectNode, ValueNode},
    type_registry,
};

pub fn check_directives(node: &ObjectNode, schema: &SchemaContext) -> Result<(), CompileError> {
    use DirectiveKind::*;
    for (kind, text, pos) in &node.directives {
        match kind {
            Class | Name | Uid | Key => {}
            FieldModifier if matches!(text.as_str(), "private" | "public") => {}
            FieldModifier => {
                return Err(schema.error(*pos, "expected public or private x:FieldModifier"));
            }
            Shared | Type | Null | Load | DeferLoadStrategy | Phase => {
                return Err(schema.error(
                    *pos,
                    format!("x:{kind:?} is not supported by the compiler yet"),
                ));
            }
        }
    }
    for m in &node.members {
        for v in &m.values {
            if let ValueNode::Object(child) = v {
                check_directives(child, schema)?;
            }
        }
    }
    Ok(())
}

#[derive(Default)]
pub struct Graph {
    pub fields: String,
    pub init: String,
    pub body: String,
    names: BTreeSet<String>,
    next: usize,
}

fn property(prop: PropertyIndex) -> Option<String> {
    if prop.0 < DYNAMIC_BASE {
        return Some(format!("PropertyIndex({})", prop.0));
    }
    let owner = metadata_api::type_info(metadata_api::declaring_type(prop)?)?;
    let info = metadata_api::property_info(prop)?;
    Some(format!(
        "helpers::property({:?}, {:?})",
        owner.name(),
        info.name()
    ))
}

impl Graph {
    fn line(&mut self, code: String) {
        self.body.push_str(&format!("        {code};\n"));
    }

    fn child(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
    ) -> Result<Literal, CompileError> {
        if let Some(lit) = value::element(node).map_err(|m| schema.error(node.pos, m))? {
            return Ok(lit);
        }
        let ty = node
            .ty
            .ok_or_else(|| schema.error(node.pos, "unknown type"))?;
        self.next += 1;
        let var = format!("obj{}", self.next);
        let activation = if ty.0 < DYNAMIC_BASE {
            if uno_element::find_vtable(ty).is_none() {
                return Err(schema.error(
                    node.pos,
                    format!("cannot create '{}': type is not activatable", node.name),
                ));
            }
            format!("helpers::activate(TypeIndex({}))", ty.0)
        } else {
            let info = metadata_api::type_info(ty)
                .ok_or_else(|| schema.error(node.pos, "unknown component"))?;
            format!("helpers::activate(helpers::type_named({:?}))", info.name())
        };
        let expr = if let Some(name) = node.directive(DirectiveKind::Name) {
            let field = ident::snake(name)
                .filter(|s| s != "page")
                .ok_or_else(|| schema.error(node.pos, format!("invalid field name '{name}'")))?;
            let visibility = if node.directive(DirectiveKind::FieldModifier) == Some("private") {
                ""
            } else {
                "pub "
            };
            self.fields.push_str(&format!(
                "    {visibility}{field}: Strong<DependencyObject>,\n"
            ));
            self.init
                .push_str(&format!("        {field}: {activation},\n"));
            format!("self.{field}.clone()")
        } else {
            activation
        };
        self.line(format!("let {var} = {expr}"));
        self.populate(node, schema, &var)?;
        Ok(Literal::object(var))
    }

    pub fn populate(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
        var: &str,
    ) -> Result<(), CompileError> {
        let ty = node
            .ty
            .ok_or_else(|| schema.error(node.pos, "unknown type"))?;
        let explicit = node.directive(DirectiveKind::Name);
        let plain = node.attribute("Name").filter(|s| {
            !s.is_empty() && metadata_api::is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), ty)
        });
        if let Some(name) = explicit.or(plain) {
            let field = ident::snake(name)
                .ok_or_else(|| schema.error(node.pos, format!("invalid name '{name}'")))?;
            if !self.names.insert(field.clone()) {
                return Err(schema.error(node.pos, format!("duplicate name '{name}'")));
            }
            if explicit.is_some() {
                // A root named by the document must not create a strong self-cycle.
                if var == "page" {
                    if field == "page" {
                        return Err(schema.error(node.pos, "reserved field name 'page'"));
                    }
                    let vis = if node.directive(DirectiveKind::FieldModifier) == Some("private") {
                        ""
                    } else {
                        "pub "
                    };
                    self.fields
                        .push_str(&format!("    {vis}{field}: Weak<DependencyObject>,\n"));
                    self.init
                        .push_str(&format!("        {field}: page.downgrade(),\n"));
                }
                self.line(format!("helpers::register_name(&page, {name:?}, &{var})"));
            }
        }
        for member in &node.members {
            let Some(prop) = member.prop else {
                if member.implicit && type_registry::is_collection_type(ty) {
                    for v in &member.values {
                        let item = match v {
                            ValueNode::Object(child) => self.child(child, schema)?.expression(),
                            ValueNode::Text(t, _) | ValueNode::Attribute(t, _) => {
                                format!("uno_props::Value::Str({t:?}.into())")
                            }
                        };
                        self.line(format!("helpers::append(&{var}, {item})"));
                    }
                    continue;
                }
                let message = if member.implicit {
                    format!("'{}' does not take content", node.name)
                } else {
                    format!("unknown member '{}' on '{}'", member.name, node.name)
                };
                return Err(schema.error(member.pos, message));
            };
            let p = property(prop).ok_or_else(|| schema.error(member.pos, "unknown property"))?;
            let args = format!("&{var}, {p}");
            let target = metadata_api::property_info(prop).map_or(0, |info| info.value_type());
            // The collection itself can be supplied as a single property element.
            let whole = match member.values.as_slice() {
                [ValueNode::Object(child)] if target != 0 => child
                    .ty
                    .is_some_and(|ty| metadata_api::is_assignable_from(TypeIndex(target), ty)),
                _ => false,
            };
            let collection = member.collection && !whole;
            if prop.0 == PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS {
                let mut groups = Vec::new();
                for v in &member.values {
                    let ValueNode::Object(group) = v else {
                        return Err(schema.error(member.pos, "expected a visual state group"));
                    };
                    groups.push(
                        self.child(group, schema)?.into_object().ok_or_else(|| {
                            schema.error(group.pos, "expected a visual state group")
                        })?,
                    );
                }
                self.line(format!("uno_element::VisualStateManager::set_visual_state_groups(&{var}, &[{}]).expect(\"compiled groups\")",groups.join(", ")));
                continue;
            }
            if !collection && member.values.len() > 1 {
                return Err(schema.error(
                    member.pos,
                    format!("'{}' is set more than once", member.name),
                ));
            }
            for v in &member.values {
                let lit = match v {
                    ValueNode::Object(child) => self.child(child, schema)?,
                    ValueNode::Attribute(text, pos) | ValueNode::Text(text, pos) => {
                        let text = if matches!(v, ValueNode::Attribute(..)) {
                            if text.trim_start().starts_with('{') && !text.starts_with("{}") {
                                return Err(schema.error(
                                    *pos,
                                    "markup extension not supported by the compiler yet",
                                ));
                            }
                            text.strip_prefix("{}").unwrap_or(text)
                        } else {
                            text
                        };
                        if target == TYPE_INLINECOLLECTION {
                            Literal::object(format!("helpers::run({text:?})"))
                        } else if matches!(
                            prop.0,
                            PROP_HYPERLINK_NAVIGATEURI | PROP_HYPERLINKBUTTON_NAVIGATEURI
                        ) {
                            let uri = type_registry::convert_uri(text)
                                .map_err(|m| schema.error(*pos, format!("{}: {m}", member.name)))?
                                .to_string();
                            let owner = if prop.0 == PROP_HYPERLINK_NAVIGATEURI {
                                "text_editing::Hyperlink"
                            } else {
                                "buttons::HyperlinkButton"
                            };
                            self.line(format!("uno_element::{owner}::set_navigate_uri(&{var}, Some(uno_types::Uri::parse({uri:?}).expect(\"compiled URI\")))"));
                            continue;
                        } else if matches!(
                            prop.0,
                            PROP_BITMAPIMAGE_URISOURCE
                                | PROP_BITMAPICON_URISOURCE
                                | PROP_BITMAPICONSOURCE_URISOURCE
                        ) {
                            let owner = match prop.0 {
                                PROP_BITMAPIMAGE_URISOURCE => "uno_imaging::BitmapImage",
                                PROP_BITMAPICON_URISOURCE => "uno_element::BitmapIcon",
                                _ => "uno_element::BitmapIconSource",
                            };
                            self.line(format!(
                                "{owner}::set_uri_source_from_string(&{var}, Some({text:?}))"
                            ));
                            continue;
                        } else {
                            value::attribute(prop, text).map_err(|m| schema.error(*pos, m))?
                        }
                    }
                };
                if prop.0 == PROP_STORYBOARD_CHILDREN {
                    let child = lit
                        .into_object()
                        .ok_or_else(|| schema.error(member.pos, "expected a timeline"))?;
                    self.line(format!("uno_anim::storyboard::Storyboard::add_child(&{var}, &{child}).expect(\"compiled timeline\")"));
                } else if matches!(
                    target,
                    TYPE_DOUBLEKEYFRAMECOLLECTION
                        | TYPE_COLORKEYFRAMECOLLECTION
                        | TYPE_POINTKEYFRAMECOLLECTION
                        | TYPE_OBJECTKEYFRAMECOLLECTION
                ) && collection
                {
                    let child = lit
                        .into_object()
                        .ok_or_else(|| schema.error(member.pos, "expected a key frame"))?;
                    self.line(format!("uno_anim::key_frame_collection::add(&helpers::collection(&{var}, {p}), &{child}).expect(\"compiled frame\")"));
                } else if collection {
                    self.line(format!("helpers::add_item({args}, {})", lit.expression()));
                } else {
                    self.line(format!("helpers::{}", lit.set(&args)));
                }
            }
        }
        if explicit.is_none()
            && let Some(name) = plain
        {
            self.line(format!("helpers::register_name(&page, {name:?}, &{var})"));
        }
        if let Some(uid) = node.directive(DirectiveKind::Uid) {
            self.line(format!("helpers::apply_uid(&{var}, {uid:?})"));
        }
        Ok(())
    }
}

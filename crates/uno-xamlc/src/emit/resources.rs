//! Resource frames mirror the loader's member order. Dictionary entries capture
//! only weak outer frames and recover their owner from LazyContext at lookup time.
use super::object::{Context, Graph, property};
use crate::CompileError;
use std::collections::BTreeSet;
use uno_meta::{
    dynamic_metadata::DYNAMIC_BASE,
    metadata_api::{self, PropertyIndex, TypeIndex},
    tables::*,
};
use uno_xaml::{
    DirectiveKind, SchemaContext, SourcePos,
    markup_extensions::{MarkupArgument, MarkupExtensionValue, parse_markup_extension},
    object_writer::{MemberNode, ObjectNode, ValueNode},
    type_registry,
};

pub(super) fn first(member: &MemberNode) -> bool {
    member.prop.is_some_and(|p| {
        matches!(
            p.0,
            PROP_STYLE_TARGETTYPE | PROP_SETTER_PROPERTY | PROP_SETTER_TARGET
        ) || metadata_api::property_info(p)
            .is_some_and(|i| i.value_type() == TYPE_RESOURCEDICTIONARY)
    })
}

pub(super) fn type_name(
    text: &str,
    schema: &SchemaContext,
    pos: SourcePos,
) -> Result<TypeIndex, CompileError> {
    let ext = parse_markup_extension(text, pos).map_err(|e| schema.error(pos, e.to_string()))?;
    let name = match &ext {
        Some(e) if e.local_name() == "Type" => argument(e, "TypeName", schema)?,
        _ => text,
    };
    schema
        .resolve_type_name(name)
        .ok_or_else(|| schema.error(pos, format!("unknown type '{name}'")))
}

pub(super) fn type_expr(ty: TypeIndex) -> String {
    if ty.0 < DYNAMIC_BASE {
        format!("TypeIndex({})", ty.0)
    } else {
        format!(
            "helpers::type_named({:?})",
            metadata_api::type_info(ty).expect("resolved type").name()
        )
    }
}

fn argument<'a>(
    e: &'a MarkupExtensionValue,
    key: &str,
    schema: &SchemaContext,
) -> Result<&'a str, CompileError> {
    match e.argument(key, 0) {
        Some(MarkupArgument::Text(s)) if !s.is_empty() => Ok(s),
        _ => Err(schema.error(e.pos, format!("{} needs a {key}", e.name))),
    }
}

impl Graph<'_> {
    pub(super) fn function(
        &mut self,
        name: &str,
        parameter: &str,
        result: &str,
        body: &str,
        value: &str,
    ) {
        self.body
            .push_str(&format!("        fn {name}({parameter}) -> {result} {{\n"));
        for line in body.lines() {
            self.body.push_str(&format!("    {line}\n"));
        }
        self.body
            .push_str(&format!("            {value}\n        }}\n"));
    }

    fn resolve(&self, schema: &SchemaContext, name: &str) -> Option<PropertyIndex> {
        let name = name.trim().trim_start_matches('(').trim_end_matches(')');
        match name.rsplit_once('.') {
            Some((owner, prop)) => {
                type_registry::resolve_property(schema.resolve_type_name(owner)?, prop)
            }
            None => type_registry::resolve_property(self.target?, name),
        }
    }

    pub(super) fn style_member(
        &mut self,
        member: &MemberNode,
        schema: &SchemaContext,
        var: &str,
    ) -> Result<Option<PropertyIndex>, CompileError> {
        let [ValueNode::Text(text, _) | ValueNode::Attribute(text, _)] = member.values.as_slice()
        else {
            return Err(schema.error(member.pos, "expected a single text value"));
        };
        match member.prop.map(|p| p.0) {
            Some(PROP_STYLE_TARGETTYPE) => {
                let ty = type_name(text, schema, member.pos)?;
                self.target = Some(ty);
                self.line(format!("uno_styling::Style::set_target_type(&{var}, Some({})).expect(\"style target\")",type_expr(ty)));
            }
            Some(PROP_SETTER_PROPERTY) => {
                let prop = self.resolve(schema, text).ok_or_else(|| {
                    schema.error(member.pos, format!("Setter.Property: unknown property '{text}'"))
                })?;
                self.line(format!("uno_styling::Setter::set_property(&{var}, Some({})).expect(\"setter property\")",property(prop).expect("resolved property")));
                return Ok(Some(prop));
            }
            _ => self.line(format!("uno_styling::Setter::set_target(&{var}, Some(uno_props::Value::Str({text:?}.into()))).expect(\"setter target\")")),
        }
        Ok(None)
    }

    pub(super) fn assign(&mut self, var: &str, prop: PropertyIndex, args: &str, value: &str) {
        if prop.0 == PROP_SETTER_VALUE {
            self.line(format!(
                "uno_styling::Setter::set_value(&{var}, {value}).expect(\"setter value\")"
            ));
        } else {
            self.line(format!("helpers::resources::assign({args}, {value})"));
        }
    }

    pub(super) fn scope_expr(&self) -> String {
        self.scope.clone().unwrap_or_else(|| match self.context {
            Context::Template => "ctx.resource_scope()".into(),
            Context::Entry => "_scope".into(),
            Context::Page => "&uno_styling::ResourceScope::empty()".into(),
        })
    }

    pub(super) fn extension(
        &mut self,
        ext: &MarkupExtensionValue,
        schema: &SchemaContext,
        var: &str,
        prop: PropertyIndex,
        args: &str,
    ) -> Result<(), CompileError> {
        let template = self.context == Context::Template;
        match ext.name.as_str() {
            "TemplateBinding" => {
                let name = argument(ext, "Property", schema)?;
                let source = if template && self.target.is_none() && !name.contains('.') {
                    format!(
                        "uno_meta::metadata_api::property_by_name(ctx.templated_parent().expect(\"templated parent\").type_index(), {name:?}).expect(\"template source\")"
                    )
                } else {
                    self.resolve(schema, name)
                        .and_then(property)
                        .ok_or_else(|| {
                            schema.error(
                                ext.pos,
                                format!("TemplateBinding: unknown property '{name}'"),
                            )
                        })?
                };
                if prop.0 == PROP_SETTER_VALUE {
                    self.assign(var,prop,args,&format!("uno_props::Value::Object(uno_element::TemplateBinding::create({source}))"));
                } else if template {
                    self.line(format!("ctx.template_bind({args}, {source})"));
                } else {
                    return Err(schema.error(ext.pos, "TemplateBinding outside a template"));
                }
            }
            "StaticResource" | "ThemeResource" => {
                let key = argument(ext, "ResourceKey", schema)?;
                let in_definition = template && self.scope.is_none();
                let scope = self.scope_expr();
                if ext.name == "StaticResource" {
                    let lookup = if in_definition {
                        format!(
                            "ctx.lookup_resource(&{var}, &uno_styling::ResourceKey::string({key:?}))"
                        )
                    } else {
                        format!("helpers::resources::lookup(&{var}, {key:?}, {scope})")
                    };
                    self.assign(
                        var,
                        prop,
                        args,
                        &format!("{lookup}.expect(\"static resource\")"),
                    );
                } else if prop.0 == PROP_SETTER_VALUE {
                    // Setters install this live reference at style or animation precedence.
                    self.assign(
                        var,
                        prop,
                        args,
                        &format!("uno_styling::theme_resource_value({key:?})"),
                    );
                } else if in_definition {
                    self.template_theme(args, key);
                } else {
                    self.line(format!("assert!(uno_styling::set_theme_resource_with_scope({args}, {key:?}, uno_props::BaseSource::Local, Some({scope})), \"theme resource\")"));
                }
            }
            "x:Bind" if template => {
                return Err(schema.error(ext.pos, "x:Bind is not supported in a ControlTemplate"));
            }
            _ => {
                return Err(schema.error(
                    ext.pos,
                    "markup extension not supported by the compiler yet",
                ));
            }
        }
        Ok(())
    }

    pub(super) fn resources(
        &mut self,
        member: &MemberNode,
        schema: &SchemaContext,
        args: &str,
    ) -> Result<(), CompileError> {
        let dict = self.variable();
        self.line(format!(
            "let {dict} = uno_styling::ResourceDictionary::create()"
        ));
        let mut keys = BTreeSet::new();
        for value in &member.values {
            let ValueNode::Object(entry) = value else {
                return Err(
                    schema.error(member.pos, "a resource dictionary takes elements, not text")
                );
            };
            self.entry(&dict, entry, schema, &mut keys)?;
        }
        self.line(format!("helpers::set_object({args}, {dict}.clone())"));
        self.line(format!(
            "let _{dict}_scope = helpers::resources::nested(&{dict}, {})",
            self.scope_expr()
        ));
        self.scope = Some(format!("&_{dict}_scope"));
        Ok(())
    }

    fn entry(
        &mut self,
        dict: &str,
        node: &ObjectNode,
        schema: &SchemaContext,
        keys: &mut BTreeSet<String>,
    ) -> Result<(), CompileError> {
        let key = node
            .directive(DirectiveKind::Key)
            .ok_or_else(|| schema.error(node.pos, "expected a resource key"))?;
        if !keys.insert(key.into()) {
            return Err(schema.error(node.pos, format!("duplicate resource key '{key}'")));
        }
        let mut entry = Graph::new(self.file);
        entry.context = Context::Entry;
        let value = entry.child(node, schema)?.expression();
        let name = format!("{}_entry", self.variable());
        self.function(
            &name,
            "_scope: &uno_styling::ResourceScope",
            "uno_props::Value",
            &entry.body,
            &value,
        );
        self.line(format!("uno_styling::ResourceDictionary::insert_lazy_with_context(&{dict}, uno_styling::ResourceKey::string({key:?}), helpers::resources::build, helpers::resources::entry({}, {name}))",self.scope_expr()));
        Ok(())
    }
}

// Shared generated code keeps the lazy-entry context and lookup policy out of each recipe.
pub(super) const HELPERS: &str = r#"
pub mod resources {
    use super::*;
    use uno_base::Weak;
    use uno_styling::{LazyContext, ResourceKey, ResourceScope, framework_theming};

    pub fn assign(obj: &DependencyObject, prop: PropertyIndex, value: Value) {
        super::set(obj, prop, value);
    }

    pub fn lookup(obj: &DependencyObject, key: &str, scope: &ResourceScope) -> Option<Value> {
        let theme = match uno_props::effective_theme(obj) {
            uno_props::Theme::None => framework_theming::effective_base_theme(),
            theme => theme,
        };
        uno_styling::lookup_with_scope(obj, Some(scope), &ResourceKey::string(key), theme, framework_theming::high_contrast())
    }

    pub fn nested(dict: &Strong<DependencyObject>, outer: &ResourceScope) -> ResourceScope {
        ResourceScope::from_dictionaries(std::iter::once(dict.clone()).chain(outer.dictionaries().iter().cloned()).collect())
    }

    struct Entry {
        outer: Vec<Weak<DependencyObject>>,
        create: fn(&ResourceScope) -> Value,
        active: std::cell::Cell<bool>,
    }

    pub fn entry(scope: &ResourceScope, create: fn(&ResourceScope) -> Value) -> std::rc::Rc<dyn std::any::Any> {
        std::rc::Rc::new(Entry {
            outer: scope.dictionaries().iter().map(Strong::downgrade).collect(),
            create,
            active: std::cell::Cell::new(false),
        })
    }

    pub fn build(ctx: &LazyContext) -> Value {
        let entry = ctx.ctx().and_then(|c| c.downcast_ref::<Entry>()).expect("compiled entry");
        if entry.active.replace(true) {
            return Value::Null;
        }
        let scope = ResourceScope::from_dictionaries(std::iter::once(ctx.dictionary().clone())
            .chain(entry.outer.iter().filter_map(Weak::upgrade)).collect());
        let value = (entry.create)(&scope);
        entry.active.set(false);
        value
    }
}
"#;

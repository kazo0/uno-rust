//! Templates are local functions with fresh names and a captured definition scope.
//! Event recipes carry a weak reference to the component that declared the template.
use super::object::{Context, Graph};
use super::resources::type_name;
use crate::CompileError;
use uno_meta::tables::{TYPE_CONTROLTEMPLATE, TYPE_DATATEMPLATE};
use uno_xaml::{
    DirectiveKind, SchemaContext,
    object_writer::{ObjectNode, ValueNode},
};

impl Graph<'_> {
    pub(super) fn recipe_name(&mut self, name: &str, var: &str) {
        if self.context == Context::Template {
            self.line(format!("if let Some(p) = uno_meta::metadata_api::property_by_name({var}.type_index(), \"Name\") {{ let _ = {var}.set_value_internal(p, uno_props::Value::Str({name:?}.into())); }}"));
            self.line(format!(
                "ctx.register_name({name:?}, &{var}).expect(\"template name\")"
            ));
        } else if self.replay {
            self.line(format!("_recipe.register({name:?}, &{var})"));
        } else {
            self.line(format!("helpers::register_name(&{var}, {name:?}, &{var})"));
        }
    }

    pub(super) fn visual_states(&mut self, var: &str, groups: &[String]) {
        if self.context == Context::Template {
            let collection = self.variable();
            self.line(format!(
                "let {collection} = uno_element::DependencyObjectCollection::create()"
            ));
            for group in groups {
                self.line(format!(
                    "helpers::append(&{collection}, uno_props::Value::Object({group}))"
                ));
            }
            self.line(format!("ctx.set_visual_state_groups(&{var}, uno_props::Value::Object({collection})).expect(\"compiled groups\")"));
        } else {
            self.line(format!("uno_element::VisualStateManager::set_visual_state_groups(&{var}, &[{}]).expect(\"compiled groups\")",groups.join(", ")));
        }
    }

    pub(super) fn template_theme(&mut self, args: &str, key: &str) {
        self.line(format!("assert!(ctx.set_theme_resource({args}, {key:?}, uno_props::BaseSource::Local), \"template resource\")"));
    }

    pub(super) fn template(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
        var: &str,
    ) -> Result<(), CompileError> {
        let ty = node.ty.expect("resolved template").0;
        let mut content = None;
        for member in &node.members {
            if !member.implicit {
                if matches!(
                    member.name.as_str(),
                    "TargetType" | "DataType" | "x:DataType"
                ) {
                    continue;
                }
                return Err(schema.error(
                    member.pos,
                    format!("unknown member '{}' on '{}'", member.name, node.name),
                ));
            }
            for value in &member.values {
                match value {
                    ValueNode::Object(child) if content.is_none() => content = Some(child),
                    _ => {
                        return Err(schema.error(
                            member.pos,
                            format!("'{}' takes a single root element", node.name),
                        ));
                    }
                }
            }
        }
        let item_type = if ty == TYPE_DATATEMPLATE {
            crate::bind::phase::item_type(node, schema)?
        } else {
            None
        };
        let target = node
            .attribute("TargetType")
            .map(|s| type_name(s, schema, node.pos))
            .transpose()?;
        let target_expr = target
            .map(|t| format!("Some({})", super::resources::type_expr(t)))
            .unwrap_or_else(|| "None".into());
        let scope = format!("uno_styling::ResourceScope::clone({})", self.scope_expr());
        if let Some(content) = content {
            uno_xaml::front_end::validate(content, schema)?;
            let mut recipe = Graph::new(self.file);
            recipe.component = self.component;
            recipe.setters = self.setters;
            recipe.context = Context::Template;
            recipe.item_type = item_type;
            recipe.target = target;
            let root = recipe
                .child(content, schema)?
                .into_object()
                .ok_or_else(|| schema.error(content.pos, "a template root must be an object"))?;
            if let Some(ty) = item_type {
                crate::bind::phase::emit(
                    &mut recipe,
                    schema,
                    ty,
                    &super::resources::type_expr(ty),
                    &root,
                )?;
            }
            let name = format!("{var}_template");
            let param = if recipe.body.contains("ctx.") {
                "ctx"
            } else {
                "_ctx"
            };
            self.function(
                &name,
                &format!("{param}: &mut uno_element::TemplateContext"),
                "Strong<DependencyObject>",
                &recipe.body,
                &root,
            );
            let factory = if recipe.needs_handlers {
                format!(
                    "uno_element::TemplateFactory::with_context({name}, {})",
                    self.handlers()
                )
            } else {
                format!("uno_element::TemplateFactory::new({name})")
            };
            match ty {
                TYPE_CONTROLTEMPLATE => self.line(format!("let {var} = uno_element::ControlTemplate::create_with_scope({target_expr}, {factory}, {scope})")),
                TYPE_DATATEMPLATE => self.line(format!("let {var} = uno_element::DataTemplate::create_with_scope({factory}, {scope})")),
                _ => {
                    self.line(format!("let {var} = uno_element::ItemsPanelTemplate::create({factory})"));
                    self.line(format!("uno_element::FrameworkTemplate::set_resource_scope(&{var}, {scope})"));
                }
            }
        } else {
            self.line(format!("let {var} = helpers::activate(TypeIndex({ty}))"));
            if ty == TYPE_CONTROLTEMPLATE {
                self.line(format!(
                    "uno_element::ControlTemplate::set_target_type(&{var}, {target_expr})"
                ));
            }
            self.line(format!(
                "uno_element::FrameworkTemplate::set_resource_scope(&{var}, {scope})"
            ));
        }
        self.line(format!("uno_element::FrameworkTemplate::set_origin(&{var}, Some(uno_props::diagnostics::XamlPosition {{ file: {:?}.into(), line: {}, column: {} }}))",self.file,node.pos.line,node.pos.column));
        if let Some(name) = node.directive(DirectiveKind::Name) {
            if self.context == Context::Page {
                self.line(format!("helpers::register_name(&page, {name:?}, &{var})"));
            } else {
                self.recipe_name(name, var);
            }
        }
        Ok(())
    }
}

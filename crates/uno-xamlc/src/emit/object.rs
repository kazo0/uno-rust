use crate::CompileError;
use uno_props::{StructValue, Value};
use uno_xaml::{
    DirectiveKind, SchemaContext,
    object_writer::{ObjectNode, ValueNode},
};

#[derive(Default)]
pub struct Graph {
    pub fields: String,
    pub init: String,
    pub body: String,
    next: usize,
}

impl Graph {
    pub fn populate(
        &mut self,
        node: &ObjectNode,
        schema: &SchemaContext,
        var: &str,
    ) -> Result<(), CompileError> {
        if let Some(name) = node.directive(DirectiveKind::Name) {
            self.body.push_str(&format!(
                "        helpers::register_name(&page, {name:?}, &{var});\n"
            ));
        }
        for member in &node.members {
            let prop = member.prop.ok_or_else(|| {
                schema.error(
                    member.pos,
                    format!("unknown member '{}' on '{}'", member.name, node.name),
                )
            })?;
            let args = format!("&{var}, PropertyIndex({})", prop.0);
            for value in &member.values {
                let call = match value {
                    ValueNode::Object(child) => {
                        let ty = child
                            .ty
                            .ok_or_else(|| schema.error(child.pos, "unknown type"))?;
                        self.next += 1;
                        let local = format!("obj{}", self.next);
                        let activation = format!("helpers::activate(TypeIndex({}))", ty.0);
                        let expr = if let Some(name) = child.directive(DirectiveKind::Name) {
                            let field = super::snake(name)
                                .ok_or_else(|| schema.error(child.pos, "invalid field name"))?;
                            self.fields
                                .push_str(&format!("    pub {field}: Strong<DependencyObject>,\n"));
                            self.init
                                .push_str(&format!("        {field}: {activation},\n"));
                            format!("self.{field}.clone()")
                        } else {
                            activation
                        };
                        self.body
                            .push_str(&format!("        let {local} = {expr};\n"));
                        self.populate(child, schema, &local)?;
                        let method = if member.collection {
                            "add_item"
                        } else {
                            "set_object"
                        };
                        format!("{method}({args}, {local})")
                    }
                    ValueNode::Text(text, pos) | ValueNode::Attribute(text, pos) => {
                        let value = uno_xaml::front_end::convert_attribute(prop, text, None)
                            .map_err(|m| schema.error(*pos, m))?;
                        match value {
                            Value::Str(s) => format!("set_str({args}, {s:?})"),
                            Value::Struct(StructValue::Thickness(t)) => {
                                format!("set_thickness({args}, uno_types::{t:?})")
                            }
                            _ => return Err(schema.error(*pos, "unsupported property value")),
                        }
                    }
                };
                self.body.push_str(&format!("        helpers::{call};\n"));
            }
        }
        Ok(())
    }
}

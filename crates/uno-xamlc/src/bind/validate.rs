//! Validate against declarations before emitting any Rust expression.
use super::{
    Binding,
    parser::{BindPathError, Kind},
};
use crate::{code_behind::CodeBehind, emit::ident};
use uno_meta::{
    metadata_api::{PropertyIndex, property_info},
    tables::*,
};

pub(super) struct Scope<'a> {
    pub code: &'a CodeBehind,
    pub class: &'a str,
}

impl Scope<'_> {
    pub fn resolve(
        &self,
        binding: &Binding,
        target: PropertyIndex,
    ) -> Result<String, BindPathError> {
        let offset = binding.path.first().map_or(0, |s| s.offset);
        let error = |kind| BindPathError { kind, offset };
        let invalid = || error("invalid source field");
        let Some(step) = binding.path.first() else {
            return Err(invalid());
        };
        let Kind::Member(name) = &step.kind else {
            return Err(invalid());
        };
        let field = ident::snake(name).ok_or_else(invalid)?;
        let info = self
            .code
            .structs
            .get(&format!("{}Code", self.class))
            .and_then(|fields| fields.get(&field))
            .ok_or_else(invalid)?;
        if let Some(next) = binding.path.get(1) {
            return Err(BindPathError {
                kind: "invalid member",
                offset: next.offset,
            });
        }
        let get = format!("component.get_{field}()");
        let (kind, value) = match info.ty.as_str() {
            "String" => (
                VALUE_KIND_STRING,
                format!("uno_props::Value::Str({get}.into())"),
            ),
            "Rc<str>" => (VALUE_KIND_STRING, format!("uno_props::Value::Str({get})")),
            "bool" => (VALUE_KIND_BOOL, format!("uno_props::Value::Bool({get})")),
            "i32" => (VALUE_KIND_I32, format!("uno_props::Value::I32({get})")),
            "i64" => (VALUE_KIND_I64, format!("uno_props::Value::I64({get})")),
            "f64" => (VALUE_KIND_F64, format!("uno_props::Value::F64({get})")),
            "Strong<DependencyObject>" => (
                VALUE_KIND_OBJECT,
                format!("uno_props::Value::Object({get})"),
            ),
            "Option<Strong<DependencyObject>>" => (
                VALUE_KIND_OBJECT,
                format!("{get}.map_or(uno_props::Value::Null, uno_props::Value::Object)"),
            ),
            _ => return Err(invalid()),
        };
        let prop = property_info(target).ok_or_else(invalid)?;
        if prop.value_kind() != kind
            && !(prop.value_kind() == VALUE_KIND_OBJECT && prop.value_type() == 0)
            && !binding.options.contains_key("Converter")
        {
            return Err(error("target type mismatch"));
        }
        Ok(value)
    }
}

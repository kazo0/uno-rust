//! Explicit app metadata. Compiler and generated registrations use the same resolved
//! base and value kinds. Dynamic IDs are local to a thread and never baked into a page.
use crate::{CompileError, emit::value, error};
use serde_json::Value as Json;
use std::path::Path;
use uno_meta::{
    dynamic_metadata::{DYNAMIC_BASE, register_property, register_type},
    metadata_api::{TypeIndex, type_by_name, type_info},
    tables::*,
};
use uno_xaml::{namespace::XamlNamespace, type_registry::resolve_element};

fn property_type(name: &str) -> Option<(i32, u32)> {
    let kind = match name {
        "String" | "string" | "System.String" => VALUE_KIND_STRING,
        "Double" | "double" | "System.Double" => VALUE_KIND_F64,
        "Boolean" | "bool" | "System.Boolean" => VALUE_KIND_BOOL,
        "Int32" | "i32" | "System.Int32" => VALUE_KIND_I32,
        "Int64" | "i64" | "System.Int64" => VALUE_KIND_I64,
        "Object" | "System.Object" => VALUE_KIND_OBJECT,
        _ => {
            let ty = type_by_name(name)
                .or_else(|| resolve_element(XamlNamespace::Presentation, name))?;
            if ty.0 >= DYNAMIC_BASE {
                return None;
            }
            let kind = match type_info(ty)?.kind() {
                TypeKind::Enum => VALUE_KIND_ENUM,
                TypeKind::Struct => VALUE_KIND_STRUCT,
                _ => VALUE_KIND_OBJECT,
            };
            return Some((kind, ty.0));
        }
    };
    Some((kind, 0))
}

pub fn register(path: Option<&Path>) -> Result<String, CompileError> {
    let Some(path) = path else {
        return Ok(String::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| error(path, e))?;
    let types: Vec<Json> = serde_json::from_str(&text).map_err(|e| {
        CompileError::at(
            &path.to_string_lossy(),
            uno_xaml::SourcePos {
                line: e.line() as u32,
                column: e.column() as u32,
                file: 0,
            },
            e.to_string(),
        )
    })?;
    let required = |obj: &Json, key: &str| {
        obj[key]
            .as_str()
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| error(path, format!("expected a non-empty {key}")))
    };
    let mut output = String::from(
        r#"
fn register_app_types() {
    use uno_meta::dynamic_metadata::{register_type, register_property};
    use uno_meta::metadata_api::{TypeIndex, property_by_name};
    thread_local! {
        static REGISTERED: std::cell::OnceCell<()> = const { std::cell::OnceCell::new() };
    }
    REGISTERED.with(|slot| *slot.get_or_init(|| {
"#,
    );
    for entry in types {
        let name = required(&entry, "name")?;
        let base_name = required(&entry, "base")?;
        let base = type_by_name(&base_name)
            .or_else(|| resolve_element(XamlNamespace::Presentation, &base_name))
            .ok_or_else(|| error(path, format!("unknown base '{base_name}'")))?;
        // The app supplies the ProvideValue vtable after metadata registration.
        let extension = base.0 == TYPE_MARKUPEXTENSION;
        let table = uno_element::find_vtable(base);
        if table.is_none() && !extension {
            return Err(error(path, format!("no vtable for '{base_name}'")));
        }
        if table.is_some_and(|table| table.create.is_some())
            && !matches!(
                base.0,
                TYPE_CONTROL
                    | TYPE_CONTENTCONTROL
                    | TYPE_USERCONTROL
                    | TYPE_PAGE
                    | TYPE_PANEL
                    | TYPE_ITEMSCONTROL
                    | TYPE_SELECTOR
                    | TYPE_APPLICATION
                    | TYPE_RESOURCEDICTIONARY
            )
        {
            return Err(error(
                path,
                format!("'{base_name}' cannot activate subclasses"),
            ));
        }
        let ty = register_type(&name, base).map_err(|e| error(path, e))?;
        if extension {
            output.push_str(&format!("        let ty = register_type({name:?}, TypeIndex({})).expect(\"app extension\");\n",base.0));
        } else {
            output.push_str(&format!(
                r#"        let base = uno_element::find_vtable(TypeIndex({})).expect("app base");
        let ty = register_type({name:?}, base.type_index).expect("app type");
"#,
                base.0
            ));
        }
        let mut defaults = String::new();
        for prop in entry["properties"]
            .as_array()
            .ok_or_else(|| error(path, "expected properties array"))?
        {
            let key = required(prop, "name")?;
            let tag = required(prop, "type")?;
            let (kind, id) = property_type(&tag)
                .ok_or_else(|| error(path, format!("unknown property type '{tag}'")))?;
            let mut flags = if id != 0 && uno_xaml::type_registry::is_collection_type(TypeIndex(id)) {
                PROP_FLAG_COLLECTION
            } else {
                0
            };
            if prop["attached"] == true {
                flags |= PROP_FLAG_ATTACHED;
            }
            let p = register_property(ty, &key, kind, id, flags).map_err(|e| error(path, e))?;
            output.push_str(&format!("        register_property(ty, {key:?}, {kind}, {id}, {flags}).expect(\"app property\");\n"));
            if !prop["default"].is_null() {
                let text = match &prop["default"] {
                    Json::String(s) => s.clone(),
                    Json::Bool(_) | Json::Number(_) => prop["default"].to_string(),
                    _ => return Err(error(path, "expected a scalar default")),
                };
                let expr = value::attribute(p, &text)
                    .map_err(|m| error(path, m))?
                    .expression();
                defaults.push_str(&format!("                if property_by_name(obj.type_index(), {key:?}) == Some(prop) {{ return Some({expr}); }}\n"));
            }
        }
        if extension {
            continue;
        }
        let default_value = if defaults.is_empty() {
            String::new()
        } else {
            format!(
                "            default_value: Some(|obj, prop| {{\n{defaults}                None\n            }}),\n"
            )
        };
        output.push_str(&format!(r#"        uno_element::register_foreign_vtable(Box::leak(Box::new(uno_props::ClassVTable {{
            type_index: ty,
            base: Some(base),
{default_value}            validate_set: base.validate_set,
            on_property_changed: base.on_property_changed,
            for_each_child: base.for_each_child,
            drain_class_data: base.drain_class_data,
            ..uno_props::ClassVTable::EMPTY
        }})));
"#));
    }
    output.push_str("    }));\n}\n");
    if !output.contains("property_by_name(") {
        output = output.replacen("{TypeIndex, property_by_name}", "TypeIndex", 1);
    }
    Ok(output)
}

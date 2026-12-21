//! Owned snapshots keep the code-behind RefCell borrow inside the accessor.
use crate::{CompileError, code_behind::CodeBehind, emit::object::Graph};
use uno_xaml::{SchemaContext, SourcePos};

pub(crate) fn emit(
    class: &str,
    code: &CodeBehind,
    graph: &mut Graph<'_>,
    schema: &SchemaContext,
    pos: SourcePos,
) -> Result<String, CompileError> {
    let name = format!("{class}Code");
    let Some(fields) = code.structs.get(&name) else {
        return Ok(String::new());
    };
    if graph.names.contains("code") {
        return Err(schema.error(pos, "reserved x:Name 'code'"));
    }
    graph
        .fields
        .push_str(&format!("    code: std::cell::RefCell<crate::{name}>,\n"));
    graph
        .init
        .push_str("        code: std::cell::RefCell::default(),\n");
    let mut methods = String::new();
    for (field, info) in fields {
        let ty = info.ty.as_str();
        let (ty, copy) = match ty {
            "bool" | "i32" | "i64" | "f64" => (ty.to_owned(), ""),
            "String" | "Strong<DependencyObject>" | "Option<Strong<DependencyObject>>" => {
                (ty.to_owned(), ".clone()")
            }
            "Rc<str>" => ("std::rc::Rc<str>".into(), ".clone()"),
            _ if code.structs.contains_key(ty) => (format!("crate::{ty}"), ".clone()"),
            _ => {
                return Err(CompileError::at(
                    &format!("{}.rs", graph.file),
                    info.pos,
                    format!("unsupported type '{ty}' for field '{field}'"),
                ));
            }
        };
        if code.methods.contains_key(&format!("get_{field}"))
            || code.methods.contains_key(&format!("set_{field}"))
        {
            return Err(CompileError::at(
                &format!("{}.rs", graph.file),
                info.pos,
                format!("duplicate accessor for '{field}'"),
            ));
        }
        methods.push_str(&format!(
            r#"
    pub fn get_{field}(&self) -> {ty} {{
        self.code.borrow().{field}{copy}
    }}

    pub fn set_{field}(&self, value: {ty}) {{
        self.code.borrow_mut().{field} = value;
    }}
"#
        ));
    }
    Ok(methods)
}

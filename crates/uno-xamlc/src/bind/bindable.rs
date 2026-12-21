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
    let mut helpers = std::collections::BTreeSet::new();
    for (field, info) in fields {
        let (ty, snapshot) = accessor(
            code,
            graph,
            field,
            info,
            &format!("self.code.borrow().{field}"),
            &mut helpers,
        )?;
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
        {snapshot}
    }}

    pub fn set_{field}(&self, value: {ty}) {{
        self.code.borrow_mut().{field} = value;
    }}
"#
        ));
    }
    // No Clone bound on helper structs. Emit one snapshot per reachable type.
    let mut emitted = std::collections::BTreeSet::new();
    while let Some(ty) = helpers.pop_first() {
        if !emitted.insert(ty.clone()) {
            continue;
        }
        if let Some(pos) = code.private_fields.get(&ty) {
            return Err(CompileError::at(
                &format!("{}.rs", graph.file),
                *pos,
                format!("snapshot of '{ty}' requires public fields"),
            ));
        }
        let function = crate::emit::ident::snake(&ty).expect("validated type");
        methods.push_str(&format!("\n    fn __copy_{function}(_source: &crate::{ty}) -> crate::{ty} {{\n        crate::{ty} {{\n"));
        for (field, info) in &code.structs[&ty] {
            let (_, snapshot) = accessor(
                code,
                graph,
                field,
                info,
                &format!("_source.{field}"),
                &mut helpers,
            )?;
            methods.push_str(&format!("            {field}: {snapshot},\n"));
        }
        methods.push_str("        }\n    }\n");
    }
    Ok(methods)
}

fn accessor(
    code: &CodeBehind,
    graph: &Graph<'_>,
    field: &str,
    info: &crate::code_behind::Field,
    source: &str,
    helpers: &mut std::collections::BTreeSet<String>,
) -> Result<(String, String), CompileError> {
    let ty = info.ty.as_str();
    let (ty, copy) = match ty {
        "bool" | "i32" | "i64" | "f64" => (ty.to_owned(), ""),
        "String" | "Strong<DependencyObject>" | "Option<Strong<DependencyObject>>" => {
            (ty.to_owned(), ".clone()")
        }
        "Rc<str>" => ("std::rc::Rc<str>".into(), ".clone()"),
        _ if code.structs.contains_key(ty) => {
            helpers.insert(ty.to_owned());
            let function = crate::emit::ident::snake(ty).expect("validated type");
            return Ok((
                format!("crate::{ty}"),
                format!("Self::__copy_{function}(&{source})"),
            ));
        }
        _ => {
            return Err(CompileError::at(
                &format!("{}.rs", graph.file),
                info.pos,
                format!("unsupported type '{ty}' for field '{field}'"),
            ));
        }
    };
    Ok((ty, format!("{source}{copy}")))
}

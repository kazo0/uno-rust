//! Owned snapshots keep the code-behind RefCell borrow inside the accessor.
use crate::{CompileError, code_behind::CodeBehind, emit::object::Graph};
use uno_xaml::{SchemaContext, SourcePos};

pub(crate) fn emit(
    class: &str,
    code: &CodeBehind,
    graph: &mut Graph<'_>,
    schema: &SchemaContext,
    pos: SourcePos,
) -> Result<(String, String), CompileError> {
    let name = format!("{class}Code");
    let Some(fields) = code.structs.get(&name) else {
        return Ok(Default::default());
    };
    if graph.names.contains("code") || graph.names.contains("__changes") {
        return Err(schema.error(pos, "reserved x:Name 'code'"));
    }
    graph
        .fields
        .push_str(&format!("    pub(crate) code: std::cell::RefCell<crate::{name}>,\n    __changes: helpers::Changes,\n"));
    graph
        .init
        .push_str("        code: std::cell::RefCell::default(),\n        __changes: helpers::Changes::default(),\n");
    let mut methods = String::new();
    let mut names = String::new();
    let mut get = String::new();
    let mut set = String::new();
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
            || code
                .methods
                .contains_key(&format!("notify_{field}_changed"))
        {
            return Err(CompileError::at(
                &format!("{}.rs", graph.file),
                info.pos,
                format!("duplicate accessor for '{field}'"),
            ));
        }
        let alias = crate::emit::ident::class(field).filter(|alias| alias != field);
        let pattern = alias.map_or_else(
            || format!("{field:?}"),
            |alias| format!("{field:?} | {alias:?}"),
        );
        names.push_str(&format!("            {pattern} => Some({field:?}),\n"));
        if let Some(value) = super::validate::box_field(field, &info.ty) {
            get.push_str(&format!("            {pattern} => Some({value}),\n"));
            let write = write_value(
                &info.ty,
                &format!("set_{field}"),
                "self",
                "return Err(uno_binding::SourceError::InvalidValue)",
            );
            set.push_str(&format!("            {pattern} => {{ {write} }},\n"));
        }
        methods.push_str(&format!(
            r#"
    pub fn get_{field}(&self) -> {ty} {{
        {snapshot}
    }}

    pub fn set_{field}(&self, value: {ty}) {{
        let _old = std::mem::replace(&mut self.code.borrow_mut().{field}, value);
        self.notify_{field}_changed();
    }}

    pub fn notify_{field}_changed(&self) {{
        self.__changes.notify({field:?});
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
    methods.push_str(&format!(r#"
    fn __field(name: &str) -> Option<&'static str> {{
        match name {{
{names}            _ => None,
        }}
    }}

    pub fn subscribe(&self, name: &str, callback: uno_binding::PropertyChangeFn, ctx: *mut std::ffi::c_void) -> u64 {{
        Self::__field(name).map_or(0, |field| self.__changes.add(field, callback, ctx))
    }}

    pub fn unsubscribe(&self, name: &str, token: u64) {{
        if let Some(field) = Self::__field(name) {{ self.__changes.remove(field, token); }}
    }}
"#));
    let implementation = format!(
        r#"
impl uno_binding::BindableObject for {class} {{
    fn get(&self, name: &str) -> Result<Option<uno_props::Value>, uno_binding::SourceError> {{
        Ok(match name {{
{get}            _ => None,
        }})
    }}

    fn set(&self, name: &str, value: uno_props::Value) -> Result<(), uno_binding::SourceError> {{
        match name {{
{set}            _ => return Err(uno_binding::SourceError::Unsupported),
        }}
        Ok(())
    }}

    fn subscribe(&self, name: &str, callback: uno_binding::PropertyChangeFn, ctx: *mut std::ffi::c_void) -> u64 {{
        self.subscribe(name, callback, ctx)
    }}

    fn unsubscribe(&self, name: &str, token: u64) {{
        self.unsubscribe(name, token);
    }}
}}
"#
    );
    Ok((methods, implementation))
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

// The same unboxing handles generated field setters and BindBack methods.
pub(super) fn write_value(ty: &str, method: &str, receiver: &str, miss: &str) -> String {
    if ty == "Option<Strong<DependencyObject>>" {
        return format!(
            "{receiver}.{method}(match value {{ uno_props::Value::Object(v) => Some(v), uno_props::Value::Null => None, _ => {miss} }});"
        );
    }
    let (_, variant) = super::validate::native(ty).expect("checked source type");
    let arg = match ty {
        "String" => "v.to_string()",
        "&str" => "&v",
        _ => "v",
    };
    format!(
        "let uno_props::Value::{variant}(v) = value else {{ {miss} }}; {receiver}.{method}({arg});"
    )
}

pub(crate) const HELPERS: &str = r#"
#[derive(Default)]
pub struct Changes {
    next: std::cell::Cell<u64>,
    observers: std::cell::RefCell<std::collections::BTreeMap<u64, Observer>>,
}

#[derive(Clone, Copy)]
struct Observer {
    field: &'static str,
    callback: uno_binding::PropertyChangeFn,
    ctx: *mut std::ffi::c_void,
}

impl Changes {
    pub fn add(&self, field: &'static str, callback: uno_binding::PropertyChangeFn, ctx: *mut std::ffi::c_void) -> u64 {
        let token = self.next.get().checked_add(1).expect("observer overflow");
        self.next.set(token);
        self.observers.borrow_mut().insert(token, Observer { field, callback, ctx });
        token
    }

    pub fn remove(&self, field: &str, token: u64) {
        let mut observers = self.observers.borrow_mut();
        if observers.get(&token).is_some_and(|o| o.field == field) {
            observers.remove(&token);
        }
    }

    pub fn notify(&self, field: &str) {
        let snapshot: Vec<_> = self.observers.borrow().iter()
            .filter(|(_, o)| o.field == field).map(|(&id, &o)| (id, o)).collect();
        for (id, o) in snapshot {
            // A prior callback may have unsubscribed and released this context.
            if self.observers.borrow().contains_key(&id) {
                (o.callback)(o.ctx);
            }
        }
    }
}
"#;

pub(crate) const TRACKING: &str = r#"
#[derive(Default)]
pub struct Link {
    ctx: std::cell::Cell<*mut std::ffi::c_void>,
}

impl Link {
    pub fn connect(&self, owner: std::rc::Weak<dyn std::any::Any>) -> *mut std::ffi::c_void {
        let ctx = events::insert(owner);
        self.ctx.set(ctx);
        ctx
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        events::release(self.ctx.get());
    }
}
"#;

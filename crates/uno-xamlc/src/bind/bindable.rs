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
        // Value has no unsigned integer variant. I64 preserves all u32 values.
        if info.ty == "u32" {
            get.push_str(&format!("            {pattern} => Some(uno_props::Value::I64(i64::from(self.get_{field}()))),\n"));
            set.push_str(&format!("            {pattern} => {{ let uno_props::Value::I64(v) = value else {{ return Err(uno_binding::SourceError::InvalidValue) }}; self.set_{field}(u32::try_from(v).map_err(|_| uno_binding::SourceError::InvalidValue)?); Ok(()) }},\n"));
        } else if matches!(info.ty.as_str(), "Value" | "uno_props::Value") {
            get.push_str(&format!(
                "            {pattern} => Some(self.get_{field}()),\n"
            ));
            set.push_str(&format!(
                "            {pattern} => {{ self.set_{field}(value); Ok(()) }},\n"
            ));
        } else if let Some(value) = super::validate::box_field(field, &info.ty) {
            get.push_str(&format!("            {pattern} => Some({value}),\n"));
            let write = write_value(
                &info.ty,
                &format!("set_{field}"),
                "self",
                "return Err(uno_binding::SourceError::InvalidValue)",
            );
            set.push_str(&format!("            {pattern} => {{ {write} Ok(()) }},\n"));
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
    let value = if set.is_empty() { "_value" } else { "value" };
    // A page whose fields are all typed only has the `_` arms.
    let lint = if get.is_empty() || set.is_empty() {
        "#[allow(clippy::match_single_binding)]\n"
    } else {
        ""
    };
    let implementation = format!(
        r#"
{lint}impl uno_binding::BindableObject for {class} {{
    fn get(&self, name: &str) -> Result<Option<uno_props::Value>, uno_binding::SourceError> {{
        Ok(match name {{
{get}            _ => None,
        }})
    }}

    fn set(&self, name: &str, {value}: uno_props::Value) -> Result<(), uno_binding::SourceError> {{
        match name {{
{set}            _ => Err(uno_binding::SourceError::Unsupported),
        }}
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
        "bool" | "i32" | "u32" | "i64" | "f64" => (ty.to_owned(), ""),
        "Value" | "uno_props::Value" => ("uno_props::Value".into(), ".clone()"),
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
    let expr = unbox(ty, miss);
    format!("{receiver}.{method}({expr});")
}

pub(super) fn unbox(ty: &str, miss: &str) -> String {
    if ty == "Option<Strong<DependencyObject>>" {
        return format!(
            "match value {{ uno_props::Value::Object(v) => Some(v), uno_props::Value::Null => None, _ => {miss} }}"
        );
    }
    let (_, variant) = super::validate::native(ty).expect("checked source type");
    let arg = match ty {
        "String" => "v.to_string()",
        _ => "v",
    };
    if ty == "&str" {
        return format!("match &value {{ uno_props::Value::Str(v) => v, _ => {miss} }}");
    }
    format!("match value {{ uno_props::Value::{variant}(v) => {arg}, _ => {miss} }}")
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
            if !self.observers.borrow().contains_key(&id) { continue; }
            // Bindings listen here, so only the hard limit of the guard leaves one out.
            let raised = uno_props::handler_nesting::Raised::Text("The bindings of a property change that property again without an end.");
            let listener = uno_props::handler_nesting::Listener::Framework;
            let Some(_running) = uno_props::handler_nesting::enter(raised, o.callback as usize, o.ctx.addr(), None, listener) else { continue };
            (o.callback)(o.ctx);
        }
    }
}
"#;

pub(crate) const TRACKING: &str = r#"
use std::{any::Any, cell::{Cell, OnceCell, RefCell}, ffi::c_void, rc::{Rc, Weak}};
use uno_props::handler_nesting;

struct Dispatch {
    owner: Weak<dyn Any>,
    refresh: fn(&dyn Any),
    write: Option<fn(&dyn Any) -> bool>,
    /// The target has or had the focus, and its LostFocus was not raised yet.
    owed: Cell<bool>,
    /// The edit was written when the target left the tree, and the target has not changed since.
    /// If it comes back at once, its LostFocus is still raised and has nothing left to write.
    written: Cell<bool>,
    /// Set for a binding that writes on LostFocus.
    target: OnceCell<uno_base::Weak<DependencyObject>>,
}

impl Dispatch {
    fn run(ctx: *mut c_void, reverse: bool) {
        if let Some(link) = events::owner::<Self>(ctx as usize) { link.call(reverse); }
    }

    /// Returns whether the source got the value. A write that starts inside another one does nothing.
    fn call(&self, reverse: bool) -> bool {
        let Some(component) = self.owner.upgrade() else { return false };
        if reverse {
            return self.write.is_some_and(|write| write(component.as_ref()));
        }
        (self.refresh)(component.as_ref());
        false
    }

    fn target(&self) -> Option<Strong<DependencyObject>> {
        self.target.get()?.upgrade()
    }

    /// A focus that has left again is still owed its LostFocus, so this only sets the mark.
    fn note_focus(&self) {
        if self.target().is_some_and(|target| target.get_value(FOCUS_STATE) != Value::Enum(0)) {
            self.owed.set(true);
            self.written.set(false);
        }
    }
}

/// Stays on the target property of a binding that writes on LostFocus.
impl uno_props::PropertyExpression for Dispatch {
    fn can_set_value(&self) -> bool { true }

    // WinUI still raises the LostFocus of a control that leaves the tree (Control.cpp:372-396,
    // eventmgr.cpp:1083-1107). The port drops it, so the edit is written now.
    fn on_leave(&self) {
        if self.owed.take() {
            // Set first, because the setter can change the target again.
            self.written.set(true);
            if !self.call(true) { self.written.set(false); }
        }
    }
}

extern "C" fn changed(ctx: *mut c_void) {
    Dispatch::run(ctx, false);
}

extern "C" fn source_changed(ctx: *mut c_void, _: *const DependencyObject, _: *const uno_props::PropertyChange) {
    changed(ctx);
}

extern "C" fn target_changed(ctx: *mut c_void, _: *const DependencyObject, _: *const uno_props::PropertyChange) {
    Dispatch::run(ctx, true);
}

extern "C" fn edited(ctx: *mut c_void, _: *const DependencyObject, _: *const uno_props::PropertyChange) {
    if let Some(link) = events::owner::<Dispatch>(ctx as usize) { link.written.set(false); }
}

const FOCUS_STATE: PropertyIndex = PropertyIndex(uno_meta::tables::PROP_UIELEMENT_FOCUSSTATE);

extern "C" fn focus_changed(ctx: *mut c_void, _: *const DependencyObject, _: *const uno_props::PropertyChange) {
    if let Some(link) = events::owner::<Dispatch>(ctx as usize) { link.note_focus(); }
}

extern "C" fn got_focus(ctx: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
    // Also from an element inside the target, whose own FocusState does not change then.
    if let Some(link) = events::owner::<Dispatch>(ctx as usize) { link.owed.set(true); }
}

extern "C" fn lost_focus(ctx: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
    if let Some(link) = events::owner::<Dispatch>(ctx as usize) {
        link.owed.set(false);
        if !link.written.take() { link.call(true); }
    }
}

struct Watch(uno_base::Weak<DependencyObject>, PropertyIndex, u64);

impl Watch {
    fn new(source: &Strong<DependencyObject>, prop: PropertyIndex, callback: uno_props::PropertyChangedCallbackFn, ctx: *mut c_void) -> Self {
        Self(source.downgrade(), prop, source.register_framework_callback(prop, callback, ctx))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(source) = self.0.upgrade() {
            source.unregister_property_changed_callback(self.1, self.2);
        }
    }
}

#[derive(Default)]
pub struct Link {
    ctx: Cell<*mut c_void>,
    dispatch: OnceCell<Rc<Dispatch>>,
    fields: RefCell<Vec<(&'static str, u64)>>,
    sources: RefCell<Vec<Watch>>,
    target: OnceCell<Watch>,
    edits: OnceCell<Watch>,
    focus: OnceCell<(PropertyIndex, [uno_element::HandlerToken; 2])>,
    refreshing: Cell<bool>,
    pending: Cell<bool>,
    stopped: Cell<bool>,
    writing: Cell<bool>,
}

impl Link {
    pub fn connect(&self, owner: Weak<dyn Any>, refresh: fn(&dyn Any), write: Option<fn(&dyn Any) -> bool>) {
        let dispatch = self.dispatch.get_or_init(|| Rc::new(Dispatch {
            owner, refresh, write, owed: Cell::default(), written: Cell::default(), target: OnceCell::new(),
        }));
        self.ctx.set(events::insert(Rc::downgrade(dispatch) as Weak<dyn Any>));
    }

    /// Subscribes once to a field of the component, which also owns this link.
    pub fn observe(&self, owner: &dyn uno_binding::BindableObject, field: &'static str) {
        if self.fields.borrow().iter().all(|(name, _)| *name != field) {
            let token = owner.subscribe(field, changed, self.ctx.get());
            self.fields.borrow_mut().push((field, token));
        }
    }

    /// Releases every source. The next refresh reads the path and observes it again. One that is
    /// running ends after its current write and observes nothing more.
    pub fn stop(&self, owner: Option<&dyn uno_binding::BindableObject>) {
        self.pending.set(false);
        self.stopped.set(true);
        let fields = self.fields.take();
        if let Some(owner) = owner {
            for (field, token) in fields {
                owner.unsubscribe(field, token);
            }
        }
        self.sources.take();
    }

    pub fn read(&self, source: &Strong<DependencyObject>, prop: PropertyIndex) -> Value {
        if self.stopped.get() { return source.get_value(prop); }
        let mut sources = self.sources.borrow_mut();
        if !sources.iter().any(|w| w.1 == prop && w.0.upgrade().is_some_and(|s| s.ptr_eq(source))) {
            sources.push(Watch::new(source, prop, source_changed, self.ctx.get()));
        }
        drop(sources);
        source.get_value(prop)
    }

    pub fn watch_target(&self, target: &Strong<DependencyObject>, prop: PropertyIndex, focus: bool) {
        let ctx = self.ctx.get();
        if focus && let Some(dispatch) = self.dispatch.get() {
            self.focus.get_or_init(|| {
                let _ = dispatch.target.set(target.downgrade());
                dispatch.note_focus();
                target.set_expression(prop, dispatch.clone());
                let add = |event, handler| uno_element::UIElement::add_framework_handler(
                    target, uno_props::EventIndex(event), handler, ctx, None, true);
                (prop, [
                    add(uno_meta::tables::EVENT_UIELEMENT_GOTFOCUS, got_focus),
                    add(uno_meta::tables::EVENT_UIELEMENT_LOSTFOCUS, lost_focus),
                ])
            });
            self.target.get_or_init(|| Watch::new(target, FOCUS_STATE, focus_changed, ctx));
            self.edits.get_or_init(|| Watch::new(target, prop, edited, ctx));
        } else {
            self.target.get_or_init(|| Watch::new(target, prop, target_changed, ctx));
        }
    }

    pub fn refresh(&self, apply: impl Fn()) {
        self.stopped.set(false);
        if self.refreshing.replace(true) {
            // An app callback invalidated the source during a target write.
            // Finish that write before reading the latest value.
            self.pending.set(true);
            return;
        }
        // Dropped last: the app hears of a stop then, and may change the source.
        let mut quiet = None;
        let _reset = Reset(&self.refreshing);
        let (mut rounds, stops) = (0, handler_nesting::stops());
        loop {
            self.pending.set(false);
            self.sources.borrow_mut().clear();
            apply();
            rounds += 1;
            if !self.pending.get() || quiet.is_some() { break; }
            // A loop inside of this one that was stopped would start again in each round.
            if rounds == handler_nesting::MAX_HANDLER_ROUNDS || handler_nesting::stops() != stops {
                // The last value goes to the target once more without a listener of the app.
                quiet = Some(handler_nesting::without_app_listeners());
                handler_nesting::loop_stopped(None, handler_nesting::Raised::Text(
                    "The source of an x:Bind changes again at each update of its target, so the binding was stopped."));
            }
        }
        self.pending.set(false);
    }

    /// Returns whether `apply` ran and wrote the value.
    pub fn write(&self, apply: impl FnOnce() -> bool) -> bool {
        if self.refreshing.get() || self.writing.replace(true) { return false; }
        let _reset = Reset(&self.writing);
        apply()
    }
}

struct Reset<'a>(&'a Cell<bool>);

impl Drop for Reset<'_> {
    fn drop(&mut self) { self.0.set(false); }
}

impl Drop for Link {
    fn drop(&mut self) {
        if let Some((prop, tokens)) = self.focus.take()
            && let Some(dispatch) = self.dispatch.get()
            && let Some(target) = dispatch.target() {
            for token in tokens { uno_element::UIElement::remove_handler(&target, token); }
            // A style or the app can have put another expression there since.
            if target.expression(prop).is_some_and(|e| std::ptr::addr_eq(Rc::as_ptr(&e), Rc::as_ptr(dispatch))) {
                target.take_expression(prop);
            }
        }
        events::release(self.ctx.get());
    }
}
"#;

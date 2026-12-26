//! Port of:
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/CodeGenerators/CSharpPagePass2.tt
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/DataTypeAssignment.cs
//!   winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/PhaseAssignment.cs
use super::{
    Mode, lost_focus, optional, parse_binding, parser::BindPathError, place, position, transfer,
    validate,
};
use crate::{
    CompileError,
    code_behind::CodeBehind,
    emit::object::{Graph, property},
};
use uno_meta::{
    metadata_api::{TypeIndex, is_assignable_from},
    tables::TYPE_DEPENDENCYOBJECT,
};
use uno_xaml::{SchemaContext, object_writer::ObjectNode};

pub(crate) fn item_type(
    node: &ObjectNode,
    schema: &SchemaContext,
) -> Result<Option<TypeIndex>, CompileError> {
    let Some(member) = node.members.iter().find(|m| m.name == "x:DataType") else {
        return Ok(None);
    };
    let name = node.attribute("x:DataType").unwrap_or_default();
    schema
        .resolve_type_name(name)
        .filter(|&ty| is_assignable_from(TypeIndex(TYPE_DEPENDENCYOBJECT), ty))
        .map(Some)
        .ok_or_else(|| {
            schema.error(
                member.pos,
                format!("x:DataType '{name}' must name a DependencyObject type"),
            )
        })
}

pub(crate) fn emit(
    graph: &mut Graph<'_>,
    schema: &SchemaContext,
    root: TypeIndex,
    ty: &str,
    element: &str,
) -> Result<(), CompileError> {
    if graph.bindings.is_empty() {
        return Ok(());
    }
    let code = CodeBehind::default();
    let source = graph.component.map_or("", |(_, _, text)| text);
    let mut entries = String::new();
    graph.bindings.sort_by_key(|item| item.phase);
    for item in std::mem::take(&mut graph.bindings) {
        let phase = item.phase;
        let error = |e: BindPathError| {
            schema.error(
                position(source, item.pos, &item.text, e.offset),
                format!("x:Bind {} near '{}'", e.kind, &item.text[e.offset..]),
            )
        };
        let binding = parse_binding(&item.text).map_err(&error)?;
        let tracked = binding.mode != Mode::OneTime;
        let mut scope = validate::Scope {
            code: &code,
            class: "",
            graph,
            schema,
            root,
            tracking: tracked,
            observes_dp: false,
            roots: Default::default(),
        };
        let resolved = scope.resolve(&binding, item.prop).map_err(&error)?;
        let focus = lost_focus(&binding, &item).map_err(&error)?;
        let transfer = transfer(&binding, &item, schema, source)?;
        let place = place(&binding, &item);
        let target = item.target;
        let prop =
            property(item.prop).ok_or_else(|| schema.error(item.pos, "unknown binding target"))?;
        let read = optional(&resolved.value);
        let link = if scope.observes_dp { "link" } else { "_link" };
        let write = if let Some(write) = resolved.write {
            if binding
                .options
                .get("UpdateSourceTrigger")
                .is_some_and(|t| t == "Explicit")
            {
                return Err(schema.error(item.pos, "Explicit requires a page binding"));
            }
            let (kind, id) = (resolved.kind, resolved.ty);
            format!(
                "Some(|page, target| {{ let Some(value) = {transfer}.reverse(target, {prop}, {kind}, {id}) else {{ return false }}; {write} }})"
            )
        } else {
            "None".into()
        };
        let transfer = transfer
            .strip_prefix('(')
            .and_then(|t| t.strip_suffix(')'))
            .unwrap_or(&transfer);
        let target_param = if binding.options.contains_key("Converter") {
            "target"
        } else {
            "_"
        };
        entries.push_str(&format!(
            r#"
            helpers::TemplateAssignment {{
                phase: {phase}, target: {target}, property: {prop}, tracked: {tracked}, focus: {focus},
                read: |page, {link}| {read},
                transfer: |{target_param}| {transfer},
                write: {write}, place: {place},
            }},"#
        ));
    }
    graph.body.push_str(&format!(
        "        helpers::TemplateBindings::attach(&{element}, {ty}, vec![{entries}\n        ]);\n"
    ));
    Ok(())
}

// Share the lifecycle across templates. Only the weak targets and the generated
// typed accessor functions vary from one recipe to another.
pub(crate) const HELPERS: &str = r#"
use uno_element::repeater::{DataTemplateComponent, PHASE_REACHED_END, set_data_template_component};

type Object = Strong<DependencyObject>;
type WeakObject = uno_base::Weak<DependencyObject>;
const DATA_CONTEXT: PropertyIndex = PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT);

#[derive(Clone)]
pub struct TemplateAssignment {
    pub phase: i32,
    pub target: WeakObject,
    pub property: PropertyIndex,
    pub tracked: bool,
    pub focus: bool,
    pub read: fn(&Object, &Link) -> Option<Value>,
    pub transfer: fn(&Object) -> Transfer,
    pub write: Option<fn(&Object, &Object) -> bool>,
    pub place: Place,
}

struct Active {
    assignment: TemplateAssignment,
    source: Option<WeakObject>,
    link: Link,
}

impl Active {
    fn refresh(&self) {
        let a = &self.assignment;
        let Some(target) = a.target.upgrade() else { return };
        self.link.refresh(|| {
            let raw = self.source.as_ref().and_then(WeakObject::upgrade)
                .and_then(|page| (a.read)(&page, &self.link));
            let value = (a.transfer)(&target).forward(&target, a.property, raw);
            a.place.set(&target, a.property, value);
        });
    }

    fn write(&self) -> bool {
        let a = &self.assignment;
        if let (Some(write), Some(source), Some(target)) = (a.write, self.source.as_ref().and_then(WeakObject::upgrade), a.target.upgrade()) {
            return self.link.write(|| write(&source, &target));
        }
        false
    }
}

pub struct TemplateBindings {
    root: WeakObject,
    ty: TypeIndex,
    entries: Vec<TemplateAssignment>,
    source: RefCell<Option<WeakObject>>,
    generation: Cell<u64>,
    active: RefCell<Vec<Rc<Active>>>,
    slot: Cell<*mut c_void>,
    token: Cell<Option<u64>>,
}

extern "C" fn context_changed(ctx: *mut c_void, _: *const DependencyObject, _: *const uno_props::PropertyChange) {
    if let Some(component) = events::owner::<TemplateBindings>(ctx as usize)
        && let Some(root) = component.root.upgrade() {
        component.update(&root.get_value(DATA_CONTEXT));
    }
}

impl TemplateBindings {
    pub fn attach(root: &Object, ty: TypeIndex, entries: Vec<TemplateAssignment>) {
        let component = Rc::new(Self {
            root: root.downgrade(), ty, entries, active: RefCell::default(),
            source: RefCell::default(), generation: Cell::default(),
            slot: Cell::default(), token: Cell::default(),
        });
        component.slot.set(events::insert(Rc::downgrade(&component) as Weak<dyn Any>));
        component.listen();
        set_data_template_component(root, Some(component.clone()));
        let value = root.get_value(DATA_CONTEXT);
        if value != Value::Null { component.update(&value); }
    }

    fn listen(&self) {
        if self.token.get().is_none() && let Some(root) = self.root.upgrade() {
            self.token.set(Some(root.register_property_changed_callback(DATA_CONTEXT, context_changed, self.slot.get())));
        }
    }

    fn detach(&self) {
        if let Some(token) = self.token.take() && let Some(root) = self.root.upgrade() {
            root.unregister_property_changed_callback(DATA_CONTEXT, token);
        }
    }

    fn update(&self, item: &Value) {
        self.set_source(item);
        self.apply(None);
    }

    fn set_source(&self, item: &Value) {
        self.generation.set(self.generation.get().wrapping_add(1));
        // An entry can be refreshing, and must not run again for the old item.
        for active in self.active.take() { active.link.stop(None); }
        *self.source.borrow_mut() = match item {
            Value::Object(obj) if uno_meta::metadata_api::is_assignable_from(self.ty, obj.type_index()) => Some(obj.downgrade()),
            _ => None,
        };
    }

    fn apply(&self, phase: Option<i32>) -> i32 {
        let source = self.source.borrow().clone();
        let generation = self.generation.get();
        for a in &self.entries {
            // A target callback can replace DataContext or recycle this root.
            if generation != self.generation.get() { break; }
            if let Some(phase) = phase {
                if a.phase < phase { continue; }
                if a.phase > phase { return a.phase; }
            }
            let active = Active { assignment: a.clone(), source: source.clone(), link: Link::default() };
            if !a.tracked {
                active.refresh();
                continue;
            }
            let active = Rc::new(active);
            active.link.connect(Rc::downgrade(&active) as Weak<dyn Any>,
                |owner| owner.downcast_ref::<Active>().expect("template link").refresh(),
                Some(|owner| owner.downcast_ref::<Active>().expect("template link").write()));
            if a.write.is_some() && let Some(target) = a.target.upgrade() {
                active.link.watch_target(&target, a.property, a.focus);
            }
            self.active.borrow_mut().push(active.clone());
            active.refresh();
        }
        PHASE_REACHED_END
    }
}

impl DataTemplateComponent for TemplateBindings {
    fn process_bindings(&self, item: &Value, _: i32, phase: i32) -> i32 {
        if phase == 0 {
            self.detach();
            self.set_source(item);
        }
        self.apply(Some(phase))
    }

    fn recycle(&self) {
        self.set_source(&Value::Null);
        // The renderer has no SuspendRendering. Clear old values while a
        // reused target is waiting for its new phase.
        for a in &self.entries {
            if let Some(target) = a.target.upgrade() {
                let _ = target.clear_value(a.property);
            }
        }
        self.listen();
    }
}

impl Drop for TemplateBindings {
    fn drop(&mut self) {
        self.detach();
        events::release(self.slot.get());
    }
}
"#;

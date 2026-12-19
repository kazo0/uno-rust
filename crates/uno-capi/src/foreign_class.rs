//! Foreign classes over the C ABI (ABI-02): a host type derived from a core class, with C
//! callbacks in its vtable slots.
//!
//! `uno_register_class` allocates a dynamic `TypeIndex` and a process-lifetime `ClassVTable`
//! (leaked, RESEARCH Assumption A5) whose `base` is the base class's vtable, registered with
//! `uno_element::register_foreign_vtable` so activation creates the host type with it.
//! `ClassVTable` slots are plain function pointers with no context, so every slot a host fills
//! points at a trampoline here that resolves the object's type to the host's `(fn, ctx)` pair.
//!
//! Re-entry rule (ADR 0003): a trampoline copies the callback out of the registry before it
//! calls C, and holds no borrow while C runs, so a callback may call back into the ABI (set a
//! property, create objects, register more classes).
//!
//! The object a callback receives is a handle minted for the call and released when it
//! returns: a host that wants to keep the object takes its own reference (for example with
//! `uno_get_object`) during the call.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, bases};
use uno_props::{
    ClassVTable, DependencyObject, LaunchActivatedEventArgs, PropertyChange, PropertyError,
    UnhandledExceptionEventArgs, Value,
};
use uno_types::{PointF, RectF, SizeF};

use crate::handles::{self, HandleObject};
use crate::status::{UNO_ERR_INVALID_ARGUMENT, fail};

/// `measure_override(ctx, handle, available_width, available_height, out_width, out_height)`:
/// `FrameworkElement.MeasureOverride`; write the desired size. Replaces the base override.
pub const UNO_SLOT_MEASURE_OVERRIDE: u32 = 1;
/// `arrange_override(ctx, handle, x, y, width, height, out_width, out_height)`:
/// `FrameworkElement.ArrangeOverride`; write the final size. Replaces the base override.
pub const UNO_SLOT_ARRANGE_OVERRIDE: u32 = 2;
/// `on_apply_template(ctx, handle)`: `Control.OnApplyTemplate`, after the base class's.
pub const UNO_SLOT_ON_APPLY_TEMPLATE: u32 = 3;
/// `on_property_changed(ctx, handle, prop_id)`: after the base class's property-changed work.
pub const UNO_SLOT_ON_PROPERTY_CHANGED: u32 = 4;
/// `validate_set(ctx, handle, prop_id) -> int32_t`: after the base class's validation; a
/// non-zero return refuses the write.
pub const UNO_SLOT_VALIDATE_SET: u32 = 5;
/// `for_each_child(ctx, handle, visit, visit_ctx)`: call `visit(visit_ctx, child_handle)` for
/// each tree child, in order. Replaces the base enumeration.
pub const UNO_SLOT_FOR_EACH_CHILD: u32 = 6;
/// `on_enter_tree(ctx, handle)`: the element entered the live tree, after the base class's work.
pub const UNO_SLOT_ON_ENTER_TREE: u32 = 7;
/// `go_to_state_core(ctx, vsm, control, template_root, name_ptr, name_len, group, state,
/// use_transitions) -> bool`: `VisualStateManager.GoToStateCore` (0 for a missing group/state).
pub const UNO_SLOT_GO_TO_STATE_CORE: u32 = 8;
/// `go_to_element_state_core(ctx, template_root, control, name_ptr, name_len, use_transitions)
/// -> bool`: `FrameworkElement.GoToElementStateCore`.
pub const UNO_SLOT_GO_TO_ELEMENT_STATE_CORE: u32 = 9;
/// `on_created(ctx, handle)`: once per instance, after the base class's construction hook.
pub const UNO_SLOT_ON_CREATED: u32 = 10;
/// `on_launched(ctx, handle, args_ptr, args_len, kind)`: `Application.OnLaunched`.
pub const UNO_SLOT_ON_LAUNCHED: u32 = 11;
/// `unhandled_exception(ctx, handle, message_ptr, message_len) -> bool`:
/// `Application.UnhandledException`; return true to mark it handled.
pub const UNO_SLOT_UNHANDLED_EXCEPTION: u32 = 12;
/// `hit_test_local(ctx, handle, x, y) -> bool`: `UIElement.HitTestLocalInternal` in local
/// coordinates. Replaces the base hit test.
pub const UNO_SLOT_HIT_TEST_LOCAL: u32 = 13;

const SLOT_COUNT: usize = 14;

/// The type-erased callback the C side passes; cast back to the slot's signature on call.
pub type UnoCallback = unsafe extern "C" fn();

type MeasureCb = extern "C" fn(*mut c_void, u64, f64, f64, *mut f64, *mut f64);
type ArrangeCb = extern "C" fn(*mut c_void, u64, f64, f64, f64, f64, *mut f64, *mut f64);
type HandleCb = extern "C" fn(*mut c_void, u64);
type PropertyCb = extern "C" fn(*mut c_void, u64, u32);
type ValidateCb = extern "C" fn(*mut c_void, u64, u32) -> i32;
type VisitFn = extern "C" fn(*mut c_void, u64);
type ForEachChildCb = extern "C" fn(*mut c_void, u64, VisitFn, *mut c_void);
type GoToStateCoreCb =
    extern "C" fn(*mut c_void, u64, u64, u64, *const u8, usize, u64, u64, bool) -> bool;
type GoToElementStateCoreCb = extern "C" fn(*mut c_void, u64, u64, *const u8, usize, bool) -> bool;
type LaunchedCb = extern "C" fn(*mut c_void, u64, *const u8, usize, i32);
type UnhandledCb = extern "C" fn(*mut c_void, u64, *const u8, usize) -> bool;
type HitTestCb = extern "C" fn(*mut c_void, u64, f64, f64) -> bool;

#[derive(Clone, Copy)]
struct Callback {
    f: UnoCallback,
    ctx: *mut c_void,
}

struct ForeignClass {
    type_index: TypeIndex,
    base: &'static ClassVTable,
    callbacks: [Option<Callback>; SLOT_COUNT],
}

thread_local! {
    static CLASSES: RefCell<Vec<ForeignClass>> = const { RefCell::new(Vec::new()) };
}

/// Registers the foreign class `type_index` (already in the dynamic metadata) over `base`.
pub(crate) fn register(type_index: TypeIndex, base: &'static ClassVTable) {
    CLASSES.with(|classes| {
        classes.borrow_mut().push(ForeignClass {
            type_index,
            base,
            callbacks: [None; SLOT_COUNT],
        })
    });
    uno_element::register_foreign_vtable(build_vtable(type_index, base, &[None; SLOT_COUNT]));
}

/// Stores a slot callback and re-registers the class's vtable so objects created from now on
/// carry the slot. Objects created earlier keep the slots their vtable had.
pub(crate) fn set_callback(
    type_index: TypeIndex,
    slot: u32,
    f: UnoCallback,
    ctx: *mut c_void,
) -> Result<(), i32> {
    let slot = slot as usize;
    if slot == 0 || slot >= SLOT_COUNT {
        return Err(fail(UNO_ERR_INVALID_ARGUMENT, "unknown callback slot"));
    }
    let (base, callbacks) = CLASSES.with(|classes| {
        let mut classes = classes.borrow_mut();
        let class = classes
            .iter_mut()
            .find(|class| class.type_index == type_index)
            .ok_or_else(|| {
                fail(
                    UNO_ERR_INVALID_ARGUMENT,
                    "type is not a registered foreign class",
                )
            })?;
        class.callbacks[slot] = Some(Callback { f, ctx });
        Ok::<_, i32>((class.base, class.callbacks))
    })?;
    // ponytail: one leaked vtable per callback set (process-lifetime classes, bounded by
    // classes x slots); build once from a full callback set if hosts re-set callbacks in a loop.
    uno_element::register_foreign_vtable(build_vtable(type_index, base, &callbacks));
    Ok(())
}

fn build_vtable(
    type_index: TypeIndex,
    base: &'static ClassVTable,
    callbacks: &[Option<Callback>; SLOT_COUNT],
) -> &'static ClassVTable {
    let has = |slot: u32| callbacks[slot as usize].is_some();
    Box::leak(Box::new(ClassVTable {
        type_index,
        base: Some(base),
        measure_override: has(UNO_SLOT_MEASURE_OVERRIDE).then_some(measure_trampoline as _),
        arrange_override: has(UNO_SLOT_ARRANGE_OVERRIDE).then_some(arrange_trampoline as _),
        on_apply_template: has(UNO_SLOT_ON_APPLY_TEMPLATE)
            .then_some(apply_template_trampoline as _),
        on_property_changed: has(UNO_SLOT_ON_PROPERTY_CHANGED)
            .then_some(property_changed_trampoline as _),
        validate_set: has(UNO_SLOT_VALIDATE_SET).then_some(validate_trampoline as _),
        // `for_each_child` and `drain_class_data` are read directly, not chained: inherit them.
        for_each_child: if has(UNO_SLOT_FOR_EACH_CHILD) {
            Some(for_each_child_trampoline)
        } else {
            base.for_each_child
        },
        drain_class_data: base.drain_class_data,
        on_enter_tree: has(UNO_SLOT_ON_ENTER_TREE).then_some(enter_tree_trampoline as _),
        go_to_state_core: has(UNO_SLOT_GO_TO_STATE_CORE).then_some(go_to_state_trampoline as _),
        go_to_element_state_core: has(UNO_SLOT_GO_TO_ELEMENT_STATE_CORE)
            .then_some(go_to_element_state_trampoline as _),
        on_created: has(UNO_SLOT_ON_CREATED).then_some(created_trampoline as _),
        on_launched: has(UNO_SLOT_ON_LAUNCHED).then_some(launched_trampoline as _),
        unhandled_exception: has(UNO_SLOT_UNHANDLED_EXCEPTION).then_some(unhandled_trampoline as _),
        hit_test_local: has(UNO_SLOT_HIT_TEST_LOCAL).then_some(hit_test_trampoline as _),
        ..ClassVTable::EMPTY
    }))
}

/// The nearest foreign class on `type_index`'s chain that fills `slot`: its callback and its
/// base vtable (for chaining base behaviour). Copied out; no borrow outlives the lookup.
fn lookup(type_index: TypeIndex, slot: u32) -> Option<(Callback, &'static ClassVTable)> {
    CLASSES.with(|classes| {
        let classes = classes.borrow();
        std::iter::once(type_index)
            .chain(bases(type_index))
            .find_map(|ty| {
                let class = classes.iter().find(|class| class.type_index == ty)?;
                class.callbacks[slot as usize].map(|cb| (cb, class.base))
            })
    })
}

/// The nearest static class at or above `base`: the class whose behaviour a trampoline chains
/// to before calling C.
// ponytail: a foreign subclass of a foreign class that fills the same chained slot skips its
// foreign base's callback (slots carry no level); thread the level through if hosts nest classes.
fn static_base(base: &'static ClassVTable) -> &'static ClassVTable {
    let mut class = base;
    while class.type_index.0 >= uno_meta::dynamic_metadata::DYNAMIC_BASE {
        match class.base {
            Some(next) => class = next,
            None => break,
        }
    }
    class
}

/// A handle that owns one strong reference for the duration of a callback.
struct TempHandle(u64);

impl TempHandle {
    fn new(object: &DependencyObject) -> Self {
        Self::of(Weak::from_ref(object).upgrade())
    }

    fn of(object: Option<Strong<DependencyObject>>) -> Self {
        match object {
            Some(object) => TempHandle(handles::insert(HandleObject::DependencyObject(object))),
            None => TempHandle(0),
        }
    }
}

impl Drop for TempHandle {
    fn drop(&mut self) {
        if self.0 != 0
            && let Ok(entry) = handles::remove(self.0)
        {
            crate::exports::release_entry(entry);
        }
    }
}

/// Casts the stored callback back to its slot signature.
///
/// # Safety
/// `T` must be the `extern "C"` function pointer type the slot's documentation names; the C
/// caller registered a function of that type cast to `UnoCallback`.
unsafe fn cast<T: Copy>(f: UnoCallback) -> T {
    const { assert!(size_of::<T>() == size_of::<UnoCallback>()) };
    // SAFETY: both are function pointers of the same size; the caller guarantees the original
    // function has signature `T`.
    unsafe { std::mem::transmute_copy(&f) }
}

fn measure_trampoline(object: &DependencyObject, available: SizeF) -> SizeF {
    let Some((cb, _)) = lookup(object.type_index(), UNO_SLOT_MEASURE_OVERRIDE) else {
        return SizeF::default();
    };
    // SAFETY: registered for UNO_SLOT_MEASURE_OVERRIDE, whose signature is `MeasureCb`.
    let f: MeasureCb = unsafe { cast(cb.f) };
    let handle = TempHandle::new(object);
    let (mut width, mut height) = (0.0f64, 0.0f64);
    f(
        cb.ctx,
        handle.0,
        available.width as f64,
        available.height as f64,
        &mut width,
        &mut height,
    );
    SizeF {
        width: width as f32,
        height: height as f32,
    }
}

fn arrange_trampoline(object: &DependencyObject, rect: RectF) -> SizeF {
    let Some((cb, _)) = lookup(object.type_index(), UNO_SLOT_ARRANGE_OVERRIDE) else {
        return SizeF {
            width: rect.width,
            height: rect.height,
        };
    };
    // SAFETY: registered for UNO_SLOT_ARRANGE_OVERRIDE, whose signature is `ArrangeCb`.
    let f: ArrangeCb = unsafe { cast(cb.f) };
    let handle = TempHandle::new(object);
    let (mut width, mut height) = (0.0f64, 0.0f64);
    f(
        cb.ctx,
        handle.0,
        rect.x as f64,
        rect.y as f64,
        rect.width as f64,
        rect.height as f64,
        &mut width,
        &mut height,
    );
    SizeF {
        width: width as f32,
        height: height as f32,
    }
}

fn call_handle_slot(object: &DependencyObject, slot: u32) {
    if let Some((cb, _)) = lookup(object.type_index(), slot) {
        // SAFETY: the slot's documented signature is `HandleCb`.
        let f: HandleCb = unsafe { cast(cb.f) };
        let handle = TempHandle::new(object);
        f(cb.ctx, handle.0);
    }
}

fn apply_template_trampoline(object: &Strong<DependencyObject>) {
    if let Some((_, base)) = lookup(object.type_index(), UNO_SLOT_ON_APPLY_TEMPLATE)
        && let Some(base_hook) = static_base(base).find_on_apply_template()
    {
        base_hook(object);
    }
    call_handle_slot(object, UNO_SLOT_ON_APPLY_TEMPLATE);
}

fn enter_tree_trampoline(object: &Strong<DependencyObject>) {
    if let Some((_, base)) = lookup(object.type_index(), UNO_SLOT_ON_ENTER_TREE)
        && let Some(base_hook) = static_base(base).find_on_enter_tree()
    {
        base_hook(object);
    }
    call_handle_slot(object, UNO_SLOT_ON_ENTER_TREE);
}

fn created_trampoline(object: &Strong<DependencyObject>) {
    if let Some((_, base)) = lookup(object.type_index(), UNO_SLOT_ON_CREATED)
        && let Some(base_hook) = static_base(base).find_on_created()
    {
        base_hook(object);
    }
    call_handle_slot(object, UNO_SLOT_ON_CREATED);
}

fn property_changed_trampoline(object: &DependencyObject, change: &PropertyChange) {
    let Some((cb, base)) = lookup(object.type_index(), UNO_SLOT_ON_PROPERTY_CHANGED) else {
        return;
    };
    if let Some(base_hook) = static_base(base).find_property_changed() {
        base_hook(object, change);
    }
    // SAFETY: registered for UNO_SLOT_ON_PROPERTY_CHANGED, whose signature is `PropertyCb`.
    let f: PropertyCb = unsafe { cast(cb.f) };
    let handle = TempHandle::new(object);
    f(cb.ctx, handle.0, change.property.0);
}

fn validate_trampoline(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    let Some((cb, base)) = lookup(object.type_index(), UNO_SLOT_VALIDATE_SET) else {
        return Ok(());
    };
    let mut class = Some(static_base(base));
    while let Some(current) = class {
        if let Some(validate) = current.validate_set {
            validate(object, property, value)?;
            break;
        }
        class = current.base;
    }
    // SAFETY: registered for UNO_SLOT_VALIDATE_SET, whose signature is `ValidateCb`.
    let f: ValidateCb = unsafe { cast(cb.f) };
    let handle = TempHandle::new(object);
    match f(cb.ctx, handle.0, property.0) {
        0 => Ok(()),
        _ => Err(PropertyError::InvalidValue),
    }
}

extern "C" fn visit_child(visit_ctx: *mut c_void, child: u64) {
    let Ok(child) = handles::get_dependency_object(child) else {
        return;
    };
    // SAFETY: `visit_ctx` is the `&mut &mut dyn FnMut` `for_each_child_trampoline` passed for
    // this call; it is alive and not otherwise borrowed while C runs.
    let visit = unsafe { &mut *visit_ctx.cast::<&mut dyn FnMut(&Strong<DependencyObject>)>() };
    visit(&child);
}

fn for_each_child_trampoline(
    object: &DependencyObject,
    mut visit: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    let Some((cb, _)) = lookup(object.type_index(), UNO_SLOT_FOR_EACH_CHILD) else {
        return;
    };
    // SAFETY: registered for UNO_SLOT_FOR_EACH_CHILD, whose signature is `ForEachChildCb`.
    let f: ForEachChildCb = unsafe { cast(cb.f) };
    let handle = TempHandle::new(object);
    let visit_ctx = (&raw mut visit).cast::<c_void>();
    f(cb.ctx, handle.0, visit_child, visit_ctx);
}

fn go_to_state_trampoline(
    vsm: &Strong<DependencyObject>,
    control: &Strong<DependencyObject>,
    template_root: &Strong<DependencyObject>,
    name: &str,
    group: Option<&Strong<DependencyObject>>,
    state: Option<&Strong<DependencyObject>>,
    use_transitions: bool,
) -> bool {
    let Some((cb, _)) = lookup(vsm.type_index(), UNO_SLOT_GO_TO_STATE_CORE) else {
        return false;
    };
    // SAFETY: registered for UNO_SLOT_GO_TO_STATE_CORE, whose signature is `GoToStateCoreCb`.
    let f: GoToStateCoreCb = unsafe { cast(cb.f) };
    let handles = [
        TempHandle::of(Some(vsm.clone())),
        TempHandle::of(Some(control.clone())),
        TempHandle::of(Some(template_root.clone())),
        TempHandle::of(group.cloned()),
        TempHandle::of(state.cloned()),
    ];
    f(
        cb.ctx,
        handles[0].0,
        handles[1].0,
        handles[2].0,
        name.as_ptr(),
        name.len(),
        handles[3].0,
        handles[4].0,
        use_transitions,
    )
}

fn go_to_element_state_trampoline(
    template_root: &Strong<DependencyObject>,
    control: &Strong<DependencyObject>,
    name: &str,
    use_transitions: bool,
) -> bool {
    let Some((cb, _)) = lookup(
        template_root.type_index(),
        UNO_SLOT_GO_TO_ELEMENT_STATE_CORE,
    ) else {
        return false;
    };
    // SAFETY: registered for UNO_SLOT_GO_TO_ELEMENT_STATE_CORE (`GoToElementStateCoreCb`).
    let f: GoToElementStateCoreCb = unsafe { cast(cb.f) };
    let root = TempHandle::of(Some(template_root.clone()));
    let control = TempHandle::of(Some(control.clone()));
    f(
        cb.ctx,
        root.0,
        control.0,
        name.as_ptr(),
        name.len(),
        use_transitions,
    )
}

fn launched_trampoline(object: &DependencyObject, args: &mut LaunchActivatedEventArgs) {
    let Some((cb, _)) = lookup(object.type_index(), UNO_SLOT_ON_LAUNCHED) else {
        return;
    };
    // SAFETY: registered for UNO_SLOT_ON_LAUNCHED, whose signature is `LaunchedCb`.
    let f: LaunchedCb = unsafe { cast(cb.f) };
    let handle = TempHandle::new(object);
    let arguments = args.arguments.clone();
    f(
        cb.ctx,
        handle.0,
        arguments.as_ptr(),
        arguments.len(),
        args.kind,
    );
}

fn unhandled_trampoline(object: &DependencyObject, args: &mut UnhandledExceptionEventArgs) {
    let Some((cb, _)) = lookup(object.type_index(), UNO_SLOT_UNHANDLED_EXCEPTION) else {
        return;
    };
    // SAFETY: registered for UNO_SLOT_UNHANDLED_EXCEPTION, whose signature is `UnhandledCb`.
    let f: UnhandledCb = unsafe { cast(cb.f) };
    let handle = TempHandle::new(object);
    let message = args.message.clone();
    if f(cb.ctx, handle.0, message.as_ptr(), message.len()) {
        args.handled = true;
    }
}

fn hit_test_trampoline(object: &DependencyObject, point: PointF) -> bool {
    let Some((cb, _)) = lookup(object.type_index(), UNO_SLOT_HIT_TEST_LOCAL) else {
        return false;
    };
    // SAFETY: registered for UNO_SLOT_HIT_TEST_LOCAL, whose signature is `HitTestCb`.
    let f: HitTestCb = unsafe { cast(cb.f) };
    let handle = TempHandle::new(object);
    f(cb.ctx, handle.0, point.x as f64, point.y as f64)
}

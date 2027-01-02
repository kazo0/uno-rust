//! `DependencyObject`: the object every XAML type derives from (OBJM-03, OBJM-09).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DependencyObject.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/depends.cpp
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//! Implements: Microsoft.UI.Xaml.DependencyObject
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs
//!
//! One non-generic struct holds the object's type index, its class vtable, the sparse
//! property store, the `RegisterPropertyChangedCallback` observer list and an optional
//! type-erased `class_data` slot for derived-class state (D-08 collapses WinUI's core
//! `CDependencyObject` and DXaml `DependencyObject` into this one type). Every interior cell is
//! borrowed for a single statement or helper that returns before any callout; no borrow is
//! held across a callback (ADR 0003, ARCHITECTURE §7.7 rule 5).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::Rc;

use smallvec::SmallVec;
use uno_base::{Owner, Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};

use crate::class_vtable::ClassVTable;
use crate::dependency_property::PropertyChange;
use crate::expression::PropertyExpression;
use crate::handler_nesting::{self, Listener};
use crate::property_system::Entry;
use crate::value::Value;

/// `RegisterPropertyChangedCallback` observer: a C-ABI callback plus its context pointer.
///
/// The callback runs after the store mutation and every metadata/vtable callback, with no
/// borrow held. `sender` and `change` stay valid only for the duration of the call.
pub type PropertyChangedCallbackFn =
    extern "C" fn(ctx: *mut c_void, sender: *const DependencyObject, change: *const PropertyChange);

/// Observer property that matches every property of the object (`Brush.RegisterInvalidateRender`
/// in Uno: one observer for any change of a shared brush). Never a real property index.
pub const ANY_PROPERTY: PropertyIndex = PropertyIndex(u32::MAX);

/// Result of `ReadLocalValue` (PropertySystem.cpp:1455).
#[derive(Clone, Debug, PartialEq)]
pub enum LocalValue {
    /// No local value is set (the value comes from a style, the default, or an animation over
    /// one of those).
    Unset,
    /// The property is template-bound (WinUI's `isTemplateBound` out parameter).
    TemplateBound,
    /// The local value.
    Value(Value),
}

#[derive(Clone, Copy)]
pub(crate) struct Observer {
    pub(crate) token: u64,
    pub(crate) property: PropertyIndex,
    pub(crate) callback: PropertyChangedCallbackFn,
    pub(crate) ctx: *mut c_void,
    pub(crate) listener: Listener,
}

thread_local! {
    static NEXT_TOKEN: Cell<u64> = const { Cell::new(1) };
}

#[cfg(debug_assertions)]
thread_local! {
    /// The closures of the accessors that run, and the state that the innermost one has.
    static OPEN_ACCESSORS: Cell<(u32, &'static str)> = const { Cell::new((0, "")) };
}

/// Counts a closure of an accessor while it runs. Only in debug builds: every handler looks at the
/// count ([`handler_nesting::enter`]), because code of the app may come back to the same object.
#[cfg(debug_assertions)]
struct OpenAccessor {
    outer: (u32, &'static str),
}

#[cfg(debug_assertions)]
impl OpenAccessor {
    fn new(state: &'static str) -> Self {
        let outer = OPEN_ACCESSORS.get();
        OPEN_ACCESSORS.set((outer.0 + 1, state));
        OpenAccessor { outer }
    }
}

#[cfg(debug_assertions)]
impl Drop for OpenAccessor {
    fn drop(&mut self) {
        OPEN_ACCESSORS.set(self.outer);
    }
}

/// The state that an accessor has borrowed right now on this thread.
#[cfg(debug_assertions)]
pub(crate) fn open_accessor() -> Option<&'static str> {
    let (count, state) = OPEN_ACCESSORS.get();
    (count > 0).then_some(state)
}

/// A dependency object: a type index, a class vtable, a sparse property store, observers and
/// class-specific state. Referenced everywhere through `Strong<DependencyObject>`.
pub struct DependencyObject {
    pub(crate) type_index: TypeIndex,
    pub(crate) class: &'static ClassVTable,
    pub(crate) store: RefCell<SmallVec<[(PropertyIndex, Entry); 4]>>,
    pub(crate) observers: RefCell<Vec<Observer>>,
    pub(crate) class_data: RefCell<Option<Box<dyn Any>>>,
    /// Per-object event handler list (WinUI `CUIElement::m_pEventList`), type-erased so the
    /// element crate owns the record type. Kept apart from `class_data` because every element
    /// class carries it whatever its own class data is. Dropped in `drain_owned`, after the
    /// store and class data, outside every borrow (handler `release` callbacks run there).
    event_list: RefCell<Option<Box<dyn Any>>>,
    /// Per-object layout state (WinUI `CUIElement::m_pLayoutStorage`), type-erased so the
    /// element crate owns the `LayoutStorage` type. Kept apart from `class_data` because every
    /// element carries layout state whatever its own class data is.
    layout_state: RefCell<Option<Box<dyn Any>>>,
    /// Per-object render state (plan 03-12: the element's composition visual and render-dirty
    /// flag, Uno's `UIElement._visual`), type-erased so the element crate owns the type. Kept
    /// apart from `layout_state` and `class_data` for the same reasons.
    render_state: RefCell<Option<Box<dyn Any>>>,
    /// Per-object style application state (plan 04-08: the explicit/implicit/built-in style
    /// applications recorded on an element, type-erased so `uno-styling` owns the type). Kept
    /// apart from `class_data` because every element class may carry its own class data.
    style_state: RefCell<Option<Box<dyn Any>>>,
    /// Per-object property expressions (F-1): one expression per property (ThemeResource,
    /// TemplateBinding, Binding). See `crate::expression`; a local write or clear detaches it.
    pub(crate) expressions: RefCell<BTreeMap<PropertyIndex, Rc<dyn PropertyExpression>>>,
    /// Per-object effective theme and theme-walk guard (`CDependencyObject::m_theme` and
    /// `fIsProcessingThemeWalk`): not a dependency property value. See `crate::theming`.
    pub(crate) theme: RefCell<crate::theming::ThemeState>,
    /// One parent pointer per object (ARCHITECTURE §2): weak so a parent owns its children
    /// without a cycle. Framework-internal, not part of the projected API.
    parent: RefCell<Option<Weak<DependencyObject>>>,
    /// What the visual sync and the record walk still have to look at; see
    /// [`crate::visual_sync`].
    pub(crate) visual_dirty: Cell<u8>,
}

impl DependencyObject {
    /// Allocates an object of `type_index` using `class` for its overrides. `type_index` may
    /// be a runtime-registered dynamic type whose base chain ends in the class `class` models.
    pub fn with_type(type_index: TypeIndex, class: &'static ClassVTable) -> Strong<DependencyObject> {
        let object = Strong::new(DependencyObject {
            type_index,
            class,
            store: RefCell::new(SmallVec::new()),
            observers: RefCell::new(Vec::new()),
            class_data: RefCell::new(None),
            event_list: RefCell::new(None),
            layout_state: RefCell::new(None),
            render_state: RefCell::new(None),
            style_state: RefCell::new(None),
            expressions: RefCell::new(BTreeMap::new()),
            theme: RefCell::new(crate::theming::ThemeState::default()),
            parent: RefCell::new(None),
            visual_dirty: Cell::new(crate::visual_sync::ALL),
        });
        // Per-object construction hook (e.g. FrameworkElement registering its theme listener).
        if let Some(on_created) = class.find_on_created() {
            on_created(&object);
        }
        object
    }

    /// The object's parent, upgraded from the weak link, or `None` when it has no parent or
    /// the parent has been released.
    ///
    /// Framework-internal (`CDependencyObject::GetParent`): not part of the projected API.
    pub fn parent(&self) -> Option<Strong<DependencyObject>> {
        self.parent.borrow().as_ref().and_then(Weak::upgrade)
    }

    /// Sets or clears the object's parent link (`CDependencyObject::SetParent`).
    ///
    /// Framework-internal, not part of the projected API: tree operations (`UIElementCollection`
    /// and `ContentControl`/`UserControl` content changes) call this; app code does not.
    ///
    /// A move that changes the parent re-evaluates the inherited properties the old or new
    /// ancestor chain sets, and fires change callouts on the object and its descendants whose
    /// effective inherited value changed (Uno's parent-change propagation; WinUI inherits
    /// lazily on read, so the callouts are the observable difference).
    pub fn set_parent(&self, parent: Option<&Strong<DependencyObject>>) {
        let old_parent = self.parent();
        let unchanged = match (&old_parent, parent) {
            (Some(old), Some(new)) => old.ptr_eq(new),
            (None, None) => true,
            _ => false,
        };
        if unchanged {
            *self.parent.borrow_mut() = parent.map(Strong::downgrade);
            return;
        }
        let mut candidates =
            crate::inherited_properties::inherited_properties_set_on_chain(old_parent.as_ref());
        candidates.extend(
            crate::inherited_properties::inherited_properties_set_on_chain(parent),
        );
        candidates.sort_unstable();
        candidates.dedup();
        let snapshot = (!candidates.is_empty()).then(|| {
            crate::inherited_properties::snapshot_parent_change(self, &candidates)
        });
        *self.parent.borrow_mut() = parent.map(Strong::downgrade);
        crate::visual_sync::on_parent_changed(self, old_parent.as_ref(), parent);
        if let Some(snapshot) = snapshot {
            crate::inherited_properties::apply_parent_change(self, snapshot);
        }
    }

    /// Allocates an object of the vtable's own type index.
    pub fn new(class: &'static ClassVTable) -> Strong<DependencyObject> {
        Self::with_type(class.type_index, class)
    }

    /// The object's API-model type index.
    pub fn type_index(&self) -> TypeIndex {
        self.type_index
    }

    /// The object's class vtable.
    pub fn class(&self) -> &'static ClassVTable {
        self.class
    }

    /// Replaces the class-specific state slot.
    pub fn set_class_data<T: Any>(&self, data: T) {
        *self.class_data.borrow_mut() = Some(Box::new(data));
    }

    /// Whether the class-specific state slot holds a value (of any type).
    pub fn has_class_data(&self) -> bool {
        self.class_data.borrow().is_some()
    }

    /// Runs `f` with the class-specific state if it is present and of type `T`.
    pub fn class_data<T: Any, R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let data = self.class_data.borrow();
        data.as_ref()?.downcast_ref::<T>().map(f)
    }

    /// Runs `f` with a mutable reference to the class-specific state if present.
    pub fn class_data_mut<T: Any, R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let mut data = self.class_data.borrow_mut();
        data.as_mut()?.downcast_mut::<T>().map(f)
    }

    /// Runs `f` with the object's event list, creating a default one when absent.
    ///
    /// Framework-internal (`CUIElement::m_pEventList`). `f` must not call back into app code:
    /// the list is borrowed for the duration of the call.
    pub fn with_event_list<T: Any + Default, R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let mut slot = self.event_list.borrow_mut();
        let list = slot.get_or_insert_with(|| Box::new(T::default()));
        list.downcast_mut::<T>().map(f)
    }

    /// Runs `f` with the object's event list if one exists and is of type `T`.
    pub fn event_list<T: Any, R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let mut slot = self.event_list.borrow_mut();
        slot.as_mut()?.downcast_mut::<T>().map(f)
    }

    /// Runs `f` with the object's layout state, creating a default one when absent. The borrow
    /// is held only for `f`: never call class override code inside it (ADR 0003).
    pub fn with_layout_storage<T: Any + Default, R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let mut slot = self.layout_state.borrow_mut();
        let entry = slot.get_or_insert_with(|| Box::new(T::default()));
        if entry.downcast_ref::<T>().is_none() {
            *entry = Box::new(T::default());
        }
        let value = entry
            .downcast_mut::<T>()
            .expect("layout state was just created with type T");
        f(value)
    }

    /// Runs `f` with the object's layout state if one exists and is of type `T`.
    pub fn layout_storage<T: Any, R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let slot = self.layout_state.borrow();
        slot.as_ref()?.downcast_ref::<T>().map(f)
    }

    /// Runs `f` with the object's render state, creating a default one when absent. The borrow
    /// is held only for `f`: never call class override code inside it (ADR 0003).
    pub fn with_render_state<T: Any + Default, R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let mut slot = self.render_state.borrow_mut();
        let entry = slot.get_or_insert_with(|| Box::new(T::default()));
        if entry.downcast_ref::<T>().is_none() {
            *entry = Box::new(T::default());
        }
        let value = entry
            .downcast_mut::<T>()
            .expect("render state was just created with type T");
        f(value)
    }

    /// Runs `f` with the object's style application state, creating a default one when absent.
    /// The borrow is held only for `f`: never call class override code inside it (ADR 0003).
    pub fn with_style_state<T: Any + Default, R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let mut slot = self.style_state.borrow_mut();
        let entry = slot.get_or_insert_with(|| Box::new(T::default()));
        if entry.downcast_ref::<T>().is_none() {
            *entry = Box::new(T::default());
        }
        let value = entry
            .downcast_mut::<T>()
            .expect("style state was just created with type T");
        f(value)
    }

    /// Runs `f` with the object's style application state if one exists and is of type `T`.
    pub fn style_state<T: Any, R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let slot = self.style_state.borrow();
        slot.as_ref()?.downcast_ref::<T>().map(f)
    }

    /// Runs `f` with a mutable reference to the object's style application state if present.
    pub fn style_state_mut<T: Any, R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let mut slot = self.style_state.borrow_mut();
        slot.as_mut()?.downcast_mut::<T>().map(f)
    }

    /// Runs `f` with the object's render state if one exists and is of type `T`.
    pub fn render_state<T: Any, R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let slot = self.render_state.borrow();
        slot.as_ref()?.downcast_ref::<T>().map(f)
    }

    /// Runs `f` with a mutable reference to the object's render state if present.
    pub fn render_state_mut<T: Any, R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        #[cfg(debug_assertions)]
        let _open = OpenAccessor::new(std::any::type_name::<T>());
        let mut slot = self.render_state.borrow_mut();
        slot.as_mut()?.downcast_mut::<T>().map(f)
    }

    /// Registers a property-changed observer on `property` (or on every property with
    /// [`ANY_PROPERTY`]) and returns its token.
    ///
    /// Observers fire in registration order for their property, after the property's metadata
    /// callback and the class vtable's `on_property_changed`. The dispatch iterates a snapshot
    /// of the list, so registering or unregistering during a callback is safe: a new observer
    /// starts firing from the next change, and a removed one stops.
    pub fn register_property_changed_callback(
        &self,
        property: PropertyIndex,
        callback: PropertyChangedCallbackFn,
        ctx: *mut c_void,
    ) -> u64 {
        self.register_observer(property, callback, ctx, Listener::App)
    }

    /// [`Self::register_property_changed_callback`] for a listener that belongs to the port: the
    /// guard against endless handlers leaves it out only at its hard limit.
    pub fn register_framework_callback(
        &self,
        property: PropertyIndex,
        callback: PropertyChangedCallbackFn,
        ctx: *mut c_void,
    ) -> u64 {
        self.register_observer(property, callback, ctx, Listener::Framework)
    }

    fn register_observer(
        &self,
        property: PropertyIndex,
        callback: PropertyChangedCallbackFn,
        ctx: *mut c_void,
        listener: Listener,
    ) -> u64 {
        // Every callback is registered before it runs, mostly from a place higher up on the stack.
        handler_nesting::note_stack_top();
        let token = NEXT_TOKEN.with(|c| {
            let token = c.get();
            c.set(token.wrapping_add(1));
            token
        });
        self.observers.borrow_mut().push(Observer {
            token,
            property,
            callback,
            ctx,
            listener,
        });
        token
    }

    /// Removes the observer registered for `property` under `token`.
    pub fn unregister_property_changed_callback(&self, property: PropertyIndex, token: u64) {
        self.observers
            .borrow_mut()
            .retain(|o| !(o.token == token && o.property == property));
    }

    /// Test diagnostics: observers registered for `property`.
    pub fn property_changed_callback_count(&self, property: PropertyIndex) -> usize {
        self.observers
            .borrow()
            .iter()
            .filter(|o| o.property == property)
            .count()
    }
}

impl Owner for DependencyObject {
    /// Moves every owned strong reference out for the iterative release loop. Runs only when
    /// the last strong reference has gone, so the store and class data may be taken.
    fn drain_owned(&self, out: &mut Vec<Strong<DependencyObject>>) {
        let entries: Vec<(PropertyIndex, Entry)> = self.store.borrow_mut().drain(..).collect();
        for (_, entry) in entries {
            for value in entry.into_values() {
                if let Value::Object(object) = value {
                    out.push(object);
                }
            }
            // Other values drop here, outside the store borrow; a Foreign release callback may
            // re-enter the core.
        }
        // An app subclass can inherit its base's storage (for example Panel.Children)
        // without supplying a drain hook. Keep those children on the same release worklist.
        let mut classes = std::iter::successors(Some(self.class), |class| class.base);
        if let Some(drain) = classes.find_map(|class| class.drain_class_data) {
            drain(self, out);
        }
        let data = self.class_data.borrow_mut().take();
        drop(data);
        let layout = self.layout_state.borrow_mut().take();
        drop(layout);
        let render = self.render_state.borrow_mut().take();
        drop(render);
        let style = self.style_state.borrow_mut().take();
        drop(style);
        let expressions = std::mem::take(&mut *self.expressions.borrow_mut());
        drop(expressions);
        // Handler records drop last, outside the borrow: their `release` callbacks may re-enter.
        let events = self.event_list.borrow_mut().take();
        drop(events);
    }
}

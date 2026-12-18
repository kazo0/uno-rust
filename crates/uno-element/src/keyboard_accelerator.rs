//! `Microsoft.UI.Xaml.Input.KeyboardAccelerator`: the accelerator object, its collection and the
//! two event-args types (TREE-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/input/CKeyboardAccelerator.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/KeyboardAccelerator_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/CKeyboardAccelerator.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/CKeyboardAcceleratorCollection.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/KeyboardAccelerator/KeyboardAccelerator.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/KeyboardAccelerator/KeyboardAccelerator.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/KeyboardAccelerator/KeyboardAccelerator.partial.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/KeyboardAccelerator/KeyboardAcceleratorCollection.h.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/KeyboardAccelerator/KeyboardAcceleratorInvokedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/ProcessKeyboardAcceleratorEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Input.KeyboardAccelerator, Microsoft.UI.Xaml.Input.KeyboardAcceleratorCollection, Microsoft.UI.Xaml.Input.KeyboardAcceleratorInvokedEventArgs, Microsoft.UI.Xaml.Input.ProcessKeyboardAcceleratorEventArgs
//!
//! `KeyboardAccelerator` is a `DependencyObject` with `Key`, `Modifiers`, `IsEnabled` (default
//! true, `CKeyboardAccelerator.h:69`) and `ScopeOwner`, plus the `Invoked` event. Its handlers use
//! the project's direct-event shape (`RoutedEventHandlerFn`, with the typed args in the
//! `RoutedEventArgs` payload slot) like `VisualStateGroup` and `ImageBrush`.
//!
//! `KeyboardAcceleratorCollection` is the value of `UIElement.KeyboardAccelerators`: a
//! `DependencyObject` whose `class_data` holds the items in insertion order, created on first
//! access and stored in the property (`UIElement.GetDefaultValue2`, `UIElement.cs:231-236`). The
//! collection's parent link is the element that owns it, so the search reaches the owner from the
//! collection (`collection->GetParentInternal`, `KeyboardAcceleratorUtility.cpp`).
//!
//! Tooltips (`CKeyboardAccelerator::EnterImpl`, `KeyboardAccelerator.mux.cs`) and accelerator
//! string representations (`KeyboardAccelerator_Partial.cpp` `GetStringRepresentation`) are
//! control-phase work.

use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_KEYBOARDACCELERATOR_INVOKED, PROP_KEYBOARDACCELERATOR_ISENABLED,
    PROP_KEYBOARDACCELERATOR_KEY, PROP_KEYBOARDACCELERATOR_MODIFIERS,
    PROP_KEYBOARDACCELERATOR_SCOPEOWNER, TYPE_KEYBOARDACCELERATOR,
    TYPE_KEYBOARDACCELERATORCOLLECTION,
};
use uno_props::events::{self, EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
use uno_props::{ClassVTable, DependencyObject, PropertyError, RoutedEventArgs, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::observable_vector::CollectionError;

pub(crate) static KEYBOARD_ACCELERATOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_KEYBOARDACCELERATOR),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_keyboard_accelerator),
    default_value: Some(keyboard_accelerator_default_value),
    ..ClassVTable::EMPTY
};

fn create_keyboard_accelerator(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &KEYBOARD_ACCELERATOR_VTABLE)
}

/// `CKeyboardAccelerator::m_isEnabled = true` (`CKeyboardAccelerator.h:69`); the model's
/// `IsEnabled` default is `Zero`, so the class hook supplies the upstream default.
fn keyboard_accelerator_default_value(
    _object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    (property == PropertyIndex(PROP_KEYBOARDACCELERATOR_ISENABLED)).then_some(Value::Bool(true))
}

/// The items of one `KeyboardAcceleratorCollection`, in insertion order.
#[derive(Default)]
struct KeyboardAcceleratorCollectionData {
    items: Vec<Strong<DependencyObject>>,
}

pub(crate) static KEYBOARD_ACCELERATOR_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_KEYBOARDACCELERATORCOLLECTION),
    create: Some(create_keyboard_accelerator_collection),
    drain_class_data: Some(drain_keyboard_accelerator_collection),
    ..ClassVTable::EMPTY
};

fn create_keyboard_accelerator_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    let collection =
        DependencyObject::with_type(type_index, &KEYBOARD_ACCELERATOR_COLLECTION_VTABLE);
    collection.set_class_data(KeyboardAcceleratorCollectionData::default());
    collection
}

fn drain_keyboard_accelerator_collection(
    collection: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    collection.class_data_mut::<KeyboardAcceleratorCollectionData, _>(|data| {
        out.append(&mut data.items);
    });
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

/// Entry points for `Microsoft.UI.Xaml.Input.KeyboardAccelerator`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct KeyboardAccelerator;

impl KeyboardAccelerator {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &KEYBOARD_ACCELERATOR_VTABLE
    }

    /// Creates an accelerator (`Key` = `None`, `Modifiers` = `None`, `IsEnabled` = true,
    /// `ScopeOwner` = null).
    pub fn create() -> Strong<DependencyObject> {
        create_keyboard_accelerator(TypeIndex(TYPE_KEYBOARDACCELERATOR))
    }

    /// Whether `object` is a `KeyboardAccelerator`.
    pub fn is_keyboard_accelerator(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_KEYBOARDACCELERATOR), object.type_index())
    }

    /// `KeyboardAccelerator.IsEnabled` (default true).
    pub fn is_enabled(accelerator: &DependencyObject) -> bool {
        matches!(
            accelerator.get_value(PropertyIndex(PROP_KEYBOARDACCELERATOR_ISENABLED)),
            Value::Bool(true)
        )
    }

    /// Sets `KeyboardAccelerator.IsEnabled`.
    pub fn set_is_enabled(
        accelerator: &DependencyObject,
        enabled: bool,
    ) -> Result<(), PropertyError> {
        accelerator.set_value(
            PropertyIndex(PROP_KEYBOARDACCELERATOR_ISENABLED),
            Value::Bool(enabled),
        )
    }

    /// `KeyboardAccelerator.Key` (`Windows.System.VirtualKey`; `0` is `None`).
    pub fn key(accelerator: &DependencyObject) -> u32 {
        match accelerator.get_value(PropertyIndex(PROP_KEYBOARDACCELERATOR_KEY)) {
            Value::Enum(key) => key as u32,
            _ => 0,
        }
    }

    /// Sets `KeyboardAccelerator.Key`.
    pub fn set_key(accelerator: &DependencyObject, key: u32) -> Result<(), PropertyError> {
        accelerator.set_value(
            PropertyIndex(PROP_KEYBOARDACCELERATOR_KEY),
            Value::Enum(i64::from(key)),
        )
    }

    /// `KeyboardAccelerator.Modifiers` (`Windows.System.VirtualKeyModifiers` bits).
    pub fn modifiers(accelerator: &DependencyObject) -> u32 {
        match accelerator.get_value(PropertyIndex(PROP_KEYBOARDACCELERATOR_MODIFIERS)) {
            Value::Enum(modifiers) => modifiers as u32,
            _ => 0,
        }
    }

    /// Sets `KeyboardAccelerator.Modifiers`.
    pub fn set_modifiers(
        accelerator: &DependencyObject,
        modifiers: u32,
    ) -> Result<(), PropertyError> {
        accelerator.set_value(
            PropertyIndex(PROP_KEYBOARDACCELERATOR_MODIFIERS),
            Value::Enum(i64::from(modifiers)),
        )
    }

    /// `KeyboardAccelerator.ScopeOwner`; `None` means the accelerator is global to its root.
    pub fn scope_owner(accelerator: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match accelerator.get_value(PropertyIndex(PROP_KEYBOARDACCELERATOR_SCOPEOWNER)) {
            Value::Object(owner) => Some(owner),
            _ => None,
        }
    }

    /// Sets `KeyboardAccelerator.ScopeOwner`.
    pub fn set_scope_owner(
        accelerator: &DependencyObject,
        owner: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match owner {
            Some(owner) => Value::Object(owner.clone()),
            None => Value::Null,
        };
        accelerator.set_value(PropertyIndex(PROP_KEYBOARDACCELERATOR_SCOPEOWNER), value)
    }

    /// `KeyboardAccelerator.Invoked += handler`. `sender` is the accelerator; the args are the
    /// `KeyboardAcceleratorInvokedEventArgs` payload of `args`.
    pub fn add_invoked_handler(
        accelerator: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        events::add_handler_record(
            accelerator,
            EventIndex(EVENT_KEYBOARDACCELERATOR_INVOKED),
            handler,
            ctx,
            release,
            false,
        )
    }

    /// Removes a handler added by [`Self::add_invoked_handler`].
    pub fn remove_handler(accelerator: &DependencyObject, token: HandlerToken) -> bool {
        events::remove_handler_record(accelerator, token).is_some()
    }
}

/// `KeyboardAccelerator_Partial.cpp RaiseKeyboardAcceleratorInvoked`: raises `Invoked` with the
/// owner `element` and the accelerator, and returns whether the handler marked it handled. An
/// unhandled `Invoked` falls through to the parent element's automation action
/// (`KeyboardAutomationInvoker::InvokeAutomationAction`, e.g. `Button.Click`); no automation peer
/// exists in this phase, so that step contributes nothing until the control phase.
pub(crate) fn raise_keyboard_accelerator_invoked(
    accelerator: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(accelerator.clone()));
    args.set_payload(KeyboardAcceleratorInvokedEventArgs::new(
        element.clone(),
        accelerator.clone(),
    ));
    let routed_handled = events::raise_direct_event(
        accelerator,
        EventIndex(EVENT_KEYBOARDACCELERATOR_INVOKED),
        &mut args,
    );
    let handled = args
        .payload::<KeyboardAcceleratorInvokedEventArgs>()
        .is_some_and(KeyboardAcceleratorInvokedEventArgs::handled);
    handled || routed_handled
}

/// Entry points for `Microsoft.UI.Xaml.Input.KeyboardAcceleratorCollection`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct KeyboardAcceleratorCollection;

impl KeyboardAcceleratorCollection {
    /// The class vtable.
    pub const fn class_vtable() -> &'static ClassVTable {
        &KEYBOARD_ACCELERATOR_COLLECTION_VTABLE
    }

    /// Creates an empty collection.
    pub fn create() -> Strong<DependencyObject> {
        create_keyboard_accelerator_collection(TypeIndex(TYPE_KEYBOARDACCELERATORCOLLECTION))
    }

    /// Whether `object` is a `KeyboardAcceleratorCollection`.
    pub fn is_collection(object: &DependencyObject) -> bool {
        is_assignable_from(
            TypeIndex(TYPE_KEYBOARDACCELERATORCOLLECTION),
            object.type_index(),
        )
    }

    /// Appends `accelerator`; a non-`KeyboardAccelerator` object is rejected.
    pub fn add(
        collection: &Strong<DependencyObject>,
        accelerator: &Strong<DependencyObject>,
    ) -> Result<(), CollectionError> {
        if !KeyboardAccelerator::is_keyboard_accelerator(accelerator) {
            return Err(CollectionError::TypeMismatch);
        }
        collection
            .class_data_mut::<KeyboardAcceleratorCollectionData, _>(|data| {
                data.items.push(accelerator.clone());
            })
            .ok_or(CollectionError::TypeMismatch)
    }

    /// Removes the first item equal to `accelerator`, returning whether one was removed.
    pub fn remove(collection: &DependencyObject, accelerator: &DependencyObject) -> bool {
        let ptr = address(accelerator);
        let Some(index) = collection
            .class_data::<KeyboardAcceleratorCollectionData, _>(|data| {
                data.items
                    .iter()
                    .position(|item| address(item) == ptr)
            })
            .flatten()
        else {
            return false;
        };
        collection
            .class_data_mut::<KeyboardAcceleratorCollectionData, _>(|data| {
                data.items.remove(index);
            })
            .is_some()
    }

    /// Removes every item.
    pub fn clear(collection: &DependencyObject) {
        collection.class_data_mut::<KeyboardAcceleratorCollectionData, _>(|data| {
            data.items.clear();
        });
    }

    /// The number of accelerators in the collection.
    pub fn len(collection: &DependencyObject) -> usize {
        collection
            .class_data::<KeyboardAcceleratorCollectionData, _>(|data| data.items.len())
            .unwrap_or(0)
    }

    /// The accelerator at `index`, or `None` when out of range.
    pub fn get(collection: &DependencyObject, index: usize) -> Option<Strong<DependencyObject>> {
        collection
            .class_data::<KeyboardAcceleratorCollectionData, _>(|data| data.items.get(index).cloned())
            .flatten()
    }

    /// A snapshot of the collection's accelerators in order. The search uses this so an `Invoked`
    /// handler that removes or adds an accelerator never runs under a borrow and the change is
    /// visible on the next key (T-05-41, ADR 0003).
    pub fn items(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        collection
            .class_data::<KeyboardAcceleratorCollectionData, _>(|data| data.items.clone())
            .unwrap_or_default()
    }
}

/// `Microsoft.UI.Xaml.Input.KeyboardAcceleratorInvokedEventArgs`: the payload of
/// `KeyboardAccelerator.Invoked`.
#[derive(Clone)]
pub struct KeyboardAcceleratorInvokedEventArgs {
    element: Strong<DependencyObject>,
    keyboard_accelerator: Strong<DependencyObject>,
    handled: bool,
}

impl KeyboardAcceleratorInvokedEventArgs {
    /// Builds the args for one `Invoked` raise: the element that owns the accelerator and the
    /// accelerator itself.
    pub fn new(
        element: Strong<DependencyObject>,
        keyboard_accelerator: Strong<DependencyObject>,
    ) -> Self {
        KeyboardAcceleratorInvokedEventArgs {
            element,
            keyboard_accelerator,
            handled: false,
        }
    }

    /// `KeyboardAcceleratorInvokedEventArgs.Element`: the element whose collection holds the
    /// accelerator.
    pub fn element(&self) -> Option<&Strong<DependencyObject>> {
        Some(&self.element)
    }

    /// `KeyboardAcceleratorInvokedEventArgs.KeyboardAccelerator`.
    pub fn keyboard_accelerator(&self) -> Option<&Strong<DependencyObject>> {
        Some(&self.keyboard_accelerator)
    }

    /// `KeyboardAcceleratorInvokedEventArgs.Handled`.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `Handled`; marking it handled makes the key handled and stops further accelerator
    /// processing.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }
}

/// `Microsoft.UI.Xaml.Input.ProcessKeyboardAcceleratorEventArgs`: the payload of
/// `UIElement.ProcessKeyboardAccelerators` and the argument of `TryInvokeKeyboardAccelerator`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessKeyboardAcceleratorEventArgs {
    key: u32,
    modifiers: u32,
    handled: bool,
    handled_should_not_impede_text_input: bool,
}

impl ProcessKeyboardAcceleratorEventArgs {
    /// Builds the args for one key with its `Windows.System.VirtualKeyModifiers` bits.
    pub fn new(key: u32, modifiers: u32) -> Self {
        ProcessKeyboardAcceleratorEventArgs {
            key,
            modifiers,
            handled: false,
            handled_should_not_impede_text_input: false,
        }
    }

    /// `ProcessKeyboardAcceleratorEventArgs.Key`.
    pub fn key(&self) -> u32 {
        self.key
    }

    /// `ProcessKeyboardAcceleratorEventArgs.Modifiers`.
    pub fn modifiers(&self) -> u32 {
        self.modifiers
    }

    /// `ProcessKeyboardAcceleratorEventArgs.Handled`.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `Handled`; marking it handled stops accelerator processing for the key.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }

    /// `ProcessKeyboardAcceleratorEventArgs.HandledShouldNotImpedeTextInput` (internal in WinUI).
    pub fn handled_should_not_impede_text_input(&self) -> bool {
        self.handled_should_not_impede_text_input
    }

    /// Sets `HandledShouldNotImpedeTextInput`.
    pub fn set_handled_should_not_impede_text_input(&mut self, value: bool) {
        self.handled_should_not_impede_text_input = value;
    }
}

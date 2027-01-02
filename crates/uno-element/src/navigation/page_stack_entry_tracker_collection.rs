//! `PageStackEntryTrackerCollection`: the `BackStack`/`ForwardStack` vector that keeps the
//! Frame's navigation history consistent when an app edits it (APP-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PageStackEntryTrackerCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationHistory.cpp
//!     (`OnPageStackChanging` :525, `OnPageStackChanged` :607)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Navigation/PageStackEntryTrackerCollection.cs
//!
//! WinUI's tracker collection validates each app edit before mutating (`OnPageStackChanging`:
//! no edit while a navigation is pending; an entry may not be owned by another frame), clears
//! the frame pointer on entries it removes, sets it on entries it inserts, and updates the
//! frame's `CanGoBack`/`CanGoForward`/`BackStackDepth` (`OnPageStackChanged`). Internal stack
//! edits made by `CommitNavigation` bypass those notifications (`*Internal` methods).
//!
//! The object is an internal `DependencyObjectCollection` subclass: its class data holds one
//! non-generic [`ObservableVector`] plus the owning frame (weak) and which stack it is. The
//! `collection` vtable hook exposes a [`CollectionSource`] wrapper that performs the same
//! validation for binding indexer writes.

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAME_BACKSTACKDEPTH, PROP_FRAME_CANGOBACK, PROP_FRAME_CANGOFORWARD,
    TYPE_DEPENDENCYOBJECTCOLLECTION,
};
use uno_props::{ClassVTable, CollectionChange, CollectionSource, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::navigation::page_stack_entry::{PageStackEntry, is_page_stack_entry};
use crate::navigation::NavigationError;
use crate::observable_vector::{CollectionError, ObservableVector, VectorChangedFn};

/// State shared by the collection object and its [`CollectionSource`] wrapper.
struct TrackerState {
    vector: Rc<ObservableVector>,
    frame: Weak<DependencyObject>,
    is_back_stack: bool,
}

impl TrackerState {
    fn frame(&self) -> Option<Strong<DependencyObject>> {
        self.frame.upgrade()
    }
}

impl CollectionSource for TrackerState {
    fn size(&self) -> u32 {
        self.vector.size()
    }

    fn get_at(&self, index: u32) -> Option<Value> {
        self.vector.get_at(index).ok()
    }

    fn set_at(&self, index: u32, value: Value) -> bool {
        if !is_page_stack_entry(&value) {
            return false;
        }
        let Some(frame) = self.frame() else {
            return self.vector.set_at(index, value).is_ok();
        };
        let Value::Object(new_entry) = &value else {
            return false;
        };
        if validate_can_change_stack(&frame).is_err()
            || validate_can_insert_entry(&frame, new_entry).is_err()
        {
            return false;
        }
        let Some(old_entry) = self.entry_at(index) else {
            return false;
        };
        PageStackEntry::set_frame(&old_entry, None);
        if self.vector.set_at(index, value).is_err() {
            return false;
        }
        after_changed(&frame, self.is_back_stack, CollectionChange::ItemInserted, index);
        true
    }

    fn add_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        self.vector.add_vector_changed(callback, ctx)
    }

    fn add_framework_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 {
        self.vector.add_framework_vector_changed(callback, ctx)
    }

    fn remove_vector_changed(&self, token: u64) {
        self.vector.remove_vector_changed(token);
    }
}

impl TrackerState {
    fn entry_at(&self, index: u32) -> Option<Strong<DependencyObject>> {
        match self.vector.get_at(index).ok()? {
            Value::Object(entry) => Some(entry),
            _ => None,
        }
    }
}

pub(crate) static PAGE_STACK_TRACKER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECTCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_tracker_object),
    drain_class_data: Some(drain_tracker_class_data),
    collection: Some(tracker_collection_source),
    ..ClassVTable::EMPTY
};

fn create_tracker_object(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &PAGE_STACK_TRACKER_VTABLE)
}

fn tracker_state(collection: &DependencyObject) -> Option<Rc<TrackerState>> {
    collection.class_data::<Rc<TrackerState>, _>(Rc::clone)
}

fn tracker_collection_source(
    collection: &DependencyObject,
) -> Option<Rc<dyn CollectionSource>> {
    tracker_state(collection).map(|state| state as Rc<dyn CollectionSource>)
}

fn drain_tracker_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let Some(state) = tracker_state(object) else {
        return;
    };
    for value in state.vector.drain_items() {
        if let Value::Object(entry) = value {
            out.push(entry);
        }
    }
}

fn validate_can_change_stack(frame: &DependencyObject) -> Result<(), NavigationError> {
    if crate::navigation::frame::is_navigation_pending(frame) {
        Err(NavigationError::FrameNavigating)
    } else {
        Ok(())
    }
}

fn validate_can_insert_entry(
    frame: &DependencyObject,
    entry: &DependencyObject,
) -> Result<(), NavigationError> {
    if PageStackEntry::can_be_added_to_frame(entry, frame) {
        Ok(())
    } else {
        Err(NavigationError::EntryOwnedByAnotherFrame)
    }
}

fn set_bool(frame: &DependencyObject, property: u32, value: bool) {
    let _ = frame.set_value(PropertyIndex(property), Value::Bool(value));
}

fn set_depth(frame: &DependencyObject, count: u32) {
    let _ = frame.set_value(PropertyIndex(PROP_FRAME_BACKSTACKDEPTH), Value::I32(count as i32));
}

/// Entry points for the internal `BackStack`/`ForwardStack` tracker collections.
pub struct PageStackEntryTrackerCollection;

impl PageStackEntryTrackerCollection {
    /// Creates a stack collection owned by `frame`.
    pub(crate) fn create(
        frame: &Strong<DependencyObject>,
        is_back_stack: bool,
    ) -> Strong<DependencyObject> {
        let object = create_tracker_object(TypeIndex(TYPE_DEPENDENCYOBJECTCOLLECTION));
        object.set_class_data(Rc::new(TrackerState {
            vector: Rc::new(ObservableVector::new()),
            frame: frame.downgrade(),
            is_back_stack,
        }));
        object
    }

    /// Number of entries (`IVector.Size`).
    pub fn size(collection: &DependencyObject) -> u32 {
        tracker_state(collection).map_or(0, |state| state.vector.size())
    }

    /// The entry at `index`.
    pub fn get_at(
        collection: &DependencyObject,
        index: u32,
    ) -> Result<Strong<DependencyObject>, CollectionError> {
        let state = tracker_state(collection).ok_or(CollectionError::Detached)?;
        match state.vector.get_at(index)? {
            Value::Object(entry) => Ok(entry),
            _ => Err(CollectionError::TypeMismatch),
        }
    }

    /// Every entry in stack order.
    pub fn entries(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        let Some(state) = tracker_state(collection) else {
            return Vec::new();
        };
        (0..state.vector.size())
            .filter_map(|index| match state.vector.get_at(index) {
                Ok(Value::Object(entry)) => Some(entry),
                _ => None,
            })
            .collect()
    }

    /// The last entry (`GetAtEnd`), if the stack is not empty.
    pub fn get_at_end(collection: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let state = tracker_state(collection)?;
        let size = state.vector.size();
        size.checked_sub(1).and_then(|index| state.entry_at(index))
    }

    /// `IVector.Append` with WinUI's validation and frame bookkeeping.
    pub fn append(
        collection: &DependencyObject,
        entry: &Strong<DependencyObject>,
    ) -> Result<u32, NavigationError> {
        let state = tracker_state(collection).ok_or(CollectionError::Detached)?;
        let index = state.vector.size();
        if let Some(frame) = state.frame() {
            validate_can_change_stack(&frame)?;
            validate_can_insert_entry(&frame, entry)?;
        }
        state.vector.append(Value::Object(entry.clone()));
        if let Some(frame) = state.frame() {
            after_changed(&frame, state.is_back_stack, CollectionChange::ItemInserted, index);
        }
        Ok(index)
    }

    /// `IVector.InsertAt` with WinUI's validation and frame bookkeeping.
    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        entry: &Strong<DependencyObject>,
    ) -> Result<(), NavigationError> {
        let state = tracker_state(collection).ok_or(CollectionError::Detached)?;
        if let Some(frame) = state.frame() {
            validate_can_change_stack(&frame)?;
            validate_can_insert_entry(&frame, entry)?;
        }
        state
            .vector
            .insert_at(index, Value::Object(entry.clone()))
            .map_err(NavigationError::Collection)?;
        if let Some(frame) = state.frame() {
            after_changed(&frame, state.is_back_stack, CollectionChange::ItemInserted, index);
        }
        Ok(())
    }

    /// `IVector.SetAt`: replaces the entry, clears the old entry's frame, and treats the new
    /// entry as inserted (`PageStackEntryTrackerCollection.cs:27-42`).
    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        entry: &Strong<DependencyObject>,
    ) -> Result<(), NavigationError> {
        let state = tracker_state(collection).ok_or(CollectionError::Detached)?;
        if let Some(frame) = state.frame() {
            validate_can_change_stack(&frame)?;
            validate_can_insert_entry(&frame, entry)?;
        }
        let old = state.entry_at(index);
        state
            .vector
            .set_at(index, Value::Object(entry.clone()))
            .map_err(NavigationError::Collection)?;
        if let Some(old) = old {
            PageStackEntry::set_frame(&old, None);
        }
        if let Some(frame) = state.frame() {
            after_changed(&frame, state.is_back_stack, CollectionChange::ItemInserted, index);
        }
        Ok(())
    }

    /// `IVector.RemoveAt`: clears the removed entry's frame and updates the frame properties.
    pub fn remove_at(
        collection: &DependencyObject,
        index: u32,
    ) -> Result<(), NavigationError> {
        let state = tracker_state(collection).ok_or(CollectionError::Detached)?;
        if let Some(frame) = state.frame() {
            validate_can_change_stack(&frame)?;
        }
        let removed = state.entry_at(index);
        state
            .vector
            .remove_at(index)
            .map_err(NavigationError::Collection)?;
        if let Some(removed) = removed {
            PageStackEntry::set_frame(&removed, None);
        }
        if let Some(frame) = state.frame() {
            after_changed(&frame, state.is_back_stack, CollectionChange::ItemRemoved, index);
        }
        Ok(())
    }

    /// `RemoveAtEnd` (`PageStackEntryTrackerCollection.cs:76-85`).
    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), NavigationError> {
        let state = tracker_state(collection).ok_or(CollectionError::Detached)?;
        let size = state.vector.size();
        let index = size.checked_sub(1).ok_or(CollectionError::OutOfRange)?;
        Self::remove_at(collection, index)
    }

    /// `IVector.Clear`: resets every entry's frame and updates the frame properties.
    pub fn clear(collection: &DependencyObject) -> Result<(), NavigationError> {
        let state = tracker_state(collection).ok_or(CollectionError::Detached)?;
        if let Some(frame) = state.frame() {
            validate_can_change_stack(&frame)?;
        }
        for entry in Self::entries(collection) {
            PageStackEntry::set_frame(&entry, None);
        }
        state.vector.clear();
        if let Some(frame) = state.frame() {
            after_changed(&frame, state.is_back_stack, CollectionChange::Reset, 0);
        }
        Ok(())
    }

    /// `AddInternal` / `RemoveAtEndInternal` / `ClearInternal`: no validation and no frame
    /// property updates (`CommitNavigation` drives those itself). Cleared entries still lose
    /// their frame pointer.
    pub(crate) fn append_internal(collection: &DependencyObject, entry: &Strong<DependencyObject>) {
        if let Some(state) = tracker_state(collection) {
            state.vector.append(Value::Object(entry.clone()));
        }
    }

    pub(crate) fn remove_at_end_internal(collection: &DependencyObject) {
        if let Some(state) = tracker_state(collection) {
            let _ = state.vector.remove_at_end();
        }
    }

    pub(crate) fn clear_internal(collection: &DependencyObject) {
        let Some(state) = tracker_state(collection) else {
            return;
        };
        for entry in Self::entries(collection) {
            PageStackEntry::set_frame(&entry, None);
        }
        state.vector.clear();
    }
}

/// `NavigationHistory::OnPageStackChanged` (NavigationHistory.cpp:607-687) for a stack owned by
/// `frame`: sets the frame pointer on an inserted entry and updates `CanGoBack`/`BackStackDepth`
/// (back stack) or `CanGoForward` (forward stack).
fn after_changed(
    frame: &DependencyObject,
    is_back_stack: bool,
    action: CollectionChange,
    index: u32,
) {
    let Some(data) = crate::navigation::frame::frame_data(frame) else {
        return;
    };
    let collection = {
        let data = data.borrow();
        if is_back_stack {
            data.history.back_stack.clone()
        } else {
            data.history.forward_stack.clone()
        }
    };
    let count = PageStackEntryTrackerCollection::size(&collection);
    match action {
        CollectionChange::ItemInserted => {
            if let Ok(entry) = PageStackEntryTrackerCollection::get_at(&collection, index)
                && let Some(frame_strong) = Weak::from_ref(frame).upgrade()
            {
                PageStackEntry::set_frame(&entry, Some(&frame_strong));
            }
            if is_back_stack {
                set_bool(frame, PROP_FRAME_CANGOBACK, true);
                set_depth(frame, count);
            } else {
                set_bool(frame, PROP_FRAME_CANGOFORWARD, true);
            }
        }
        CollectionChange::ItemRemoved => {
            if is_back_stack {
                set_bool(frame, PROP_FRAME_CANGOBACK, count > 0);
                set_depth(frame, count);
            } else {
                set_bool(frame, PROP_FRAME_CANGOFORWARD, count > 0);
            }
        }
        CollectionChange::Reset => {
            if is_back_stack {
                set_bool(frame, PROP_FRAME_CANGOBACK, false);
                set_depth(frame, count);
            } else {
                set_bool(frame, PROP_FRAME_CANGOFORWARD, false);
            }
        }
        CollectionChange::ItemChanged => {}
    }
}

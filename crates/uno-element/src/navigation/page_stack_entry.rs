//! `Microsoft.UI.Xaml.Navigation.PageStackEntry`: one page entry in a Frame's back or forward
//! stack (APP-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PageStackEntry_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Navigation/PageStackEntry.cs
//! Implements: Microsoft.UI.Xaml.Navigation.PageStackEntry
//!
//! `SourcePageType` is the model's `Windows.UI.Xaml.Interop.TypeName`, which the value system
//! does not model, so it is kept as `Option<TypeIndex>` in class data (RESEARCH Pitfall 7),
//! alongside the full-name descriptor string WinUI serializes and the weak frame pointer
//! (`PageStackEntry::SetFrame`, PageStackEntry_Partial.cpp:143-173). `Parameter` and
//! `NavigationTransitionInfo` are ordinary property-store values (`PROP_PAGESTACKENTRY_PARAMETER`,
//! `PROP_PAGESTACKENTRY_NAVIGATIONTRANSITIONINFO`).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{
    PropertyIndex, TypeIndex, is_assignable_from, type_by_name, type_info,
};
use uno_meta::tables::{
    PROP_PAGESTACKENTRY_NAVIGATIONTRANSITIONINFO, PROP_PAGESTACKENTRY_PARAMETER,
    PROP_PAGESTACKENTRY_SOURCEPAGETYPE, TYPE_PAGE, TYPE_PAGESTACKENTRY,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::navigation::NavigationError;

/// Per-entry state (`CPageStackEntry` members).
#[derive(Default)]
struct PageStackEntryData {
    source_page_type: Option<TypeIndex>,
    descriptor: String,
    /// Weak: the frame owns the stacks that own this entry.
    frame: Option<Weak<DependencyObject>>,
}

pub(crate) static PAGE_STACK_ENTRY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PAGESTACKENTRY),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_page_stack_entry),
    ..ClassVTable::EMPTY
};

fn create_page_stack_entry(type_index: TypeIndex) -> Strong<DependencyObject> {
    let entry = DependencyObject::with_type(type_index, &PAGE_STACK_ENTRY_VTABLE);
    entry.set_class_data(PageStackEntryData::default());
    entry
}

fn with_data<R>(entry: &DependencyObject, f: impl FnOnce(&PageStackEntryData) -> R) -> Option<R> {
    entry.class_data::<PageStackEntryData, _>(f)
}

fn with_data_mut<R>(
    entry: &DependencyObject,
    f: impl FnOnce(&mut PageStackEntryData) -> R,
) -> Option<R> {
    entry.class_data_mut::<PageStackEntryData, _>(f)
}

/// Entry points for `Microsoft.UI.Xaml.Navigation.PageStackEntry`.
pub struct PageStackEntry;

impl PageStackEntry {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PAGE_STACK_ENTRY_VTABLE
    }

    /// `new PageStackEntry(sourcePageType, parameter, navigationTransitionInfo)` (frame-less; an
    /// app adds it to a frame's stack, which takes ownership).
    pub fn create(
        source_page_type: TypeIndex,
        parameter: Value,
        transition_info: Option<&Strong<DependencyObject>>,
    ) -> Result<Strong<DependencyObject>, NavigationError> {
        Self::create_inner(None, source_page_type, parameter, transition_info)
    }

    /// `PageStackEntry::Create(frame, descriptor, parameter, transitionInfo)`
    /// (PageStackEntry_Partial.cpp:40-69): the entry belongs to `frame` from creation.
    pub(crate) fn create_in_frame(
        frame: &Strong<DependencyObject>,
        source_page_type: TypeIndex,
        parameter: Value,
        transition_info: Option<&Strong<DependencyObject>>,
    ) -> Result<Strong<DependencyObject>, NavigationError> {
        Self::create_inner(Some(frame), source_page_type, parameter, transition_info)
    }

    /// Creates an entry from a serialized descriptor (full type name), checking that the type
    /// exists and is assignable to `Page`.
    pub(crate) fn create_from_descriptor(
        frame: &Strong<DependencyObject>,
        descriptor: &str,
        parameter: Value,
        transition_info: Option<&Strong<DependencyObject>>,
    ) -> Result<Strong<DependencyObject>, NavigationError> {
        let source_page_type = type_by_name(descriptor).ok_or(NavigationError::UnknownType)?;
        if !is_assignable_from(TypeIndex(TYPE_PAGE), source_page_type) {
            return Err(NavigationError::NotAPage);
        }
        let entry = Self::create_inner(
            Some(frame),
            source_page_type,
            parameter,
            transition_info,
        )?;
        with_data_mut(&entry, |data| data.descriptor = descriptor.to_string());
        Ok(entry)
    }

    fn create_inner(
        frame: Option<&Strong<DependencyObject>>,
        source_page_type: TypeIndex,
        parameter: Value,
        transition_info: Option<&Strong<DependencyObject>>,
    ) -> Result<Strong<DependencyObject>, NavigationError> {
        let info = type_info(source_page_type).ok_or(NavigationError::UnknownType)?;
        if !is_assignable_from(TypeIndex(TYPE_PAGE), source_page_type) {
            return Err(NavigationError::NotAPage);
        }
        let entry = create_page_stack_entry(TypeIndex(TYPE_PAGESTACKENTRY));
        with_data_mut(&entry, |data| {
            data.source_page_type = Some(source_page_type);
            data.descriptor = info.name().to_string();
            data.frame = frame.map(|frame| frame.downgrade());
        });
        entry
            .set_value(PropertyIndex(PROP_PAGESTACKENTRY_PARAMETER), parameter)
            .map_err(NavigationError::Property)?;
        entry
            .set_value(
                PropertyIndex(PROP_PAGESTACKENTRY_NAVIGATIONTRANSITIONINFO),
                transition_info.map_or(Value::Null, |info| Value::Object(info.clone())),
            )
            .map_err(NavigationError::Property)?;
        Ok(entry)
    }

    /// `PageStackEntry.SourcePageType`.
    pub fn source_page_type(entry: &DependencyObject) -> Option<TypeIndex> {
        let _ = PROP_PAGESTACKENTRY_SOURCEPAGETYPE;
        with_data(entry, |data| data.source_page_type).flatten()
    }

    /// The full type-name descriptor WinUI serializes (`GetDescriptor`).
    pub fn descriptor(entry: &DependencyObject) -> String {
        with_data(entry, |data| data.descriptor.clone()).unwrap_or_default()
    }

    /// `PageStackEntry.Parameter`.
    pub fn parameter(entry: &DependencyObject) -> Value {
        entry.get_value(PropertyIndex(PROP_PAGESTACKENTRY_PARAMETER))
    }

    /// Sets `PageStackEntry.Parameter`.
    pub fn set_parameter(
        entry: &DependencyObject,
        parameter: Value,
    ) -> Result<(), PropertyError> {
        entry.set_value(PropertyIndex(PROP_PAGESTACKENTRY_PARAMETER), parameter)
    }

    /// `PageStackEntry.NavigationTransitionInfo`.
    pub fn navigation_transition_info(entry: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match entry.get_value(PropertyIndex(PROP_PAGESTACKENTRY_NAVIGATIONTRANSITIONINFO)) {
            Value::Object(info) => Some(info),
            _ => None,
        }
    }

    /// Sets `PageStackEntry.NavigationTransitionInfo`.
    pub fn set_navigation_transition_info(
        entry: &DependencyObject,
        transition_info: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        entry.set_value(
            PropertyIndex(PROP_PAGESTACKENTRY_NAVIGATIONTRANSITIONINFO),
            transition_info.map_or(Value::Null, |info| Value::Object(info.clone())),
        )
    }

    /// The frame that owns the entry (`GetFrame`), if any.
    pub fn frame(entry: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(entry, |data| data.frame.as_ref().and_then(Weak::upgrade)).flatten()
    }

    /// `PageStackEntry::SetFrame` (PageStackEntry_Partial.cpp:143-157).
    pub(crate) fn set_frame(
        entry: &DependencyObject,
        frame: Option<&Strong<DependencyObject>>,
    ) {
        with_data_mut(entry, |data| {
            data.frame = frame.map(|frame| frame.downgrade());
        });
    }

    /// `PageStackEntry::CanBeAddedToFrame` (PageStackEntry_Partial.cpp:184-206): the entry's
    /// frame is null or the frame being added to.
    pub(crate) fn can_be_added_to_frame(entry: &DependencyObject, frame: &DependencyObject) -> bool {
        Self::frame(entry).is_none_or(|owner| std::ptr::eq(&*owner, frame))
    }

    /// `PageStackEntry::PrepareContent` (PageStackEntry_Partial.cpp:80-113): sets the page's
    /// `Frame` and descriptor when it is navigated to.
    pub(crate) fn prepare_content(
        frame: &Strong<DependencyObject>,
        entry: &DependencyObject,
        page: &DependencyObject,
    ) -> Result<(), NavigationError> {
        crate::page::Page::set_frame(page, Some(frame)).map_err(NavigationError::Property)?;
        if let Some(source_page_type) = Self::source_page_type(entry) {
            crate::page::Page::set_descriptor(page, source_page_type);
        }
        Ok(())
    }
}

/// Whether `value` is a `PageStackEntry` object (the only value a page stack accepts).
pub(crate) fn is_page_stack_entry(value: &Value) -> bool {
    matches!(
        value,
        Value::Object(object)
            if is_assignable_from(TypeIndex(TYPE_PAGESTACKENTRY), object.type_index())
    )
}

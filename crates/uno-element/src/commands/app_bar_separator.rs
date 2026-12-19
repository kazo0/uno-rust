//! `Microsoft.UI.Xaml.Controls.AppBarSeparator`: the separator line between CommandBar
//! commands (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBarSeparator_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AppBar/AppBarSeparator/AppBarSeparator.partial.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.AppBarSeparator
//!
//! A `Control` (not focusable: the Fluent style sets `IsTabStop` false). Ported:
//! `OnPropertyChanged2` (:13-30: `IsCompact` and `UseOverflowStyle` refresh the state; here
//! their setters do, since the model declares them on `ICommandBarElement`), `OnApplyTemplate`
//! (:35-46), `ChangeVisualState` (:50-76: `Overflow`, else `Compact`, else `FullSize`),
//! `OnVisibilityChanged` (:78-82) and `get_IsInOverflow` (:84-88).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{PROP_UIELEMENT_VISIBILITY, TYPE_APPBARSEPARATOR};
use uno_props::{ClassVTable, DependencyObject, PropertyChange};

use crate::control::{CONTROL_VTABLE, ControlData, control_drain_class_data, create_control_with};
use crate::visual_state_manager::VisualStateManager;

pub(crate) static APP_BAR_SEPARATOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARSEPARATOR),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_app_bar_separator),
    on_property_changed: Some(app_bar_separator_property_changed),
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(app_bar_separator_on_apply_template),
    ..ClassVTable::EMPTY
};

/// `AppBarSeparator` members (`IsCompact`, `UseOverflowStyle`, `DynamicOverflowOrder`).
#[derive(Default)]
struct SeparatorData {
    is_compact: bool,
    use_overflow_style: bool,
    dynamic_overflow_order: i32,
}

fn with_data<R>(separator: &DependencyObject, f: impl FnOnce(&mut SeparatorData) -> R) -> Option<R> {
    separator
        .class_data_mut::<ControlData, _>(|data| {
            data.extra.as_mut().and_then(|extra| extra.downcast_mut::<SeparatorData>()).map(f)
        })
        .flatten()
}

fn create_app_bar_separator(type_index: TypeIndex) -> Strong<DependencyObject> {
    let separator = create_control_with(type_index, &APP_BAR_SEPARATOR_VTABLE);
    separator.class_data_mut::<ControlData, _>(|data| data.extra = Some(Box::new(SeparatorData::default())));
    separator
}

fn app_bar_separator_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    if change.property.0 == PROP_UIELEMENT_VISIBILITY
        && let Some(separator) = Weak::from_ref(object).upgrade()
    {
        // `OnVisibilityChanged` (AppBarSeparator_Partial.cpp:78-82).
        super::command_bar::on_command_bar_element_visibility_changed(&separator);
    }
}

/// `OnApplyTemplate` (AppBarSeparator_Partial.cpp:35-46).
fn app_bar_separator_on_apply_template(separator: &Strong<DependencyObject>) {
    change_visual_state(separator, false);
}

/// `ChangeVisualState` (AppBarSeparator_Partial.cpp:50-76).
fn change_visual_state(separator: &Strong<DependencyObject>, use_transitions: bool) {
    let Some((compact, overflow)) = with_data(separator, |data| (data.is_compact, data.use_overflow_style)) else {
        return;
    };
    let state = if overflow {
        "Overflow"
    } else if compact {
        "Compact"
    } else {
        "FullSize"
    };
    VisualStateManager::go_to_state(separator, state, use_transitions);
}

pub(crate) fn is_compact(separator: &DependencyObject) -> bool {
    with_data(separator, |data| data.is_compact).unwrap_or(false)
}

pub(crate) fn set_is_compact(separator: &Strong<DependencyObject>, value: bool) {
    if with_data(separator, |data| std::mem::replace(&mut data.is_compact, value) != value).unwrap_or(false) {
        change_visual_state(separator, true);
    }
}

pub(crate) fn use_overflow_style(separator: &DependencyObject) -> bool {
    with_data(separator, |data| data.use_overflow_style).unwrap_or(false)
}

pub(crate) fn set_use_overflow_style(separator: &Strong<DependencyObject>, value: bool) {
    if with_data(separator, |data| std::mem::replace(&mut data.use_overflow_style, value) != value).unwrap_or(false) {
        change_visual_state(separator, true);
    }
}

pub(crate) fn dynamic_overflow_order(separator: &DependencyObject) -> i32 {
    with_data(separator, |data| data.dynamic_overflow_order).unwrap_or(0)
}

pub(crate) fn set_dynamic_overflow_order(separator: &DependencyObject, value: i32) {
    with_data(separator, |data| data.dynamic_overflow_order = value);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.AppBarSeparator`.
pub struct AppBarSeparator;

impl AppBarSeparator {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APP_BAR_SEPARATOR_VTABLE
    }

    /// Creates an AppBarSeparator (`new AppBarSeparator()`).
    pub fn create() -> Strong<DependencyObject> {
        create_app_bar_separator(TypeIndex(TYPE_APPBARSEPARATOR))
    }

    /// Whether `object` is an `AppBarSeparator`.
    pub fn is_app_bar_separator(object: &DependencyObject) -> bool {
        super::element_kind(object) == Some(super::ElementKind::Separator)
    }

    /// `IsCompact`.
    pub fn is_compact(separator: &DependencyObject) -> bool {
        is_compact(separator)
    }

    /// Sets `IsCompact`.
    pub fn set_is_compact(separator: &Strong<DependencyObject>, value: bool) {
        set_is_compact(separator, value);
    }

    /// `IsInOverflow`.
    pub fn is_in_overflow(separator: &Strong<DependencyObject>) -> bool {
        super::is_in_overflow(separator)
    }

    /// `ICommandBarOverflowElement.UseOverflowStyle`.
    pub fn use_overflow_style(separator: &DependencyObject) -> bool {
        use_overflow_style(separator)
    }
}

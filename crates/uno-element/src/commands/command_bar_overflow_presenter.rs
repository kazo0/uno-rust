//! `Microsoft.UI.Xaml.Controls.CommandBarOverflowPresenter`: the `ItemsControl` the CommandBar
//! template puts in its `OverflowPopup` to show the overflow commands (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CommandBarOverflowPresenter_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/CommandBar/CommandBarOverflowPresenter.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.CommandBarOverflowPresenter
//!
//! `OnApplyTemplate` (:13-18) and `SetDisplayModeState` (:20-27) refresh `ChangeVisualState`
//! (:29-52): `FullWidthOpenUp`, `FullWidthOpenDown` or `DisplayModeDefault`. The presenter's
//! `ControlData` slot holds the ItemsControl state, so the two flags `SetDisplayModeState`
//! stores (`m_useFullWidth`, `m_shouldOpenUp`) live in a per-presenter side table keyed by the
//! object; a freshly templated presenter starts in `DisplayModeDefault`.

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_COMMANDBAROVERFLOWPRESENTER;
use uno_props::{ClassVTable, DependencyObject};

use crate::items_control::{ITEMS_CONTROL_VTABLE, ItemsControl};
use crate::visual_state_manager::VisualStateManager;

pub(crate) static COMMAND_BAR_OVERFLOW_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMMANDBAROVERFLOWPRESENTER),
    base: Some(&ITEMS_CONTROL_VTABLE),
    create: Some(create_command_bar_overflow_presenter),
    validate_set: ITEMS_CONTROL_VTABLE.validate_set,
    on_property_changed: ITEMS_CONTROL_VTABLE.on_property_changed,
    drain_class_data: ITEMS_CONTROL_VTABLE.drain_class_data,
    for_each_child: ITEMS_CONTROL_VTABLE.for_each_child,
    on_apply_template: Some(on_apply_template),
    ..ClassVTable::EMPTY
};

thread_local! {
    /// Presenter -> (`m_useFullWidth`, `m_shouldOpenUp`); dead entries are dropped on write.
    static DISPLAY_MODES: RefCell<Vec<(Weak<DependencyObject>, bool, bool)>> = const { RefCell::new(Vec::new()) };
}

fn create_command_bar_overflow_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    ItemsControl::create_derived(type_index, &COMMAND_BAR_OVERFLOW_PRESENTER_VTABLE)
}

pub(crate) fn is_command_bar_overflow_presenter(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_COMMANDBAROVERFLOWPRESENTER), object.type_index())
}

fn display_mode(presenter: &DependencyObject) -> (bool, bool) {
    DISPLAY_MODES.with(|modes| {
        modes
            .borrow()
            .iter()
            .find(|(owner, _, _)| owner.upgrade().is_some_and(|owner| std::ptr::eq(&*owner, presenter)))
            .map_or((false, false), |&(_, full, up)| (full, up))
    })
}

/// `OnApplyTemplate` (CommandBarOverflowPresenter_Partial.cpp:13-18).
fn on_apply_template(presenter: &Strong<DependencyObject>) {
    change_visual_state(presenter, false);
}

/// `SetDisplayModeState` (CommandBarOverflowPresenter_Partial.cpp:20-27).
pub(crate) fn set_display_mode_state(presenter: &Strong<DependencyObject>, full_width: bool, open_up: bool) {
    DISPLAY_MODES.with(|modes| {
        let mut modes = modes.borrow_mut();
        modes.retain(|(owner, _, _)| owner.upgrade().is_some_and(|owner| !owner.ptr_eq(presenter)));
        modes.push((presenter.downgrade(), full_width, open_up));
    });
    change_visual_state(presenter, false);
}

/// `ChangeVisualState` (CommandBarOverflowPresenter_Partial.cpp:29-52).
fn change_visual_state(presenter: &Strong<DependencyObject>, use_transitions: bool) {
    let state = match display_mode(presenter) {
        (true, true) => "FullWidthOpenUp",
        (true, false) => "FullWidthOpenDown",
        _ => "DisplayModeDefault",
    };
    VisualStateManager::go_to_state(presenter, state, use_transitions);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.CommandBarOverflowPresenter`.
pub struct CommandBarOverflowPresenter;

impl CommandBarOverflowPresenter {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COMMAND_BAR_OVERFLOW_PRESENTER_VTABLE
    }

    /// Creates a CommandBarOverflowPresenter.
    pub fn create() -> Strong<DependencyObject> {
        create_command_bar_overflow_presenter(TypeIndex(TYPE_COMMANDBAROVERFLOWPRESENTER))
    }
}

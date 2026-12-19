//! `Microsoft.UI.Xaml.Controls.ProgressBar` class registration: the `ProgressBar()` constructor
//! (winui@14364e6c src/controls/dev/ProgressBar/ProgressBar.idl:26) over the `RangeBase` base
//! chain, so the type activates by name and its generated dependency properties
//! (`IsIndeterminate`, `ShowError`, `ShowPaused`, `TemplateSettings`) store and read back.
//!
//! Plan 08-01 lands only this activation slot with the API-model batch. Plan 08-03 ports
//! `ProgressBar.cpp` (template parts, visual states, `ProgressBarTemplateSettings` updates,
//! `ProgressBarAutomationPeer`) into this file and adds its `Port of:` header then.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_PROGRESSBAR;
use uno_props::{ClassVTable, DependencyObject};

use crate::control::{CONTROL_VTABLE, control_drain_class_data};
use crate::scrolling::RangeBase;

static PROGRESS_BAR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PROGRESSBAR),
    base: Some(RangeBase::class_vtable()),
    create: Some(create_progress_bar),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(control_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_progress_bar(type_index: TypeIndex) -> Strong<DependencyObject> {
    RangeBase::create_with_vtable(type_index, &PROGRESS_BAR_VTABLE)
}

/// `Microsoft.UI.Xaml.Controls.ProgressBar`.
pub struct ProgressBar;

impl ProgressBar {
    /// The class vtable (`TYPE_PROGRESSBAR`, base `RangeBase`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &PROGRESS_BAR_VTABLE
    }

    /// `ProgressBar()`.
    pub fn create() -> Strong<DependencyObject> {
        create_progress_bar(TypeIndex(TYPE_PROGRESSBAR))
    }
}

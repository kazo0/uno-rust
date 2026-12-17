//! `Microsoft.UI.Xaml.Media.Animation.Transition`: the base class of every theme transition.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Transition_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Transition_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/layouttransition.h
//! Implements: Microsoft.UI.Xaml.Media.Animation.Transition
//!
//! The base holds no state of its own: `Transition` is the type every `*ThemeTransition`
//! chains to. The non-layout transitions (`ContentThemeTransition`, `EdgeUIThemeTransition`,
//! `PopupThemeTransition`, `PaneThemeTransition`) live in `simple_transitions`; the
//! layout-pass siblings (`EntranceThemeTransition`, `AddDeleteThemeTransition`,
//! `RepositionThemeTransition`, `ReorderThemeTransition`) land with the layout transition
//! engine in plan 04-12 (Pitfall 7).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_TRANSITION;
use uno_props::{ClassVTable, DependencyObject};

pub(crate) static TRANSITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TRANSITION),
    create: Some(create_transition),
    ..ClassVTable::EMPTY
};

fn create_transition(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &TRANSITION_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Media.Animation.Transition`.
pub struct Transition;

impl Transition {
    /// The class vtable, the base every theme transition chains to.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TRANSITION_VTABLE
    }

    /// `new Transition()`.
    pub fn create() -> Strong<DependencyObject> {
        create_transition(TypeIndex(TYPE_TRANSITION))
    }
}

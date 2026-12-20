//! `Microsoft.UI.Xaml.Controls.GroupStyleSelector`: app logic that picks the `GroupStyle` of a
//! group at a nesting level (`ItemsControl.GroupStyleSelector`, CTRL-02 gap G10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GroupStyleSelector_Partial.h
//! Implements: Microsoft.UI.Xaml.Controls.GroupStyleSelector
//!
//! `SelectGroupStyle(group, level)` calls the `SelectGroupStyleCore` overridable, whose default
//! returns null. A subclass supplies it in a [`GroupStyleSelectorOverrides`] table on its own
//! `ClassVTable::overrides` slot and may carry state in a context object (the
//! `style_selector.rs` pattern). A result that is not a `GroupStyle` is treated as null.
//! `ItemsControl::get_group_style` consults the selector before the `GroupStyle` collection.
//! (Uno's `GroupStyleSelector` at the pin is a generated not-implemented stub.)

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{TYPE_GROUPSTYLE, TYPE_GROUPSTYLESELECTOR};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// `SelectGroupStyleCore(group, level)`.
pub type SelectGroupStyleCoreFn =
    fn(selector: &DependencyObject, group: &Value, level: u32) -> Option<Strong<DependencyObject>>;

/// The overridables of `GroupStyleSelector`.
pub struct GroupStyleSelectorOverrides {
    pub select_group_style_core: Option<SelectGroupStyleCoreFn>,
}

struct GroupStyleSelectorData {
    ctx: Option<Rc<dyn Any>>,
}

pub(crate) static GROUP_STYLE_SELECTOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GROUPSTYLESELECTOR),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_group_style_selector),
    ..ClassVTable::EMPTY
};

fn create_group_style_selector(type_index: TypeIndex) -> Strong<DependencyObject> {
    GroupStyleSelector::create_derived(type_index, &GROUP_STYLE_SELECTOR_VTABLE, None)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.GroupStyleSelector`.
pub struct GroupStyleSelector;

impl GroupStyleSelector {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GROUP_STYLE_SELECTOR_VTABLE
    }

    /// A base selector (selects nothing).
    pub fn create() -> Strong<DependencyObject> {
        create_group_style_selector(TypeIndex(TYPE_GROUPSTYLESELECTOR))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and carries a
    /// [`GroupStyleSelectorOverrides`] table; `ctx` is the subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let selector = DependencyObject::with_type(type_index, vtable);
        selector.set_class_data(GroupStyleSelectorData { ctx });
        selector
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(selector: &DependencyObject) -> Option<Rc<dyn Any>> {
        selector
            .class_data::<GroupStyleSelectorData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// `SelectGroupStyle(group, level)`.
    pub fn select_group_style(
        selector: &DependencyObject,
        group: &Value,
        level: u32,
    ) -> Option<Strong<DependencyObject>> {
        let core = selector
            .class()
            .overrides_chain::<GroupStyleSelectorOverrides>()
            .find_map(|table| table.select_group_style_core)?;
        core(selector, group, level)
            .filter(|style| is_assignable_from(TypeIndex(TYPE_GROUPSTYLE), style.type_index()))
    }
}

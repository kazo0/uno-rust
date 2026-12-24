//! `Microsoft.UI.Xaml.Controls.VirtualizingPanel`: the base of panels that generate their
//! children from an `ItemsControl`'s `ItemContainerGenerator` (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VirtualizingPanel_Partial.cpp
//! Implements: Microsoft.UI.Xaml.Controls.VirtualizingPanel
//!
//! `VirtualizingPanel` is abstract: subclasses (`ItemsStackPanel`, `ItemsWrapGrid`,
//! `VirtualizingStackPanel`, and test-defined panels) supply measure/arrange and the
//! `VirtualizingPanelOverrides` table. What is ported:
//!
//! - `ItemContainerGenerator` (`GetItemContainerGenerator`, `:50-90`): the owner `ItemsControl`
//!   is found through `ItemsControl::GetItemsOwner` (`ItemsControl_Partial.cpp:1447-1559`).
//!   The first time a generator is returned the panel hooks its `ItemsChanged` event and calls
//!   `RemoveAll`, so the panel starts from an empty map.
//! - `AddInternalChild` / `InsertInternalChild` / `RemoveInternalChildRange` (`:159-202`): the
//!   generator-driven panel adds and removes its realized containers through `Panel.Children`.
//! - `OnItemsChangedHandler` / `OnItemsChangedInternal` (`:108-156`): on `Reset` the panel
//!   clears its children, calls `RemoveAll` on the generator and invokes `OnClearChildren`;
//!   every change then invokes the `OnItemsChanged` overridable and invalidates measure.
//! - `OnItemsChanged`, `OnClearChildren`, `BringIndexIntoView` overridables (`:204-230`): the
//!   `VirtualizingPanelOverrides` slots; a `None` slot inherits the base no-op.
//!
//! `ItemsControl` uses [`is_virtualizing_panel`] to detect this family as its items host
//! (`IsItemsHostVirtualizing`): with a virtualizing host it stops the eager Phase 4 container
//! sync and the panel drives generation itself. Subclasses borrow the public
//! `VirtualizingPanel` `TypeIndex` and are not registered in `virtualization::vtables()`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_VIRTUALIZINGPANEL_ITEMCONTAINERGENERATOR, TYPE_VIRTUALIZINGPANEL,
};
use uno_props::{ClassVTable, CollectionChange, DependencyObject, Value};

use crate::items_control::ItemsControl;
use crate::panel::{
    PANEL_VTABLE, Panel, PanelData, create_panel_object, drain_panel_class_data,
    panel_default_value, panel_extra, panel_extra_mut, panel_for_each_child, set_panel_extra,
};
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;
use crate::virtualization::item_container_generator::{
    ItemContainerGenerator, ItemsChangedEventArgs,
};

/// `OnItemsChanged(sender, args)` (`VirtualizingPanel_Partial.cpp:204-212`).
pub type OnItemsChangedOverrideFn =
    fn(panel: &Strong<DependencyObject>, args: &ItemsChangedEventArgs);
/// `OnClearChildren()` (`:214-220`).
pub type OnClearChildrenOverrideFn = fn(panel: &Strong<DependencyObject>);
/// `BringIndexIntoView(index)` (`:222-228`).
pub type BringIndexIntoViewOverrideFn = fn(panel: &Strong<DependencyObject>, index: i32);

/// The overridables of `VirtualizingPanel`.
pub struct VirtualizingPanelOverrides {
    pub on_items_changed: Option<OnItemsChangedOverrideFn>,
    pub on_clear_children: Option<OnClearChildrenOverrideFn>,
    pub bring_index_into_view: Option<BringIndexIntoViewOverrideFn>,
}

impl VirtualizingPanelOverrides {
    /// A table that overrides nothing.
    pub const NONE: VirtualizingPanelOverrides = VirtualizingPanelOverrides {
        on_items_changed: None,
        on_clear_children: None,
        bring_index_into_view: None,
    };
}

static DEFAULT_OVERRIDES: VirtualizingPanelOverrides = VirtualizingPanelOverrides::NONE;

/// The panel's virtualization state in `PanelData::extra`.
struct VirtualizingPanelData {
    link: u64,
    hooked_generator: Option<Weak<DependencyObject>>,
    /// A derived class's own state (`OrientedVirtualizingPanel`, 07-29). Kept beside the
    /// base's fields so both share the one `PanelData::extra` slot.
    subclass: Option<Box<dyn std::any::Any>>,
}

pub(crate) static VIRTUALIZING_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGPANEL),
    base: Some(&PANEL_VTABLE),
    create: Some(create_virtualizing_panel),
    default_value: Some(panel_default_value),
    drain_class_data: Some(drain_virtualizing_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    overrides: Some(&DEFAULT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_virtualizing_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_virtualizing_panel_with(type_index, &VIRTUALIZING_PANEL_VTABLE)
}

fn create_virtualizing_panel_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = create_panel_object(type_index, vtable);
    let link = next_link();
    PANEL_LINKS.with(|links| links.borrow_mut().push((link, object.downgrade())));
    set_panel_extra(
        &object,
        VirtualizingPanelData {
            link,
            hooked_generator: None,
            subclass: None,
        },
    );
    object
}

thread_local! {
    static PANEL_LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn next_link() -> u64 {
    NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn panel_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    PANEL_LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, panel)| panel.upgrade())
    })
}

fn panel_link(panel: &DependencyObject) -> Option<u64> {
    panel
        .class_data::<PanelData, _>(|data| {
            data.extra
                .as_ref()
                .and_then(|extra| extra.downcast_ref::<VirtualizingPanelData>())
                .map(|state| state.link)
        })
        .flatten()
}

pub(crate) fn drain_virtualizing_panel_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    if let Some(link) = panel_link(object) {
        // At thread exit the table may already be destroyed: nothing is left to remove then.
        let _ = PANEL_LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != link));
    }
    drain_panel_class_data(object, out);
}

/// Stores a derived class's own state in the panel's shared `extra` slot.
pub(crate) fn set_vp_subclass<T: std::any::Any>(panel: &DependencyObject, extra: T) {
    panel_extra_mut::<VirtualizingPanelData, _>(panel, |state| {
        state.subclass = Some(Box::new(extra));
    });
}

/// Reads a derived class's state.
pub(crate) fn vp_subclass<T: std::any::Any, R>(
    panel: &DependencyObject,
    f: impl FnOnce(&T) -> R,
) -> Option<R> {
    panel_extra::<VirtualizingPanelData, _>(panel, |state| {
        state.subclass.as_ref().and_then(|extra| extra.downcast_ref::<T>()).map(f)
    })
    .flatten()
}

/// Mutates a derived class's state.
pub(crate) fn vp_subclass_mut<T: std::any::Any, R>(
    panel: &DependencyObject,
    f: impl FnOnce(&mut T) -> R,
) -> Option<R> {
    panel_extra_mut::<VirtualizingPanelData, _>(panel, |state| {
        state.subclass.as_mut().and_then(|extra| extra.downcast_mut::<T>()).map(f)
    })
    .flatten()
}

/// Takes the derived class's state out (object teardown), returning it.
pub(crate) fn take_vp_subclass<T: std::any::Any>(panel: &DependencyObject) -> Option<T> {
    panel_extra_mut::<VirtualizingPanelData, _>(panel, |state| state.subclass.take())
        .flatten()
        .and_then(|extra| extra.downcast::<T>().ok())
        .map(|extra| *extra)
}

/// `VirtualizingPanel::OnItemsChangedHandler` (`:108-127`) through
/// `OnItemsChangedInternal` (`:129-157`).
fn on_items_changed_handler(
    ctx: *mut c_void,
    sender: &Strong<DependencyObject>,
    args: &ItemsChangedEventArgs,
) {
    let Some(panel) = panel_for(ctx) else {
        return;
    };
    on_items_changed_internal(&panel, sender, args);
}

fn on_items_changed_internal(
    panel: &Strong<DependencyObject>,
    generator: &Strong<DependencyObject>,
    args: &ItemsChangedEventArgs,
) {
    // `get_IsItemsHost`: the panel must still be its owner's items panel.
    let is_items_host = ItemsControl::get_items_owner(panel).is_some_and(|owner| {
        ItemsControl::items_panel_root(&owner).is_some_and(|root| root.ptr_eq(panel))
    });
    if !is_items_host {
        return;
    }
    if args.action == CollectionChange::Reset
        && let Some(children) = Panel::children(panel)
        && UIElementCollection::size(&children) > 0
    {
        let _ = UIElementCollection::clear(&children);
        ItemContainerGenerator::remove_all(generator);
        if let Some(hook) = panel
            .class()
            .overrides_chain::<VirtualizingPanelOverrides>()
            .find_map(|table| table.on_clear_children)
        {
            hook(panel);
        }
    }
    if let Some(hook) = panel
        .class()
        .overrides_chain::<VirtualizingPanelOverrides>()
        .find_map(|table| table.on_items_changed)
    {
        hook(panel, args);
    }
    UIElement::invalidate_measure(panel);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.VirtualizingPanel`.
pub struct VirtualizingPanel;

impl VirtualizingPanel {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VIRTUALIZING_PANEL_VTABLE
    }

    /// Creates a VirtualizingPanel base instance (the model type is abstract).
    pub fn create() -> Strong<DependencyObject> {
        create_virtualizing_panel(TypeIndex(TYPE_VIRTUALIZINGPANEL))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry a
    /// [`VirtualizingPanelOverrides`] table.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        create_virtualizing_panel_with(type_index, vtable)
    }

    /// Whether `object` is a `VirtualizingPanel` (or derived).
    pub fn is_virtualizing_panel(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_VIRTUALIZINGPANEL), object.type_index())
    }

    /// `GetItemContainerGenerator` (`:50-90`): the owner `ItemsControl`'s generator. The first
    /// call hooks the generator's `ItemsChanged` event and calls `RemoveAll`.
    pub fn item_container_generator(
        panel: &Strong<DependencyObject>,
    ) -> Option<Strong<DependencyObject>> {
        let owner = ItemsControl::get_items_owner(panel)?;
        let generator = ItemsControl::item_container_generator(&owner);
        let link = panel_link(panel)?;
        let hooked = panel
            .class_data::<PanelData, _>(|data| {
                data.extra
                    .as_ref()
                    .and_then(|extra| extra.downcast_ref::<VirtualizingPanelData>())
                    .and_then(|state| state.hooked_generator.as_ref().and_then(Weak::upgrade))
            })
            .flatten();
        if hooked.as_ref().is_some_and(|current| current.ptr_eq(&generator)) {
            return Some(generator);
        }
        ItemContainerGenerator::add_items_changed(&generator, on_items_changed_handler, link_ctx(link));
        panel_extra_mut::<VirtualizingPanelData, _>(panel, |state| {
            state.hooked_generator = Some(generator.downgrade());
        });
        let _ = panel.set_value_internal(
            PropertyIndex(PROP_VIRTUALIZINGPANEL_ITEMCONTAINERGENERATOR),
            Value::Object(generator.clone()),
        );
        ItemContainerGenerator::remove_all(&generator);
        Some(generator)
    }

    /// `AddInternalChild` (`:159-172`): appends a generated container to the panel's children.
    pub fn add_internal_child(
        panel: &Strong<DependencyObject>,
        child: Strong<DependencyObject>,
    ) {
        if let Some(children) = Panel::children(panel) {
            let _ = UIElementCollection::append(&children, Value::Object(child));
        }
    }

    /// `InsertInternalChild` (`:174-188`): inserts a generated container at `index`.
    pub fn insert_internal_child(
        panel: &Strong<DependencyObject>,
        index: u32,
        child: Strong<DependencyObject>,
    ) {
        if let Some(children) = Panel::children(panel) {
            let _ = UIElementCollection::insert_at(&children, index, Value::Object(child));
        }
    }

    /// `RemoveInternalChildRange` (`:190-202`): removes `range` children starting at `index`.
    pub fn remove_internal_child_range(
        panel: &Strong<DependencyObject>,
        index: u32,
        range: u32,
    ) {
        if let Some(children) = Panel::children(panel) {
            for _ in 0..range {
                let _ = UIElementCollection::remove_at(&children, index);
            }
        }
    }

    /// `OnClearChildren` overridable (`:214-220`).
    pub fn on_clear_children(panel: &Strong<DependencyObject>) {
        if let Some(hook) = panel
            .class()
            .overrides_chain::<VirtualizingPanelOverrides>()
            .find_map(|table| table.on_clear_children)
        {
            hook(panel);
        }
    }

    /// `BringIndexIntoView` overridable (`:222-228`).
    pub fn bring_index_into_view(panel: &Strong<DependencyObject>, index: i32) {
        if let Some(hook) = panel
            .class()
            .overrides_chain::<VirtualizingPanelOverrides>()
            .find_map(|table| table.bring_index_into_view)
        {
            hook(panel, index);
        }
    }

    /// `OnItemsChanged` overridable (`:204-212`).
    pub fn on_items_changed(panel: &Strong<DependencyObject>, args: &ItemsChangedEventArgs) {
        if let Some(hook) = panel
            .class()
            .overrides_chain::<VirtualizingPanelOverrides>()
            .find_map(|table| table.on_items_changed)
        {
            hook(panel, args);
        }
    }
}

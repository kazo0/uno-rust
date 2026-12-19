//! `Microsoft.UI.Xaml.Controls.NavigationViewItemBase`: the base of the NavigationView's menu
//! items (`CTRL-03`).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemBase.cpp
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemBase.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItemBase.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItemBase.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.NavigationViewItemBase
//!
//! A `ContentControl` carrying the shared `IsSelected` property plus the position/depth the
//! NavigationView assigns to each realized container (`NavigationViewRepeaterPosition`). The
//! owning NavigationView holds the container weakly, so a removed item is not rooted by it
//! (`SetNavigationViewParent`).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_NAVIGATIONVIEWITEMBASE_ISSELECTED, TYPE_NAVIGATIONVIEWITEMBASE,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};

use crate::content_control::{
    CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set,
};
use crate::control::{ControlData, control_drain_class_data, create_control_with};

/// `NavigationViewRepeaterPosition::LeftNav` (0): an item in the left pane's main list.
pub const POSITION_LEFT_NAV: i64 = 0;
/// `NavigationViewRepeaterPosition::TopPrimary` (1): an item in the top pane's primary list.
pub const POSITION_TOP_PRIMARY: i64 = 1;
/// `NavigationViewRepeaterPosition::TopOverflow` (2): an item in the top pane's overflow list.
pub const POSITION_TOP_OVERFLOW: i64 = 2;
/// `NavigationViewRepeaterPosition::LeftFooter` (3): an item in the left pane's footer list.
pub const POSITION_LEFT_FOOTER: i64 = 3;
/// `NavigationViewRepeaterPosition::TopFooter` (4): an item in the top pane's footer list.
pub const POSITION_TOP_FOOTER: i64 = 4;

pub(crate) static NAVIGATION_VIEW_ITEM_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_navigation_view_item_base),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(item_base_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    ..ClassVTable::EMPTY
};

/// Per-item state (`NavigationViewItemBase` members, plus the shared template state the header
/// and separator use).
#[derive(Default)]
pub(crate) struct NavigationViewItemBaseData {
    /// `m_position` (`NavigationViewRepeaterPosition`; default `LeftNav`).
    position: i64,
    /// `m_depth`: nesting depth in the menu tree.
    depth: i32,
    /// `m_navigationView`: the owning NavigationView, held weakly.
    navigation_view: Option<Weak<DependencyObject>>,
    /// `m_appliedTemplate` (header/separator).
    pub(crate) applied_template: bool,
    /// `m_rootGrid` (header/separator): the template's root grid for indentation.
    pub(crate) root_grid: Option<Weak<DependencyObject>>,
    /// `m_isClosedCompact` (header/separator).
    pub(crate) is_closed_compact: bool,
}

fn create_navigation_view_item_base(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_control_with(type_index, &NAVIGATION_VIEW_ITEM_BASE_VTABLE);
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(NavigationViewItemBaseData::default()));
    });
    item
}

fn item_base_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    if change.property != PropertyIndex(PROP_NAVIGATIONVIEWITEMBASE_ISSELECTED) {
        return;
    }
    if let Some(item) = Weak::from_ref(object).upgrade() {
        crate::navigation::on_item_is_selected_changed(&item);
    }
}

pub(crate) fn with_base_data<R>(
    item: &DependencyObject,
    f: impl FnOnce(&NavigationViewItemBaseData) -> R,
) -> Option<R> {
    item.class_data::<ControlData, _>(|data| {
        let extra = data.extra.as_ref()?;
        if let Some(base) = extra.downcast_ref::<NavigationViewItemBaseData>() {
            return Some(f(base));
        }
        extra
            .downcast_ref::<crate::navigation::navigation_view_item::ItemData>()
            .map(|data| f(&data.base))
    })
    .flatten()
}

pub(crate) fn with_base_data_mut<R>(
    item: &DependencyObject,
    f: impl FnOnce(&mut NavigationViewItemBaseData) -> R,
) -> Option<R> {
    item.class_data_mut::<ControlData, _>(|data| {
        let extra = data.extra.as_mut()?;
        if let Some(base) = extra.downcast_mut::<NavigationViewItemBaseData>() {
            return Some(f(base));
        }
        extra
            .downcast_mut::<crate::navigation::navigation_view_item::ItemData>()
            .map(|data| f(&mut data.base))
    })
    .flatten()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.NavigationViewItemBase`.
pub struct NavigationViewItemBase;

impl NavigationViewItemBase {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_VIEW_ITEM_BASE_VTABLE
    }

    /// Creates a bare item base (not activatable directly; the base of the concrete item types).
    pub fn create() -> Strong<DependencyObject> {
        create_navigation_view_item_base(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE))
    }

    /// `IsSelected`.
    pub fn is_selected(item: &DependencyObject) -> bool {
        matches!(
            item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEMBASE_ISSELECTED)),
            Value::Bool(true)
        )
    }

    /// Writes `IsSelected` through the ordinary property path (the selection code sets it).
    pub fn set_is_selected(item: &DependencyObject, selected: bool) {
        let _ = item.set_value(
            PropertyIndex(PROP_NAVIGATIONVIEWITEMBASE_ISSELECTED),
            Value::Bool(selected),
        );
    }

    /// `Position()`: the container position the NavigationView assigned.
    pub fn position(item: &DependencyObject) -> i64 {
        with_base_data(item, |data| data.position).unwrap_or(POSITION_LEFT_NAV)
    }

    /// `Position(value)`: sets the position and updates the item's visual state when it changed.
    pub fn set_position(item: &Strong<DependencyObject>, position: i64) {
        let changed = with_base_data_mut(item, |data| {
            if data.position == position {
                false
            } else {
                data.position = position;
                true
            }
        })
        .unwrap_or(false);
        if changed {
            crate::navigation::refresh_item_visual_state(item);
        }
    }

    /// `Depth()`: the item's nesting depth.
    pub fn depth(item: &DependencyObject) -> i32 {
        with_base_data(item, |data| data.depth).unwrap_or(0)
    }

    /// `Depth(value)`: sets the depth (the item updates its indentation).
    pub fn set_depth(item: &Strong<DependencyObject>, depth: i32) {
        let changed = with_base_data_mut(item, |data| {
            if data.depth == depth {
                false
            } else {
                data.depth = depth;
                true
            }
        })
        .unwrap_or(false);
        if changed {
            crate::navigation::refresh_item_visual_state(item);
        }
    }

    /// `GetNavigationView()`: the owning NavigationView, if still alive (falling back to the
    /// nearest NavigationView ancestor for an item realized without `Prepare`).
    pub fn navigation_view(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_base_data(item, |data| data.navigation_view.as_ref().and_then(Weak::upgrade))
            .flatten()
            .or_else(|| crate::navigation::find_navigation_view(item))
    }

    /// `SetNavigationViewParent(navigationView)`: stores the owner weakly.
    pub fn set_navigation_view_parent(
        item: &DependencyObject,
        navigation_view: Option<&Strong<DependencyObject>>,
    ) {
        with_base_data_mut(item, |data| {
            data.navigation_view = navigation_view.map(Strong::downgrade);
        });
    }
}

//! `Microsoft.UI.Xaml.Controls.ListViewBase`: the virtualising list base of `ListView` and
//! `GridView` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBase_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBase_Partial_Selection.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBaseItem_Partial.cpp (item click/keyboard)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/ListViewBase.cs
//! Implements: Microsoft.UI.Xaml.Controls.ListViewBase
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase_Items.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.Measure.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBaseItem.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_GridView_Items.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleListView.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_ListViewBaseAutomationPeer.cs
//!
//! Ported:
//! - Containers through the Phase 7 `ItemContainerGenerator` and the virtualising panels: a
//!   `ListView` generates `ListViewItem` containers (its default `ItemsPanel` is an
//!   `ItemsStackPanel`), a `GridView` generates `GridViewItem` containers (default
//!   `ItemsWrapGrid`); the `ItemsControl` `IGeneratorHost` surface (`ItemsControl::create_derived`
//!   and the `ItemsControlOverrides` table here) drives generation, preparation and recycling
//!   (`GetContainerForItemOverride`/`IsItemItsOwnContainerOverride`/`PrepareContainerForItemOverride`/
//!   `ClearContainerForItemOverride`, ListViewBase_Partial.cpp:238-420). A virtualising panel
//!   realises only the containers in its viewport and recycles them through the generator; the
//!   control never materialises every container.
//! - Selection modes `None`/`Single`/`Multiple`/`Extended` (`OnSelectionModeChanged`,
//!   ListViewBase_Partial_Selection.cpp:49-90; `CanSelectMultiple` :95-110), `SelectedItems` and
//!   `SingleSelectionFollowsFocus`, over the shared `Selector` selection engine.
//! - `IsItemClickEnabled`/`ItemClick` and `IsSwipeEnabled`/`CanDragItems`/`CanReorderItems`
//!   properties (stored; drag/drop and swipe gestures are v2 TREE-10), the `ItemClick` raise on
//!   click/Space/Enter (`OnItemClicked`, ListViewBase.cs:610-650), and keyboard selection
//!   (Space/Ctrl+Space, Shift+arrows in Extended, Ctrl+A in a multi-select mode).
//! - `ListViewBaseAutomationPeer` (`list_view_base_automation_peer.rs`), subclassed by
//!   `ListViewAutomationPeer` and `GridViewAutomationPeer`.
//!
//! - Grouping (`ListViewBase_Partial.cpp` grouping paths, `ItemsControl::SetIsGrouping`):
//!   a grouped `CollectionViewSource` (or its `View`) as `ItemsSource` turns `IsGrouping` on;
//!   the items are the view's flattened group items, so selection and keyboard indices run over
//!   every group in order. [`ListViewBase::groups`], [`ListViewBase::group_index_from_item_index`]
//!   and [`ListViewBase::group_style_for_group`] (`GetGroupStyle(group, 0)`) expose the groups;
//!   [`ListViewBase::is_group_header_visible`] applies `GroupStyle.HidesIfEmpty`;
//!   [`ListViewBase::configure_group_header`] hands a realised group header to the
//!   `ModernCollectionBasePanel` sticky-header module.
//! - `ContainerContentChanging` on container preparation and clearing
//!   (`virtualization::modern_collection_base_panel_container_content_changing`).
//!
//! Container preparation and selection callbacks never run under a held borrow (ADR 0003,
//! T-08-10): the selection engine lives in `selector.rs` with a re-entrancy queue, and
//! `PrepareContainerForItemOverride` reads the selection out before touching the container.

use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_GETTINGFOCUS, EVENT_UIELEMENT_KEYDOWN, PROP_CONTROL_ISENABLED,
    PROP_LISTVIEWBASE_CANDRAGITEMS, PROP_LISTVIEWBASE_CANREORDERITEMS,
    PROP_LISTVIEWBASE_ISITEMCLICKENABLED, PROP_LISTVIEWBASE_ISMULTISELECTCHECKBOXENABLED,
    PROP_LISTVIEWBASE_ISSWIPEENABLED,
    PROP_LISTVIEWBASE_SELECTEDITEMS, PROP_LISTVIEWBASE_SELECTIONMODE,
    PROP_LISTVIEWBASE_SINGLESELECTIONFOLLOWSFOCUS, TYPE_GRIDVIEW, TYPE_LISTVIEWBASE,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::event_manager::add_handler_record;
use crate::item_collection::ItemCollection;
use crate::items_control::{ItemsControl, ItemsControlOverrides};
use crate::keyboard::KeyRoutedEventArgs;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::selectors::grid_view_item::GridViewItem;
use crate::selectors::collection_view_source::{self, CollectionViewGroup};
use crate::selectors::list_view_base_automation_peer;
use crate::selectors::list_view_item::ListViewItem;
use crate::selectors::selector::{self, SELECTOR_VTABLE};
pub use crate::selectors::selector::ItemClickEventArgs;
use crate::selectors::selector_item::{self, is_selector_item};
use crate::virtualization::modern_collection_base_panel_container_content_changing as container_content_changing;

/// `ListViewSelectionMode.None`.
pub const LIST_VIEW_SELECTION_MODE_NONE: i64 = 0;
/// `ListViewSelectionMode.Single`.
pub const LIST_VIEW_SELECTION_MODE_SINGLE: i64 = 1;
/// `ListViewSelectionMode.Multiple`.
pub const LIST_VIEW_SELECTION_MODE_MULTIPLE: i64 = 2;
/// `ListViewSelectionMode.Extended`.
pub const LIST_VIEW_SELECTION_MODE_EXTENDED: i64 = 3;

static LIST_VIEW_BASE_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    get_container_for_item_override: Some(get_container_for_item),
    is_item_its_own_container_override: Some(is_item_its_own_container),
    prepare_container_for_item_override: Some(prepare_container),
    clear_container_for_item_override: Some(clear_container),
    on_items_changed: Some(on_items_changed),
    ..ItemsControlOverrides::NONE
};

pub(crate) static LIST_VIEW_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWBASE),
    base: Some(&SELECTOR_VTABLE),
    create: Some(create_list_view_base),
    validate_set: SELECTOR_VTABLE.validate_set,
    on_property_changed: Some(list_view_base_property_changed),
    for_each_child: SELECTOR_VTABLE.for_each_child,
    drain_class_data: SELECTOR_VTABLE.drain_class_data,
    overrides: Some(&LIST_VIEW_BASE_OVERRIDES),
    on_apply_template: SELECTOR_VTABLE.on_apply_template,
    on_create_automation_peer: Some(list_view_base_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_list_view_base(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_list_view_base_derived(type_index, &LIST_VIEW_BASE_VTABLE)
}

/// Creates a `ListViewBase` subclass instance with `vtable` (the shared setup for `ListView`
/// and `GridView`).
pub(crate) fn create_list_view_base_derived(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let control = selector::create_selector_derived(type_index, vtable);
    let selected_items = ItemCollection::create();
    let _ = control.set_value_internal(
        PropertyIndex(PROP_LISTVIEWBASE_SELECTEDITEMS),
        Value::Object(selected_items),
    );
    add_handler_record(
        &control,
        EventIndex(EVENT_UIELEMENT_KEYDOWN),
        on_key_down as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    add_handler_record(
        &control,
        EventIndex(EVENT_UIELEMENT_GETTINGFOCUS),
        selector::on_getting_focus as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    control
}

fn get_container_for_item(control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    if is_assignable_from(TypeIndex(TYPE_GRIDVIEW), control.type_index()) {
        GridViewItem::create()
    } else {
        ListViewItem::create()
    }
}

fn is_item_its_own_container(_control: &Strong<DependencyObject>, item: &Value) -> bool {
    matches!(item, Value::Object(object) if is_selector_item(object))
}

fn prepare_container(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::prepare_container_for_item_override_default(control, container, item);
    selector::prepare_selector_container(control, container, item);
    selector_item::reset_interaction(container);
    container_content_changing::on_container_prepared(control, container, item);
}

fn clear_container(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::clear_container_for_item_override_default(control, container, item);
    selector::clear_selector_container(control, container);
    selector_item::reset_interaction(container);
    container_content_changing::on_container_cleared(control, container, item);
}

fn list_view_base_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(hook) = SELECTOR_VTABLE.on_property_changed {
        hook(object, change);
    }
    let Some(control) = uno_base::Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_LISTVIEWBASE_SELECTIONMODE => selector::on_selection_mode_changed(&control),
        PROP_LISTVIEWBASE_ISMULTISELECTCHECKBOXENABLED | PROP_LISTVIEWBASE_ISITEMCLICKENABLED => {
            // Snapshot realized containers before a custom state manager can change the list.
            if let Some(panel) = ItemsControl::items_panel_root(&control)
                && let Some(children) = crate::Panel::children(&panel)
            {
                let items: Vec<_> = (0..crate::UIElementCollection::size(&children))
                    .filter_map(|index| match crate::UIElementCollection::get_at(&children, index) {
                        Ok(Value::Object(item)) if is_selector_item(&item) => Some(item),
                        _ => None,
                    })
                    .collect();
                for item in items {
                    selector_item::change_visual_state(&item, false);
                }
            }
        }
        uno_meta::tables::PROP_ITEMSCONTROL_ITEMSSOURCE => update_grouping(&control),
        PROP_CONTROL_ISENABLED => {
            let enabled = matches!(
                control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
                Value::Bool(true)
            );
            let _ = crate::visual_state_manager::VisualStateManager::go_to_state(
                &control,
                if enabled { "Normal" } else { "Disabled" },
                true,
            );
        }
        _ => {}
    }
}

/// The groups of the `ItemsSource`, when it is a grouped `CollectionViewSource` or its view.
fn source_groups(control: &DependencyObject) -> Option<Vec<CollectionViewGroup>> {
    match control.get_value(PropertyIndex(uno_meta::tables::PROP_ITEMSCONTROL_ITEMSSOURCE)) {
        Value::Object(source) => collection_view_source::groups(&source),
        _ => None,
    }
}

/// `SetIsGrouping`: grouping follows the `ItemsSource`'s grouped view.
fn update_grouping(control: &DependencyObject) {
    let grouped = source_groups(control).is_some();
    if ItemsControl::is_grouping(control) != grouped {
        ItemsControl::set_is_grouping(control, grouped);
    }
}

fn on_items_changed(control: &Strong<DependencyObject>, _change: uno_props::CollectionChange, _index: u32) {
    update_grouping(control);
}

extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(control) = uno_base::Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>() else {
        return;
    };
    let key = key_args.key();
    let modifiers = key_args.modifiers();
    if selector::handle_key(&control, key, modifiers) {
        args.set_handled(true);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ListViewBase`; instances are
/// `Strong<DependencyObject>`.
pub struct ListViewBase;

impl ListViewBase {
    /// The class vtable, for base chaining by `ListView` and `GridView`.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_BASE_VTABLE
    }

    /// Creates a `ListViewBase` (abstract in the API model).
    pub fn create() -> Strong<DependencyObject> {
        create_list_view_base(TypeIndex(TYPE_LISTVIEWBASE))
    }

    /// `ListViewBase.SelectionMode` (a `ListViewSelectionMode` enum value).
    pub fn selection_mode(control: &DependencyObject) -> i64 {
        match control.get_value(PropertyIndex(PROP_LISTVIEWBASE_SELECTIONMODE)) {
            Value::Enum(mode) => mode,
            _ => LIST_VIEW_SELECTION_MODE_SINGLE,
        }
    }

    /// Sets `ListViewBase.SelectionMode`.
    pub fn set_selection_mode(control: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_LISTVIEWBASE_SELECTIONMODE),
            Value::Enum(mode),
        )
    }

    /// `ListViewBase.SelectedItems` (the live selection collection).
    pub fn selected_items(control: &DependencyObject) -> Strong<DependencyObject> {
        match control.get_value(PropertyIndex(PROP_LISTVIEWBASE_SELECTEDITEMS)) {
            Value::Object(collection) => collection,
            _ => unreachable!("a ListViewBase is created with its SelectedItems collection"),
        }
    }

    /// `ListViewBase.IsItemClickEnabled`.
    pub fn is_item_click_enabled(control: &DependencyObject) -> bool {
        matches!(
            control.get_value(PropertyIndex(PROP_LISTVIEWBASE_ISITEMCLICKENABLED)),
            Value::Bool(true)
        )
    }

    /// Sets `ListViewBase.IsItemClickEnabled`.
    pub fn set_is_item_click_enabled(
        control: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_LISTVIEWBASE_ISITEMCLICKENABLED),
            Value::Bool(value),
        )
    }

    /// `ListViewBase.IsSwipeEnabled`.
    pub fn is_swipe_enabled(control: &DependencyObject) -> bool {
        matches!(
            control.get_value(PropertyIndex(PROP_LISTVIEWBASE_ISSWIPEENABLED)),
            Value::Bool(true)
        )
    }

    /// Sets `ListViewBase.IsSwipeEnabled`.
    pub fn set_is_swipe_enabled(
        control: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_LISTVIEWBASE_ISSWIPEENABLED),
            Value::Bool(value),
        )
    }

    /// `ListViewBase.CanDragItems`.
    pub fn can_drag_items(control: &DependencyObject) -> bool {
        matches!(
            control.get_value(PropertyIndex(PROP_LISTVIEWBASE_CANDRAGITEMS)),
            Value::Bool(true)
        )
    }

    /// Sets `ListViewBase.CanDragItems`.
    pub fn set_can_drag_items(control: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_LISTVIEWBASE_CANDRAGITEMS),
            Value::Bool(value),
        )
    }

    /// `ListViewBase.CanReorderItems`.
    pub fn can_reorder_items(control: &DependencyObject) -> bool {
        matches!(
            control.get_value(PropertyIndex(PROP_LISTVIEWBASE_CANREORDERITEMS)),
            Value::Bool(true)
        )
    }

    /// Sets `ListViewBase.CanReorderItems`.
    pub fn set_can_reorder_items(
        control: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_LISTVIEWBASE_CANREORDERITEMS),
            Value::Bool(value),
        )
    }

    /// `ListViewBase.IsMultiSelectCheckBoxEnabled`.
    pub fn is_multi_select_check_box_enabled(control: &DependencyObject) -> bool {
        matches!(
            control.get_value(PropertyIndex(PROP_LISTVIEWBASE_ISMULTISELECTCHECKBOXENABLED)),
            Value::Bool(true)
        )
    }

    /// Sets `ListViewBase.IsMultiSelectCheckBoxEnabled`.
    pub fn set_is_multi_select_check_box_enabled(
        control: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_LISTVIEWBASE_ISMULTISELECTCHECKBOXENABLED),
            Value::Bool(value),
        )
    }

    /// `ListViewBase.SingleSelectionFollowsFocus`.
    pub fn single_selection_follows_focus(control: &DependencyObject) -> bool {
        matches!(
            control.get_value(PropertyIndex(PROP_LISTVIEWBASE_SINGLESELECTIONFOLLOWSFOCUS)),
            Value::Bool(true)
        )
    }

    /// Sets `ListViewBase.SingleSelectionFollowsFocus`.
    pub fn set_single_selection_follows_focus(
        control: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_LISTVIEWBASE_SINGLESELECTIONFOLLOWSFOCUS),
            Value::Bool(value),
        )
    }

    /// `ListViewBase.SelectAll`: selects every item when the selection mode allows multiple.
    pub fn select_all(control: &Strong<DependencyObject>) {
        selector::request_select_all(control);
    }

    /// `ListViewBase.DeselectRange` over the whole collection.
    pub fn deselect_all(control: &Strong<DependencyObject>) {
        selector::request_deselect_all(control);
    }

    /// GetGroupHeaderContainerForItemOverride and PrepareContainerForGroupHeader.
    pub(crate) fn prepare_group_header(control: &DependencyObject, group: &Value) -> Strong<DependencyObject> {
        use crate::selectors::grid_view_header_item::GridViewHeaderItem;
        use crate::selectors::list_view_base_header_item::ListViewBaseHeaderItem;
        use crate::selectors::list_view_header_item::ListViewHeaderItem;
        use crate::{ContentControl, GroupStyle};
        use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR, PROP_FRAMEWORKELEMENT_STYLE};

        let header = if is_assignable_from(TypeIndex(TYPE_GRIDVIEW), control.type_index()) {
            GridViewHeaderItem::create()
        } else {
            ListViewHeaderItem::create()
        };
        ListViewBaseHeaderItem::set_parent(&header, Some(control));
        if let Some(style) = ItemsControl::get_group_style(control, group, 0) {
            if let Some(container_style) = GroupStyle::header_container_style(&style) {
                let _ = header.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(container_style));
            }
            if let Some(template) = GroupStyle::header_template(&style) {
                let _ = ContentControl::set_content_template(&header, Some(&template));
            } else if let Some(selector) = GroupStyle::header_template_selector(&style) {
                let _ = header.set_value(
                    PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR), Value::Object(selector),
                );
            }
        }
        let _ = ContentControl::set_content(&header, group.clone());
        header
    }

    /// The `CollectionViewGroup`s of a grouped `ItemsSource` (empty when not grouping).
    pub fn groups(control: &DependencyObject) -> Vec<CollectionViewGroup> {
        source_groups(control).unwrap_or_default()
    }

    /// The group holding the item at `index`, or -1 (not grouping, or out of range).
    pub fn group_index_from_item_index(control: &DependencyObject, index: u32) -> i32 {
        Self::groups(control)
            .iter()
            .position(|group| group.start <= index && index < group.start + group.count)
            .map_or(-1, |position| position as i32)
    }

    /// `GetGroupStyle(group, level 0)` for `group_index`.
    pub fn group_style_for_group(control: &DependencyObject, group_index: u32) -> Option<Strong<DependencyObject>> {
        let group = Self::groups(control).get(group_index as usize)?.group.clone();
        ItemsControl::get_group_style(control, &group, 0)
    }

    /// Whether the header of `group_index` is shown: an empty group hides its header only when
    /// its `GroupStyle.HidesIfEmpty` is set.
    pub fn is_group_header_visible(control: &DependencyObject, group_index: u32) -> bool {
        let Some(group) = Self::groups(control).get(group_index as usize).cloned() else {
            return false;
        };
        let hides = Self::group_style_for_group(control, group_index)
            .is_some_and(|style| crate::group_style::GroupStyle::hides_if_empty(&style));
        group.count > 0 || !hides
    }

    /// Configures `header` (a realised header for `group_index`, at `bounds` in the items
    /// panel) as a sticky header of the `ModernCollectionBasePanel` host; the group's bottom is
    /// the next group's header top when given.
    pub fn configure_group_header(
        control: &DependencyObject,
        header: &Strong<DependencyObject>,
        group_index: u32,
        bounds: uno_types::RectF,
        group_bottom: Option<f64>,
    ) -> bool {
        let Some(panel) = ItemsControl::items_panel_root(control).filter(|panel| {
            crate::virtualization::modern_collection_base_panel::ModernCollectionBasePanel::is_modern_collection_base_panel(panel)
        }) else {
            return false;
        };
        crate::virtualization::modern_collection_base_panel_sticky_headers::configure_sticky_header(
            &panel,
            header,
            group_index as i32,
            bounds,
            group_bottom,
        );
        true
    }
}

// ---- the ListView/GridView default styles (generic.xaml) ---------------------------------------

use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CONTROL_TEMPLATE, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS,
    PROP_BORDER_CHILD, PROP_CONTENTCONTROL_CONTENT, PROP_BORDER_CORNERRADIUS,
    PROP_CONTROL_BACKGROUND, PROP_CONTROL_BORDERBRUSH,
    PROP_CONTROL_BORDERTHICKNESS, PROP_CONTROL_CORNERRADIUS, PROP_CONTROL_PADDING,
    PROP_CONTROL_TABNAVIGATION, PROP_ITEMSPRESENTER_FOOTER, PROP_ITEMSPRESENTER_FOOTERTEMPLATE,
    PROP_ITEMSPRESENTER_FOOTERTRANSITIONS, PROP_ITEMSPRESENTER_HEADER,
    PROP_ITEMSPRESENTER_HEADERTEMPLATE, PROP_ITEMSPRESENTER_HEADERTRANSITIONS,
    PROP_ITEMSPRESENTER_PADDING, PROP_LISTVIEWBASE_FOOTER, PROP_LISTVIEWBASE_FOOTERTEMPLATE,
    PROP_LISTVIEWBASE_FOOTERTRANSITIONS, PROP_LISTVIEWBASE_HEADER,
    PROP_LISTVIEWBASE_HEADERTEMPLATE, PROP_LISTVIEWBASE_HEADERTRANSITIONS,
    PROP_SCROLLVIEWER_BRINGINTOVIEWONFOCUSCHANGE, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_ISDEFERREDSCROLLINGENABLED,
    PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, PROP_SCROLLVIEWER_ISVERTICALRAILENABLED,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
    PROP_SCROLLVIEWER_ZOOMMODE, PROP_UIELEMENT_ISTABSTOP, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS,
    TYPE_LISTVIEW,
};
use uno_styling::{ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};

use crate::border::Border;
use crate::control_template::ControlTemplate;
use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::items_presenter::ItemsPresenter;
use crate::scrolling::scroll_viewer::ScrollViewer;

/// `ScrollBarVisibility.Disabled`/`Auto` (generic.xaml's ListView/GridView ScrollViewer
/// setters); `ScrollMode.Disabled`/`Enabled`; `ZoomMode.Disabled`.
const SCROLLBAR_DISABLED: i64 = 0;
const SCROLLBAR_AUTO: i64 = 1;
const SCROLLMODE_DISABLED: i64 = 0;
const SCROLLMODE_ENABLED: i64 = 1;
const ZOOMMODE_DISABLED: i64 = 0;

/// The shared ListView/GridView template (generic.xaml:9285-9348, :9384-9410): a `Border` over
/// a `ScrollViewer` (every `ScrollViewer.*` attached property template-bound) around the
/// `ItemsPresenter`, which hosts the header, the items panel and the footer.
fn list_base_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let border = Border::create();
    for (target, source) in [
        (PROP_BORDER_BACKGROUND, PROP_CONTROL_BACKGROUND),
        (PROP_BORDER_BORDERBRUSH, PROP_CONTROL_BORDERBRUSH),
        (PROP_BORDER_BORDERTHICKNESS, PROP_CONTROL_BORDERTHICKNESS),
        (PROP_BORDER_CORNERRADIUS, PROP_CONTROL_CORNERRADIUS),
    ] {
        cx.template_bind(&border, PropertyIndex(target), PropertyIndex(source));
    }

    let scroll_viewer = ScrollViewer::create();
    let _ = cx.register_name("ScrollViewer", &scroll_viewer);
    for property in [
        PROP_CONTROL_TABNAVIGATION,
        PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
        PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
        PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
        PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
        PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED,
        PROP_SCROLLVIEWER_ISVERTICALRAILENABLED,
        PROP_SCROLLVIEWER_ZOOMMODE,
        PROP_SCROLLVIEWER_ISDEFERREDSCROLLINGENABLED,
        PROP_SCROLLVIEWER_BRINGINTOVIEWONFOCUSCHANGE,
    ] {
        cx.template_bind(&scroll_viewer, PropertyIndex(property), PropertyIndex(property));
    }

    let presenter = ItemsPresenter::create();
    for (target, source) in [
        (PROP_ITEMSPRESENTER_HEADER, PROP_LISTVIEWBASE_HEADER),
        (PROP_ITEMSPRESENTER_HEADERTEMPLATE, PROP_LISTVIEWBASE_HEADERTEMPLATE),
        (PROP_ITEMSPRESENTER_HEADERTRANSITIONS, PROP_LISTVIEWBASE_HEADERTRANSITIONS),
        (PROP_ITEMSPRESENTER_FOOTER, PROP_LISTVIEWBASE_FOOTER),
        (PROP_ITEMSPRESENTER_FOOTERTEMPLATE, PROP_LISTVIEWBASE_FOOTERTEMPLATE),
        (PROP_ITEMSPRESENTER_FOOTERTRANSITIONS, PROP_LISTVIEWBASE_FOOTERTRANSITIONS),
        (PROP_ITEMSPRESENTER_PADDING, PROP_CONTROL_PADDING),
    ] {
        cx.template_bind(&presenter, PropertyIndex(target), PropertyIndex(source));
    }

    let _ = scroll_viewer.set_value(
        PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
        Value::Object(presenter),
    );
    let _ = border.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(scroll_viewer));
    border
}

/// Builds and registers the generic.xaml default style of `target` (`ListView` :9261-9350 or
/// `GridView` :9349-9412) in the framework generic dictionary, once per thread. The
/// `ItemContainerTransitions` setters (AddDelete/ContentTheme/Reorder/Entrance) are Phase 9
/// animation types and are not set yet.
fn register_list_base_default_style(target: TypeIndex, padding: Option<(f64, f64, f64, f64)>) {
    let style = Style::create_for_target(target);
    let template = ControlTemplate::create_for_target(target, TemplateFactory::new(list_base_template));
    let setters = Style::setters(&style);
    let setters_add = |property: u32, value: Value| {
        let setter = Setter::create_with(PropertyIndex(property), value);
        let _ = SetterBaseCollection::add(&setters, &setter);
    };
    setters_add(PROP_UIELEMENT_ISTABSTOP, Value::Bool(false));
    // `KeyboardNavigationMode.Once`.
    setters_add(PROP_CONTROL_TABNAVIGATION, Value::Enum(2));
    for (property, value) in [
        (PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, SCROLLBAR_DISABLED),
        (PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, SCROLLBAR_AUTO),
        (PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, SCROLLMODE_DISABLED),
        (PROP_SCROLLVIEWER_VERTICALSCROLLMODE, SCROLLMODE_ENABLED),
        (PROP_SCROLLVIEWER_ZOOMMODE, ZOOMMODE_DISABLED),
    ] {
        setters_add(property, Value::Enum(value));
    }
    setters_add(PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, Value::Bool(false));
    setters_add(PROP_SCROLLVIEWER_ISVERTICALRAILENABLED, Value::Bool(true));
    setters_add(PROP_SCROLLVIEWER_ISDEFERREDSCROLLINGENABLED, Value::Bool(false));
    setters_add(PROP_SCROLLVIEWER_BRINGINTOVIEWONFOCUSCHANGE, Value::Bool(true));
    setters_add(PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, Value::Bool(true));
    if let Some((left, top, right, bottom)) = padding {
        setters_add(
            PROP_CONTROL_PADDING,
            Value::Struct(uno_props::StructValue::Thickness(uno_types::Thickness {
                left,
                top,
                right,
                bottom,
            })),
        );
    }
    setters_add(PROP_CONTROL_TEMPLATE, Value::Object(template));
    ResourceDictionary::insert(
        &uno_styling::framework_generic(),
        ResourceKey::type_key(target),
        Value::Object(style),
    );
}

thread_local! {
    static LIST_BASE_STYLES_REGISTERED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Registers the generic.xaml `ListView` (:9261-9350) and `GridView` (:9349-9412) default
/// styles in the framework generic dictionary, once per thread; called from both creators like
/// the header containers' styles.
pub(crate) fn ensure_list_base_default_styles() {
    if !LIST_BASE_STYLES_REGISTERED.with(|flag| flag.replace(true)) {
        register_list_base_default_style(TypeIndex(TYPE_LISTVIEW), None);
        register_list_base_default_style(TypeIndex(TYPE_GRIDVIEW), Some((0.0, 0.0, 0.0, 10.0)));
    }
}

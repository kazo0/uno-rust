//! `Microsoft.UI.Xaml.Controls.NavigationView`: the collapsible navigation pane with menu
//! items, selection and the settings item (`CTRL-03`, ROADMAP 08-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationView.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationView.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationView.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationView.Header.cs
//! Implements: Microsoft.UI.Xaml.Controls.NavigationView
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs
//!
//! The core port covers the left-side pane display modes (`Left`, `LeftCompact`, `LeftMinimal`
//! and `Auto`'s thresholds), the pane toggle button, the back button (`BackRequested`),
//! `MenuItems`/`FooterMenuItems`/`MenuItemsSource`, the typed settings item, selection
//! (`SelectedItem` -> `SelectionChanged`, `IsSelected` on items), `ItemInvoked`, and the
//! `NavigationViewTemplateSettings` the template binds to. `PaneDisplayMode = Top`, the overflow
//! menu, keyboard traversal and the automation peers are 08-16 (`NavigationView` top mode,
//! overflow, keyboard/focus and peers).
//!
//! **Template.** `OnApplyTemplate` looks up the Fluent template parts (`TogglePaneButton`,
//! `NavigationViewBackButton`, `NavigationViewCloseButton`, `MenuItemsHost`,
//! `FooterMenuItemsHost`, `HeaderContent`, `ContentGrid`, `PaneHeaderContentBorder`,
//! `PaneCustomContentBorder`, `FooterContentBorder`, `ContentPresenter`, ...), hooks the button
//! `Click` handlers and sets each `ItemsRepeater`'s `ItemsSource` to the menu collections with a
//! `NavigationViewItemsFactory`-style element factory that returns a `NavigationViewItem` item
//! as its own container (`NavigationViewItemsFactory.cpp`). Every part is optional: a template
//! without it (or a partially built one) leaves that feature off, never panics.
//!
//! **Display modes** (`UpdateAdaptiveLayout`, :1412-1491). `Left` is `Expanded`, `LeftCompact`
//! is `Compact`, `LeftMinimal` is `Minimal`; `Auto` picks by `ActualWidth` against
//! `ExpandedModeThresholdWidth` / `CompactModeThresholdWidth`. `SetDisplayMode` goes to the
//! `DisplayModeGroup` state (`Expanded`/`Compact`/`Minimal`/`MinimalWithBackButton`) and raises
//! `DisplayModeChanged`. In `Expanded` the pane opens unless the user force-closed it; in
//! `Minimal` it closes.
//!
//! **Selection** (`ChangeSelection`, :2318-2425). `SelectedItem` changes unselect the previous
//! container (`IsSelected = false`), select the new one, and raise `SelectionChanged` with the
//! selected item, whether it is the settings item, and the container. Invoking an item
//! (`OnNavigationViewItemInvoked`, :1021-1052) selects it when `SelectsOnInvoked`, raises
//! `ItemInvoked` (before `SelectionChanged`), toggles `IsExpanded` when the item has children,
//! and closes the pane in a non-`Expanded` mode when the item is a leaf. The settings item is a
//! typed `NavigationViewItem` sentinel compared by identity, never a string path (T-08-18).
//!
//! No `RefCell` borrow is held across `ItemInvoked`, `SelectionChanged` or `BackRequested`
//! callbacks (ADR 0003): every handler copies the state it needs out of class data first.
//! Frame navigation is the app's job (`Frame`/`Page`, 07-05); NavigationView never navigates.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_NAVIGATIONVIEW_BACKREQUESTED, EVENT_NAVIGATIONVIEW_COLLAPSED,
    EVENT_NAVIGATIONVIEW_DISPLAYMODECHANGED, EVENT_NAVIGATIONVIEW_EXPANDING,
    EVENT_NAVIGATIONVIEW_ITEMINVOKED, EVENT_NAVIGATIONVIEW_PANECLOSED,
    EVENT_NAVIGATIONVIEW_PANECLOSING, EVENT_NAVIGATIONVIEW_PANEOPENED,
    EVENT_NAVIGATIONVIEW_PANEOPENING, EVENT_NAVIGATIONVIEW_SELECTIONCHANGED,
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_ACTUALWIDTH,
    PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_TAG, PROP_NAVIGATIONVIEW_ALWAYSSHOWHEADER,
    PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX, PROP_NAVIGATIONVIEW_COMPACTMODETHRESHOLDWIDTH,
    PROP_NAVIGATIONVIEW_COMPACTPANELENGTH, PROP_NAVIGATIONVIEW_CONTENTOVERLAY,
    PROP_NAVIGATIONVIEW_DISPLAYMODE,
    PROP_NAVIGATIONVIEW_EXPANDEDMODETHRESHOLDWIDTH, PROP_NAVIGATIONVIEW_FOOTERMENUITEMS,
    PROP_NAVIGATIONVIEW_FOOTERMENUITEMSSOURCE, PROP_NAVIGATIONVIEW_HEADER,
    PROP_NAVIGATIONVIEW_HEADERTEMPLATE, PROP_NAVIGATIONVIEW_ISBACKBUTTONVISIBLE,
    PROP_NAVIGATIONVIEW_ISBACKENABLED, PROP_NAVIGATIONVIEW_ISPANEOPEN,
    PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE, PROP_NAVIGATIONVIEW_ISPANEVISIBLE,
    PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE, PROP_NAVIGATIONVIEW_ISTITLEBARAUTOPADDINGENABLED,
    PROP_NAVIGATIONVIEW_MENUITEMCONTAINERSTYLE, PROP_NAVIGATIONVIEW_MENUITEMCONTAINERSTYLESELECTOR,
    PROP_NAVIGATIONVIEW_MENUITEMTEMPLATE, PROP_NAVIGATIONVIEW_MENUITEMTEMPLATESELECTOR,
    PROP_NAVIGATIONVIEW_MENUITEMS, PROP_NAVIGATIONVIEW_MENUITEMSSOURCE,
    PROP_NAVIGATIONVIEW_OPENPANELENGTH, PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE,
    PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE,
    PROP_NAVIGATIONVIEW_PANEFOOTER, PROP_NAVIGATIONVIEW_PANEHEADER,
    PROP_NAVIGATIONVIEW_PANETITLE, PROP_NAVIGATIONVIEW_PANETOGGLEBUTTONSTYLE,
    PROP_NAVIGATIONVIEW_SELECTEDITEM, PROP_NAVIGATIONVIEW_SELECTIONFOLLOWSFOCUS,
    PROP_NAVIGATIONVIEW_SETTINGSITEM, PROP_NAVIGATIONVIEW_SHOULDERNAVIGATIONENABLED,
    PROP_NAVIGATIONVIEW_TEMPLATESETTINGS, PROP_UIELEMENT_VISIBILITY, TYPE_BUTTON,
    TYPE_CONTENTCONTROL, TYPE_CONTENTPRESENTER, TYPE_ELEMENTFACTORY, TYPE_FRAMEWORKELEMENT,
    TYPE_GRID, TYPE_ITEMSREPEATER, TYPE_NAVIGATIONVIEW, TYPE_NAVIGATIONVIEWITEM,
    TYPE_NAVIGATIONVIEWITEMBASE, TYPE_TEXTBLOCK,
};
use uno_props::events::{HandlerToken, RoutedEventArgs, RoutedEventHandlerFn, raise_direct_event};
use uno_props::{
    ClassVTable, CollectionChange, CollectionSource, DependencyObject, PropertyChange,
    PropertyError, Value,
};

use crate::content_control::{
    CONTENT_CONTROL_VTABLE, ContentControl, content_control_for_each_child,
    content_control_validate_set,
};
use crate::control::{Control, ControlData, control_drain_class_data, create_control_with};
use crate::event_manager::add_handler_record;
use crate::item_collection::ItemCollection;
use crate::navigation::navigation_view_item::NavigationViewItem;
use crate::navigation::navigation_view_item_base::{
    NavigationViewItemBase, POSITION_LEFT_FOOTER, POSITION_LEFT_NAV,
};
use crate::navigation::navigation_view_template_settings::{
    COLLAPSED, NavigationViewTemplateSettings, VISIBLE,
};
use crate::repeater::ItemsRepeater;
use crate::repeater::element_factory::{ElementFactory, ElementFactoryError, ElementFactoryOverrides};
use crate::routed_event::EventIndex;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `NavigationViewPaneDisplayMode::Auto` (0).
pub const PANE_DISPLAY_MODE_AUTO: i64 = 0;
/// `NavigationViewPaneDisplayMode::Left` (1).
pub const PANE_DISPLAY_MODE_LEFT: i64 = 1;
/// `NavigationViewPaneDisplayMode::Top` (2).
pub const PANE_DISPLAY_MODE_TOP: i64 = 2;
/// `NavigationViewPaneDisplayMode::LeftCompact` (3).
pub const PANE_DISPLAY_MODE_LEFT_COMPACT: i64 = 3;
/// `NavigationViewPaneDisplayMode::LeftMinimal` (4).
pub const PANE_DISPLAY_MODE_LEFT_MINIMAL: i64 = 4;

/// `NavigationViewDisplayMode::Minimal` (0).
pub const DISPLAY_MODE_MINIMAL: i64 = 0;
/// `NavigationViewDisplayMode::Compact` (1).
pub const DISPLAY_MODE_COMPACT: i64 = 1;
/// `NavigationViewDisplayMode::Expanded` (2).
pub const DISPLAY_MODE_EXPANDED: i64 = 2;

/// `NavigationViewBackButtonVisible::Collapsed` (0).
pub const BACK_BUTTON_VISIBLE_COLLAPSED: i64 = 0;
/// `NavigationViewBackButtonVisible::Visible` (1).
pub const BACK_BUTTON_VISIBLE_VISIBLE: i64 = 1;
/// `NavigationViewBackButtonVisible::Auto` (2).
pub const BACK_BUTTON_VISIBLE_AUTO: i64 = 2;

/// `NavigationViewSelectionFollowsFocus::Disabled` (0).
pub const SELECTION_FOLLOWS_FOCUS_DISABLED: i64 = 0;
/// `NavigationViewSelectionFollowsFocus::Enabled` (1).
pub const SELECTION_FOLLOWS_FOCUS_ENABLED: i64 = 1;

/// `NavigationViewOverflowLabelMode::MoreLabel` (0).
pub const OVERFLOW_LABEL_MODE_MORE_LABEL: i64 = 0;
/// `NavigationViewOverflowLabelMode::NoLabel` (1).
pub const OVERFLOW_LABEL_MODE_NO_LABEL: i64 = 1;

/// `NavigationViewShoulderNavigationEnabled::WhenSelectionFollowsFocus` (0).
pub const SHOULDER_NAVIGATION_WHEN_SELECTION_FOLLOWS_FOCUS: i64 = 0;
/// `NavigationViewShoulderNavigationEnabled::Always` (1).
pub const SHOULDER_NAVIGATION_ALWAYS: i64 = 1;
/// `NavigationViewShoulderNavigationEnabled::Never` (2).
pub const SHOULDER_NAVIGATION_NEVER: i64 = 2;

/// `NavigationViewItemInvokedEventArgs`, carried in the `RoutedEventArgs` payload of
/// `ItemInvoked` (the model's args class is metadata-only, so the event carries this struct).
#[derive(Clone)]
pub struct NavigationViewItemInvokedEventArgs {
    /// `InvokedItem`: the invoked container's `Content` (or the item itself for a data item).
    pub invoked_item: Value,
    /// `IsSettingsInvoked`: whether the invoked container is the settings item.
    pub is_settings_invoked: bool,
    /// `InvokedItemContainer`: the invoked `NavigationViewItemBase`, when there is one.
    pub invoked_item_container: Option<Strong<DependencyObject>>,
    /// `RecommendedNavigationTransitionInfo` (always `None` in the core port).
    pub recommended_navigation_transition_info: Option<Strong<DependencyObject>>,
}

/// `NavigationViewSelectionChangedEventArgs`, carried in the `RoutedEventArgs` payload of
/// `SelectionChanged`.
#[derive(Clone)]
pub struct NavigationViewSelectionChangedEventArgs {
    /// `SelectedItem`.
    pub selected_item: Value,
    /// `IsSettingsSelected`.
    pub is_settings_selected: bool,
    /// `SelectedItemContainer`.
    pub selected_item_container: Option<Strong<DependencyObject>>,
    /// `RecommendedNavigationTransitionInfo` (always `None` in the core port).
    pub recommended_navigation_transition_info: Option<Strong<DependencyObject>>,
}

impl Default for NavigationViewItemInvokedEventArgs {
    fn default() -> Self {
        NavigationViewItemInvokedEventArgs {
            invoked_item: Value::Null,
            is_settings_invoked: false,
            invoked_item_container: None,
            recommended_navigation_transition_info: None,
        }
    }
}

impl Default for NavigationViewSelectionChangedEventArgs {
    fn default() -> Self {
        NavigationViewSelectionChangedEventArgs {
            selected_item: Value::Null,
            is_settings_selected: false,
            selected_item_container: None,
            recommended_navigation_transition_info: None,
        }
    }
}

impl Default for NavigationViewItemExpandingEventArgs {
    fn default() -> Self {
        NavigationViewItemExpandingEventArgs {
            expanding_item_container: None,
            expanding_item: Value::Null,
        }
    }
}

impl Default for NavigationViewItemCollapsedEventArgs {
    fn default() -> Self {
        NavigationViewItemCollapsedEventArgs {
            collapsed_item_container: None,
            collapsed_item: Value::Null,
        }
    }
}

/// `NavigationViewDisplayModeChangedEventArgs`, carried in the `RoutedEventArgs` payload of
/// `DisplayModeChanged`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavigationViewDisplayModeChangedEventArgs {
    /// `DisplayMode`.
    pub display_mode: i64,
}

/// `NavigationViewBackRequestedEventArgs` (no members), carried in the `RoutedEventArgs`
/// payload of `BackRequested`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavigationViewBackRequestedEventArgs;

/// `NavigationViewPaneClosingEventArgs`, carried in the `RoutedEventArgs` payload of
/// `PaneClosing`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavigationViewPaneClosingEventArgs {
    /// `Cancel`.
    pub cancel: bool,
}

/// `NavigationViewItemExpandingEventArgs`, carried in the `RoutedEventArgs` payload of
/// `Expanding`.
#[derive(Clone)]
pub struct NavigationViewItemExpandingEventArgs {
    /// `ExpandingItemContainer`.
    pub expanding_item_container: Option<Strong<DependencyObject>>,
    /// `ExpandingItem`: the container's `Content`.
    pub expanding_item: Value,
}

/// `NavigationViewItemCollapsedEventArgs`, carried in the `RoutedEventArgs` payload of
/// `Collapsed`.
#[derive(Clone)]
pub struct NavigationViewItemCollapsedEventArgs {
    /// `CollapsedItemContainer`.
    pub collapsed_item_container: Option<Strong<DependencyObject>>,
    /// `CollapsedItem`: the container's `Content`.
    pub collapsed_item: Value,
}

/// The template parts the core port looks up (`NavigationView.cpp:31-83`).
#[derive(Default)]
struct Parts {
    toggle_pane_button: Option<Weak<DependencyObject>>,
    back_button: Option<Weak<DependencyObject>>,
    close_button: Option<Weak<DependencyObject>>,
    menu_items_host: Option<Weak<DependencyObject>>,
    footer_menu_items_host: Option<Weak<DependencyObject>>,
    header_content: Option<Weak<DependencyObject>>,
    pane_header_content_border: Option<Weak<DependencyObject>>,
    pane_custom_content_border: Option<Weak<DependencyObject>>,
    footer_content_border: Option<Weak<DependencyObject>>,
    content_grid: Option<Weak<DependencyObject>>,
    pane_content_grid: Option<Weak<DependencyObject>>,
    pane_toggle_button_grid: Option<Weak<DependencyObject>>,
    pane_title_text_block: Option<Weak<DependencyObject>>,
    content_presenter: Option<Weak<DependencyObject>>,
}

/// Per-NavigationView state (`NavigationView.h` members).
#[derive(Default)]
struct NavigationViewData {
    link: u64,
    applied_template: bool,
    parts: Parts,
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
    /// `m_wasForceClosed`: the user closed the pane with the toggle button.
    was_force_closed: bool,
    /// `m_InitialNonForcedModeUpdate`.
    initial_non_forced_mode_update: bool,
    /// `m_settingsItem`, held weakly (the SettingsItem property owns it).
    settings_item: Option<Weak<DependencyObject>>,
    /// `MenuItems`: the read-only `IVector` collection (kept in class data: the model types it
    /// `IVector`, which the value system does not model; the `Frame.BackStack` precedent).
    menu_items: Option<Strong<DependencyObject>>,
    /// `FooterMenuItems`: the read-only footer collection.
    footer_menu_items: Option<Strong<DependencyObject>>,
    /// The footer repeater's source: `FooterMenuItems` + the settings item when visible.
    footer_source: Option<Strong<DependencyObject>>,
    /// `MenuItemsSource`'s subscription.
    menu_source: Option<(Rc<dyn CollectionSource>, u64)>,
    /// `FooterMenuItemsSource`'s subscription.
    footer_menu_source: Option<(Rc<dyn CollectionSource>, u64)>,
    /// The element factory the repeaters use for their items.
    item_factory: Option<Strong<DependencyObject>>,
    /// `m_shouldIgnoreNextSelectionChange`: an internal `IsSelected` write.
    updating_selection: bool,
    /// `m_shouldRaiseItemInvokedAfterSelection`.
    should_raise_item_invoked_after_selection: bool,
}

thread_local! {
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn nav_for_ctx(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, nav)| nav.upgrade())
    })
}

pub(crate) static NAVIGATION_VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEW),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_navigation_view),
    validate_set: Some(content_control_validate_set),
    coerce_value: Some(navigation_view_coerce_value),
    on_property_changed: Some(navigation_view_property_changed),
    default_value: Some(navigation_view_default_value),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(navigation_view_drain_class_data),
    on_apply_template: Some(navigation_view_on_apply_template),
    ..ClassVTable::EMPTY
};

/// `NavigationView` metadata defaults (`NavigationView.Properties.cs`).
fn navigation_view_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_NAVIGATIONVIEW_ALWAYSSHOWHEADER
        | PROP_NAVIGATIONVIEW_ISPANEOPEN
        | PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE
        | PROP_NAVIGATIONVIEW_ISPANEVISIBLE
        | PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE
        | PROP_NAVIGATIONVIEW_ISTITLEBARAUTOPADDINGENABLED => Some(Value::Bool(true)),
        PROP_NAVIGATIONVIEW_COMPACTMODETHRESHOLDWIDTH => Some(Value::F64(641.0)),
        PROP_NAVIGATIONVIEW_COMPACTPANELENGTH => Some(Value::F64(48.0)),
        PROP_NAVIGATIONVIEW_EXPANDEDMODETHRESHOLDWIDTH => Some(Value::F64(1008.0)),
        PROP_NAVIGATIONVIEW_ISBACKBUTTONVISIBLE => Some(Value::Enum(BACK_BUTTON_VISIBLE_AUTO)),
        PROP_NAVIGATIONVIEW_OPENPANELENGTH => Some(Value::F64(320.0)),
        PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE => Some(Value::Enum(OVERFLOW_LABEL_MODE_MORE_LABEL)),
        PROP_NAVIGATIONVIEW_PANEDISPLAYMODE => Some(Value::Enum(PANE_DISPLAY_MODE_AUTO)),
        PROP_NAVIGATIONVIEW_PANETITLE => Some(Value::Str(std::rc::Rc::from(""))),
        PROP_NAVIGATIONVIEW_SELECTIONFOLLOWSFOCUS => {
            Some(Value::Enum(SELECTION_FOLLOWS_FOCUS_DISABLED))
        }
        PROP_NAVIGATIONVIEW_SHOULDERNAVIGATIONENABLED => {
            Some(Value::Enum(SHOULDER_NAVIGATION_NEVER))
        }
        _ => None,
    }
}

/// `OnCompactPaneLengthPropertyChanged` etc.: a negative length/threshold coerces to 0
/// (`When_NegativePaneLength_Set_Via_SetValue_Coerced_To_Zero`).
fn navigation_view_coerce_value(object: &DependencyObject, property: PropertyIndex, value: Value) -> Value {
    let _ = object;
    if matches!(
        property.0,
        PROP_NAVIGATIONVIEW_COMPACTPANELENGTH
            | PROP_NAVIGATIONVIEW_OPENPANELENGTH
            | PROP_NAVIGATIONVIEW_COMPACTMODETHRESHOLDWIDTH
            | PROP_NAVIGATIONVIEW_EXPANDEDMODETHRESHOLDWIDTH
    ) && let Value::F64(number) = value
    {
        return Value::F64(number.max(0.0));
    }
    value
}

fn create_navigation_view(type_index: TypeIndex) -> Strong<DependencyObject> {
    let nav = create_control_with(type_index, &NAVIGATION_VIEW_VTABLE);
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    LINKS.with(|links| links.borrow_mut().push((link, nav.downgrade())));

    let menu_items = ItemCollection::create();
    ItemCollection::add_vector_changed(&menu_items, on_menu_items_changed, link_ctx(link));
    let footer_items = ItemCollection::create();
    ItemCollection::add_vector_changed(&footer_items, on_footer_items_changed, link_ctx(link));
    let template_settings = NavigationViewTemplateSettings::create();
    let _ = nav.set_value_internal(
        PropertyIndex(PROP_NAVIGATIONVIEW_TEMPLATESETTINGS),
        Value::Object(template_settings),
    );
    let footer_source = ItemCollection::create();
    let factory = create_items_factory();
    nav.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(NavigationViewData {
            link,
            initial_non_forced_mode_update: true,
            menu_items: Some(menu_items),
            footer_menu_items: Some(footer_items),
            footer_source: Some(footer_source),
            item_factory: factory,
            ..NavigationViewData::default()
        }));
    });
    nav
}

fn navigation_view_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let old = object
        .class_data_mut::<ControlData, _>(|data| data.extra.take())
        .flatten();
    if let Some(Ok(data)) = old.map(|extra| extra.downcast::<NavigationViewData>()) {
        let data = *data;
        LINKS.with(|links| links.borrow_mut().retain(|(id, _)| *id != data.link));
        for (element, token) in data.part_handlers {
            if let Some(element) = element.upgrade() {
                UIElement::remove_handler(&element, token);
            }
        }
        if let Some((source, token)) = data.menu_source {
            source.remove_vector_changed(token);
        }
        if let Some((source, token)) = data.footer_menu_source {
            source.remove_vector_changed(token);
        }
        if let Some(source) = data.footer_source {
            out.push(source);
        }
        if let Some(factory) = data.item_factory {
            out.push(factory);
        }
        let parts = data.parts;
        for part in [
            parts.toggle_pane_button,
            parts.back_button,
            parts.close_button,
            parts.menu_items_host,
            parts.footer_menu_items_host,
            parts.header_content,
            parts.pane_header_content_border,
            parts.pane_custom_content_border,
            parts.footer_content_border,
            parts.content_grid,
            parts.pane_content_grid,
            parts.pane_toggle_button_grid,
            parts.pane_title_text_block,
            parts.content_presenter,
        ] {
            if let Some(element) = part.and_then(|weak| weak.upgrade()) {
                out.push(element);
            }
        }
    }
    control_drain_class_data(object, out);
}

fn with_data<R>(nav: &DependencyObject, f: impl FnOnce(&NavigationViewData) -> R) -> Option<R> {
    nav.class_data::<ControlData, _>(|data| {
        data.extra
            .as_ref()
            .and_then(|extra| extra.downcast_ref::<NavigationViewData>())
            .map(f)
    })
    .flatten()
}

fn with_data_mut<R>(nav: &DependencyObject, f: impl FnOnce(&mut NavigationViewData) -> R) -> Option<R> {
    nav.class_data_mut::<ControlData, _>(|data| {
        data.extra
            .as_mut()
            .and_then(|extra| extra.downcast_mut::<NavigationViewData>())
            .map(f)
    })
    .flatten()
}

fn template_part(
    nav: &Strong<DependencyObject>,
    name: &str,
    expected: u32,
) -> Option<Weak<DependencyObject>> {
    let child = Control::get_template_child(nav, name)?;
    if is_assignable_from(TypeIndex(expected), child.type_index()) {
        Some(child.downgrade())
    } else {
        None
    }
}

/// The item element factory (`NavigationViewItemsFactory.cpp`): a `NavigationViewItemBase` data
/// item is its own container; any other item is wrapped in a `NavigationViewItem` with
/// `Content = item`.
static ITEM_FACTORY_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(factory_get_element_core),
    recycle_element_core: None,
};

static ITEM_FACTORY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&ITEM_FACTORY_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn factory_get_element_core(
    _factory: &DependencyObject,
    data: &Value,
    _parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    if let Value::Object(object) = data
        && is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), object.type_index())
    {
        return Ok(Some(object.clone()));
    }
    let item = NavigationViewItem::create();
    let _ = ContentControl::set_content(&item, data.clone());
    Ok(Some(item))
}

/// Creates the element factory the menu and footer repeaters use for their items.
pub(crate) fn create_items_factory() -> Option<Strong<DependencyObject>> {
    Some(ElementFactory::create_derived(
        TypeIndex(TYPE_ELEMENTFACTORY),
        &ITEM_FACTORY_VTABLE,
        None,
    ))
}

/// `NavigationView::OnApplyTemplate` (:389-707), the core part.
fn navigation_view_on_apply_template(nav: &Strong<DependencyObject>) {
    let old = with_data_mut(nav, |data| std::mem::take(&mut data.part_handlers)).unwrap_or_default();
    for (element, token) in old {
        if let Some(element) = element.upgrade() {
            UIElement::remove_handler(&element, token);
        }
    }

    let parts = Parts {
        toggle_pane_button: template_part(nav, "TogglePaneButton", TYPE_BUTTON),
        back_button: template_part(nav, "NavigationViewBackButton", TYPE_BUTTON),
        close_button: template_part(nav, "NavigationViewCloseButton", TYPE_BUTTON),
        menu_items_host: template_part(nav, "MenuItemsHost", TYPE_ITEMSREPEATER),
        footer_menu_items_host: template_part(nav, "FooterMenuItemsHost", TYPE_ITEMSREPEATER),
        header_content: template_part(nav, "HeaderContent", TYPE_CONTENTCONTROL),
        pane_header_content_border: template_part(nav, "PaneHeaderContentBorder", TYPE_CONTENTCONTROL),
        pane_custom_content_border: template_part(nav, "PaneCustomContentBorder", TYPE_CONTENTCONTROL),
        footer_content_border: template_part(nav, "FooterContentBorder", TYPE_CONTENTCONTROL),
        content_grid: template_part(nav, "ContentGrid", TYPE_GRID),
        pane_content_grid: template_part(nav, "PaneContentGrid", TYPE_FRAMEWORKELEMENT),
        pane_toggle_button_grid: template_part(nav, "PaneToggleButtonGrid", TYPE_GRID),
        pane_title_text_block: template_part(nav, "PaneTitleTextBlock", TYPE_TEXTBLOCK),
        content_presenter: template_part(nav, "ContentPresenter", TYPE_CONTENTPRESENTER),
    };

    let link = with_data(nav, |data| data.link).unwrap_or(0);
    let mut handlers = Vec::new();
    for (part, handler) in [
        (&parts.toggle_pane_button, on_pane_toggle_button_click as RoutedEventHandlerFn),
        (&parts.back_button, on_back_button_click),
        (&parts.close_button, on_pane_toggle_button_click),
    ] {
        if let Some(element) = part.as_ref().and_then(Weak::upgrade) {
            let token = add_handler_record(
                &element,
                EventIndex(EVENT_BUTTONBASE_CLICK),
                handler,
                link_ctx(link),
                None,
                false,
            );
            handlers.push((element.downgrade(), token));
        }
    }

    with_data_mut(nav, |data| {
        data.parts = parts;
        data.part_handlers = handlers;
        data.applied_template = true;
    });

    // The menu repeaters show MenuItems / the footer source through the items factory.
    let factory = with_data(nav, |data| data.item_factory.clone()).flatten();
    for (part, source) in [
        (
            with_data(nav, |data| data.parts.menu_items_host.as_ref().and_then(Weak::upgrade)).flatten(),
            menu_items(nav).map(Value::Object),
        ),
        (
            with_data(nav, |data| data.parts.footer_menu_items_host.as_ref().and_then(Weak::upgrade)).flatten(),
            with_data(nav, |data| data.footer_source.clone()).flatten().map(Value::Object),
        ),
    ] {
        if let Some(host) = part {
            if let Some(source) = source {
                let _ = ItemsRepeater::set_items_source(&host, source);
            }
            if let Some(factory) = &factory {
                let _ = ItemsRepeater::set_item_template(&host, Some(factory));
            }
        }
    }

    ensure_settings_item(nav);
    update_footer_items_source(nav);

    // Initial setup (`OnApplyTemplate`, :694-706).
    update_pane_display_mode(nav);
    update_header_visibility(nav, display_mode(nav));
    update_back_and_close_buttons_visibility(nav);
    update_single_selection_follows_focus_template_setting(nav);
    update_pane_visibility(nav);
    update_pane_toggle_button_visibility(nav);
    update_pane_buttons_widths(nav);
    update_open_pane_length(nav, actual_width(nav));
    update_pane_title(nav);
    update_pane_header_content(nav);
    update_visual_state(nav);
    update_pane_overlay_group(nav);
    update_items_visual_state(nav);
}

fn actual_width(nav: &DependencyObject) -> f64 {
    match nav.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALWIDTH)) {
        Value::F64(width) => width,
        _ => 0.0,
    }
}

fn is_enabled(nav: &DependencyObject) -> bool {
    matches!(nav.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true))
}

fn f64_property(nav: &DependencyObject, property: u32) -> f64 {
    match nav.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn bool_property(nav: &DependencyObject, property: u32) -> bool {
    matches!(nav.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn enum_property(nav: &DependencyObject, property: u32) -> i64 {
    match nav.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

fn menu_items(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(nav, |data| data.menu_items.clone()).flatten()
}

fn footer_menu_items(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(nav, |data| data.footer_menu_items.clone()).flatten()
}

fn settings_item(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(nav, |data| data.settings_item.as_ref().and_then(Weak::upgrade)).flatten()
}

fn template_settings(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_TEMPLATESETTINGS)) {
        Value::Object(settings) => Some(settings),
        _ => None,
    }
}

/// `CreateAndHookEventsToSettings` (:1302-1335): the typed settings item sentinel.
fn ensure_settings_item(nav: &Strong<DependencyObject>) {
    if settings_item(nav).is_some() {
        return;
    }
    let item = NavigationViewItem::create();
    let _ = ContentControl::set_content(&item, Value::Str(std::rc::Rc::from("Settings")));
    let _ = item.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        Value::Str(std::rc::Rc::from("Settings")),
    );
    NavigationViewItemBase::set_navigation_view_parent(&item, Some(nav));
    with_data_mut(nav, |data| data.settings_item = Some(item.downgrade()));
    let _ = nav.set_value_internal(
        PropertyIndex(PROP_NAVIGATIONVIEW_SETTINGSITEM),
        Value::Object(item),
    );
}

/// `IsSettingsItem(item)`: identity against the typed settings item sentinel (or its content),
/// never a string path (T-08-18).
fn is_settings_item(nav: &DependencyObject, item: &DependencyObject) -> bool {
    let Some(settings) = settings_item(nav) else {
        return false;
    };
    if Weak::from_ref(item).upgrade().is_some_and(|item| settings.ptr_eq(&item)) {
        return true;
    }
    matches!(
        ContentControl::content(&settings),
        Value::Object(settings_content)
            if Weak::from_ref(item).upgrade().is_some_and(|item| settings_content.ptr_eq(&item))
    )
}

fn is_settings_item_value(nav: &DependencyObject, value: &Value) -> bool {
    match value {
        Value::Object(object) => is_settings_item(nav, object),
        _ => false,
    }
}

/// `IsTopNavigationView()`: `PaneDisplayMode == Top`.
pub(crate) fn is_top_navigation_view(nav: &DependencyObject) -> bool {
    enum_property(nav, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE) == PANE_DISPLAY_MODE_TOP
}

/// The pane is closed in a compact display mode (`UpdateIsClosedCompact`, :1771-1793).
pub(crate) fn is_closed_compact(nav: &DependencyObject) -> bool {
    !bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN)
        && enum_property(nav, PROP_NAVIGATIONVIEW_DISPLAYMODE) != DISPLAY_MODE_MINIMAL
}

fn update_footer_items_source(nav: &Strong<DependencyObject>) {
    let Some(source) = with_data(nav, |data| data.footer_source.clone()).flatten() else {
        return;
    };
    ItemCollection::clear(&source);
    if let Some(footer) = footer_menu_items(nav) {
        for index in 0..ItemCollection::size(&footer) {
            if let Ok(value) = ItemCollection::get_at(&footer, index) {
                ItemCollection::append(&source, value);
            }
        }
    }
    if bool_property(nav, PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE)
        && let Some(settings) = settings_item(nav)
    {
        ItemCollection::append(&source, Value::Object(settings));
    }
}

extern "C" fn on_menu_items_changed(ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    // A removed selected item is no longer selectable: clear SelectedItem (no throw).
    if let Value::Object(selected) = selected_item(&nav)
        && is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), selected.type_index())
        && !is_settings_item(&nav, &selected)
        && !collection_contains(menu_items(&nav), &selected)
        && !collection_contains(footer_menu_items(&nav), &selected)
    {
        let _ = nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM), Value::Null);
    }
    update_items_visual_state(&nav);
    update_visual_state(&nav);
}

extern "C" fn on_footer_items_changed(ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    update_footer_items_source(&nav);
    update_items_visual_state(&nav);
}

fn collection_contains(collection: Option<Strong<DependencyObject>>, item: &DependencyObject) -> bool {
    let Some(collection) = collection else {
        return false;
    };
    let Some(item) = Weak::from_ref(item).upgrade() else {
        return false;
    };
    (0..ItemCollection::size(&collection)).any(|index| {
        matches!(ItemCollection::get_at(&collection, index), Ok(Value::Object(entry)) if entry.ptr_eq(&item))
    })
}

/// `MenuItemsSource`/`FooterMenuItemsSource`: mirror the source collection into the item list.
fn on_items_source_changed(nav: &Strong<DependencyObject>, source_property: u32, items_property: u32) {
    let is_menu = source_property == PROP_NAVIGATIONVIEW_MENUITEMSSOURCE;
    let old = with_data_mut(nav, |data| {
        if is_menu {
            data.menu_source.take()
        } else {
            data.footer_menu_source.take()
        }
    })
    .flatten();
    if let Some((source, token)) = old {
        source.remove_vector_changed(token);
    }
    let value = nav.get_value(PropertyIndex(source_property));
    let source = match &value {
        Value::Object(object) => object.class().find_collection().and_then(|hook| hook(object)),
        _ => None,
    };
    let link = with_data(nav, |data| data.link).unwrap_or(0);
    if let Some(source) = &source {
        let token = source.add_vector_changed(on_source_vector_changed, link_ctx(link));
        with_data_mut(nav, |data| {
            if is_menu {
                data.menu_source = Some((Rc::clone(source), token));
            } else {
                data.footer_menu_source = Some((Rc::clone(source), token));
            }
        });
    }
    mirror_source_into_items(nav, items_property, source.as_deref());
}

fn mirror_source_into_items(
    nav: &DependencyObject,
    items_property: u32,
    source: Option<&dyn CollectionSource>,
) {
    let items = if items_property == PROP_NAVIGATIONVIEW_MENUITEMS {
        menu_items(nav)
    } else {
        footer_menu_items(nav)
    };
    let Some(items) = items else {
        return;
    };
    match source {
        Some(source) => {
            let snapshot: Vec<Value> = (0..source.size())
                .filter_map(|index| source.get_at(index))
                .collect();
            ItemCollection::replace_all(&items, snapshot);
        }
        None => ItemCollection::clear(&items),
    }
}

extern "C" fn on_source_vector_changed(ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    let menu_source = with_data(&nav, |data| data.menu_source.as_ref().map(|(source, _)| Rc::clone(source))).flatten();
    if menu_source.is_some() {
        mirror_source_into_items(&nav, PROP_NAVIGATIONVIEW_MENUITEMS, menu_source.as_deref());
    }
    let footer_source = with_data(&nav, |data| data.footer_menu_source.as_ref().map(|(source, _)| Rc::clone(source))).flatten();
    if footer_source.is_some() {
        mirror_source_into_items(&nav, PROP_NAVIGATIONVIEW_FOOTERMENUITEMS, footer_source.as_deref());
    }
}

extern "C" fn on_pane_toggle_button_click(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    if bool_property(&nav, PROP_NAVIGATIONVIEW_ISPANEOPEN) {
        with_data_mut(&nav, |data| data.was_force_closed = true);
        close_pane(&nav);
    } else {
        with_data_mut(&nav, |data| data.was_force_closed = false);
        open_pane(&nav);
    }
}

extern "C" fn on_back_button_click(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    raise_back_requested(&nav);
}

fn open_pane(nav: &Strong<DependencyObject>) {
    let _ = nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_ISPANEOPEN), Value::Bool(true));
}

fn close_pane(nav: &Strong<DependencyObject>) {
    let _ = nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_ISPANEOPEN), Value::Bool(false));
}

/// `OnIsPaneOpenChanged` (:4040-4060): the pane events and the display-mode state.
fn on_is_pane_open_changed(nav: &Strong<DependencyObject>, old_open: bool, new_open: bool) {
    if old_open == new_open {
        return;
    }
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        update_visual_state_for_display_mode_group(nav, display_mode(nav));
        return;
    }
    if new_open {
        let mut args = RoutedEventArgs::new();
        raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_PANEOPENING), &mut args);
        let mut args = RoutedEventArgs::new();
        raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_PANEOPENED), &mut args);
    } else {
        let mut args = RoutedEventArgs::new();
        args.set_payload(NavigationViewPaneClosingEventArgs::default());
        raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_PANECLOSING), &mut args);
        let mut args = RoutedEventArgs::new();
        raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_PANECLOSED), &mut args);
    }
    update_visual_state_for_display_mode_group(nav, display_mode(nav));
    update_is_closed_compact(nav);
    update_back_and_close_buttons_visibility(nav);
    update_pane_overlay_group(nav);
}

/// `UpdateIsClosedCompact` (:1771-1793): the closed-compact states and the item flags.
fn update_is_closed_compact(nav: &Strong<DependencyObject>) {
    let closed = is_closed_compact(nav);
    VisualStateManager::go_to_state(
        nav,
        if closed { "ClosedCompact" } else { "NotClosedCompact" },
        true,
    );
    VisualStateManager::go_to_state(
        nav,
        if closed { "ListSizeCompact" } else { "ListSizeFull" },
        true,
    );
    update_items_visual_state(nav);
}

/// `UpdateAdaptiveLayout` (:1412-1491): the display mode from the pane display mode and width.
fn update_adaptive_layout(nav: &Strong<DependencyObject>, width: f64, force_set_display_mode: bool) {
    if is_top_navigation_view(nav) || !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let pane_display_mode = enum_property(nav, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE);
    let display = match pane_display_mode {
        PANE_DISPLAY_MODE_AUTO => {
            if width >= f64_property(nav, PROP_NAVIGATIONVIEW_EXPANDEDMODETHRESHOLDWIDTH) {
                DISPLAY_MODE_EXPANDED
            } else if width > 0.0
                && width < f64_property(nav, PROP_NAVIGATIONVIEW_COMPACTMODETHRESHOLDWIDTH)
            {
                DISPLAY_MODE_MINIMAL
            } else {
                DISPLAY_MODE_COMPACT
            }
        }
        PANE_DISPLAY_MODE_LEFT => DISPLAY_MODE_EXPANDED,
        PANE_DISPLAY_MODE_LEFT_COMPACT => DISPLAY_MODE_COMPACT,
        PANE_DISPLAY_MODE_LEFT_MINIMAL => DISPLAY_MODE_MINIMAL,
        _ => DISPLAY_MODE_MINIMAL,
    };
    let initial_update = with_data(nav, |data| data.initial_non_forced_mode_update).unwrap_or(false);
    if !force_set_display_mode && initial_update {
        if matches!(display, DISPLAY_MODE_MINIMAL | DISPLAY_MODE_COMPACT) {
            close_pane(nav);
        }
        with_data_mut(nav, |data| data.initial_non_forced_mode_update = false);
    }
    let previous = display_mode(nav);
    set_display_mode(nav, display, force_set_display_mode);
    if display == DISPLAY_MODE_EXPANDED
        && bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEVISIBLE)
        && !with_data(nav, |data| data.was_force_closed).unwrap_or(false)
    {
        open_pane(nav);
    }
    if previous == DISPLAY_MODE_EXPANDED && display == DISPLAY_MODE_COMPACT {
        close_pane(nav);
    }
    if display == DISPLAY_MODE_MINIMAL {
        close_pane(nav);
    }
}

/// `SetDisplayMode` (:2564-2583).
fn set_display_mode(nav: &Strong<DependencyObject>, display: i64, force: bool) {
    update_visual_state_for_display_mode_group(nav, display);
    if force || display_mode(nav) != display {
        update_header_visibility(nav, display);
        raise_display_mode_changed(nav, display);
    }
}

fn raise_display_mode_changed(nav: &Strong<DependencyObject>, display: i64) {
    let _ = nav.set_value_internal(
        PropertyIndex(PROP_NAVIGATIONVIEW_DISPLAYMODE),
        Value::Enum(display),
    );
    let mut args = RoutedEventArgs::new();
    args.set_payload(NavigationViewDisplayModeChangedEventArgs { display_mode: display });
    raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_DISPLAYMODECHANGED), &mut args);
}

fn display_mode(nav: &DependencyObject) -> i64 {
    enum_property(nav, PROP_NAVIGATIONVIEW_DISPLAYMODE)
}

/// `GetVisualStateDisplayMode`/`UpdateVisualStateForDisplayModeGroup` (:2626-2679).
fn update_visual_state_for_display_mode_group(nav: &Strong<DependencyObject>, display: i64) {
    let pane_display_mode = enum_property(nav, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE);
    let state = if is_top_navigation_view(nav) {
        "TopNavigationMinimal"
    } else if pane_display_mode == PANE_DISPLAY_MODE_LEFT
        || (pane_display_mode == PANE_DISPLAY_MODE_AUTO && display == DISPLAY_MODE_EXPANDED)
    {
        "Expanded"
    } else if pane_display_mode == PANE_DISPLAY_MODE_LEFT_COMPACT
        || (pane_display_mode == PANE_DISPLAY_MODE_AUTO && display == DISPLAY_MODE_COMPACT)
    {
        "Compact"
    } else if should_show_back_button(nav) || should_show_close_button(nav) {
        "MinimalWithBackButton"
    } else {
        "Minimal"
    };
    VisualStateManager::go_to_state(nav, state, false);
}

/// `UpdatePaneDisplayMode` (:4302-4347).
fn update_pane_display_mode(nav: &Strong<DependencyObject>) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    if is_top_navigation_view(nav) {
        close_pane(nav);
        set_display_mode(nav, DISPLAY_MODE_MINIMAL, true);
    } else {
        update_adaptive_layout(nav, actual_width(nav), true);
        update_pane_header_content(nav);
        ensure_settings_item(nav);
    }
}

/// `SwapPaneHeaderContent`/`UpdateContentBindingsForPaneDisplayMode`: the header, pane header,
/// custom content and footer are hosted in the template's `ContentControl`s.
fn update_pane_header_content(nav: &Strong<DependencyObject>) {
    for (host, property) in [
        (
            with_data(nav, |data| data.parts.header_content.as_ref().and_then(Weak::upgrade)).flatten(),
            PROP_NAVIGATIONVIEW_HEADER,
        ),
        (
            with_data(nav, |data| data.parts.pane_header_content_border.as_ref().and_then(Weak::upgrade)).flatten(),
            PROP_NAVIGATIONVIEW_PANEHEADER,
        ),
        (
            with_data(nav, |data| data.parts.pane_custom_content_border.as_ref().and_then(Weak::upgrade)).flatten(),
            PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT,
        ),
        (
            with_data(nav, |data| data.parts.footer_content_border.as_ref().and_then(Weak::upgrade)).flatten(),
            PROP_NAVIGATIONVIEW_PANEFOOTER,
        ),
    ] {
        let Some(host) = host else { continue };
        let value = nav.get_value(PropertyIndex(property));
        if matches!(value, Value::Object(_) | Value::Str(_)) {
            let _ = ContentControl::set_content(&host, value);
        }
    }
}

/// `UpdatePaneVisibility` (:4391-4421).
fn update_pane_visibility(nav: &Strong<DependencyObject>) {
    let Some(settings) = template_settings(nav) else { return };
    let visible = bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEVISIBLE);
    if visible {
        if is_top_navigation_view(nav) {
            let _ = NavigationViewTemplateSettings::set_left_pane_visibility(&settings, COLLAPSED);
            let _ = NavigationViewTemplateSettings::set_top_pane_visibility(&settings, VISIBLE);
        } else {
            let _ = NavigationViewTemplateSettings::set_top_pane_visibility(&settings, COLLAPSED);
            let _ = NavigationViewTemplateSettings::set_left_pane_visibility(&settings, VISIBLE);
        }
        VisualStateManager::go_to_state(nav, "PaneVisible", false);
    } else {
        let _ = NavigationViewTemplateSettings::set_top_pane_visibility(&settings, COLLAPSED);
        let _ = NavigationViewTemplateSettings::set_left_pane_visibility(&settings, COLLAPSED);
        VisualStateManager::go_to_state(nav, "PaneCollapsed", false);
    }
}

/// `UpdatePaneToggleButtonVisibility`: `PaneToggleButtonVisibility` follows
/// `IsPaneToggleButtonVisible`.
fn update_pane_toggle_button_visibility(nav: &Strong<DependencyObject>) {
    let Some(settings) = template_settings(nav) else { return };
    let visible = bool_property(nav, PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE);
    let _ = NavigationViewTemplateSettings::set_pane_toggle_button_visibility(
        &settings,
        if visible { VISIBLE } else { COLLAPSED },
    );
}

/// `UpdatePaneButtonsWidths` (:1794-1805): the toggle button width follows `CompactPaneLength`.
fn update_pane_buttons_widths(nav: &Strong<DependencyObject>) {
    let Some(settings) = template_settings(nav) else { return };
    let length = f64_property(nav, PROP_NAVIGATIONVIEW_COMPACTPANELENGTH);
    let _ = NavigationViewTemplateSettings::set_pane_toggle_button_width(&settings, length);
    let smaller = (length - 8.0).max(0.0);
    let _ = NavigationViewTemplateSettings::set_smaller_pane_toggle_button_width(&settings, smaller);
    if let Some(button) = with_data(nav, |data| data.parts.toggle_pane_button.as_ref().and_then(Weak::upgrade))
        .flatten()
    {
        let _ = button.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINWIDTH), Value::F64(smaller));
    }
}

/// `UpdateOpenPaneLength` (:1400-1410): the template's open pane length is the pane length
/// clamped to the available width.
fn update_open_pane_length(nav: &Strong<DependencyObject>, width: f64) {
    if is_top_navigation_view(nav) {
        return;
    }
    let Some(settings) = template_settings(nav) else { return };
    let open = width.min(f64_property(nav, PROP_NAVIGATIONVIEW_OPENPANELENGTH)).max(0.0);
    let _ = NavigationViewTemplateSettings::set_open_pane_length(&settings, open);
}

/// `UpdateHeaderVisibility` (:4457-4472).
fn update_header_visibility(nav: &Strong<DependencyObject>, display: i64) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let has_header = !matches!(nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_HEADER)), Value::Null);
    let always = bool_property(nav, PROP_NAVIGATIONVIEW_ALWAYSSHOWHEADER);
    let show = has_header
        && (always || (!is_top_navigation_view(nav) && display == DISPLAY_MODE_MINIMAL));
    VisualStateManager::go_to_state(
        nav,
        if show { "HeaderVisible" } else { "HeaderCollapsed" },
        false,
    );
}

/// `ShouldShowBackOrCloseButton`/`ShouldShowBackButton`/`ShouldShowCloseButton` (:1837-1881).
fn should_show_back_or_close_button(nav: &DependencyObject) -> bool {
    let visibility = enum_property(nav, PROP_NAVIGATIONVIEW_ISBACKBUTTONVISIBLE);
    visibility == BACK_BUTTON_VISIBLE_VISIBLE || visibility == BACK_BUTTON_VISIBLE_AUTO
}

fn should_show_back_button(nav: &DependencyObject) -> bool {
    let has_back_button = with_data(nav, |data| data.parts.back_button.is_some()).unwrap_or(false);
    if !has_back_button {
        return false;
    }
    if display_mode(nav) == DISPLAY_MODE_MINIMAL && bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN) {
        return false;
    }
    should_show_back_or_close_button(nav)
}

fn should_show_close_button(nav: &DependencyObject) -> bool {
    let has_buttons = with_data(nav, |data| {
        data.parts.back_button.is_some() && data.parts.close_button.is_some()
    })
    .unwrap_or(false);
    if !has_buttons || !bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN) {
        return false;
    }
    let pane_display_mode = enum_property(nav, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE);
    if pane_display_mode != PANE_DISPLAY_MODE_LEFT_MINIMAL
        && (pane_display_mode != PANE_DISPLAY_MODE_AUTO
            || display_mode(nav) != DISPLAY_MODE_MINIMAL)
    {
        return false;
    }
    should_show_back_or_close_button(nav)
}

/// `UpdateBackAndCloseButtonsVisibility` (:4540-4656), the core part.
fn update_back_and_close_buttons_visibility(nav: &Strong<DependencyObject>) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let show_back = should_show_back_button(nav);
    let show_close = should_show_close_button(nav);
    if let Some(settings) = template_settings(nav) {
        let _ = NavigationViewTemplateSettings::set_back_button_visibility(
            &settings,
            if show_back { VISIBLE } else { COLLAPSED },
        );
    }
    if let Some(button) = with_data(nav, |data| data.parts.back_button.as_ref().and_then(Weak::upgrade))
        .flatten()
    {
        let _ = button.set_value(
            PropertyIndex(PROP_UIELEMENT_VISIBILITY),
            Value::Enum(if show_back { VISIBLE } else { COLLAPSED }),
        );
    }
    if let Some(button) = with_data(nav, |data| data.parts.close_button.as_ref().and_then(Weak::upgrade))
        .flatten()
    {
        let _ = button.set_value(
            PropertyIndex(PROP_UIELEMENT_VISIBILITY),
            Value::Enum(if show_close { VISIBLE } else { COLLAPSED }),
        );
    }
    VisualStateManager::go_to_state(
        nav,
        if show_back { "BackButtonVisible" } else { "BackButtonCollapsed" },
        false,
    );
}

/// `UpdateSingleSelectionFollowsFocusTemplateSetting` (:3324-3327).
fn update_single_selection_follows_focus_template_setting(nav: &Strong<DependencyObject>) {
    let Some(settings) = template_settings(nav) else { return };
    let follows = enum_property(nav, PROP_NAVIGATIONVIEW_SELECTIONFOLLOWSFOCUS)
        == SELECTION_FOLLOWS_FOCUS_ENABLED;
    let _ = NavigationViewTemplateSettings::set_single_selection_follows_focus(&settings, follows);
}

/// `UpdatePaneOverlayGroup` (:4970-4984): the pane is overlaying when it is open in a compact or
/// minimal mode.
fn update_pane_overlay_group(nav: &Strong<DependencyObject>) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let display = display_mode(nav);
    let overlay = bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN)
        && matches!(display, DISPLAY_MODE_COMPACT | DISPLAY_MODE_MINIMAL);
    VisualStateManager::go_to_state(
        nav,
        if overlay { "PaneOverlaying" } else { "PaneNotOverlaying" },
        true,
    );
}

/// `UpdateVisualState` (:3454-3474).
fn update_visual_state(nav: &Strong<DependencyObject>) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let has_auto_suggest = !matches!(
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX)),
        Value::Null
    );
    VisualStateManager::go_to_state(
        nav,
        if has_auto_suggest {
            "AutoSuggestBoxVisible"
        } else {
            "AutoSuggestBoxCollapsed"
        },
        false,
    );
    let settings_visible = bool_property(nav, PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE);
    VisualStateManager::go_to_state(
        nav,
        if settings_visible {
            "SettingsVisible"
        } else {
            "SettingsCollapsed"
        },
        false,
    );
    if is_top_navigation_view(nav) {
        let state = if enum_property(nav, PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE)
            == OVERFLOW_LABEL_MODE_MORE_LABEL
        {
            "OverflowButtonWithLabel"
        } else {
            "OverflowButtonNoLabel"
        };
        VisualStateManager::go_to_state(nav, state, false);
    } else {
        let toggle_visible = bool_property(nav, PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE);
        VisualStateManager::go_to_state(
            nav,
            if toggle_visible {
                "TogglePaneButtonVisible"
            } else {
                "TogglePaneButtonCollapsed"
            },
            false,
        );
    }
}

/// `UpdatePaneTitle`: the template's `PaneTitleTextBlock` shows `PaneTitle`.
fn update_pane_title(nav: &Strong<DependencyObject>) {
    let Some(text_block) =
        with_data(nav, |data| data.parts.pane_title_text_block.as_ref().and_then(Weak::upgrade)).flatten()
    else {
        return;
    };
    let title = nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANETITLE));
    let _ = text_block.set_value(
        PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT),
        title,
    );
}

/// `NavigationView::OnPropertyChanged` (:4030-4190), the core properties.
fn navigation_view_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(nav) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_NAVIGATIONVIEW_ISPANEOPEN => {
            let old = matches!(change.old_value, Value::Bool(true));
            let new = matches!(change.new_value, Value::Bool(true));
            on_is_pane_open_changed(&nav, old, new);
        }
        PROP_NAVIGATIONVIEW_COMPACTMODETHRESHOLDWIDTH
        | PROP_NAVIGATIONVIEW_EXPANDEDMODETHRESHOLDWIDTH => {
            update_adaptive_layout(&nav, actual_width(&nav), false);
        }
        PROP_NAVIGATIONVIEW_ALWAYSSHOWHEADER => {
            update_header_visibility(&nav, display_mode(&nav));
        }
        PROP_NAVIGATIONVIEW_HEADER => {
            update_header_visibility(&nav, display_mode(&nav));
            update_pane_header_content(&nav);
        }
        PROP_NAVIGATIONVIEW_SELECTEDITEM => {
            change_selection(&nav, &change.old_value, &change.new_value);
        }
        PROP_NAVIGATIONVIEW_PANETITLE => {
            update_pane_title(&nav);
            update_back_and_close_buttons_visibility(&nav);
        }
        PROP_NAVIGATIONVIEW_ISBACKBUTTONVISIBLE => {
            update_back_and_close_buttons_visibility(&nav);
            update_adaptive_layout(&nav, actual_width(&nav), false);
        }
        PROP_NAVIGATIONVIEW_MENUITEMSSOURCE => {
            on_items_source_changed(&nav, PROP_NAVIGATIONVIEW_MENUITEMSSOURCE, PROP_NAVIGATIONVIEW_MENUITEMS);
            update_items_visual_state(&nav);
        }
        PROP_NAVIGATIONVIEW_MENUITEMS => update_items_visual_state(&nav),
        PROP_NAVIGATIONVIEW_FOOTERMENUITEMSSOURCE => {
            on_items_source_changed(
                &nav,
                PROP_NAVIGATIONVIEW_FOOTERMENUITEMSSOURCE,
                PROP_NAVIGATIONVIEW_FOOTERMENUITEMS,
            );
            update_footer_items_source(&nav);
            update_items_visual_state(&nav);
        }
        PROP_NAVIGATIONVIEW_FOOTERMENUITEMS => {
            update_footer_items_source(&nav);
            update_items_visual_state(&nav);
        }
        PROP_NAVIGATIONVIEW_PANEDISPLAYMODE => {
            with_data_mut(&nav, |data| data.was_force_closed = false);
            update_pane_toggle_button_visibility(&nav);
            update_pane_display_mode(&nav);
            update_pane_visibility(&nav);
            update_visual_state(&nav);
            update_pane_buttons_widths(&nav);
        }
        PROP_NAVIGATIONVIEW_ISPANEVISIBLE => {
            update_pane_visibility(&nav);
            update_visual_state_for_display_mode_group(&nav, display_mode(&nav));
            if !bool_property(&nav, PROP_NAVIGATIONVIEW_ISPANEVISIBLE)
                && bool_property(&nav, PROP_NAVIGATIONVIEW_ISPANEOPEN)
            {
                close_pane(&nav);
            }
            if bool_property(&nav, PROP_NAVIGATIONVIEW_ISPANEVISIBLE)
                && display_mode(&nav) == DISPLAY_MODE_EXPANDED
                && !bool_property(&nav, PROP_NAVIGATIONVIEW_ISPANEOPEN)
            {
                open_pane(&nav);
            }
        }
        PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE => update_visual_state(&nav),
        PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX => update_visual_state(&nav),
        PROP_NAVIGATIONVIEW_SELECTIONFOLLOWSFOCUS => {
            update_single_selection_follows_focus_template_setting(&nav);
        }
        PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE => {
            update_back_and_close_buttons_visibility(&nav);
            update_pane_toggle_button_visibility(&nav);
            update_visual_state(&nav);
        }
        PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE => {
            update_footer_items_source(&nav);
            update_items_visual_state(&nav);
        }
        PROP_NAVIGATIONVIEW_COMPACTPANELENGTH => {
            update_pane_buttons_widths(&nav);
            update_items_visual_state(&nav);
        }
        PROP_NAVIGATIONVIEW_OPENPANELENGTH => update_open_pane_length(&nav, actual_width(&nav)),
        PROP_NAVIGATIONVIEW_PANEHEADER
        | PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT
        | PROP_NAVIGATIONVIEW_PANEFOOTER => update_pane_header_content(&nav),
        PROP_NAVIGATIONVIEW_ISTITLEBARAUTOPADDINGENABLED => {}
        PROP_FRAMEWORKELEMENT_ACTUALWIDTH => {
            // `OnSizeChanged` (:1385-1393): the pane length, adaptive layout and buttons follow
            // the new width.
            update_open_pane_length(&nav, actual_width(&nav));
            update_adaptive_layout(&nav, actual_width(&nav), false);
            update_back_and_close_buttons_visibility(&nav);
        }
        _ => {}
    }
}

/// Configures each realized menu/footer container: the owning NavigationView, its position,
/// depth, compact pane length and visual state.
fn update_items_visual_state(nav: &Strong<DependencyObject>) {
    let closed = is_closed_compact(nav);
    let compact_length = f64_property(nav, PROP_NAVIGATIONVIEW_COMPACTPANELENGTH);
    for (collection, host, position) in [
        (
            menu_items(nav),
            with_data(nav, |data| data.parts.menu_items_host.as_ref().and_then(Weak::upgrade)).flatten(),
            POSITION_LEFT_NAV,
        ),
        (
            with_data(nav, |data| data.footer_source.clone()).flatten(),
            with_data(nav, |data| data.parts.footer_menu_items_host.as_ref().and_then(Weak::upgrade)).flatten(),
            POSITION_LEFT_FOOTER,
        ),
    ] {
        let Some(collection) = collection else { continue };
        let size = ItemCollection::size(&collection);
        for index in 0..size {
            let container = host
                .as_ref()
                .and_then(|host| ItemsRepeater::try_get_element(host, index as i32))
                .or_else(|| match ItemCollection::get_at(&collection, index) {
                    Ok(Value::Object(object)) => Some(object),
                    _ => None,
                });
            if let Some(container) = container {
                configure_container(nav, &container, position, closed, compact_length);
            }
        }
    }
    if let Some(settings) = settings_item(nav) {
        configure_container(nav, &settings, POSITION_LEFT_FOOTER, closed, compact_length);
    }
}

fn configure_container(
    nav: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    position: i64,
    closed_compact: bool,
    compact_length: f64,
) {
    if !is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), container.type_index()) {
        return;
    }
    NavigationViewItemBase::set_navigation_view_parent(container, Some(nav));
    NavigationViewItemBase::set_position(container, position);
    NavigationViewItemBase::set_depth(container, 0);
    if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), container.type_index()) {
        let _ = NavigationViewItem::set_compact_pane_length(container, compact_length);
        crate::navigation::set_item_closed_compact(container, closed_compact);
    } else {
        crate::navigation::set_base_item_closed_compact(container, closed_compact);
    }
}

fn selected_item(nav: &DependencyObject) -> Value {
    nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM))
}

/// `OnSelectedItemPropertyChanged` -> `ChangeSelection` (:2318-2425).
fn change_selection(nav: &Strong<DependencyObject>, old: &Value, new: &Value) {
    let is_settings = is_settings_item_value(nav, new);
    let raise_invoked = with_data(nav, |data| data.should_raise_item_invoked_after_selection)
        .unwrap_or(false);
    if raise_invoked {
        with_data_mut(nav, |data| data.should_raise_item_invoked_after_selection = false);
        let container = match new {
            Value::Object(object)
                if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), object.type_index()) =>
            {
                Some(object.clone())
            }
            _ => None,
        };
        raise_item_invoked(nav, container.as_ref(), new, is_settings);
    }

    with_data_mut(nav, |data| data.updating_selection = true);
    if let Value::Object(old_item) = old
        && is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), old_item.type_index())
        && !matches!(new, Value::Object(new_item) if new_item.ptr_eq(old_item))
    {
        NavigationViewItemBase::set_is_selected(old_item, false);
    }
    if let Value::Object(new_item) = new
        && is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), new_item.type_index())
    {
        NavigationViewItemBase::set_is_selected(new_item, true);
    }
    with_data_mut(nav, |data| data.updating_selection = false);

    let container = match new {
        Value::Object(object)
            if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), object.type_index()) =>
        {
            Some(object.clone())
        }
        _ => None,
    };
    raise_selection_changed(nav, new, container.as_ref(), is_settings);
    if let Some(container) = &container
        && is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), container.type_index())
    {
        close_pane_if_necessary_after_item_is_clicked(nav, container);
    }
}

fn raise_selection_changed(
    nav: &Strong<DependencyObject>,
    selected: &Value,
    container: Option<&Strong<DependencyObject>>,
    is_settings: bool,
) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(NavigationViewSelectionChangedEventArgs {
        selected_item: selected.clone(),
        is_settings_selected: is_settings,
        selected_item_container: container.cloned(),
        recommended_navigation_transition_info: None,
    });
    raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_SELECTIONCHANGED), &mut args);
}

fn raise_item_invoked(
    nav: &Strong<DependencyObject>,
    container: Option<&Strong<DependencyObject>>,
    item: &Value,
    is_settings: bool,
) {
    let invoked_item = match container {
        Some(container) => container.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)),
        None => item.clone(),
    };
    let mut args = RoutedEventArgs::new();
    args.set_payload(NavigationViewItemInvokedEventArgs {
        invoked_item,
        is_settings_invoked: is_settings,
        invoked_item_container: container.cloned(),
        recommended_navigation_transition_info: None,
    });
    raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_ITEMINVOKED), &mut args);
}

fn raise_back_requested(nav: &Strong<DependencyObject>) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(NavigationViewBackRequestedEventArgs);
    raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_BACKREQUESTED), &mut args);
}

/// `ClosePaneIfNeccessaryAfterItemIsClicked` (:4740-4746).
fn close_pane_if_necessary_after_item_is_clicked(
    nav: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
) {
    if bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN)
        && display_mode(nav) != DISPLAY_MODE_EXPANDED
        && !NavigationViewItem::has_children(container)
    {
        close_pane(nav);
    }
}

/// `OnNavigationViewItemClicked` (:2686-2690) -> `OnNavigationViewItemInvoked` (:1021-1052).
pub(crate) fn on_item_clicked(nav: &Strong<DependencyObject>, item: &Strong<DependencyObject>) {
    if !is_enabled(nav) {
        return;
    }
    // T-08-18: only an item that is in MenuItems/FooterMenuItems or the settings sentinel is
    // invoked.
    let is_settings = is_settings_item(nav, item);
    let in_menu = collection_contains(menu_items(nav), item)
        || collection_contains(footer_menu_items(nav), item);
    if !is_settings && !in_menu {
        return;
    }
    with_data_mut(nav, |data| data.should_raise_item_invoked_after_selection = true);
    let selected_before = selected_item(nav);
    let update_selection = is_settings
        || NavigationViewItem::selects_on_invoked(item);
    if update_selection {
        let _ = nav.set_value(
            PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM),
            Value::Object(item.clone()),
        );
    }
    let _ = selected_before;
    // The selection did not change (already selected, or SelectsOnInvoked is false): raise
    // ItemInvoked here (`OnNavigationViewItemInvoked`, :1040-1043).
    let still_pending = with_data(nav, |data| data.should_raise_item_invoked_after_selection)
        .unwrap_or(false);
    if still_pending {
        with_data_mut(nav, |data| data.should_raise_item_invoked_after_selection = false);
        raise_item_invoked(nav, Some(item), &Value::Object(item.clone()), is_settings);
    }
    if NavigationViewItem::has_children(item) {
        let expanded = NavigationViewItem::is_expanded(item);
        let _ = NavigationViewItem::set_is_expanded(item, !expanded);
    }
    close_pane_if_necessary_after_item_is_clicked(nav, item);
}

/// `OnNavigationViewItemIsSelectedPropertyChanged` (:931-960): an app/selection write to an
/// item's `IsSelected` follows `SelectedItem`.
pub(crate) fn on_item_is_selected_changed(item: &Strong<DependencyObject>) {
    let Some(nav) = NavigationViewItemBase::navigation_view(item)
        .or_else(|| crate::navigation::find_navigation_view(item))
    else {
        return;
    };
    if with_data(&nav, |data| data.updating_selection).unwrap_or(false) {
        return;
    }
    let selected = NavigationViewItemBase::is_selected(item);
    let current = selected_item(&nav);
    if selected {
        if !matches!(&current, Value::Object(object) if object.ptr_eq(item)) {
            let _ = nav.set_value(
                PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM),
                Value::Object(item.clone()),
            );
        }
    } else if matches!(&current, Value::Object(object) if object.ptr_eq(item)) {
        let _ = nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM), Value::Null);
    }
}

/// `OnNavigationViewItemExpandedPropertyChanged` (:962-978): raise `Expanding`/`Collapsed`.
pub(crate) fn on_item_is_expanded_changed(
    nav: &Strong<DependencyObject>,
    item: &Strong<DependencyObject>,
    expanded: bool,
) {
    let content = item.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT));
    if expanded {
        let mut args = RoutedEventArgs::new();
        args.set_payload(NavigationViewItemExpandingEventArgs {
            expanding_item_container: Some(item.clone()),
            expanding_item: content,
        });
        raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_EXPANDING), &mut args);
    } else {
        let mut args = RoutedEventArgs::new();
        args.set_payload(NavigationViewItemCollapsedEventArgs {
            collapsed_item_container: Some(item.clone()),
            collapsed_item: content,
        });
        raise_direct_event(nav, EventIndex(EVENT_NAVIGATIONVIEW_COLLAPSED), &mut args);
    }
}

/// Converts a property's stored `Value` to and from the Rust accessor type.
pub trait NavPropValue: Sized {
    /// Reads the value, falling back to the type's default.
    fn from_value(value: Value) -> Self;
    /// The value to store.
    fn into_value(self) -> Value;
}

impl NavPropValue for bool {
    fn from_value(value: Value) -> Self {
        matches!(value, Value::Bool(true))
    }
    fn into_value(self) -> Value {
        Value::Bool(self)
    }
}

impl NavPropValue for f64 {
    fn from_value(value: Value) -> Self {
        match value {
            Value::F64(number) => number,
            _ => 0.0,
        }
    }
    fn into_value(self) -> Value {
        Value::F64(self)
    }
}

impl NavPropValue for i64 {
    fn from_value(value: Value) -> Self {
        match value {
            Value::Enum(number) => number,
            _ => 0,
        }
    }
    fn into_value(self) -> Value {
        Value::Enum(self)
    }
}

impl NavPropValue for String {
    fn from_value(value: Value) -> Self {
        match value {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }
    fn into_value(self) -> Value {
        Value::Str(self.into())
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.NavigationView`.
pub struct NavigationView;

macro_rules! accessors_impl {
    ($getter:ident, $setter:ident, $property:ident, $kind:ty) => {
        impl NavigationView {
            #[doc = concat!("Reads `", stringify!($getter), "`.")]
            pub fn $getter(nav: &DependencyObject) -> $kind {
                NavPropValue::from_value(nav.get_value(PropertyIndex($property)))
            }

            #[doc = concat!("Writes `", stringify!($setter), "`.")]
            pub fn $setter(nav: &DependencyObject, value: $kind) -> Result<(), PropertyError> {
                nav.set_value(PropertyIndex($property), NavPropValue::into_value(value))
            }
        }
    };
}

accessors_impl!(is_pane_open, set_is_pane_open, PROP_NAVIGATIONVIEW_ISPANEOPEN, bool);
accessors_impl!(is_settings_visible, set_is_settings_visible, PROP_NAVIGATIONVIEW_ISSETTINGSVISIBLE, bool);
accessors_impl!(is_pane_toggle_button_visible, set_is_pane_toggle_button_visible, PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE, bool);
accessors_impl!(is_pane_visible, set_is_pane_visible, PROP_NAVIGATIONVIEW_ISPANEVISIBLE, bool);
accessors_impl!(always_show_header, set_always_show_header, PROP_NAVIGATIONVIEW_ALWAYSSHOWHEADER, bool);
accessors_impl!(is_back_enabled, set_is_back_enabled, PROP_NAVIGATIONVIEW_ISBACKENABLED, bool);
accessors_impl!(is_title_bar_auto_padding_enabled, set_is_title_bar_auto_padding_enabled, PROP_NAVIGATIONVIEW_ISTITLEBARAUTOPADDINGENABLED, bool);
accessors_impl!(compact_mode_threshold_width, set_compact_mode_threshold_width, PROP_NAVIGATIONVIEW_COMPACTMODETHRESHOLDWIDTH, f64);
accessors_impl!(expanded_mode_threshold_width, set_expanded_mode_threshold_width, PROP_NAVIGATIONVIEW_EXPANDEDMODETHRESHOLDWIDTH, f64);
accessors_impl!(compact_pane_length, set_compact_pane_length, PROP_NAVIGATIONVIEW_COMPACTPANELENGTH, f64);
accessors_impl!(open_pane_length, set_open_pane_length, PROP_NAVIGATIONVIEW_OPENPANELENGTH, f64);
accessors_impl!(pane_display_mode, set_pane_display_mode, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE, i64);
accessors_impl!(is_back_button_visible, set_is_back_button_visible, PROP_NAVIGATIONVIEW_ISBACKBUTTONVISIBLE, i64);
accessors_impl!(selection_follows_focus, set_selection_follows_focus, PROP_NAVIGATIONVIEW_SELECTIONFOLLOWSFOCUS, i64);
accessors_impl!(overflow_label_mode, set_overflow_label_mode, PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE, i64);
accessors_impl!(shoulder_navigation_enabled, set_shoulder_navigation_enabled, PROP_NAVIGATIONVIEW_SHOULDERNAVIGATIONENABLED, i64);
accessors_impl!(display_mode, set_display_mode_property, PROP_NAVIGATIONVIEW_DISPLAYMODE, i64);
accessors_impl!(pane_title, set_pane_title, PROP_NAVIGATIONVIEW_PANETITLE, String);

impl NavigationView {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_VIEW_VTABLE
    }

    /// Creates a NavigationView with its `MenuItems`, `FooterMenuItems` and `TemplateSettings`.
    pub fn create() -> Strong<DependencyObject> {
        create_navigation_view(TypeIndex(TYPE_NAVIGATIONVIEW))
    }

    /// `MenuItems`: the read-only collection of main menu items.
    pub fn menu_items(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
        menu_items(nav)
    }

    /// `FooterMenuItems`: the read-only collection of footer items.
    pub fn footer_menu_items(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
        footer_menu_items(nav)
    }

    /// `SettingsItem`: the typed settings item sentinel (created on template application).
    pub fn settings_item(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_SETTINGSITEM))
    }

    /// `TemplateSettings`.
    pub fn template_settings(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
        template_settings(nav)
    }

    /// `SelectedItem`.
    pub fn selected_item(nav: &DependencyObject) -> Value {
        selected_item(nav)
    }

    /// Writes `SelectedItem`.
    pub fn set_selected_item(nav: &DependencyObject, item: Value) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM), item)
    }

    /// `MenuItemsSource`.
    pub fn menu_items_source(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMSSOURCE))
    }

    /// Writes `MenuItemsSource`.
    pub fn set_menu_items_source(nav: &DependencyObject, source: Value) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMSSOURCE), source)
    }

    /// `FooterMenuItemsSource`.
    pub fn footer_menu_items_source(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_FOOTERMENUITEMSSOURCE))
    }

    /// Writes `FooterMenuItemsSource`.
    pub fn set_footer_menu_items_source(
        nav: &DependencyObject,
        source: Value,
    ) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_FOOTERMENUITEMSSOURCE), source)
    }

    /// `Header`.
    pub fn header(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_HEADER))
    }

    /// Writes `Header`.
    pub fn set_header(nav: &DependencyObject, header: Value) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_HEADER), header)
    }

    /// `HeaderTemplate`.
    pub fn header_template(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_HEADERTEMPLATE))
    }

    /// Writes `HeaderTemplate`.
    pub fn set_header_template(nav: &DependencyObject, template: Value) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_HEADERTEMPLATE), template)
    }

    /// `PaneHeader`.
    pub fn pane_header(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANEHEADER))
    }

    /// Writes `PaneHeader`.
    pub fn set_pane_header(nav: &DependencyObject, header: Value) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANEHEADER), header)
    }

    /// `PaneCustomContent`.
    pub fn pane_custom_content(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT))
    }

    /// Writes `PaneCustomContent`.
    pub fn set_pane_custom_content(
        nav: &DependencyObject,
        content: Value,
    ) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT), content)
    }

    /// `PaneFooter`.
    pub fn pane_footer(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANEFOOTER))
    }

    /// Writes `PaneFooter`.
    pub fn set_pane_footer(nav: &DependencyObject, footer: Value) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANEFOOTER), footer)
    }

    /// `ContentOverlay`.
    pub fn content_overlay(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_CONTENTOVERLAY))
    }

    /// Writes `ContentOverlay`.
    pub fn set_content_overlay(nav: &DependencyObject, overlay: Value) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_CONTENTOVERLAY), overlay)
    }

    /// `PaneToggleButtonStyle`.
    pub fn pane_toggle_button_style(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANETOGGLEBUTTONSTYLE))
    }

    /// Writes `PaneToggleButtonStyle`.
    pub fn set_pane_toggle_button_style(
        nav: &DependencyObject,
        style: Value,
    ) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANETOGGLEBUTTONSTYLE), style)
    }

    /// `AutoSuggestBox`.
    pub fn auto_suggest_box(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX))
    }

    /// Writes `AutoSuggestBox`.
    pub fn set_auto_suggest_box(
        nav: &DependencyObject,
        auto_suggest_box: Value,
    ) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX), auto_suggest_box)
    }

    /// `MenuItemTemplate`.
    pub fn menu_item_template(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMTEMPLATE))
    }

    /// Writes `MenuItemTemplate`.
    pub fn set_menu_item_template(
        nav: &DependencyObject,
        template: Value,
    ) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMTEMPLATE), template)
    }

    /// `MenuItemTemplateSelector`.
    pub fn menu_item_template_selector(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMTEMPLATESELECTOR))
    }

    /// Writes `MenuItemTemplateSelector`.
    pub fn set_menu_item_template_selector(
        nav: &DependencyObject,
        selector: Value,
    ) -> Result<(), PropertyError> {
        nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMTEMPLATESELECTOR), selector)
    }

    /// `MenuItemContainerStyle`.
    pub fn menu_item_container_style(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMCONTAINERSTYLE))
    }

    /// `MenuItemContainerStyleSelector`.
    pub fn menu_item_container_style_selector(nav: &DependencyObject) -> Value {
        nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMCONTAINERSTYLESELECTOR))
    }

    /// `IsPaneOpen` toggle, as the pane toggle button does (`OnPaneToggleButtonClick`).
    pub fn toggle_pane(nav: &Strong<DependencyObject>) {
        if bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN) {
            with_data_mut(nav, |data| data.was_force_closed = true);
            close_pane(nav);
        } else {
            with_data_mut(nav, |data| data.was_force_closed = false);
            open_pane(nav);
        }
    }

    /// `OnBackButtonClicked`: raises `BackRequested` (the template's back button calls this).
    pub fn request_back(nav: &Strong<DependencyObject>) {
        raise_back_requested(nav);
    }
}

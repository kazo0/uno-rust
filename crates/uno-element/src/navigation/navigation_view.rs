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
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.uno.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs
//!
//! The core port covers the left-side pane display modes (`Left`, `LeftCompact`, `LeftMinimal`
//! and `Auto`'s thresholds), the pane toggle button, the back button (`BackRequested`),
//! `MenuItems`/`FooterMenuItems`/`MenuItemsSource`, the typed settings item, selection
//! (`SelectedItem` -> `SelectionChanged`, `IsSelected` on items), `ItemInvoked`, and the
//! `NavigationViewTemplateSettings` the template binds to. 08-16 adds `PaneDisplayMode = Top`
//! (a horizontal top pane whose trailing items that do not fit move into an overflow
//! `MenuFlyout` of `MenuFlyoutItem`s), item keyboard traversal
//! (Enter/Space invoke, Home/End, Up/Down in left mode, Left/Right in top mode),
//! `SelectionFollowsFocus`, focus restoration to the pane toggle button when the pane closes,
//! and the `NavigationViewAutomationPeer`/`NavigationViewItemAutomationPeer` peers.
//!
//! **Template.** `OnApplyTemplate` looks up the Fluent template parts (`TogglePaneButton`,
//! `NavigationViewBackButton`, `NavigationViewCloseButton`, `MenuItemsHost`,
//! `FooterMenuItemsHost`, `HeaderContent`, `ContentGrid`, `PaneHeaderContentBorder`,
//! `PaneCustomContentBorder`, `FooterContentBorder`, `ContentPresenter`, ...), hooks the button
//! `Click` handlers and sets each `ItemsRepeater`'s `ItemsSource` to the menu collections with a
//! `NavigationViewItemsFactory`-style element factory that returns a `NavigationViewItem` item
//! as its own container, and makes one for a data item (`NavigationViewItemsFactory.cpp`). Every part is optional: a template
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
//! **Data items** (:3166-3190, 4985-5061). The entries of `MenuItemsSource` and
//! `FooterMenuItemsSource` may be anything. `SelectedItem` and the events hold the data item;
//! `data_from_container` and `container_from_data` map between it and the container that a repeater
//! shows for it. A container may come later than the selection: `on_repeater_element_prepared`
//! selects it then, and `SelectionChanged` waits for it (`change_selection`).
//!
//! **The top pane** (`MeasureOverride`, :1337-1363; :3549-4018). The measure pass splits the
//! `MenuItems` between the bar and the overflow menu, before the template is measured with the
//! final width. It measures the whole `TopNavGrid` at infinite width, so every part of the pane
//! counts. The bar and the overflow are two item collections; `TopItem` says for each of the
//! `MenuItems` where it is and how wide it was. App code runs inside the measure pass (`Loading`
//! handlers of the items). The two collections stay as they are until its end; the arrange pass
//! then takes over what app code changed and invalidates the measure.
//!
//! **Tooltips** (:519-524, 600-659, 1881-1919). The icon-only buttons of the pane, the overflow
//! button and the settings item explain themselves with a tooltip and an automation name.
//!
//! **Pane buttons** (:4540-4656, 4757-4866). The back, close and toggle buttons share one cell of
//! the template. `UpdateTitleBarPadding` moves the toggle button (or the pane title) away with a
//! margin, and `UpdateBackAndCloseButtonsVisibility` makes room for the buttons in the pane and
//! beside the header.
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
    EVENT_BUTTONBASE_CLICK, EVENT_FRAMEWORKELEMENT_LOADED, EVENT_FRAMEWORKELEMENT_SIZECHANGED,
    EVENT_ITEMSREPEATER_ELEMENTPREPARED, EVENT_MENUFLYOUTITEM_CLICK,
    EVENT_NAVIGATIONVIEW_BACKREQUESTED, EVENT_UIELEMENT_GETTINGFOCUS,
    EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_PREVIEWKEYDOWN, PROP_UIELEMENT_ISTABSTOP, EVENT_NAVIGATIONVIEW_COLLAPSED,
    EVENT_NAVIGATIONVIEW_DISPLAYMODECHANGED, EVENT_NAVIGATIONVIEW_EXPANDING,
    EVENT_NAVIGATIONVIEW_ITEMINVOKED, EVENT_NAVIGATIONVIEW_PANECLOSED,
    EVENT_NAVIGATIONVIEW_PANECLOSING, EVENT_NAVIGATIONVIEW_PANEOPENED,
    EVENT_NAVIGATIONVIEW_PANEOPENING, EVENT_NAVIGATIONVIEW_SELECTIONCHANGED,
    PROP_BUTTON_FLYOUT, PROP_COLUMNDEFINITION_WIDTH, PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTCONTROL_CONTENTTEMPLATE,
    PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR, PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_TAG, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_NAVIGATIONVIEW_ALWAYSSHOWHEADER,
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
    PROP_NAVIGATIONVIEW_TEMPLATESETTINGS, PROP_ROWDEFINITION_HEIGHT, PROP_ROWDEFINITION_MINHEIGHT,
    PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_VISIBILITY, TYPE_BUTTON, TYPE_COLUMNDEFINITION,
    TYPE_CONTENTCONTROL, TYPE_CONTENTPRESENTER, TYPE_ELEMENTFACTORY, TYPE_FRAMEWORKELEMENT,
    TYPE_GRID, TYPE_ITEMSREPEATER, TYPE_NAVIGATIONVIEW, TYPE_NAVIGATIONVIEWITEM,
    TYPE_NAVIGATIONVIEWITEMBASE, TYPE_ROWDEFINITION, TYPE_SPLITVIEW, TYPE_TEXTBLOCK, TYPE_TOOLTIP,
};
use uno_props::events::{HandlerToken, RoutedEventArgs, RoutedEventHandlerFn, raise_direct_event};
use uno_props::{
    ClassVTable, CollectionChange, CollectionSource, DependencyObject, PropertyChange,
    PropertyError, StructValue, Theme, Value,
};
use uno_styling::{ResourceDictionary, ResourceKey};

use crate::automation::automation_properties;
use crate::content_control::{
    CONTENT_CONTROL_VTABLE, ContentControl, content_control_for_each_child,
    content_control_validate_set,
};
use crate::content_presenter::content_text;
use crate::control::{Control, ControlData, control_drain_class_data, create_control_with};
use crate::event_manager::add_handler_record;
use crate::flyout_base::FlyoutBase;
use crate::focus_events::{
    FocusInputDeviceKind, FocusNavigationDirection, FocusState, GettingFocusEventArgs,
};
use crate::focus_manager::{FindNextElementOptions, FocusManager};
use crate::focus_properties::is_visible;
use crate::framework_element::FrameworkElement;
use crate::grid::Grid;
use crate::grid_definitions::RowDefinitionCollection;
use crate::keyboard::KeyRoutedEventArgs;
use crate::item_collection::ItemCollection;
use crate::layout_controls::{SplitView, SplitViewDisplayMode};
use crate::menu_flyout::MenuFlyout;
use crate::menu_flyout_item::MenuFlyoutItem;
use crate::navigation::navigation_view_item::NavigationViewItem;
use crate::navigation::navigation_view_item_base::{
    NavigationViewItemBase, POSITION_LEFT_FOOTER, POSITION_LEFT_NAV, POSITION_TOP_FOOTER,
    POSITION_TOP_OVERFLOW, POSITION_TOP_PRIMARY,
};
use crate::navigation::navigation_view_template_settings::{
    COLLAPSED, NavigationViewTemplateSettings, VISIBLE,
};
use crate::repeater::{ItemsRepeater, ItemsRepeaterElementPreparedEventArgs, ItemsSourceView, StackLayout};
use crate::repeater::element_factory::{ElementFactory, ElementFactoryError, ElementFactoryOverrides};
use crate::repeater::item_template_wrapper::ItemTemplateWrapper;
use crate::repeater::recycle_pool::RecyclePool;
use crate::routed_event::EventIndex;
use crate::tool_tip::ToolTip;
use crate::tool_tip_service::{get_tool_tip, set_tool_tip};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;
use uno_types::{GridLength, RectF, SizeF, Thickness};

/// `VirtualKey::Tab`.
const VK_TAB: u32 = 9;
/// `VirtualKey` values the NavigationView item keyboard traversal handles.
const VK_ENTER: u32 = 13;
const VK_SPACE: u32 = 32;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;

/// `m_topNavigationRecoveryGracePeriodWidth` (NavigationView.h:503).
const TOP_NAVIGATION_RECOVERY_GRACE_PERIOD_WIDTH: f32 = 5.0;
const INFINITE_SIZE: SizeF = SizeF { width: f32::INFINITY, height: f32::INFINITY };

/// `c_backButtonHeight`, `c_backButtonWidth`.
const BACK_BUTTON_HEIGHT: f64 = 40.0;
const BACK_BUTTON_WIDTH: f64 = 40.0;
/// `c_paneToggleButtonHeight`, `c_paneToggleButtonWidth`: without the resources of the theme.
const PANE_TOGGLE_BUTTON_HEIGHT: f64 = 40.0;
const PANE_TOGGLE_BUTTON_WIDTH: f64 = 40.0;
/// `c_toggleButtonHeightWithNoBackButton`.
const TOGGLE_BUTTON_HEIGHT_WITH_NO_BACK_BUTTON: f64 = 56.0;
/// `c_backButtonRowDefinition`.
const BACK_BUTTON_ROW_DEFINITION: u32 = 1;

/// `Strings/en-us/Resources.resw`: the localized strings of the control.
const PANE_CLOSED_NAME: &str = "Open Navigation";
/// `NavigationButtonOpenName`: the open menu button, and the tooltip of the close button.
const PANE_OPEN_NAME: &str = "Close Navigation";
const BACK_BUTTON_NAME: &str = "Back";
const BACK_BUTTON_TOOLTIP: &str = "Back";
const CLOSE_BUTTON_NAME: &str = "Close";
const SEARCH_BUTTON_NAME: &str = "Click to search";
const OVERFLOW_BUTTON_NAME: &str = "More";
const OVERFLOW_BUTTON_TOOLTIP: &str = "More";
const SETTINGS_NAME: &str = "Settings";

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
    top_nav_grid: Option<Weak<DependencyObject>>,
    top_nav_menu_items_host: Option<Weak<DependencyObject>>,
    top_nav_overflow_button: Option<Weak<DependencyObject>>,
    top_nav_menu_items_overflow_host: Option<Weak<DependencyObject>>,
    top_footer_menu_items_host: Option<Weak<DependencyObject>>,
    pane_header_on_top_pane: Option<Weak<DependencyObject>>,
    pane_custom_content_on_top_pane: Option<Weak<DependencyObject>>,
    pane_footer_on_top_pane: Option<Weak<DependencyObject>>,
    /// `m_rootSplitView` (`c_rootSplitViewName`).
    root_split_view: Option<Weak<DependencyObject>>,
    /// `m_paneTitleHolderFrameworkElement`, `m_paneTitlePresenter`, `m_paneTitleOnTopPane`.
    pane_title_holder: Option<Weak<DependencyObject>>,
    pane_title_presenter: Option<Weak<DependencyObject>>,
    pane_title_on_top_pane: Option<Weak<DependencyObject>>,
    content_left_padding: Option<Weak<DependencyObject>>,
    /// Definitions of the header grid of the pane, not elements.
    pane_header_close_button_column: Option<Weak<DependencyObject>>,
    pane_header_toggle_button_column: Option<Weak<DependencyObject>>,
    pane_header_content_border_row: Option<Weak<DependencyObject>>,
    /// `m_paneTitleFrameworkElement` is a strong `tracker_ref`: the pane title `TextBlock` lives
    /// on while `UpdatePaneTitleFrameworkElementParents` leaves it outside every holder.
    _pane_title_element: Option<Strong<DependencyObject>>,
}

/// One of the `MenuItems` in the top pane: the flag and the attached width that
/// `TopNavigationViewDataProvider` keeps for it.
#[derive(Clone)]
struct TopItem {
    in_primary: bool,
    /// The width it last had in the bar, or `INVALID_WIDTH`.
    cached_width: f32,
    /// The text that the container of a data item last had in the bar, for the overflow menu.
    text: Option<String>,
}

/// `InvalidWidthCache` (TopNavigationViewDataProvider.cpp:257-260).
const INVALID_WIDTH: f32 = -1.0;

impl TopItem {
    const NEW: TopItem = TopItem { in_primary: true, cached_width: INVALID_WIDTH, text: None };

    fn has_valid_width(&self) -> bool {
        self.cached_width >= 0.0
    }

    /// `GetWidthForItem`: 0 for an item without a width.
    fn width(&self) -> f32 {
        self.cached_width.max(0.0)
    }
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
    /// `m_fromOnApplyTemplate`.
    from_on_apply_template: bool,
    /// `m_updateVisualStateForDisplayModeFromOnLoaded`.
    update_visual_state_for_display_mode_from_on_loaded: bool,
    /// `m_activeIndicator`: the selection indicator currently shown.
    active_indicator: Option<Weak<DependencyObject>>,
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
    /// `m_pendingSelectionChangedItem`, with `m_isSelectionChangedPending`.
    pending_selection_changed: Option<Value>,
    /// `m_selectedItemLayoutUpdatedRevoker`.
    layout_updated: Option<HandlerToken>,
    /// The item that Home or End made: it comes into view after its first layout.
    bring_into_view: Option<Weak<DependencyObject>>,
    /// `MenuItems` or `FooterMenuItems` takes over a whole source.
    is_mirroring_source: bool,
    /// `m_shouldRaiseItemInvokedAfterSelection`.
    should_raise_item_invoked_after_selection: bool,
    /// The container that `select_item` selects, for `change_selection`: equal data items have
    /// more than one.
    selecting_container: Option<Strong<DependencyObject>>,
    /// `m_shouldIgnoreNextSelectionChange` around `UpdateSelectedItemFromMenuItems`'s
    /// `SelectedItem` write: that selection never closes the pane (:4742).
    ignore_next_selection_change: bool,
    /// Top mode: the primary (fitted) items shown in `TopNavMenuItemsHost`.
    top_primary: Option<Strong<DependencyObject>>,
    /// Top mode: the overflow items moved out of the primary list.
    top_overflow: Option<Strong<DependencyObject>>,
    /// The overflow `MenuFlyout` attached to `TopNavOverflowButton`.
    top_overflow_flyout: Option<Weak<DependencyObject>>,
    /// Top mode: one entry for each of the `MenuItems`.
    top_items: Vec<TopItem>,
    /// `m_overflowButtonCachedWidth`.
    top_overflow_button_width: f32,
    /// The measure override runs, or items move between the bar and the overflow menu. The lists
    /// must not change then, and `InvalidateMeasure` of a measuring element does nothing.
    is_splitting: bool,
    /// What the arrange pass has to do because of that.
    invalidate_after_split: bool,
    bind_after_split: bool,
    /// The item that last received focus (for restoring focus when the pane closes).
    last_focused_item: Option<Weak<DependencyObject>>,
    /// `m_TabKeyPrecedesFocusChange`: the focus change in flight was started by the Tab key.
    tab_key_precedes_focus_change: bool,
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
    measure_override: Some(navigation_view_measure),
    arrange_override: Some(navigation_view_arrange),
    on_apply_template: Some(navigation_view_on_apply_template),
    on_create_automation_peer: Some(
        crate::navigation::navigation_view_automation_peer::on_create_automation_peer,
    ),
    ..ClassVTable::EMPTY
};

/// `NavigationView` metadata defaults (`NavigationView.Properties.cs`).
fn navigation_view_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        // The get-only `MenuItems`/`FooterMenuItems` vectors: reads return the collections the
        // control was created with, so `<NavigationView.MenuItems>` in XAML adds to them.
        PROP_NAVIGATIONVIEW_MENUITEMS => with_data(object, |data| data.menu_items.clone()).flatten().map(Value::Object),
        PROP_NAVIGATIONVIEW_FOOTERMENUITEMS => {
            with_data(object, |data| data.footer_menu_items.clone()).flatten().map(Value::Object)
        }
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
    ItemCollection::add_framework_vector_changed(&menu_items, on_menu_items_changed, link_ctx(link));
    let footer_items = ItemCollection::create();
    ItemCollection::add_framework_vector_changed(&footer_items, on_footer_items_changed, link_ctx(link));
    let template_settings = NavigationViewTemplateSettings::create();
    let _ = nav.set_value_internal(
        PropertyIndex(PROP_NAVIGATIONVIEW_TEMPLATESETTINGS),
        Value::Object(template_settings),
    );
    let footer_source = ItemCollection::create();
    let top_primary = ItemCollection::create();
    let top_overflow = ItemCollection::create();
    let factory = create_items_factory();
    nav.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(NavigationViewData {
            link,
            initial_non_forced_mode_update: true,
            menu_items: Some(menu_items),
            footer_menu_items: Some(footer_items),
            footer_source: Some(footer_source),
            top_primary: Some(top_primary),
            top_overflow: Some(top_overflow),
            item_factory: factory,
            ..NavigationViewData::default()
        }));
    });
    // `OnPreviewKeyDown` / `OnKeyDown` overrides (:2997-3036): the instance handlers on the
    // control itself, for the control's lifetime.
    for (event, handler) in [
        (EVENT_UIELEMENT_PREVIEWKEYDOWN, on_preview_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down),
        // `Loaded({ this, &NavigationView::OnLoaded })` in the constructor.
        (EVENT_FRAMEWORKELEMENT_LOADED, on_loaded),
    ] {
        add_handler_record(&nav, EventIndex(event), handler, link_ctx(link), None, false);
    }
    nav
}

fn navigation_view_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let old = object
        .class_data_mut::<ControlData, _>(|data| data.extra.take())
        .flatten();
    if let Some(Ok(data)) = old.map(|extra| extra.downcast::<NavigationViewData>()) {
        let data = *data;
        // At thread exit the table may already be destroyed: nothing is left to remove then.
        let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != data.link));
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
        if let Some(source) = data.top_primary {
            out.push(source);
        }
        if let Some(source) = data.top_overflow {
            out.push(source);
        }
        if let Some(flyout) = data.top_overflow_flyout.and_then(|weak| weak.upgrade()) {
            out.push(flyout);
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
            parts.top_nav_grid,
            parts.top_nav_menu_items_host,
            parts.top_nav_overflow_button,
            parts.top_nav_menu_items_overflow_host,
            parts.top_footer_menu_items_host,
            parts.pane_header_on_top_pane,
            parts.pane_custom_content_on_top_pane,
            parts.pane_footer_on_top_pane,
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
/// item is its own container. For any other item, `MenuItemTemplate` or `MenuItemTemplateSelector`
/// makes the container, or the content of a `NavigationViewItem` with `Content = item`.
static ITEM_FACTORY_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(factory_get_element_core),
    recycle_element_core: Some(factory_recycle_element_core),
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
    parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    if let Value::Object(object) = data
        && is_item_base(data)
    {
        return Ok(Some(object.clone()));
    }
    // `UpdateNavigationViewItemsFactory` (:4190-4199): the template, else the selector.
    let nav = parent.and_then(|parent| crate::navigation::find_navigation_view(parent));
    let object_property = |property| match nav.as_ref()?.get_value(PropertyIndex(property)) {
        Value::Object(object) => Some(object),
        _ => None,
    };
    let template = object_property(PROP_NAVIGATIONVIEW_MENUITEMTEMPLATE);
    let selector = object_property(PROP_NAVIGATIONVIEW_MENUITEMTEMPLATESELECTOR).filter(|_| template.is_none());
    let wrapper = match (&template, &selector) {
        (Some(template), _) => Some(ItemTemplateWrapper::from_template(template.clone())),
        (_, Some(selector)) => Some(ItemTemplateWrapper::from_selector(selector.clone())),
        _ => None,
    };
    // A selector may have no template for the item: it is shown as without one.
    if let Some(wrapper) = &wrapper
        && let Ok(root) = wrapper.get_element(data, parent)
    {
        if is_item_base(&Value::Object(root.clone())) {
            NavigationViewItem::set_created_by_items_factory(&root);
            return Ok(Some(root));
        }
        // The NavigationViewItem makes its own copy of the content.
        wrapper.recycle_element(&root, None)?;
    }
    let item = NavigationViewItem::create();
    NavigationViewItem::set_created_by_items_factory(&item);
    let _ = ContentControl::set_content(&item, data.clone());
    for (property, value) in [
        (PROP_CONTENTCONTROL_CONTENTTEMPLATE, template),
        (PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR, selector),
    ] {
        if let Some(value) = value {
            let _ = item.set_value(PropertyIndex(property), Value::Object(value));
        }
    }
    Ok(Some(item))
}

/// `RecycleElementCore` -> `UnlinkElementFromParent` (NavigationViewItemsFactory.cpp:93-146): the
/// item leaves its repeater, because another repeater or the overflow menu may take it. An element
/// that a template made goes back to the pool of the template.
fn factory_recycle_element_core(
    _factory: &DependencyObject,
    element: &Strong<DependencyObject>,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    // The container of a data item may show another item next.
    if NavigationViewItem::created_by_items_factory(element)
        && let Some(nav) = NavigationViewItemBase::navigation_view(element)
    {
        set_is_selected(&nav, element, false);
        let active = with_data(&nav, |data| data.active_indicator.as_ref().and_then(Weak::upgrade)).flatten();
        if active.is_some_and(|active| {
            NavigationViewItem::selection_indicator(element).is_some_and(|indicator| indicator.ptr_eq(&active))
        }) {
            animate_selection_changed(&nav, None);
        }
        NavigationViewItemBase::set_navigation_view_parent(element, None);
    }
    if let Some(parent) = parent {
        crate::repeater::view_manager::detach_recycled_element(parent, element);
    }
    match RecyclePool::get_origin_template(element) {
        Some(template) => ItemTemplateWrapper::from_template(template).recycle_element(element, None),
        None => Ok(()),
    }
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
    with_data_mut(nav, |data| data.from_on_apply_template = true);
    navigation_view_on_apply_template_core(nav);
    with_data_mut(nav, |data| data.from_on_apply_template = false);
}

fn navigation_view_on_apply_template_core(nav: &Strong<DependencyObject>) {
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
        top_nav_grid: template_part(nav, "TopNavGrid", TYPE_GRID),
        top_nav_menu_items_host: template_part(nav, "TopNavMenuItemsHost", TYPE_ITEMSREPEATER),
        top_nav_overflow_button: template_part(nav, "TopNavOverflowButton", TYPE_BUTTON),
        top_nav_menu_items_overflow_host: template_part(nav, "TopNavMenuItemsOverflowHost", TYPE_ITEMSREPEATER),
        top_footer_menu_items_host: template_part(nav, "TopFooterMenuItemsHost", TYPE_ITEMSREPEATER),
        pane_header_on_top_pane: template_part(nav, "PaneHeaderOnTopPane", TYPE_CONTENTCONTROL),
        pane_custom_content_on_top_pane: template_part(nav, "PaneCustomContentOnTopPane", TYPE_CONTENTCONTROL),
        pane_footer_on_top_pane: template_part(nav, "PaneFooterOnTopPane", TYPE_CONTENTCONTROL),
        root_split_view: template_part(nav, "RootSplitView", TYPE_SPLITVIEW),
        pane_title_holder: template_part(nav, "PaneTitleHolder", TYPE_FRAMEWORKELEMENT),
        pane_title_presenter: template_part(nav, "PaneTitlePresenter", TYPE_CONTENTCONTROL),
        pane_title_on_top_pane: template_part(nav, "PaneTitleOnTopPane", TYPE_CONTENTCONTROL),
        content_left_padding: template_part(nav, "ContentLeftPadding", TYPE_FRAMEWORKELEMENT),
        pane_header_close_button_column: template_part(nav, "PaneHeaderCloseButtonColumn", TYPE_COLUMNDEFINITION),
        pane_header_toggle_button_column: template_part(nav, "PaneHeaderToggleButtonColumn", TYPE_COLUMNDEFINITION),
        pane_header_content_border_row: template_part(nav, "PaneHeaderContentBorderRow", TYPE_ROWDEFINITION),
        _pane_title_element: Control::get_template_child(nav, "PaneTitleTextBlock"),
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
    // `m_paneTitleHolderFrameworkElementSizeChangedRevoker` (:598).
    if let Some(element) = parts.pane_title_holder.as_ref().and_then(Weak::upgrade) {
        let token = add_handler_record(
            &element,
            EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
            on_pane_title_holder_size_changed,
            link_ctx(link),
            None,
            false,
        );
        handlers.push((element.downgrade(), token));
    }
    // `m_leftNavItemsRepeaterLoadedRevoker`, `m_leftNavItemsRepeaterElementPreparedRevoker`,
    // `m_leftNavRepeaterGettingFocusRevoker` and their top/footer siblings (:465-575).
    for part in [
        &parts.menu_items_host,
        &parts.top_nav_menu_items_host,
        &parts.footer_menu_items_host,
        &parts.top_footer_menu_items_host,
    ] {
        let Some(element) = part.as_ref().and_then(Weak::upgrade) else { continue };
        for (event, handler) in [
            (EVENT_FRAMEWORKELEMENT_LOADED, on_repeater_loaded as RoutedEventHandlerFn),
            (EVENT_ITEMSREPEATER_ELEMENTPREPARED, on_repeater_element_prepared),
            (EVENT_UIELEMENT_GETTINGFOCUS, on_repeater_getting_focus),
        ] {
            let token = add_handler_record(&element, EventIndex(event), handler, link_ctx(link), None, false);
            handlers.push((element.downgrade(), token));
        }
    }

    with_data_mut(nav, |data| {
        data.parts = parts;
        data.part_handlers = handlers;
        data.applied_template = true;
    });

    update_button_names_and_tool_tips(nav);

    // The overflow button's menu is a `MenuFlyout` of 08-11 `MenuFlyoutItem`s (never a second
    // menu implementation); create it when the template's button has none.
    if let Some(button) = with_data(nav, |data| {
        data.parts.top_nav_overflow_button.as_ref().and_then(Weak::upgrade)
    })
    .flatten()
    {
        let flyout = match button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
            Value::Object(flyout) if MenuFlyout::is_menu_flyout(&flyout) => flyout,
            _ => {
                let flyout = MenuFlyout::create();
                let _ = button.set_value(PropertyIndex(PROP_BUTTON_FLYOUT), Value::Object(flyout.clone()));
                flyout
            }
        };
        with_data_mut(nav, |data| data.top_overflow_flyout = Some(flyout.downgrade()));
    }

    // `StackLayout.IsVirtualizationEnabled` (:479, 567): the first measure pass needs the width of
    // every item.
    for host in [part(nav, |p| p.top_nav_menu_items_host.clone()), part(nav, |p| p.top_footer_menu_items_host.clone())] {
        if let Some(layout) = host.and_then(|host| ItemsRepeater::layout(&host))
            && StackLayout::is_stack_layout(&layout)
        {
            let _ = StackLayout::set_is_virtualization_enabled(&layout, false);
        }
    }

    ensure_settings_item(nav);
    update_footer_items_source(nav);
    bind_items_sources(nav);

    // Initial setup (`OnApplyTemplate`, :694-706).
    update_pane_display_mode(nav);
    update_header_visibility(nav, display_mode(nav));
    update_pane_title_framework_element_parents(nav);
    update_title_bar_padding(nav);
    update_back_and_close_buttons_visibility(nav);
    update_single_selection_follows_focus_template_setting(nav);
    update_pane_visibility(nav);
    update_pane_toggle_button_visibility(nav);
    update_pane_buttons_widths(nav);
    apply_open_pane_length(nav, actual_width(nav));
    update_pane_title(nav);
    update_pane_header_content(nav);
    update_visual_state(nav);
    update_pane_overlay_group(nav);
    update_items_visual_state(nav);
}

/// Gives `owner` a new ToolTip with `text`.
fn set_text_tool_tip(owner: &Strong<DependencyObject>, text: &str) {
    let tool_tip = ToolTip::create();
    let _ = ContentControl::set_content(&tool_tip, Value::Str(text.into()));
    let _ = set_tool_tip(owner, Value::Object(tool_tip));
}

/// The names and tooltips that `OnApplyTemplate` gives the buttons (:409, 511-525, 600-659).
fn update_button_names_and_tool_tips(nav: &Strong<DependencyObject>) {
    set_pane_toggle_button_automation_name(nav);
    if let Some(button) = part(nav, |p| p.top_nav_overflow_button.clone()) {
        let _ = automation_properties::set_name(&button, OVERFLOW_BUTTON_NAME);
        if get_tool_tip(&button) == Value::Null {
            set_text_tool_tip(&button, OVERFLOW_BUTTON_TOOLTIP);
        }
    }
    if let Some(button) = template_part(nav, "PaneAutoSuggestButton", TYPE_BUTTON).and_then(|part| part.upgrade()) {
        let _ = automation_properties::set_name(&button, SEARCH_BUTTON_NAME);
        set_text_tool_tip(&button, SEARCH_BUTTON_NAME);
    }
    if let Some(button) = part(nav, |p| p.back_button.clone()) {
        let _ = automation_properties::set_name(&button, BACK_BUTTON_NAME);
    }
    if let Some(button) = part(nav, |p| p.close_button.clone()) {
        let _ = automation_properties::set_name(&button, CLOSE_BUTTON_NAME);
    }
    // The template has an empty ToolTip for each of these two buttons.
    for (name, text) in [
        ("NavigationViewBackButtonToolTip", BACK_BUTTON_TOOLTIP),
        ("NavigationViewCloseButtonToolTip", PANE_OPEN_NAME),
    ] {
        if let Some(tool_tip) = template_part(nav, name, TYPE_TOOLTIP).and_then(|part| part.upgrade()) {
            let _ = ContentControl::set_content(&tool_tip, Value::Str(text.into()));
        }
    }
}

/// `SetPaneToggleButtonAutomationName` (:1881-1902): the name and the tooltip of the menu button
/// say what it does next.
fn set_pane_toggle_button_automation_name(nav: &DependencyObject) {
    let Some(button) = part(nav, |p| p.toggle_pane_button.clone()) else { return };
    let open = bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN);
    let name = if open { PANE_OPEN_NAME } else { PANE_CLOSED_NAME };
    let _ = automation_properties::set_name(&button, name);
    set_text_tool_tip(&button, name);
}

/// `UpdateSettingsItemToolTip` (:1904-1919): only an open left pane shows the label itself.
fn update_settings_item_tool_tip(nav: &DependencyObject) {
    let Some(settings) = settings_item(nav) else { return };
    if !is_top_navigation_view(nav) && bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN) {
        let _ = set_tool_tip(&settings, Value::Null);
    } else {
        set_text_tool_tip(&settings, SETTINGS_NAME);
    }
}

/// Points the left/top menu and footer repeaters at the right collections for the current
/// pane display mode, through the items factory.
fn bind_items_sources(nav: &Strong<DependencyObject>) {
    if is_splitting(nav) {
        with_data_mut(nav, |data| data.bind_after_split = true);
        return;
    }
    reset_top_items(nav);
    // `UpdateRepeaterItemsSource`/`UpdateFooterRepeaterItemsSource` (:805-825): an items
    // collection (not an `ItemsSource`) takes its selection from `IsSelected`.
    update_selection_for_menu_items(nav);
    let top = is_top_navigation_view(nav);
    let factory = with_data(nav, |data| data.item_factory.clone()).flatten();
    let menu_source = if top {
        with_data(nav, |data| data.top_primary.clone()).flatten().map(Value::Object)
    } else {
        menu_items(nav).map(Value::Object)
    };
    let overflow_source = with_data(nav, |data| data.top_overflow.clone()).flatten().map(Value::Object);
    let footer_source = with_data(nav, |data| data.footer_source.clone()).flatten().map(Value::Object);
    let hosts = with_data(nav, |data| {
        vec![
            (data.parts.menu_items_host.clone(), if top { None } else { menu_source.clone() }),
            (data.parts.top_nav_menu_items_host.clone(), if top { menu_source.clone() } else { None }),
            (data.parts.top_nav_menu_items_overflow_host.clone(), if top { overflow_source } else { None }),
            (data.parts.footer_menu_items_host.clone(), if top { None } else { footer_source.clone() }),
            (data.parts.top_footer_menu_items_host.clone(), if top { footer_source } else { None }),
        ]
    })
    .unwrap_or_default();
    for (part, source) in hosts {
        let Some(host) = part.and_then(|weak| weak.upgrade()) else { continue };
        let _ = ItemsRepeater::set_items_source(&host, source.unwrap_or(Value::Null));
        if let Some(factory) = &factory {
            let _ = ItemsRepeater::set_item_template(&host, Some(factory));
        }
    }
}

fn values_of(collection: &DependencyObject) -> Vec<Value> {
    (0..ItemCollection::size(collection)).filter_map(|index| ItemCollection::get_at(collection, index).ok()).collect()
}

fn top_primary(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(nav, |data| data.top_primary.clone()).flatten()
}

fn top_overflow(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(nav, |data| data.top_overflow.clone()).flatten()
}

fn top_items(nav: &DependencyObject) -> Vec<TopItem> {
    with_data(nav, |data| data.top_items.clone()).unwrap_or_default()
}

fn is_splitting(nav: &DependencyObject) -> bool {
    with_data(nav, |data| data.is_splitting).unwrap_or(false)
}

/// Runs `split`, in which app code cannot change the lists of the top pane.
fn while_splitting<R>(nav: &DependencyObject, split: impl FnOnce() -> R) -> R {
    let before = with_data_mut(nav, |data| std::mem::replace(&mut data.is_splitting, true)).unwrap_or(false);
    let result = split();
    with_data_mut(nav, |data| data.is_splitting = before);
    result
}

/// `InvalidateTopNavPrimaryLayout` (:3549-3555).
fn invalidate_top_nav_primary_layout(nav: &DependencyObject) {
    if is_top_navigation_view(nav) && with_data(nav, |data| data.applied_template).unwrap_or(false) {
        with_data_mut(nav, |data| data.invalidate_after_split |= data.is_splitting);
        UIElement::invalidate_measure(nav);
    }
}

/// `TopNavigationViewDataProvider::SetDataSource`: every item is in the bar. The lists are empty
/// outside top mode.
fn reset_top_items(nav: &DependencyObject) {
    let (Some(items), Some(primary), Some(overflow)) = (menu_items(nav), top_primary(nav), top_overflow(nav)) else {
        return;
    };
    set_overflow_button_visibility(nav, COLLAPSED);
    if ItemCollection::size(&overflow) != 0 {
        ItemCollection::clear(&overflow);
    }
    let items = if is_top_navigation_view(nav) { values_of(&items) } else { Vec::new() };
    with_data_mut(nav, |data| data.top_items = vec![TopItem::NEW; items.len()]);
    if !items.is_empty() || ItemCollection::size(&primary) != 0 {
        ItemCollection::replace_all(&primary, items);
    }
}

/// `OnTopNavDataSourceChanged` (:3195-3210) with `TopNavigationViewDataProvider::OnDataSourceChanged`:
/// the menu closes and every item goes to the bar. The bar then has the indexes that `MenuItems`
/// had before the change, so it takes the change itself and keeps the other elements.
fn on_top_nav_data_source_changed(nav: &Strong<DependencyObject>, change: CollectionChange, index: u32) {
    let (Some(items), Some(primary)) = (menu_items(nav), top_primary(nav)) else { return };
    hide_top_overflow_menu(nav);
    if is_splitting(nav) {
        with_data_mut(nav, |data| data.bind_after_split = true);
        return;
    }
    while_splitting(nav, || move_all_items_to_primary_list(nav));
    let (old, new) = (ItemCollection::size(&primary), ItemCollection::size(&items));
    let value = ItemCollection::get_at(&items, index);
    match (change, value) {
        (CollectionChange::ItemInserted, Ok(value)) if new == old + 1 => {
            with_data_mut(nav, |data| {
                let at = data.top_items.len().min(index as usize);
                data.top_items.insert(at, TopItem::NEW);
            });
            let _ = ItemCollection::insert_at(&primary, index, value);
        }
        (CollectionChange::ItemRemoved, _) if new + 1 == old && index < old => {
            with_data_mut(nav, |data| {
                if (index as usize) < data.top_items.len() {
                    data.top_items.remove(index as usize);
                }
            });
            let _ = ItemCollection::remove_at(&primary, index);
        }
        (CollectionChange::ItemChanged, Ok(value)) if new == old => {
            let _ = ItemCollection::set_at(&primary, index, value);
        }
        _ => {}
    }
    // A reset, or `MenuItems` changed again before this change was reported.
    let items = values_of(&items);
    if top_items(nav).len() != items.len() || values_of(&primary) != items {
        reset_top_items(nav);
    }
    invalid_width_cache(nav);
}

/// `InvalidWidthCache`.
fn invalid_width_cache(nav: &DependencyObject) {
    with_data_mut(nav, |data| {
        for item in &mut data.top_items {
            item.cached_width = INVALID_WIDTH;
        }
    });
}

/// `SplitDataSourceBase::MoveItemToVector`: moves the item `index` of `MenuItems` between the two
/// lists, to the place that keeps the order.
fn move_item_to_vector(nav: &DependencyObject, index: usize, to_primary: bool) {
    let (Some(primary), Some(overflow)) = (top_primary(nav), top_overflow(nav)) else { return };
    let places = with_data_mut(nav, |data| {
        if data.top_items.get(index)?.in_primary == to_primary {
            return None;
        }
        data.top_items[index].in_primary = to_primary;
        let to = data.top_items[..index].iter().filter(|item| item.in_primary == to_primary).count();
        Some((index - to, to))
    });
    let Some((from, to)) = places.flatten() else { return };
    let (source, target, position) = if to_primary {
        (overflow, primary, POSITION_TOP_PRIMARY)
    } else {
        (primary, overflow, POSITION_TOP_OVERFLOW)
    };
    let Ok(value) = ItemCollection::get_at(&source, from as u32) else { return };
    let _ = ItemCollection::remove_at(&source, from as u32);
    // The position decides on the template of the item, so it comes before the next measure.
    if let Value::Object(item) = &value
        && is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), item.type_index())
    {
        NavigationViewItemBase::set_position(item, position);
    }
    let _ = ItemCollection::insert_at(&target, to as u32, value);
}

/// `MoveItemsToPrimaryList` / `MoveItemsOutOfPrimaryList`.
fn move_items(nav: &DependencyObject, indexes: &[usize], to_primary: bool) {
    for index in indexes {
        move_item_to_vector(nav, *index, to_primary);
    }
    // `OnOverflowItemsSourceCollectionChanged` (:267-273).
    if to_primary && top_overflow(nav).is_none_or(|overflow| ItemCollection::size(&overflow) == 0) {
        set_overflow_button_visibility(nav, COLLAPSED);
    }
}

fn move_all_items_to_primary_list(nav: &DependencyObject) {
    let all: Vec<usize> = (0..top_items(nav).len()).collect();
    move_items(nav, &all, true);
}

/// `NavigationView::MeasureOverride` (:1337-1363).
fn navigation_view_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    while_splitting(element, || {
        if is_top_primary_list_visible(element) {
            if available.width.is_infinite() {
                // We have infinite space, so move all items to primary list.
                move_all_items_to_primary_list(element);
            } else {
                handle_top_navigation_measure_override(element, available.width);
            }
            update_top_overflow_menu(element);
        }
        CONTENT_CONTROL_VTABLE.find_measure_override().map_or_else(SizeF::default, |base| base(element, available))
    })
}

/// The part of the measure pass that had to wait for its end.
fn navigation_view_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let size = SizeF { width: final_size.width, height: final_size.height };
    let size = CONTENT_CONTROL_VTABLE.find_arrange_override().map_or(size, |base| base(element, final_size));
    let (invalidate, bind) = with_data_mut(element, |data| {
        (std::mem::take(&mut data.invalidate_after_split), std::mem::take(&mut data.bind_after_split))
    })
    .unwrap_or_default();
    if bind && let Some(nav) = Weak::from_ref(element).upgrade() {
        bind_items_sources(&nav);
        update_items_visual_state(&nav);
    }
    if invalidate || bind {
        UIElement::invalidate_measure(element);
    }
    size
}

/// `IsTopNavigationView() && IsTopPrimaryListVisible()`, with the parts that the split needs.
fn is_top_primary_list_visible(nav: &DependencyObject) -> bool {
    is_top_navigation_view(nav)
        && with_data(nav, |data| data.applied_template).unwrap_or(false)
        && part(nav, |p| p.top_nav_grid.clone()).is_some()
        && part(nav, |p| p.top_nav_menu_items_host.clone()).is_some()
        && template_settings(nav)
            .is_some_and(|settings| NavigationViewTemplateSettings::top_pane_visibility(&settings) == VISIBLE)
}

/// `LayoutUtils::MeasureAndGetDesiredWidthFor(part, c_infSize)`.
fn measure_desired_width(nav: &DependencyObject, pick: fn(&Parts) -> Option<Weak<DependencyObject>>) -> f32 {
    part(nav, pick).map_or(0.0, |element| {
        UIElement::measure(&element, INFINITE_SIZE);
        UIElement::desired_size(&element).width
    })
}

/// `MeasureTopNavigationViewDesiredWidth` (:3557-3560).
fn measure_top_navigation_view_desired_width(nav: &DependencyObject) -> f32 {
    measure_desired_width(nav, |p| p.top_nav_grid.clone())
}

/// `HasTopNavigationViewItemNotInPrimaryList` (:3574-3577).
fn has_top_navigation_view_item_not_in_primary_list(nav: &DependencyObject) -> bool {
    top_items(nav).iter().any(|item| !item.in_primary)
}

/// `HandleTopNavigationMeasureOverride` (:3588-3604).
fn handle_top_navigation_measure_override(nav: &DependencyObject, available: f32) {
    if has_top_navigation_view_item_not_in_primary_list(nav) {
        handle_top_navigation_measure_override_overflow(nav, available);
    } else if measure_top_navigation_view_desired_width(nav) > available {
        // `HandleTopNavigationMeasureOverrideNormal` (:3606-3613).
        reset_and_rearrange_top_nav_items(nav, available);
    }
}

/// `HandleTopNavigationMeasureOverrideOverflow` (:3615-3639).
fn handle_top_navigation_measure_override_overflow(nav: &DependencyObject, available: f32) {
    let desired = measure_top_navigation_view_desired_width(nav);
    if desired > available {
        shrink_top_navigation_size(nav, desired, available);
    } else if desired < available {
        let items = top_items(nav);
        let overflow = || items.iter().filter(|item| !item.in_primary);
        // `WidthRequiredToRecoveryAllItemsToPrimary`.
        let button = with_data(nav, |data| data.top_overflow_button_width).unwrap_or(0.0);
        let fully_recover_width = (overflow().map(|item| item.width()).sum::<f32>() - button).max(0.0);
        // WinUI takes 0 for the width of an item without one, and puts too many items into the bar.
        if overflow().any(|item| !item.has_valid_width())
            || available >= desired + fully_recover_width + TOP_NAVIGATION_RECOVERY_GRACE_PERIOD_WIDTH
        {
            // It's possible to recover from Overflow to Normal state, so we restart the MeasureOverride from first step.
            reset_and_rearrange_top_nav_items(nav, available);
        } else {
            let movable = find_movable_items_recover_to_primary_list(&items, available - desired, &[]);
            if !movable.is_empty() {
                move_items(nav, &movable, true);
                // The items may be wider than they were when they left the bar.
                let desired = measure_top_navigation_view_desired_width(nav);
                if desired > available {
                    shrink_top_navigation_size(nav, desired, available);
                }
            }
        }
    }
}

/// `ResetAndRearrangeTopNavItems` (:3579-3586).
fn reset_and_rearrange_top_nav_items(nav: &DependencyObject, available: f32) {
    move_all_items_to_primary_list(nav);
    arrange_top_nav_items(nav, available);
}

/// `ArrangeTopNavItems` (:3641-3656).
fn arrange_top_nav_items(nav: &DependencyObject, available: f32) {
    set_overflow_button_visibility(nav, COLLAPSED);
    let desired = measure_top_navigation_view_desired_width(nav);
    if desired >= available {
        set_overflow_button_visibility(nav, VISIBLE);
        let desired_with_button = measure_top_navigation_view_desired_width(nav);
        with_data_mut(nav, |data| data.top_overflow_button_width = desired_with_button - desired);
        shrink_top_navigation_size(nav, desired_with_button, available);
    }
}

/// `SetOverflowButtonVisibility` (:3655-3661). The template binds the button to it.
fn set_overflow_button_visibility(nav: &DependencyObject, visibility: i64) {
    if let Some(settings) = template_settings(nav) {
        let _ = NavigationViewTemplateSettings::set_overflow_button_visibility(&settings, visibility);
    }
}

/// `ShrinkTopNavigationSize` (:3822-3853).
fn shrink_top_navigation_size(nav: &DependencyObject, desired: f32, available: f32) {
    update_top_navigation_width_cache(nav);
    let selected = selected_top_item_index(nav);
    let possible_width_for_primary_list =
        measure_desired_width(nav, |p| p.top_nav_menu_items_host.clone()) - (desired - available);
    if possible_width_for_primary_list >= 0.0 {
        // Remove all items which is not visible except first item and selected item.
        let items = top_items(nav);
        let mut to_be_removed =
            find_movable_items_beyond_available_width(&items, possible_width_for_primary_list, selected);
        keep_at_least_one_item_in_primary_list(&items, &mut to_be_removed, true);
        move_items(nav, &to_be_removed, false);
    }

    let width_at_least_to_be_removed = measure_top_navigation_view_desired_width(nav) - available;
    if width_at_least_to_be_removed > 0.0 {
        let items = top_items(nav);
        let mut to_be_removed =
            find_movable_items_to_be_removed_from_primary_list(&items, width_at_least_to_be_removed, selected);
        keep_at_least_one_item_in_primary_list(&items, &mut to_be_removed, false);
        move_items(nav, &to_be_removed, false);
    }
}

/// `FindMovableItemsRecoverToPrimaryList` (:3856-3901).
fn find_movable_items_recover_to_primary_list(items: &[TopItem], mut available: f32, include: &[usize]) -> Vec<usize> {
    // Included items take high priority, all of them are included in recovery list.
    let mut to_be_moved = include.to_vec();
    available -= include.iter().filter_map(|index| items.get(*index)).map(|item| item.width()).sum::<f32>();
    let mut index = 0;
    while index < items.len() && available > 0.0 {
        if !items[index].in_primary && !include.contains(&index) {
            let width = items[index].width();
            if available < width {
                break;
            }
            to_be_moved.push(index);
            available -= width;
        }
        index += 1;
    }
    // Keep at least one item out of the primary list: the grace period decides on a full recovery.
    if index == items.len() {
        to_be_moved.pop();
    }
    to_be_moved
}

/// `FindMovableItemsToBeRemovedFromPrimaryList` (:3903-3924), from the last item on.
fn find_movable_items_to_be_removed_from_primary_list(
    items: &[TopItem],
    mut width_at_least_to_be_removed: f32,
    exclude: Option<usize>,
) -> Vec<usize> {
    let mut to_be_moved = Vec::new();
    for (index, item) in items.iter().enumerate().rev() {
        if width_at_least_to_be_removed <= 0.0 {
            break;
        }
        if item.in_primary && exclude != Some(index) {
            to_be_moved.push(index);
            width_at_least_to_be_removed -= item.width();
        }
    }
    to_be_moved
}

/// `FindMovableItemsBeyondAvailableWidth` (:3926-3969). The width cache was just updated.
fn find_movable_items_beyond_available_width(items: &[TopItem], available: f32, selected: Option<usize>) -> Vec<usize> {
    let mut required = 0.0;
    let mut to_be_moved = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if !item.in_primary || selected == Some(index) {
            continue;
        }
        if required <= available {
            required += item.width();
        }
        if required > available || !item.has_valid_width() {
            to_be_moved.push(index);
        }
    }
    to_be_moved
}

/// `KeepAtLeastOneItemInPrimaryList` (:3971-3984).
fn keep_at_least_one_item_in_primary_list(items: &[TopItem], to_be_removed: &mut Vec<usize>, should_keep_first: bool) {
    if to_be_removed.is_empty() || to_be_removed.len() != items.iter().filter(|item| item.in_primary).count() {
        return;
    }
    if should_keep_first {
        to_be_removed.remove(0);
    } else {
        to_be_removed.pop();
    }
}

/// `GetSelectedItemIndex` (:3986-3989).
fn selected_top_item_index(nav: &DependencyObject) -> Option<usize> {
    match selected_item(nav) {
        Value::Null => None,
        selected => {
            let items = menu_items(nav)?;
            usize::try_from(ItemCollection::index_of(&items, &selected)).ok()
        }
    }
}

/// `UpdateTopNavigationWidthCache` (:4001-4023).
fn update_top_navigation_width_cache(nav: &DependencyObject) {
    let Some(host) = part(nav, |p| p.top_nav_menu_items_host.clone()) else { return };
    let containers: Vec<_> = (0..)
        .map_while(|index| ItemsRepeater::try_get_element(&host, index))
        .map(|container| {
            let is_data = menu_item_from_container(&container) != Some(Value::Object(container.clone()));
            let text = is_data.then(|| content_text(&ContentControl::content(&container)));
            (UIElement::desired_size(&container).width, text)
        })
        .collect();
    with_data_mut(nav, |data| {
        for (item, (width, text)) in data.top_items.iter_mut().filter(|item| item.in_primary).zip(containers) {
            item.cached_width = width;
            item.text = text;
        }
    });
}

/// `TopNavigationViewItemContentChanged` (:3227-3237).
pub(crate) fn top_navigation_view_item_content_changed(nav: &DependencyObject) {
    if matches!(nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_MENUITEMSSOURCE)), Value::Null) {
        invalid_width_cache(nav);
    }
    invalidate_top_nav_primary_layout(nav);
}

/// Selects `item`, shown by `container`. `SelectOverflowItem` (:3663-3766) moves it into the bar
/// when it is in the overflow menu, where a data item has no `container`. An item with children moves only on a click (`moves_parent`):
/// in WinUI that is when the menu closes.
fn select_item(nav: &Strong<DependencyObject>, item: &Value, container: Option<&Strong<DependencyObject>>, moves_parent: bool) {
    let index = menu_items(nav).and_then(|items| usize::try_from(ItemCollection::index_of(&items, item)).ok());
    if let Some(index) = index
        && top_items(nav).get(index).is_some_and(|item| !item.in_primary)
        && !is_splitting(nav)
        && selected_item(nav) != *item
        && container.is_none_or(|container| NavigationViewItem::selects_on_invoked(container))
        && (moves_parent || !container.is_some_and(|container| NavigationViewItem::has_children(container)))
    {
        hide_top_overflow_menu(nav);
        while_splitting(nav, || {
            if !exchange_overflow_item(nav, index) {
                // Not all items have known width, or the bar would have a gap: redo the layout.
                move_all_items_to_primary_list(nav);
            }
            if container.is_none() {
                // The bar makes the container of a data item, for the events.
                measure_top_navigation_view_desired_width(nav);
            }
        });
    }
    with_data_mut(nav, |data| data.selecting_container = container.cloned());
    let _ = nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM), item.clone());
    // `change_selection` does not run when the value stays the same.
    with_data_mut(nav, |data| data.selecting_container = None);
}

/// The main path of `SelectOverflowItem`: the last items of the bar make room for the item `index`.
fn exchange_overflow_item(nav: &DependencyObject, index: usize) -> bool {
    let items = top_items(nav);
    let Some(grid) = part(nav, |p| p.top_nav_grid.clone()) else { return false };
    // Closing the menu ran app code, which may have changed the items.
    let Some(item) = items.get(index).filter(|item| !item.in_primary) else { return false };
    let width_at_least_to_be_removed =
        measure_top_navigation_view_desired_width(nav) + item.width() - actual_width(&grid) as f32;
    let to_be_removed = find_movable_items_to_be_removed_from_primary_list(&items, width_at_least_to_be_removed, None);
    let removed_width: f32 = to_be_removed.iter().map(|index| items[*index].width()).sum();
    let mut to_be_added =
        find_movable_items_recover_to_primary_list(&items, removed_width - width_at_least_to_be_removed, &[index]);
    if !to_be_added.contains(&index) {
        to_be_added.push(index);
    }
    if to_be_added.iter().any(|index| !items[*index].has_valid_width()) {
        return false;
    }
    move_items(nav, &to_be_removed, false);
    move_items(nav, &to_be_added, true);
    !need_rearrange_of_top_elements(&top_items(nav), index)
}

/// `NeedRearrangeOfTopElementsAfterOverflowSelectionChanged` (:3768-3820): items follow the
/// selected one in the bar, and an item is missing before or after it.
fn need_rearrange_of_top_elements(items: &[TopItem], selected: usize) -> bool {
    let primary: Vec<usize> = (0..items.len()).filter(|index| items[*index].in_primary).collect();
    let at = primary.iter().position(|index| *index == selected).unwrap_or(0);
    at + 1 < primary.len() && primary[at.saturating_sub(1)..].windows(2).any(|pair| pair[0] + 1 != pair[1])
}

/// `CloseTopNavigationViewFlyout`.
fn hide_top_overflow_menu(nav: &DependencyObject) {
    if let Some(flyout) = with_data(nav, |data| data.top_overflow_flyout.as_ref().and_then(Weak::upgrade)).flatten()
        && FlyoutBase::is_open(&flyout)
    {
        FlyoutBase::hide(&flyout);
    }
}

/// Gives the overflow `MenuFlyout` one 08-11 `MenuFlyoutItem` per overflow item, carrying the
/// original item in `Tag` so its `Click` invokes it. Leaves a menu that is still right alone.
fn update_top_overflow_menu(nav: &DependencyObject) {
    let Some(overflow) = top_overflow(nav) else { return };
    let Some(flyout) = with_data(nav, |data| data.top_overflow_flyout.as_ref().and_then(Weak::upgrade)).flatten() else {
        return;
    };
    let texts = top_items(nav).into_iter().filter(|item| !item.in_primary).map(|item| item.text);
    let entries: Vec<(Value, String)> = values_of(&overflow)
        .into_iter()
        .zip(texts)
        .map(|(item, text)| {
            let text = match &item {
                Value::Object(object) if is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), object.type_index()) => {
                    if let Value::Str(text) = ContentControl::content(object) { text.to_string() } else { String::new() }
                }
                _ => text.unwrap_or_else(|| content_text(&item)),
            };
            (item, text)
        })
        .collect();
    let items = MenuFlyout::items(&flyout);
    let shown = values_of(&items).into_iter().filter_map(|entry| match entry {
        Value::Object(entry) => {
            Some((entry.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), MenuFlyoutItem::text(&entry)))
        }
        _ => None,
    });
    if shown.eq(entries.iter().cloned()) {
        return;
    }
    ItemCollection::clear(&items);
    let link = with_data(nav, |data| data.link).unwrap_or(0);
    for (item, text) in entries {
        let menu_item = MenuFlyoutItem::create();
        let _ = MenuFlyoutItem::set_text(&menu_item, &text);
        let _ = menu_item.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), item);
        let click = EventIndex(EVENT_MENUFLYOUTITEM_CLICK);
        add_handler_record(&menu_item, click, on_overflow_menu_item_click, link_ctx(link), None, false);
        ItemCollection::append(&items, Value::Object(menu_item));
    }
}

/// An overflow menu item's `Click`: invoke the original item (validated against `MenuItems`,
/// T-08-19). The `MenuFlyoutItem` closes its own menu after raising `Click`.
extern "C" fn on_overflow_menu_item_click(
    ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    let item = sender.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG));
    if is_enabled(&nav) && collection_contains(menu_items(&nav), &item) {
        // A data item has no container before it is in the bar.
        on_item_invoked(&nav, &item, container_from_data(&nav, &item).as_ref());
    }
}

/// `OnPreviewKeyDown` (:2997-3001).
extern "C" fn on_preview_key_down(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(nav) = nav_for_ctx(ctx) {
        with_data_mut(&nav, |data| data.tab_key_precedes_focus_change = false);
    }
}

/// `OnKeyDown` (:3003-3036), the part the core port does not handle elsewhere: Tab marks the
/// coming focus change as tab navigation (arrow-key navigation through the repeater never
/// reaches here), so `OnRepeaterGettingFocus` can tell the two apart.
extern "C" fn on_key_down(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    let tab = args.payload::<KeyRoutedEventArgs>().is_some_and(|key| key.key() == VK_TAB);
    with_data_mut(&nav, |data| data.tab_key_precedes_focus_change = tab);
}

/// The four root repeaters, `IsRootItemsRepeater` (:1054-1066): menu and footer, left and top.
fn root_items_repeaters(nav: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    with_data(nav, |data| {
        [
            &data.parts.menu_items_host,
            &data.parts.top_nav_menu_items_host,
            &data.parts.footer_menu_items_host,
            &data.parts.top_footer_menu_items_host,
        ]
        .into_iter()
        .filter_map(|part| part.as_ref().and_then(Weak::upgrade))
        .collect()
    })
    .unwrap_or_default()
}

/// `GetParentRootItemsRepeaterForContainer` (:1076-1095): the menu/footer repeater part (left or
/// top) that hosts `container`, directly or through parent items.
fn parent_root_items_repeater(nav: &DependencyObject, container: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let roots = root_items_repeaters(nav);
    let mut current = crate::VisualTreeHelper::get_parent(container);
    while let Some(node) = current {
        if let Some(root) = roots.iter().find(|root| root.ptr_eq(&node)) {
            return Some(root.clone());
        }
        current = crate::VisualTreeHelper::get_parent(&node);
    }
    None
}

/// `GetContainerForIndexPath(SelectedIndex, lastVisible = true)` (:5321-5400): the selected
/// container, or the outermost collapsed parent item that hides it.
fn selected_container_last_visible(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let selected = selected_container(nav)?;
    let mut visible = selected.clone();
    let mut current = crate::navigation::find_item_ancestor(&selected);
    while let Some(parent) = current {
        if !NavigationViewItem::is_expanded(&parent) {
            visible = parent.clone();
        }
        current = crate::navigation::find_item_ancestor(&parent);
    }
    Some(visible)
}

/// `OnRepeaterGettingFocus` (:2854-2955). When the Tab key moves keyboard focus into a menu
/// repeater from outside it, and the selected item lives in that repeater, focus goes to the
/// selected item instead of the repeater's first or last item. Tab or Shift+Tab from inside the
/// repeater skips the rest of its items and leaves it. Redirection only ever happens for a
/// focus change entering from outside the root repeater or leaving it, so it cannot loop
/// (T-08-45).
/// `OnRepeaterLoaded` (:4207-4223): a repeater that loads after `SelectedItem` was set shows
/// the selection indicator of the selected item's container.
extern "C" fn on_repeater_loaded(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    let Some(container) = selected_container(&nav) else { return };
    if !NavigationViewItem::selects_on_invoked(&container) {
        animate_selection_changed(&nav, Some(&container));
        return;
    }
    set_is_selected(&nav, &container, true);
    animate_selection_changed(&nav, Some(&container));
}

/// `FindSelectionIndicator` (:2269-2292): the container's indicator, applying its template
/// first when the container has not been laid out yet.
fn find_selection_indicator(container: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    if !is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), container.type_index()) {
        return None;
    }
    if let Some(indicator) = NavigationViewItem::selection_indicator(container) {
        return Some(indicator);
    }
    let _ = Control::apply_template(container);
    NavigationViewItem::selection_indicator(container)
}

/// `ResetElementAnimationProperties` (:2232-2244): the indicator's opacity. The port never
/// offsets or scales the indicator's visual, so there is no visual transform to reset.
fn reset_element_animation_properties(element: Option<&Strong<DependencyObject>>, opacity: f64) {
    if let Some(element) = element {
        let _ = element.set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::F64(opacity));
    }
}

/// `AnimateSelectionChanged` (:1989-2111): hides the previous selection indicator and shows the
/// next one. WinUI slides the indicator between two items with composition animations when
/// `SharedHelpers::IsAnimationsEnabled()`; the port takes WinUI's no-animation branch
/// ("if animations are turned off, attempt to correctly set the positions and opacities"),
/// which leaves the same end state.
fn animate_selection_changed(nav: &Strong<DependencyObject>, next_item: Option<&Strong<DependencyObject>>) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let prev = with_data(nav, |data| data.active_indicator.as_ref().and_then(Weak::upgrade)).flatten();
    let next = next_item.and_then(find_selection_indicator);
    let same = match (&prev, &next) {
        (Some(a), Some(b)) => a.ptr_eq(b),
        (None, None) => true,
        _ => false,
    };
    if !same {
        reset_element_animation_properties(prev.as_ref(), 0.0);
        reset_element_animation_properties(next.as_ref(), 1.0);
    }
    with_data_mut(nav, |data| data.active_indicator = next.as_ref().map(|n| n.downgrade()));
}

extern "C" fn on_repeater_getting_focus(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    on_repeater_getting_focus_impl(&nav, sender, args);
    with_data_mut(&nav, |data| data.tab_key_precedes_focus_change = false);
}

fn on_repeater_getting_focus_impl(nav: &Strong<DependencyObject>, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let tab = with_data(nav, |data| data.tab_key_precedes_focus_change).unwrap_or(false);
    let Some(focus_args) = args.payload::<GettingFocusEventArgs>() else { return };
    if !tab || focus_args.input_device() != FocusInputDeviceKind::Keyboard {
        return;
    }
    let Some(selected) = selected_container_last_visible(nav) else { return };
    let Some(old_focused) = focus_args.old_focused_element().cloned() else { return };
    let direction = focus_args.direction();
    let new_is_item = focus_args.new_focused_element().is_some_and(|element| {
        is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), element.type_index())
    });
    let Some(new_root) = Weak::from_ref(sender).upgrade() else { return };
    if !is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), new_root.type_index()) {
        return;
    }

    // Was the last focused element in the same root repeater?
    let mut focus_outside_current_root = true;
    let mut cursor = Some(old_focused);
    while let Some(node) = cursor {
        if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), node.type_index()) {
            focus_outside_current_root = !parent_root_items_repeater(nav, &node).is_some_and(|root| root.ptr_eq(&new_root));
            break;
        }
        cursor = crate::VisualTreeHelper::get_parent(&node);
    }

    let root_for_selected = parent_root_items_repeater(nav, &selected);
    if root_for_selected.is_some_and(|root| root.ptr_eq(&new_root)) && focus_outside_current_root {
        // Focus enters the root repeater holding the selected item: put it on that item.
        if let Some(payload) = args.payload_mut::<GettingFocusEventArgs>()
            && payload.try_set_new_focused_element(Some(&selected))
        {
            args.set_handled(true);
        }
    } else if !focus_outside_current_root
        && new_is_item
        && matches!(direction, FocusNavigationDirection::Previous | FocusNavigationDirection::Next)
    {
        // Tab or Shift+Tab from within the same root repeater moves focus outside it: turn the
        // repeater's items off as tab stops until the search finds something else.
        let options = FindNextElementOptions {
            search_root: crate::content_root::xaml_root_for(nav).and_then(|root| root.content()),
            ..FindNextElementOptions::new()
        };
        let mut tab_stops_off: Vec<Strong<DependencyObject>> = Vec::new();
        let mut next = FocusManager::find_next_element(direction, Some(&options));
        while let Some(candidate) = next.clone()
            && is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), candidate.type_index())
            && parent_root_items_repeater(nav, &candidate).is_some_and(|root| root.ptr_eq(&new_root))
            && !tab_stops_off.iter().any(|off| off.ptr_eq(&candidate))
        {
            let _ = candidate.set_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP), Value::Bool(false));
            tab_stops_off.push(candidate);
            next = FocusManager::find_next_element(direction, Some(&options));
        }
        for item in &tab_stops_off {
            let _ = item.set_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP), Value::Bool(true));
        }
        if next.is_some()
            && let Some(payload) = args.payload_mut::<GettingFocusEventArgs>()
            && payload.try_set_new_focused_element(next.as_ref())
        {
            args.set_handled(true);
        }
    }
}

/// `OnNavigationViewItemOnGotFocus` (:2957-2984): `SelectionFollowsFocus` selects the focused
/// item (not an item in the overflow menu, and only when `SelectsOnInvoked` is true).
pub(crate) fn on_item_got_focus(item: &Strong<DependencyObject>) {
    let Some(nav) = NavigationViewItemBase::navigation_view(item) else { return };
    with_data_mut(&nav, |data| data.last_focused_item = Some(item.downgrade()));
    if enum_property(&nav, PROP_NAVIGATIONVIEW_SELECTIONFOLLOWSFOCUS) != SELECTION_FOLLOWS_FOCUS_ENABLED {
        return;
    }
    if !NavigationViewItem::selects_on_invoked(item) || NavigationViewItemBase::is_selected(item) {
        return;
    }
    let in_overflow = collection_contains(top_overflow(&nav), &Value::Object(item.clone()));
    if is_top_navigation_view(&nav) && in_overflow {
        return;
    }
    on_item_clicked(&nav, item);
}

/// The repeater that shows `item`, the index of `item` in it and the number of its entries.
fn sibling_items(item: &DependencyObject) -> Option<(Strong<DependencyObject>, i32, i32)> {
    let repeater = crate::VisualTreeHelper::get_parent(item)
        .filter(|parent| is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), parent.type_index()))?;
    let index = ItemsRepeater::get_element_index(&repeater, item);
    let view = ItemsRepeater::items_source_view(&repeater)?;
    let count = ItemsSourceView::count(&view);
    (index >= 0).then_some((repeater, index, count))
}

/// Focuses the first realized item of `indexes` that takes the focus.
fn focus_realized_item(repeater: &Strong<DependencyObject>, mut indexes: impl Iterator<Item = i32>) -> bool {
    indexes.any(|index| {
        ItemsRepeater::try_get_element(repeater, index)
            .is_some_and(|element| is_navigation_view_item(&element) && focus_item(&element))
    })
}

fn focus_item(item: &Strong<DependencyObject>) -> bool {
    UIElement::focus(item, FocusState::Keyboard)
}

/// `HandleKeyEventForNavigationViewItem` (:2892-2930): Enter/Space invoke; Home/End focus the
/// first/last item; Left/Right traverse the top primary list; Up/Down traverse the left list
/// (Down enters an expanded item's children).
pub(crate) fn handle_item_key_down(item: &Strong<DependencyObject>, key: u32, alt: bool) -> bool {
    let Some(nav) = NavigationViewItemBase::navigation_view(item) else { return false };
    match key {
        VK_ENTER => {
            on_item_clicked(&nav, item);
            true
        }
        VK_SPACE if !alt => {
            on_item_clicked(&nav, item);
            true
        }
        VK_HOME | VK_END => {
            let Some((repeater, _, count)) = sibling_items(item) else { return false };
            // The items of the pane are virtualized, unlike in WinUI, so the target may not exist yet.
            let target = (0..count)
                .map(|index| if key == VK_HOME { index } else { count - 1 - index })
                .filter_map(|index| {
                    let realized = ItemsRepeater::try_get_element(&repeater, index);
                    let is_new = realized.is_none();
                    Some((realized.or_else(|| ItemsRepeater::get_or_create_element(&repeater, index))?, is_new))
                })
                .find(|(element, _)| is_navigation_view_item(element));
            let Some((target, is_new)) = target else { return false };
            let focused = focus_item(&target);
            if focused && is_new {
                with_data_mut(&nav, |data| data.bring_into_view = Some(target.downgrade()));
                wait_for_layout_updated(&nav);
            }
            focused
        }
        VK_LEFT if is_top_navigation_view(&nav) => focus_sibling(item, -1),
        VK_RIGHT if is_top_navigation_view(&nav) => focus_sibling(item, 1),
        VK_UP => focus_sibling(item, -1),
        VK_DOWN => {
            let children = NavigationViewItem::repeater(item)
                .filter(|_| NavigationViewItem::is_expanded(item) && NavigationViewItem::has_children(item));
            if let Some(children) = children
                && let Some(view) = ItemsRepeater::items_source_view(&children)
                && focus_realized_item(&children, 0..ItemsSourceView::count(&view))
            {
                return true;
            }
            focus_sibling(item, 1)
        }
        _ => false,
    }
}

fn focus_sibling(item: &Strong<DependencyObject>, delta: i32) -> bool {
    let Some((repeater, index, count)) = sibling_items(item) else { return false };
    let steps = if delta < 0 { index } else { count - 1 - index };
    focus_realized_item(&repeater, (1..=steps).map(|step| index + delta * step))
}

/// Focus restoration when the pane closes: a focused item inside the closing pane hands focus
/// to the pane toggle button so keyboard focus is not lost inside a collapsed pane.
fn restore_focus_on_pane_closed(nav: &Strong<DependencyObject>) {
    if is_top_navigation_view(nav) {
        return;
    }
    let Some(item) = with_data_mut(nav, |data| data.last_focused_item.take())
        .flatten()
        .and_then(|weak| weak.upgrade())
    else {
        return;
    };
    if UIElement::focus_state(&item) == FocusState::Unfocused {
        return;
    }
    if let Some(toggle) = with_data(nav, |data| {
        data.parts.toggle_pane_button.as_ref().and_then(Weak::upgrade)
    })
    .flatten()
    {
        let _ = UIElement::focus(&toggle, FocusState::Programmatic);
    }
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

/// `UpdateSelectionForMenuItems` (:4676-4700): with no `SelectedItem`, the first
/// `NavigationViewItem` of `MenuItems` (then `FooterMenuItems`) with `IsSelected` becomes the
/// selected item, and any later one is unselected.
fn update_selection_for_menu_items(nav: &Strong<DependencyObject>) {
    if !matches!(selected_item(nav), Value::Null) {
        return;
    }
    let mut found_first_selected = false;
    for (collection, source) in [
        (menu_items(nav), PROP_NAVIGATIONVIEW_MENUITEMSSOURCE),
        (footer_menu_items(nav), PROP_NAVIGATIONVIEW_FOOTERMENUITEMSSOURCE),
    ] {
        let Some(collection) = collection else { continue };
        if !matches!(nav.get_value(PropertyIndex(source)), Value::Null) {
            continue;
        }
        // `UpdateSelectedItemFromMenuItems` (:4702-4727).
        for index in 0..ItemCollection::size(&collection) {
            let Ok(Value::Object(item)) = ItemCollection::get_at(&collection, index) else { continue };
            if !is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), item.type_index())
                || !NavigationViewItemBase::is_selected(&item)
            {
                continue;
            }
            if found_first_selected {
                NavigationViewItemBase::set_is_selected(&item, false);
            } else {
                with_data_mut(nav, |data| data.ignore_next_selection_change = true);
                let _ = nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM), Value::Object(item));
                with_data_mut(nav, |data| data.ignore_next_selection_change = false);
                found_first_selected = true;
            }
        }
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

/// `Symbol.Setting` (U+E713).
const SYMBOL_SETTING: i64 = 0xE713;

/// `CreateAndHookEventsToSettings` (:1301-1334): the settings item's icon (an `AnimatedIcon`
/// whose `FallbackIconSource` is the `Setting` symbol; the animated `Source` is REND-05, v2) and
/// its label, which only the left pane shows ("Add the name only in case of horizontal nav").
fn create_and_hook_events_to_settings(nav: &Strong<DependencyObject>) {
    let Some(item) = settings_item(nav) else { return };
    let icon = crate::icons::AnimatedIcon::create();
    let fallback = crate::icons::SymbolIconSource::create();
    let _ = fallback.set_value(
        PropertyIndex(uno_meta::tables::PROP_SYMBOLICONSOURCE_SYMBOL),
        Value::Enum(SYMBOL_SETTING),
    );
    let _ = crate::icons::AnimatedIcon::set_fallback_icon_source(&icon, Some(&fallback));
    let _ = NavigationViewItem::set_icon(&item, Value::Object(icon));
    let _ = automation_properties::set_name(&item, SETTINGS_NAME);
    let _ = item.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        Value::Str(std::rc::Rc::from("Settings")),
    );
    update_settings_item_tool_tip(nav);
    let content = if is_top_navigation_view(nav) {
        Value::Null
    } else {
        Value::Str(std::rc::Rc::from(SETTINGS_NAME))
    };
    let _ = ContentControl::set_content(&item, content);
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
        // The Content of the settings item: the same string object, as WinUI compares objects. An
        // item of the app with an equal text is another one.
        Value::Str(text) => settings_item(nav).is_some_and(|settings| {
            matches!(ContentControl::content(&settings), Value::Str(content) if Rc::ptr_eq(&content, text))
        }),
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
    invalidate_top_nav_primary_layout(nav);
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

extern "C" fn on_menu_items_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    clear_removed_selected_item(&nav, change);
    if is_top_navigation_view(&nav) {
        invalidate_top_nav_primary_layout(&nav);
        on_top_nav_data_source_changed(&nav, change, index);
    }
    update_items_visual_state(&nav);
    update_visual_state(&nav);
}

extern "C" fn on_footer_items_changed(ctx: *mut c_void, change: CollectionChange, _index: u32) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    clear_removed_selected_item(&nav, change);
    update_footer_items_source(&nav);
    update_items_visual_state(&nav);
}

/// `OnSelectionModelSelectionChanged` (:275-330) after `change` of the lists: a selected item that
/// was removed is no longer selectable, so `SelectedItem` becomes null (no throw).
fn clear_removed_selected_item(nav: &Strong<DependencyObject>, change: CollectionChange) {
    let (is_mirroring, applied_template) =
        with_data(nav, |data| (data.is_mirroring_source, data.applied_template)).unwrap_or_default();
    let selected = selected_item(nav);
    if is_mirroring || change == CollectionChange::ItemInserted || is_settings_item_value(nav, &selected) {
        return;
    }
    // A data item in neither list may still come before the load, or be the child of an item.
    let is_elsewhere = || {
        let mut roots = root_items_repeaters(nav).into_iter();
        !applied_template || roots.any(|root| search_entire_tree_for_container(&root, &selected).is_some())
    };
    if !lists_contain(nav, &selected) && (is_item_base(&selected) || !is_elsewhere()) {
        let _ = nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM), Value::Null);
    }
}

/// Whether `item`, or the outermost item that it is a child of, is in the lists.
fn lists_contain(nav: &DependencyObject, item: &Value) -> bool {
    let mut top_level = item.clone();
    while let Value::Object(object) = &top_level
        && is_item_base(&top_level)
        && let Some(parent) = crate::navigation::find_item_ancestor(object)
    {
        top_level = Value::Object(parent);
    }
    collection_contains(menu_items(nav), &top_level) || collection_contains(footer_menu_items(nav), &top_level)
}

fn collection_contains(collection: Option<Strong<DependencyObject>>, item: &Value) -> bool {
    collection.is_some_and(|collection| ItemCollection::index_of(&collection, item) >= 0)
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
        let callback = if is_menu { on_menu_source_vector_changed } else { on_footer_source_vector_changed };
        let token = source.add_framework_vector_changed(callback, link_ctx(link));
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
    nav: &Strong<DependencyObject>,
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
    // Only an item that the old list had is removed: the app may set `SelectedItem` first and the
    // sources after it.
    let was_there = lists_contain(nav, &selected_item(nav));
    with_data_mut(nav, |data| data.is_mirroring_source = true);
    match source {
        Some(source) => ItemCollection::replace_all(&items, source_values(source)),
        None => ItemCollection::clear(&items),
    }
    with_data_mut(nav, |data| data.is_mirroring_source = false);
    if was_there {
        clear_removed_selected_item(nav, CollectionChange::Reset);
    }
}

fn source_values(source: &dyn CollectionSource) -> Vec<Value> {
    (0..source.size()).filter_map(|index| source.get_at(index)).collect()
}

extern "C" fn on_menu_source_vector_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    if let Some(nav) = nav_for_ctx(ctx) {
        let source = with_data(&nav, |data| data.menu_source.clone()).flatten();
        on_source_vector_changed(&nav, PROP_NAVIGATIONVIEW_MENUITEMS, menu_items(&nav), source, change, index);
    }
}

extern "C" fn on_footer_source_vector_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    if let Some(nav) = nav_for_ctx(ctx) {
        let source = with_data(&nav, |data| data.footer_menu_source.clone()).flatten();
        on_source_vector_changed(&nav, PROP_NAVIGATIONVIEW_FOOTERMENUITEMS, footer_menu_items(&nav), source, change, index);
    }
}

/// The item list takes the change of its source at the same place, so the other containers stay.
fn on_source_vector_changed(
    nav: &Strong<DependencyObject>,
    items_property: u32,
    items: Option<Strong<DependencyObject>>,
    source: Option<(Rc<dyn CollectionSource>, u64)>,
    change: CollectionChange,
    index: u32,
) {
    let (Some(items), Some((source, _))) = (items, source) else { return };
    let _ = match (change, source.get_at(index)) {
        (CollectionChange::ItemInserted, Some(value)) => ItemCollection::insert_at(&items, index, value),
        (CollectionChange::ItemRemoved, _) => ItemCollection::remove_at(&items, index),
        (CollectionChange::ItemChanged, Some(value)) => ItemCollection::set_at(&items, index, value),
        _ => Ok(()),
    };
    // A reset, or app code changed the source again.
    if values_of(&items) != source_values(&*source) {
        mirror_source_into_items(nav, items_property, Some(&*source));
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
    set_pane_toggle_button_automation_name(nav);
    update_settings_item_tool_tip(nav);
    update_pane_title_framework_element_parents(nav);
    update_visual_state_for_display_mode_group(nav, display_mode(nav));
    update_is_closed_compact(nav);
    update_pane_overlay_group(nav);
    if !new_open {
        restore_focus_on_pane_closed(nav);
    }
}

/// `UpdateIsClosedCompact` (:1771-1793): the closed-compact states, the item flags and the
/// layout of the pane buttons.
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
    update_title_bar_padding(nav);
    update_back_and_close_buttons_visibility(nav);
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

/// `GetVisualStateDisplayMode`/`UpdateVisualStateForDisplayModeGroup` (:2626-2684).
fn update_visual_state_for_display_mode_group(nav: &Strong<DependencyObject>, display: i64) {
    let pane_display_mode = enum_property(nav, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE);
    let (state, mut split_view_mode) = if is_top_navigation_view(nav) {
        ("TopNavigationMinimal", SplitViewDisplayMode::Overlay)
    } else if pane_display_mode == PANE_DISPLAY_MODE_LEFT
        || (pane_display_mode == PANE_DISPLAY_MODE_AUTO && display == DISPLAY_MODE_EXPANDED)
    {
        ("Expanded", SplitViewDisplayMode::CompactInline)
    } else if pane_display_mode == PANE_DISPLAY_MODE_LEFT_COMPACT
        || (pane_display_mode == PANE_DISPLAY_MODE_AUTO && display == DISPLAY_MODE_COMPACT)
    {
        ("Compact", SplitViewDisplayMode::CompactOverlay)
    } else if should_show_back_button(nav) || should_show_close_button(nav) {
        ("MinimalWithBackButton", SplitViewDisplayMode::Overlay)
    } else {
        ("Minimal", SplitViewDisplayMode::Overlay)
    };
    // When the pane is made invisible the pane part of the SplitView collapses (:2655-2659).
    if !bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEVISIBLE) {
        split_view_mode = SplitViewDisplayMode::CompactOverlay;
    }
    VisualStateManager::go_to_state(nav, state, false);
    // `splitView.DisplayMode(splitViewDisplayMode)` after the visual states, deferred to
    // `OnLoaded` for every call that comes from `OnApplyTemplate` (:2672-2682).
    if with_data(nav, |data| data.from_on_apply_template).unwrap_or(false) {
        with_data_mut(nav, |data| data.update_visual_state_for_display_mode_from_on_loaded = true);
    } else if let Some(split_view) = root_split_view(nav) {
        let changed = SplitView::display_mode(&split_view) != split_view_mode;
        let _ = SplitView::set_display_mode(&split_view, split_view_mode);
        if changed {
            // `OnSplitViewClosedCompactChanged` (:1708-1716): the buttons stand side by side
            // only while the SplitView overlays the content.
            update_title_bar_padding(nav);
            update_back_and_close_buttons_visibility(nav);
        }
    }
}

/// `IsOverlay` (:1813-1823).
fn is_overlay(nav: &DependencyObject) -> bool {
    root_split_view(nav)
        .is_some_and(|split_view| SplitView::display_mode(&split_view) == SplitViewDisplayMode::Overlay)
}

fn root_split_view(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(nav, |data| data.parts.root_split_view.as_ref().and_then(Weak::upgrade)).flatten()
}

/// `OnLoaded` (:4234-4249): the deferred SplitView display mode, then the pane button widths.
extern "C" fn on_loaded(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    let deferred = with_data(&nav, |data| data.update_visual_state_for_display_mode_from_on_loaded)
        .unwrap_or(false);
    if deferred {
        with_data_mut(&nav, |data| data.update_visual_state_for_display_mode_from_on_loaded = false);
        update_visual_state_for_display_mode_group(&nav, display_mode(&nav));
    }
    update_pane_buttons_widths(&nav);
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
    }
    ensure_settings_item(nav);
    create_and_hook_events_to_settings(nav);
}

/// `SwapPaneHeaderContent`/`UpdateContentBindingsForPaneDisplayMode`: the header, pane header,
/// custom content and footer are hosted in the template's `ContentControl`s.
fn update_pane_header_content(nav: &Strong<DependencyObject>) {
    let top = is_top_navigation_view(nav);
    let host_of = |left: Option<Weak<DependencyObject>>, top_host: Option<Weak<DependencyObject>>| {
        if top { top_host.or(left) } else { left }
    };
    for (host, property) in [
        (
            with_data(nav, |data| data.parts.header_content.as_ref().and_then(Weak::upgrade)).flatten(),
            PROP_NAVIGATIONVIEW_HEADER,
        ),
        (
            with_data(nav, |data| host_of(
                data.parts.pane_header_content_border.clone(),
                data.parts.pane_header_on_top_pane.clone(),
            ))
            .flatten()
            .and_then(|weak| weak.upgrade()),
            PROP_NAVIGATIONVIEW_PANEHEADER,
        ),
        (
            with_data(nav, |data| host_of(
                data.parts.pane_custom_content_border.clone(),
                data.parts.pane_custom_content_on_top_pane.clone(),
            ))
            .flatten()
            .and_then(|weak| weak.upgrade()),
            PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT,
        ),
        (
            with_data(nav, |data| host_of(
                data.parts.footer_content_border.clone(),
                data.parts.pane_footer_on_top_pane.clone(),
            ))
            .flatten()
            .and_then(|weak| weak.upgrade()),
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
    // `UpdatePaneToggleButtonVisibility` (:4296-4300): the toggle is hidden in top mode.
    let visible = bool_property(nav, PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE)
        && !is_top_navigation_view(nav);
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
fn apply_open_pane_length(nav: &Strong<DependencyObject>, width: f64) {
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

/// `FindInApplicationResources`: a double of the application's resources, or `fallback`.
fn application_double(nav: &DependencyObject, key: &str, fallback: f64) -> f64 {
    let theme = match uno_props::theming::effective_theme(nav) {
        Theme::None => uno_styling::framework_theming::effective_base_theme(),
        theme => theme,
    };
    let high_contrast = uno_styling::framework_theming::high_contrast();
    uno_styling::application_resources()
        .and_then(|resources| ResourceDictionary::lookup(&resources, &ResourceKey::string(key), theme, high_contrast))
        .and_then(|value| if let Value::F64(value) = value { Some(value) } else { None })
        .unwrap_or(fallback)
}

/// `GridLengthHelper::FromPixels`. `None` for the size of a button without `Width` (NaN).
fn pixels(value: f64) -> Option<Value> {
    GridLength::from_pixels(value).map(|length| Value::Struct(StructValue::GridLength(length)))
}

fn set_part(element: Option<Strong<DependencyObject>>, property: u32, value: Option<Value>) {
    if let (Some(element), Some(value)) = (element, value) {
        let _ = element.set_value(PropertyIndex(property), value);
    }
}

/// `UpdateBackAndCloseButtonsVisibility` (:4540-4656).
fn update_back_and_close_buttons_visibility(nav: &Strong<DependencyObject>) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let show_back = should_show_back_button(nav);
    let show_close = should_show_close_button(nav);
    let visibility = |show: bool| Value::Enum(if show { VISIBLE } else { COLLAPSED });
    // `GetVisualStateDisplayMode` is `Minimal` or `MinimalWithBackButton`, and not in top mode.
    let pane_display_mode = enum_property(nav, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE);
    let use_left_padding = pane_display_mode == PANE_DISPLAY_MODE_LEFT_MINIMAL
        || (pane_display_mode == PANE_DISPLAY_MODE_AUTO && display_mode(nav) == DISPLAY_MODE_MINIMAL);
    let has_top_nav_grid = part(nav, |p| p.top_nav_grid.clone()).is_some();
    let mut left_padding = 0.0;
    let mut toggle_button_column = 0.0;
    let mut close_button_column = 0.0;
    let mut content_border_row = 0.0_f64;

    if let Some(settings) = template_settings(nav) {
        let _ = NavigationViewTemplateSettings::set_back_button_visibility(
            &settings,
            if show_back { VISIBLE } else { COLLAPSED },
        );
    }

    if part(nav, |p| p.toggle_pane_button.clone()).is_some()
        && bool_property(nav, PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE)
    {
        content_border_row = application_double(nav, "PaneToggleButtonHeight", PANE_TOGGLE_BUTTON_HEIGHT);
        toggle_button_column = application_double(nav, "PaneToggleButtonWidth", PANE_TOGGLE_BUTTON_WIDTH);
        if use_left_padding {
            left_padding = toggle_button_column;
        }
    }

    let back_button = part(nav, |p| p.back_button.clone());
    if let Some(button) = &back_button {
        // A template with a TopNavGrid binds the visibility to `TemplateSettings`.
        if !has_top_nav_grid {
            let _ = button.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), visibility(show_back));
        }
        if use_left_padding && show_back {
            left_padding += f64_property(button, PROP_FRAMEWORKELEMENT_WIDTH);
        }
    }

    if let Some(button) = part(nav, |p| p.close_button.clone()) {
        let _ = button.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), visibility(show_close));
        if show_close {
            content_border_row = content_border_row.max(f64_property(&button, PROP_FRAMEWORKELEMENT_HEIGHT));
            if use_left_padding {
                close_button_column = f64_property(&button, PROP_FRAMEWORKELEMENT_WIDTH);
                left_padding += close_button_column;
            }
        }
    }

    set_part(part(nav, |p| p.content_left_padding.clone()), PROP_FRAMEWORKELEMENT_WIDTH, Some(Value::F64(left_padding)));
    set_part(
        part(nav, |p| p.pane_header_toggle_button_column.clone()),
        PROP_COLUMNDEFINITION_WIDTH,
        pixels(toggle_button_column),
    );
    set_part(
        part(nav, |p| p.pane_header_close_button_column.clone()),
        PROP_COLUMNDEFINITION_WIDTH,
        pixels(close_button_column),
    );
    set_part(
        part(nav, |p| p.pane_header_content_border_row.clone()),
        PROP_ROWDEFINITION_MINHEIGHT,
        Some(Value::F64(content_border_row)),
    );

    if let Some(grid) = part(nav, |p| p.pane_content_grid.clone())
        && is_assignable_from(TypeIndex(TYPE_GRID), grid.type_index())
    {
        let height = if !is_overlay(nav) && show_back {
            BACK_BUTTON_HEIGHT
        } else if back_button.is_none() {
            // The row was the hamburger button and its margin before there was a back button.
            TOGGLE_BUTTON_HEIGHT_WITH_NO_BACK_BUTTON
        } else {
            0.0
        };
        // WinUI's check (`Size() >= 1`) lets a grid with one row through.
        let row = RowDefinitionCollection::get(&Grid::row_definitions(&grid), BACK_BUTTON_ROW_DEFINITION);
        set_part(row, PROP_ROWDEFINITION_HEIGHT, pixels(height));
    }

    if has_top_nav_grid {
        VisualStateManager::go_to_state(
            nav,
            if show_back { "BackButtonVisible" } else { "BackButtonCollapsed" },
            false,
        );
    }
    update_title_bar_padding(nav);
}

/// `UpdateTitleBarPadding` (:4757-4866): the margin that takes the toggle button, or the pane
/// title in its place, off the back or close button.
///
/// There is no `CoreApplicationViewTitleBar` (it is null in win32, :4766), so `topPadding` is
/// always 0, and `IsTitleBarAutoPaddingEnabled` has nothing to switch off.
fn update_title_bar_padding(nav: &Strong<DependencyObject>) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let top_padding = 0.0;
    let visible = |element: &Strong<DependencyObject>| is_visible(element);
    // The PaneHeader is hosted by PaneTitlePresenter and PaneTitleHolder, else by PaneToggleButton.
    let target = part(nav, |p| p.pane_title_holder.clone())
        .filter(visible)
        .or_else(|| part(nav, |p| p.toggle_pane_button.clone()).filter(visible));
    if let Some(target) = target {
        let overlay = is_overlay(nav);
        let (left, top) = if should_show_back_button(nav) {
            if overlay { (BACK_BUTTON_WIDTH, 0.0) } else { (0.0, BACK_BUTTON_HEIGHT) }
        } else if should_show_close_button(nav) && overlay {
            (BACK_BUTTON_WIDTH, 0.0)
        } else {
            (0.0, 0.0)
        };
        let margin = Thickness { left, top, right: 0.0, bottom: 0.0 };
        let _ = target.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
            Value::Struct(StructValue::Thickness(margin)),
        );
    }
    if let Some(settings) = template_settings(nav)
        && (NavigationViewTemplateSettings::top_padding(&settings) - top_padding).abs() > 0.1
    {
        let _ = NavigationViewTemplateSettings::set_top_padding(&settings, top_padding);
    }
}

/// `OnPaneTitleHolderSizeChanged` (:1662-1665).
extern "C" fn on_pane_title_holder_size_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(nav) = nav_for_ctx(ctx) {
        update_back_and_close_buttons_visibility(&nav);
    }
}

/// `UpdateSingleSelectionFollowsFocusTemplateSetting` (:3324-3327).
fn update_single_selection_follows_focus_template_setting(nav: &Strong<DependencyObject>) {
    let Some(settings) = template_settings(nav) else { return };
    let follows = enum_property(nav, PROP_NAVIGATIONVIEW_SELECTIONFOLLOWSFOCUS)
        == SELECTION_FOLLOWS_FOCUS_ENABLED;
    let _ = NavigationViewTemplateSettings::set_single_selection_follows_focus(&settings, follows);
}

/// `UpdatePaneOverlayGroup` (:4970-4984): the pane is overlaying when it is open and the
/// SplitView overlays it (`CompactOverlay`/`Overlay`).
fn update_pane_overlay_group(nav: &Strong<DependencyObject>) {
    if !with_data(nav, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    let Some(split_view) = root_split_view(nav) else { return };
    let overlay = bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN)
        && matches!(
            SplitView::display_mode(&split_view),
            SplitViewDisplayMode::CompactOverlay | SplitViewDisplayMode::Overlay
        );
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

fn part(nav: &DependencyObject, pick: fn(&Parts) -> Option<Weak<DependencyObject>>) -> Option<Strong<DependencyObject>> {
    with_data(nav, |data| pick(&data.parts)).flatten().and_then(|weak| weak.upgrade())
}

/// `UpdatePaneTitleFrameworkElementParents` (:1923-1953): the pane title `TextBlock` moves to
/// the pane toggle button, the left `PaneTitlePresenter` or the top `PaneTitleOnTopPane`, and
/// the holders with no title collapse (an empty top title takes no column width).
fn update_pane_title_framework_element_parents(nav: &Strong<DependencyObject>) {
    let Some(holder) = part(nav, |p| p.pane_title_holder.clone()) else { return };
    let toggle_visible = bool_property(nav, PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE);
    let top = is_top_navigation_view(nav);
    let title_size = match nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_PANETITLE)) {
        Value::Str(text) => text.len(),
        _ => 0,
    };
    let left_title_empty = toggle_visible
        || top
        || title_size == 0
        || (enum_property(nav, PROP_NAVIGATIONVIEW_PANEDISPLAYMODE) == PANE_DISPLAY_MODE_LEFT_MINIMAL
            && !bool_property(nav, PROP_NAVIGATIONVIEW_ISPANEOPEN));
    let _ = holder.set_value(
        PropertyIndex(PROP_UIELEMENT_VISIBILITY),
        Value::Enum(if left_title_empty { COLLAPSED } else { VISIBLE }),
    );
    let Some(title) = part(nav, |p| p.pane_title_text_block.clone()) else { return };
    let top_pane = part(nav, |p| p.pane_title_on_top_pane.clone());
    let first = set_pane_title_framework_element_parent(
        part(nav, |p| p.toggle_pane_button.clone()),
        &title,
        top || !toggle_visible,
    );
    let second = set_pane_title_framework_element_parent(
        part(nav, |p| p.pane_title_presenter.clone()),
        &title,
        top || toggle_visible,
    );
    let third = set_pane_title_framework_element_parent(top_pane.clone(), &title, !top || toggle_visible);
    if let Some(parent) = first.as_ref().or(second.as_ref()).or(third.as_ref()) {
        let _ = ContentControl::set_content(parent, Value::Object(title.clone()));
    }
    if let Some(top_pane) = top_pane {
        let visible = third.is_some() && title_size != 0;
        let _ = top_pane.set_value(
            PropertyIndex(PROP_UIELEMENT_VISIBILITY),
            Value::Enum(if visible { VISIBLE } else { COLLAPSED }),
        );
    }
}

/// `SetPaneTitleFrameworkElementParent` (:1955-1972): a parent that must not hold the title
/// gives it up now; one that must and does not yet is returned, to receive it afterwards.
fn set_pane_title_framework_element_parent(
    parent: Option<Strong<DependencyObject>>,
    title: &Strong<DependencyObject>,
    should_not_contain: bool,
) -> Option<Strong<DependencyObject>> {
    let parent = parent?;
    let contains = matches!(
        parent.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)),
        Value::Object(content) if content.ptr_eq(title)
    );
    if contains == should_not_contain {
        if should_not_contain {
            let _ = ContentControl::set_content(&parent, Value::Null);
        } else {
            return Some(parent);
        }
    }
    None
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
            update_pane_title_framework_element_parents(&nav);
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
        PROP_NAVIGATIONVIEW_MENUITEMS => {
            invalidate_top_nav_primary_layout(&nav);
            update_items_visual_state(&nav);
        }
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
            update_pane_title_framework_element_parents(&nav);
            hide_top_overflow_menu(&nav);
            invalidate_top_nav_primary_layout(&nav);
            bind_items_sources(&nav);
            update_pane_visibility(&nav);
            update_pane_header_content(&nav);
            update_visual_state(&nav);
            update_pane_buttons_widths(&nav);
            update_items_visual_state(&nav);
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
        PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE => {
            update_visual_state(&nav);
            // The button has another width.
            invalid_width_cache(&nav);
        }
        PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX => update_visual_state(&nav),
        PROP_NAVIGATIONVIEW_SELECTIONFOLLOWSFOCUS => {
            update_single_selection_follows_focus_template_setting(&nav);
        }
        PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE => {
            update_pane_title_framework_element_parents(&nav);
            update_back_and_close_buttons_visibility(&nav);
            update_pane_toggle_button_visibility(&nav);
            update_title_bar_padding(&nav);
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
        PROP_NAVIGATIONVIEW_OPENPANELENGTH => apply_open_pane_length(&nav, actual_width(&nav)),
        PROP_NAVIGATIONVIEW_PANEHEADER
        | PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT
        | PROP_NAVIGATIONVIEW_PANEFOOTER => update_pane_header_content(&nav),
        PROP_NAVIGATIONVIEW_ISTITLEBARAUTOPADDINGENABLED => update_title_bar_padding(&nav),
        PROP_FRAMEWORKELEMENT_ACTUALWIDTH => {
            // `OnSizeChanged` (:1385-1393): the pane length, adaptive layout and buttons follow
            // the new width; the measure pass splits the items of the top pane.
            apply_open_pane_length(&nav, actual_width(&nav));
            update_adaptive_layout(&nav, actual_width(&nav), false);
            update_title_bar_padding(&nav);
            update_back_and_close_buttons_visibility(&nav);
        }
        _ => {}
    }
    // A part of the top pane may have another width now. The layout does not report that when the
    // pane, or the content below it, already takes the whole width.
    if matches!(
        change.property.0,
        PROP_NAVIGATIONVIEW_SELECTEDITEM
            | PROP_NAVIGATIONVIEW_ISBACKBUTTONVISIBLE
            | PROP_NAVIGATIONVIEW_ISPANETOGGLEBUTTONVISIBLE
            | PROP_NAVIGATIONVIEW_OVERFLOWLABELMODE
            | PROP_NAVIGATIONVIEW_AUTOSUGGESTBOX
            | PROP_NAVIGATIONVIEW_PANETITLE
            | PROP_NAVIGATIONVIEW_PANEHEADER
            | PROP_NAVIGATIONVIEW_PANECUSTOMCONTENT
            | PROP_NAVIGATIONVIEW_PANEFOOTER
    ) {
        invalidate_top_nav_primary_layout(&nav);
    }
}

/// Configures each realized menu/footer container: the owning NavigationView, its position,
/// depth, compact pane length and visual state.
fn update_items_visual_state(nav: &Strong<DependencyObject>) {
    let closed = is_closed_compact(nav);
    let compact_length = f64_property(nav, PROP_NAVIGATIONVIEW_COMPACTPANELENGTH);
    let top = is_top_navigation_view(nav);
    let part_host = |pick: fn(&Parts) -> &Option<Weak<DependencyObject>>| -> Option<Strong<DependencyObject>> {
        with_data(nav, |data| pick(&data.parts).as_ref().and_then(Weak::upgrade)).flatten()
    };
    let left_menu_host = part_host(|parts| &parts.menu_items_host);
    let top_menu_host = part_host(|parts| &parts.top_nav_menu_items_host);
    let left_footer_host = part_host(|parts| &parts.footer_menu_items_host);
    let top_footer_host = part_host(|parts| &parts.top_footer_menu_items_host);
    let overflow_host = part_host(|parts| &parts.top_nav_menu_items_overflow_host);
    let footer_source = with_data(nav, |data| data.footer_source.clone()).flatten();
    let (menu_collection, menu_host, menu_position) = if top {
        (
            with_data(nav, |data| data.top_primary.clone()).flatten(),
            top_menu_host.or(left_menu_host),
            POSITION_TOP_PRIMARY,
        )
    } else {
        (menu_items(nav), left_menu_host, POSITION_LEFT_NAV)
    };
    let (footer_host, footer_position) = if top {
        (top_footer_host.or(left_footer_host), POSITION_TOP_FOOTER)
    } else {
        (left_footer_host, POSITION_LEFT_FOOTER)
    };
    type ItemGroup = (Option<Strong<DependencyObject>>, Option<Strong<DependencyObject>>, i64);
    let mut groups: Vec<ItemGroup> = vec![
        (menu_collection, menu_host, menu_position),
        (footer_source, footer_host, footer_position),
    ];
    if top {
        groups.push((
            with_data(nav, |data| data.top_overflow.clone()).flatten(),
            overflow_host,
            POSITION_TOP_OVERFLOW,
        ));
    }
    for (collection, host, position) in groups {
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
        let settings_position = if top { POSITION_TOP_FOOTER } else { POSITION_LEFT_FOOTER };
        configure_container(nav, &settings, settings_position, closed, compact_length);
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

/// `OnRepeaterElementPrepared` (:1185-1266) for the root repeaters. It runs inside their layout and
/// raises no event of the NavigationView.
extern "C" fn on_repeater_element_prepared(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    let Some(container) = args
        .payload::<Strong<DependencyObject>>()
        .and_then(|args| ItemsRepeaterElementPreparedEventArgs::element(args))
        .filter(|element| is_item_base(&Value::Object(element.clone())))
    else {
        return;
    };
    let is_part = |pick| part(&nav, pick).is_some_and(|part| std::ptr::eq(&*part, sender));
    let position = if is_part(|p| p.top_nav_menu_items_host.clone()) {
        POSITION_TOP_PRIMARY
    } else if is_part(|p| p.top_footer_menu_items_host.clone()) {
        POSITION_TOP_FOOTER
    } else if is_part(|p| p.footer_menu_items_host.clone()) {
        POSITION_LEFT_FOOTER
    } else {
        POSITION_LEFT_NAV
    };
    let compact_length = f64_property(&nav, PROP_NAVIGATIONVIEW_COMPACTPANELENGTH);
    configure_container(&nav, &container, position, is_closed_compact(&nav), compact_length);

    let selected = selected_item(&nav);
    if selected != Value::Null && data_from_container(&container) == Some(selected) {
        set_is_selected(&nav, &container, true);
        // Its template, with the selection indicator, comes with the measure.
        wait_for_layout_updated(&nav);
    }
}

/// Calls `on_layout_updated` once, at the end of the layout.
fn wait_for_layout_updated(nav: &Strong<DependencyObject>) {
    let link = with_data(nav, |data| data.link).unwrap_or(0);
    if with_data(nav, |data| data.layout_updated.is_none()).unwrap_or(false) {
        let token = add_handler_record(nav, FrameworkElement::LAYOUT_UPDATED, on_layout_updated, link_ctx(link), None, false);
        with_data_mut(nav, |data| data.layout_updated = Some(token));
    }
}

/// `OnSelectedItemLayoutUpdated` (:5678-5699).
extern "C" fn on_layout_updated(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    if let Some(token) = with_data_mut(&nav, |data| data.layout_updated.take()).flatten() {
        UIElement::remove_handler(&nav, token);
    }
    complete_pending_selection_change(&nav);
    let made = with_data_mut(&nav, |data| data.bring_into_view.take()).flatten().and_then(|weak| weak.upgrade());
    if let Some(item) = made
        && UIElement::focus_state(&item) != FocusState::Unfocused
    {
        UIElement::start_bring_into_view_from_focus(&item, false);
    }
}

/// `CompletePendingSelectionChange` (:2429-2449): shows the indicator and raises the
/// `SelectionChanged` that waits for a container.
fn complete_pending_selection_change(nav: &Strong<DependencyObject>) {
    animate_selection_changed(nav, selected_container(nav).as_ref());
    if let Some(item) = with_data_mut(nav, |data| data.pending_selection_changed.take()).flatten() {
        let container = container_from_data(nav, &item);
        raise_selection_changed(nav, &item, container.as_ref(), is_settings_item_value(nav, &item));
    }
}

/// The work item of `ChangeSelection` (:2411-2424). The hosts run it before the layout of the
/// frame, which may make the container: then the event waits for the end of that layout.
extern "C" fn on_pending_selection_change(ctx: *mut c_void) {
    let Some(nav) = nav_for_ctx(ctx) else { return };
    if with_data(&nav, |data| data.pending_selection_changed.is_none()).unwrap_or(true) {
        return;
    }
    let mut root = nav.clone();
    while let Some(parent) = root.parent() {
        root = parent;
    }
    if crate::content_root::root_state_for_element(&nav).is_some() && UIElement::requires_layout(&root) {
        wait_for_layout_updated(&nav);
    } else {
        complete_pending_selection_change(&nav);
    }
}

fn selected_item(nav: &DependencyObject) -> Value {
    nav.get_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM))
}

fn is_item_base(value: &Value) -> bool {
    matches!(value, Value::Object(object)
        if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMBASE), object.type_index()))
}

fn is_navigation_view_item(container: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), container.type_index())
}

/// `GetContainerForData` (:4985-5031): a `NavigationViewItemBase` is its own container; else the
/// container in the menu, then in the footer, then among their children. Only the repeaters of the
/// present mode have items.
fn container_from_data(nav: &DependencyObject, data: &Value) -> Option<Strong<DependencyObject>> {
    match data {
        Value::Null => return None,
        Value::Object(object) if is_item_base(data) => return Some(object.clone()),
        _ => {}
    }
    let roots = root_items_repeaters(nav);
    roots
        .iter()
        .find_map(|root| container_in_repeater(root, data))
        .or_else(|| roots.iter().find_map(|root| search_entire_tree_for_container(root, data)))
}

fn container_in_repeater(repeater: &Strong<DependencyObject>, data: &Value) -> Option<Strong<DependencyObject>> {
    let view = ItemsRepeater::items_source_view(repeater)?;
    ItemsRepeater::try_get_element(repeater, ItemsSourceView::index_of(&view, data))
}

/// `SearchEntireTreeForContainer` (:5033-5061), below the realized items of `repeater`.
fn search_entire_tree_for_container(
    repeater: &Strong<DependencyObject>,
    data: &Value,
) -> Option<Strong<DependencyObject>> {
    children_of(repeater).iter().filter_map(|item| NavigationViewItem::repeater(item)).find_map(|children| {
        container_in_repeater(&children, data).or_else(|| search_entire_tree_for_container(&children, data))
    })
}

fn children_of(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let count = crate::VisualTreeHelper::get_children_count(element) as i32;
    (0..count).filter_map(|index| crate::VisualTreeHelper::get_child(element, index)).collect()
}

/// `MenuItemFromContainer` (:3166-3180): the item that a repeater shows with `container`.
fn menu_item_from_container(container: &DependencyObject) -> Option<Value> {
    let repeater = crate::VisualTreeHelper::get_parent(container)
        .filter(|parent| is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), parent.type_index()))?;
    let index = ItemsRepeater::get_element_index(&repeater, container);
    let view = ItemsRepeater::items_source_view(&repeater).filter(|_| index >= 0)?;
    Some(ItemsSourceView::get_at(&view, index))
}

/// The item of `container`. An element that no repeater holds, in the overflow menu or before the
/// load, is its own item; a container that the items factory made has none then.
fn data_from_container(container: &Strong<DependencyObject>) -> Option<Value> {
    menu_item_from_container(container)
        .or_else(|| (!NavigationViewItem::created_by_items_factory(container)).then(|| Value::Object(container.clone())))
}

/// The realized containers of `item`: equal values have one each.
fn containers_from_data(nav: &DependencyObject, item: &Value) -> Vec<Strong<DependencyObject>> {
    let first = container_from_data(nav, item);
    if is_item_base(item) || first.is_none() {
        return first.into_iter().collect();
    }
    let mut containers: Vec<_> = root_items_repeaters(nav)
        .iter()
        .flat_map(|root| children_of(root))
        .filter(|container| menu_item_from_container(container).as_ref() == Some(item))
        .collect();
    if containers.is_empty() {
        containers.extend(first);
    }
    containers
}

/// `GetSelectedContainer` (:5405-5419). Of the containers of equal values it is the selected one.
pub(crate) fn selected_container(nav: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut containers = containers_from_data(nav, &selected_item(nav));
    containers.retain(|container| is_navigation_view_item(container));
    let index = containers.iter().position(|container| NavigationViewItemBase::is_selected(container));
    containers.into_iter().nth(index.unwrap_or(0))
}

/// `IsSelectionSuppressed` (:2256-2267).
fn is_selection_suppressed(container: Option<&Strong<DependencyObject>>) -> bool {
    container.is_some_and(|container| {
        is_navigation_view_item(container) && !NavigationViewItem::selects_on_invoked(container)
    })
}

/// Writes `IsSelected` without a change of `SelectedItem`.
fn set_is_selected(nav: &DependencyObject, container: &DependencyObject, selected: bool) {
    let before = with_data_mut(nav, |data| std::mem::replace(&mut data.updating_selection, true)).unwrap_or(false);
    NavigationViewItemBase::set_is_selected(container, selected);
    with_data_mut(nav, |data| data.updating_selection = before);
}

/// `UndoSelectionAndRevertSelectionTo` (:3418-3440). The write of `SelectedItem` selects the old
/// container again.
fn undo_selection_and_revert_selection_to(nav: &Strong<DependencyObject>, old: &Value, new: Option<&Strong<DependencyObject>>) {
    let selected = if is_selection_suppressed(container_from_data(nav, old).as_ref()) {
        animate_selection_changed(nav, None);
        Value::Null
    } else {
        old.clone()
    };
    if let Some(container) = new {
        set_is_selected(nav, container, false);
    }
    let _ = nav.set_value(PropertyIndex(PROP_NAVIGATIONVIEW_SELECTEDITEM), selected);
}

/// `OnSelectedItemPropertyChanged` -> `ChangeSelection` (:2318-2425).
fn change_selection(nav: &Strong<DependencyObject>, old: &Value, new: &Value) {
    let selecting = with_data_mut(nav, |data| data.selecting_container.take()).flatten();
    // App code runs in the events, and may change the items.
    let new_container = || {
        let selecting = selecting.clone().filter(|container| data_from_container(container).as_ref() == Some(new));
        selecting.or_else(|| container_from_data(nav, new))
    };
    let is_settings = is_settings_item_value(nav, new);
    let raise_invoked = with_data_mut(nav, |data| {
        std::mem::take(&mut data.should_raise_item_invoked_after_selection)
    });
    if is_selection_suppressed(new_container().as_ref()) {
        // When the app selects such an item, or a click in the overflow menu, where the item has no
        // container that tells.
        undo_selection_and_revert_selection_to(nav, old, new_container().as_ref());
        raise_item_invoked(nav, new_container().as_ref(), new, is_settings);
        return;
    }
    if raise_invoked == Some(true) {
        raise_item_invoked(nav, new_container().as_ref(), new, is_settings);
    }

    // `UnselectPrevItem` (:3403-3416), also when ItemInvoked selected a third item.
    let selected = selected_item(nav);
    if *old != selected {
        for container in containers_from_data(nav, old) {
            set_is_selected(nav, &container, false);
        }
    }
    // "Selection was modified inside ItemInvoked, skip everything here!"
    if selected != *new {
        return;
    }
    let container = new_container();
    if let Some(container) = &container {
        set_is_selected(nav, container, true);
    }
    animate_selection_changed(nav, container.as_ref());
    if let Some(container) = container.filter(|container| is_navigation_view_item(container)) {
        raise_selection_changed(nav, new, Some(&container), is_settings);
        close_pane_if_necessary_after_item_is_clicked(nav, &container);
        return;
    }
    // "Otherwise, we'll wait until a container gets realized for this item and raise it then."
    with_data_mut(nav, |data| data.pending_selection_changed = Some(new.clone()));
    let link = with_data(nav, |data| data.link).unwrap_or(0);
    let queued = uno_dispatch::DispatcherQueue::get_for_current_thread().is_some_and(|queue| {
        queue.try_enqueue(uno_dispatch::DispatcherQueuePriority::Low, on_pending_selection_change, link_ctx(link))
    });
    if !queued {
        complete_pending_selection_change(nav);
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
        && !with_data(nav, |data| data.ignore_next_selection_change).unwrap_or(false)
    {
        close_pane(nav);
    }
}

/// `OnNavigationViewItemClicked` (:2686-2690) for the item of `container`.
pub(crate) fn on_item_clicked(nav: &Strong<DependencyObject>, container: &Strong<DependencyObject>) {
    if !is_enabled(nav) {
        return;
    }
    // T-08-18: only a container in one of the root repeaters, an element of MenuItems or
    // FooterMenuItems, or the settings sentinel is invoked.
    let element = Value::Object(container.clone());
    if !is_settings_item(nav, container)
        && parent_root_items_repeater(nav, container).is_none()
        && !collection_contains(menu_items(nav), &element)
        && !collection_contains(footer_menu_items(nav), &element)
    {
        return;
    }
    if let Some(item) = data_from_container(container) {
        on_item_invoked(nav, &item, Some(container));
    }
}

/// `OnNavigationViewItemInvoked` (:1021-1052). An entry of the overflow menu made from data has no
/// `container` yet.
fn on_item_invoked(nav: &Strong<DependencyObject>, item: &Value, container: Option<&Strong<DependencyObject>>) {
    with_data_mut(nav, |data| data.should_raise_item_invoked_after_selection = true);
    if container.is_none_or(|container| NavigationViewItem::selects_on_invoked(container)) {
        select_item(nav, item, container, true);
    }
    // The selection did not change (already selected, or SelectsOnInvoked is false): raise
    // ItemInvoked here (`OnNavigationViewItemInvoked`, :1040-1043).
    let still_pending = with_data_mut(nav, |data| {
        std::mem::take(&mut data.should_raise_item_invoked_after_selection)
    });
    if still_pending == Some(true) {
        let is_settings = container.is_some_and(|container| is_settings_item(nav, container));
        raise_item_invoked(nav, container, item, is_settings);
    }
    let Some(container) = container else { return };
    if NavigationViewItem::has_children(container) {
        let expanded = NavigationViewItem::is_expanded(container);
        let _ = NavigationViewItem::set_is_expanded(container, !expanded);
    }
    close_pane_if_necessary_after_item_is_clicked(nav, container);
}

/// `OnNavigationViewItemIsSelectedPropertyChanged` (:931-960): an app/selection write to the
/// `IsSelected` of a container follows `SelectedItem`.
pub(crate) fn on_item_is_selected_changed(container: &Strong<DependencyObject>) {
    let Some(nav) = NavigationViewItemBase::navigation_view(container)
        .or_else(|| crate::navigation::find_navigation_view(container))
    else {
        return;
    };
    if with_data(&nav, |data| data.updating_selection).unwrap_or(false) {
        return;
    }
    let Some(item) = data_from_container(container) else { return };
    let is_selected_item = selected_item(&nav) == item;
    if NavigationViewItemBase::is_selected(container) {
        if !is_selected_item {
            select_item(&nav, &item, Some(container), false);
        }
    } else if is_selected_item {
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

    /// `ContainerFromMenuItem` (:3182-3190): the container that shows `item`, when it is realized.
    pub fn container_from_menu_item(nav: &DependencyObject, item: &Value) -> Option<Strong<DependencyObject>> {
        container_from_data(nav, item)
    }

    /// `MenuItemFromContainer` (:3166-3180): the item that `container` shows, null for none.
    pub fn menu_item_from_container(_nav: &DependencyObject, container: &DependencyObject) -> Value {
        menu_item_from_container(container).unwrap_or(Value::Null)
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

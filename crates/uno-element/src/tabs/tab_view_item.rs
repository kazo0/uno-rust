//! `Microsoft.UI.Xaml.Controls.TabViewItem`: one tab of a `TabView` (CTRL-03).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/TabView/TabViewItem.cpp
//!   winui@14364e6c src/controls/dev/TabView/TabViewItem.h
//!   winui@14364e6c src/controls/dev/Generated/TabViewItem.properties.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TabView/TabViewItem.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TabView/TabViewItem.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.TabViewItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TabView.cs
//!
//! `TabViewItem` is a `ListViewItem` in WinUI; the `ListViewItem`/`SelectorItem` vtables arrive
//! with 08-07, so this wave chains to `ContentControl` (the nearest implemented base in the
//! model's chain `ListViewItem -> SelectorItem -> ContentControl`) and keeps the item's own
//! `IsSelected` state in the model's `SelectorItem.IsSelected` property.
//!
//! Ported from `TabViewItem.cpp`:
//! - `OnApplyTemplate` (:31-97) resolves `ContentPresenter` (the header presenter),
//!   `CloseButton`, `SelectedBackgroundPath` and `TabDragVisualContainer`, hooks the close
//!   button's `Click` to `RequestClose`, and syncs header, icon, close-button, foreground and
//!   width-mode visual states.
//! - `UpdateCloseButton` (:248-279): `IsClosable == false` -> `CloseButtonCollapsed`;
//!   `CloseButtonOverlayMode.OnPointerOver` shows the button only when selected or under the
//!   pointer; the default `Auto`/`Always` show it.
//! - `UpdateWidthModeVisualState` (:281-292): an unselected item in `TabWidthMode.Compact`
//!   goes to `Compact`, otherwise `StandardWidth`.
//! - `UpdateForeground` (:174-185), `UpdateDragDropVisualState` (:294-303),
//!   `OnHeaderChanged` (:333-382), `OnIconSourceChanged` (:607-620), `UpdateTabGeometry`
//!   (:100-122, built through `PathGeometry::parse` with the 4px corner arcs).
//! - `OnIsSelectedPropertyChanged` (:155-172) raises the SelectionItem automation event, sets
//!   `Canvas.ZIndex` to 20 when selected and updates the width/close/foreground states.
//! - Pointer input (:384-579): Entered/Exited track `m_isPointerOver`, Pressed selects and
//!   focuses the item (left button; Ctrl+click still selects), Released clears the pressed
//!   state. The drag/reorder gesture itself lives in `TabViewListView` (see its module header).
//! - `OnCreateAutomationPeer` (:203-206) returns `TabViewItemAutomationPeer`.
//!
//! Not ported here: the tooltip on the header (WinUI's `OnHeaderChanged` tooltip), middle-button
//! close (:423-470), `StartBringTabIntoView` (BringIntoView parity arrives with the scroll work).

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_FRAMEWORKELEMENT_SIZECHANGED, EVENT_TABVIEWITEM_CLOSEREQUESTED, EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERENTERED,
    EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, PROP_CANVAS_ZINDEX, PROP_CONTENTPRESENTER_CONTENT,
    PROP_CONTENTPRESENTER_CONTENTTEMPLATE, PROP_CONTROL_FOREGROUND, PROP_CONTROL_ISENABLED,
    PROP_SELECTORITEM_ISSELECTED, PROP_TABVIEWITEM_HEADER, PROP_TABVIEWITEM_HEADERTEMPLATE,
    PROP_TABVIEWITEM_ICONSOURCE, PROP_TABVIEWITEM_ISCLOSABLE,
    PROP_TABVIEWITEM_TABVIEWTEMPLATESETTINGS, PROP_UIELEMENT_VISIBILITY, TYPE_ICONSOURCE,
    TYPE_TABVIEWITEM,
};
use uno_props::events::{HandlerToken, raise_direct_event};
use uno_props::{
    ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, RoutedEventArgs,
    Value,
};
use uno_props::events::EventIndex;

use crate::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use crate::content_control::{CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set};
use crate::control::{Control, ControlData, control_drain_class_data, create_control_with};
use crate::event_manager::{add_handler_record, remove_handler_record};

/// `AutomationEvents.SelectionItemPatternOnElementSelected` (AutomationEvents enum value 8).
const EVENT_SELECTION_ITEM_PATTERN_ON_ELEMENT_SELECTED: i64 = 8;
use crate::focus_events::FocusState;
use crate::icons::IconSource;
use crate::path_geometry::PathGeometry;
use crate::pointer::PointerRoutedEventArgs;
use crate::routed_event::RoutedEventHandlerFn;
use crate::tabs::tab_view::{self, TabViewTabCloseRequestedEventArgs};
use crate::tabs::tab_view_item_automation_peer;
use crate::tabs::tab_view_item_template_settings::TabViewItemTemplateSettings;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `TabViewWidthMode` values (`TabViewWidthMode` enum).
pub const WIDTH_MODE_EQUAL: i64 = 0;
/// `TabViewWidthMode.SizeToContent`.
pub const WIDTH_MODE_SIZE_TO_CONTENT: i64 = 1;
/// `TabViewWidthMode.Compact`.
pub const WIDTH_MODE_COMPACT: i64 = 2;

/// `TabViewCloseButtonOverlayMode` values.
pub const CLOSE_OVERLAY_AUTO: i64 = 0;
/// `TabViewCloseButtonOverlayMode.OnPointerOver`.
pub const CLOSE_OVERLAY_ON_POINTER_OVER: i64 = 1;
/// `TabViewCloseButtonOverlayMode.Always`.
pub const CLOSE_OVERLAY_ALWAYS: i64 = 2;

/// `c_overlayCornerRadiusKey` (TabViewItem.cpp:16).
const OVERLAY_CORNER_RADIUS_KEY: &str = "OverlayCornerRadius";

/// `ResourceAccessor::ResourceLookup(*this, c_overlayCornerRadiusKey)` (TabViewItem.cpp:102):
/// the `OverlayCornerRadius` resource's top-left and top-right radii (8px in the Fluent
/// resources), or zero corners when no theme defines it.
fn overlay_corner_radius(item: &DependencyObject) -> (f64, f64) {
    // `ElementTheme.Dark`.
    const ELEMENT_THEME_DARK: i64 = 2;
    let theme = if crate::framework_element::FrameworkElement::actual_theme(item) == ELEMENT_THEME_DARK {
        uno_props::Theme::Dark
    } else {
        uno_props::Theme::Light
    };
    match uno_styling::resource_resolver::lookup(
        item,
        &uno_styling::ResourceKey::string(OVERLAY_CORNER_RADIUS_KEY),
        theme,
        false,
    ) {
        Some(Value::Struct(uno_props::StructValue::CornerRadius(radius))) => (radius.top_left, radius.top_right),
        _ => (0.0, 0.0),
    }
}

pub(crate) static TAB_VIEW_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TABVIEWITEM),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_tab_view_item),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(tab_view_item_property_changed),
    default_value: Some(tab_view_item_default_value),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(tab_view_item_drain_class_data),
    on_apply_template: Some(tab_view_item_on_apply_template),
    on_create_automation_peer: Some(tab_view_item_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// Per-`TabViewItem` state in `ControlData::extra`.
#[derive(Default)]
pub(crate) struct TabViewItemData {
    /// `m_parentTabView` (weak: the TabView owns the item).
    pub(crate) parent_tab_view: Option<Weak<DependencyObject>>,
    /// `m_closeButton` and its `Click` handler token.
    pub(crate) close_button: Option<Weak<DependencyObject>>,
    pub(crate) close_button_token: Option<HandlerToken>,
    /// `m_headerContentPresenter`.
    pub(crate) header_presenter: Option<Weak<DependencyObject>>,
    /// `m_isPointerOver`.
    pub(crate) is_pointer_over: bool,
    /// Left button currently down on the item.
    pub(crate) is_pressed: bool,
    /// `m_isBeingDragged`.
    pub(crate) is_being_dragged: bool,
    /// `m_tabViewWidthMode`.
    pub(crate) width_mode: i64,
    /// `m_closeButtonOverlayMode`.
    pub(crate) close_button_overlay_mode: i64,
}

fn with_data<R>(item: &DependencyObject, f: impl FnOnce(&TabViewItemData) -> R) -> Option<R> {
    item.class_data::<ControlData, _>(|data| {
        data.extra
            .as_ref()
            .and_then(|extra| extra.downcast_ref::<TabViewItemData>())
            .map(f)
    })
    .flatten()
}

fn with_data_mut<R>(
    item: &DependencyObject,
    f: impl FnOnce(&mut TabViewItemData) -> R,
) -> Option<R> {
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra
            .as_mut()
            .and_then(|extra| extra.downcast_mut::<TabViewItemData>())
            .map(f)
    })
    .flatten()
}

fn create_tab_view_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_control_with(type_index, &TAB_VIEW_ITEM_VTABLE);
    let settings = TabViewItemTemplateSettings::create();
    let _ = item.set_value_internal(
        PropertyIndex(PROP_TABVIEWITEM_TABVIEWTEMPLATESETTINGS),
        Value::Object(settings),
    );
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(TabViewItemData::default()));
    });
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCANCELED, on_pointer_canceled as RoutedEventHandlerFn),
        // `SizeChanged({ this, &TabViewItem::OnSizeChanged })` (TabViewItem.cpp:36).
        (EVENT_FRAMEWORKELEMENT_SIZECHANGED, on_size_changed as RoutedEventHandlerFn),
    ] {
        add_handler_record(&item, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    item
}

fn tab_view_item_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    control_drain_class_data(object, out);
    let _ = object.class_data_mut::<ControlData, _>(|data| data.extra.take());
}

/// `IsClosable` defaults to true (`TabViewItem.idl` `[MUX_DEFAULT_VALUE("true")]`).
fn tab_view_item_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_TABVIEWITEM_ISCLOSABLE => Some(Value::Bool(true)),
        _ => None,
    }
}

fn tab_view_item_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(item) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_TABVIEWITEM_HEADER | PROP_TABVIEWITEM_HEADERTEMPLATE => update_header(&item),
        PROP_TABVIEWITEM_ICONSOURCE => update_icon_source(&item),
        PROP_TABVIEWITEM_ISCLOSABLE => update_close_button(&item),
        PROP_SELECTORITEM_ISSELECTED => on_is_selected_changed(&item, matches!(change.new_value, Value::Bool(true))),
        PROP_CONTROL_ISENABLED => {
            update_visual_state(&item);
            update_close_button(&item);
        }
        PROP_UIELEMENT_VISIBILITY => update_visual_state(&item),
        PROP_CONTROL_FOREGROUND => update_foreground(&item),
        _ => {}
    }
}

fn tab_view_item_on_apply_template(item: &Strong<DependencyObject>) {
    // Detach the previous template's close-button handler before resolving the new parts.
    let old = with_data_mut(item, |data| {
        (
            data.close_button_token.take(),
            data.close_button.as_ref().and_then(Weak::upgrade),
        )
    });
    if let Some((Some(token), Some(button))) = old {
        let _ = remove_handler_record(&button, token);
    }

    let header_presenter = Control::get_template_child(item, "ContentPresenter");
    let close_button = Control::get_template_child(item, "CloseButton");
    with_data_mut(item, |data| {
        data.header_presenter = header_presenter.as_ref().map(Strong::downgrade);
        data.close_button = close_button.as_ref().map(Strong::downgrade);
    });
    if let Some(button) = close_button {
        let token = UIElement::add_framework_handler(
            &button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            on_close_button_click,
            std::ptr::null_mut(),
            None,
            false,
        );
        with_data_mut(item, |data| data.close_button_token = Some(token));
    }
    update_header(item);
    update_icon_source(item);
    update_close_button(item);
    update_foreground(item);
    update_width_mode(item);
    update_visual_state(item);
    update_tab_geometry(item);
}

/// `OnHeaderChanged` (TabViewItem.cpp:333-382): push `Header`/`HeaderTemplate` to the header
/// `ContentPresenter`.
fn update_header(item: &DependencyObject) {
    let Some(presenter) = with_data(item, |data| data.header_presenter.as_ref().and_then(Weak::upgrade)).flatten() else {
        return;
    };
    let _ = presenter.set_value(
        PropertyIndex(PROP_CONTENTPRESENTER_CONTENT),
        item.get_value(PropertyIndex(PROP_TABVIEWITEM_HEADER)),
    );
    let _ = presenter.set_value(
        PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATE),
        item.get_value(PropertyIndex(PROP_TABVIEWITEM_HEADERTEMPLATE)),
    );
}

/// `OnIconSourceChanged` (TabViewItem.cpp:607-620).
fn update_icon_source(item: &Strong<DependencyObject>) {
    let Value::Object(settings) = item.get_value(PropertyIndex(PROP_TABVIEWITEM_TABVIEWTEMPLATESETTINGS)) else {
        return;
    };
    match item.get_value(PropertyIndex(PROP_TABVIEWITEM_ICONSOURCE)) {
        Value::Object(source) if is_assignable_from(TypeIndex(TYPE_ICONSOURCE), source.type_index()) => {
            let element = IconSource::create_icon_element(&source);
            let _ = TabViewItemTemplateSettings::set_icon_element(
                &settings,
                element.map_or(Value::Null, Value::Object),
            );
            VisualStateManager::go_to_state(item, "Icon", false);
        }
        _ => {
            let _ = TabViewItemTemplateSettings::set_icon_element(&settings, Value::Null);
            VisualStateManager::go_to_state(item, "NoIcon", false);
        }
    }
}

/// `UpdateTabGeometry` (TabViewItem.cpp:100-122): the selected-tab background path for the
/// item's actual size and the 4px overlay corner arcs.
fn update_tab_geometry(item: &DependencyObject) {
    let Value::Object(settings) = item.get_value(PropertyIndex(PROP_TABVIEWITEM_TABVIEWTEMPLATESETTINGS)) else {
        return;
    };
    let width = match item.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_ACTUALWIDTH)) {
        Value::F64(value) => value,
        _ => 0.0,
    };
    let height = match item.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_ACTUALHEIGHT)) {
        Value::F64(value) => value,
        _ => 0.0,
    };
    if width <= 0.0 || height <= 0.0 || !width.is_finite() || !height.is_finite() {
        return;
    }
    let (left, right) = overlay_corner_radius(item);
    // Assumes 4px curving-out corners, which are hardcoded in the markup.
    let arc = 4.0;
    let data = format!(
        "F1 M0,{height} a {arc},{arc} 0 0 0 {arc},-{arc} L {arc},{left} a {left},{left} 0 0 1 {left},-{left} l {mid},0 a {right},{right} 0 0 1 {right},{right} l 0,{down} a {arc},{arc} 0 0 0 {arc},{arc} Z",
        height = height,
        arc = arc,
        left = left,
        right = right,
        mid = width - (left + right),
        down = height - (arc + right),
    );
    if let Ok(geometry) = PathGeometry::parse(&data) {
        let _ = TabViewItemTemplateSettings::set_tab_geometry(&settings, Value::Object(geometry));
    }
}

/// `UpdateCloseButton` (TabViewItem.cpp:248-279).
pub(crate) fn update_close_button(item: &Strong<DependencyObject>) {
    let (closable, overlay, pointer_over) = with_data(item, |data| {
        (is_closable(item), data.close_button_overlay_mode, data.is_pointer_over)
    })
    .unwrap_or((true, CLOSE_OVERLAY_AUTO, false));
    let state = if !closable {
        "CloseButtonCollapsed"
    } else if overlay == CLOSE_OVERLAY_ON_POINTER_OVER {
        if is_selected(item) || pointer_over {
            "CloseButtonVisible"
        } else {
            "CloseButtonCollapsed"
        }
    } else {
        "CloseButtonVisible"
    };
    VisualStateManager::go_to_state(item, state, false);
}

/// `UpdateWidthModeVisualState` (TabViewItem.cpp:281-292).
pub(crate) fn update_width_mode(item: &Strong<DependencyObject>) {
    let compact = !is_selected(item)
        && with_data(item, |data| data.width_mode).unwrap_or(WIDTH_MODE_EQUAL) == WIDTH_MODE_COMPACT;
    VisualStateManager::go_to_state(
        item,
        if compact { "Compact" } else { "StandardWidth" },
        false,
    );
}

/// `UpdateForeground` (TabViewItem.cpp:174-185): only in rest state and unselected.
pub(crate) fn update_foreground(item: &Strong<DependencyObject>) {
    let pointer_over = with_data(item, |data| data.is_pointer_over).unwrap_or(false);
    if is_selected(item) || pointer_over {
        return;
    }
    let has_foreground =
        item.read_local_value(PropertyIndex(PROP_CONTROL_FOREGROUND)) != LocalValue::Unset;
    VisualStateManager::go_to_state(
        item,
        if has_foreground { "ForegroundSet" } else { "ForegroundNotSet" },
        false,
    );
}

/// `UpdateDragDropVisualState` (TabViewItem.cpp:294-303).
pub(crate) fn update_drag_drop_visual_state(item: &Strong<DependencyObject>, is_visible: bool) {
    VisualStateManager::go_to_state(
        item,
        if is_visible { "DragDropVisualVisible" } else { "DragDropVisualNotVisible" },
        false,
    );
}

/// The CommonStates walk (`ChangeVisualState`): Selected variants when selected, else
/// PointerOver/Pressed/Normal, then the DisabledStates group.
pub(crate) fn update_visual_state(item: &Strong<DependencyObject>) {
    let (pointer_over, pressed) =
        with_data(item, |data| (data.is_pointer_over, data.is_pressed)).unwrap_or((false, false));
    let selected = is_selected(item);
    let state = match (selected, pointer_over, pressed) {
        (true, _, true) => "PressedSelected",
        (true, true, false) => "PointerOverSelected",
        (true, false, false) => "Selected",
        (false, true, true) => "Pressed",
        (false, true, false) => "PointerOver",
        (false, false, _) => "Normal",
    };
    VisualStateManager::go_to_state(item, state, false);
    let enabled = !matches!(item.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false));
    VisualStateManager::go_to_state(item, if enabled { "Enabled" } else { "Disabled" }, false);
}

/// The per-item bottom-border state `TabView::UpdateTabBottomBorderLineVisualStates` drives
/// (`NormalBottomBorderLine`, `NoBottomBorderLine`, `LeftOfSelectedTab`, `RightOfSelectedTab`).
pub(crate) fn set_bottom_border_state(item: &Strong<DependencyObject>, state: &str) {
    VisualStateManager::go_to_state(item, state, false);
}

/// `OnIsSelectedPropertyChanged` (TabViewItem.cpp:155-172).
fn on_is_selected_changed(item: &Strong<DependencyObject>, selected: bool) {
    if AutomationPeer::listener_exists(EVENT_SELECTION_ITEM_PATTERN_ON_ELEMENT_SELECTED)
        && let Some(peer) = FrameworkElementAutomationPeer::from_element(item)
    {
        AutomationPeer::raise_automation_event(&peer, EVENT_SELECTION_ITEM_PATTERN_ON_ELEMENT_SELECTED);
    }
    let _ = item.set_value(
        PropertyIndex(PROP_CANVAS_ZINDEX),
        Value::I32(if selected { 20 } else { 0 }),
    );
    update_width_mode(item);
    update_close_button(item);
    update_foreground(item);
    update_visual_state(item);
    if selected
        && let Some(tab_view) = parent_tab_view(item).and_then(|tab_view| tab_view.upgrade())
    {
        tab_view::on_item_selected(&tab_view, item);
    }
}

/// `OnCloseButtonClick` (TabViewItem.cpp:323-327) -> `RequestClose` (:305-313).
extern "C" fn on_close_button_click(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(button) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(item) = uno_props::namescope::templated_parent(&button) else {
        return;
    };
    if let Some(tab_view) = parent_tab_view(&item).and_then(|tab_view| tab_view.upgrade()) {
        tab_view::request_close_tab(&tab_view, &item);
    }
}

/// `OnSizeChanged` (TabViewItem.cpp:132-138): the selected-tab background follows the item's
/// size. WinUI posts `UpdateTabGeometry` through its dispatcher helper; the port runs it in the
/// handler, after the new `ActualWidth`/`ActualHeight` are set, so the geometry is ready for the
/// same frame.
extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    update_tab_geometry(sender);
}

extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_data_mut(&item, |data| data.is_pointer_over = true);
    update_close_button(&item);
    update_visual_state(&item);
}

extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_data_mut(&item, |data| data.is_pointer_over = false);
    update_close_button(&item);
    update_foreground(&item);
    update_visual_state(&item);
}

extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>() else { return };
    if !pointer.current_point().properties.is_left_button_pressed {
        return;
    }
    if matches!(item.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false)) {
        return;
    }
    // Ctrl+click selects without handing the press to the list view's drag logic; plain
    // presses stay unhandled so the TabViewListView drag handlers see the same event.
    let ctrl = pointer.key_modifiers() & crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL != 0;
    with_data_mut(&item, |data| data.is_pressed = !ctrl);
    UIElement::focus(&item, FocusState::Pointer);
    if let Some(tab_view) = parent_tab_view(&item).and_then(|tab_view| tab_view.upgrade()) {
        tab_view::select_item_for_tab(&tab_view, &item);
    }
    update_visual_state(&item);
}

extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_data_mut(&item, |data| data.is_pressed = false);
    update_visual_state(&item);
}

/// A pointer that is taken away (a pan of the tab strip) gives no Released and no Exited. WinUI's
/// item ends its look in the base class (`ListViewBaseItem::OnPointerCaptureLost`,
/// ListViewBaseItem_Partial.cpp:1100).
extern "C" fn on_pointer_canceled(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    on_pointer_released(ctx, sender, args);
    on_pointer_exited(ctx, sender, args);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.TabViewItem`; instances are
/// `Strong<DependencyObject>`.
pub struct TabViewItem;

impl TabViewItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TAB_VIEW_ITEM_VTABLE
    }

    /// Creates a `TabViewItem` (`new TabViewItem()`).
    pub fn create() -> Strong<DependencyObject> {
        create_tab_view_item(TypeIndex(TYPE_TABVIEWITEM))
    }

    /// `Header`.
    pub fn header(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_TABVIEWITEM_HEADER))
    }

    /// Sets `Header`.
    pub fn set_header(item: &DependencyObject, value: Value) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_TABVIEWITEM_HEADER), value)
    }

    /// `HeaderTemplate`.
    pub fn header_template(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_TABVIEWITEM_HEADERTEMPLATE))
    }

    /// Sets `HeaderTemplate`.
    pub fn set_header_template(
        item: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        item.set_value(
            PropertyIndex(PROP_TABVIEWITEM_HEADERTEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// `IconSource`.
    pub fn icon_source(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_TABVIEWITEM_ICONSOURCE))
    }

    /// Sets `IconSource`.
    pub fn set_icon_source(
        item: &DependencyObject,
        source: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        item.set_value(
            PropertyIndex(PROP_TABVIEWITEM_ICONSOURCE),
            source.map_or(Value::Null, |source| Value::Object(source.clone())),
        )
    }

    /// `IsClosable`.
    pub fn is_closable(item: &DependencyObject) -> bool {
        is_closable(item)
    }

    /// Sets `IsClosable`.
    pub fn set_is_closable(item: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_TABVIEWITEM_ISCLOSABLE), Value::Bool(value))
    }

    /// `TabViewTemplateSettings`.
    pub fn tab_view_template_settings(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match item.get_value(PropertyIndex(PROP_TABVIEWITEM_TABVIEWTEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }

    /// `IsSelected` (the model's `SelectorItem.IsSelected` property).
    pub fn is_selected(item: &DependencyObject) -> bool {
        is_selected(item)
    }

    /// Sets `IsSelected`.
    pub fn set_is_selected(item: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED), Value::Bool(value))
    }

    /// `IsBeingDragged` (WinUI's internal `m_isBeingDragged`).
    pub fn is_being_dragged(item: &DependencyObject) -> bool {
        with_data(item, |data| data.is_being_dragged).unwrap_or(false)
    }

    /// `GetParentTabView` (TabViewItem.cpp:225-228): the owning `TabView`, while it lives.
    pub fn parent_tab_view(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        parent_tab_view(item).and_then(|tab_view| tab_view.upgrade())
    }

    /// `GetCloseButton` (TabViewItem.h:61): the template's `CloseButton`, while it lives.
    pub fn close_button(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(item, |data| data.close_button.as_ref().and_then(Weak::upgrade)).flatten()
    }

    /// `RaiseRequestClose` (TabViewItem.cpp:315-321): raises `CloseRequested` on the item.
    pub(crate) fn raise_close_requested(
        item: &Strong<DependencyObject>,
        args: &TabViewTabCloseRequestedEventArgs,
    ) {
        let mut routed = RoutedEventArgs::new();
        routed.set_original_source(Some(item.clone()));
        routed.set_payload(args.clone());
        raise_direct_event(item, EventIndex(EVENT_TABVIEWITEM_CLOSEREQUESTED), &mut routed);
    }

    /// `SetParentTabView` (TabViewItem.cpp:230-233).
    pub(crate) fn set_parent_tab_view(
        item: &DependencyObject,
        tab_view: Option<&Strong<DependencyObject>>,
    ) {
        with_data_mut(item, |data| {
            data.parent_tab_view = tab_view.map(Strong::downgrade);
        });
    }

    /// `OnTabViewWidthModeChanged` (TabViewItem.cpp:235-239).
    pub(crate) fn on_tab_view_width_mode_changed(item: &Strong<DependencyObject>, mode: i64) {
        with_data_mut(item, |data| data.width_mode = mode);
        update_width_mode(item);
    }

    /// `OnCloseButtonOverlayModeChanged` (TabViewItem.cpp:220-224).
    pub(crate) fn on_close_button_overlay_mode_changed(
        item: &Strong<DependencyObject>,
        mode: i64,
    ) {
        with_data_mut(item, |data| data.close_button_overlay_mode = mode);
        update_close_button(item);
    }

    /// `OnTabDragStarting` (TabViewItem.cpp:190-193).
    pub(crate) fn on_tab_drag_starting(item: &Strong<DependencyObject>) {
        with_data_mut(item, |data| data.is_being_dragged = true);
    }

    /// `OnTabDragCompleted` (TabViewItem.cpp:195-202).
    pub(crate) fn on_tab_drag_completed(item: &Strong<DependencyObject>) {
        with_data_mut(item, |data| data.is_being_dragged = false);
        update_drag_drop_visual_state(item, false);
        update_foreground(item);
    }

}

fn is_closable(item: &DependencyObject) -> bool {
    !matches!(item.get_value(PropertyIndex(PROP_TABVIEWITEM_ISCLOSABLE)), Value::Bool(false))
}

fn is_selected(item: &DependencyObject) -> bool {
    matches!(item.get_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED)), Value::Bool(true))
}

fn parent_tab_view(item: &DependencyObject) -> Option<Weak<DependencyObject>> {
    with_data(item, |data| data.parent_tab_view.clone()).flatten()
}

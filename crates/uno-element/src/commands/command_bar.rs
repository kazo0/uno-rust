//! `Microsoft.UI.Xaml.Controls.CommandBar`: primary commands in the bar, secondary commands in
//! an overflow popup behind the More button, and dynamic overflow of primary commands that do
//! not fit (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CommandBar_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/CommandBar/CommandBar.Partial.cs
//! Implements: Microsoft.UI.Xaml.Controls.CommandBar
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBar.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs
//!
//! **Collections.** `PrepareState` (:73-136) creates `PrimaryCommands` and `SecondaryCommands`
//! (WinUI's `CommandBarElementCollection`; here a `DependencyObjectCollection`, the model has no
//! such type) and the dynamic primary/secondary collections the template's `PrimaryItemsControl`
//! and `SecondaryItemsControl` (`CommandBarOverflowPresenter`) show as their `ItemsSource`
//! (`ConfigureItemsControls`, :605-659). `OnPrimaryCommandsChanged`/`OnSecondaryCommandsChanged`
//! (:1838-1929) reset the dynamic collections and push `IsCompact`, `UseOverflowStyle` and the
//! default label position to the elements.
//!
//! **Open/close.** The AppBar virtuals: `OnOpeningImpl` (:1247-1396) expands the primary
//! commands (`SetCompactMode(false)`), opens `OverflowPopup`, gives the overflow items the input
//! mode of the device that opened the bar (`UpdateInputDeviceTypeUsedToOpen`, :1536-1549) and
//! focuses the first of them when the More button opened the bar; `OnClosingImpl` (:1398-1431) runs the base;
//! `OnClosedImpl` (:1433-1453) compacts the commands and closes the popup. `OnUnloaded`
//! (:1816-1836) closes the popup and compacts a closed bar. A command in the bar closes it
//! (`OnCommandExecutionStatic`, :2074-2086). An outside press or Escape/GamepadB in the overflow
//! closes a non-sticky bar and returns overflow focus to More. Up/Down move focus through the items
//! (`OnOverflowContentKeyDown`, :2002-2072, `ShiftFocusVerticallyInOverflow`, :817-870).
//!
//! **Dynamic overflow.** `MeasureOverrideForDynamicOverflow` (:459-571): when the content is
//! wider than the available width, primary commands move into the overflow by
//! `DynamicOverflowOrder` set, then from the end (`FindMovablePrimaryCommands*`, :2841-3047),
//! with a separator between moved and secondary commands (`MoveTransitionPrimaryCommandsIntoOverflow`,
//! :3137-3184, `InsertTransitionPrimaryCommandIntoOverflow`, :3186-3247); when the bar grows
//! back by more than the narrowest moved command, they are restored (`ResetDynamicCommands`,
//! :3249-3310). `DynamicOverflowItemsChanging` is raised before each move
//! (`FireDynamicOverflowItemsChangingEvent`, :3338-3389). The separator trimming of moved
//! separators (`TrimPrimaryCommandSeparatorInOverflow`, `FindMovableSeparators*`, :3707-3948)
//! and `GetRestorablePrimaryCommandsMinimumCount` (:3950-4004) are ported.
//!
//! **States and template settings.** `ChangeVisualState` (:573-603: `BothCommands`/
//! `PrimaryCommandsOnly`/`SecondaryCommandsOnly`, `DynamicOverflowEnabled`/`Disabled`) and
//! `UpdateTemplateSettings` (:2181-2435: the size limits, the clip and the translations of the
//! overflow menu, its horizontal offset (`CalculateOverflowContentHorizontalOffset`, :2626-2688),
//! `EffectiveOverflowButtonVisibility`, which the template binds the More button's `Visibility`
//! to, and each overflow button's accelerator-text column width).
//!
//! **Peer.** WinUI has no `CommandBarAutomationPeer`; CommandBar reports the inherited
//! `AppBarAutomationPeer` (`app_bar_automation_peer.rs`).
//!
//! Not ported (see `tracking/deviations/08-13-command-bar.md`): the cascading sub-menu closing
//! (`CloseSubMenus`, `IMenu`), access keys on the More button, the Tab/arrow focus wrapping
//! between the bar and its overflow (`ProcessTabStopOverride`, `HandleTabKeyPressedInOverflow`,
//! `OnLeftRightKeyDown`), the measurements for a windowed popup (monitor bounds), focus
//! store/restore across dynamic-overflow moves, the drop-shadow/elevation effects and
//! `PositionInSet`/`SizeOfSet`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_COMMANDBAR_DYNAMICOVERFLOWITEMSCHANGING, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTERPRESSED,
    PROP_APPBAR_CLOSEDDISPLAYMODE,
    PROP_COMMANDBAR_COMMANDBARTEMPLATESETTINGS, PROP_COMMANDBAR_DEFAULTLABELPOSITION,
    PROP_COMMANDBAR_ISDYNAMICOVERFLOWENABLED, PROP_COMMANDBAR_OVERFLOWBUTTONVISIBILITY,
    PROP_COMMANDBAR_PRIMARYCOMMANDS, PROP_COMMANDBAR_SECONDARYCOMMANDS, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_UIELEMENT_VISIBILITY, TYPE_COMMANDBAR,
};
use uno_props::events::{self, EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
use uno_props::{ClassVTable, CollectionChange, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Theme, Value};
use uno_styling::ResourceKey;
use uno_types::{Rect, RectF, SizeF};

use super::app_bar::{
    self, APP_BAR_VTABLE, AppBarOverrides, app_bar_arrange, app_bar_drain_class_data, app_bar_measure,
    app_bar_on_apply_template, create_app_bar_with, is_open, put_is_open, with_sub_data,
};
use super::app_bar_button_helpers::{self as helpers, DEFAULT_LABEL_POSITION_BOTTOM, DEFAULT_LABEL_POSITION_RIGHT};
use super::app_bar_separator::AppBarSeparator;
use super::app_bar_template_settings::{AppBarTemplateSettings, CommandBarTemplateSettings};
use super::command_bar_overflow_presenter;
use super::{ElementKind, element_kind};
use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::control::Control;
use crate::dependency_object_collection::DependencyObjectCollection;
use crate::dropdowns::combo_box;
use crate::focus_events::{FocusInputDeviceKind, FocusNavigationDirection, FocusState};
use crate::focus_manager::FocusManager;
use crate::framework_element::FrameworkElement;
use crate::items_control::ItemsControl;
use crate::keyboard::KeyRoutedEventArgs;
use crate::popup::Popup;
use crate::ui_element::{UIElement, is_collapsed};
use crate::visual_state_manager::VisualStateManager;

/// `CommandBarOverflowButtonVisibility` values.
pub const OVERFLOW_BUTTON_VISIBILITY_AUTO: i64 = 0;
pub const OVERFLOW_BUTTON_VISIBILITY_VISIBLE: i64 = 1;
pub const OVERFLOW_BUTTON_VISIBILITY_COLLAPSED: i64 = 2;
/// `CommandBarDynamicOverflowAction` values.
pub const DYNAMIC_OVERFLOW_ACTION_ADDING_TO_OVERFLOW: i64 = 0;
pub const DYNAMIC_OVERFLOW_ACTION_REMOVING_FROM_OVERFLOW: i64 = 1;

const VK_TAB: u32 = 9;
const VK_ESCAPE: u32 = 27;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;
const VK_GAMEPAD_B: u32 = 196;
const VK_GAMEPAD_DPAD_UP: u32 = 203;
const VK_GAMEPAD_DPAD_DOWN: u32 = 204;
const VK_GAMEPAD_DPAD_LEFT: u32 = 205;
const VK_GAMEPAD_DPAD_RIGHT: u32 = 206;
const VK_GAMEPAD_LEFT_THUMBSTICK_UP: u32 = 211;
const VK_GAMEPAD_LEFT_THUMBSTICK_DOWN: u32 = 212;
const VK_GAMEPAD_LEFT_THUMBSTICK_RIGHT: u32 = 213;
const VK_GAMEPAD_LEFT_THUMBSTICK_LEFT: u32 = 214;
const ELEMENT_THEME_DARK: i64 = 2;

static COMMAND_BAR_APP_BAR_OVERRIDES: AppBarOverrides = AppBarOverrides {
    on_opening: Some(on_opening),
    on_closing: Some(on_closing),
    on_closed: Some(on_closed),
    change_visual_state: Some(change_visual_state),
    update_template_settings: Some(update_template_settings),
    get_should_open_up: Some(get_should_open_up),
    has_right_label_dynamic_primary_command: Some(has_right_label_dynamic_primary_command),
    has_non_labeled_dynamic_primary_command: Some(has_non_labeled_dynamic_primary_command),
    on_unloaded: Some(on_unloaded),
};

pub(crate) static COMMAND_BAR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMMANDBAR),
    base: Some(&APP_BAR_VTABLE),
    create: Some(create_command_bar),
    default_value: Some(command_bar_default_value),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(command_bar_property_changed),
    for_each_child: Some(content_control_for_each_child),
    measure_override: Some(command_bar_measure),
    arrange_override: Some(command_bar_arrange),
    drain_class_data: Some(app_bar_drain_class_data),
    on_apply_template: Some(command_bar_on_apply_template),
    overrides: Some(&COMMAND_BAR_APP_BAR_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// The `CommandBar_Partial.h` members, in the AppBar subclass slot.
struct CommandBarData {
    primary_commands: Strong<DependencyObject>,
    secondary_commands: Strong<DependencyObject>,
    dynamic_primary_commands: Strong<DependencyObject>,
    dynamic_secondary_commands: Strong<DependencyObject>,
    /// `m_tpPrimaryCommandsInPreviousTransition`.
    primary_commands_in_previous_transition: Vec<Strong<DependencyObject>>,
    /// `m_tpPrimaryCommandsInTransition`.
    primary_commands_in_transition: Vec<Strong<DependencyObject>>,
    /// `m_tpAppBarSeparatorInOverflow`.
    separator_in_overflow: Strong<DependencyObject>,
    /// `m_SecondaryCommandStartIndex`.
    secondary_command_start_index: u32,
    /// `m_hasAppBarSeparatorInOverflow`.
    has_separator_in_overflow: bool,
    /// `m_isDynamicOverflowEnabled`.
    is_dynamic_overflow_enabled: bool,
    /// `m_restorablePrimaryCommandMinWidth`.
    restorable_primary_command_min_width: f64,
    /// `m_lastAvailableWidth`.
    last_available_width: f32,
    /// `m_hasAlreadyFiredOverflowChangingEvent`.
    has_already_fired_overflow_changing_event: bool,
    /// `m_inputDeviceTypeUsedToOpen`.
    input_device_type_used_to_open: i64,
    overflow_content_min_width: f64,
    overflow_content_touch_min_width: f64,
    overflow_content_max_width: f64,
    primary_items_control: Option<Weak<DependencyObject>>,
    secondary_items_control: Option<Weak<DependencyObject>>,
    overflow_popup: Option<Weak<DependencyObject>>,
    dismiss_host: Option<Weak<DependencyObject>>,
    overflow_content_root: Option<(Weak<DependencyObject>, HandlerToken)>,
    overflow_key_down: Option<(Weak<DependencyObject>, HandlerToken)>,
    /// `m_tpWindowedPopupPadding`.
    windowed_popup_padding: Option<Weak<DependencyObject>>,
    /// Set when a measure pass moved commands between the bar and the overflow.
    needs_remeasure: bool,
}

fn data<R>(bar: &DependencyObject, f: impl FnOnce(&mut CommandBarData) -> R) -> Option<R> {
    with_sub_data::<CommandBarData, R>(bar, f)
}

pub(crate) fn is_command_bar(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_COMMANDBAR), object.type_index())
}

thread_local! {
    /// Observer id -> CommandBar, for the collections' `VectorChanged` context.
    static OBSERVERS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_OBSERVER: Cell<u64> = const { Cell::new(1) };
}

fn observer_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn observed_bar(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    OBSERVERS.with(|observers| {
        observers.borrow().iter().find(|(observer, _)| *observer == id).and_then(|(_, bar)| bar.upgrade())
    })
}

/// `PrepareState` (CommandBar_Partial.cpp:73-136).
fn create_command_bar(type_index: TypeIndex) -> Strong<DependencyObject> {
    let id = NEXT_OBSERVER.with(|next| next.replace(next.get() + 1));
    let primary = DependencyObjectCollection::create();
    let secondary = DependencyObjectCollection::create();
    let data = CommandBarData {
        primary_commands: primary.clone(),
        secondary_commands: secondary.clone(),
        dynamic_primary_commands: DependencyObjectCollection::create(),
        dynamic_secondary_commands: DependencyObjectCollection::create(),
        primary_commands_in_previous_transition: Vec::new(),
        primary_commands_in_transition: Vec::new(),
        separator_in_overflow: AppBarSeparator::create(),
        secondary_command_start_index: 0,
        has_separator_in_overflow: false,
        is_dynamic_overflow_enabled: true,
        restorable_primary_command_min_width: -1.0,
        last_available_width: 0.0,
        has_already_fired_overflow_changing_event: false,
        input_device_type_used_to_open: helpers::INPUT_DEVICE_NONE,
        overflow_content_min_width: 0.0,
        overflow_content_touch_min_width: 0.0,
        overflow_content_max_width: 0.0,
        primary_items_control: None,
        secondary_items_control: None,
        overflow_popup: None,
        dismiss_host: None,
        overflow_content_root: None,
        overflow_key_down: None,
        windowed_popup_padding: None,
        needs_remeasure: false,
    };
    let bar = create_app_bar_with(type_index, &COMMAND_BAR_VTABLE, Some(Box::new(data)));
    OBSERVERS.with(|observers| {
        let mut observers = observers.borrow_mut();
        // Entries of released bars are dropped here (their collections are gone with them).
        observers.retain(|(_, bar)| bar.upgrade().is_some());
        observers.push((id, bar.downgrade()));
    });
    DependencyObjectCollection::add_framework_vector_changed(&primary, on_primary_commands_changed, observer_ctx(id));
    DependencyObjectCollection::add_framework_vector_changed(&secondary, on_secondary_commands_changed, observer_ctx(id));
    // The collection properties' values; the model's `CommandBarElementCollection` is not a
    // type here, so a rejected internal set leaves the accessors below as the only path.
    let _ = bar.set_value_internal(PropertyIndex(PROP_COMMANDBAR_PRIMARYCOMMANDS), Value::Object(primary));
    let _ = bar.set_value_internal(PropertyIndex(PROP_COMMANDBAR_SECONDARYCOMMANDS), Value::Object(secondary));
    let settings = CommandBarTemplateSettings::create();
    let _ = bar.set_value_internal(PropertyIndex(PROP_COMMANDBAR_COMMANDBARTEMPLATESETTINGS), Value::Object(settings));
    bar
}

/// The get-only `PrimaryCommands`/`SecondaryCommands` vectors: reads return the collections the
/// bar was created with, so `<CommandBar.PrimaryCommands>` (and content, the XAML content
/// property) in XAML adds to them.
fn command_bar_default_value(bar: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_COMMANDBAR_PRIMARYCOMMANDS => primary_commands(bar).map(Value::Object),
        PROP_COMMANDBAR_SECONDARYCOMMANDS => secondary_commands(bar).map(Value::Object),
        _ => None,
    }
}

fn primary_commands(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    data(bar, |data| data.primary_commands.clone())
}

fn secondary_commands(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    data(bar, |data| data.secondary_commands.clone())
}

fn dynamic_primary(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    data(bar, |data| data.dynamic_primary_commands.clone())
}

fn dynamic_secondary(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    data(bar, |data| data.dynamic_secondary_commands.clone())
}

/// The elements of a command collection, copied out so no borrow is held while they run.
fn elements(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    (0..DependencyObjectCollection::size(collection))
        .filter_map(|index| match DependencyObjectCollection::get_at(collection, index) {
            Ok(Value::Object(element)) => Some(element),
            _ => None,
        })
        .collect()
}

fn element_at(collection: &DependencyObject, index: u32) -> Option<Strong<DependencyObject>> {
    match DependencyObjectCollection::get_at(collection, index) {
        Ok(Value::Object(element)) => Some(element),
        _ => None,
    }
}

fn index_of(collection: &DependencyObject, element: &Strong<DependencyObject>) -> Option<u32> {
    u32::try_from(DependencyObjectCollection::index_of(collection, &Value::Object(element.clone()))).ok()
}

fn insert(collection: &DependencyObject, index: u32, element: &Strong<DependencyObject>) {
    // Command collections hold DependencyObjects; the index is within 0..=size.
    let _ = DependencyObjectCollection::insert_at(collection, index, Value::Object(element.clone()));
}

fn remove_at(collection: &DependencyObject, index: u32) {
    let _ = DependencyObjectCollection::remove_at(collection, index);
}

fn bool_prop(bar: &DependencyObject, property: u32, default: bool) -> bool {
    match bar.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn enum_prop(bar: &DependencyObject, property: u32) -> i64 {
    match bar.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

fn default_label_position(bar: &DependencyObject) -> i64 {
    enum_prop(bar, PROP_COMMANDBAR_DEFAULTLABELPOSITION)
}

fn template_settings(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match bar.get_value(PropertyIndex(PROP_COMMANDBAR_COMMANDBARTEMPLATESETTINGS)) {
        Value::Object(settings) => Some(settings),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Element helpers shared with the AppBarButton family

/// `FindParentCommandBarForElement` (CommandBar_Partial.cpp:2791-2839): the templated parent of
/// the ItemsControl hosting the element, else the nearest CommandBar ancestor.
pub(crate) fn find_parent_command_bar_for_element(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let owner = element.parent().and_then(|panel| ItemsControl::get_items_owner(&panel));
    if let Some(bar) = owner.and_then(|control| uno_props::namescope::templated_parent(&control)).filter(|bar| is_command_bar(bar))
    {
        return Some(bar);
    }
    let mut node = element.parent();
    while let Some(current) = node {
        if is_command_bar(&current) {
            return Some(current);
        }
        node = current.parent();
    }
    // WinUI's command collections are owned by the CommandBar (`Collection_SetOwner`), so an
    // element not yet hosted by an items control (a secondary command while the overflow popup
    // has never been laid out) still finds its bar through the collection.
    owning_command_bar(element)
}

/// The live CommandBar whose command or dynamic collections hold `element`.
fn owning_command_bar(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let bars: Vec<_> = OBSERVERS.with(|observers| observers.borrow().iter().filter_map(|(_, bar)| bar.upgrade()).collect());
    bars.into_iter().find(|bar| {
        data(bar, |data| {
            [&data.primary_commands, &data.secondary_commands, &data.dynamic_primary_commands, &data.dynamic_secondary_commands]
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        })
        .is_some_and(|collections| {
            collections.iter().any(|collection| {
                (0..DependencyObjectCollection::size(collection))
                    .any(|i| element_at(collection, i).is_some_and(|item| std::ptr::eq(&*item, element)))
            })
        })
    })
}

/// `OnCommandExecutionStatic` (CommandBar_Partial.cpp:2074-2086).
pub(crate) fn on_command_execution(element: &DependencyObject) {
    if let Some(bar) = find_parent_command_bar_for_element(element) {
        put_is_open(&bar, false);
    }
}

/// `OnCommandBarElementVisibilityChanged` (CommandBar_Partial.cpp:2088-2100).
pub(crate) fn on_command_bar_element_visibility_changed(element: &DependencyObject) {
    if let Some(bar) = find_parent_command_bar_for_element(element) {
        app_bar::update_visual_state(&bar, true);
    }
}

/// `IsCommandBarElementInOverflow` (CommandBar_Partial.cpp:3391-3408).
pub(crate) fn is_command_bar_element_in_overflow(element: &Strong<DependencyObject>) -> bool {
    find_parent_command_bar_for_element(element).is_some_and(|bar| is_element_in_overflow(&bar, element))
}

/// `IsElementInOverflow` (CommandBar_Partial.cpp:3410-3435).
fn is_element_in_overflow(bar: &DependencyObject, element: &Strong<DependencyObject>) -> bool {
    dynamic_secondary(bar).is_some_and(|collection| index_of(&collection, element).is_some())
}

fn set_overflow_style_usage(element: &Strong<DependencyObject>, in_overflow: bool) {
    super::set_use_overflow_style(element, in_overflow);
}

/// `SetInputModeOnSecondaryCommand` (CommandBar_Partial.cpp:1551-1577).
fn set_input_mode_on_secondary_command(bar: &DependencyObject, index: u32, input: i64) {
    let Some(element) = dynamic_secondary(bar).and_then(|collection| element_at(&collection, index)) else { return };
    if matches!(element_kind(&element), Some(ElementKind::Button | ElementKind::ToggleButton)) {
        helpers::set_input_mode(&element, input);
    }
}

/// `SetOverflowStyleAndInputModeOnSecondaryCommand` (CommandBar_Partial.cpp:1504-1520).
fn set_overflow_style_and_input_mode_on_secondary_command(bar: &DependencyObject, index: u32, in_overflow: bool) {
    if let Some(element) = dynamic_secondary(bar).and_then(|collection| element_at(&collection, index)) {
        set_overflow_style_usage(&element, in_overflow);
    }
    let input = if in_overflow {
        data(bar, |data| data.input_device_type_used_to_open).unwrap_or(helpers::INPUT_DEVICE_NONE)
    } else {
        helpers::INPUT_DEVICE_NONE
    };
    set_input_mode_on_secondary_command(bar, index, input);
}

/// `SetCompactMode` (CommandBar_Partial.cpp:1223-1245).
fn set_compact_mode(bar: &DependencyObject, compact: bool) {
    let Some(collection) = dynamic_primary(bar) else { return };
    for element in elements(&collection) {
        super::set_is_compact(&element, compact);
    }
}

/// `SetOverflowStyleParams` (CommandBar_Partial.cpp:1579-1668).
fn set_overflow_style_params(bar: &DependencyObject) {
    let Some(collection) = dynamic_secondary(bar) else { return };
    let items = elements(&collection);
    let (mut icons, mut toggles, mut accelerator_text) = (false, false, false);
    for element in &items {
        match element_kind(element) {
            Some(ElementKind::Button) | Some(ElementKind::ToggleButton) => {
                toggles |= element_kind(element) == Some(ElementKind::ToggleButton);
                icons |= helpers::has_icon(element);
                accelerator_text |= helpers::keyboard_accelerator_text(element).is_some_and(|text| !text.is_empty());
            }
            _ => {}
        }
        if icons && toggles && accelerator_text {
            break;
        }
    }
    for element in &items {
        match element_kind(element) {
            Some(ElementKind::Button) => {
                super::app_bar_button::set_overflow_style_params(element, icons, toggles, accelerator_text);
            }
            Some(ElementKind::ToggleButton) => {
                super::app_bar_toggle_button::set_overflow_style_params(element, icons, accelerator_text);
            }
            _ => {}
        }
    }
}

/// `PropagateDefaultLabelPosition` (CommandBar_Partial.cpp:1670-1719).
fn propagate_default_label_position(bar: &DependencyObject) {
    for collection in [dynamic_primary(bar), dynamic_secondary(bar)].into_iter().flatten() {
        for element in elements(&collection) {
            propagate_default_label_position_to_element(bar, &element);
        }
    }
}

fn propagate_default_label_position_to_element(bar: &DependencyObject, element: &Strong<DependencyObject>) {
    if matches!(element_kind(element), Some(ElementKind::Button | ElementKind::ToggleButton)) {
        helpers::set_default_label_position(element, default_label_position(bar));
    }
}

/// `HasLabelAtPosition` (CommandBar_Partial.cpp:1721-1784): a visible labeled primary command
/// shows its label at `position`.
fn has_label_at_position(bar: &DependencyObject, position: i64) -> bool {
    let Some(collection) = dynamic_primary(bar) else { return false };
    elements(&collection).iter().any(|element| {
        !is_collapsed(element)
            && matches!(element_kind(element), Some(ElementKind::Button | ElementKind::ToggleButton))
            && helpers::has_label_at_position(element, position)
    })
}

fn has_right_label_dynamic_primary_command(bar: &DependencyObject) -> bool {
    has_label_at_position(bar, DEFAULT_LABEL_POSITION_RIGHT)
}

/// `HasNonLabeledDynamicPrimaryCommand` (CommandBar_Partial.cpp:2508-2554): a visible primary
/// command that is neither labeled nor a separator (none of this port's element types).
fn has_non_labeled_dynamic_primary_command(bar: &DependencyObject) -> bool {
    let Some(collection) = dynamic_primary(bar) else { return false };
    elements(&collection).iter().any(|element| !is_collapsed(element) && element_kind(element).is_none())
}

/// `HasVisibleElements` (CommandBar_Partial.cpp:2761-2789).
fn has_visible_elements(collection: &DependencyObject) -> bool {
    elements(collection).iter().any(|element| !is_collapsed(element))
}

// ---------------------------------------------------------------------------------------------
// Collections

extern "C" fn on_primary_commands_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    if let Some(bar) = observed_bar(ctx) {
        on_primary_commands_changed_impl(&bar, change, index);
    }
}

extern "C" fn on_secondary_commands_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    if let Some(bar) = observed_bar(ctx) {
        on_secondary_commands_changed_impl(&bar, change, index);
    }
}

/// `OnPrimaryCommandsChanged` (CommandBar_Partial.cpp:1838-1885).
fn on_primary_commands_changed_impl(bar: &Strong<DependencyObject>, change: CollectionChange, index: u32) {
    reset_dynamic_commands(bar);
    let compact = !is_open(bar);
    let Some(collection) = dynamic_primary(bar) else { return };
    match change {
        CollectionChange::ItemInserted | CollectionChange::ItemChanged => {
            if let Some(element) = element_at(&collection, index) {
                super::set_is_compact(&element, compact);
                propagate_default_label_position_to_element(bar, &element);
            }
        }
        CollectionChange::Reset => {
            set_compact_mode(bar, compact);
            for element in elements(&collection) {
                propagate_default_label_position_to_element(bar, &element);
            }
        }
        CollectionChange::ItemRemoved => {}
    }
    UIElement::invalidate_measure(bar);
    app_bar::update_visual_state(bar, true);
}

/// `OnSecondaryCommandsChanged` (CommandBar_Partial.cpp:1887-1929), with
/// `NotifyElementVectorChanging`'s removal reset (:1786-1814) for the removed element.
fn on_secondary_commands_changed_impl(bar: &Strong<DependencyObject>, change: CollectionChange, index: u32) {
    reset_dynamic_commands(bar);
    set_overflow_style_params(bar);
    let Some(collection) = dynamic_secondary(bar) else { return };
    match change {
        CollectionChange::ItemInserted | CollectionChange::ItemChanged => {
            set_overflow_style_and_input_mode_on_secondary_command(bar, index, true);
            if let Some(element) = element_at(&collection, index) {
                propagate_default_label_position_to_element(bar, &element);
            }
        }
        CollectionChange::Reset => {
            for (i, element) in elements(&collection).iter().enumerate() {
                set_overflow_style_and_input_mode_on_secondary_command(bar, i as u32, true);
                propagate_default_label_position_to_element(bar, element);
            }
        }
        CollectionChange::ItemRemoved => {}
    }
    UIElement::invalidate_measure(bar);
    app_bar::update_visual_state(bar, true);
    update_template_settings(bar);
}

/// `ConfigureItemsControls` (CommandBar_Partial.cpp:605-659).
fn configure_items_controls(bar: &Strong<DependencyObject>) {
    reset_dynamic_commands(bar);
    let Some((primary_control, secondary_control, primary, secondary)) = data(bar, |data| {
        (
            data.primary_items_control.as_ref().and_then(Weak::upgrade),
            data.secondary_items_control.as_ref().and_then(Weak::upgrade),
            data.dynamic_primary_commands.clone(),
            data.dynamic_secondary_commands.clone(),
        )
    }) else {
        return;
    };
    if let Some(control) = primary_control {
        let _ = ItemsControl::set_items_source(&control, Value::Object(primary));
    }
    if let Some(control) = secondary_control {
        let _ = ItemsControl::set_items_source(&control, Value::Object(secondary));
    }
}

/// `ResetDynamicCommands` (CommandBar_Partial.cpp:3249-3310).
fn reset_dynamic_commands(bar: &Strong<DependencyObject>) {
    let Some((primary, secondary, dynamic_primary, dynamic_secondary, start)) = data(bar, |data| {
        (
            data.primary_commands.clone(),
            data.secondary_commands.clone(),
            data.dynamic_primary_commands.clone(),
            data.dynamic_secondary_commands.clone(),
            data.secondary_command_start_index,
        )
    }) else {
        return;
    };
    for i in 0..start {
        set_overflow_style_and_input_mode_on_secondary_command(bar, i, false);
    }
    for _ in 0..start {
        if let Some(element) = element_at(&dynamic_secondary, 0) {
            remove_at(&dynamic_secondary, 0);
            insert(&dynamic_primary, 0, &element);
        }
    }
    data(bar, |data| {
        data.secondary_command_start_index = 0;
        data.has_separator_in_overflow = false;
    });
    DependencyObjectCollection::clear(&dynamic_primary);
    for (i, element) in elements(&primary).iter().enumerate() {
        insert(&dynamic_primary, i as u32, element);
    }
    DependencyObjectCollection::clear(&dynamic_secondary);
    let input = data(bar, |data| data.input_device_type_used_to_open).unwrap_or(helpers::INPUT_DEVICE_NONE);
    for (i, element) in elements(&secondary).iter().enumerate() {
        set_overflow_style_usage(element, true);
        insert(&dynamic_secondary, i as u32, element);
        set_input_mode_on_secondary_command(bar, i as u32, input);
    }
    update_template_settings(bar);
}

// ---------------------------------------------------------------------------------------------
// Template, properties, layout

/// `OnPropertyChanged2` (CommandBar_Partial.cpp:200-243).
fn command_bar_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = APP_BAR_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(bar) = Weak::from_ref(object).upgrade() else { return };
    match change.property.0 {
        PROP_COMMANDBAR_DEFAULTLABELPOSITION => {
            propagate_default_label_position(&bar);
            app_bar::update_visual_state(&bar, true);
        }
        PROP_COMMANDBAR_ISDYNAMICOVERFLOWENABLED => {
            let enabled = matches!(change.new_value, Value::Bool(true));
            let changed = data(&bar, |data| std::mem::replace(&mut data.is_dynamic_overflow_enabled, enabled) != enabled)
                .unwrap_or(false);
            if changed {
                reset_dynamic_commands(&bar);
                UIElement::invalidate_measure(&bar);
                app_bar::update_visual_state(&bar, true);
            }
        }
        PROP_APPBAR_CLOSEDDISPLAYMODE | PROP_COMMANDBAR_OVERFLOWBUTTONVISIBILITY => update_template_settings(&bar),
        PROP_UIELEMENT_VISIBILITY => {}
        _ => {}
    }
}

fn lookup_double(bar: &DependencyObject, key: &str) -> Option<f64> {
    let theme = if FrameworkElement::actual_theme(bar) == ELEMENT_THEME_DARK { Theme::Dark } else { Theme::Light };
    match uno_styling::resource_resolver::lookup(bar, &ResourceKey::string(key), theme, false) {
        Some(Value::F64(value)) => Some(value),
        _ => None,
    }
}

fn detach_template_handlers(bar: &DependencyObject) {
    let Some((root, key_down)) = data(bar, |data| (data.overflow_content_root.take(), data.overflow_key_down.take()))
    else {
        return;
    };
    for (target, token) in [root, key_down].into_iter().flatten() {
        if let Some(target) = target.upgrade() {
            events::remove_handler_record(&target, token);
        }
    }
}

/// `OnApplyTemplate` (CommandBar_Partial.cpp:265-423).
fn command_bar_on_apply_template(bar: &Strong<DependencyObject>) {
    detach_template_handlers(bar);
    app_bar_on_apply_template(bar);
    let primary = Control::get_template_child(bar, "PrimaryItemsControl").filter(|part| crate::items_control::is_items_control(part));
    let secondary =
        Control::get_template_child(bar, "SecondaryItemsControl").filter(|part| crate::items_control::is_items_control(part));
    let overflow_root = Control::get_template_child(bar, "OverflowContentRoot");
    let popup = Control::get_template_child(bar, "OverflowPopup").filter(|part| crate::popup::is_popup(part));
    let padding = Control::get_template_child(bar, "WindowedPopupPadding");
    let root_handler = overflow_root.as_ref().map(|root| {
        let token = events::add_framework_handler_record(
            root,
            FrameworkElement::SIZE_CHANGED,
            on_overflow_content_root_size_changed,
            std::ptr::null_mut(),
            None,
            false,
        );
        (root.downgrade(), token)
    });
    let key_handler = secondary.as_ref().map(|control| {
        let token = events::add_framework_handler_record(
            control,
            EventIndex(EVENT_UIELEMENT_KEYDOWN),
            on_overflow_content_key_down,
            std::ptr::null_mut(),
            None,
            false,
        );
        (control.downgrade(), token)
    });
    let min_width = lookup_double(bar, "CommandBarOverflowMinWidth").unwrap_or(0.0);
    let touch_min_width = lookup_double(bar, "CommandBarOverflowTouchMinWidth").unwrap_or(0.0);
    let max_width = lookup_double(bar, "CommandBarOverflowMaxWidth").unwrap_or(0.0);
    data(bar, |data| {
        data.primary_items_control = primary.as_ref().map(Strong::downgrade);
        data.secondary_items_control = secondary.as_ref().map(Strong::downgrade);
        data.overflow_popup = popup.as_ref().map(Strong::downgrade);
        data.overflow_content_root = root_handler;
        data.overflow_key_down = key_handler;
        data.windowed_popup_padding = padding.as_ref().map(Strong::downgrade);
        data.overflow_content_min_width = min_width;
        data.overflow_content_touch_min_width = touch_min_width;
        data.overflow_content_max_width = max_width;
    });
    if let Some(settings) = template_settings(bar) {
        CommandBarTemplateSettings::set_overflow_content_max_width(&settings, max_width);
    }
    configure_items_controls(bar);
    if !is_open(bar) {
        set_compact_mode(bar, true);
    }
    set_overflow_style_params(bar);
    propagate_default_label_position(bar);
    let count = dynamic_secondary(bar).map_or(0, |collection| DependencyObjectCollection::size(&collection));
    for i in 0..count {
        set_overflow_style_and_input_mode_on_secondary_command(bar, i, true);
    }
    app_bar::update_visual_state(bar, false);
}

/// `MeasureOverride` (CommandBar_Partial.cpp:425-442).
fn command_bar_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let enabled = data(element, |data| data.is_dynamic_overflow_enabled).unwrap_or(false);
    let desired = app_bar_measure(element, available);
    if enabled && let Some(bar) = Weak::from_ref(element).upgrade() {
        measure_for_dynamic_overflow(&bar, available);
    }
    desired
}

/// `ArrangeOverride` (CommandBar_Partial.cpp:444-457). A measure pass that moved commands
/// changed the primary items' desired width while the bar was on the measure stack; WinUI's
/// `OnChildDesiredSizeChanged` re-measures the bar, which this port's layout drops for an
/// element invalidated during its own measure, so the bar re-invalidates itself here.
// ponytail: self re-invalidation from arrange; drop it when the layout manager re-queues
// invalidations raised during an ancestor's MeasureOverride.
fn command_bar_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let size = app_bar_arrange(element, final_size);
    if data(element, |data| std::mem::take(&mut data.needs_remeasure)).unwrap_or(false) {
        UIElement::invalidate_measure(element);
    }
    size
}

/// `MeasureOverrideForDynamicOverflow` (CommandBar_Partial.cpp:459-571), after the base measure.
fn measure_for_dynamic_overflow(bar: &Strong<DependencyObject>, available: SizeF) {
    let primary_control = data(bar, |data| data.primary_items_control.as_ref().and_then(Weak::upgrade)).flatten();
    let content_root = app_bar::content_root(bar);
    if let (Some(primary_control), Some(content_root)) = (primary_control, content_root) {
        let available_primary_width = UIElement::desired_size(&primary_control).width as f64;
        let unbounded = SizeF { width: f32::INFINITY, height: f32::INFINITY };
        UIElement::measure(&content_root, unbounded);
        let content_width = UIElement::desired_size(&content_root).width;
        let (start, restorable_width, last_width) = data(bar, |data| {
            (data.secondary_command_start_index, data.restorable_primary_command_min_width, data.last_available_width)
        })
        .unwrap_or((0, -1.0, 0.0));
        let primary_count = dynamic_primary(bar).map_or(0, |collection| DependencyObjectCollection::size(&collection));
        if content_width > available.width {
            if primary_count > 0 {
                UIElement::measure(&primary_control, unbounded);
                let primary_desired_width = UIElement::desired_size(&primary_control).width as f64;
                let mut moving = find_movable_primary_commands(bar, available_primary_width, primary_desired_width);
                if moving > 0 {
                    moving = trim_primary_command_separator_in_overflow(bar, moving);
                    if moving > 0 {
                        if !data(bar, |data| data.has_already_fired_overflow_changing_event).unwrap_or(false) {
                            fire_dynamic_overflow_items_changing_event(bar, false);
                        }
                        update_primary_command_element_min_width_in_overflow(bar);
                        move_transition_primary_commands_into_overflow(bar, moving);
                        set_overflow_style_params(bar);
                        save_moved_primary_commands_into_previous_transition_collection(bar);
                    }
                    data(bar, |data| data.needs_remeasure = true);
                    app_bar::update_visual_state(bar, true);
                }
            }
        } else if last_width < available.width && start > 0 && restorable_width >= 0.0 {
            let minimum_count = get_restorable_primary_commands_minimum_count(bar);
            let mut needed = restorable_width;
            if minimum_count > 0 {
                needed *= minimum_count as f64;
            }
            let width_to_restore = (available.width - content_width) as f64;
            if width_to_restore > needed {
                fire_dynamic_overflow_items_changing_event(bar, true);
                data(bar, |data| data.has_already_fired_overflow_changing_event = true);
                reset_dynamic_commands(bar);
                save_moved_primary_commands_into_previous_transition_collection(bar);
                UIElement::invalidate_measure(&primary_control);
                data(bar, |data| data.needs_remeasure = true);
                set_overflow_style_params(bar);
                app_bar::update_visual_state(bar, true);
            }
        }
    }
    data(bar, |data| {
        data.has_already_fired_overflow_changing_event = false;
        data.last_available_width = available.width;
    });
}

fn desired_width(element: &DependencyObject) -> f64 {
    UIElement::desired_size(element).width as f64
}

/// `FindMovablePrimaryCommands` (CommandBar_Partial.cpp:2841-2910): returns the number of
/// primary commands moving to the overflow (`m_tpPrimaryCommandsInTransition`).
fn find_movable_primary_commands(bar: &DependencyObject, available_width: f64, desired_width_total: f64) -> u32 {
    if let Some(count) = find_movable_primary_commands_from_order_set(bar, available_width, desired_width_total) {
        return count;
    }
    let Some(collection) = dynamic_primary(bar) else { return 0 };
    let items = elements(&collection);
    let count = items.len();
    let mut remaining = desired_width_total;
    let mut move_start = count - 1;
    for i in (1..count).rev() {
        remaining -= desired_width(&items[i]);
        if remaining < available_width {
            break;
        }
        move_start -= 1;
    }
    let moving: Vec<_> = items[move_start..].to_vec();
    let moved = moving.len() as u32;
    data(bar, |data| data.primary_commands_in_transition = moving);
    moved
}

/// `FindMovablePrimaryCommandsFromOrderSet` (CommandBar_Partial.cpp:2912-3047): `None` when no
/// command has a `DynamicOverflowOrder` (`canProcessDynamicOverflowOrder` false).
fn find_movable_primary_commands_from_order_set(
    bar: &DependencyObject,
    available_width: f64,
    mut desired_width_total: f64,
) -> Option<u32> {
    let collection = dynamic_primary(bar)?;
    let items = elements(&collection);
    let mut transition: Vec<Strong<DependencyObject>> = Vec::new();
    let mut previous_first_movable = 0;
    let mut processed = false;
    loop {
        let mut first_movable: Option<i32> = None;
        for element in &items {
            let order = super::dynamic_overflow_order(element);
            if order > 0 && order > previous_first_movable {
                first_movable = Some(first_movable.map_or(order, |current| current.min(order)));
            }
        }
        let Some(first) = first_movable else { break };
        let mut keep_searching = true;
        if first > previous_first_movable {
            processed = true;
            for (i, element) in items.iter().enumerate() {
                if super::dynamic_overflow_order(element) == first {
                    push_transition(&mut transition, element, &mut desired_width_total);
                    if i > 0 {
                        find_movable_separators_backward(&items, i, &mut transition, &mut desired_width_total);
                    }
                    if i + 1 < items.len() {
                        find_movable_separators_forward(&items, i, &mut transition, &mut desired_width_total);
                    }
                    if desired_width_total < available_width {
                        keep_searching = false;
                    }
                }
            }
        }
        previous_first_movable = first;
        if !keep_searching {
            break;
        }
    }
    if !processed {
        return None;
    }
    if desired_width_total > available_width {
        for element in items.iter().rev() {
            if super::dynamic_overflow_order(element) == 0 {
                push_transition(&mut transition, element, &mut desired_width_total);
                if desired_width_total < available_width {
                    break;
                }
            }
        }
    }
    let count = transition.len() as u32;
    data(bar, |data| data.primary_commands_in_transition = transition);
    Some(count)
}

/// `InsertPrimaryCommandToPrimaryCommandsInTransition` (CommandBar_Partial.cpp:3049-3072).
fn push_transition(transition: &mut Vec<Strong<DependencyObject>>, element: &Strong<DependencyObject>, width: &mut f64) {
    if transition.iter().any(|existing| existing.ptr_eq(element)) {
        return;
    }
    transition.push(element.clone());
    *width -= desired_width(element);
}

fn is_separator(element: &DependencyObject) -> bool {
    element_kind(element) == Some(ElementKind::Separator)
}

/// `InsertSeparatorToPrimaryCommandsInTransition` (CommandBar_Partial.cpp:3916-3948): a separator
/// at `index` joins the moving set once.
fn insert_separator(items: &[Strong<DependencyObject>], index: usize, transition: &mut Vec<Strong<DependencyObject>>, width: &mut f64) {
    if let Some(element) = items.get(index)
        && is_separator(element)
    {
        push_transition(transition, element, width);
    }
}

/// `FindMovableSeparatorsInBackwardDirection` (CommandBar_Partial.cpp:3763-3809).
fn find_movable_separators_backward(
    items: &[Strong<DependencyObject>],
    index: usize,
    transition: &mut Vec<Strong<DependencyObject>>,
    width: &mut f64,
) {
    if index == 0 || !is_separator(&items[index - 1]) {
        return;
    }
    let mut moving = index as isize - 1;
    match find_non_separator(items, moving, false) {
        None => {
            while moving >= 0 {
                insert_separator(items, moving as usize, transition, width);
                moving -= 1;
            }
        }
        Some(non_separator) => {
            while moving > non_separator && moving - non_separator > 1 {
                insert_separator(items, moving as usize, transition, width);
                moving -= 1;
            }
        }
    }
}

/// `FindMovableSeparatorsInForwardDirection` (CommandBar_Partial.cpp:3811-3878).
fn find_movable_separators_forward(
    items: &[Strong<DependencyObject>],
    index: usize,
    transition: &mut Vec<Strong<DependencyObject>>,
    width: &mut f64,
) {
    if !items.get(index + 1).is_some_and(|element| is_separator(element)) {
        return;
    }
    let mut moving = index as isize + 1;
    let non_separator = find_non_separator(items, moving, true);
    match non_separator {
        None => {
            while (moving as usize) < items.len() {
                insert_separator(items, moving as usize, transition, width);
                moving += 1;
            }
        }
        Some(non_separator) => {
            while moving < non_separator && non_separator - moving > 1 {
                insert_separator(items, moving as usize, transition, width);
                moving += 1;
            }
        }
    }
    if index == 0 {
        insert_separator(items, index + 1, transition, width);
    }
    if index > 0 && is_separator(&items[index - 1]) {
        insert_separator(items, index + 1, transition, width);
        if non_separator.is_none() {
            insert_separator(items, index - 1, transition, width);
        }
    }
}

/// `FindNonSeparatorInDynamicPrimaryCommands` (CommandBar_Partial.cpp:3880-3914): the first
/// non-separator from `from` in the given direction.
fn find_non_separator(items: &[Strong<DependencyObject>], from: isize, forward: bool) -> Option<isize> {
    let mut i = from;
    while i >= 0 && (i as usize) < items.len() {
        if !is_separator(&items[i as usize]) {
            return Some(i);
        }
        i += if forward { 1 } else { -1 };
    }
    None
}

/// `TrimPrimaryCommandSeparatorInOverflow` (CommandBar_Partial.cpp:3707-3739): separators in the
/// moving set do not go to the overflow; they leave the bar while their neighbours are in the
/// overflow (`ResetDynamicCommands` brings them back).
fn trim_primary_command_separator_in_overflow(bar: &DependencyObject, count: u32) -> u32 {
    let Some((separators, dynamic_primary)) = data(bar, |data| {
        let separators: Vec<_> =
            data.primary_commands_in_transition.iter().filter(|element| is_separator(element)).cloned().collect();
        data.primary_commands_in_transition.retain(|element| !is_separator(element));
        (separators, data.dynamic_primary_commands.clone())
    }) else {
        return count;
    };
    for separator in separators {
        if let Some(index) = index_of(&dynamic_primary, &separator) {
            remove_at(&dynamic_primary, index);
        }
    }
    data(bar, |data| data.primary_commands_in_transition.len() as u32).unwrap_or(0)
}

/// `UpdatePrimaryCommandElementMinWidthInOverflow` (CommandBar_Partial.cpp:3089-3135).
fn update_primary_command_element_min_width_in_overflow(bar: &DependencyObject) {
    data(bar, |data| {
        data.restorable_primary_command_min_width = data
            .primary_commands_in_transition
            .iter()
            .filter(|element| !is_separator(element))
            .map(|element| desired_width(element))
            .reduce(f64::min)
            .unwrap_or(-1.0);
    });
}

/// `MoveTransitionPrimaryCommandsIntoOverflow` (CommandBar_Partial.cpp:3137-3184).
fn move_transition_primary_commands_into_overflow(bar: &Strong<DependencyObject>, count: u32) {
    let Some((start, separator, dynamic_primary, dynamic_secondary, input)) = data(bar, |data| {
        (
            data.secondary_command_start_index,
            data.separator_in_overflow.clone(),
            data.dynamic_primary_commands.clone(),
            data.dynamic_secondary_commands.clone(),
            data.input_device_type_used_to_open,
        )
    }) else {
        return;
    };
    if start == 0 && has_visible_elements(&dynamic_secondary) {
        set_overflow_style_usage(&separator, true);
        insert(&dynamic_secondary, 0, &separator);
        set_input_mode_on_secondary_command(bar, 0, input);
        data(bar, |data| {
            data.secondary_command_start_index += 1;
            data.has_separator_in_overflow = true;
        });
    }
    for _ in 0..count {
        let Some(element) = data(bar, |data| {
            (!data.primary_commands_in_transition.is_empty()).then(|| data.primary_commands_in_transition.remove(0))
        })
        .flatten() else {
            break;
        };
        if let Some(index) = index_of(&dynamic_primary, &element) {
            remove_at(&dynamic_primary, index);
            insert_transition_primary_command_into_overflow(bar, &element);
        }
    }
}

/// `InsertTransitionPrimaryCommandIntoOverflow` (CommandBar_Partial.cpp:3186-3247): moved
/// commands keep their `PrimaryCommands` order at the top of the overflow.
fn insert_transition_primary_command_into_overflow(bar: &Strong<DependencyObject>, element: &Strong<DependencyObject>) {
    let Some((start, has_separator, primary, dynamic_secondary, input)) = data(bar, |data| {
        (
            data.secondary_command_start_index,
            data.has_separator_in_overflow,
            data.primary_commands.clone(),
            data.dynamic_secondary_commands.clone(),
            data.input_device_type_used_to_open,
        )
    }) else {
        return;
    };
    let moved_end = if has_separator { start - 1 } else { start };
    let element_index = index_of(&primary, element).unwrap_or(u32::MAX);
    let position = (0..moved_end)
        .find(|&i| {
            element_at(&dynamic_secondary, i)
                .and_then(|existing| index_of(&primary, &existing))
                .is_some_and(|existing_index| element_index < existing_index)
        })
        .unwrap_or(moved_end);
    set_overflow_style_usage(element, true);
    insert(&dynamic_secondary, position, element);
    set_input_mode_on_secondary_command(bar, position, input);
    data(bar, |data| data.secondary_command_start_index += 1);
}

/// `SaveMovedPrimaryCommandsIntoPreviousTransitionCollection` (CommandBar_Partial.cpp:3312-3336).
fn save_moved_primary_commands_into_previous_transition_collection(bar: &DependencyObject) {
    let Some((dynamic_secondary, secondary)) =
        data(bar, |data| (data.dynamic_secondary_commands.clone(), data.secondary_commands.clone()))
    else {
        return;
    };
    let moved = DependencyObjectCollection::size(&dynamic_secondary).saturating_sub(DependencyObjectCollection::size(&secondary));
    let previous: Vec<_> = (0..moved).filter_map(|i| element_at(&dynamic_secondary, i)).collect();
    data(bar, |data| data.primary_commands_in_previous_transition = previous);
}

/// `GetRestorablePrimaryCommandsMinimumCount` (CommandBar_Partial.cpp:3950-4004): how many moved
/// commands share the highest `DynamicOverflowOrder` among the first `start - 1` overflow
/// entries (1 when none is ordered, 0 when at most one entry moved).
fn get_restorable_primary_commands_minimum_count(bar: &DependencyObject) -> u32 {
    let Some((dynamic_secondary, start)) =
        data(bar, |data| (data.dynamic_secondary_commands.clone(), data.secondary_command_start_index))
    else {
        return 0;
    };
    if start <= 1 {
        return 0;
    }
    let orders: Vec<i32> =
        (0..start - 1).filter_map(|i| element_at(&dynamic_secondary, i)).map(|e| super::dynamic_overflow_order(&e)).collect();
    let first_restorable = orders.iter().copied().filter(|&order| order > 0).max().unwrap_or(0);
    if first_restorable > 0 {
        orders.iter().filter(|&&order| order == first_restorable).count() as u32
    } else {
        1
    }
}

/// The `DynamicOverflowItemsChanging` event data (`DynamicOverflowItemsChangingEventArgs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamicOverflowItemsChangingEventArgs {
    action: i64,
}

impl DynamicOverflowItemsChangingEventArgs {
    /// `Action` (`DYNAMIC_OVERFLOW_ACTION_*`).
    pub fn action(&self) -> i64 {
        self.action
    }
}

/// `FireDynamicOverflowItemsChangingEvent` (CommandBar_Partial.cpp:3338-3389).
fn fire_dynamic_overflow_items_changing_event(bar: &Strong<DependencyObject>, force_restore: bool) {
    let adding = !force_restore
        && data(bar, |data| {
            let same = data
                .primary_commands_in_previous_transition
                .iter()
                .filter(|previous| data.primary_commands_in_transition.iter().any(|current| current.ptr_eq(previous)))
                .count();
            data.primary_commands_in_transition.len() > same
        })
        .unwrap_or(false);
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(bar.clone()));
    args.set_payload(DynamicOverflowItemsChangingEventArgs {
        action: if adding {
            DYNAMIC_OVERFLOW_ACTION_ADDING_TO_OVERFLOW
        } else {
            DYNAMIC_OVERFLOW_ACTION_REMOVING_FROM_OVERFLOW
        },
    });
    events::raise_direct_event(bar, EventIndex(EVENT_COMMANDBAR_DYNAMICOVERFLOWITEMSCHANGING), &mut args);
}

// ---------------------------------------------------------------------------------------------
// AppBar virtuals

/// `ChangeVisualState` (CommandBar_Partial.cpp:573-603).
fn change_visual_state(bar: &Strong<DependencyObject>, use_transitions: bool) {
    app_bar::change_visual_state_base(bar, use_transitions);
    let primary = dynamic_primary(bar).is_some_and(|collection| has_visible_elements(&collection));
    let secondary = dynamic_secondary(bar).is_some_and(|collection| has_visible_elements(&collection));
    let state = if primary && secondary {
        "BothCommands"
    } else if !secondary {
        "PrimaryCommandsOnly"
    } else {
        "SecondaryCommandsOnly"
    };
    VisualStateManager::go_to_state(bar, state, use_transitions);
    let dynamic = data(bar, |data| data.is_dynamic_overflow_enabled).unwrap_or(false);
    VisualStateManager::go_to_state(
        bar,
        if dynamic { "DynamicOverflowEnabled" } else { "DynamicOverflowDisabled" },
        use_transitions,
    );
}

fn overflow_popup(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    data(bar, |data| data.overflow_popup.as_ref().and_then(Weak::upgrade)).flatten()
}

fn overflow_content_root(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    data(bar, |data| data.overflow_content_root.as_ref().and_then(|(root, _)| root.upgrade())).flatten()
}

/// AppBar_Partial.cpp:1653-1691,1885-1892. The in-window popup root hosts the transparent
/// input layer immediately below OverflowPopup, outside any clip on the bar. Making the
/// overflow itself light dismiss would also dismiss on presses on the bar (including More).
static DISMISS_LAYER: ClassVTable = ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_UIELEMENT),
    base: Some(&crate::ui_element::UI_ELEMENT_VTABLE),
    hit_test_local: Some(hit_test_dismiss_layer),
    ..ClassVTable::EMPTY
};

fn layer_owner(layer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    layer.class_data::<Weak<DependencyObject>, _>(Weak::upgrade).flatten()
}

fn hit_test_dismiss_layer(layer: &DependencyObject, point: uno_types::PointF) -> bool {
    let Some(bar) = layer_owner(layer) else { return false };
    if !is_open(&bar) || app_bar::AppBar::is_sticky(&bar) || !crate::live_tree::is_live(&bar) {
        return false;
    }
    // The parentless layer is at the root origin. The expanded content can extend beyond
    // the bar's compact layout slot, so use its current bounds (AppBar::ArrangeOverride).
    let content = app_bar::content_root(&bar).unwrap_or(bar);
    let bounds = crate::focus_rect::global_bounds_with_clipping(&content);
    point.x < bounds.x || point.x >= bounds.x + bounds.width
        || point.y < bounds.y || point.y >= bounds.y + bounds.height
}

extern "C" fn on_overlay_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if let Some(bar) = layer_owner(sender) {
        args.set_handled(true);
        try_dismiss_command_bar_overflow(&bar);
    }
}

fn set_popup_open(bar: &Strong<DependencyObject>, open: bool) {
    if !open && let Some(host) = data(bar, |data| data.dismiss_host.take()).flatten().and_then(|weak| weak.upgrade()) {
        let _ = Popup::set_is_open(&host, false);
    }
    if let Some(popup) = overflow_popup(bar) {
        if open && !Popup::is_open(&popup)
            && let Some(root) = crate::content_root::root_state_for_element(bar)
        {
            let layer = DependencyObject::new(&DISMISS_LAYER);
            layer.set_class_data(bar.downgrade());
            events::add_framework_handler_record(
                &layer, EventIndex(EVENT_UIELEMENT_POINTERPRESSED), on_overlay_pressed, std::ptr::null_mut(), None, false,
            );
            let host = Popup::create();
            crate::popup::set_visual_tree_root(&host, &root);
            let _ = Popup::set_child(&host, Some(&layer));
            data(bar, |data| data.dismiss_host = Some(host.downgrade()));
            let _ = Popup::set_is_open(&host, true);
        }
        let _ = Popup::set_is_open(&popup, open);
    }
}

/// `OnOpeningImpl` (CommandBar_Partial.cpp:1247-1396).
fn on_opening(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    app_bar::on_opening_base(bar, args);
    set_compact_mode(bar, false);
    set_popup_open(bar, true);
    let device = combo_box::last_input_device(bar);
    update_input_device_type_used_to_open(bar, device as i64);
    // The visual state that follows needs the size of the open bar and of the menu, for its
    // direction and for the values it animates to. WinUI updates the layout here. This measures
    // only the two parts; the second call takes the new height of the padding part.
    app_bar::measure_content_height(bar);
    app_bar::update_template_settings_base(bar);
    update_template_settings(bar);
    // WinUI's layout raises SizeChanged of the menu with every opening, because an element loses
    // its layout state when it leaves the tree. Here the size of a second opening is no change.
    update_overflow_presenter_state(bar);
    let opened_with_expand_button = app_bar::with_data(bar, |data| data.opened_with_expand_button).unwrap_or(false);
    let has_secondary_part = data(bar, |data| data.secondary_items_control.is_some()).unwrap_or(false);
    if opened_with_expand_button && overflow_popup(bar).is_some() && has_secondary_part {
        // Focus the first overflow item that accepts focus, with the focus state of the device that
        // pressed the expand button (`CFocusManager::GetFocusStateFromInputDeviceType`,
        // focusmgr.cpp:3164-3182).
        let state = match device {
            FocusInputDeviceKind::None => FocusState::Programmatic,
            FocusInputDeviceKind::Mouse | FocusInputDeviceKind::Touch | FocusInputDeviceKind::Pen => FocusState::Pointer,
            FocusInputDeviceKind::Keyboard | FocusInputDeviceKind::GameController => FocusState::Keyboard,
        };
        for item in dynamic_secondary(bar).map(|collection| elements(&collection)).unwrap_or_default() {
            if UIElement::focus(&item, state) {
                break;
            }
        }
    }
}

/// `OnClosingImpl` (CommandBar_Partial.cpp:1398-1431): the base (the sub-menu closing is not
/// ported).
fn on_closing(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    app_bar::on_closing_base(bar, args);
}

/// `OnClosedImpl` (CommandBar_Partial.cpp:1433-1453).
fn on_closed(bar: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    set_compact_mode(bar, true);
    set_popup_open(bar, false);
    app_bar::on_closed_base(bar, args);
}

/// `OnUnloaded` (CommandBar_Partial.cpp:1816-1836).
fn on_unloaded(bar: &Strong<DependencyObject>) {
    set_popup_open(bar, false);
    if !is_open(bar) {
        set_compact_mode(bar, true);
    }
}

/// `UpdateInputDeviceTypeUsedToOpen` (CommandBar_Partial.cpp:1536-1549), with the input manager's
/// last device type.
fn update_input_device_type_used_to_open(bar: &DependencyObject, device: i64) {
    data(bar, |data| data.input_device_type_used_to_open = device);
    let count = dynamic_secondary(bar).map_or(0, |collection| DependencyObjectCollection::size(&collection));
    for i in 0..count {
        set_input_mode_on_secondary_command(bar, i, device);
    }
}

/// `GetShouldOpenUp` (CommandBar_Partial.cpp:2469-2496), inline: the bar (when it has primary
/// commands) and the overflow (`HasSpaceForOverflowPopupToOpenDown`, :2554-2604) must both fit
/// below the top of the bar.
fn get_should_open_up(bar: &Strong<DependencyObject>) -> bool {
    let has_primary = primary_commands(bar).is_some_and(|collection| DependencyObjectCollection::size(&collection) > 0)
        || dynamic_primary(bar).is_some_and(|collection| DependencyObjectCollection::size(&collection) > 0);
    let bar_fits = !has_primary || app_bar::has_space_for_app_bar_to_open_down(bar);
    let overflow_height =
        template_settings(bar).map_or(0.0, |settings| CommandBarTemplateSettings::overflow_content_height(&settings));
    let overflow_fits = app_bar::has_space_to_open_down(bar, app_bar::content_height(bar) + overflow_height, 0.0);
    !bar_fits || !overflow_fits
}

/// `GetOverflowContentSize` (CommandBar_Partial.cpp:2606-2624): the desired size of the menu, or
/// zero when it has no visible command.
fn overflow_content_size(bar: &DependencyObject) -> SizeF {
    let visible = dynamic_secondary(bar).is_some_and(|collection| has_visible_elements(&collection));
    let Some(root) = overflow_content_root(bar).filter(|_| visible) else { return SizeF::default() };
    UIElement::measure(&root, SizeF { width: f32::INFINITY, height: f32::INFINITY });
    UIElement::desired_size(&root)
}

/// `CalculateOverflowContentHorizontalOffset` (CommandBar_Partial.cpp:2626-2688): the menu is
/// aligned with the right edge of the bar. A menu wider than the bar that does not fit so is
/// aligned with the left edge of the bar, or else with the edge of the window.
fn overflow_content_horizontal_offset(bar: &Strong<DependencyObject>, menu_width: f64, visible_width: f64) -> f64 {
    let offset = UIElement::render_size(bar).width as f64 - menu_width;
    if offset >= 0.0 {
        return offset;
    }
    let from_root = UIElement::transform_to_visual(bar, None).offset_x;
    // The offset is in the space of the bar, which is mirrored in a right-to-left bar.
    if matches!(bar.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)), Value::Enum(1)) {
        if from_root - offset <= visible_width {
            offset
        } else if from_root - menu_width >= 0.0 {
            0.0
        } else {
            from_root - visible_width
        }
    } else if from_root + offset >= 0.0 {
        offset
    } else if from_root + menu_width <= visible_width {
        0.0
    } else {
        -from_root
    }
}

/// `UpdateTemplateSettings` (CommandBar_Partial.cpp:2181-2435).
fn update_template_settings(bar: &Strong<DependencyObject>) {
    let Some(settings) = template_settings(bar) else { return };
    if is_open(bar) {
        CommandBarTemplateSettings::set_content_height(&settings, app_bar::content_height(bar));
        let (min_width, touch_min, max_width, input) = data(bar, |data| {
            (
                data.overflow_content_min_width,
                data.overflow_content_touch_min_width,
                data.overflow_content_max_width,
                data.input_device_type_used_to_open,
            )
        })
        .unwrap_or((0.0, 0.0, 0.0, helpers::INPUT_DEVICE_NONE));
        // Popups live in the window here, so the branches for a windowed popup, which take the
        // bounds of the monitor, have no counterpart.
        let visible = crate::content_root::root_state_for_element(bar).map_or_else(SizeF::default, |root| root.size());
        let visible_width = visible.width as f64;
        let full_width = visible_width <= max_width;
        let (min, max) = if full_width {
            (visible_width, visible_width)
        } else if input == helpers::INPUT_DEVICE_TOUCH || input == helpers::INPUT_DEVICE_GAMEPAD_OR_REMOTE {
            (touch_min, max_width)
        } else {
            (min_width, max_width)
        };
        CommandBarTemplateSettings::set_overflow_content_min_width(&settings, min);
        CommandBarTemplateSettings::set_overflow_content_max_width(&settings, max);
        // The template adds this part below the menu, with the height of the content, as room for
        // the animations of a windowed popup. It is no part of the menu.
        let padding = data(bar, |data| data.windowed_popup_padding.as_ref().and_then(Weak::upgrade)).flatten();
        let padding_height = padding.as_ref().map_or(0.0, |part| {
            let arranged = UIElement::render_size(part).height;
            // Before the first arrange, so that a long menu gets its height at once.
            if arranged > 0.0 { arranged } else { UIElement::desired_size(part).height }
        });
        CommandBarTemplateSettings::set_overflow_content_max_height(
            &settings,
            visible.height as f64 * 0.5 + padding_height as f64,
        );

        let size = overflow_content_size(bar);
        let (width, height) = (size.width as f64, size.height as f64);
        let clipped = if padding.is_some() { app_bar::content_height(bar) } else { 0.0 };
        CommandBarTemplateSettings::set_overflow_content_clip_rect(
            &settings,
            // Not negative: the menu can be measured before it has its padding.
            Rect { x: 0.0, y: 0.0, width, height: (height - clipped).max(0.0) },
        );
        // The deltas of the previous call: the base updates them below, as in WinUI.
        let delta = |get: fn(&DependencyObject) -> f64| app_bar::template_settings(bar).map_or(0.0, |base| get(&base));
        CommandBarTemplateSettings::set_overflow_content_compact_y_translation(
            &settings,
            -height + delta(AppBarTemplateSettings::compact_vertical_delta),
        );
        CommandBarTemplateSettings::set_overflow_content_minimal_y_translation(
            &settings,
            -height + delta(AppBarTemplateSettings::minimal_vertical_delta),
        );
        CommandBarTemplateSettings::set_overflow_content_hidden_y_translation(
            &settings,
            -height + delta(AppBarTemplateSettings::hidden_vertical_delta),
        );
        CommandBarTemplateSettings::set_overflow_content_height(&settings, height);
        CommandBarTemplateSettings::set_negative_overflow_content_height(&settings, -height);
        CommandBarTemplateSettings::set_overflow_content_horizontal_offset(
            &settings,
            overflow_content_horizontal_offset(bar, width, visible_width),
        );
    }
    app_bar::update_template_settings_base(bar);

    let visibility = enum_prop(bar, PROP_COMMANDBAR_OVERFLOWBUTTONVISIBILITY);
    let show = match visibility {
        OVERFLOW_BUTTON_VISIBILITY_VISIBLE => true,
        OVERFLOW_BUTTON_VISIBILITY_AUTO => {
            dynamic_secondary(bar).is_some_and(|collection| DependencyObjectCollection::size(&collection) > 0)
                || app_bar::closed_display_mode(bar) != app_bar::CLOSED_DISPLAY_MODE_COMPACT
                || app_bar::template_settings(bar)
                    .is_some_and(|settings| AppBarTemplateSettings::compact_vertical_delta(&settings) != 0.0)
                || has_label_at_position(bar, DEFAULT_LABEL_POSITION_BOTTOM)
        }
        _ => false,
    };
    CommandBarTemplateSettings::set_effective_overflow_button_visibility(&settings, show);

    let items = dynamic_secondary(bar).map(|collection| elements(&collection)).unwrap_or_default();
    let labeled: Vec<_> = items
        .iter()
        .filter(|element| matches!(element_kind(element), Some(ElementKind::Button | ElementKind::ToggleButton)))
        .collect();
    let max_width = labeled.iter().map(|element| helpers::keyboard_accelerator_text_desired_width(element)).fold(0.0, f64::max);
    for element in labeled {
        helpers::update_template_settings(element, max_width);
    }
}

// ---------------------------------------------------------------------------------------------
// Overflow input

/// `OnOverflowContentRootSizeChanged` (CommandBar_Partial.cpp:1968-1983).
extern "C" fn on_overflow_content_root_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(bar) = uno_props::namescope::templated_parent(sender).filter(|bar| is_command_bar(bar)) else { return };
    update_overflow_presenter_state(&bar);
    update_template_settings(&bar);
}

fn update_overflow_presenter_state(bar: &Strong<DependencyObject>) {
    if let Some(presenter) = data(bar, |data| data.secondary_items_control.as_ref().and_then(Weak::upgrade)).flatten()
        && command_bar_overflow_presenter::is_command_bar_overflow_presenter(&presenter)
    {
        let max_width = data(bar, |data| data.overflow_content_max_width).unwrap_or(0.0);
        let visible_width = crate::content_root::root_state_for_element(bar).map_or(0.0, |root| root.size().width as f64);
        let open_up = get_should_open_up(bar);
        command_bar_overflow_presenter::set_display_mode_state(&presenter, visible_width <= max_width, open_up);
    }
}

fn is_ancestor_of(ancestor: &DependencyObject, element: &DependencyObject) -> bool {
    let mut node = element.parent();
    while let Some(current) = node {
        if std::ptr::eq(&*current, ancestor) {
            return true;
        }
        node = current.parent();
    }
    false
}

/// `TryDismissCommandBarOverflow` (CommandBar_Partial.cpp:1985-2000) with
/// `RestoreFocusToExpandButton` (:2120-2149): focus in the overflow moves to the More button
/// with the same focus state.
///
/// WinUI closes the popup in `OnClosedImpl`, after the closing storyboard, so focus is still in
/// the overflow when `RestoreFocusToExpandButton` runs; this port's `Closed` can run inside the
/// `IsOpen` change, so the focused overflow element is captured before closing.
fn try_dismiss_command_bar_overflow(bar: &Strong<DependencyObject>) {
    let focus_in_overflow = focus_in_overflow(bar);
    app_bar::try_dismiss_inline_app_bar(bar);
    if let Some((_, state)) = focus_in_overflow
        && let Some(button) = app_bar::expand_button(bar)
    {
        UIElement::focus(&button, state);
    }
}

/// The focused element and its focus state, when focus is inside the overflow content.
fn focus_in_overflow(bar: &Strong<DependencyObject>) -> Option<(Strong<DependencyObject>, FocusState)> {
    let focused = crate::focus_manager::focused_element_for(bar)?;
    let root = overflow_content_root(bar)?;
    is_ancestor_of(&root, &focused).then(|| {
        let state = UIElement::focus_state(&focused);
        (focused, state)
    })
}

/// `ShiftFocusVerticallyInOverflow` (CommandBar_Partial.cpp:817-870).
fn shift_focus_vertically_in_overflow(bar: &Strong<DependencyObject>, top_to_bottom: bool, allow_wrap: bool) {
    let Some(presenter) = data(bar, |data| data.secondary_items_control.as_ref().and_then(Weak::upgrade)).flatten() else {
        return;
    };
    let focused = crate::focus_manager::focused_element_for(bar);
    let reference = if top_to_bottom {
        FocusManager::find_last_focusable_element(&presenter)
    } else {
        FocusManager::find_first_focusable_element(&presenter)
    };
    let at_edge = matches!((&focused, &reference), (Some(focused), Some(reference)) if focused.ptr_eq(reference));
    if at_edge {
        let opens_up = get_should_open_up(bar);
        if (allow_wrap || !(opens_up ^ top_to_bottom))
            && let Some(button) = app_bar::expand_button(bar)
        {
            UIElement::focus(&button, FocusState::Keyboard);
        }
    } else {
        FocusManager::try_move_focus(
            if top_to_bottom { FocusNavigationDirection::Down } else { FocusNavigationDirection::Up },
            FocusState::Keyboard,
        );
    }
}

/// `OnOverflowContentKeyDown` (CommandBar_Partial.cpp:2002-2072), on the overflow presenter.
extern "C" fn on_overflow_content_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::key) else { return };
    let Some(bar) = uno_props::namescope::templated_parent(sender).filter(|bar| is_command_bar(bar)) else { return };
    let handled = match key {
        VK_GAMEPAD_B | VK_ESCAPE => {
            try_dismiss_command_bar_overflow(&bar);
            true
        }
        VK_GAMEPAD_DPAD_LEFT | VK_GAMEPAD_DPAD_RIGHT | VK_GAMEPAD_LEFT_THUMBSTICK_LEFT | VK_GAMEPAD_LEFT_THUMBSTICK_RIGHT
        | VK_LEFT | VK_RIGHT => true,
        VK_GAMEPAD_DPAD_UP | VK_GAMEPAD_LEFT_THUMBSTICK_UP | VK_GAMEPAD_DPAD_DOWN | VK_GAMEPAD_LEFT_THUMBSTICK_DOWN => {
            shift_focus_vertically_in_overflow(
                &bar,
                key == VK_GAMEPAD_DPAD_DOWN || key == VK_GAMEPAD_LEFT_THUMBSTICK_DOWN,
                false,
            );
            true
        }
        VK_UP | VK_DOWN => {
            shift_focus_vertically_in_overflow(&bar, key == VK_DOWN, true);
            true
        }
        // `HandleTabKeyPressedInOverflow` is not ported: Tab follows normal tab navigation.
        VK_TAB => false,
        _ => false,
    };
    if handled {
        args.set_handled(true);
    }
}

// ---------------------------------------------------------------------------------------------
// Public surface

fn add_handler(
    bar: &Strong<DependencyObject>,
    event: u32,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    events::add_handler_record(bar, EventIndex(event), handler, ctx, release, false)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.CommandBar`.
pub struct CommandBar;

impl CommandBar {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COMMAND_BAR_VTABLE
    }

    /// Creates a CommandBar (`new CommandBar()`).
    pub fn create() -> Strong<DependencyObject> {
        create_command_bar(TypeIndex(TYPE_COMMANDBAR))
    }

    /// Whether `object` is a CommandBar.
    pub fn is_command_bar(object: &DependencyObject) -> bool {
        is_command_bar(object)
    }

    /// `PrimaryCommands` (a `DependencyObjectCollection` of command-bar elements).
    pub fn primary_commands(bar: &DependencyObject) -> Strong<DependencyObject> {
        primary_commands(bar).expect("CommandBar carries its PrimaryCommands collection")
    }

    /// `SecondaryCommands`.
    pub fn secondary_commands(bar: &DependencyObject) -> Strong<DependencyObject> {
        secondary_commands(bar).expect("CommandBar carries its SecondaryCommands collection")
    }

    /// The commands the bar shows inline now (primary commands minus those moved to the
    /// overflow).
    pub fn dynamic_primary_commands(bar: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        dynamic_primary(bar).map(|collection| elements(&collection)).unwrap_or_default()
    }

    /// The commands the overflow shows now (moved primary commands, the separator, then the
    /// secondary commands).
    pub fn dynamic_secondary_commands(bar: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        dynamic_secondary(bar).map(|collection| elements(&collection)).unwrap_or_default()
    }

    /// `IsOpen`.
    pub fn is_open(bar: &DependencyObject) -> bool {
        is_open(bar)
    }

    /// Sets `IsOpen`.
    pub fn set_is_open(bar: &DependencyObject, open: bool) -> Result<(), PropertyError> {
        super::AppBar::set_is_open(bar, open)
    }

    /// `ClosedDisplayMode`.
    pub fn closed_display_mode(bar: &DependencyObject) -> i64 {
        app_bar::closed_display_mode(bar)
    }

    /// Sets `ClosedDisplayMode`.
    pub fn set_closed_display_mode(bar: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        super::AppBar::set_closed_display_mode(bar, mode)
    }

    /// `IsDynamicOverflowEnabled` (default true).
    pub fn is_dynamic_overflow_enabled(bar: &DependencyObject) -> bool {
        bool_prop(bar, PROP_COMMANDBAR_ISDYNAMICOVERFLOWENABLED, true)
    }

    /// Sets `IsDynamicOverflowEnabled`.
    pub fn set_is_dynamic_overflow_enabled(bar: &DependencyObject, enabled: bool) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_COMMANDBAR_ISDYNAMICOVERFLOWENABLED), Value::Bool(enabled))
    }

    /// `OverflowButtonVisibility` (`OVERFLOW_BUTTON_VISIBILITY_*`).
    pub fn overflow_button_visibility(bar: &DependencyObject) -> i64 {
        enum_prop(bar, PROP_COMMANDBAR_OVERFLOWBUTTONVISIBILITY)
    }

    /// Sets `OverflowButtonVisibility`.
    pub fn set_overflow_button_visibility(bar: &DependencyObject, visibility: i64) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_COMMANDBAR_OVERFLOWBUTTONVISIBILITY), Value::Enum(visibility))
    }

    /// `DefaultLabelPosition` (`CommandBarDefaultLabelPosition`: 0 `Bottom`, 1 `Right`,
    /// 2 `Collapsed`).
    pub fn default_label_position(bar: &DependencyObject) -> i64 {
        default_label_position(bar)
    }

    /// Sets `DefaultLabelPosition`.
    pub fn set_default_label_position(bar: &DependencyObject, position: i64) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_COMMANDBAR_DEFAULTLABELPOSITION), Value::Enum(position))
    }

    /// `CommandBarTemplateSettings`.
    pub fn command_bar_template_settings(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        template_settings(bar)
    }

    /// The template's `OverflowPopup` part.
    pub fn overflow_popup(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        overflow_popup(bar)
    }

    /// `Opening += handler` (`AppBar.Opening`).
    pub fn add_opening_handler(bar: &Strong<DependencyObject>, handler: RoutedEventHandlerFn, ctx: *mut c_void) -> HandlerToken {
        add_handler(bar, uno_meta::tables::EVENT_APPBAR_OPENING, handler, ctx, None)
    }

    /// `Opened += handler`.
    pub fn add_opened_handler(bar: &Strong<DependencyObject>, handler: RoutedEventHandlerFn, ctx: *mut c_void) -> HandlerToken {
        add_handler(bar, uno_meta::tables::EVENT_APPBAR_OPENED, handler, ctx, None)
    }

    /// `Closing += handler`.
    pub fn add_closing_handler(bar: &Strong<DependencyObject>, handler: RoutedEventHandlerFn, ctx: *mut c_void) -> HandlerToken {
        add_handler(bar, uno_meta::tables::EVENT_APPBAR_CLOSING, handler, ctx, None)
    }

    /// `Closed += handler`.
    pub fn add_closed_handler(bar: &Strong<DependencyObject>, handler: RoutedEventHandlerFn, ctx: *mut c_void) -> HandlerToken {
        add_handler(bar, uno_meta::tables::EVENT_APPBAR_CLOSED, handler, ctx, None)
    }

    /// `DynamicOverflowItemsChanging += handler`; the args payload is
    /// [`DynamicOverflowItemsChangingEventArgs`].
    pub fn add_dynamic_overflow_items_changing_handler(
        bar: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
    ) -> HandlerToken {
        add_handler(bar, EVENT_COMMANDBAR_DYNAMICOVERFLOWITEMSCHANGING, handler, ctx, None)
    }

    /// Removes a handler added by one of the `add_*_handler` functions.
    pub fn remove_handler(bar: &DependencyObject, token: HandlerToken) {
        events::remove_handler_record(bar, token);
    }
}

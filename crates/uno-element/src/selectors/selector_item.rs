//! `Microsoft.UI.Xaml.Controls.Primitives.SelectorItem`: the base of `ListBoxItem`,
//! `ListViewItem` and `GridViewItem` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SelectorItem_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListBoxItem_Partial.cpp (pointer/focus handlers)
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBaseItem_Partial.cpp (states)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/SelectorItem.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.SelectorItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
//!
//! Ported:
//! - `IsSelected` (the only `SelectorItem` property), its container visual states and the
//!   notification to the parent `Selector` (`OnSelectorItemIsSelectedChanged`, Selector.cs:104).
//! - Pointer handlers (`ListBoxItem::OnPointerEntered/Exited/Pressed/Released/CaptureLost`,
//!   ListBoxItem_Partial.cpp:179-280): `IsPointerOver`/`m_bIsPressed`, focus on click and the
//!   parent selector's item-click selection.
//! - `OnRightTappedUnhandled` (`ListBoxItem_Partial.cpp:151-172`): a right tap (the touch hold
//!   gesture's follow-up) selects the item.
//! - `ListViewBaseItem::OnContextRequestedImpl`: the context flyout of the item or its list.
//! - `ChangeVisualState` (`ListBoxItem_Partial.cpp:393-490` for `ListBoxItem`; the
//!   `ListViewItemExpanded` Common/Disabled/MultiSelect/DataVirtualization/ReorderHint states
//!   from `ListViewBaseItem_Partial.cpp:2400-2500` for the list/grid items).
//!
//! Focus/selection states not present in the Fluent template resolve to `GoToState == false`,
//! exactly as WinUI's `GoToState` does for a missing state. Drag, reorder and the
//! `ListViewItemPresenter` chrome belong to the presenter; selection is reflected by
//! `IsSelected` and the visual state groups the template defines.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherQueueTimer;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_UNLOADED, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, PROP_CONTROL_ISENABLED,
    PROP_SELECTORITEM_ISSELECTED, PROP_UIELEMENT_VISIBILITY, TYPE_COMBOBOXITEM,
    TYPE_GRIDVIEWITEM, TYPE_LISTVIEWITEM, TYPE_SELECTORITEM,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::content_control::{
    CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set,
};
use crate::context_menu_processor::show_context_flyout;
use crate::control::{ControlData, ControlOverrides, control_drain_class_data, create_control_with};
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::keyboard::KeyRoutedEventArgs;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::selectors::list_view_base::ListViewBase;
use crate::selectors::selector::{self, SelectionModeKind};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// Per-item state (`m_bIsPressed`, `IsPointerOver`), in `ControlData::extra`.
#[derive(Default)]
struct SelectorItemData {
    pointer_over: bool,
    pressed: bool,
    /// ListViewBaseItem::m_pendingTapPointerIDs. A right press gives feedback only.
    pending_taps: Vec<PendingTap>,
    touch: Option<Box<TouchTimer>>,
    keyboard_pressed: bool,
    /// `ComboBoxItem.m_appearSelected`: a keyboard-navigated or search-result item shown
    /// selected without being the selection.
    appear_selected: Option<bool>,
}

/// The item keeps one dispatcher timer from its first touch until destruction.
/// Its integer callback context never points at the container.
struct TouchTimer {
    timer: DispatcherQueueTimer,
    key: usize,
    state: TouchState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TouchState {
    Idle,
    Waiting,
    Pressed,
    Released,
}

thread_local! {
    static NEXT_KEY: Cell<usize> = const { Cell::new(1) };
    static OWNERS: RefCell<HashMap<usize, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
}

impl TouchTimer {
    fn new(item: &DependencyObject) -> Self {
        let key = NEXT_KEY.with(|next| next.replace(next.get() + 1));
        OWNERS.with_borrow_mut(|owners| owners.insert(key, Weak::from_ref(item)));
        let timer = DispatcherQueueTimer::new();
        timer.set_is_repeating(false);
        timer.add_tick(touch_tick, std::ptr::without_provenance_mut(key));
        Self { timer, key, state: TouchState::Idle }
    }

    fn set(&mut self, state: TouchState) {
        let _ = self.timer.stop();
        self.state = state;
        let ms = match state {
            TouchState::Waiting => 100,
            TouchState::Released => 125,
            _ => return,
        };
        // DispatcherQueueTimer intervals are in 100 ns ticks.
        let _ = self.timer.set_interval(ms * 10_000);
        let _ = self.timer.start();
    }

    fn release(&mut self) {
        match self.state {
            TouchState::Waiting => self.set(TouchState::Released),
            TouchState::Pressed => self.set(TouchState::Idle),
            // Touch exit also follows release. Keep the short tap visible.
            TouchState::Released | TouchState::Idle => {}
        }
    }
}

impl Drop for TouchTimer {
    fn drop(&mut self) {
        let _ = OWNERS.try_with(|owners| owners.borrow_mut().remove(&self.key));
    }
}

extern "C" fn touch_tick(ctx: *mut c_void) {
    let Some(item) = OWNERS.with_borrow(|owners| owners.get(&(ctx as usize)).and_then(Weak::upgrade)) else {
        return;
    };
    with_data(&item, |data| {
        if let Some(touch) = &mut data.touch {
            touch.state = match touch.state {
                TouchState::Waiting => TouchState::Pressed,
                TouchState::Released => TouchState::Idle,
                state => state,
            };
        }
    });
    change_visual_state(&item, true);
}

struct PendingTap {
    id: i32,
    start: uno_types::Point,
    timestamp: u64,
}

impl SelectorItemData {
    fn touch_pressed(&self) -> bool {
        self.touch.as_ref().is_some_and(|t| matches!(t.state, TouchState::Pressed | TouchState::Released))
    }

    fn take_tap(&mut self, id: i32) -> Option<PendingTap> {
        let index = self.pending_taps.iter().position(|tap| tap.id == id)?;
        Some(self.pending_taps.swap_remove(index))
    }

    fn reset(&mut self) {
        self.pointer_over = false;
        self.pressed = false;
        self.keyboard_pressed = false;
        self.pending_taps.clear();
        if let Some(touch) = &mut self.touch {
            touch.set(TouchState::Idle);
        }
    }
}

pub(super) fn reset_interaction(item: &Strong<DependencyObject>) {
    if is_list_view_item(item) {
        with_data(item, SelectorItemData::reset);
        change_visual_state(item, false);
    }
}

static SELECTOR_ITEM_OVERRIDES: ControlOverrides = ControlOverrides {
    on_right_tapped_unhandled: Some(on_right_tapped_unhandled),
};

pub(crate) static SELECTOR_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SELECTORITEM),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_selector_item),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(selector_item_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    overrides: Some(&SELECTOR_ITEM_OVERRIDES),
    on_apply_template: Some(selector_item_on_apply_template),
    ..ClassVTable::EMPTY
};

fn create_selector_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_selector_item_derived(type_index, &SELECTOR_ITEM_VTABLE)
}

/// Allocates a `SelectorItem` subclass instance with `vtable` and installs its pointer/focus
/// class handlers.
pub(crate) fn create_selector_item_derived(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let item = create_control_with(type_index, vtable);
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(SelectorItemData::default()));
    });
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
    ] {
        add_handler_record(
            &item,
            EventIndex(event),
            handler,
            std::ptr::null_mut(),
            None,
            false,
        );
    }
    if is_list_view_item(&item) {
        for (event, handler) in [
            (EVENT_UIELEMENT_POINTERMOVED, on_pointer_moved as RoutedEventHandlerFn),
            (EVENT_FRAMEWORKELEMENT_UNLOADED, on_unloaded as RoutedEventHandlerFn),
            (EVENT_UIELEMENT_KEYDOWN, on_key as RoutedEventHandlerFn),
            (EVENT_UIELEMENT_KEYUP, on_key as RoutedEventHandlerFn),
        ] {
            // Always release Gamepad A, including an already handled KeyUp.
            let up = event == EVENT_UIELEMENT_KEYUP;
            add_handler_record(&item, EventIndex(event), handler,
                std::ptr::without_provenance_mut(usize::from(up)), None, up);
        }
    }
    item
}

fn with_data<R>(item: &DependencyObject, f: impl FnOnce(&mut SelectorItemData) -> R) -> Option<R> {
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra
            .as_mut()
            .and_then(|extra| extra.downcast_mut::<SelectorItemData>())
            .map(f)
    })
    .flatten()
}

/// Whether `object` is a `SelectorItem` (or derived).
pub(crate) fn is_selector_item(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_SELECTORITEM), object.type_index())
}

fn is_enabled(item: &DependencyObject) -> bool {
    matches!(item.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true))
}

fn is_selected(item: &DependencyObject) -> bool {
    matches!(item.get_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED)), Value::Bool(true))
}

/// `SelectorItem.IsSelected`.
pub fn get_is_selected(item: &DependencyObject) -> bool {
    is_selected(item)
}

/// Sets `SelectorItem.IsSelected` through the public property.
pub fn set_is_selected(item: &DependencyObject, selected: bool) -> Result<(), PropertyError> {
    item.set_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED), Value::Bool(selected))
}

fn is_list_view_item(item: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_LISTVIEWITEM), item.type_index())
        || is_assignable_from(TypeIndex(TYPE_GRIDVIEWITEM), item.type_index())
}

/// The item's pointer state `(pointer_over, pressed)` (the `ComboBoxItem` state walk reads it).
pub(crate) fn pointer_state(item: &DependencyObject) -> (bool, bool) {
    with_data(item, |data| (data.pointer_over, data.pressed)).unwrap_or((false, false))
}

/// `ComboBoxItem.OverrideSelectedVisualState` / `ClearSelectedVisualState`.
pub(crate) fn set_appear_selected(item: &DependencyObject, appear_selected: Option<bool>) {
    with_data(item, |data| data.appear_selected = appear_selected);
}

/// `ComboBoxItem.m_appearSelected`.
pub(crate) fn appear_selected(item: &DependencyObject) -> Option<bool> {
    with_data(item, |data| data.appear_selected).flatten()
}

/// VisualStatesHelper::GetValidVisualStatesListViewBaseItem. The template and
/// the presenter must see the same masked selection and interaction.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Interaction {
    Disabled,
    Rest,
    Over,
    Pressed,
}

pub(super) struct ListItemState {
    pub selected: bool,
    pub interaction: Interaction,
    pub indicator: bool,
    multi: bool,
}

pub(super) fn list_item_state(item: &DependencyObject) -> ListItemState {
    let list = selector::parent_selector(item);
    let mode = list.as_deref().map(selector::selection_mode).unwrap_or(SelectionModeKind::Single);
    let selectable = mode != SelectionModeKind::None;
    let (over, pressed) = with_data(item, |data| (
        data.pointer_over, data.pressed || data.touch_pressed() || data.keyboard_pressed,
    )).unwrap_or_default();
    let interaction = if !is_enabled(item) {
        Interaction::Disabled
    } else if !selectable && !list.as_deref().is_some_and(ListViewBase::is_item_click_enabled) {
        Interaction::Rest
    } else if pressed {
        Interaction::Pressed
    } else if over {
        Interaction::Over
    } else {
        Interaction::Rest
    };
    ListItemState {
        selected: selectable && is_selected(item),
        interaction,
        indicator: matches!(mode, SelectionModeKind::Single | SelectionModeKind::Extended),
        multi: mode == SelectionModeKind::Multiple
            && list.as_deref().is_some_and(ListViewBase::is_multi_select_check_box_enabled),
    }
}

/// `ChangeVisualState(useTransitions)` for the item. Public so tests and the item controls can
/// resync the template states after a property change.
pub fn change_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
    // `ComboBoxItem` has its own state walk (`ComboBoxItem.cs`).
    if is_assignable_from(TypeIndex(TYPE_COMBOBOXITEM), item.type_index()) {
        crate::dropdowns::combo_box_item::change_visual_state(item, use_transitions);
        return;
    }
    // The `ListViewItemPresenter` chrome paints the state fills from the item's state
    // (ListViewBaseItemChrome `GoToChromedState` -> `NWSetContentDirty`): re-record it.
    let root = crate::control::Control::template_root(item);
    if let Some(root) = &root {
        UIElement::invalidate_render(root);
    }
    let focused = crate::focus_manager::focus_state_of(item) != FocusState::Unfocused;
    let enabled = is_enabled(item);
    let focus = if !focused || !enabled {
        "Unfocused"
    } else if UIElement::focus_state(item) == FocusState::Pointer {
        "PointerFocused"
    } else {
        "Focused"
    };
    if is_list_view_item(item) {
        let state = list_item_state(item);
        if let Some(root) = root
            && root.type_index() == TypeIndex(uno_meta::tables::TYPE_LISTVIEWITEMPRESENTER)
        {
            if is_assignable_from(TypeIndex(TYPE_GRIDVIEWITEM), item.type_index()) {
                // Hover and selection both attach or detach a layer after the content.
                uno_props::visual_sync::mark_force(&root);
            }
            super::list_view_item_presenter::update_foreground(&root, &state);
        }
        let common = match (state.selected, state.interaction) {
            (true, Interaction::Pressed) => "PressedSelected",
            (true, Interaction::Over) => "PointerOverSelected",
            (true, _) => "Selected",
            (false, Interaction::Pressed) => "Pressed",
            (false, Interaction::Over) => "PointerOver",
            (false, _) => "Normal",
        };
        for name in [
            "DataAvailable",
            focus,
            if state.multi { "MultiSelectEnabled" } else { "MultiSelectDisabled" },
            if state.indicator { "SelectionIndicatorEnabled" } else { "SelectionIndicatorDisabled" },
            if enabled { "Enabled" } else { "Disabled" },
            common,
            "NoReorderHint",
            "NotDragging",
        ] {
            VisualStateManager::go_to_state(item, name, use_transitions);
        }
    } else {
        let selected = is_selected(item);
        let (pointer_over, pressed) = pointer_state(item);
        let parent = selector::parent_selector(item);
        // `ListBoxItem::ChangeVisualState` (ListBoxItem_Partial.cpp:393-490).
        let common = if !enabled {
            "Disabled"
        } else if pressed {
            "Pressed"
        } else if pointer_over {
            "PointerOver"
        } else {
            "Normal"
        };
        VisualStateManager::go_to_state(item, common, use_transitions);
        let selection = if selected {
            if !enabled {
                "SelectedDisabled"
            } else if pressed {
                "SelectedPressed"
            } else if pointer_over {
                "SelectedPointerOver"
            } else if parent
                .as_ref()
                .is_some_and(|selector| selector::get_is_selection_active(selector))
            {
                "Selected"
            } else {
                "SelectedUnfocused"
            }
        } else {
            "Unselected"
        };
        VisualStateManager::go_to_state(item, selection, use_transitions);
        VisualStateManager::go_to_state(item, focus, use_transitions);
    }
}

fn selector_item_on_apply_template(item: &Strong<DependencyObject>) {
    change_visual_state(item, false);
}

fn selector_item_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(item) = uno_base::Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_SELECTORITEM_ISSELECTED => {
            change_visual_state(&item, false);
            if let Value::Bool(selected) = change.new_value {
                selector::on_item_is_selected_changed(&item, selected);
            }
        }
        PROP_CONTROL_ISENABLED => {
            if !is_enabled(&item) {
                with_data(&item, SelectorItemData::reset);
            }
            change_visual_state(&item, true);
        }
        PROP_UIELEMENT_VISIBILITY => {
            if !matches!(
                item.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
                Value::Enum(0)
            ) {
                with_data(&item, SelectorItemData::reset);
            }
            change_visual_state(&item, true);
        }
        _ => {}
    }
}

fn modifiers_of(args: &RoutedEventArgs) -> u32 {
    args.payload::<PointerRoutedEventArgs>()
        .map_or(0, PointerRoutedEventArgs::key_modifiers)
}

extern "C" fn on_unloaded(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    if let Some(item) = Weak::from_ref(sender).upgrade() {
        reset_interaction(&item);
    }
}

const VK_GAMEPAD_A: u32 = 195;

// ListViewBaseItem_Partial.cpp:2057-2200. Space and Enter stay with the list.
extern "C" fn on_key(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if !args.payload::<KeyRoutedEventArgs>().is_some_and(|key| key.original_key() == VK_GAMEPAD_A) {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    let down = ctx.is_null();
    let was_pressed = with_data(sender, |data| std::mem::replace(&mut data.keyboard_pressed, down))
        .unwrap_or(false);
    if down != was_pressed {
        change_visual_state(&item, true);
    }
    if !args.handled() && is_enabled(sender) && (down || was_pressed) {
        args.set_handled(true);
        if !down {
            selector::on_item_clicked(&item, 0);
        }
    }
}

extern "C" fn on_pointer_entered(
    _: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if is_list_view_item(sender) && args.payload::<PointerRoutedEventArgs>()
        .is_some_and(|event| event.pointer().device_type == PointerDeviceType::Touch)
    {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    if is_enabled(sender) {
        with_data(sender, |data| data.pointer_over = true);
        change_visual_state(&item, true);
    }
}

extern "C" fn on_pointer_moved(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(event) = args.payload::<PointerRoutedEventArgs>() else { return };
    let point = event.current_point();
    if point.device_type == PointerDeviceType::Touch {
        with_data(sender, |data| {
            data.pending_taps.retain(|tap| tap.id != point.pointer_id
                || !uno_input::gesture::is_out_of_tap_range(tap.start, point.position));
        });
    } else if is_enabled(sender) && with_data(sender, |data| !data.pointer_over && !data.touch_pressed()) == Some(true) {
        on_pointer_entered(std::ptr::null_mut(), sender, args);
    }
}

fn end_pointer(sender: &DependencyObject, args: &RoutedEventArgs, lost: bool) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_data(sender, |data| {
        data.pointer_over = false;
        if let Some(event) = args.payload::<PointerRoutedEventArgs>() {
            let pointer = event.pointer();
            data.take_tap(pointer.pointer_id);
            if pointer.device_type == PointerDeviceType::Touch && let Some(touch) = &mut data.touch {
                if lost {
                    touch.set(TouchState::Idle);
                } else {
                    touch.release();
                }
                return;
            }
        }
        data.pressed = false;
    });
    change_visual_state(&item, true);
}

extern "C" fn on_pointer_exited(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    end_pointer(sender, args, false);
}

extern "C" fn on_pointer_capture_lost(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    end_pointer(sender, args, true);
}

extern "C" fn on_pointer_pressed(
    _: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    if !is_enabled(sender) {
        return;
    }
    if is_list_view_item(sender) {
        let Some(event) = args.payload::<PointerRoutedEventArgs>() else { return };
        let point = event.current_point();
        with_data(sender, |data| {
            let tap = if point.device_type == PointerDeviceType::Touch {
                data.pointer_over = false;
                let touch = data.touch.get_or_insert_with(|| Box::new(TouchTimer::new(sender)));
                touch.set(TouchState::Waiting);
                true
            } else {
                let right = point.properties.is_right_button_pressed || point.properties.is_barrel_button_pressed;
                let primary = point.properties.is_left_button_pressed || point.device_type == PointerDeviceType::Pen;
                data.pressed = primary || right;
                primary && !right
            };
            data.take_tap(point.pointer_id);
            if tap {
                data.pending_taps.push(PendingTap {
                    id: point.pointer_id,
                    start: point.position,
                    timestamp: point.timestamp as u64,
                });
            }
        });
    } else {
        with_data(sender, |data| data.pressed = true);
    }
    change_visual_state(&item, false);
}

extern "C" fn on_pointer_released(
    _: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    if !is_enabled(sender) {
        return;
    }
    let choose = if is_list_view_item(sender) {
        let Some(event) = args.payload::<PointerRoutedEventArgs>() else { return };
        let point = event.current_point();
        with_data(sender, |data| {
            let tap = data.take_tap(point.pointer_id);
            if point.device_type == PointerDeviceType::Touch {
                if let Some(touch) = &mut data.touch {
                    touch.release();
                }
                // PointerReleased precedes Tapped here. Use the recognizer's slop
                // and hold rules without delaying selection until the timer ticks.
                tap.is_some_and(|tap| {
                    !uno_input::gesture::is_out_of_tap_range(tap.start, point.position)
                        && !uno_input::gesture_recognizer::GestureRecognizer::is_hold(
                            point.pointer_id as u64, tap.timestamp, point.timestamp as u64,
                        )
                })
            } else {
                data.pressed = false;
                tap.is_some()
            }
        }).unwrap_or(false)
    } else {
        if with_data(sender, |data| std::mem::replace(&mut data.pressed, false)) != Some(true) {
            return;
        }
        true
    };
    change_visual_state(&item, true);
    if choose {
        UIElement::focus(&item, FocusState::Pointer);
        selector::on_item_clicked(&item, modifiers_of(args));
    }
}

extern "C" fn on_got_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = uno_base::Weak::from_ref(sender).upgrade() else {
        return;
    };
    selector::on_item_focused(&item, true);
    change_visual_state(&item, true);
}

extern "C" fn on_lost_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = uno_base::Weak::from_ref(sender).upgrade() else {
        return;
    };
    selector::on_item_focused(&item, false);
    change_visual_state(&item, true);
}

/// `ControlOverrides::OnRightTappedUnhandled` (`ListBoxItem_Partial.cpp:151-172`): a right tap
/// (the gesture a touch hold produces) selects the item.
fn on_right_tapped_unhandled(item: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    if args.handled() || !is_enabled(item) || is_list_view_item(item) {
        return;
    }
    UIElement::focus(item, FocusState::Pointer);
    selector::on_item_clicked(item, 0);
}

/// `ListViewBaseItem::OnContextRequestedImpl` (ListViewBaseItem_Partial.cpp:1252-1271): an item
/// without a flyout shows the one of its list, on itself.
pub(crate) fn on_context_requested(item: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    show_context_flyout(item, item, args);
    if !args.handled()
        && let Some(list) = selector::parent_selector(item)
    {
        show_context_flyout(item, &list, args);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.SelectorItem`; instances are
/// `Strong<DependencyObject>`.
pub struct SelectorItem;

impl SelectorItem {
    /// The class vtable, for base chaining by the item controls.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SELECTOR_ITEM_VTABLE
    }

    /// Creates a `SelectorItem` (abstract in the API model).
    pub fn create() -> Strong<DependencyObject> {
        create_selector_item(TypeIndex(TYPE_SELECTORITEM))
    }

    /// `SelectorItem.IsSelected`.
    pub fn is_selected(item: &DependencyObject) -> bool {
        get_is_selected(item)
    }

    /// Sets `SelectorItem.IsSelected`.
    pub fn set_is_selected(item: &DependencyObject, selected: bool) -> Result<(), PropertyError> {
        set_is_selected(item, selected)
    }
}

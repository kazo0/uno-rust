//! `Microsoft.UI.Xaml.Controls.FlipView`: the one-item-at-a-time selector with next/previous
//! navigation (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlipView_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/FlipView/FlipView.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/FlipView/FlipView.managed.cs
//! Implements: Microsoft.UI.Xaml.Controls.FlipView
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_FlipView.cs
//!
//! Ported (FlipView_Partial.cpp):
//! - `MoveNext`/`MovePrevious` (:116-188) and `UpdateSelectedIndex` (:226-239).
//! - `OnApplyTemplate` (:539-637): the `PreviousButtonHorizontal`/`NextButtonHorizontal`/
//!   `PreviousButtonVertical`/`NextButtonVertical` parts' `Click` and `PointerEntered`/
//!   `PointerExited` handlers, their default automation names, and `UpdateVisualState`.
//!   `InitializeScrollViewer` (:381-439): the `ScrollingHost` part's scroll modes follow the
//!   items host orientation, and its `SizeChanged` and `ViewChanged` are hooked.
//! - `OnScrollViewerViewChanged` (:441-537): a final view change (the end of a touch swipe
//!   through the ScrollViewer's direct-manipulation seam, or of any view change) selects the
//!   item nearest the offset (`offset / viewport`, or `ItemsPresenter::OffsetToIndex` on a
//!   virtualizing host).
//! - `OnPointerWheelChanged` (:639-735): one flip per wheel direction change or per pause of
//!   more than 200 ms; Ctrl+wheel is left alone.
//! - `OnPointerEntered`/`OnPointerMoved` (:737-794): mouse/pen shows the buttons and restarts
//!   the 3 s fade-out timer, touch hides them (`ResetButtonsFadeOutTimer`/
//!   `HideButtonsImmediately`, :1867-1927).
//! - Containers: `IsItemItsOwnContainerOverride`/`GetContainerForItemOverride` (:796-826),
//!   `PrepareContainerForItemOverride` (:1036-1067) sizes the `FlipViewItem` to the desired item
//!   size, `OnScrollingHostPartSizeChanged` (:1090-1138) re-sizes realised containers.
//! - `OnItemsChanged` (:837-905): the first item selects itself, a removal before the
//!   selection follows it, and a removal of the selected item keeps the previous index clamped
//!   to the new count; `OnItemsSourceChanged` (:907-934).
//! - `OnSelectedIndexChanged` (:1619-1729): an adjacent index with
//!   `UseTouchAnimationsForAllNavigation` animates the ScrollViewer to the new item, any other
//!   change jumps (`SetOffsetToSelectedIndex`, :979-1034: item-based offsets on a virtualizing
//!   host, pixel offsets otherwise); `SetFixOffsetTimer`/`FixOffset` (:1773-1831) re-sync the
//!   view after a resize.
//! - `ChangeVisualState` (:1219-1300): button visibilities from the selected index, item count
//!   and orientation; `Focused`/`PointerFocused`/`Unfocused`. `OnGotFocus`/`OnLostFocus`
//!   (:1429-1546) and `OnIsEnabledChanged` (:1731-1750).
//! - `GetPreviousAndNextButtons` (:1929-1963) for `FlipViewAutomationPeer`.
//!
//! The keyboard (Left/Right/Up/Down/Home/End/PageUp/PageDown) is `FlipViewItem::OnKeyDown`
//! (`flip_view_item.rs`). Not ported: the element sound service, gamepad focus engagement and
//! the localized automation names (the en-US strings are used).
//!
//! No borrow is held across a callback (ADR 0003): state is copied out of the registry before
//! any property write, ScrollViewer call or `SelectedIndex` change.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherTimer;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_FRAMEWORKELEMENT_SIZECHANGED, EVENT_SCROLLVIEWER_VIEWCHANGED,
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERENTERED,
    EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERWHEELCHANGED, PROP_CONTROL_ISENABLED, PROP_FLIPVIEW_USETOUCHANIMATIONSFORALLNAVIGATION,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSSTACKPANEL_ORIENTATION, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, PROP_SCROLLVIEWER_VIEWPORTHEIGHT,
    PROP_SCROLLVIEWER_VIEWPORTWIDTH, PROP_SELECTOR_SELECTEDINDEX, PROP_STACKPANEL_ORIENTATION,
    PROP_UIELEMENT_VISIBILITY, PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION, TYPE_FLIPVIEW,
    TYPE_FLIPVIEWITEM, TYPE_ITEMSSTACKPANEL, TYPE_STACKPANEL, TYPE_VIRTUALIZINGPANEL,
    TYPE_VIRTUALIZINGSTACKPANEL,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{
    ClassVTable, CollectionChange, DependencyObject, PropertyChange, PropertyError, StructValue,
    Value,
};

use crate::automation::automation_properties;
use crate::control::Control;
use crate::focus_events::FocusState;
use crate::item_collection::ItemCollection;
use crate::items_control::{ItemsControl, ItemsControlOverrides};
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::routed_event::{EventIndex, HandlerToken};
use crate::scrolling::{ScrollViewer, ScrollViewerViewChangedEventArgs};
use crate::selectors::flip_view_automation_peer;
use crate::selectors::flip_view_item::FlipViewItem;
use crate::selectors::selector::{self, SELECTOR_VTABLE};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `FLIP_VIEW_DISTINCT_SCROLL_WHEEL_DELAY_MS` (FlipView_Partial.h:10).
const SCROLL_WHEEL_DELAY_MS: i64 = 200;
/// `FLIP_VIEW_BUTTONS_SHOW_DURATION_MS` (FlipView_Partial.h:13).
const BUTTONS_SHOW_DURATION_MS: i64 = 3000;
const TICKS_PER_MILLISECOND: i64 = 10_000;
/// `ScrollMode.Disabled` / `ScrollMode.Enabled`.
const SCROLL_MODE_DISABLED: i64 = 0;
const SCROLL_MODE_ENABLED: i64 = 1;
/// `Orientation.Vertical`.
const ORIENTATION_VERTICAL: i64 = 0;

/// The four navigation button parts, in `OnApplyTemplate` order.
const BUTTON_PARTS: [&str; 4] = [
    "PreviousButtonHorizontal",
    "NextButtonHorizontal",
    "PreviousButtonVertical",
    "NextButtonVertical",
];
const PREVIOUS_HORIZONTAL: usize = 0;
const NEXT_HORIZONTAL: usize = 1;
const PREVIOUS_VERTICAL: usize = 2;
const NEXT_VERTICAL: usize = 3;

/// Per-FlipView state (`m_*` members of FlipView_Partial.h), keyed by the control's identity.
struct FlipViewState {
    link: u64,
    weak: Weak<DependencyObject>,
    scroll_viewer: Option<(Weak<DependencyObject>, [HandlerToken; 2])>,
    buttons: [Option<(Weak<DependencyObject>, [HandlerToken; 3])>; 4],
    show_navigation_buttons: bool,
    keep_navigation_buttons_visible: bool,
    should_show_focus_rect: bool,
    animate_new_index: bool,
    skip_animation_once: bool,
    items_are_sized: bool,
    /// The `SelectedIndex` seen by the last `OnSelectedIndexChanged`.
    last_index: i32,
    /// `SelectedIndex` captured before the base `OnItemsChanged` ran.
    index_before_items_changed: i32,
    last_scroll_wheel_delta: i32,
    /// Microseconds (the pointer point's timestamp).
    last_scroll_wheel_time: Option<i64>,
    fade_out_timer: Option<Rc<DispatcherTimer>>,
    fix_offset_timer: Option<Rc<DispatcherTimer>>,
}

thread_local! {
    static FLIP_VIEWS: RefCell<Vec<FlipViewState>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn link_ctx(link: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(link as usize)
}

fn with_state<R>(control: &DependencyObject, f: impl FnOnce(&mut FlipViewState) -> R) -> Option<R> {
    FLIP_VIEWS.with(|list| {
        let mut list = list.borrow_mut();
        list.retain(|entry| entry.weak.upgrade().is_some());
        list.iter_mut()
            .find(|entry| entry.weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, control)))
            .map(f)
    })
}

fn control_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let link = ctx.addr() as u64;
    FLIP_VIEWS.with(|list| {
        list.borrow()
            .iter()
            .find(|state| state.link == link)
            .and_then(|state| state.weak.upgrade())
    })
}

static FLIP_VIEW_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    get_container_for_item_override: Some(get_container_for_item),
    is_item_its_own_container_override: Some(is_item_its_own_container),
    prepare_container_for_item_override: Some(prepare_container),
    on_items_changed: Some(before_items_changed),
    ..ItemsControlOverrides::NONE
};

pub(crate) static FLIP_VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLIPVIEW),
    base: Some(&SELECTOR_VTABLE),
    create: Some(create_flip_view),
    validate_set: SELECTOR_VTABLE.validate_set,
    on_property_changed: Some(flip_view_property_changed),
    for_each_child: SELECTOR_VTABLE.for_each_child,
    drain_class_data: SELECTOR_VTABLE.drain_class_data,
    overrides: Some(&FLIP_VIEW_OVERRIDES),
    on_apply_template: Some(flip_view_on_apply_template),
    on_create_automation_peer: Some(flip_view_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_flip_view(type_index: TypeIndex) -> Strong<DependencyObject> {
    let control = selector::create_selector_derived(type_index, &FLIP_VIEW_VTABLE);
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    FLIP_VIEWS.with(|list| {
        list.borrow_mut().push(FlipViewState {
            link,
            weak: control.downgrade(),
            scroll_viewer: None,
            buttons: [None, None, None, None],
            show_navigation_buttons: false,
            keep_navigation_buttons_visible: false,
            should_show_focus_rect: false,
            animate_new_index: false,
            skip_animation_once: false,
            items_are_sized: false,
            last_index: -1,
            index_before_items_changed: -1,
            last_scroll_wheel_delta: 0,
            last_scroll_wheel_time: None,
            fade_out_timer: None,
            fix_offset_timer: None,
        });
    });
    // Registered after `Selector`'s own items observer, so it runs once the base
    // `OnItemsChanged` processing has settled the selection.
    ItemCollection::add_vector_changed(&ItemsControl::items(&control), after_items_changed, link_ctx(link));
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERWHEELCHANGED, on_pointer_wheel_changed as crate::routed_event::RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered),
        (EVENT_UIELEMENT_POINTERMOVED, on_pointer_moved),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus),
    ] {
        UIElement::add_handler(&control, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    control
}

fn is_item_its_own_container(_control: &Strong<DependencyObject>, item: &Value) -> bool {
    matches!(item, Value::Object(object) if is_assignable_from(TypeIndex(TYPE_FLIPVIEWITEM), object.type_index()))
}

fn get_container_for_item(_control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FlipViewItem::create()
}

fn margin_of(element: &DependencyObject) -> (f64, f64) {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(margin)) => (margin.left + margin.right, margin.top + margin.bottom),
        _ => (0.0, 0.0),
    }
}

/// Sizes a container to the desired item size less its margin (`PrepareContainerForItemOverride`
/// :1036-1067, `OnScrollingHostPartSizeChanged` :1090-1138).
fn size_container(control: &DependencyObject, container: &DependencyObject) {
    let (horizontal, vertical) = margin_of(container);
    let width = desired_item_width(control) - horizontal;
    let height = desired_item_height(control) - vertical;
    if width.is_finite() && width >= 0.0 {
        let _ = container.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width));
    }
    if height.is_finite() && height >= 0.0 {
        let _ = container.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(height));
    }
}

fn prepare_container(control: &Strong<DependencyObject>, container: &Strong<DependencyObject>, item: &Value) {
    ItemsControl::prepare_container_for_item_override_default(control, container, item);
    selector::prepare_selector_container(control, container, item);
    size_container(control, container);
}

fn scroll_viewer_of(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_state(control, |state| state.scroll_viewer.as_ref().and_then(|(sv, _)| sv.upgrade())).flatten()
}

fn button_of(control: &DependencyObject, index: usize) -> Option<Strong<DependencyObject>> {
    with_state(control, |state| state.buttons[index].as_ref().and_then(|(button, _)| button.upgrade())).flatten()
}

fn f64_of(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => f64::NAN,
    }
}

/// `GetItemsHostOrientations`: the physical orientation of the items host panel. A host with no
/// orientation (or no host yet) is horizontal, the orientation of the Fluent FlipView's
/// `VirtualizingStackPanel` (Uno's FlipView.cs pins the same).
fn is_vertical(control: &DependencyObject) -> bool {
    let Some(panel) = ItemsControl::items_panel_root(control) else {
        return false;
    };
    let ty = panel.type_index();
    let property = if is_assignable_from(TypeIndex(TYPE_STACKPANEL), ty) {
        PROP_STACKPANEL_ORIENTATION
    } else if is_assignable_from(TypeIndex(TYPE_VIRTUALIZINGSTACKPANEL), ty) {
        PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION
    } else if is_assignable_from(TypeIndex(TYPE_ITEMSSTACKPANEL), ty) {
        PROP_ITEMSSTACKPANEL_ORIENTATION
    } else {
        return false;
    };
    matches!(panel.get_value(PropertyIndex(property)), Value::Enum(ORIENTATION_VERTICAL))
}

/// `VirtualizingStackPanel::GetIsVirtualizing` for the items host.
fn is_virtualizing(control: &DependencyObject) -> bool {
    ItemsControl::items_panel_root(control)
        .is_some_and(|panel| is_assignable_from(TypeIndex(TYPE_VIRTUALIZINGPANEL), panel.type_index()))
}

/// `GetDesiredItemWidth` (:1302-1338): the ScrollingHost's (or the FlipView's) actual width,
/// falling back to `Width` before the first layout.
fn desired_item_width(control: &DependencyObject) -> f64 {
    let actual = match scroll_viewer_of(control) {
        Some(sv) => f64::from(UIElement::render_size(&sv).width),
        None => f64::from(UIElement::render_size(control).width),
    };
    if actual > 0.0 { actual } else { f64_of(control, PROP_FRAMEWORKELEMENT_WIDTH) }
}

/// `GetDesiredItemHeight` (:1340-1376).
fn desired_item_height(control: &DependencyObject) -> f64 {
    let actual = match scroll_viewer_of(control) {
        Some(sv) => f64::from(UIElement::render_size(&sv).height),
        None => f64::from(UIElement::render_size(control).height),
    };
    if actual > 0.0 { actual } else { f64_of(control, PROP_FRAMEWORKELEMENT_HEIGHT) }
}

/// `ItemsPresenter::IndexToOffset` (ItemsPresenter_Partial.h:353): item-based offsets count the
/// header and footer logical items.
fn index_to_offset(index: i32) -> f64 {
    if index >= 0 { f64::from(index) + 2.0 } else { 0.0 }
}

/// `ItemsPresenter::OffsetToIndex` (ItemsPresenter_Partial.h:348).
fn offset_to_index(offset: f64) -> f64 {
    (offset - 2.0).max(0.0)
}

fn item_count(control: &DependencyObject) -> i32 {
    ItemCollection::size(&ItemsControl::items(control)) as i32
}

/// `SetOffsetToSelectedIndex` (:979-1034).
fn set_offset_to_selected_index(control: &DependencyObject) {
    let index = selector::selected_index(control);
    if index < 0 {
        return;
    }
    let vertical = is_vertical(control);
    let offset = if is_virtualizing(control) {
        index_to_offset(index)
    } else if vertical {
        desired_item_height(control) * f64::from(index)
    } else {
        desired_item_width(control) * f64::from(index)
    };
    let Some(sv) = scroll_viewer_of(control) else {
        return;
    };
    if !offset.is_finite() {
        return;
    }
    let _ = if vertical {
        ScrollViewer::scroll_to_vertical_offset(&sv, offset)
    } else {
        ScrollViewer::scroll_to_horizontal_offset(&sv, offset)
    };
    ScrollViewer::invalidate_scroll_info(&sv);
}

/// `MoveNext` (:116-155). Returns whether the selection moved.
pub fn move_next(control: &Strong<DependencyObject>) -> bool {
    let count = item_count(control);
    let mut index = selector::selected_index(control);
    let moved = index < count - 1;
    index = if moved { index + 1 } else { count - 1 };
    update_selected_index(control, index);
    moved
}

/// `MovePrevious` (:157-187). Returns whether the selection moved.
pub fn move_previous(control: &Strong<DependencyObject>) -> bool {
    let mut index = selector::selected_index(control);
    let moved = index > 0;
    if moved {
        index -= 1;
    }
    update_selected_index(control, index);
    moved
}

/// `UpdateSelectedIndex` (:226-239): selects `index` and focuses its container with pointer
/// focus.
fn update_selected_index(control: &Strong<DependencyObject>, index: i32) {
    let _ = selector::set_selected_index(control, index);
    focus_item(control, index, FocusState::Pointer);
}

/// `SetFocusedItem(index, shouldScrollIntoView=false, forceFocus=true, focusState)`: focuses the
/// realised container of `index`.
pub(crate) fn focus_item(control: &DependencyObject, index: i32, focus_state: FocusState) {
    if index < 0 {
        return;
    }
    if let Some(container) = ItemsControl::container_from_index(control, index as u32) {
        UIElement::focus(&container, focus_state);
    }
}

/// `OnApplyTemplate` (:539-637).
fn flip_view_on_apply_template(control: &Strong<DependencyObject>) {
    if let Some(base) = SELECTOR_VTABLE.on_apply_template {
        base(control);
    }
    unhook_template(control);
    let Some(link) = with_state(control, |state| state.link) else {
        return;
    };
    let ctx = link_ctx(link);
    for (index, part) in BUTTON_PARTS.iter().enumerate() {
        let Some(button) = Control::get_template_child(control, part) else {
            continue;
        };
        if !is_assignable_from(TypeIndex(uno_meta::tables::TYPE_BUTTONBASE), button.type_index()) {
            continue;
        }
        let click = if index % 2 == 0 { on_previous_button_click } else { on_next_button_click };
        let tokens = [
            UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), click, ctx, None, false),
            UIElement::add_handler(&button, EventIndex(EVENT_UIELEMENT_POINTERENTERED), on_pointer_entered_navigation_buttons, ctx, None, false),
            UIElement::add_handler(&button, EventIndex(EVENT_UIELEMENT_POINTEREXITED), on_pointer_exited_navigation_buttons, ctx, None, false),
        ];
        // `UIA_FLIPVIEW_PREVIOUS` / `UIA_FLIPVIEW_NEXT` when the template names nothing.
        if automation_properties::get_name(&button).is_empty() {
            let _ = automation_properties::set_name(&button, if index % 2 == 0 { "Previous" } else { "Next" });
        }
        with_state(control, |state| state.buttons[index] = Some((button.downgrade(), tokens)));
    }
    initialize_scroll_viewer(control, ctx);
    update_visual_state(control, false);
}

/// `UnhookTemplate` (:241-299).
fn unhook_template(control: &DependencyObject) {
    let (sv, buttons) = with_state(control, |state| {
        (state.scroll_viewer.take(), std::mem::take(&mut state.buttons))
    })
    .unwrap_or((None, [None, None, None, None]));
    if let Some((sv, tokens)) = sv
        && let Some(sv) = sv.upgrade()
    {
        for token in tokens {
            UIElement::remove_handler(&sv, token);
        }
    }
    for (button, tokens) in buttons.into_iter().flatten() {
        if let Some(button) = button.upgrade() {
            for token in tokens {
                UIElement::remove_handler(&button, token);
            }
        }
    }
}

/// `InitializeScrollViewer` (:381-439).
fn initialize_scroll_viewer(control: &Strong<DependencyObject>, ctx: *mut c_void) {
    let Some(sv) = Control::get_template_child(control, "ScrollingHost") else {
        return;
    };
    if !is_assignable_from(TypeIndex(uno_meta::tables::TYPE_SCROLLVIEWER), sv.type_index()) {
        return;
    }
    let (horizontal, vertical) = if is_vertical(control) {
        (SCROLL_MODE_DISABLED, SCROLL_MODE_ENABLED)
    } else {
        (SCROLL_MODE_ENABLED, SCROLL_MODE_DISABLED)
    };
    let _ = sv.set_value(PropertyIndex(PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE), Value::Enum(horizontal));
    let _ = sv.set_value(PropertyIndex(PROP_SCROLLVIEWER_VERTICALSCROLLMODE), Value::Enum(vertical));
    let tokens = [
        UIElement::add_handler(&sv, EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED), on_scrolling_host_size_changed, ctx, None, false),
        UIElement::add_handler(&sv, EventIndex(EVENT_SCROLLVIEWER_VIEWCHANGED), on_scroll_viewer_view_changed, ctx, None, false),
    ];
    with_state(control, |state| state.scroll_viewer = Some((sv.downgrade(), tokens)));
}

extern "C" fn on_scrolling_host_size_changed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = control_for(ctx) else {
        return;
    };
    for index in 0..item_count(&control).max(0) as u32 {
        if let Some(container) = ItemsControl::container_from_index(&control, index) {
            size_container(&control, &container);
        }
    }
    with_state(&control, |state| state.items_are_sized = true);
    set_fix_offset_timer(&control);
}

/// `SetFixOffsetTimer` (:1773-1810): re-sync the view with `SelectedIndex` on the next tick.
fn set_fix_offset_timer(control: &DependencyObject) {
    let Some(link) = with_state(control, |state| state.link) else {
        return;
    };
    let timer = with_state(control, |state| state.fix_offset_timer.clone()).flatten();
    let timer = match timer {
        Some(timer) => {
            let _ = timer.stop();
            timer
        }
        None => {
            let timer = Rc::new(DispatcherTimer::new());
            timer.add_tick(on_fix_offset_tick, link_ctx(link));
            let _ = timer.set_interval(0);
            with_state(control, |state| state.fix_offset_timer = Some(Rc::clone(&timer)));
            timer
        }
    };
    let _ = timer.start();
}

/// `FixOffset` (:1812-1831).
extern "C" fn on_fix_offset_tick(ctx: *mut c_void) {
    let Some(control) = control_for(ctx) else {
        return;
    };
    if let Some(timer) = with_state(&control, |state| state.fix_offset_timer.clone()).flatten() {
        let _ = timer.stop();
    }
    let in_manipulation = scroll_viewer_of(&control).is_some_and(|sv| ScrollViewer::is_in_manipulation(&sv));
    if in_manipulation {
        set_fix_offset_timer(&control);
    } else {
        set_offset_to_selected_index(&control);
    }
}

fn fix_offset_pending(control: &DependencyObject) -> bool {
    with_state(control, |state| state.fix_offset_timer.as_ref().is_some_and(|timer| timer.is_enabled()))
        .unwrap_or(false)
}

/// `OnScrollViewerViewChanged` (:441-537).
extern "C" fn on_scroll_viewer_view_changed(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let intermediate = args
        .payload::<ScrollViewerViewChangedEventArgs>()
        .is_none_or(|args| args.is_intermediate);
    if intermediate {
        return;
    }
    let Some(control) = control_for(ctx) else {
        return;
    };
    let sized = with_state(&control, |state| state.items_are_sized).unwrap_or(false);
    let Some(sv) = scroll_viewer_of(&control) else {
        return;
    };
    if !sized || item_count(&control) == 0 {
        return;
    }
    let (offset, viewport) = if is_vertical(&control) {
        (ScrollViewer::vertical_offset(&sv), f64_of(&sv, PROP_SCROLLVIEWER_VIEWPORTHEIGHT))
    } else {
        (ScrollViewer::horizontal_offset(&sv), f64_of(&sv, PROP_SCROLLVIEWER_VIEWPORTWIDTH))
    };
    if viewport.is_nan() || viewport <= 0.0 {
        return;
    }
    let animating = with_state(&control, |state| state.animate_new_index).unwrap_or(false);
    if animating {
        // The animation reached the new item; the index is already right.
        with_state(&control, |state| state.animate_new_index = false);
        return;
    }
    if fix_offset_pending(&control) {
        return;
    }
    let raw = if is_virtualizing(&control) { offset_to_index(offset) } else { offset / viewport };
    let index = raw.round() as i32;
    with_state(&control, |state| state.skip_animation_once = true);
    if index != selector::selected_index(&control) {
        let _ = selector::set_selected_index(&control, index);
    }
    // The view snaps to the (possibly unchanged) selected item, as the ScrollViewer's
    // mandatory single snap points do in WinUI.
    set_offset_to_selected_index(&control);
    with_state(&control, |state| state.skip_animation_once = false);
}

extern "C" fn on_previous_button_click(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(control) = control_for(ctx) {
        move_previous(&control);
        reset_buttons_fade_out_timer(&control);
    }
}

extern "C" fn on_next_button_click(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(control) = control_for(ctx) {
        move_next(&control);
        reset_buttons_fade_out_timer(&control);
    }
}

/// `OnPointerEnteredNavigationButtons` (:1169-1181).
extern "C" fn on_pointer_entered_navigation_buttons(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(control) = control_for(ctx) {
        with_state(&control, |state| {
            state.show_navigation_buttons = true;
            state.keep_navigation_buttons_visible = true;
        });
        update_visual_state(&control, true);
    }
}

/// `OnPointerExitedNavigationButtons` (:1183-1194).
extern "C" fn on_pointer_exited_navigation_buttons(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(control) = control_for(ctx) {
        with_state(&control, |state| state.keep_navigation_buttons_visible = false);
        reset_buttons_fade_out_timer(&control);
    }
}

fn device_type(args: &RoutedEventArgs) -> PointerDeviceType {
    args.payload::<PointerRoutedEventArgs>()
        .map_or(PointerDeviceType::Touch, |args| args.pointer().pointer_device_type())
}

/// `OnPointerEntered` (:737-765).
extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if device_type(args) == PointerDeviceType::Touch {
        hide_buttons_immediately(&control);
    } else {
        reset_buttons_fade_out_timer(&control);
    }
}

/// `OnPointerMoved` (:767-794).
extern "C" fn on_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if device_type(args) != PointerDeviceType::Touch {
        reset_buttons_fade_out_timer(&control);
    }
}

/// `OnPointerWheelChanged` (:639-735).
extern "C" fn on_pointer_wheel_changed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>() else {
        return;
    };
    if pointer.key_modifiers() & crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL != 0 {
        return;
    }
    let point = pointer.current_point();
    let delta = point.properties.mouse_wheel_delta;
    let now = point.timestamp;
    let (last_delta, last_time) = with_state(&control, |state| (state.last_scroll_wheel_delta, state.last_scroll_wheel_time))
        .unwrap_or((0, None));
    let direction_change = (delta < 0 && last_delta >= 0) || (delta > 0 && last_delta <= 0);
    let paused = last_time.is_none_or(|last| (now - last) / 1000 > SCROLL_WHEEL_DELAY_MS);
    let can_flip = direction_change || paused;
    // The time of every wheel delta is recorded, flip or not, so one touch pad flick spread over
    // several seconds triggers one flip.
    with_state(&control, |state| state.last_scroll_wheel_time = Some(now));
    if can_flip {
        let moved = if delta < 0 { move_next(&control) } else { move_previous(&control) };
        if moved {
            with_state(&control, |state| state.last_scroll_wheel_delta = delta);
            args.set_handled(true);
        }
        // At the first/last item the wheel is left unhandled so it chains to a parent scroller.
    } else {
        args.set_handled(true);
    }
}

fn has_focus(control: &DependencyObject) -> bool {
    let Some(focused) = crate::focus_manager::focused_element_for(control) else {
        return false;
    };
    let mut current = Some(focused);
    while let Some(element) = current {
        if std::ptr::eq(&*element, control) {
            return true;
        }
        current = element.parent();
    }
    false
}

/// `OnGotFocus` (:1429-1511).
extern "C" fn on_got_focus(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if !has_focus(&control) {
        return;
    }
    let Some(source) = args.original_source().cloned() else {
        return;
    };
    let keyboard = crate::focus_manager::focus_state_of(&source) == FocusState::Keyboard;
    with_state(&control, |state| state.should_show_focus_rect = keyboard);
    if keyboard {
        reset_buttons_fade_out_timer(&control);
    }
    if std::ptr::eq(&*source, &*control) {
        // Focus on the FlipView itself moves to an item.
        let index = selector::selected_index(&control).max(0);
        focus_item(&control, index, FocusState::Programmatic);
    }
    update_visual_state(&control, true);
}

/// `OnLostFocus` (:1513-1546).
extern "C" fn on_lost_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if !has_focus(&control) {
        with_state(&control, |state| state.should_show_focus_rect = false);
        update_visual_state(&control, true);
    }
}

/// `EnsureButtonsFadeOutTimer` + `ResetButtonsFadeOutTimer` (:1833-1890).
fn reset_buttons_fade_out_timer(control: &DependencyObject) {
    let Some(link) = with_state(control, |state| state.link) else {
        return;
    };
    let showing = with_state(control, |state| state.show_navigation_buttons).unwrap_or(false);
    if !showing {
        let missing = with_state(control, |state| state.fade_out_timer.is_none()).unwrap_or(false);
        if missing {
            let timer = Rc::new(DispatcherTimer::new());
            timer.add_tick(on_buttons_fade_out_tick, link_ctx(link));
            let _ = timer.set_interval(BUTTONS_SHOW_DURATION_MS * TICKS_PER_MILLISECOND);
            with_state(control, |state| state.fade_out_timer = Some(timer));
        }
        with_state(control, |state| state.show_navigation_buttons = true);
        update_visual_state(control, true);
    }
    if let Some(timer) = with_state(control, |state| state.fade_out_timer.clone()).flatten() {
        let _ = timer.stop();
        let _ = timer.start();
    }
}

/// `HideButtonsImmediately` (:1892-1914).
fn hide_buttons_immediately(control: &DependencyObject) {
    let (showing, keep, timer) = with_state(control, |state| {
        (state.show_navigation_buttons, state.keep_navigation_buttons_visible, state.fade_out_timer.clone())
    })
    .unwrap_or((false, false, None));
    if !showing {
        return;
    }
    if let Some(timer) = timer {
        let _ = timer.stop();
    }
    if !keep {
        with_state(control, |state| state.show_navigation_buttons = false);
        update_visual_state(control, true);
    }
}

/// `ButtonsFadeOutTimerTickHandler` (:1916-1927).
extern "C" fn on_buttons_fade_out_tick(ctx: *mut c_void) {
    if let Some(control) = control_for(ctx) {
        hide_buttons_immediately(&control);
    }
}

/// `UpdateVisualState` -> `ChangeVisualState` (:1219-1300).
fn update_visual_state(control: &DependencyObject, use_transitions: bool) {
    let count = item_count(control);
    let index = selector::selected_index(control);
    let nothing_previous = index == 0 || count <= 1;
    let nothing_next = index == count - 1 || count <= 1;
    let vertical = is_vertical(control);
    let (show, focus_rect) = with_state(control, |state| (state.show_navigation_buttons, state.should_show_focus_rect))
        .unwrap_or((false, false));
    let collapsed = [
        !show || nothing_previous || vertical,
        !show || nothing_next || vertical,
        !show || nothing_previous || !vertical,
        !show || nothing_next || !vertical,
    ];
    for (part, collapsed) in collapsed.into_iter().enumerate() {
        if let Some(button) = button_of(control, part) {
            let visibility = Value::Enum(if collapsed { 1 } else { 0 });
            if button.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)) != visibility {
                let _ = button.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), visibility);
            }
        }
    }
    let Some(control) = Weak::from_ref(control).upgrade() else {
        return;
    };
    let state = if has_focus(&control) {
        if focus_rect { "Focused" } else { "PointerFocused" }
    } else {
        "Unfocused"
    };
    VisualStateManager::go_to_state(&control, state, use_transitions);
}

/// The ItemsControl `OnItemsChanged` override slot: runs before the base processing, so it
/// records the `SelectedIndex` the base processing starts from.
fn before_items_changed(control: &Strong<DependencyObject>, _change: CollectionChange, _index: u32) {
    let index = selector::selected_index(control);
    with_state(control, |state| state.index_before_items_changed = index);
}

/// `OnItemsChanged` (:837-905), after the base (`Selector`) processing.
extern "C" fn after_items_changed(ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    let Some(control) = control_for(ctx) else {
        return;
    };
    let previous = with_state(&control, |state| state.index_before_items_changed).unwrap_or(-1);
    let current = selector::selected_index(&control);
    let saved_skip = with_state(&control, |state| state.skip_animation_once).unwrap_or(false);
    if previous < 0 || previous != current {
        let count = item_count(&control);
        let mut new_index = -1;
        if count > 0 {
            new_index = if previous < 0 && current < 0 {
                // The first items select the first item.
                0
            } else if previous < 0 || (current >= 0 && current < previous) {
                // A removal before the previously selected item: follow it.
                current
            } else {
                previous
            };
            new_index = new_index.min(count - 1);
        }
        with_state(&control, |state| state.skip_animation_once = true);
        if new_index != current {
            let _ = selector::set_selected_index(&control, new_index);
        }
    }
    let animating = with_state(&control, |state| state.animate_new_index).unwrap_or(false);
    if !animating {
        set_offset_to_selected_index(&control);
    }
    with_state(&control, |state| {
        state.skip_animation_once = saved_skip;
        state.index_before_items_changed = selector::selected_index(&control);
    });
    update_visual_state(&control, true);
}

/// `OnSelectedIndexChanged` (:1619-1729).
fn on_selected_index_changed(control: &Strong<DependencyObject>, old_index: i32, new_index: i32) {
    let use_animation = matches!(
        control.get_value(PropertyIndex(PROP_FLIPVIEW_USETOUCHANIMATIONSFORALLNAVIGATION)),
        Value::Bool(true)
    );
    let skip = with_state(control, |state| state.skip_animation_once).unwrap_or(false);
    let sized = with_state(control, |state| state.items_are_sized).unwrap_or(false);
    let sv = scroll_viewer_of(control);
    let adjacent = old_index == new_index + 1 || old_index == new_index - 1;
    if adjacent && sized && use_animation && !skip && old_index != -1 && new_index != -1
        && let Some(sv) = sv
    {
        // Animate the ScrollViewer to the new item (`BringIntoViewport`, animated).
        let vertical = is_vertical(control);
        let offset = if is_virtualizing(control) {
            index_to_offset(new_index)
        } else if vertical {
            desired_item_height(control) * f64::from(new_index)
        } else {
            desired_item_width(control) * f64::from(new_index)
        };
        if let Some(timer) = with_state(control, |state| state.fix_offset_timer.clone()).flatten() {
            let _ = timer.stop();
        }
        with_state(control, |state| state.animate_new_index = true);
        let (horizontal, vertical_offset) = if vertical { (None, Some(offset)) } else { (Some(offset), None) };
        let _ = ScrollViewer::change_view_with_animation(&sv, horizontal, vertical_offset, None, false);
    } else {
        let animating = with_state(control, |state| std::mem::replace(&mut state.animate_new_index, false)).unwrap_or(false);
        if animating {
            // A new index during an animated view change: re-sync after the animation.
            set_fix_offset_timer(control);
        } else {
            set_offset_to_selected_index(control);
        }
    }
    with_state(control, |state| state.skip_animation_once = false);
}

fn flip_view_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(hook) = SELECTOR_VTABLE.on_property_changed {
        hook(object, change);
    }
    let Some(control) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_SELECTOR_SELECTEDINDEX => {
            // React to the effective index once the selection engine settled (an out-of-range
            // write it reverted changes nothing).
            let current = selector::selected_index(&control);
            let Some(last) = with_state(&control, |state| std::mem::replace(&mut state.last_index, current)) else {
                return;
            };
            if last != current {
                on_selected_index_changed(&control, last, current);
                update_visual_state(&control, true);
            }
        }
        PROP_CONTROL_ISENABLED => {
            // `OnIsEnabledChanged` (:1731-1750).
            if !matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true)) {
                with_state(&control, |state| state.should_show_focus_rect = false);
                hide_buttons_immediately(&control);
            }
            update_visual_state(&control, true);
        }
        PROP_UIELEMENT_VISIBILITY => {
            // `OnVisibilityChanged` (:1752-1771).
            if !matches!(control.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(0)) {
                hide_buttons_immediately(&control);
            }
        }
        _ => {}
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.FlipView`; instances are
/// `Strong<DependencyObject>`.
pub struct FlipView;

impl FlipView {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FLIP_VIEW_VTABLE
    }

    /// Creates an empty `FlipView`.
    pub fn create() -> Strong<DependencyObject> {
        create_flip_view(TypeIndex(TYPE_FLIPVIEW))
    }

    /// `FlipView.UseTouchAnimationsForAllNavigation` (default `true`).
    pub fn use_touch_animations_for_all_navigation(control: &DependencyObject) -> bool {
        matches!(
            control.get_value(PropertyIndex(PROP_FLIPVIEW_USETOUCHANIMATIONSFORALLNAVIGATION)),
            Value::Bool(true)
        )
    }

    /// Sets `FlipView.UseTouchAnimationsForAllNavigation`.
    pub fn set_use_touch_animations_for_all_navigation(
        control: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_FLIPVIEW_USETOUCHANIMATIONSFORALLNAVIGATION),
            Value::Bool(value),
        )
    }

    /// `MoveNext`: selects the next item; returns whether the selection moved.
    pub fn move_next(control: &Strong<DependencyObject>) -> bool {
        move_next(control)
    }

    /// `MovePrevious`: selects the previous item; returns whether the selection moved.
    pub fn move_previous(control: &Strong<DependencyObject>) -> bool {
        move_previous(control)
    }

    /// `GetPreviousAndNextButtons` (:1929-1963): the navigation buttons for the host
    /// orientation.
    pub fn previous_and_next_buttons(
        control: &DependencyObject,
    ) -> (Option<Strong<DependencyObject>>, Option<Strong<DependencyObject>>) {
        if is_vertical(control) {
            (button_of(control, PREVIOUS_VERTICAL), button_of(control, NEXT_VERTICAL))
        } else {
            (button_of(control, PREVIOUS_HORIZONTAL), button_of(control, NEXT_HORIZONTAL))
        }
    }

    /// Whether the navigation buttons are shown (`m_showNavigationButtons`).
    pub fn are_navigation_buttons_shown(control: &DependencyObject) -> bool {
        with_state(control, |state| state.show_navigation_buttons).unwrap_or(false)
    }

    /// Whether the items host is laid out vertically (`GetItemsHostOrientations`).
    pub fn is_vertical(control: &DependencyObject) -> bool {
        is_vertical(control)
    }
}

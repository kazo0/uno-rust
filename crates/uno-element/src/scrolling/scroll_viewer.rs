//! `Microsoft.UI.Xaml.Controls.ScrollViewer`: the scrolling content control, driven by Uno's
//! managed scroll engine (LAYT-05, CTRL-01).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.focus.cs
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp:2648-2715, 14560-14677
//! Implements: Microsoft.UI.Xaml.Controls.ScrollViewer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer_Zoom.cs
//!
//! WinUI's `ScrollViewer_Partial.cpp` (16,806 lines) drives the closed DirectManipulation
//! component; the port follows Uno's managed ScrollViewer and its managed presenter (D-01,
//! deviation `tracking/deviations/07-06-no-scroll-presenter.md`). WinUI's ScrollPresenter is not
//! ported in Phase 7.
//!
//! Ported members:
//! - `OnApplyTemplate` (:924-974): resolves the `ScrollContentPresenter` part (WinUI's name;
//!   Uno's `PART_Scroller` alias for its own templates is not looked up) and updates the
//!   computed scrollability. The content reaches the presenter through ContentPresenter's
//!   implicit template binding, which `ApplyScrollContentPresenterContent` (:1006-1013) does
//!   explicitly in Uno.
//! - `AfterArrange`/`UpdateDimensionProperties` (:664-842): after each arrange the read-only
//!   `ViewportWidth`/`ViewportHeight` (the presenter's actual size), `ExtentWidth`/
//!   `ExtentHeight` (`CalculateExtent`: explicit size plus margin, the actual size plus margin
//!   for stretched non-TextBlock content, else the desired size; layout rounded) and
//!   `ScrollableWidth`/`ScrollableHeight` (`max(round(extent - viewport, 4), 0)`) are written with
//!   `set_value_internal`.
//! - `UpdateComputed{Vertical,Horizontal}Scrollability`, `ComputeIsScrollAllowed`,
//!   `ComputeScrollBarVisibility` (:844-916): the presenter's `CanVerticallyScroll`/
//!   `CanHorizontallyScroll` and the read-only `Computed*ScrollBarVisibility`; re-run when a
//!   `*ScrollBarVisibility` or `*ScrollMode` changes (:130-133).
//! - `OnPresenterScrolled`, `RequestUpdate`, `Update` (:1208-1330): the presenter's offsets
//!   become the read-only `HorizontalOffset`/`VerticalOffset`; an intermediate update is
//!   deferred to the dispatcher at Normal priority (Uno's default `UpdatesMode` is
//!   `AsynchronousIdle`, FeatureConfiguration.cs:392), a final one is applied at once, and
//!   `ViewChanged` is raised with `IsIntermediate`. A final change invalidates arrange.
//! - The `PointerWheelChanged` subscription Uno's presenter makes on its ScrollViewer
//!   (`ScrollContentPresenter.Managed.cs:243-262`) is made here, on the ScrollViewer itself at
//!   creation; it forwards to the presenter's `PointerWheelScroll` and is the only wheel
//!   subscriber.
//!
//! - `ChangeView` (both overloads, :1437-1503), `ChangeViewCore` (:1637-1655),
//!   `ScrollToHorizontalOffset`/`ScrollToVerticalOffset` (:1364-1368): non-finite offsets or
//!   zoom are rejected with `PropertyError::InvalidValue` and never stored (T-07-08); offsets
//!   are clamped to `[0, Scrollable]` by the presenter, which still returns `false` for a
//!   clamped request (Uno's `success`). The zoom factor is applied by the managed presenter
//!   (07-19, D-01a).
//! - The scroll bars' `Scroll` handlers (:1148-1205): a line is 16 px, a page the
//!   ScrollViewer's size, animated; a thumb drag applies at once. The bars are attached when
//!   the template is applied; Uno's lazy `Materialize*ScrollBarIfNeeded` is not ported.
//! - The indicator and separator states follow WinUI (`ShowIndicators` and `ChangeVisualState`,
//!   ScrollViewer_Partial.cpp:14560-14650), not Uno's timer (:1657-1765): the template's
//!   transitions to `NoIndicator` hold the bars before they hide them. The differences from WinUI
//!   are in `tracking/deviations/11-18-scroll-indicators.md`.
//! - `OnKeyDown` (:1766-1898) with `HandleKeyDownForXYNavigation`/`GetNextFocusCandidate`
//!   (ScrollViewer.focus.cs): arrows scroll by WinUI's reverse-engineered line delta,
//!   PageUp/PageDown by the ScrollViewer's size, Home/End to the vertical ends, unless a focus
//!   candidate in the direction should take focus. Uno's ScrollViewer does not scroll on Space.
//!   Ctrl+/- zoom is not ported (Ctrl+wheel zoom is).
//! - `TrimOverscroll` after a viewport change (:790-811, `ScrollViewer.Managed.cs:156-195`).
//! - `InvalidateScrollInfo` (WinUI `ScrollViewer::InvalidateScrollInfo`): re-measures the
//!   presenter so the dimension properties are recomputed on the next layout.
//!
//! - `ViewChanging`, `DirectManipulationStarted` and `DirectManipulationCompleted` follow WinUI
//!   (ScrollViewer_Partial.cpp:14684, 14999, 15017): Uno's managed ScrollViewer raises none of them
//!   (`tracking/deviations/13-07-view-events.md`).
//!
//! - Offset intents (:1440-1630, 07-25): a programmatic `ChangeView` (or a scroll bar `Scroll`)
//!   records the requested offset clamped to the range at request time; after each arrange
//!   `RecomputeOffsetsFromIntent` re-seats the offset at `clamp(intent, 0, Scrollable)` unless an
//!   animated scroll is in flight, so realization-driven extent changes do not lose the request.
//!   Wheel and touch input, and chained deltas, clear the intents (`ClearOffsetIntents`); framework
//!   corrections go through `ChangeViewInternal`, which never arms one. Uno's
//!   `ChangeViewForLayoutAdjustment` (ListView/CalendarView virtualization) has no caller yet.
//! - `ArrangeOverride` runs through `AnchoringArrangeOverride` (`scroll_viewer_anchoring.rs`).
//!
//! - Snap points (:1340-1362, `ScrollViewer.SnapPoints.cs`, `scroll_viewer_snap_points.rs`):
//!   a final scroll settles a mandatory snap type on the content's `IScrollSnapPointsInfo`;
//!   `ChangeView` snaps its requested offsets (`canBypassSingle`).
//! - Zoom (:290-370, :1256-1267, :1954-1972): `ZoomMode`, `MinZoomFactor`/`MaxZoomFactor`,
//!   `ZoomFactor`, `ZoomToFactor` and `ChangeView`'s zoom argument; the scrollable size is
//!   `Extent * ZoomFactor - Viewport`; the extent and viewport DPs stay unzoomed.
//! - `ZoomSnapPoints` with `ZoomSnapPointsType` follow WinUI (ScrollViewer_Partial.cpp:6417, 12550): Uno
//!   does not implement them (`tracking/deviations/13-08-zoom-inertia.md`).
//!
//! Deferred: the automation peer, `BringIntoView` and focus engagement to 07-18.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_anim::Storyboard;
use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_UNLOADED, EVENT_SCROLLBAR_SCROLL, EVENT_SCROLLVIEWER_ANCHORREQUESTED, EVENT_SCROLLVIEWER_DIRECTMANIPULATIONCOMPLETED, EVENT_SCROLLVIEWER_DIRECTMANIPULATIONSTARTED, EVENT_SCROLLVIEWER_VIEWCHANGED,
    EVENT_SCROLLVIEWER_VIEWCHANGING, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
    EVENT_UIELEMENT_POINTERWHEELCHANGED, EVENT_FRAMEWORKELEMENT_SIZECHANGED, PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_ISENABLED, PROP_CONTROL_TEMPLATE,
    PROP_SCROLLVIEWER_MAXZOOMFACTOR, PROP_SCROLLVIEWER_MINZOOMFACTOR,
    PROP_SCROLLVIEWER_ZOOMFACTOR, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL,
    PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL, PROP_SCROLLVIEWER_COMPUTEDHORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_COMPUTEDVERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_EXTENTHEIGHT, PROP_SCROLLVIEWER_EXTENTWIDTH,
    PROP_SCROLLVIEWER_HORIZONTALOFFSET, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_BRINGINTOVIEWONFOCUSCHANGE, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT, PROP_SCROLLVIEWER_SCROLLABLEWIDTH,
    PROP_SCROLLVIEWER_VERTICALOFFSET, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTWIDTH,
    PROP_SCROLLVIEWER_ZOOMMODE, PROP_SCROLLVIEWER_ZOOMSNAPPOINTS, PROP_UIELEMENT_USELAYOUTROUNDING, TYPE_SCROLLCONTENTPRESENTER,
    TYPE_SCROLLVIEWER, TYPE_TEXTBLOCK,
};
use uno_props::events::raise_direct_event;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, StructValue, Value};
use uno_types::{Rect, RectF, SizeF, Thickness};

use crate::automation::automation_event_sink::EVENT_PROPERTY_CHANGED;
use crate::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use crate::content_control::{
    CONTENT_CONTROL_VTABLE, ContentControl, content_control_for_each_child, content_control_validate_set,
};
use crate::control::{Control, ControlData, control_drain_class_data, control_measure, create_control_with, implementation_root};
use crate::direct_manipulation::DmHandlerId;
use crate::double_collection::DoubleCollection;
use crate::event_manager::add_handler_record;
use crate::keyboard::KeyRoutedEventArgs;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::routed_event_args::BringIntoViewRequestedEventArgs;
use crate::scrolling::scroll_content_presenter_managed::ScrollOptions;
use crate::scrolling::scroll_bar::{self, ScrollBar, ScrollEventArgs, ScrollEventType};
use crate::scrolling::scroll_viewer_anchoring::{self, AnchoringState};
use crate::scrolling::scroll_viewer_automation_peer;
use crate::scrolling::scroll_viewer_snap_points;
use crate::scrolling::scroll_viewer_focus::{
    VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_PAGE_DOWN, VK_PAGE_UP, VK_RIGHT, VK_UP,
    handle_key_down_for_xy_navigation, transform_bounds,
};
use crate::scrolling::{scroll_content_presenter_managed, scroll_viewer_managed, scroll_viewer_mux_internal};
use crate::ui_element::{UIElement, is_collapsed, is_framework_element, is_self_or_ancestor};
use crate::visual_state::VisualState;
use crate::visual_state_group::VisualStateGroup;
use crate::visual_state_manager::VisualStateManager;
use crate::visual_transition::VisualTransition;

pub(crate) static SCROLL_VIEWER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCROLLVIEWER),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_scroll_viewer),
    validate_set: Some(scroll_viewer_validate_set),
    default_value: Some(scroll_viewer_default_value),
    on_property_changed: Some(scroll_viewer_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(scroll_viewer_drain_class_data),
    measure_override: Some(scroll_viewer_measure_override),
    on_apply_template: Some(scroll_viewer_on_apply_template),
    on_bring_into_view_requested: Some(scroll_viewer_on_bring_into_view_requested),
    on_create_automation_peer: Some(scroll_viewer_automation_peer::on_create_automation_peer),
    arrange_override: Some(scroll_viewer_arrange),
    ..ClassVTable::EMPTY
};

/// `ScrollViewerViewChangedEventArgs`, carried in the `RoutedEventArgs` payload of `ViewChanged`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollViewerViewChangedEventArgs {
    /// `IsIntermediate`.
    pub is_intermediate: bool,
}

/// `ScrollViewerView`: a place of the content and its zoom factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollViewerView {
    /// `HorizontalOffset`.
    pub horizontal_offset: f64,
    /// `VerticalOffset`.
    pub vertical_offset: f64,
    /// `ZoomFactor`.
    pub zoom_factor: f32,
}

/// `ScrollViewerViewChangingEventArgs`, carried in the `RoutedEventArgs` payload of `ViewChanging`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollViewerViewChangingEventArgs {
    /// `NextView`: what the ScrollViewer shows after this event.
    pub next_view: ScrollViewerView,
    /// `FinalView`: where the content comes to rest, or `next_view` when that is not known.
    pub final_view: ScrollViewerView,
    /// `IsInertial`: the content moves on its own.
    pub is_inertial: bool,
}

/// `ScrollBarVisibility` values.
const SCROLL_BAR_VISIBILITY_DISABLED: i64 = 0;
const SCROLL_BAR_VISIBILITY_AUTO: i64 = 1;
const SCROLL_BAR_VISIBILITY_VISIBLE: i64 = 3;
/// `ScrollMode.Disabled`.
const SCROLL_MODE_DISABLED: i64 = 0;
/// `ZoomMode.Disabled` / `ZoomMode.Enabled`.
const ZOOM_MODE_DISABLED: i64 = 0;
const ZOOM_MODE_ENABLED: i64 = 1;
/// `Visibility.Visible` / `Collapsed`.
const VISIBLE: i64 = 0;
const COLLAPSED: i64 = 1;
/// `HorizontalAlignment.Stretch` / `VerticalAlignment.Stretch`.
const STRETCH: i64 = 3;

/// Per-ScrollViewer state (`ScrollViewer.cs` fields).
#[derive(Default)]
pub(crate) struct ScrollViewerData {
    /// `_presenter`.
    presenter: Option<Weak<DependencyObject>>,
    /// `_hasPendingUpdate` / `_pendingHorizontalOffset` / `_pendingVerticalOffset`.
    has_pending_update: bool,
    pending_horizontal_offset: f64,
    pending_vertical_offset: f64,
    /// The views that the presenter reported, to see whether a handler of one brought another.
    view_count: u32,
    /// The view of the ViewChanging that is being raised.
    announced: Option<(f64, f64, f32)>,
    /// The presenter's direct-manipulation handler (`HookScrollEvents`'s touch half).
    dm_handler: Option<DmHandlerId>,
    /// `TemplatedParentHandlesScrolling` (ScrollViewer.MuxInternal.cs:54).
    pub(crate) templated_parent_handles_scrolling: bool,
    /// `_lastTrimViewportWidth` / `_lastTrimViewportHeight`.
    last_trim_viewport: (f64, f64),
    /// The zoom factor last requested through `ChangeView`, applied by 07-19 (D-01a).
    requested_zoom_factor: Option<f32>,
    /// `m_spZoomSnapPoints`, from the first read on.
    zoom_snap_points: Option<Strong<DependencyObject>>,
    /// `UpdateSizeChangedSubscription`'s handler on the content (:1003-1028).
    content_size_subscription: Option<(Weak<DependencyObject>, crate::routed_event::HandlerToken)>,
    /// `_horizontalOffsetIntent` / `_verticalOffsetIntent` / `_isInternalOffsetAdjustment`.
    horizontal_offset_intent: Option<f64>,
    vertical_offset_intent: Option<f64>,
    is_internal_offset_adjustment: bool,
    /// `ScrollViewer.Anchoring.cs` state.
    pub(crate) anchoring: AnchoringState,
    /// `m_isPointerLeftButtonPressed` (ScrollViewer.MuxInternal.cs:21).
    pub(crate) is_pointer_left_button_pressed: bool,
    /// `m_preferMouseIndicators`: the last input that shows bars was a mouse, a pen or the wheel.
    pub(crate) prefer_mouse_indicators: bool,
    /// `m_isPointerOverVerticalScrollbar || m_isPointerOverHorizontalScrollbar`.
    pointer_over_bar: bool,
}

thread_local! {
    /// ScrollViewers with a deferred `Update` queued on the dispatcher, by address.
    static PENDING_UPDATES: RefCell<Vec<(usize, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn with_scroll_viewer_data<R>(scroll_viewer: &DependencyObject, f: impl FnOnce(&mut ScrollViewerData) -> R) -> Option<R> {
    with_data(scroll_viewer, f)
}

fn with_data<R>(scroll_viewer: &DependencyObject, f: impl FnOnce(&mut ScrollViewerData) -> R) -> Option<R> {
    scroll_viewer
        .class_data_mut::<ControlData, _>(|data| {
            data.extra.as_mut().and_then(|extra| extra.downcast_mut::<ScrollViewerData>()).map(f)
        })
        .flatten()
}

fn create_scroll_viewer(type_index: TypeIndex) -> Strong<DependencyObject> {
    let scroll_viewer = create_control_with(type_index, &SCROLL_VIEWER_VTABLE);
    scroll_viewer.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(ScrollViewerData::default()));
    });
    add_handler_record(
        &scroll_viewer,
        EventIndex(EVENT_UIELEMENT_POINTERWHEELCHANGED),
        on_pointer_wheel_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    add_handler_record(&scroll_viewer, EventIndex(EVENT_FRAMEWORKELEMENT_UNLOADED), on_unloaded, std::ptr::null_mut(), None, false);
    add_handler_record(&scroll_viewer, EventIndex(EVENT_UIELEMENT_KEYDOWN), on_key_down, std::ptr::null_mut(), None, false);
    // The indicator handlers never handle an event, and see handled ones too, as WinUI's virtuals.
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERMOVED, on_pointer_moved as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed),
    ] {
        add_handler_record(&scroll_viewer, EventIndex(event), handler, std::ptr::null_mut(), None, true);
    }
    add_handler_record(
        &scroll_viewer,
        EventIndex(EVENT_UIELEMENT_POINTERPRESSED),
        scroll_viewer_mux_internal::on_pointer_pressed,
        std::ptr::null_mut(),
        None,
        false,
    );
    add_handler_record(
        &scroll_viewer,
        EventIndex(EVENT_UIELEMENT_POINTERRELEASED),
        scroll_viewer_mux_internal::on_pointer_released,
        std::ptr::null_mut(),
        None,
        false,
    );
    scroll_viewer
}

/// `get_ZoomSnapPointsImpl` (ScrollViewer_Partial.cpp:6417): the list is made when it is first asked for.
fn scroll_viewer_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property.0 != PROP_SCROLLVIEWER_ZOOMSNAPPOINTS {
        return None;
    }
    if zoom_snap_points(object).is_none() {
        let list = DoubleCollection::create();
        with_data(object, |data| data.zoom_snap_points = Some(list));
    }
    zoom_snap_points(object).map(Value::Object)
}

/// The list of `ZoomSnapPoints`, if the app has asked for it.
pub(crate) fn zoom_snap_points(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(scroll_viewer, |data| data.zoom_snap_points.clone()).flatten()
}

/// Unregisters the presenter's direct-manipulation handler and the content's `SizeChanged`
/// subscription with the ScrollViewer's state, and hands over its list.
fn scroll_viewer_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(Some(id)) = with_data(object, |data| data.dm_handler.take()) {
        scroll_content_presenter_managed::unhook_direct_manipulation(id);
    }
    if let Some(Some((content, token))) = with_data(object, |data| data.content_size_subscription.take())
        && let Some(content) = content.upgrade()
    {
        UIElement::remove_handler(&content, token);
    }
    out.extend(with_data(object, |data| data.zoom_snap_points.take()).flatten());
    control_drain_class_data(object, out);
}

/// `UpdateSizeChangedSubscription` (:1003-1019): the content's `SizeChanged` re-runs
/// `UpdateDimensionProperties`. A grandchild resize never re-arranges the ScrollViewer itself
/// (the arrange short-circuit keeps its slot), so this subscription is what keeps the extent
/// and the scrollable sizes current when the content grows or shrinks.
fn update_size_changed_subscription(scroll_viewer: &DependencyObject) {
    let old = with_data(scroll_viewer, |data| data.content_size_subscription.take()).flatten();
    if let Some((content, token)) = old
        && let Some(content) = content.upgrade()
    {
        UIElement::remove_handler(&content, token);
    }
    if let Value::Object(content) = ContentControl::content(scroll_viewer)
        && is_framework_element(&content)
    {
        let token = UIElement::add_framework_handler(
            &content,
            EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
            on_content_size_changed,
            std::ptr::null_mut(),
            None,
            false,
        );
        with_data(scroll_viewer, |data| data.content_size_subscription = Some((content.downgrade(), token)));
    }
}

/// `OnElementSizeChanged` (:1027-1028): the nearest ScrollViewer ancestor of the content.
extern "C" fn on_content_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let mut current = sender.parent();
    while let Some(element) = current {
        if is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), element.type_index()) {
            update_dimension_properties(&element, UIElement::render_size(&element));
            return;
        }
        current = element.parent();
    }
}

/// The presenter's `OnUnloaded` (`ScrollContentPresenter.Managed.cs:215-232`): the presenter
/// unloads with its ScrollViewer. `ScrollViewer::OnUnloaded` (ScrollViewer_Partial.cpp:15047-15061)
/// resets the indicator flags; the states go back without transitions, so that no storyboard
/// stays behind.
extern "C" fn on_unloaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(presenter) = presenter(sender) {
        scroll_content_presenter_managed::on_unloaded(&presenter);
    }
    if let Some(scroll_viewer) = Weak::from_ref(sender).upgrade() {
        with_data(&scroll_viewer, |data| {
            data.prefer_mouse_indicators = false;
            data.pointer_over_bar = false;
        });
        if scroll_bar::is_conscious() {
            hide_indicators(&scroll_viewer, false);
        }
    }
}

fn scroll_bar_part(scroll_viewer: &DependencyObject, vertical: bool) -> Option<Strong<DependencyObject>> {
    Control::get_template_child(scroll_viewer, if vertical { "VerticalScrollBar" } else { "HorizontalScrollBar" })
}

/// `m_isDraggingThumb`.
fn is_dragging_thumb(scroll_viewer: &DependencyObject) -> bool {
    [true, false].into_iter().filter_map(|vertical| scroll_bar_part(scroll_viewer, vertical)).any(|bar| ScrollBar::is_dragging(&bar))
}

/// Whether `event` is on a bar that the mouse can use, by its position: during a capture only the
/// captured element gets `PointerExited`, and a collapsed one gets none.
fn is_over_scroll_bar(scroll_viewer: &DependencyObject, event: &PointerRoutedEventArgs) -> bool {
    [true, false].into_iter().any(|vertical| {
        let computed = if vertical {
            PROP_SCROLLVIEWER_COMPUTEDVERTICALSCROLLBARVISIBILITY
        } else {
            PROP_SCROLLVIEWER_COMPUTEDHORIZONTALSCROLLBARVISIBILITY
        };
        if get_enum(scroll_viewer, computed) != VISIBLE {
            return false;
        }
        let Some(bar) = scroll_bar_part(scroll_viewer, vertical) else { return false };
        // A bar that does not show the mouse indicator is not hit-testable.
        if scroll_bar::is_conscious() && ScrollBar::indicator_mode(&bar) != scroll_bar::MOUSE_INDICATOR {
            return false;
        }
        let position = event.get_current_point(Some(&bar)).position;
        let size = UIElement::render_size(&bar);
        (0.0..f64::from(size.width)).contains(&position.x) && (0.0..f64::from(size.height)).contains(&position.y)
    })
}

/// `ScrollViewer::OnPointerMoved` (ScrollViewer_Partial.cpp:2648-2685): a mouse or a pen shows the
/// bars; a generated replay of the last move does not.
extern "C" fn on_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(event) = args.payload::<PointerRoutedEventArgs>() else { return };
    if event.is_generated() || event.pointer().device_type == PointerDeviceType::Touch {
        return;
    }
    let Some(scroll_viewer) = Weak::from_ref(sender).upgrade() else { return };
    let over = is_dragging_thumb(&scroll_viewer) || is_over_scroll_bar(&scroll_viewer, event);
    with_data(&scroll_viewer, |data| {
        data.prefer_mouse_indicators = true;
        data.pointer_over_bar = over;
    });
    show_indicators(&scroll_viewer);
}

/// `OnScrollBarThumbDragStarted` (:5473-5490): a press on the thumb keeps the bars, also when the
/// mouse has not moved since the last drag started to hide them.
extern "C" fn on_pointer_pressed(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if is_dragging_thumb(sender) {
        on_pointer_moved(ctx, sender, args);
    }
}

/// `ScrollViewer::OnPointerExited` (:2688-2715).
extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(event) = args.payload::<PointerRoutedEventArgs>() else { return };
    if event.pointer().device_type == PointerDeviceType::Touch {
        return;
    }
    let Some(scroll_viewer) = Weak::from_ref(sender).upgrade() else { return };
    let dragging = is_dragging_thumb(&scroll_viewer);
    with_data(&scroll_viewer, |data| {
        data.prefer_mouse_indicators = true;
        data.pointer_over_bar = dragging;
    });
    show_indicators(&scroll_viewer);
}

/// `ScrollViewer::ShowIndicators` (:14589-14650), for a bar that is visible and can scroll (Uno,
/// `ShowScrollIndicator` :1678-1681), and the start of the hide.
fn show_indicators(scroll_viewer: &Strong<DependencyObject>) {
    let go = |state: &str| VisualStateManager::go_to_state(scroll_viewer, state, true);
    let (prefer_mouse, over) =
        with_data(scroll_viewer, |data| (data.prefer_mouse_indicators, data.pointer_over_bar)).unwrap_or_default();
    let conscious = scroll_bar::is_conscious();
    let enabled = crate::focus_properties::is_enabled(scroll_viewer);
    let vertical = get_enum(scroll_viewer, PROP_SCROLLVIEWER_COMPUTEDVERTICALSCROLLBARVISIBILITY) == VISIBLE;
    let horizontal = get_enum(scroll_viewer, PROP_SCROLLVIEWER_COMPUTEDHORIZONTALSCROLLBARVISIBILITY) == VISIBLE;
    let mut separator = !conscious;
    if enabled
        && (vertical && ScrollViewer::scrollable_height(scroll_viewer) > 0.0
            || horizontal && ScrollViewer::scrollable_width(scroll_viewer) > 0.0)
    {
        if !prefer_mouse && conscious {
            go("TouchIndicator");
        } else if vertical && horizontal && over {
            go("MouseIndicatorFull");
            separator = true;
        } else {
            go("MouseIndicator");
        }
    }
    if !(separator && enabled) {
        go("ScrollBarSeparatorCollapsed");
    } else if scroll_bar::animations_enabled() || !go("ScrollBarSeparatorExpandedWithoutAnimation") {
        go("ScrollBarSeparatorExpanded");
    }
    // `IndicatorStateStoryboardCompleted` (:14663-14677) hides the bars, unless the pointer is on
    // one of them or drags its thumb.
    // ponytail: starts at once, so a custom template whose indicator storyboard lasts longer than
    // 0 s is cut short; to change that, wait for its `Completed` as `tool_tip.rs` does.
    if conscious && !over && !is_dragging_thumb(scroll_viewer) {
        hide_indicators(scroll_viewer, true);
    }
}

/// `ScrollViewer::ChangeVisualState` (:14560-14585) for bars that hide themselves. The template's
/// transitions to `NoIndicator` hold the bars before they hide them.
fn hide_indicators(scroll_viewer: &Strong<DependencyObject>, use_transitions: bool) {
    with_data(scroll_viewer, |data| data.pointer_over_bar = false);
    VisualStateManager::go_to_state(scroll_viewer, "NoIndicator", use_transitions);
    VisualStateManager::go_to_state(scroll_viewer, "ScrollBarSeparatorCollapsed", use_transitions);
}

/// `ScrollViewer::ChangeVisualState` (:14560-14585).
fn change_visual_state(scroll_viewer: &Strong<DependencyObject>, use_transitions: bool) {
    if !scroll_bar::is_conscious() {
        show_indicators(scroll_viewer);
    } else if !is_dragging_thumb(scroll_viewer) {
        hide_indicators(scroll_viewer, use_transitions);
    }
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn get_enum(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

/// The ScrollViewer's cached (or newly created) automation peer, when a listener needs it.
fn automation_peer_for(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let strong = Weak::from_ref(scroll_viewer).upgrade()?;
    FrameworkElementAutomationPeer::create_peer_for_element(&strong)
}

/// Writes a read-only ScrollViewer property; an unchanged value is not written again.
fn set_internal(object: &DependencyObject, property: u32, value: Value) {
    if object.get_value(PropertyIndex(property)) != value {
        // The values written here are finite doubles and enum values of the property's type.
        let _ = object.set_value_internal(PropertyIndex(property), value);
    }
}

/// The resolved `ScrollContentPresenter` part.
pub(crate) fn presenter(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(scroll_viewer, |data| data.presenter.as_ref().and_then(Weak::upgrade)).flatten()
}

/// Non-finite zoom bounds are rejected (WinUI validates the float, T-07-08); the offsets are
/// read-only and only reach the control through [`ScrollViewer::change_view`].
fn scroll_viewer_validate_set(object: &DependencyObject, property: PropertyIndex, value: &Value) -> Result<(), PropertyError> {
    match (property.0, value) {
        (PROP_SCROLLVIEWER_MINZOOMFACTOR | PROP_SCROLLVIEWER_MAXZOOMFACTOR, Value::F64(factor)) if !factor.is_finite() => {
            Err(PropertyError::InvalidValue)
        }
        _ => content_control_validate_set(object, property, value),
    }
}

/// `OnHorizontalScrollabilityPropertyChanged` / `OnVerticalScrollabilityPropertyChanged`
/// (:130-133).
fn scroll_viewer_property_changed(object: &DependencyObject, change: &PropertyChange) {
    // The base takes the template away, and the presenter with it.
    if change.property.0 == PROP_CONTROL_TEMPLATE
        && let Some(presenter) = presenter(object)
    {
        scroll_content_presenter_managed::on_unloaded(&presenter);
    }
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    match change.property.0 {
        PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY | PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE => {
            update_computed_scrollability(object, false)
        }
        PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY | PROP_SCROLLVIEWER_VERTICALSCROLLMODE => {
            update_computed_scrollability(object, true)
        }
        PROP_CONTENTCONTROL_CONTENT => update_size_changed_subscription(object),
        // `OnIsEnabledChanged` (ScrollViewer_Partial.cpp:541).
        PROP_CONTROL_ISENABLED => {
            if let Some(scroll_viewer) = Weak::from_ref(object).upgrade() {
                change_visual_state(&scroll_viewer, true);
            }
        }
        PROP_SCROLLVIEWER_ZOOMMODE => on_zoom_mode_changed(object),
        PROP_SCROLLVIEWER_MINZOOMFACTOR => {
            if let Some(presenter) = presenter(object) {
                scroll_content_presenter_managed::on_min_zoom_factor_changed(
                    &presenter,
                    get_f64(object, PROP_SCROLLVIEWER_MINZOOMFACTOR) as f32,
                );
            }
        }
        PROP_SCROLLVIEWER_MAXZOOMFACTOR => {
            if let Some(presenter) = presenter(object) {
                scroll_content_presenter_managed::on_max_zoom_factor_changed(
                    &presenter,
                    get_f64(object, PROP_SCROLLVIEWER_MAXZOOMFACTOR) as f32,
                );
            }
        }
        _ => {}
    }
}

/// The ScrollViewer's `ItemsPresenter` when its template did not apply (the port's no-theme
/// environment: WinUI's generic.xaml always styles the ScrollViewer, whose
/// `ScrollContentPresenter` would host the content). Without this fallback the ListView/
/// GridView default templates' `ItemsPresenter` would never measure and containers would never
/// generate.
fn templateless_items_presenter(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if implementation_root(scroll_viewer).is_some() || presenter(scroll_viewer).is_some() {
        return None;
    }
    match scroll_viewer.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)) {
        // Only the generated ItemsPresenter needs this fallback. Measuring arbitrary
        // content here changes focus navigation in a template-less ScrollViewer.
        Value::Object(content) if content.type_index() == TypeIndex(uno_meta::tables::TYPE_ITEMSPRESENTER) => {
            Some(content)
        }
        _ => None,
    }
}

/// `Control.MeasureOverride` with the template-less content fallback.
fn scroll_viewer_measure_override(scroll_viewer: &DependencyObject, available: SizeF) -> SizeF {
    if let Some(content) = templateless_items_presenter(scroll_viewer) {
        UIElement::measure(&content, available);
        return UIElement::desired_size(&content);
    }
    control_measure(scroll_viewer, available)
}

/// `OnApplyTemplate` (:924-974).
fn scroll_viewer_on_apply_template(scroll_viewer: &Strong<DependencyObject>) {
    let presenter = Control::get_template_child(scroll_viewer, "ScrollContentPresenter")
        .filter(|part| is_assignable_from(TypeIndex(TYPE_SCROLLCONTENTPRESENTER), part.type_index()));
    // `HookScrollEvents` (`ScrollContentPresenter.Managed.cs:239-264`): the touch handler moves to
    // the new presenter.
    let handler = presenter.as_ref().map(scroll_content_presenter_managed::hook_direct_manipulation);
    let old = with_data(scroll_viewer, |data| {
        data.presenter = presenter.as_ref().map(|p| p.downgrade());
        std::mem::replace(&mut data.dm_handler, handler)
    });
    if let Some(Some(old)) = old {
        scroll_content_presenter_managed::unhook_direct_manipulation(old);
    }
    // `AttachScrollBars` (:1110-1145): the bars' `Scroll` becomes a `ChangeView`.
    for part in ["VerticalScrollBar", "HorizontalScrollBar"] {
        if let Some(bar) = Control::get_template_child(scroll_viewer, part) {
            add_handler_record(&bar, EventIndex(EVENT_SCROLLBAR_SCROLL), on_scroll_bar_scrolled, std::ptr::null_mut(), None, false);
        }
    }
    // Set the presenter's scrollability before its first measure.
    update_computed_scrollability(scroll_viewer, true);
    update_computed_scrollability(scroll_viewer, false);
    // `OnZoomModeChanged(ZoomMode)` (`ScrollViewer.cs:969`): push the zoom range to the presenter.
    on_zoom_mode_changed(scroll_viewer);
    mark_indicator_timers(scroll_viewer);
    // ScrollViewer_Partial.cpp:1615.
    change_visual_state(scroll_viewer, false);
}

/// The storyboards that say how long the bars stay run also when animations are off
/// (ScrollViewer_Partial.cpp:1534-1535 and 1575-1599).
fn mark_indicator_timers(scroll_viewer: &DependencyObject) {
    let Some(root) = Control::template_root(scroll_viewer) else { return };
    for group in VisualStateManager::visual_state_groups(&root) {
        let touch = VisualStateGroup::states(&group)
            .into_iter()
            .find(|state| VisualState::name(state).as_deref() == Some("TouchIndicator"))
            .and_then(|state| VisualState::storyboard(&state));
        let holds = VisualStateGroup::transitions(&group).into_iter().filter(|transition| {
            VisualTransition::to(transition).as_deref() == Some("NoIndicator")
                && matches!(
                    VisualTransition::from(transition).as_deref(),
                    Some("TouchIndicator" | "MouseIndicator" | "MouseIndicatorFull")
                )
        });
        for storyboard in touch.into_iter().chain(holds.filter_map(|hold| VisualTransition::storyboard(&hold))) {
            Storyboard::set_essential(&storyboard, true);
        }
    }
}

/// `OnZoomModeChangedPartial` (`ScrollViewer.cs:1954-1972`): while zoom is disabled the
/// presenter's range is pinned to 1, otherwise it is the ScrollViewer's Min/Max.
fn on_zoom_mode_changed(scroll_viewer: &DependencyObject) {
    let Some(presenter) = presenter(scroll_viewer) else {
        return;
    };
    match get_enum(scroll_viewer, PROP_SCROLLVIEWER_ZOOMMODE) {
        ZOOM_MODE_DISABLED => {
            scroll_content_presenter_managed::on_min_zoom_factor_changed(&presenter, 1.0);
            scroll_content_presenter_managed::on_max_zoom_factor_changed(&presenter, 1.0);
        }
        _ => {
            scroll_content_presenter_managed::on_min_zoom_factor_changed(
                &presenter,
                get_f64(scroll_viewer, PROP_SCROLLVIEWER_MINZOOMFACTOR) as f32,
            );
            scroll_content_presenter_managed::on_max_zoom_factor_changed(
                &presenter,
                get_f64(scroll_viewer, PROP_SCROLLVIEWER_MAXZOOMFACTOR) as f32,
            );
        }
    }
}

/// `ComputeScrollBarVisibility` (:899-914).
fn compute_scroll_bar_visibility(scrollable: f64, visibility: i64) -> i64 {
    match visibility {
        SCROLL_BAR_VISIBILITY_AUTO if scrollable > 0.0 => VISIBLE,
        SCROLL_BAR_VISIBILITY_VISIBLE => VISIBLE,
        _ => COLLAPSED,
    }
}

/// `UpdateComputedVerticalScrollability` / `UpdateComputedHorizontalScrollability` (:844-895).
/// Scroll bar materialization is 07-40's.
fn update_computed_scrollability(scroll_viewer: &DependencyObject, vertical: bool) {
    let (scrollable, visibility, mode, can_scroll, computed) = if vertical {
        (
            PROP_SCROLLVIEWER_SCROLLABLEHEIGHT,
            PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
            PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
            PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL,
            PROP_SCROLLVIEWER_COMPUTEDVERTICALSCROLLBARVISIBILITY,
        )
    } else {
        (
            PROP_SCROLLVIEWER_SCROLLABLEWIDTH,
            PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
            PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
            PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL,
            PROP_SCROLLVIEWER_COMPUTEDHORIZONTALSCROLLBARVISIBILITY,
        )
    };
    let visibility = get_enum(scroll_viewer, visibility);
    // `ComputeIsScrollAllowed` (:897-899).
    let allowed = visibility != SCROLL_BAR_VISIBILITY_DISABLED && get_enum(scroll_viewer, mode) != SCROLL_MODE_DISABLED;
    let computed_visibility = compute_scroll_bar_visibility(get_f64(scroll_viewer, scrollable), visibility);
    if let Some(presenter) = presenter(scroll_viewer)
        && presenter.get_value(PropertyIndex(can_scroll)) != Value::Bool(allowed)
    {
        // A plain bool property on the presenter; the write cannot fail validation.
        let _ = presenter.set_value(PropertyIndex(can_scroll), Value::Bool(allowed));
    }
    set_internal(scroll_viewer, computed, Value::Enum(computed_visibility));
}

/// `ArrangeOverride` (through `AnchoringArrangeOverride`) then `AfterArrange` (:651-672): the
/// dimension properties follow each arrange, unless the anchoring pass already synced them.
fn scroll_viewer_arrange(scroll_viewer: &DependencyObject, final_rect: RectF) -> SizeF {
    if let Some(content) = templateless_items_presenter(scroll_viewer) {
        UIElement::arrange(
            &content,
            RectF {
                x: 0.0,
                y: 0.0,
                width: final_rect.width,
                height: final_rect.height,
            },
        );
        let size = SizeF { width: final_rect.width, height: final_rect.height };
        update_dimension_properties(scroll_viewer, size);
        return size;
    }
    let size = scroll_viewer_anchoring::anchoring_arrange_override(scroll_viewer, final_rect, |sv, rect| {
        CONTENT_CONTROL_VTABLE
            .find_arrange_override()
            .map(|base| base(sv, rect))
            .unwrap_or(SizeF { width: rect.width, height: rect.height })
    });
    let updated_in_arrange =
        with_data(scroll_viewer, |data| std::mem::take(&mut data.anchoring.dimensions_updated_in_arrange)).unwrap_or(false);
    if !updated_in_arrange {
        update_dimension_properties(scroll_viewer, size);
    }
    size
}

fn layout_round_if_needed(scroll_viewer: &DependencyObject, element: &DependencyObject, value: f64) -> f64 {
    if matches!(scroll_viewer.get_value(PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING)), Value::Bool(true)) {
        f64::from(UIElement::layout_round(element, value as f32))
    } else {
        value
    }
}

/// `CalculateExtent` (:727-755).
pub(crate) fn calculate_extent(scroll_viewer: &DependencyObject, content: &DependencyObject, horizontal: bool) -> f64 {
    let margin = match content.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(Thickness { left, top, right, bottom })) => {
            if horizontal { left + right } else { top + bottom }
        }
        _ => 0.0,
    };
    let (size_property, alignment_property) = if horizontal {
        (PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT)
    } else {
        (PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT)
    };
    let explicit = match content.get_value(PropertyIndex(size_property)) {
        Value::F64(value) => value,
        _ => f64::NAN,
    };
    if explicit.is_finite() {
        return layout_round_if_needed(scroll_viewer, content, explicit + margin);
    }
    let render = UIElement::render_size(content);
    let actual = f64::from(if horizontal { render.width } else { render.height });
    let is_stretch = get_enum(content, alignment_property) == STRETCH;
    // TextBlock's actual size already includes its margin in Uno (#2269).
    if actual > 0.0 && is_stretch && content.type_index() != TypeIndex(TYPE_TEXTBLOCK) {
        return layout_round_if_needed(scroll_viewer, content, actual + margin);
    }
    let desired = UIElement::desired_size(content);
    layout_round_if_needed(scroll_viewer, content, f64::from(if horizontal { desired.width } else { desired.height }))
}

/// `Math.Round(value, 4)` (banker's rounding, as .NET's default).
fn round4(value: f64) -> f64 {
    (value * 10_000.0).round_ties_even() / 10_000.0
}

/// `UpdateDimensionProperties` (:684-842), with `RecomputeOffsetsFromIntent` ahead of
/// `TrimOverscroll`; the Scroll pattern's `PropertyChanged` events are raised when the extent, viewport or
/// offsets changed and a listener exists (WinUI `InvalidateScrollInfo`,
/// ScrollViewer_Partial.cpp:5324-5345).
pub(crate) fn update_dimension_properties(scroll_viewer: &DependencyObject, own_size: SizeF) {
    // An `OrientedVirtualizingPanel` `IScrollInfo` provider answers the extent, viewport and
    // offsets in logical units (WinUI `ScrollViewer::UpdateDimensionProperties` reads them from
    // `get_ScrollInfo`).
    let provider = presenter(scroll_viewer).and_then(|p| crate::scroll_content_presenter::scroll_info_provider(&p));
    let (viewport_width, viewport_height, extent_width, extent_height) = if let Some(provider) = &provider {
        use crate::virtualization::oriented_virtualizing_panel as ovp;
        (
            ovp::viewport_width(provider),
            ovp::viewport_height(provider),
            ovp::extent_width(provider),
            ovp::extent_height(provider),
        )
    } else {
        let viewport = presenter(scroll_viewer).map(|p| UIElement::render_size(&p)).unwrap_or(own_size);
        let (viewport_width, viewport_height) = (f64::from(viewport.width), f64::from(viewport.height));
        if viewport_width == 0.0 || viewport_height == 0.0 {
            // No valid size yet (:689-699).
            return;
        }
        let (extent_width, extent_height) = match ContentControl::content(scroll_viewer) {
            Value::Object(content) if is_framework_element(&content) => (
                calculate_extent(scroll_viewer, &content, true),
                calculate_extent(scroll_viewer, &content, false),
            ),
            _ => (0.0, 0.0),
        };
        (viewport_width, viewport_height, extent_width, extent_height)
    };
    if viewport_width == 0.0 && viewport_height == 0.0 {
        // No valid size yet. A panel that counts items shows 0 of them before a much taller item.
        return;
    }
    let old_viewport_width = get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH);
    let old_viewport_height = get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT);
    let old_extent_width = get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTWIDTH);
    let old_extent_height = get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT);
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT, Value::F64(viewport_height));
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH, Value::F64(viewport_width));
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT, Value::F64(extent_height));
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_EXTENTWIDTH, Value::F64(extent_width));

    // `scaledExtent = Extent * ZoomFactor` (`ScrollViewer.cs:770-779`); the extent and viewport
    // DPs themselves stay unzoomed.
    let zoom_factor = presenter(scroll_viewer)
        .map(|p| f64::from(scroll_content_presenter_managed::range_zoom(&p)))
        .unwrap_or(1.0);
    let scaled_extent_height = extent_height * zoom_factor;
    let scaled_extent_width = extent_width * zoom_factor;
    let scrollable_height = round4(scaled_extent_height - viewport_height).max(0.0);
    let scrollable_width = round4(scaled_extent_width - viewport_width).max(0.0);
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT, Value::F64(scrollable_height));
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_SCROLLABLEWIDTH, Value::F64(scrollable_width));

    let geometry_changed = old_viewport_width != viewport_width
        || old_viewport_height != viewport_height
        || old_extent_width != extent_width
        || old_extent_height != extent_height;
    if geometry_changed && AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED)
        && let Some(peer) = automation_peer_for(scroll_viewer)
    {
        scroll_viewer_automation_peer::ScrollViewerAutomationPeer::raise_automation_events(
            &peer,
            old_extent_width,
            old_extent_height,
            old_viewport_width,
            old_viewport_height,
            0.0,
            0.0,
            ScrollViewer::horizontal_offset(scroll_viewer),
            ScrollViewer::vertical_offset(scroll_viewer),
        );
    }

    update_computed_scrollability(scroll_viewer, true);
    update_computed_scrollability(scroll_viewer, false);

    // An armed intent is re-seated first; otherwise only a viewport change trims the overscroll:
    // an extent that shrinks under virtualizing content must not pull the offset back (:790-811).
    let viewport_changed = with_data(scroll_viewer, |data| {
        let (last_width, last_height) = std::mem::replace(&mut data.last_trim_viewport, (viewport_width, viewport_height));
        !scroll_content_presenter_managed::are_close(viewport_height, last_height)
            || !scroll_content_presenter_managed::are_close(viewport_width, last_width)
    })
    .unwrap_or(false);
    if !recompute_offsets_from_intent(scroll_viewer) && viewport_changed {
        let (horizontal, vertical) = current_presenter_offsets(scroll_viewer);
        if let Some(target) = scroll_viewer_managed::trim_overscroll(scaled_extent_height, viewport_height, vertical) {
            change_view_unchecked(scroll_viewer, None, Some(target), None, true);
        }
        if let Some(target) = scroll_viewer_managed::trim_overscroll(scaled_extent_width, viewport_width, horizontal) {
            change_view_unchecked(scroll_viewer, Some(target), None, None, true);
        }
    }

    // Publish a provider's computed offset into the ScrollViewer's offset properties.
    if let Some(provider) = &provider {
        use crate::virtualization::oriented_virtualizing_panel as ovp;
        publish_provider_offsets(
            scroll_viewer,
            ovp::horizontal_offset(provider),
            ovp::vertical_offset(provider),
        );
    }
}

/// Publishes an `IScrollInfo` provider's computed logical offset into the ScrollViewer's
/// `HorizontalOffset`/`VerticalOffset` properties (the `OnPresenterScrolled` path). During a gesture
/// the view is an intermediate one; its end publishes the final one, here when it came in a layout.
pub(crate) fn publish_provider_offsets(scroll_viewer: &DependencyObject, horizontal: f64, vertical: f64) {
    let Some(presenter) = presenter(scroll_viewer) else {
        return;
    };
    let is_end = scroll_content_presenter_managed::take_end_in_measure(&presenter);
    let changed = !scroll_content_presenter_managed::are_close(horizontal, ScrollViewer::horizontal_offset(scroll_viewer))
        || !scroll_content_presenter_managed::are_close(vertical, ScrollViewer::vertical_offset(scroll_viewer));
    if changed || is_end {
        let options = ScrollOptions {
            is_intermediate: !is_end && scroll_content_presenter_managed::is_in_motion(&presenter),
            is_inertial: scroll_content_presenter_managed::is_fling_running(&presenter),
            ..Default::default()
        };
        scroll_content_presenter_managed::updated_view(&presenter, horizontal, vertical, options);
    }
}

/// `CurrentPresenterHorizontalOffset`/`CurrentPresenterVerticalOffset` (ScrollViewer.Managed.cs:192-195):
/// the offset DPs lag behind the presenter while an intermediate update is deferred, and in ViewChanging.
fn current_presenter_offsets(scroll_viewer: &DependencyObject) -> (f64, f64) {
    let pending = with_data(scroll_viewer, |data| {
        let pending = (data.pending_horizontal_offset, data.pending_vertical_offset);
        data.announced.map(|(h, v, _)| (h, v)).or(data.has_pending_update.then_some(pending))
    })
    .flatten();
    pending.unwrap_or((
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET),
    ))
}

/// The zoom factor a request is validated against (`ValidateOffsetIntent`,
/// `ScrollViewer.cs:1543-1557`): the requested zoom clamped to the enabled range, else the
/// current `ZoomFactor`. An item panel, which counts items, has none.
fn intent_zoom(scroll_viewer: &DependencyObject, zoom_factor: Option<f32>) -> f64 {
    if presenter(scroll_viewer).is_some_and(|p| crate::scroll_content_presenter::scroll_info_provider(&p).is_some()) {
        return 1.0;
    }
    let mut zoom = get_f64(scroll_viewer, PROP_SCROLLVIEWER_ZOOMFACTOR);
    if let Some(requested) = zoom_factor
        && requested.is_finite()
        && get_enum(scroll_viewer, PROP_SCROLLVIEWER_ZOOMMODE) == ZOOM_MODE_ENABLED
    {
        let min = 0.1f32.max(get_f64(scroll_viewer, PROP_SCROLLVIEWER_MINZOOMFACTOR) as f32);
        let max = min.max(get_f64(scroll_viewer, PROP_SCROLLVIEWER_MAXZOOMFACTOR) as f32);
        zoom = f64::from(requested.clamp(min, max));
    }
    zoom
}

/// `ValidateOffsetIntent` (:1538-1556): the intent is clamped to the range at request time, so a
/// request past the extent does not chase a later extent growth.
fn validate_offset_intent(offset: f64, extent: f64, viewport: f64, zoom: f64) -> f64 {
    offset.min(round4(extent * zoom - viewport).max(0.0)).max(0.0)
}

fn validate_horizontal_offset_intent(scroll_viewer: &DependencyObject, offset: f64, zoom_factor: Option<f32>) -> f64 {
    validate_offset_intent(
        offset,
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTWIDTH),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH),
        intent_zoom(scroll_viewer, zoom_factor),
    )
}

fn validate_vertical_offset_intent(scroll_viewer: &DependencyObject, offset: f64, zoom_factor: Option<f32>) -> f64 {
    validate_offset_intent(
        offset,
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT),
        intent_zoom(scroll_viewer, zoom_factor),
    )
}

/// `ClearOffsetIntents` (:1520-1524): user input (wheel, touch press, chained deltas) must not be
/// pulled back toward a stale programmatic request.
pub(crate) fn clear_offset_intents(scroll_viewer: &DependencyObject) {
    with_data(scroll_viewer, |data| {
        data.horizontal_offset_intent = None;
        data.vertical_offset_intent = None;
    });
}

/// Moves an armed intent by `adjustment` (`PerformPositionAdjustment`: the content the intent
/// points at moved by the same amount).
pub(crate) fn shift_offset_intent(scroll_viewer: &DependencyObject, horizontal: bool, adjustment: f64) {
    with_data(scroll_viewer, |data| {
        let intent = if horizontal { &mut data.horizontal_offset_intent } else { &mut data.vertical_offset_intent };
        if let Some(value) = intent {
            *value += adjustment;
        }
    });
}

/// `RecomputeOffsetsFromIntent` (:1582-1615): returns whether an offset was re-seated.
fn recompute_offsets_from_intent(scroll_viewer: &DependencyObject) -> bool {
    // A running animated scroll already moves toward its target; the next layout seats it.
    if presenter(scroll_viewer).is_some_and(|p| scroll_content_presenter_managed::is_scroll_animation_in_progress(&p)) {
        return false;
    }
    let Some((horizontal_intent, vertical_intent)) =
        with_data(scroll_viewer, |data| (data.horizontal_offset_intent, data.vertical_offset_intent))
    else {
        return false;
    };
    let mut changed = false;
    if let Some(intent) = vertical_intent {
        let clamped = intent.min(ScrollViewer::scrollable_height(scroll_viewer)).max(0.0);
        if (ScrollViewer::vertical_offset(scroll_viewer) - clamped).abs() > 0.5 {
            change_view_internal(scroll_viewer, None, Some(clamped));
            changed = true;
        }
    }
    if let Some(intent) = horizontal_intent {
        let clamped = intent.min(ScrollViewer::scrollable_width(scroll_viewer)).max(0.0);
        if (ScrollViewer::horizontal_offset(scroll_viewer) - clamped).abs() > 0.5 {
            change_view_internal(scroll_viewer, Some(clamped), None);
            changed = true;
        }
    }
    changed
}

/// `ChangeViewInternal` (:1621-1635): a framework correction that leaves the intents alone.
pub(crate) fn change_view_internal(scroll_viewer: &DependencyObject, horizontal: Option<f64>, vertical: Option<f64>) {
    let was_internal = with_data(scroll_viewer, |data| std::mem::replace(&mut data.is_internal_offset_adjustment, true));
    change_view_unchecked(scroll_viewer, horizontal, vertical, None, true);
    if let Some(was_internal) = was_internal {
        with_data(scroll_viewer, |data| data.is_internal_offset_adjustment = was_internal);
    }
}

/// `ChangeView` with the validation of its arguments, and with `snaps_zoom` the snap of its zoom factor.
fn change_view_to(
    scroll_viewer: &DependencyObject,
    horizontal: Option<f64>,
    vertical: Option<f64>,
    mut zoom: Option<f32>,
    disable_animation: bool,
    snaps_zoom: bool,
) -> Result<bool, PropertyError> {
    let finite = horizontal.is_none_or(f64::is_finite)
        && vertical.is_none_or(f64::is_finite)
        && zoom.is_none_or(|factor| factor.is_finite() && factor > 0.0);
    if !finite {
        return Err(PropertyError::InvalidValue);
    }
    if snaps_zoom && (horizontal.is_some() || vertical.is_some() || zoom.is_some()) {
        let target = zoom.unwrap_or_else(|| ScrollViewer::zoom_factor(scroll_viewer));
        let snapped = scroll_viewer_snap_points::adjust_zoom_factor_for_snap_points(scroll_viewer, target);
        if snapped != target {
            zoom = Some(snapped);
        }
    }
    Ok(change_view_unchecked(scroll_viewer, horizontal, vertical, zoom, disable_animation))
}

/// `ChangeView(h, v, zoom, disableAnimation)` (:1448-1503) after argument validation: arms the
/// offset intents unless this is a framework correction.
fn change_view_unchecked(
    scroll_viewer: &DependencyObject,
    horizontal: Option<f64>,
    vertical: Option<f64>,
    zoom: Option<f32>,
    disable_animation: bool,
) -> bool {
    if !with_data(scroll_viewer, |data| data.is_internal_offset_adjustment).unwrap_or(true) {
        let horizontal_intent = horizontal.map(|h| validate_horizontal_offset_intent(scroll_viewer, h, zoom));
        let vertical_intent = vertical.map(|v| validate_vertical_offset_intent(scroll_viewer, v, zoom));
        with_data(scroll_viewer, |data| {
            if horizontal_intent.is_some() {
                data.horizontal_offset_intent = horizontal_intent;
            }
            if vertical_intent.is_some() {
                data.vertical_offset_intent = vertical_intent;
            }
        });
    }
    if horizontal.is_none() && vertical.is_none() && zoom.is_none() {
        return true; // nothing to do
    }
    // The properties lag behind the presenter, and a handler of ViewChanging may want its old view back.
    let (current_h, current_v) = current_presenter_offsets(scroll_viewer);
    let vertical_changed =
        vertical.is_some_and(|v| v != get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET) || v != current_v);
    let horizontal_changed =
        horizontal.is_some_and(|h| h != get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET) || h != current_h);
    let zoom_changed = zoom.is_some_and(|z| f64::from(z) != get_f64(scroll_viewer, PROP_SCROLLVIEWER_ZOOMFACTOR));
    // To the place where the content just is: that stops it there.
    let is_coasting = || presenter(scroll_viewer).is_some_and(|p| scroll_content_presenter_managed::is_coasting(&p));
    if !(vertical_changed || horizontal_changed || zoom_changed || is_coasting()) {
        return false;
    }
    change_view_core(scroll_viewer, horizontal, vertical, zoom, disable_animation, true)
}

/// `ChangeViewCore` (:1637-1655): with `should_snap`, a mandatory snap type moves the requested
/// offsets onto a snap point before they reach the presenter (`AdjustOffsetsForSnapPoints`,
/// `ScrollViewer.SnapPoints.cs:14-51`).
fn change_view_core(
    scroll_viewer: &DependencyObject,
    mut horizontal: Option<f64>,
    mut vertical: Option<f64>,
    zoom: Option<f32>,
    disable_animation: bool,
    should_snap: bool,
) -> bool {
    if horizontal.is_none() && vertical.is_none() && zoom.is_none() {
        return false;
    }
    if should_snap {
        scroll_viewer_snap_points::adjust_offsets_for_snap_points(
            scroll_viewer,
            &mut horizontal,
            &mut vertical,
            zoom,
            true,
        );
    }
    if zoom.is_some() {
        with_data(scroll_viewer, |data| data.requested_zoom_factor = zoom);
    }
    scroll_viewer_managed::change_view_native(
        presenter(scroll_viewer).as_deref(),
        horizontal,
        vertical,
        zoom,
        disable_animation,
    )
}

/// `OnVerticalScrollBarScrolled` / `OnHorizontalScrollBarScrolled` (:1148-1205): WinUI ignores
/// the bar's SmallChange/LargeChange and scrolls 16 px or the ScrollViewer's size, animated;
/// a thumb drag or any other event applies the bar's value at once. An `IScrollInfo` provider moves
/// by its own line and page, as with the keys (`ScrollViewer::HandleVerticalScroll`,
/// ScrollViewer_Partial.cpp:3104, and `HandleHorizontalScroll`, :3208).
extern "C" fn on_scroll_bar_scrolled(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(event) = args.payload::<ScrollEventArgs>().copied() else {
        return;
    };
    let Some(scroll_viewer) = uno_props::namescope::templated_parent(sender)
        .filter(|owner| is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), owner.type_index()))
    else {
        return;
    };
    let vertical = crate::scrolling::ScrollBar::orientation(sender) == 0;
    let key = match event.scroll_event_type {
        ScrollEventType::SmallDecrement => Some(if vertical { VK_UP } else { VK_LEFT }),
        ScrollEventType::SmallIncrement => Some(if vertical { VK_DOWN } else { VK_RIGHT }),
        ScrollEventType::LargeDecrement => Some(VK_PAGE_UP),
        ScrollEventType::LargeIncrement => Some(VK_PAGE_DOWN),
        _ => None,
    };
    if let Some(key) = key
        && presenter(&scroll_viewer).is_some_and(|p| crate::scroll_content_presenter::scroll_info_provider(&p).is_some())
    {
        clear_offset_intents(&scroll_viewer);
        scroll_in_direction(&scroll_viewer, key, !vertical);
        return;
    }
    let size = UIElement::render_size(&scroll_viewer);
    let (offset, page) = if vertical {
        (ScrollViewer::vertical_offset(&scroll_viewer), f64::from(size.height))
    } else {
        (ScrollViewer::horizontal_offset(&scroll_viewer), f64::from(size.width))
    };
    let (immediate, target) = match event.scroll_event_type {
        ScrollEventType::LargeIncrement => (false, offset + page),
        ScrollEventType::LargeDecrement => (false, offset - page),
        ScrollEventType::SmallIncrement => (false, offset + 16.0),
        ScrollEventType::SmallDecrement => (false, offset - 16.0),
        _ => (true, event.new_value),
    };
    if !target.is_finite() {
        return;
    }
    // Scroll bar interactions are explicit requests: arm the intent so the post-layout recompute
    // does not snap back to a stale programmatic one.
    if vertical {
        let intent = validate_vertical_offset_intent(&scroll_viewer, target, None);
        with_data(&scroll_viewer, |data| data.vertical_offset_intent = Some(intent));
        change_view_core(&scroll_viewer, None, Some(target), None, immediate, true);
    } else {
        let intent = validate_horizontal_offset_intent(&scroll_viewer, target, None);
        with_data(&scroll_viewer, |data| data.horizontal_offset_intent = Some(intent));
        change_view_core(&scroll_viewer, Some(target), None, None, immediate, true);
    }
    // `OnScrollBarThumbDragCompleted` (ScrollViewer_Partial.cpp:5493-5510): the hide starts, also
    // when the pointer is still on the bar.
    if event.scroll_event_type == ScrollEventType::EndScroll {
        change_visual_state(&scroll_viewer, true);
    }
}

/// `ComputeZoomedOffsetWithMinimalChange` (Uno `ScrollContentPresenter.mux.cs:316-345`): the
/// offset that brings `[child_start, child_end]` into `[viewport_start, viewport_end]` with the
/// smallest change.
fn offset_with_minimal_change(
    viewport_start: f64,
    viewport_end: f64,
    child_start: f64,
    child_end: f64,
) -> f64 {
    let above = child_start < viewport_start && child_end < viewport_end;
    let below = child_end > viewport_end && child_start > viewport_start;
    let larger = (child_end - child_start) > (viewport_end - viewport_start);
    if (above && !larger) || (below && larger) {
        // Cases 1 & 4: align the child's top with the viewport's top.
        child_start
    } else if above || below {
        // Cases 2 & 3: align the child's bottom with the viewport's bottom.
        child_end - viewport_end + viewport_start
    } else {
        // Cases 5 & 6: entirely within or spanning the viewport.
        viewport_start
    }
}

/// `OnBringIntoViewRequested` (WinUI `ScrollViewer::OnBringIntoViewRequested`,
/// ScrollViewer_Partial.cpp:2992-3098; Uno `ScrollContentPresenter.OnBringIntoViewRequested`,
/// ScrollContentPresenter.mux.cs:73-153). The request reaches the ScrollViewer after its
/// presenter retargeted it into the presenter's (viewport) space (ui_element.rs). Compute the
/// target offsets from the target rect, alignment ratios and offsets, scroll with ChangeView
/// (animated when `AnimationDesired`), and hand an adjusted request upward for outer scrollers.
/// An `IScrollInfo` provider keeps its offsets, which count items: its `MakeVisible` does nothing
/// (OrientedVirtualizingPanel_Partial.cpp:484-504), and the list scrolls it.
fn scroll_viewer_on_bring_into_view_requested(
    scroll_viewer: &Strong<DependencyObject>,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(presenter) = presenter(scroll_viewer) else {
        return;
    };
    let Some(payload) = args.payload::<BringIntoViewRequestedEventArgs>() else {
        return;
    };
    let target_element = payload.target_element.clone();
    let target_rect = payload.target_rect;
    let animation_desired = payload.animation_desired;
    let horizontal_ratio = payload.horizontal_alignment_ratio;
    let vertical_ratio = payload.vertical_alignment_ratio;
    let horizontal_offset_request = payload.horizontal_offset;
    let vertical_offset_request = payload.vertical_offset;
    let from_focus = payload.from_focus;
    // Ignore requests for this ScrollViewer itself (an outer scroller fulfills those) and for
    // elements outside its subtree (a sibling's request that bubbled here).
    if target_element.ptr_eq(scroll_viewer) || !is_self_or_ancestor(&target_element, scroll_viewer) {
        return;
    }
    if is_collapsed(&target_element) {
        return;
    }
    // `BringIntoViewOnFocusChange` (default true) suppresses focus-driven scrolling
    // (ScrollViewer_Partial.cpp:3060-3085; the property is `BringIntoViewOnFocusChangeImpl`).
    if from_focus
        && !matches!(
            scroll_viewer.get_value(PropertyIndex(PROP_SCROLLVIEWER_BRINGINTOVIEWONFOCUSCHANGE)),
            Value::Bool(true)
        )
    {
        return;
    }
    let viewport = UIElement::render_size(&presenter);
    let (viewport_w, viewport_h) = (f64::from(viewport.width), f64::from(viewport.height));
    if viewport_w <= 0.0 || viewport_h <= 0.0 {
        return;
    }
    let offset_x = crate::scroll_content_presenter::ScrollContentPresenter::horizontal_offset(&presenter);
    let offset_y = crate::scroll_content_presenter::ScrollContentPresenter::vertical_offset(&presenter);
    let scrollable_w = ScrollViewer::scrollable_width(scroll_viewer);
    let scrollable_h = ScrollViewer::scrollable_height(scroll_viewer);

    // The target rect is in the presenter's space; the content is arranged at the negative
    // offset, so adding the current offset gives content coordinates (zoom is 1 until 07-19).
    let mut x = target_rect.x + offset_x;
    let mut y = target_rect.y + offset_y;
    let mut width = target_rect.width;
    let mut height = target_rect.height;
    if !horizontal_ratio.is_nan() {
        x += (width - viewport_w) * horizontal_ratio;
        width = viewport_w;
    }
    if !vertical_ratio.is_nan() {
        y += (height - viewport_h) * vertical_ratio;
        height = viewport_h;
    }
    let mut target_x = offset_with_minimal_change(offset_x, offset_x + viewport_w, x, x + width).clamp(0.0, scrollable_w);
    let mut target_y = offset_with_minimal_change(offset_y, offset_y + viewport_h, y, y + height).clamp(0.0, scrollable_h);

    // Apply as much of the requested offset as stays within the scrollable range.
    let mut applied_x = 0.0;
    if horizontal_offset_request != 0.0 && target_x >= 0.0 && target_x <= scrollable_w {
        applied_x = if horizontal_offset_request > 0.0 {
            target_x.min(horizontal_offset_request)
        } else {
            -(scrollable_w - target_x).min(-horizontal_offset_request)
        };
        target_x -= applied_x;
    }
    let mut applied_y = 0.0;
    if vertical_offset_request != 0.0 && target_y >= 0.0 && target_y <= scrollable_h {
        applied_y = if vertical_offset_request > 0.0 {
            target_y.min(vertical_offset_request)
        } else {
            -(scrollable_h - target_y).min(-vertical_offset_request)
        };
        target_y -= applied_y;
    }

    if crate::scroll_content_presenter::scroll_info_provider(&presenter).is_some() {
        (target_x, target_y, applied_x, applied_y) = (offset_x, offset_y, 0.0, 0.0);
    } else if target_x != offset_x || target_y != offset_y {
        // `Scroller.ChangeView` (ScrollContentPresenter.mux.cs:131): a programmatic request that
        // arms the offset intents.
        change_view_unchecked(scroll_viewer, Some(target_x), Some(target_y), None, !animation_desired);
    }

    // Where the target sits in the viewport after the scroll; without the applied offset shift,
    // so an outer scroller does not count it twice.
    let next_rect = Rect {
        x: x - target_x - applied_x,
        y: y - target_y - applied_y,
        width: width.min(viewport_w),
        height: height.min(viewport_h),
    };
    let viewport_rect = Rect { x: 0.0, y: 0.0, width: viewport_w, height: viewport_h };
    let intersects = next_rect.x < viewport_rect.x + viewport_rect.width
        && viewport_rect.x < next_rect.x + next_rect.width
        && next_rect.y < viewport_rect.y + viewport_rect.height
        && viewport_rect.y < next_rect.y + next_rect.height;
    if intersects {
        // Hand a portion of this ScrollViewer upward in its own space for an outer scroller.
        let mapped = transform_bounds(&UIElement::transform_to_visual(&presenter, Some(scroll_viewer)), next_rect);
        if let Some(payload) = args.payload_mut::<BringIntoViewRequestedEventArgs>() {
            payload.target_rect = mapped;
            payload.target_element = scroll_viewer.clone();
            payload.horizontal_offset = horizontal_offset_request - applied_x;
            payload.vertical_offset = vertical_offset_request - applied_y;
        }
    } else {
        // Nothing of this ScrollViewer needs to be brought into view.
        args.set_handled(true);
    }
}

/// `GetDelta` (:1878-1898): the arrow-key line as a function of the ScrollViewer's length,
/// reverse-engineered from WinUI by Uno.
fn arrow_key_delta(length: f64) -> f64 {
    let length = (length.round() - 16.0).max(0.0) as i64;
    let mut result = 2 + length / 20 * 3;
    result += match length % 20 {
        0 => 0,
        1..=7 => 1,
        8..=14 => 2,
        _ => 3,
    };
    result as f64
}

/// Scrolls one axis as an arrow, page, Home or End key does, and returns whether the offset
/// changed; `None` when the axis cannot scroll. Shared by [`on_key_down`] and the lists
/// (`Selector::ElementScrollViewerScrollInDirection`, Selector_Partial.cpp:3556-3664), and by
/// [`on_scroll_bar_scrolled`] for an `IScrollInfo` provider, which moves by its own line and page
/// (OrientedVirtualizingPanel_Partial.cpp:100-220).
pub(crate) fn scroll_in_direction(scroll_viewer: &DependencyObject, key: u32, horizontal: bool) -> Option<bool> {
    use crate::virtualization::oriented_virtualizing_panel as ovp;
    let presenter = presenter(scroll_viewer)?;
    let can_scroll = if horizontal {
        crate::scroll_content_presenter::can_horizontally_scroll(&presenter)
    } else {
        crate::scroll_content_presenter::can_vertically_scroll(&presenter)
    };
    if !can_scroll {
        return None;
    }
    let size = UIElement::render_size(scroll_viewer);
    let offset = || {
        let (x, y) = scroll_content_presenter_managed::target_offsets(&presenter);
        if horizontal { x } else { y }
    };
    let provider = crate::scroll_content_presenter::scroll_info_provider(&presenter);
    if provider.is_some() {
        // The way counts from where the list stands, and one that ends there is no `ChangeView`.
        scroll_content_presenter_managed::stop_fling_and_publish_final_offsets(&presenter);
    }
    let old = offset();
    let (length, scrollable) = if horizontal {
        (f64::from(size.width), ScrollViewer::scrollable_width(scroll_viewer))
    } else {
        (f64::from(size.height), ScrollViewer::scrollable_height(scroll_viewer))
    };
    let back = matches!(key, VK_UP | VK_LEFT | VK_PAGE_UP);
    let sign = if back { -1.0 } else { 1.0 };
    let new = match (key, &provider) {
        (VK_HOME, _) => 0.0,
        (VK_END, _) => scrollable,
        (VK_PAGE_UP | VK_PAGE_DOWN, Some(panel)) => {
            old + sign * if horizontal { ovp::viewport_width(panel) } else { ovp::viewport_height(panel) }
        }
        (VK_PAGE_UP | VK_PAGE_DOWN, None) => old + sign * length,
        (_, Some(panel)) => {
            let mut line = sign * 16.0;
            if horizontal {
                ovp::translate_horizontal_pixel_delta_to_offset(panel, &mut line)
            } else {
                ovp::translate_vertical_pixel_delta_to_offset(panel, &mut line)
            }
        }
        (_, None) => old + sign * arrow_key_delta(length),
    };
    let new = if back { new.max(0.0) } else { new.min(scrollable) };
    let (x, y) = if horizontal { (Some(new), None) } else { (None, Some(new)) };
    change_view_unchecked(scroll_viewer, x, y, None, true);
    Some(!scroll_content_presenter_managed::are_close(old, offset()))
}

/// `OnKeyDown` (:1766-1876).
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some((key, original_key)) = args.payload::<KeyRoutedEventArgs>().map(|key| (key.key(), key.original_key())) else {
        return;
    };
    with_data(sender, |data| data.prefer_mouse_indicators = false);
    let Some(scroll_viewer) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if presenter(&scroll_viewer).is_none() {
        return;
    }
    // WinUI stops keyboard scrolling when the templated parent handles it.
    if scroll_viewer_mux_internal::templated_parent_handles_scrolling(&scroll_viewer) {
        return;
    }
    let (should_scroll, should_move_focus) = handle_key_down_for_xy_navigation(&scroll_viewer, original_key);
    if !should_scroll {
        return;
    }
    if !matches!(key, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_PAGE_UP | VK_PAGE_DOWN | VK_HOME | VK_END) {
        return;
    }
    let mut handled = args.handled();
    if matches!(ContentControl::content(&scroll_viewer), Value::Object(ref content) if crate::ui_element::is_ui_element(content)) {
        if let Some(scrolled) = scroll_in_direction(&scroll_viewer, key, matches!(key, VK_LEFT | VK_RIGHT)) {
            handled = scrolled;
        }
        handled |= matches!(key, VK_PAGE_UP | VK_PAGE_DOWN);
    }
    if handled && should_move_focus {
        // Keep bubbling so that focus can move.
        handled = false;
    }
    args.set_handled(handled);
}

/// Whether this `(horizontal, vertical, zoom)` is another view than the last one of the presenter.
pub(crate) fn is_new_view(scroll_viewer: &DependencyObject, (horizontal, vertical, zoom): (f64, f64, f32)) -> bool {
    let (last_horizontal, last_vertical) = current_presenter_offsets(scroll_viewer);
    let last_zoom = with_data(scroll_viewer, |data| data.announced.map(|(_, _, zoom)| zoom)).flatten();
    !scroll_content_presenter_managed::are_close(horizontal, last_horizontal)
        || !scroll_content_presenter_managed::are_close(vertical, last_vertical)
        || zoom != last_zoom.unwrap_or_else(|| ScrollViewer::zoom_factor(scroll_viewer))
}

/// `OnPresenterScrolled` (:1208-1254) and `OnPresenterZoomed` (:1256-1267), called by the managed
/// presenter with its new `(horizontal, vertical, zoom)`. ViewChanging comes first, while the properties
/// still have the old view. The presenter has the new one already, so a handler that scrolls has the last
/// word: its own view is published by then, and this one is dropped.
pub(crate) fn on_presenter_scrolled(
    scroll_viewer: &Strong<DependencyObject>,
    (horizontal, vertical, zoom): (f64, f64, f32),
    end: (f64, f64, f32),
    is_inertial: bool,
    is_intermediate: bool,
) {
    let view = |(horizontal_offset, vertical_offset, zoom_factor)| ScrollViewerView { horizontal_offset, vertical_offset, zoom_factor };
    let is_new = is_new_view(scroll_viewer, (horizontal, vertical, zoom));
    let count = with_data(scroll_viewer, |data| {
        data.view_count = data.view_count.wrapping_add(1);
        data.announced = is_new.then_some((horizontal, vertical, zoom));
        data.view_count
    });
    if is_new {
        raise_view_changing(scroll_viewer, view((horizontal, vertical, zoom)), view(end), is_inertial);
        if with_data(scroll_viewer, |data| data.view_count) != count {
            return;
        }
    }
    with_data(scroll_viewer, |data| {
        data.announced = None;
        data.pending_horizontal_offset = horizontal;
        data.pending_vertical_offset = vertical;
    });
    if zoom != ScrollViewer::zoom_factor(scroll_viewer) {
        // The offsets first: the new sizes are compared with them.
        apply_offsets(scroll_viewer, is_intermediate);
        set_internal(scroll_viewer, PROP_SCROLLVIEWER_ZOOMFACTOR, Value::F64(f64::from(zoom)));
        update_dimension_properties(scroll_viewer, UIElement::render_size(scroll_viewer));
        raise_view_changed(scroll_viewer, is_intermediate);
    } else if is_intermediate {
        request_update(scroll_viewer);
    } else {
        update(scroll_viewer, false);
    }
}

/// `RaiseViewChanging` (ScrollViewer_Partial.cpp:14684).
pub(crate) fn raise_view_changing(
    scroll_viewer: &DependencyObject,
    next_view: ScrollViewerView,
    final_view: ScrollViewerView,
    is_inertial: bool,
) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(ScrollViewerViewChangingEventArgs { next_view, final_view, is_inertial });
    raise_direct_event(scroll_viewer, EventIndex(EVENT_SCROLLVIEWER_VIEWCHANGING), &mut args);
}

fn raise_view_changed(scroll_viewer: &DependencyObject, is_intermediate: bool) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(ScrollViewerViewChangedEventArgs { is_intermediate });
    raise_direct_event(scroll_viewer, EventIndex(EVENT_SCROLLVIEWER_VIEWCHANGED), &mut args);
}

/// `RaiseDirectManipulationStarted` (ScrollViewer_Partial.cpp:14999).
pub(crate) fn raise_direct_manipulation_started(scroll_viewer: &DependencyObject) {
    let event = EventIndex(EVENT_SCROLLVIEWER_DIRECTMANIPULATIONSTARTED);
    raise_direct_event(scroll_viewer, event, &mut RoutedEventArgs::new());
}

/// `RaiseDirectManipulationCompleted` (ScrollViewer_Partial.cpp:15017).
pub(crate) fn raise_direct_manipulation_completed(scroll_viewer: &DependencyObject) {
    let event = EventIndex(EVENT_SCROLLVIEWER_DIRECTMANIPULATIONCOMPLETED);
    raise_direct_event(scroll_viewer, event, &mut RoutedEventArgs::new());
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

/// `RequestUpdate` (:1274-1289): one deferred intermediate update at a time.
fn request_update(scroll_viewer: &Strong<DependencyObject>) {
    if with_data(scroll_viewer, |data| std::mem::replace(&mut data.has_pending_update, true)).unwrap_or(true) {
        return;
    }
    let key = address(scroll_viewer);
    PENDING_UPDATES.with(|pending| pending.borrow_mut().push((key, scroll_viewer.downgrade())));
    if !uno_dispatch::run_async(uno_dispatch::CoreDispatcherPriority::Normal, run_pending_update, key as *mut c_void) {
        // No dispatcher on this thread: apply the update now rather than drop it.
        PENDING_UPDATES.with(|pending| pending.borrow_mut().retain(|(existing, _)| *existing != key));
        update(scroll_viewer, true);
    }
}

extern "C" fn run_pending_update(ctx: *mut c_void) {
    let key = ctx as usize;
    let scroll_viewer = PENDING_UPDATES.with(|pending| {
        let mut pending = pending.borrow_mut();
        let index = pending.iter().position(|(existing, _)| *existing == key)?;
        pending.remove(index).1.upgrade()
    });
    if let Some(scroll_viewer) = scroll_viewer {
        apply_pending_update(&scroll_viewer);
    }
}

/// Applies a deferred intermediate update now, for a caller that reads the offsets.
pub(crate) fn apply_pending_update(scroll_viewer: &Strong<DependencyObject>) {
    if with_data(scroll_viewer, |data| data.has_pending_update).unwrap_or(false) {
        update(scroll_viewer, true);
    }
}

/// `Update(isIntermediate)` (:1291-1330).
fn update(scroll_viewer: &Strong<DependencyObject>, is_intermediate: bool) {
    apply_offsets(scroll_viewer, is_intermediate);
    raise_view_changed(scroll_viewer, is_intermediate);
}

/// The offsets of the presenter become the ones of the ScrollViewer.
fn apply_offsets(scroll_viewer: &Strong<DependencyObject>, is_intermediate: bool) {
    let Some((horizontal, vertical)) = with_data(scroll_viewer, |data| {
        data.has_pending_update = false;
        (data.pending_horizontal_offset, data.pending_vertical_offset)
    }) else {
        return;
    };
    let old_horizontal = get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET);
    let old_vertical = get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET);
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET, Value::F64(horizontal));
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET, Value::F64(vertical));
    if (old_horizontal != horizontal || old_vertical != vertical)
        && AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED)
        && let Some(peer) = automation_peer_for(scroll_viewer)
    {
        scroll_viewer_automation_peer::ScrollViewerAutomationPeer::raise_automation_events(
            &peer,
            get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTWIDTH),
            get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT),
            get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH),
            get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT),
            0.0,
            0.0,
            old_horizontal,
            old_vertical,
        );
    }
    if !is_intermediate && (old_horizontal != horizontal || old_vertical != vertical) {
        UIElement::invalidate_arrange(scroll_viewer);
    }
    // `CScrollViewer::OnContentOffsetChanged` (ScrollViewer.cpp:68-70): content moved under the
    // pointer, so the previous pointer message is replayed after the tick.
    if (old_horizontal != horizontal || old_vertical != vertical)
        && let Some(root) = crate::content_root::root_state_for_element(scroll_viewer)
    {
        crate::input_manager::request_replay_previous_pointer_update(root.input_state());
    }
    // `InvalidateScrollInfoImpl` (ScrollViewer_Partial.cpp:4909) shows the indicators for every
    // change of an offset; here only for one that a pan, the wheel or an animation makes.
    if (old_horizontal != horizontal || old_vertical != vertical)
        && crate::live_tree::is_live(scroll_viewer)
        && scroll_viewer_mux_internal::is_in_manipulation(scroll_viewer)
    {
        show_indicators(scroll_viewer);
    }
}

/// The wheel subscription Uno's presenter makes on its ScrollViewer
/// (`ScrollContentPresenter.Managed.cs:250-251`).
extern "C" fn on_pointer_wheel_changed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    with_data(sender, |data| data.prefer_mouse_indicators = true);
    if let Some(presenter) = presenter(sender) {
        scroll_content_presenter_managed::pointer_wheel_scroll(&presenter, args);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ScrollViewer`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ScrollViewer;

impl ScrollViewer {
    /// `ViewChanged`.
    pub const VIEW_CHANGED: EventIndex = EventIndex(EVENT_SCROLLVIEWER_VIEWCHANGED);

    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SCROLL_VIEWER_VTABLE
    }

    /// Creates a ScrollViewer.
    pub fn create() -> Strong<DependencyObject> {
        create_scroll_viewer(TypeIndex(TYPE_SCROLLVIEWER))
    }

    /// `HorizontalOffset`.
    pub fn horizontal_offset(scroll_viewer: &DependencyObject) -> f64 {
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET)
    }

    /// `VerticalOffset`.
    pub fn vertical_offset(scroll_viewer: &DependencyObject) -> f64 {
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET)
    }

    /// `ScrollableHeight`.
    pub fn scrollable_height(scroll_viewer: &DependencyObject) -> f64 {
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT)
    }

    /// `ScrollableWidth`.
    pub fn scrollable_width(scroll_viewer: &DependencyObject) -> f64 {
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_SCROLLABLEWIDTH)
    }

    /// `ZoomFactor`.
    pub fn zoom_factor(scroll_viewer: &DependencyObject) -> f32 {
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_ZOOMFACTOR) as f32
    }

    /// `ScrollViewer.ZoomToFactor(float factor)`: `ChangeView(null, null, factor, true)` (WinUI's
    /// deprecated equivalent of `ScrollToHorizontalOffset` for the zoom factor). Non-finite and
    /// non-positive factors are rejected with `PropertyError::InvalidValue`. It does not look at the zoom
    /// snap points (ScrollViewer_Partial.cpp:6507).
    pub fn zoom_to_factor(scroll_viewer: &DependencyObject, factor: f32) -> Result<(), PropertyError> {
        change_view_to(scroll_viewer, None, None, Some(factor), true, false).map(|_| ())
    }

    /// The template's `ScrollContentPresenter`, once the template is applied.
    pub fn presenter(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
        presenter(scroll_viewer)
    }

    /// `ChangeView(horizontalOffset, verticalOffset, zoomFactor)`: animated. Non-finite arguments
    /// are rejected with `PropertyError::InvalidValue` and change nothing. Returns whether the
    /// view is changed to exactly what was requested (an out-of-range offset is clamped and
    /// returns `false`, as Uno's presenter reports).
    pub fn change_view(
        scroll_viewer: &DependencyObject,
        horizontal_offset: Option<f64>,
        vertical_offset: Option<f64>,
        zoom_factor: Option<f32>,
    ) -> Result<bool, PropertyError> {
        Self::change_view_with_animation(scroll_viewer, horizontal_offset, vertical_offset, zoom_factor, false)
    }

    /// `ChangeView(horizontalOffset, verticalOffset, zoomFactor, disableAnimation)`. With mandatory zoom
    /// snap points it goes to the nearest one, also when it names no zoom factor (`ChangeViewInternal`,
    /// ScrollViewer_Partial.cpp:3683 and 4291).
    pub fn change_view_with_animation(
        scroll_viewer: &DependencyObject,
        horizontal_offset: Option<f64>,
        vertical_offset: Option<f64>,
        zoom_factor: Option<f32>,
        disable_animation: bool,
    ) -> Result<bool, PropertyError> {
        change_view_to(scroll_viewer, horizontal_offset, vertical_offset, zoom_factor, disable_animation, true)
    }

    /// `ScrollToHorizontalOffset(offset)`: `ChangeView(offset, null, null, true)`.
    pub fn scroll_to_horizontal_offset(scroll_viewer: &DependencyObject, offset: f64) -> Result<(), PropertyError> {
        change_view_to(scroll_viewer, Some(offset), None, None, true, false).map(|_| ())
    }

    /// `ScrollToVerticalOffset(offset)`: `ChangeView(null, offset, null, true)`.
    pub fn scroll_to_vertical_offset(scroll_viewer: &DependencyObject, offset: f64) -> Result<(), PropertyError> {
        change_view_to(scroll_viewer, None, Some(offset), None, true, false).map(|_| ())
    }

    /// `InvalidateScrollInfo`: the presenter is measured again, which recomputes the extent,
    /// viewport and scrollable sizes on the next layout.
    pub fn invalidate_scroll_info(scroll_viewer: &DependencyObject) {
        if let Some(presenter) = presenter(scroll_viewer) {
            UIElement::invalidate_measure(&presenter);
        }
        UIElement::invalidate_arrange(scroll_viewer);
    }

    /// The zoom factor last requested through `ChangeView` (applied by 07-19).
    pub fn requested_zoom_factor(scroll_viewer: &DependencyObject) -> Option<f32> {
        with_data(scroll_viewer, |data| data.requested_zoom_factor).flatten()
    }

    /// `TemplatedParentHandlesScrolling` (internal in WinUI; set by Selector and CalendarView).
    pub fn set_templated_parent_handles_scrolling(scroll_viewer: &DependencyObject, value: bool) {
        scroll_viewer_mux_internal::set_templated_parent_handles_scrolling(scroll_viewer, value);
    }

    /// Whether the presenter's touch fling is subscribed to `CompositionTarget.Rendering`.
    pub fn is_fling_running(scroll_viewer: &DependencyObject) -> bool {
        presenter(scroll_viewer).is_some_and(|p| scroll_content_presenter_managed::is_fling_running(&p))
    }

    /// Whether a touch manipulation, a fling, a wheel motion or an animated scroll owns the
    /// offsets (`IsInManipulation`).
    pub fn is_in_manipulation(scroll_viewer: &DependencyObject) -> bool {
        scroll_viewer_mux_internal::is_in_manipulation(scroll_viewer)
    }

    /// Whether the presenter's wheel motion is subscribed to `CompositionTarget.Rendering`.
    pub fn is_wheel_motion_running(scroll_viewer: &DependencyObject) -> bool {
        presenter(scroll_viewer).is_some_and(|p| scroll_content_presenter_managed::is_wheel_motion_running(&p))
    }

    /// `AnchorRequested`; the payload is
    /// [`AnchorRequestedEventArgs`](crate::scrolling::AnchorRequestedEventArgs).
    pub const ANCHOR_REQUESTED: EventIndex = EventIndex(EVENT_SCROLLVIEWER_ANCHORREQUESTED);

    /// `IScrollAnchorProvider.RegisterAnchorCandidate`: duplicates are allowed. The candidate is
    /// held weakly.
    pub fn register_anchor_candidate(scroll_viewer: &DependencyObject, element: &Strong<DependencyObject>) {
        scroll_viewer_anchoring::register_anchor_candidate(scroll_viewer, element);
    }

    /// `IScrollAnchorProvider.UnregisterAnchorCandidate`: removes one registration.
    pub fn unregister_anchor_candidate(scroll_viewer: &DependencyObject, element: &DependencyObject) {
        scroll_viewer_anchoring::unregister_anchor_candidate(scroll_viewer, element);
    }

    /// `IScrollAnchorProvider.CurrentAnchor`.
    pub fn current_anchor(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
        scroll_viewer_anchoring::current_anchor(scroll_viewer)
    }

    /// `ChainScrollFromDescendant` (internal in Uno): scrolls the ScrollViewer ancestry of
    /// `origin` by a delta that did not come through the pointer pipeline, innermost first,
    /// chaining the residual outwards. Non-finite deltas are rejected.
    pub fn chain_scroll_from_descendant(
        origin: &DependencyObject,
        horizontal_delta: f64,
        vertical_delta: f64,
        is_intermediate: bool,
        is_inertial: bool,
    ) -> crate::scrolling::ChainedScroll {
        crate::scrolling::scroll_viewer_scroll_chaining::chain_scroll_from_descendant(
            origin,
            horizontal_delta,
            vertical_delta,
            is_intermediate,
            is_inertial,
        )
    }

    /// `CompleteChainedScrollFromDescendant` (internal in Uno): ends a chained gesture with a
    /// non-intermediate `ViewChanged`.
    pub fn complete_chained_scroll_from_descendant(origin: &DependencyObject) {
        crate::scrolling::scroll_viewer_scroll_chaining::complete_chained_scroll_from_descendant(origin);
    }

    /// `ClearOffsetIntents` (internal in Uno): forgets the last programmatic offset request, as a
    /// touch press or wheel notch does.
    pub fn clear_offset_intents(scroll_viewer: &DependencyObject) {
        clear_offset_intents(scroll_viewer);
    }
}

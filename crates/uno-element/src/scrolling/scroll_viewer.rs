//! `Microsoft.UI.Xaml.Controls.ScrollViewer`: the scrolling content control, driven by Uno's
//! managed scroll engine (LAYT-05, CTRL-01).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.cs
//! Implements: Microsoft.UI.Xaml.Controls.ScrollViewer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs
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
//! `ViewChanging` is declared by the API model but never raised: Uno's managed ScrollViewer
//! does not raise it (LoopingSelector_Partial.cs:397 notes the same).
//!
//! Deferred: `ChangeView`/`ScrollTo*`, the scroll bars' `Scroll` handling and materialization,
//! the indicator and separator states, keyboard, touch, `TrimOverscroll` and offset intents to
//! 07-40; snap points and zoom to 07-19; anchoring to 07-25; the automation peer,
//! `BringIntoView` and focus to 07-18.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_UNLOADED, EVENT_SCROLLVIEWER_VIEWCHANGED, EVENT_UIELEMENT_POINTERWHEELCHANGED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL,
    PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL, PROP_SCROLLVIEWER_COMPUTEDHORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_COMPUTEDVERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_EXTENTHEIGHT, PROP_SCROLLVIEWER_EXTENTWIDTH,
    PROP_SCROLLVIEWER_HORIZONTALOFFSET, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT, PROP_SCROLLVIEWER_SCROLLABLEWIDTH,
    PROP_SCROLLVIEWER_VERTICALOFFSET, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTWIDTH,
    PROP_UIELEMENT_USELAYOUTROUNDING, TYPE_SCROLLCONTENTPRESENTER, TYPE_SCROLLVIEWER, TYPE_TEXTBLOCK,
};
use uno_props::events::raise_direct_event;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, StructValue, Value};
use uno_types::{RectF, SizeF, Thickness};

use crate::content_control::{
    CONTENT_CONTROL_VTABLE, ContentControl, content_control_for_each_child, content_control_validate_set,
};
use crate::control::{Control, ControlData, control_drain_class_data, create_control_with};
use crate::direct_manipulation::DmHandlerId;
use crate::event_manager::add_handler_record;
use crate::routed_event::EventIndex;
use crate::scrolling::scroll_content_presenter_managed;
use crate::ui_element::{UIElement, is_framework_element};

pub(crate) static SCROLL_VIEWER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCROLLVIEWER),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_scroll_viewer),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(scroll_viewer_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(scroll_viewer_drain_class_data),
    on_apply_template: Some(scroll_viewer_on_apply_template),
    arrange_override: Some(scroll_viewer_arrange),
    ..ClassVTable::EMPTY
};

/// `ScrollViewerViewChangedEventArgs`, carried in the `RoutedEventArgs` payload of `ViewChanged`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollViewerViewChangedEventArgs {
    /// `IsIntermediate`.
    pub is_intermediate: bool,
}

/// `ScrollBarVisibility` values.
const SCROLL_BAR_VISIBILITY_DISABLED: i64 = 0;
const SCROLL_BAR_VISIBILITY_AUTO: i64 = 1;
const SCROLL_BAR_VISIBILITY_VISIBLE: i64 = 3;
/// `ScrollMode.Disabled`.
const SCROLL_MODE_DISABLED: i64 = 0;
/// `Visibility.Visible` / `Collapsed`.
const VISIBLE: i64 = 0;
const COLLAPSED: i64 = 1;
/// `HorizontalAlignment.Stretch` / `VerticalAlignment.Stretch`.
const STRETCH: i64 = 3;

/// Per-ScrollViewer state (`ScrollViewer.cs` fields).
#[derive(Default)]
struct ScrollViewerData {
    /// `_presenter`.
    presenter: Option<Weak<DependencyObject>>,
    /// `_hasPendingUpdate` / `_pendingHorizontalOffset` / `_pendingVerticalOffset`.
    has_pending_update: bool,
    pending_horizontal_offset: f64,
    pending_vertical_offset: f64,
    /// The presenter's direct-manipulation handler (`HookScrollEvents`'s touch half).
    dm_handler: Option<DmHandlerId>,
}

thread_local! {
    /// ScrollViewers with a deferred `Update` queued on the dispatcher, by address.
    static PENDING_UPDATES: RefCell<Vec<(usize, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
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
    scroll_viewer
}

/// Unregisters the presenter's direct-manipulation handler with the ScrollViewer's state.
fn scroll_viewer_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(Some(id)) = with_data(object, |data| data.dm_handler.take()) {
        scroll_content_presenter_managed::unhook_direct_manipulation(id);
    }
    control_drain_class_data(object, out);
}

/// The presenter's `OnUnloaded` (`ScrollContentPresenter.Managed.cs:215-232`): the presenter
/// unloads with its ScrollViewer.
extern "C" fn on_unloaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(presenter) = presenter(sender) {
        scroll_content_presenter_managed::on_unloaded(&presenter);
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

/// Writes a read-only ScrollViewer property; an unchanged value is not written again.
fn set_internal(object: &DependencyObject, property: u32, value: Value) {
    if object.get_value(PropertyIndex(property)) != value {
        // The values written here are finite doubles and enum values of the property's type.
        let _ = object.set_value_internal(PropertyIndex(property), value);
    }
}

/// The resolved `ScrollContentPresenter` part.
fn presenter(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(scroll_viewer, |data| data.presenter.as_ref().and_then(Weak::upgrade)).flatten()
}

/// `OnHorizontalScrollabilityPropertyChanged` / `OnVerticalScrollabilityPropertyChanged`
/// (:130-133).
fn scroll_viewer_property_changed(object: &DependencyObject, change: &PropertyChange) {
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
        _ => {}
    }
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
    // Set the presenter's scrollability before its first measure.
    update_computed_scrollability(scroll_viewer, true);
    update_computed_scrollability(scroll_viewer, false);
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

/// `ArrangeOverride` then `AfterArrange` (:651-672): the dimension properties follow each
/// arrange.
fn scroll_viewer_arrange(scroll_viewer: &DependencyObject, final_rect: RectF) -> SizeF {
    let size = CONTENT_CONTROL_VTABLE
        .find_arrange_override()
        .map(|base| base(scroll_viewer, final_rect))
        .unwrap_or(SizeF { width: final_rect.width, height: final_rect.height });
    update_dimension_properties(scroll_viewer, size);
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
fn calculate_extent(scroll_viewer: &DependencyObject, content: &DependencyObject, horizontal: bool) -> f64 {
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

/// `UpdateDimensionProperties` (:684-842). The extent-changed and automation events are
/// 07-18's; `TrimOverscroll` and offset intents are 07-40's.
fn update_dimension_properties(scroll_viewer: &DependencyObject, own_size: SizeF) {
    let viewport = presenter(scroll_viewer).map(|p| UIElement::render_size(&p)).unwrap_or(own_size);
    let (viewport_width, viewport_height) = (f64::from(viewport.width), f64::from(viewport.height));
    if viewport_width == 0.0 || viewport_height == 0.0 {
        // No valid size yet (:689-699).
        return;
    }
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT, Value::F64(viewport_height));
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH, Value::F64(viewport_width));

    let (extent_width, extent_height) = match ContentControl::content(scroll_viewer) {
        Value::Object(content) if is_framework_element(&content) => (
            calculate_extent(scroll_viewer, &content, true),
            calculate_extent(scroll_viewer, &content, false),
        ),
        _ => (0.0, 0.0),
    };
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT, Value::F64(extent_height));
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_EXTENTWIDTH, Value::F64(extent_width));

    // Zoom is 1 until 07-19.
    let scrollable_height = round4(extent_height - viewport_height).max(0.0);
    let scrollable_width = round4(extent_width - viewport_width).max(0.0);
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_SCROLLABLEHEIGHT, Value::F64(scrollable_height));
    set_internal(scroll_viewer, PROP_SCROLLVIEWER_SCROLLABLEWIDTH, Value::F64(scrollable_width));

    update_computed_scrollability(scroll_viewer, true);
    update_computed_scrollability(scroll_viewer, false);
}

/// `OnPresenterScrolled` (:1208-1254), called by the managed presenter. Snap points are 07-19's.
pub(crate) fn on_presenter_scrolled(scroll_viewer: &Strong<DependencyObject>, horizontal: f64, vertical: f64, is_intermediate: bool) {
    with_data(scroll_viewer, |data| {
        data.pending_horizontal_offset = horizontal;
        data.pending_vertical_offset = vertical;
    });
    if is_intermediate {
        request_update(scroll_viewer);
    } else {
        update(scroll_viewer, false);
    }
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
    if let Some(scroll_viewer) = scroll_viewer
        && with_data(&scroll_viewer, |data| data.has_pending_update).unwrap_or(false)
    {
        update(&scroll_viewer, true);
    }
}

/// `Update(isIntermediate)` (:1291-1330).
fn update(scroll_viewer: &Strong<DependencyObject>, is_intermediate: bool) {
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
    if !is_intermediate && (old_horizontal != horizontal || old_vertical != vertical) {
        UIElement::invalidate_arrange(scroll_viewer);
    }
    let mut args = RoutedEventArgs::new();
    args.set_payload(ScrollViewerViewChangedEventArgs { is_intermediate });
    raise_direct_event(scroll_viewer, EventIndex(EVENT_SCROLLVIEWER_VIEWCHANGED), &mut args);
}

/// The wheel subscription Uno's presenter makes on its ScrollViewer
/// (`ScrollContentPresenter.Managed.cs:250-251`).
extern "C" fn on_pointer_wheel_changed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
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

    /// The template's `ScrollContentPresenter`, once the template is applied.
    pub fn presenter(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
        presenter(scroll_viewer)
    }

    /// Whether the presenter's touch fling is subscribed to `CompositionTarget.Rendering`.
    pub fn is_fling_running(scroll_viewer: &DependencyObject) -> bool {
        presenter(scroll_viewer).is_some_and(|p| scroll_content_presenter_managed::is_fling_running(&p))
    }

    /// Whether a touch manipulation, a fling, a wheel motion or an animated scroll owns the
    /// offsets (`IsInManipulation`).
    pub fn is_in_manipulation(scroll_viewer: &DependencyObject) -> bool {
        presenter(scroll_viewer).is_some_and(|p| scroll_content_presenter_managed::is_in_motion(&p))
    }

    /// Whether the presenter's wheel motion is subscribed to `CompositionTarget.Rendering`.
    pub fn is_wheel_motion_running(scroll_viewer: &DependencyObject) -> bool {
        presenter(scroll_viewer).is_some_and(|p| scroll_content_presenter_managed::is_wheel_motion_running(&p))
    }
}

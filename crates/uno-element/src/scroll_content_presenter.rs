//! `Microsoft.UI.Xaml.Controls.ScrollContentPresenter`: the scrolling content host's layout
//! math (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollContentPresenter_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.Managed.cs
//! Implements: Microsoft.UI.Xaml.Controls.ScrollContentPresenter
//!
//! Layout methods ported from `ScrollContentPresenter_Partial.cpp`:
//! - `MeasureOverride` (:1610-2110): with `CanHorizontallyScroll`/`CanVerticallyScroll` the
//!   child is measured with infinity on the scrollable axis (`childAvailableSize` :1774-1840);
//!   the extent is the child's desired size (`VerifyScrollData` :2035) and the desired size is
//!   clamped to the available size (:2055-2060). The flow-direction infinite-width branch
//!   (:1815-1826) is kept; SemanticZoom, `SizesContentToTemplatedParent` and the actual-size-as-
//!   extent mode belong to ScrollViewer/Phase 7.
//! - `ArrangeOverride` (:2112-2530): `VerifyScrollData(finalSize, extent)` (:2215) updates the
//!   viewport and coerces the offsets, the child is arranged at its desired size stretched to
//!   at least the final size, and `UpdateClip` (:2906-2958) sets or clears the clip.
//! - `VerifyScrollData`/`CoerceOffsets`/`CoerceOffset` (:3123-3255, :2628-2642) and
//!   `ValidateInputOffset` (:2567-2586): offsets clamp to `[0, extent - viewport]`; NaN is
//!   treated as 0 (T-03-41; WinUI fails the set).
//!
//! This file is the WinUI layout half. Uno's managed scrolling half (offsets set by input, the
//! wheel motion, the presenter-to-ScrollViewer notification) is
//! `scrolling/scroll_content_presenter_managed.rs` (07-06, LAYT-05), which keeps its fields in
//! [`ScrollState::managed`] and moves the content through the offsets here. Zoom (07-19)
//! scales the content visual and centres zoomed content smaller than the viewport; snap
//! points are resolved by `scroll_viewer_snap_points.rs`. `BringIntoView` (07-18) and headers
//! stay deferred; the presenter is a scroll client (WinUI's `IsScrollClient` is always true
//! for a ScrollContentPresenter) with no headers.
//! WinUI computes the negated offset for direct manipulation (`offsetX`/`offsetY`, :2258-2269)
//! and Uno applies it to the content visual's `AnchorPoint` (`Managed.cs:495-507`); the port
//! applies the negated offset to the child's arrange rect.
//!
//! `Content` is hosted by the inherited ContentPresenter: only a UIElement content is laid out
//! here, matching Uno's `Content is UIElement` check (`ScrollContentPresenter.cs:113`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_SCROLLCONTENTPRESENTER_CANCONTENTRENDEROUTSIDEBOUNDS,
    PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL,
    PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL, PROP_SCROLLCONTENTPRESENTER_EXTENTHEIGHT,
    PROP_SCROLLCONTENTPRESENTER_EXTENTWIDTH, PROP_SCROLLCONTENTPRESENTER_HORIZONTALOFFSET,
    PROP_SCROLLCONTENTPRESENTER_VERTICALOFFSET, PROP_SCROLLCONTENTPRESENTER_VIEWPORTHEIGHT,
    PROP_SCROLLCONTENTPRESENTER_VIEWPORTWIDTH, TYPE_SCROLLCONTENTPRESENTER,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, ScrollerViewport, StructValue, Value};
use uno_types::{RectF, SizeF};

use crate::content_presenter::{
    CONTENT_PRESENTER_VTABLE, content_presenter_drain_class_data,
    content_presenter_extra, content_presenter_extra_mut, content_presenter_for_each_child,
    content_presenter_measure, content_presenter_validate_set, create_content_presenter_with,
    hosted_ui_element_content, set_content_presenter_extra,
};
use crate::items_presenter::ItemsPresenter;
use crate::virtualization::oriented_virtualizing_panel::{self, OrientedVirtualizingPanel};
use crate::scrolling::scroll_content_presenter_managed::ManagedScrollState;
use crate::scrolling::scroll_viewer::calculate_extent;
use crate::ui_element::{UIElement, is_framework_element};

/// `HorizontalAlignment` and `VerticalAlignment`.
const LEFT_OR_TOP: i64 = 0;
const RIGHT_OR_BOTTOM: i64 = 2;
const STRETCH: i64 = 3;

/// `ScrollData`'s layout state (`ScrollData.h:20-85`): viewport and extent are `XSIZEF`
/// (`f32`); the requested and computed offsets are `DOUBLE` like WinUI's `m_Offset`/
/// `m_ComputedOffset`.
#[derive(Clone, Copy)]
pub(crate) struct ScrollState {
    pub(crate) viewport: SizeF,
    pub(crate) extent: SizeF,
    pub(crate) offset_x: f64,
    pub(crate) offset_y: f64,
    pub(crate) computed_x: f64,
    pub(crate) computed_y: f64,
    /// The zoom factor the content was drawn with. An item panel keeps 1, whatever factor is set, and
    /// a new factor counts only from the next arrange on.
    pub(crate) drawn_zoom: f32,
    /// Uno's managed scrolling fields (`ScrollContentPresenter.Managed.cs:34-69`).
    pub(crate) managed: ManagedScrollState,
}

impl Default for ScrollState {
    fn default() -> Self {
        Self {
            viewport: SizeF::default(),
            extent: SizeF::default(),
            offset_x: 0.0,
            offset_y: 0.0,
            computed_x: 0.0,
            computed_y: 0.0,
            drawn_zoom: 1.0,
            managed: ManagedScrollState::default(),
        }
    }
}

/// The view that a ScrollContentPresenter clips its content to. Uno's hit test takes the clip of the
/// visual, WinUI's the `Clip` that `UpdateClip` sets.
pub(crate) fn view_clip(element: &DependencyObject) -> Option<RectF> {
    if !is_assignable_from(TypeIndex(TYPE_SCROLLCONTENTPRESENTER), element.type_index())
        || bool_property(element, PROP_SCROLLCONTENTPRESENTER_CANCONTENTRENDEROUTSIDEBOUNDS)
    {
        return None;
    }
    let size = UIElement::render_size(element);
    Some(RectF { x: 0.0, y: 0.0, width: size.width, height: size.height })
}

/// The factor by which `presenter` draws its child `element` larger. The transforms and the hit test
/// ask for each element, so this applies no template.
pub(crate) fn drawn_zoom_of(presenter: &DependencyObject, element: &DependencyObject) -> f32 {
    if !is_assignable_from(TypeIndex(TYPE_SCROLLCONTENTPRESENTER), presenter.type_index()) {
        return 1.0;
    }
    let zoom = scroll_state(presenter, |state| state.drawn_zoom);
    if zoom != 1.0 && hosted_ui_element_content(presenter).is_some_and(|content| std::ptr::eq(&*content, element)) {
        zoom
    } else {
        1.0
    }
}

/// `ScrollContentPresenter.HitTest` (ScrollContentPresenter.Managed.cs:234-237): true anywhere
/// in the viewport, so the presenter receives pointer events even when neither it nor its
/// content has a background (a touch drag must still scroll). Uno only calls `HitTest` for
/// points inside the element's bounds (and WinUI's `HitTestLocalInternal` tests the element's
/// own bounds), so the hit is limited to the render bounds `(0, 0, RenderSize)`: a point above
/// a TextBox's inner presenter must not land in that TextBox (08-39 H2).
fn scroll_content_presenter_hit_test_local(element: &DependencyObject, point: uno_types::PointF) -> bool {
    let size = UIElement::render_size(element);
    point.x >= 0.0 && point.y >= 0.0 && point.x < size.width && point.y < size.height
}

/// The presenter's viewport for the effective-viewport walk and BringIntoView
/// (WinUI `CUIElement::IsScroller` + `TransformToGlobalCoordinateSpaceThroughViewports`,
/// uielement.cpp:4545-4565; Uno `ScrollContentPresenter` is a scroll port): its render bounds
/// in its own local space, i.e. the visible window of the content. The content is arranged at
/// the negative offset inside the presenter, so the offset is not part of this rect — the
/// walk transforms the descendant through the presenter's local matrix, which puts the visible
/// content window at `(offset, viewport)` in content space. `ArrangeOverride`'s clip is the
/// same bounds unless `CanContentRenderOutsideBounds` is set. The common
/// `scroller_viewport` step intersects these bounds with explicit clips.
fn scroll_content_presenter_viewport(element: &DependencyObject) -> Option<ScrollerViewport> {
    let size = UIElement::render_size(element);
    Some(ScrollerViewport {
        visible: RectF {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        },
    })
}

pub(crate) static SCROLL_CONTENT_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCROLLCONTENTPRESENTER),
    base: Some(&CONTENT_PRESENTER_VTABLE),
    create: Some(create_scroll_content_presenter),
    validate_set: Some(content_presenter_validate_set),
    on_property_changed: Some(scroll_content_presenter_property_changed),
    default_value: Some(scroll_content_presenter_default_value),
    drain_class_data: Some(content_presenter_drain_class_data),
    for_each_child: Some(content_presenter_for_each_child),
    measure_override: Some(scroll_content_presenter_measure),
    arrange_override: Some(scroll_content_presenter_arrange),
    hit_test_local: Some(scroll_content_presenter_hit_test_local),
    scroller_viewport: Some(scroll_content_presenter_viewport),
    ..ClassVTable::EMPTY
};

fn create_scroll_content_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_content_presenter_with(type_index, &SCROLL_CONTENT_PRESENTER_VTABLE);
    set_content_presenter_extra(&object, ScrollState::default());
    object
}

pub(crate) fn scroll_state<R>(element: &DependencyObject, f: impl FnOnce(&ScrollState) -> R) -> R {
    content_presenter_extra::<ScrollState, _>(element, f)
        .expect("ScrollContentPresenter has scroll state")
}

pub(crate) fn scroll_state_mut<R>(element: &DependencyObject, f: impl FnOnce(&mut ScrollState) -> R) -> R {
    content_presenter_extra_mut::<ScrollState, _>(element, f)
        .expect("ScrollContentPresenter has scroll state")
}

fn bool_property(element: &DependencyObject, property: u32) -> bool {
    matches!(
        element.get_value(PropertyIndex(property)),
        Value::Bool(true)
    )
}

pub(crate) fn can_horizontally_scroll(element: &DependencyObject) -> bool {
    bool_property(element, PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL)
}

pub(crate) fn can_vertically_scroll(element: &DependencyObject) -> bool {
    bool_property(element, PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL)
}

/// The `IScrollInfo` provider hosted by this presenter (WinUI `HookupScrollingComponents`,
/// `ScrollContentPresenter_Partial.cpp:2649-2755`): the content itself when it is an
/// `OrientedVirtualizingPanel`, or the panel of an `ItemsPresenter` content or of an `ItemsControl`
/// whose template is an `ItemsPresenter`.
pub(crate) fn scroll_info_provider(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let content = hosted_ui_element_content(presenter)?;
    if OrientedVirtualizingPanel::is_oriented_virtualizing_panel(&content) {
        return Some(content);
    }
    if crate::items_presenter::is_items_presenter(&content) {
        if ItemsPresenter::items_panel(&content).is_none() {
            // WinUI `HookupScrollingComponents` invokes ApplyTemplate on the ItemsPresenter
            // (`ScrollContentPresenter_Partial.cpp:2686`) so its panel exists before measuring.
            crate::items_presenter::apply_template(&content);
        }
        return ItemsPresenter::items_panel(&content)
            .filter(|panel| OrientedVirtualizingPanel::is_oriented_virtualizing_panel(panel));
    }
    if crate::items_control::is_items_control(&content) {
        // Same as WinUI: materialize the control's ItemsPresenter before deciding whether the
        // content is an `IScrollInfo` provider.
        if crate::control::template_child(&content).is_none() {
            let _ = crate::control::Control::apply_template(&content);
        }
        // A control with a ScrollViewer of its own, such as a ListBox, scrolls its panel itself.
        let child = crate::control::template_child(&content)
            .filter(|child| crate::items_presenter::is_items_presenter(child))?;
        if ItemsPresenter::items_panel(&child).is_none() {
            crate::items_presenter::apply_template(&child);
        }
        return ItemsPresenter::items_panel(&child)
            .filter(|panel| OrientedVirtualizingPanel::is_oriented_virtualizing_panel(panel));
    }
    None
}

/// Introduces the presenter and the provider to each other (the `put_ScrollOwner` half of
/// `HookupScrollingComponents`), and mirrors the presenter's `Can*Scroll` onto the provider
/// (`ScrollViewer::MeasureOverride` `:1963-1964`).
fn hook_scroll_info_provider(presenter: &DependencyObject, provider: &Strong<DependencyObject>) {
    let Some(presenter_strong) = uno_base::Weak::from_ref(presenter).upgrade() else {
        return;
    };
    let hooked = OrientedVirtualizingPanel::scroll_owner(provider)
        .is_some_and(|owner| owner.ptr_eq(&presenter_strong));
    if !hooked {
        OrientedVirtualizingPanel::set_scroll_owner(provider, Some(&presenter_strong));
    }
    OrientedVirtualizingPanel::set_can_horizontally_scroll(provider, can_horizontally_scroll(presenter));
    OrientedVirtualizingPanel::set_can_vertically_scroll(provider, can_vertically_scroll(presenter));
    // Before the panel measures or arranges with a factor of the content before it.
    scroll_state_mut(presenter, |state| state.drawn_zoom = 1.0);
}

/// Mirrors the provider's logical scroll data into the presenter's `ScrollState` so the
/// presenter's read-only `IScrollInfo` properties answer from it.
fn sync_state_from_provider(presenter: &DependencyObject, provider: &DependencyObject) {
    let viewport = SizeF {
        width: oriented_virtualizing_panel::viewport_width(provider) as f32,
        height: oriented_virtualizing_panel::viewport_height(provider) as f32,
    };
    let extent = SizeF {
        width: oriented_virtualizing_panel::extent_width(provider) as f32,
        height: oriented_virtualizing_panel::extent_height(provider) as f32,
    };
    let horizontal = oriented_virtualizing_panel::horizontal_offset(provider);
    let vertical = oriented_virtualizing_panel::vertical_offset(provider);
    scroll_state_mut(presenter, |state| {
        state.viewport = viewport;
        state.extent = extent;
        state.offset_x = horizontal;
        state.offset_y = vertical;
        state.computed_x = horizontal;
        state.computed_y = vertical;
    });
}

fn flow_direction(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

/// `ScrollContentPresenter::CoerceOffset` (`ScrollContentPresenter_Partial.cpp:2628-2642`):
/// clamp to `[0, extent - viewport]`; NaN becomes 0 (T-03-41).
fn coerce_offset(offset: f64, extent: f64, viewport: f64) -> f64 {
    if offset.is_nan() {
        return 0.0;
    }
    let mut value = offset;
    if value > extent - viewport {
        value = extent - viewport;
    }
    if value < 0.0 {
        value = 0.0;
    }
    value
}

/// `ScrollContentPresenter::ValidateInputOffset` (`ScrollContentPresenter_Partial.cpp:2567-2586`).
pub(crate) fn validate_input_offset(offset: f64, min_offset: f64, max_offset: f64) -> f64 {
    if offset.is_nan() {
        // WinUI returns E_FAIL here; the port treats NaN as the minimum (T-03-41).
        return min_offset;
    }
    min_offset.max(offset.min(max_offset))
}

/// `ScrollContentPresenter::VerifyScrollData` (`ScrollContentPresenter_Partial.cpp:3123-3170`)
/// and `CoerceOffsets` (:3170-3255): stores viewport/extent and coerces the offsets. The extent is
/// kept without the zoom factor, which the offsets have to know.
fn verify_scroll_data(element: &DependencyObject, viewport: SizeF, extent: SizeF) {
    let can_h = can_horizontally_scroll(element);
    let can_v = can_vertically_scroll(element);
    scroll_state_mut(element, |state| {
        state.viewport = viewport;
        state.extent = extent;
        let zoom = f64::from(state.managed.zoom_factor);
        state.computed_x = coerce_offset(state.offset_x, f64::from(extent.width) * zoom, f64::from(viewport.width));
        state.computed_y = coerce_offset(state.offset_y, f64::from(extent.height) * zoom, f64::from(viewport.height));
        if !can_h {
            state.offset_x = 0.0;
            state.computed_x = 0.0;
        }
        if !can_v {
            state.offset_y = 0.0;
            state.computed_y = 0.0;
        }
    });
}

/// `ScrollContentPresenter::UpdateClip` (`ScrollContentPresenter_Partial.cpp:2906-2958`): the
/// presenter clips to its bounds unless `CanContentRenderOutsideBounds` (Uno
/// `ScrollContentPresenter.Managed.cs:201` sets the same `InsetClip(0, 0, 0, 0)`).
fn update_clip(element: &DependencyObject) {
    let can_render_outside =
        bool_property(element, PROP_SCROLLCONTENTPRESENTER_CANCONTENTRENDEROUTSIDEBOUNDS);
    let visual = UIElement::element_visual(element);
    if can_render_outside {
        if visual.clip().is_some() {
            visual.set_clip(None);
        }
    } else if visual.clip().is_none() {
        let clip = crate::composition_target::shared_compositor().create_inset_clip();
        let clip = clip.as_clip();
        visual.set_clip(Some(&clip));
    }
}

fn scroll_content_presenter_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = SCROLL_CONTENT_PRESENTER_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    match change.property.0 {
        PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL
        | PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL => UIElement::invalidate_measure(object),
        PROP_SCROLLCONTENTPRESENTER_CANCONTENTRENDEROUTSIDEBOUNDS => {
            UIElement::invalidate_arrange(object)
        }
        _ => {}
    }
}

/// The read-only `IScrollInfo` properties (`ScrollContentPresenter_Partial.cpp:210-370`).
fn scroll_content_presenter_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    let state = content_presenter_extra::<ScrollState, _>(object, |state| *state);
    match property.0 {
        PROP_SCROLLCONTENTPRESENTER_EXTENTWIDTH => {
            state.map(|state| Value::F64(f64::from(state.extent.width)))
        }
        PROP_SCROLLCONTENTPRESENTER_EXTENTHEIGHT => {
            state.map(|state| Value::F64(f64::from(state.extent.height)))
        }
        PROP_SCROLLCONTENTPRESENTER_VIEWPORTWIDTH => {
            state.map(|state| Value::F64(f64::from(state.viewport.width)))
        }
        PROP_SCROLLCONTENTPRESENTER_VIEWPORTHEIGHT => {
            state.map(|state| Value::F64(f64::from(state.viewport.height)))
        }
        PROP_SCROLLCONTENTPRESENTER_HORIZONTALOFFSET => {
            state.map(|state| Value::F64(state.computed_x))
        }
        PROP_SCROLLCONTENTPRESENTER_VERTICALOFFSET => {
            state.map(|state| Value::F64(state.computed_y))
        }
        _ => None,
    }
}

/// `ScrollContentPresenter::MeasureOverride` (`ScrollContentPresenter_Partial.cpp:1610-2110`).
fn scroll_content_presenter_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    if let Some(provider) = scroll_info_provider(element) {
        // The presenter is not the scroll client: the content's `IScrollInfo` is
        // (`IsScrollClient` false, `:1669-1680`), so the child is measured with the real
        // available size and the provider computes the extent/viewport itself.
        hook_scroll_info_provider(element, &provider);
        let size = content_presenter_measure(element, available);
        sync_state_from_provider(element, &provider);
        return size;
    }
    let Some(child) = hosted_ui_element_content(element) else {
        let viewport = scroll_state(element, |state| state.viewport);
        verify_scroll_data(element, viewport, SizeF::default());
        return SizeF::default();
    };

    let mut child_available = available;
    if can_horizontally_scroll(element) {
        child_available.width = f32::INFINITY;
    } else if is_framework_element(&child) && flow_direction(element) != flow_direction(&child) {
        // FlowDirection mismatch still measures at infinite width (:1815-1826).
        child_available.width = f32::INFINITY;
    }
    if can_vertically_scroll(element) {
        child_available.height = f32::INFINITY;
    }

    UIElement::measure(&child, child_available);
    let desired = UIElement::desired_size(&child);

    // The extent is the child's desired size, without the zoom factor.
    let viewport = scroll_state(element, |state| state.viewport);
    verify_scroll_data(element, viewport, desired);

    // `OnScrollContentPresenterMeasured` (ScrollViewer_Partial.cpp:9440; Uno
    // `ScrollContentPresenter.cs:175-178`): an anchoring ScrollViewer re-arranges.
    if let Some(scroller) = crate::scrolling::scroll_content_presenter_managed::scroller(element) {
        crate::scrolling::scroll_viewer_anchoring::on_scroll_content_presenter_measured(&scroller);
    }

    SizeF {
        width: available.width.min(desired.width),
        height: available.height.min(desired.height),
    }
}

/// Arranges zoomed content: it is one picture with its margin, which scales as a whole, and stands in
/// the middle when it is smaller than the view (`Managed.cs:494-504`). So its slot is no larger than
/// itself, or its alignment would move it inside the slot by unscaled pixels.
fn arrange_zoomed(element: &DependencyObject, child: &Strong<DependencyObject>, view: SizeF, zoom: f32) {
    let factor = f64::from(zoom);
    let mut size = (unzoomed_slot(child, true, view.width), unzoomed_slot(child, false, view.height));
    let (margin_x, margin_y) = match child.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(margin)) => (margin.left, margin.top),
        _ => (0.0, 0.0),
    };
    // The second time for content that fills less of a slot than it is given, such as an Image.
    for _ in 0..2 {
        let (offset_x, offset_y) = scroll_state(element, |state| (state.offset_x, state.offset_y));
        let start = |horizontal: bool, offset: f64, size: f64, view: f32, margin: f64| {
            let (size, view) = (size * factor, f64::from(view));
            let can_scroll = if horizontal { can_horizontally_scroll(element) } else { can_vertically_scroll(element) };
            let offset = if can_scroll { coerce_offset(offset, size, view) } else { 0.0 };
            (offset, space_before(child, horizontal, zoom, size, view) - offset + margin * (factor - 1.0))
        };
        let (computed_x, x) = start(true, offset_x, size.0, view.width, margin_x);
        let (computed_y, y) = start(false, offset_y, size.1, view.height, margin_y);
        scroll_state_mut(element, |state| (state.computed_x, state.computed_y) = (computed_x, computed_y));
        UIElement::arrange(child, RectF { x: x as f32, y: y as f32, width: size.0 as f32, height: size.1 as f32 });
        let actual = (calculate_extent(element, child, true), calculate_extent(element, child, false));
        if (actual.0 - size.0).abs() < 0.5 && (actual.1 - size.1).abs() < 0.5 {
            break;
        }
        size = actual;
    }
}

/// The slot of zoomed content on one axis: what it wants, or the view when it stretches to that.
fn unzoomed_slot(child: &DependencyObject, horizontal: bool, view: f32) -> f64 {
    let desired = UIElement::desired_size(child);
    let desired = if horizontal { desired.width } else { desired.height };
    let size = if horizontal { PROP_FRAMEWORKELEMENT_WIDTH } else { PROP_FRAMEWORKELEMENT_HEIGHT };
    let stretches = is_framework_element(child)
        && alignment(child, horizontal) == STRETCH
        && !matches!(child.get_value(PropertyIndex(size)), Value::F64(size) if size.is_finite());
    f64::from(if stretches { desired.max(view) } else { desired })
}

fn alignment(child: &DependencyObject, horizontal: bool) -> i64 {
    let property =
        if horizontal { PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT } else { PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT };
    match child.get_value(PropertyIndex(property)) {
        Value::Enum(alignment) => alignment,
        _ => LEFT_OR_TOP,
    }
}

/// The space before content of this drawn length on one axis: zoomed content stands in the middle, and
/// at zoom 1 the layout aligns it.
pub(crate) fn space_before(child: &DependencyObject, horizontal: bool, zoom: f32, length: f64, view: f64) -> f64 {
    let space = (view - length).max(0.0);
    match alignment(child, horizontal) {
        LEFT_OR_TOP if zoom == 1.0 => 0.0,
        RIGHT_OR_BOTTOM if zoom == 1.0 => space,
        _ => space / 2.0,
    }
}

/// `ScrollContentPresenter::ArrangeOverride` (`ScrollContentPresenter_Partial.cpp:2112-2530`).
fn scroll_content_presenter_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(provider) = scroll_info_provider(element) {
        // The provider arranges its children from the start of its extent; the presenter moves the
        // content by the offset in pixels (`ScrollViewer::ComputePixelOffsets`,
        // ScrollViewer_Partial.cpp:5114-5146).
        hook_scroll_info_provider(element, &provider);
        use oriented_virtualizing_panel as ovp;
        let (x, y) = if ovp::is_horizontal(&provider) {
            (ovp::compute_pixel_offset(&provider, true), ovp::vertical_offset(&provider))
        } else {
            (ovp::horizontal_offset(&provider), ovp::compute_pixel_offset(&provider, false))
        };
        if let Some(child) = hosted_ui_element_content(element) {
            // Rounded as the items are: a negated half rounds the other way, and all of them stand a
            // pixel off.
            let back = |offset: f64| -UIElement::layout_round(element, offset as f32);
            let slot = RectF { x: back(x), y: back(y), width: final_size.width, height: final_size.height };
            UIElement::arrange(&child, slot);
            UIElement::element_visual(&child).set_scale(1.0, 1.0, 1.0);
        }
        update_clip(element);
        sync_state_from_provider(element, &provider);
        return SizeF { width: final_size.width, height: final_size.height };
    }
    let view = SizeF { width: final_size.width, height: final_size.height };
    let (extent, zoom) = scroll_state(element, |state| (state.extent, state.managed.zoom_factor));
    verify_scroll_data(element, view, extent);

    if let Some(child) = hosted_ui_element_content(element) {
        // Zoom scales the content visual (`Visual.Scale`, `ScrollContentPresenter.Managed.cs:513`).
        UIElement::element_visual(&child).set_scale(zoom, zoom, 1.0);
        scroll_state_mut(element, |state| state.drawn_zoom = zoom);
        if zoom == 1.0 {
            let (x, y) = scroll_state(element, |state| (state.computed_x, state.computed_y));
            let desired = UIElement::desired_size(&child);
            UIElement::arrange(
                &child,
                RectF {
                    x: -(x as f32),
                    y: -(y as f32),
                    width: desired.width.max(final_size.width),
                    height: desired.height.max(final_size.height),
                },
            );
        } else {
            arrange_zoomed(element, &child, view, zoom);
        }
    }

    update_clip(element);
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ScrollContentPresenter`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ScrollContentPresenter;

impl ScrollContentPresenter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SCROLL_CONTENT_PRESENTER_VTABLE
    }

    /// Creates an empty ScrollContentPresenter.
    pub fn create() -> Strong<DependencyObject> {
        create_scroll_content_presenter(TypeIndex(TYPE_SCROLLCONTENTPRESENTER))
    }

    /// `IScrollInfo.SetHorizontalOffset`: stores the offset clamped to `[0, extent - viewport]`
    /// when horizontal scrolling is enabled. With an `IScrollInfo` provider the call is
    /// delegated to it (logical units).
    pub fn set_horizontal_offset(presenter: &DependencyObject, offset: f64) {
        if let Some(provider) = scroll_info_provider(presenter) {
            oriented_virtualizing_panel::set_horizontal_offset(&provider, offset);
            sync_state_from_provider(presenter, &provider);
            UIElement::invalidate_arrange(presenter);
            return;
        }
        if !can_horizontally_scroll(presenter) {
            return;
        }
        let (extent, viewport, zoom) = scroll_state(presenter, |state| (state.extent, state.viewport, state.managed.zoom_factor));
        let validated = validate_input_offset(
            offset,
            0.0,
            f64::from(extent.width) * f64::from(zoom) - f64::from(viewport.width),
        );
        let changed = scroll_state_mut(presenter, |state| {
            let changed = state.offset_x != validated;
            state.offset_x = validated;
            changed
        });
        if changed {
            UIElement::invalidate_arrange(presenter);
        }
    }

    /// `IScrollInfo.SetVerticalOffset`. With an `IScrollInfo` provider the call is delegated
    /// to it (logical units).
    pub fn set_vertical_offset(presenter: &DependencyObject, offset: f64) {
        if let Some(provider) = scroll_info_provider(presenter) {
            oriented_virtualizing_panel::set_vertical_offset(&provider, offset);
            sync_state_from_provider(presenter, &provider);
            UIElement::invalidate_arrange(presenter);
            return;
        }
        if !can_vertically_scroll(presenter) {
            return;
        }
        let (extent, viewport, zoom) = scroll_state(presenter, |state| (state.extent, state.viewport, state.managed.zoom_factor));
        let validated = validate_input_offset(
            offset,
            0.0,
            f64::from(extent.height) * f64::from(zoom) - f64::from(viewport.height),
        );
        let changed = scroll_state_mut(presenter, |state| {
            let changed = state.offset_y != validated;
            state.offset_y = validated;
            changed
        });
        if changed {
            UIElement::invalidate_arrange(presenter);
        }
    }

    /// The horizontal offset used by arrange (`ScrollData.m_ComputedOffset.X`).
    pub fn horizontal_offset(presenter: &DependencyObject) -> f64 {
        scroll_state(presenter, |state| state.computed_x)
    }

    /// The vertical offset used by arrange (`ScrollData.m_ComputedOffset.Y`).
    pub fn vertical_offset(presenter: &DependencyObject) -> f64 {
        scroll_state(presenter, |state| state.computed_y)
    }

    /// `ExtentWidth` (`ScrollData.m_extent.Width`).
    pub fn extent_width(presenter: &DependencyObject) -> f32 {
        scroll_state(presenter, |state| state.extent.width)
    }

    /// `ExtentHeight` (`ScrollData.m_extent.Height`).
    pub fn extent_height(presenter: &DependencyObject) -> f32 {
        scroll_state(presenter, |state| state.extent.height)
    }

    /// `ViewportWidth` (`ScrollData.m_viewport.Width`).
    pub fn viewport_width(presenter: &DependencyObject) -> f32 {
        scroll_state(presenter, |state| state.viewport.width)
    }

    /// `ViewportHeight` (`ScrollData.m_viewport.Height`).
    pub fn viewport_height(presenter: &DependencyObject) -> f32 {
        scroll_state(presenter, |state| state.viewport.height)
    }
}

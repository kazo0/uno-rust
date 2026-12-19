//! `ScrollViewer`'s `IScrollAnchorProvider` implementation and element/far-edge scroll anchoring
//! (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.Anchoring.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/AnchorRequestedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.IScrollAnchorProvider,
//!   Microsoft.UI.Xaml.Controls.AnchorRequestedEventArgs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ScrollViewerTests/Given_ScrollViewer_Anchoring.cs
//!
//! Uno ported this file from WinUI's `ScrollViewer_Partial.cpp` (`EnsureAnchorElementSelection`,
//! `ProcessAnchorCandidate`, `ComputeViewportAnchorPoint`, `ComputeElementAnchorPointAndBounds`,
//! `ComputeViewportToElementAnchorPointsDistance`, `PerformPositionAdjustment`, `IsAnchoring`,
//! `IsElementValidAnchor`, `GetDescendantBounds`, `Register/UnregisterAnchorCandidateImpl`,
//! `RaiseAnchorRequested`, `ResetAnchorElement`, `get_CurrentAnchorImpl`) onto the managed
//! ScrollViewer (D-01), so it is the port's source; zoom is 1 throughout, as in Uno.
//!
//! - **Selection.** Before the base arrange, the anchor is the `AnchorRequested` handler's
//!   `Anchor`, else the registered (or handler-edited) candidate that intersects the viewport and
//!   is closest to the viewport's anchor point (`offset + ratio * viewport`).
//! - **Correction.** After the base arrange the anchor's distance from the viewport anchor point
//!   is measured again and the offset shifted by the difference (`PerformPositionAdjustment`), as
//!   a correction that never arms an offset intent. At a far edge with a ratio of 1 the offset
//!   follows extent growth and viewport shrinkage instead.
//! - `OnScrollContentPresenterMeasured` re-arranges the ScrollViewer when the presenter is
//!   measured, so a grandchild's size change still runs the correction (the arrange short-circuit
//!   would otherwise skip the ScrollViewer).
//!
//! Differences: candidates are held weakly and pruned once dropped (T-07-31; Uno holds them
//! strongly); `AnchorRequestedEventArgs` is a payload built per raise, only when a handler is
//! attached, instead of one reused instance.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_SCROLLVIEWER_ANCHORREQUESTED, PROP_FRAMEWORKELEMENT_MARGIN, PROP_SCROLLVIEWER_EXTENTHEIGHT,
    PROP_SCROLLVIEWER_EXTENTWIDTH, PROP_SCROLLVIEWER_HORIZONTALANCHORRATIO, PROP_SCROLLVIEWER_HORIZONTALOFFSET,
    PROP_SCROLLVIEWER_VERTICALANCHORRATIO, PROP_SCROLLVIEWER_VERTICALOFFSET, PROP_SCROLLVIEWER_VIEWPORTHEIGHT,
    PROP_SCROLLVIEWER_VIEWPORTWIDTH, PROP_UIELEMENT_VISIBILITY, TYPE_SCROLLVIEWER,
};
use uno_props::events::{has_handler, raise_direct_event};
use uno_props::{DependencyObject, RoutedEventArgs, StructValue, Value};
use uno_types::{Rect, RectF, SizeF, Thickness};

use crate::content_control::ContentControl;
use crate::routed_event::EventIndex;
use crate::scrolling::scroll_viewer::{self, with_scroll_viewer_data};
use crate::scrolling::scroll_viewer_focus::transform_bounds;
use crate::ui_element::{UIElement, is_framework_element, is_self_or_ancestor, is_ui_element};

/// `c_edgeDetectionTolerance`: within a tenth of a pixel of an edge is at the edge.
const EDGE_DETECTION_TOLERANCE: f64 = 0.1;

/// `AnchorRequestedEventArgs`, the payload of `ScrollViewer.AnchorRequested`. A handler may set
/// `anchor` or edit `anchor_candidates`; both are read back after the raise.
#[derive(Clone, Default)]
pub struct AnchorRequestedEventArgs {
    /// `Anchor`.
    pub anchor: Option<Strong<DependencyObject>>,
    /// `AnchorCandidates`.
    pub anchor_candidates: Vec<Strong<DependencyObject>>,
}

/// The anchoring fields of `ScrollViewer.Anchoring.cs`, kept in `ScrollViewerData`.
#[derive(Default)]
pub(crate) struct AnchoringState {
    /// `m_anchorCandidates` (weak, duplicates allowed as in WinUI Release builds).
    candidates: Vec<Weak<DependencyObject>>,
    /// `m_anchorElement` / `m_anchorElementBounds` / `m_isAnchorElementDirty`.
    anchor_element: Option<Weak<DependencyObject>>,
    anchor_element_bounds: Rect,
    is_anchor_element_dirty: bool,
    /// `m_unzoomedExtentWidth`/`Height`, `m_viewportWidthCache`/`HeightCache`.
    unzoomed_extent: (f64, f64),
    viewport_cache: (f64, f64),
    /// `m_pendingViewportShiftX`/`Y`.
    pending_viewport_shift: (f64, f64),
    /// `m_dimensionsUpdatedInArrange`.
    pub(crate) dimensions_updated_in_arrange: bool,
}

/// What `IsAnchoring` reports per dimension.
#[derive(Clone, Copy, Debug, Default)]
struct Anchoring {
    element_horizontally: bool,
    element_vertically: bool,
    far_edge_horizontally: bool,
    far_edge_vertically: bool,
}

impl Anchoring {
    fn element(&self) -> bool {
        self.element_horizontally || self.element_vertically
    }

    fn any(&self) -> bool {
        self.element() || self.far_edge_horizontally || self.far_edge_vertically
    }
}

fn with_state<R>(scroll_viewer: &DependencyObject, f: impl FnOnce(&mut AnchoringState) -> R) -> Option<R> {
    with_scroll_viewer_data(scroll_viewer, |data| f(&mut data.anchoring))
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn margin(element: &DependencyObject) -> Thickness {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        _ => Thickness::default(),
    }
}

fn same(a: &DependencyObject, b: &DependencyObject) -> bool {
    std::ptr::eq(a, b)
}

/// `Content as UIElement`.
fn content(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match ContentControl::content(scroll_viewer) {
        Value::Object(content) if is_ui_element(&content) => Some(content),
        _ => None,
    }
}

/// `RegisterAnchorCandidate`: duplicates are kept (WinUI Release builds do not dedup).
pub(crate) fn register_anchor_candidate(scroll_viewer: &DependencyObject, element: &Strong<DependencyObject>) {
    with_state(scroll_viewer, |state| {
        state.candidates.retain(|candidate| candidate.upgrade().is_some());
        state.candidates.push(element.downgrade());
        state.is_anchor_element_dirty = true;
    });
}

/// `UnregisterAnchorCandidate`: removes the first registration only (parity with WinUI).
pub(crate) fn unregister_anchor_candidate(scroll_viewer: &DependencyObject, element: &DependencyObject) {
    with_state(scroll_viewer, |state| {
        let index = state
            .candidates
            .iter()
            .position(|candidate| candidate.upgrade().is_some_and(|c| same(&c, element)));
        if let Some(index) = index {
            state.candidates.remove(index);
            state.is_anchor_element_dirty = true;
        }
    });
}

/// `CurrentAnchor`.
pub(crate) fn current_anchor(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if !is_anchoring(scroll_viewer).element() {
        return None;
    }
    content(scroll_viewer)?;
    let shift = with_state(scroll_viewer, |state| state.pending_viewport_shift).unwrap_or_default();
    let viewport = Rect {
        x: get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET) + shift.0,
        y: get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET) + shift.1,
        width: get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH),
        height: get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT),
    };
    ensure_anchor_element_selection(scroll_viewer, viewport);
    anchor_element(scroll_viewer)
}

fn anchor_element(scroll_viewer: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_state(scroll_viewer, |state| state.anchor_element.as_ref().and_then(Weak::upgrade)).flatten()
}

/// `ResetAnchorElement`.
fn reset_anchor_element(scroll_viewer: &DependencyObject) {
    with_state(scroll_viewer, |state| {
        if state.anchor_element.is_some() {
            state.anchor_element = None;
            state.anchor_element_bounds = Rect::default();
            state.is_anchor_element_dirty = false;
        }
    });
}

/// `IsAnchoring` for one dimension: `(element, far_edge)`.
fn is_anchoring_dimension(ratio: f64, offset: f64, viewport: f64, extent: f64) -> (bool, bool) {
    if ratio.is_nan() || viewport == f64::INFINITY {
        return (false, false);
    }
    if ratio == 0.0 || ratio == 1.0 {
        if ratio == 1.0 && offset + viewport - extent > -EDGE_DETECTION_TOLERANCE {
            (false, true)
        } else if !(ratio == 0.0 && offset < EDGE_DETECTION_TOLERANCE) {
            (true, false)
        } else {
            (false, false)
        }
    } else {
        (true, false)
    }
}

/// `IsAnchoring`.
fn is_anchoring(scroll_viewer: &DependencyObject) -> Anchoring {
    let (element_horizontally, far_edge_horizontally) = is_anchoring_dimension(
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALANCHORRATIO),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTWIDTH),
    );
    let (element_vertically, far_edge_vertically) = is_anchoring_dimension(
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALANCHORRATIO),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT),
        get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT),
    );
    Anchoring { element_horizontally, element_vertically, far_edge_horizontally, far_edge_vertically }
}

/// `ComputeAnchorPoint` (also `ComputeViewportAnchorPoint`, zoom 1).
fn compute_anchor_point(scroll_viewer: &DependencyObject, bounds: Rect) -> (f64, f64) {
    let horizontal = get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALANCHORRATIO);
    let vertical = get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALANCHORRATIO);
    (
        if horizontal.is_nan() { f64::NAN } else { bounds.x + horizontal * bounds.width },
        if vertical.is_nan() { f64::NAN } else { bounds.y + vertical * bounds.height },
    )
}

/// `IsElementValidAnchor(element, content)`: visible, and the content or inside it.
fn is_element_valid_anchor(element: &Strong<DependencyObject>, content: &Strong<DependencyObject>) -> bool {
    matches!(element.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(0))
        && is_self_or_ancestor(element, content)
}

/// `GetDescendantBounds`: the descendant's `(0, 0, ActualWidth, ActualHeight)`, offset by the
/// content's margin, in the content's space.
pub fn get_descendant_bounds(content: &Strong<DependencyObject>, descendant: &Strong<DependencyObject>) -> Rect {
    let size = if is_framework_element(descendant) { UIElement::render_size(descendant) } else { SizeF::default() };
    let content_margin = if is_framework_element(content) { margin(content) } else { Thickness::default() };
    let rect = Rect {
        x: content_margin.left,
        y: content_margin.top,
        width: f64::from(size.width),
        height: f64::from(size.height),
    };
    transform_bounds(&UIElement::transform_to_visual(descendant, Some(content)), rect)
}

/// `SharedHelpers::DoRectsIntersect`: touching edges intersect.
fn do_rects_intersect(a: Rect, b: Rect) -> bool {
    !(b.x > a.x + a.width || b.x + b.width < a.x || b.y > a.y + a.height || b.y + b.height < a.y)
}

/// `RaiseAnchorRequested`: the handlers' edited args when a handler ran
/// (`m_useCandidatesFromArgs`). No ScrollViewer state is borrowed across the raise.
fn raise_anchor_requested(scroll_viewer: &DependencyObject) -> Option<AnchorRequestedEventArgs> {
    let event = EventIndex(EVENT_SCROLLVIEWER_ANCHORREQUESTED);
    if !has_handler(scroll_viewer, event) {
        return None;
    }
    let anchor_candidates = with_state(scroll_viewer, |state| {
        state.candidates.iter().filter_map(Weak::upgrade).collect::<Vec<_>>()
    })
    .unwrap_or_default();
    let mut args = RoutedEventArgs::new();
    args.set_payload(AnchorRequestedEventArgs { anchor: None, anchor_candidates });
    raise_direct_event(scroll_viewer, event, &mut args);
    Some(args.payload_mut::<AnchorRequestedEventArgs>().map(std::mem::take).unwrap_or_default())
}

/// `EnsureAnchorElementSelection`.
fn ensure_anchor_element_selection(scroll_viewer: &DependencyObject, viewport: Rect) {
    let dirty = with_state(scroll_viewer, |state| {
        let dirty = state.is_anchor_element_dirty;
        if dirty {
            state.anchor_element = None;
            state.anchor_element_bounds = Rect::default();
            state.is_anchor_element_dirty = false;
        }
        dirty
    })
    .unwrap_or(false);
    if !dirty {
        return;
    }
    let Some(content) = content(scroll_viewer) else {
        return;
    };
    let (anchor_x, anchor_y) = compute_anchor_point(scroll_viewer, viewport);

    let (requested_anchor, candidate_override) = match raise_anchor_requested(scroll_viewer) {
        Some(args) => (args.anchor, Some(args.anchor_candidates)),
        None => (None, None),
    };
    if let Some(requested) = requested_anchor
        && is_element_valid_anchor(&requested, &content)
    {
        let bounds = get_descendant_bounds(&content, &requested);
        with_state(scroll_viewer, |state| {
            state.anchor_element = Some(requested.downgrade());
            state.anchor_element_bounds = bounds;
        });
        return;
    }

    let candidates = candidate_override.unwrap_or_else(|| {
        with_state(scroll_viewer, |state| {
            state.candidates.retain(|candidate| candidate.upgrade().is_some());
            state.candidates.iter().filter_map(Weak::upgrade).collect()
        })
        .unwrap_or_default()
    });
    let mut best: Option<(f64, &Strong<DependencyObject>, Rect)> = None;
    for candidate in &candidates {
        // `ProcessAnchorCandidate`.
        if !is_element_valid_anchor(candidate, &content) {
            continue;
        }
        let bounds = get_descendant_bounds(&content, candidate);
        if !do_rects_intersect(viewport, bounds) {
            continue;
        }
        let mut distance = 0.0;
        if !anchor_x.is_nan() {
            distance += (anchor_x - bounds.x).powi(2);
            distance += (anchor_x - (bounds.x + bounds.width)).powi(2);
        }
        if !anchor_y.is_nan() {
            distance += (anchor_y - bounds.y).powi(2);
            distance += (anchor_y - (bounds.y + bounds.height)).powi(2);
        }
        if best.as_ref().is_none_or(|(best_distance, _, _)| distance <= *best_distance) {
            best = Some((distance, candidate, bounds));
        }
    }
    if let Some((_, anchor, bounds)) = best {
        with_state(scroll_viewer, |state| {
            state.anchor_element = Some(anchor.downgrade());
            state.anchor_element_bounds = bounds;
        });
    }
}

/// `ComputeViewportToElementAnchorPointsDistance`, rounded to 6 decimals and narrowed to `f32`
/// like WinUI to avoid layout cycles.
fn viewport_to_element_distance(scroll_viewer: &DependencyObject, viewport: Rect, is_for_pre_arrange: bool) -> (f64, f64) {
    let nan = (f64::NAN, f64::NAN);
    let Some(anchor) = anchor_element(scroll_viewer) else {
        return nan;
    };
    let content = content(scroll_viewer);
    if !is_for_pre_arrange && !content.as_ref().is_some_and(|content| is_element_valid_anchor(&anchor, content)) {
        return nan;
    }
    // `ComputeElementAnchorPoint`.
    let stored = with_state(scroll_viewer, |state| state.anchor_element_bounds).unwrap_or_default();
    let bounds = match (is_for_pre_arrange, content) {
        (false, Some(content)) => get_descendant_bounds(&content, &anchor),
        _ => stored,
    };
    let (element_x, element_y) = compute_anchor_point(scroll_viewer, bounds);
    let (viewport_x, viewport_y) = compute_anchor_point(scroll_viewer, viewport);
    let round = |element: f64, viewport: f64| {
        if viewport.is_nan() {
            f64::NAN
        } else {
            f64::from((((element - viewport) * 1_000_000.0).round_ties_even() / 1_000_000.0) as f32)
        }
    };
    (round(element_x, viewport_x), round(element_y, viewport_y))
}

/// `PerformPositionAdjustment`: a correction through `ChangeViewInternal`, carrying an intent the
/// caller already armed (the content it points at moved by the same amount), never arming one.
fn perform_position_adjustment(scroll_viewer: &DependencyObject, horizontal: bool, adjustment: f64, viewport: Rect) {
    let offset = if horizontal { viewport.x } else { viewport.y };
    let adjustment = if adjustment < 0.0 && -adjustment > offset { -offset } else { adjustment };
    scroll_viewer::shift_offset_intent(scroll_viewer, horizontal, adjustment);
    if horizontal {
        scroll_viewer::change_view_internal(scroll_viewer, Some(offset + adjustment), None);
    } else {
        scroll_viewer::change_view_internal(scroll_viewer, None, Some(offset + adjustment));
    }
}

/// `AnchoringArrangeOverride` (ScrollViewer_Partial.cpp:2112-2320): selects the anchor before
/// `base_arrange`, then shifts the offset by how far the anchor (or the far edge) moved.
pub(crate) fn anchoring_arrange_override(
    scroll_viewer: &DependencyObject,
    final_rect: RectF,
    base_arrange: impl FnOnce(&DependencyObject, RectF) -> SizeF,
) -> SizeF {
    let Some(child) = content(scroll_viewer) else {
        return base_arrange(scroll_viewer, final_rect);
    };
    let anchoring = is_anchoring(scroll_viewer);
    if !anchoring.any() {
        reset_anchor_element(scroll_viewer);
        let result = base_arrange(scroll_viewer, final_rect);
        with_state(scroll_viewer, |state| state.is_anchor_element_dirty = true);
        return result;
    }

    let shift = with_state(scroll_viewer, |state| state.pending_viewport_shift).unwrap_or_default();
    let pre_x = get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET) + shift.0;
    let pre_y = get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET) + shift.1;
    let pre_viewport = Rect {
        x: pre_x,
        y: pre_y,
        width: get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH),
        height: get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT),
    };
    let pre_distance = if anchoring.element() {
        ensure_anchor_element_selection(scroll_viewer, pre_viewport);
        viewport_to_element_distance(scroll_viewer, pre_viewport, true)
    } else {
        reset_anchor_element(scroll_viewer);
        (f64::NAN, f64::NAN)
    };

    let result = base_arrange(scroll_viewer, final_rect);

    // WinUI updates its extent/viewport during arrange; the correction below must clamp against
    // the post-arrange range, so the dimension properties are synced now.
    scroll_viewer::update_dimension_properties(scroll_viewer, result);
    with_state(scroll_viewer, |state| {
        state.dimensions_updated_in_arrange = true;
        state.pending_viewport_shift = (0.0, 0.0);
    });

    let child_margin = if is_framework_element(&child) { margin(&child) } else { Thickness::default() };
    let child_size = UIElement::render_size(&child);
    let final_child_width =
        f64::from(final_rect.width).max((f64::from(child_size.width) + child_margin.left + child_margin.right).max(0.0));
    let final_child_height =
        f64::from(final_rect.height).max((f64::from(child_size.height) + child_margin.top + child_margin.bottom).max(0.0));

    let post_width = get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH);
    let post_height = get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT);
    let mut post_viewport = Rect { x: pre_x, y: pre_y, width: post_width, height: post_height };

    // Snapshot the previous extent/viewport, then update the caches at once so a re-entrant
    // arrange triggered by the adjustment does not apply it twice.
    let (previous_extent, previous_viewport) = with_state(scroll_viewer, |state| {
        let previous = (state.unzoomed_extent, state.viewport_cache);
        state.unzoomed_extent = (final_child_width, final_child_height);
        state.viewport_cache = (post_width, post_height);
        previous
    })
    .unwrap_or_default();

    if !pre_distance.0.is_nan() || !pre_distance.1.is_nan() {
        let post_distance = viewport_to_element_distance(scroll_viewer, post_viewport, false);
        // The adjustment is applied from the actual post-arrange offsets.
        post_viewport.x = get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET);
        post_viewport.y = get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET);
        if anchoring.element_horizontally
            && !pre_distance.0.is_nan()
            && !post_distance.0.is_nan()
            && pre_distance.0 != post_distance.0
        {
            let adjustment = post_distance.0 - pre_distance.0;
            perform_position_adjustment(scroll_viewer, true, adjustment, post_viewport);
            with_state(scroll_viewer, |state| state.pending_viewport_shift.0 = adjustment);
        }
        if anchoring.element_vertically
            && !pre_distance.1.is_nan()
            && !post_distance.1.is_nan()
            && pre_distance.1 != post_distance.1
        {
            let adjustment = post_distance.1 - pre_distance.1;
            perform_position_adjustment(scroll_viewer, false, adjustment, post_viewport);
            with_state(scroll_viewer, |state| state.pending_viewport_shift.1 = adjustment);
        }
    }

    // Far-edge anchoring against the extent/viewport before this arrange.
    let far_edge = |extent: f64, previous_extent: f64, previous_viewport: f64, viewport: f64| {
        let mut adjustment = 0.0;
        if extent > previous_extent {
            adjustment = extent - previous_extent;
        }
        if previous_viewport > viewport {
            adjustment += previous_viewport - viewport;
        }
        adjustment
    };
    if anchoring.far_edge_horizontally {
        let adjustment = far_edge(final_child_width, previous_extent.0, previous_viewport.0, post_viewport.width);
        if adjustment != 0.0 {
            perform_position_adjustment(scroll_viewer, true, adjustment, post_viewport);
        }
    }
    if anchoring.far_edge_vertically {
        let adjustment = far_edge(final_child_height, previous_extent.1, previous_viewport.1, post_viewport.height);
        if adjustment != 0.0 {
            perform_position_adjustment(scroll_viewer, false, adjustment, post_viewport);
        }
    }

    with_state(scroll_viewer, |state| state.is_anchor_element_dirty = true);
    result
}

/// `OnScrollContentPresenterMeasured` (ScrollViewer_Partial.cpp:9440): while anchoring is active
/// a presenter measure re-runs the ScrollViewer's arrange, so the correction sees grandchild
/// extent changes.
pub(crate) fn on_scroll_content_presenter_measured(scroll_viewer: &DependencyObject) {
    if is_anchoring(scroll_viewer).any() {
        UIElement::invalidate_arrange(scroll_viewer);
    }
}

/// `Microsoft.UI.Xaml.Controls.IScrollAnchorProvider`: dispatches to the implementing class.
/// `ScrollViewer` is the only implementer in the port (ScrollPresenter is not ported, D-01).
pub struct IScrollAnchorProvider;

impl IScrollAnchorProvider {
    /// Whether `element` implements the interface: the managed `ScrollViewer` or
    /// `ItemsRepeaterScrollHost`.
    pub fn is_implemented_by(element: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), element.type_index())
            || is_assignable_from(
                TypeIndex(uno_meta::tables::TYPE_ITEMSREPEATERSCROLLHOST),
                element.type_index(),
            )
    }

    /// Whether `element` is the `ItemsRepeaterScrollHost` implementation.
    fn is_host(element: &DependencyObject) -> bool {
        is_assignable_from(
            TypeIndex(uno_meta::tables::TYPE_ITEMSREPEATERSCROLLHOST),
            element.type_index(),
        )
    }

    /// `RegisterAnchorCandidate`; ignored when `provider` does not implement the interface.
    pub fn register_anchor_candidate(provider: &DependencyObject, element: &Strong<DependencyObject>) {
        if !Self::is_implemented_by(provider) {
            return;
        }
        if Self::is_host(provider) {
            crate::repeater::items_repeater_scroll_host::register_anchor_candidate(provider, element);
        } else {
            register_anchor_candidate(provider, element);
        }
    }

    /// `UnregisterAnchorCandidate`; ignored when `provider` does not implement the interface.
    pub fn unregister_anchor_candidate(provider: &DependencyObject, element: &DependencyObject) {
        if !Self::is_implemented_by(provider) {
            return;
        }
        if Self::is_host(provider) {
            crate::repeater::items_repeater_scroll_host::unregister_anchor_candidate(provider, element);
        } else {
            unregister_anchor_candidate(provider, element);
        }
    }

    /// `CurrentAnchor`; `None` when `provider` does not implement the interface.
    pub fn current_anchor(provider: &DependencyObject) -> Option<Strong<DependencyObject>> {
        if !Self::is_implemented_by(provider) {
            return None;
        }
        if Self::is_host(provider) {
            crate::repeater::items_repeater_scroll_host::current_anchor(provider)
        } else {
            current_anchor(provider)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_anchoring_dimension_matches_uno() {
        // Ratio 0 at the near edge anchors the edge itself, not an element.
        assert_eq!(is_anchoring_dimension(0.0, 0.05, 300.0, 2000.0), (false, false));
        assert_eq!(is_anchoring_dimension(0.0, 400.0, 300.0, 2000.0), (true, false));
        // Ratio 1 at the far edge anchors the far edge.
        assert_eq!(is_anchoring_dimension(1.0, 1700.0, 300.0, 2000.0), (false, true));
        assert_eq!(is_anchoring_dimension(1.0, 100.0, 300.0, 2000.0), (true, false));
        assert_eq!(is_anchoring_dimension(0.5, 0.0, 300.0, 2000.0), (true, false));
        assert_eq!(is_anchoring_dimension(f64::NAN, 400.0, 300.0, 2000.0), (false, false));
        assert_eq!(is_anchoring_dimension(0.5, 0.0, f64::INFINITY, 2000.0), (false, false));
    }

    #[test]
    fn touching_rects_intersect() {
        let a = Rect { x: 0.0, y: 400.0, width: 250.0, height: 300.0 };
        assert!(do_rects_intersect(a, Rect { x: 0.0, y: 700.0, width: 200.0, height: 100.0 }));
        assert!(!do_rects_intersect(a, Rect { x: 0.0, y: 701.0, width: 200.0, height: 100.0 }));
    }
}

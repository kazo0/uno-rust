//! Hit testing (TREE-07): the clip-, transform- and z-order-aware walk behind
//! `VisualTreeHelper.FindElementsInHostCoordinates` and pointer input.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VisualTreeHelper.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/VisualTreeHelper.cs
//! Implements: Microsoft.UI.Xaml.Media.VisualTreeHelper
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_VisualTreeHelper.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/When_Shape.cs
//!
//! `CUIElement::BoundsTestInternal` (uielement.cpp:13182-13301) walks the tree front to back:
//! an element is a candidate only when it is enabled, visible and hit-test visible
//! (`IsEnabledAndVisibleForHitTest`, uielement.cpp:2226-2230); the target point/rect is mapped
//! into the element's local space through the inverse of its layout offset and transforms; a
//! singular transform or a point outside `UIElement.Clip`, the layout clip (`needs_clip`) or a
//! `Border`'s rounded corners drops the element and its subtree; children are visited in
//! reverse render order (last child, highest `Canvas.ZIndex`, first); and the element's own
//! content is tested last through the class's `hit_test_local` slot (`HitTestLocalInternal`,
//! shape.cpp:1447-1513, Border.cpp:647-762, TextBlock.cpp:2762-2797). With multiple results
//! (the public `FindElementsInHostCoordinates` path) the top-most hit is reported first and
//! each ancestor follows as the walk unwinds (`CBoundedHitTestVisitor::OnParentIncluded`,
//! uielement.cpp:14849-14900).
//!
//! `include_all_elements` is WinUI's `InvisibleHitTestMode` (VisualTreeHelper.cpp:295-330):
//! `IsHitTestVisible` is bypassed and every element tests its arranged bounds as a solid box,
//! so invisible and collapsed-by-hit-test-visibility elements appear in the result. Visibility
//! and the enabled check still apply, as in `IsHitTestVisible(canHitInvisibleElements)`
//! (`uielement.h:718-721`). A point outside the root, or a non-finite coordinate, returns an
//! empty list.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CANVAS_ZINDEX, PROP_CONTROL_ISENABLED, PROP_UIELEMENT_CLIP,
    PROP_UIELEMENT_ISHITTESTVISIBLE, TYPE_BORDER, TYPE_CONTROL,
};
use uno_props::{DependencyObject, Value};
use uno_types::{Point, PointF, RectF};

use crate::content_root::ContentRoot;
use crate::live_tree::children_of;
use crate::ui_element::{UIElement, element_local_matrix, is_collapsed};

/// `CUIElement::IsHitTestVisible(canHitInvisibleElements)` (uielement.h:718-721) combined with
/// `IsEnabledAndVisibleForHitTest` (uielement.cpp:2226-2230): `canHitDisabledElements` is false
/// for the public hit-test API, so a disabled `Control` (and its subtree) never hits.
fn is_enabled_and_visible_for_hit_test(
    element: &DependencyObject,
    include_all_elements: bool,
) -> bool {
    if is_collapsed(element) {
        return false;
    }
    let hit_test_visible = match element.get_value(PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE)) {
        Value::Bool(value) => value,
        _ => true,
    };
    if !hit_test_visible && !include_all_elements {
        return false;
    }
    if is_assignable_from(TypeIndex(TYPE_CONTROL), element.type_index()) {
        match element.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)) {
            Value::Bool(value) => value,
            _ => true,
        }
    } else {
        true
    }
}

/// Whether `element` currently passes the pointer hit-test gate (`CUIElement::IsHitTestVisible`:
/// visible, hit-test visible and, for a `Control`, enabled). Pointer input checks this again
/// before raising Entered/Exited, because a handler may collapse or disable an element while the
/// over chain is being updated (`ProcessPointerEnterLeave` pass 4, PointerInputProcessor.cpp:1437).
pub(crate) fn is_hit_test_visible(element: &DependencyObject) -> bool {
    is_enabled_and_visible_for_hit_test(element, false)
}

/// A hit target in the coordinate space of the element being walked.
#[derive(Clone, Copy, Debug)]
enum HitTarget {
    Point(PointF),
    Rect(RectF),
}

impl HitTarget {
    /// Maps the target through a row-vector 3x2 matrix; `None` when a coordinate is non-finite.
    fn transform(self, matrix: &[f32; 6]) -> Option<HitTarget> {
        match self {
            HitTarget::Point(point) => {
                let mapped = transform_point(point, matrix);
                (mapped.x.is_finite() && mapped.y.is_finite()).then_some(HitTarget::Point(mapped))
            }
            HitTarget::Rect(rect) => {
                let corners = [
                    PointF { x: rect.x, y: rect.y },
                    PointF { x: rect.x + rect.width, y: rect.y },
                    PointF { x: rect.x + rect.width, y: rect.y + rect.height },
                    PointF { x: rect.x, y: rect.y + rect.height },
                ];
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for corner in corners {
                    let mapped = transform_point(corner, matrix);
                    if !mapped.x.is_finite() || !mapped.y.is_finite() {
                        return None;
                    }
                    min_x = min_x.min(mapped.x);
                    min_y = min_y.min(mapped.y);
                    max_x = max_x.max(mapped.x);
                    max_y = max_y.max(mapped.y);
                }
                Some(HitTarget::Rect(RectF {
                    x: min_x,
                    y: min_y,
                    width: max_x - min_x,
                    height: max_y - min_y,
                }))
            }
        }
    }

    /// Points sampled to test content hooks and clips: the point itself, or a rect's centre,
    /// corners and edge midpoints (WinUI tests the polygon exactly; the rect overload here is
    /// approximated by sampling, documented in `tracking/deviations/05-01-hit-test-rect-sampling.md`).
    fn sample_points(self) -> Vec<PointF> {
        match self {
            HitTarget::Point(point) => vec![point],
            HitTarget::Rect(rect) => {
                let x0 = rect.x;
                let x1 = rect.x + rect.width;
                let x2 = rect.x + rect.width * 0.5;
                let y0 = rect.y;
                let y1 = rect.y + rect.height;
                let y2 = rect.y + rect.height * 0.5;
                vec![
                    PointF { x: x2, y: y2 },
                    PointF { x: x0, y: y0 },
                    PointF { x: x1, y: y0 },
                    PointF { x: x1, y: y1 },
                    PointF { x: x0, y: y1 },
                    PointF { x: x2, y: y0 },
                    PointF { x: x1, y: y2 },
                    PointF { x: x2, y: y1 },
                    PointF { x: x0, y: y2 },
                ]
            }
        }
    }
}

fn transform_point(point: PointF, matrix: &[f32; 6]) -> PointF {
    PointF {
        x: point.x * matrix[0] + point.y * matrix[2] + matrix[4],
        y: point.x * matrix[1] + point.y * matrix[3] + matrix[5],
    }
}

/// Inverts a row-vector 3x2 matrix, or `None` when it is singular or non-finite. WinUI skips
/// the subtree when the transform cannot be inverted (`TransformOuterToInner`).
fn invert(matrix: &[f32; 6]) -> Option<[f32; 6]> {
    let det = matrix[0] * matrix[3] - matrix[1] * matrix[2];
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    let inv = 1.0 / det;
    let inverse = [
        matrix[3] * inv,
        -matrix[1] * inv,
        -matrix[2] * inv,
        matrix[0] * inv,
        (matrix[2] * matrix[5] - matrix[3] * matrix[4]) * inv,
        (matrix[1] * matrix[4] - matrix[0] * matrix[5]) * inv,
    ];
    inverse.iter().all(|value| value.is_finite()).then_some(inverse)
}

fn rect_contains(rect: RectF, point: PointF) -> bool {
    point.x >= rect.x
        && point.x < rect.x + rect.width
        && point.y >= rect.y
        && point.y < rect.y + rect.height
}

fn rects_intersect(a: RectF, b: RectF) -> bool {
    a.x < b.x + b.width
        && a.x + a.width > b.x
        && a.y < b.y + b.height
        && a.y + a.height > b.y
}

fn target_intersects_rect(target: HitTarget, rect: RectF) -> bool {
    match target {
        HitTarget::Point(point) => rect_contains(rect, point),
        HitTarget::Rect(other) => rects_intersect(other, rect),
    }
}

/// `CUIElement::GetChildrenInRenderOrder`: children ordered bottom-to-top by `Canvas.ZIndex`
/// (stable, so equal indices keep collection order). Hit testing visits the reverse.
fn children_in_render_order(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let mut children = children_of(element);
    if children.len() > 1 {
        children.sort_by_key(|child| canvas_z_index(child));
    }
    children
}

fn canvas_z_index(element: &DependencyObject) -> i32 {
    match element.get_value(PropertyIndex(PROP_CANVAS_ZINDEX)) {
        Value::I32(value) => value,
        Value::F64(value) => value as i32,
        _ => 0,
    }
}

/// The clip checks of `BoundsTestInternalImpl` (uielement.cpp:13226-13280): `UIElement.Clip`,
/// the layout clip when `needs_clip` is set, and the rounded-corner clip of a `Border`.
fn passes_clips(element: &DependencyObject, target: HitTarget) -> bool {
    if let Value::Object(geometry) = element.get_value(PropertyIndex(PROP_UIELEMENT_CLIP))
        && crate::geometry::Geometry::is_geometry(&geometry)
        && let Some(path) = crate::geometry::Geometry::path(&geometry)
        && !target
            .sample_points()
            .into_iter()
            .any(|point| path.fill_contains(point, path.fill_rule))
    {
        return false;
    }
    if let Some(clip) = layout_clip_rect(element)
        && !target_intersects_rect(target, clip)
    {
        return false;
    }
    if is_assignable_from(TypeIndex(TYPE_BORDER), element.type_index())
        && crate::border::has_rounded_corner_clip(element)
    {
        return target
            .sample_points()
            .into_iter()
            .any(|point| crate::border::rounded_bounds_contains(element, point));
    }
    true
}

/// The layout clip rect in element-local coordinates (`CFrameworkElement::UpdateLayoutClip`,
/// framework.cpp:2126-2279; Uno `FrameworkElement.GetClipRect`): the arrange slot minus margins,
/// shifted by the inverse alignment offset, intersected with the max-size box when
/// `MaxWidth`/`MaxHeight`/`Width`/`Height` is finite. `None` when `needs_clip` is not set.
fn layout_clip_rect(element: &DependencyObject) -> Option<RectF> {
    if !UIElement::needs_clip(element) {
        return None;
    }
    let size = UIElement::render_size(element);
    let Some(slot) = UIElement::layout_slot(element) else {
        return Some(RectF {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        });
    };
    let offset = UIElement::layout_offset(element);
    let (left, top, right, bottom) = crate::framework_element::margin(element);
    let slot_clip = RectF {
        x: slot.x + left - offset.x,
        y: slot.y + top - offset.y,
        width: (slot.width - left - right).max(0.0),
        height: (slot.height - top - bottom).max(0.0),
    };
    let scale = crate::content_root::rasterization_scale_for(element);
    let (_, max_width, _, max_height) = crate::framework_element::get_min_max(element, scale);
    let max_width_clip = if max_width.is_finite() {
        max_width
    } else {
        size.width
    };
    let max_height_clip = if max_height.is_finite() {
        max_height
    } else {
        size.height
    };
    // `needToClipLocally`: intersect the slot clip with the local (0, 0, max) box.
    let x0 = slot_clip.x.max(0.0);
    let y0 = slot_clip.y.max(0.0);
    let x1 = (slot_clip.x + slot_clip.width).min(max_width_clip);
    let y1 = (slot_clip.y + slot_clip.height).min(max_height_clip);
    Some(RectF {
        x: x0,
        y: y0,
        width: (x1 - x0).max(0.0),
        height: (y1 - y0).max(0.0),
    })
}

/// The element's own content test: the class's `hit_test_local` slot, or (in WinUI's
/// `InvisibleHitTestMode`) the element's arranged bounds.
fn element_hit_local(
    element: &DependencyObject,
    target: HitTarget,
    include_all_elements: bool,
) -> bool {
    if include_all_elements {
        let size = UIElement::render_size(element);
        let bounds = RectF {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        };
        return target_intersects_rect(target, bounds);
    }
    let Some(hook) = element.class().find_hit_test_local() else {
        return false;
    };
    target
        .sample_points()
        .into_iter()
        .any(|point| hook(element, point))
}

/// Walks `element` and its subtree with `parent_target` in the parent's coordinate space.
/// Returns whether this element was hit (so the caller includes itself as an ancestor).
fn walk(
    element: &Strong<DependencyObject>,
    parent_target: HitTarget,
    include_all_elements: bool,
    results: &mut Vec<Strong<DependencyObject>>,
) -> bool {
    // An x:Load placeholder has no hit-test content and no children (TMPL-06, Pitfall 3); a
    // materialized stub is already replaced by its real element.
    if !is_enabled_and_visible_for_hit_test(element, include_all_elements)
        || crate::element_stub::ElementStub::is_element_stub(element)
    {
        return false;
    }
    let Some(inverse) = invert(&element_local_matrix(element)) else {
        // A singular transform (ScaleX 0): the element and its subtree are unhittable.
        return false;
    };
    let Some(target) = parent_target.transform(&inverse) else {
        return false;
    };
    if !passes_clips(element, target) {
        return false;
    }

    // Snapshot the child list before recursing: the vtable callback must not run under a
    // borrow of tree state (ADR 0003).
    let children = children_in_render_order(element);
    let mut include_parents = false;
    for child in children.into_iter().rev() {
        if walk(&child, target, include_all_elements, results) {
            include_parents = true;
        }
    }
    if include_parents {
        results.push(element.clone());
        return true;
    }
    if element_hit_local(element, target, include_all_elements) {
        results.push(element.clone());
        return true;
    }
    false
}

fn hit_test_from_root(
    root: &Strong<DependencyObject>,
    target: HitTarget,
    include_all_elements: bool,
) -> Vec<Strong<DependencyObject>> {
    let mut results = Vec::new();
    walk(root, target, include_all_elements, &mut results);
    results
}

/// `CPopupRoot::BoundsTestChildrenImpl` (Popup.cpp:4457-4600): open popups are hit-tested
/// before the main content, most recently opened first; the first popup that yields a hit
/// (its child, or the light-dismiss layer when a light-dismiss popup is open and the point
/// misses its child) consumes the hit so content beneath it never receives it. A non-light-
/// dismiss popup whose child misses lets the hit continue to older popups and the main content.
fn popup_hit_test(
    state: &std::rc::Rc<crate::content_root::ContentRootState>,
    target: HitTarget,
    include_all_elements: bool,
    results: &mut Vec<Strong<DependencyObject>>,
) -> bool {
    for popup in crate::popup_root::open_popups(state).into_iter().rev() {
        if !crate::popup::is_open(&popup) {
            continue;
        }
        // A popup whose `IsHitTestVisible` is false (a tooltip's internal popup) never takes
        // pointer input: the hit falls through to the content beneath it.
        let popup_hit_test_visible =
            match popup.get_value(PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE)) {
                Value::Bool(value) => value,
                _ => true,
            };
        if !popup_hit_test_visible && !include_all_elements {
            continue;
        }
        if let Some(child) = crate::popup::popup_child(&popup) {
            let mut child_results = Vec::new();
            if walk(&child, target, include_all_elements, &mut child_results) {
                results.extend(child_results);
                return true;
            }
        }
        if crate::popup::is_light_dismiss(&popup) {
            // `HitTestWithLightDismissAwareness` (PointerInputProcessor.cpp:1076-1143): input
            // over the popup's `OverlayInputPassThroughElement` passes through the dismiss
            // layer to the content beneath.
            if let HitTarget::Point(point) = target
                && crate::popup_root::pass_through_at(&popup, state, point)
            {
                return false;
            }
            // `CPopupRoot::HitTestLocalInternalImpl` (Popup.cpp:4958-4985): while a light-dismiss
            // popup is open the popup root itself is hit across the root (the dismiss layer).
            if let Some(popup_root) = state.popup_root() {
                results.push(popup_root);
            }
            return true;
        }
    }
    false
}

fn hit_test_root(
    root: &ContentRoot,
    target: HitTarget,
    include_all_elements: bool,
) -> Vec<Strong<DependencyObject>> {
    let mut results = Vec::new();
    if popup_hit_test(root.state(), target, include_all_elements, &mut results) {
        return results;
    }
    let Some(root_visual) = root.root_visual() else {
        return Vec::new();
    };
    walk(&root_visual, target, include_all_elements, &mut results);
    results
}

/// `VisualTreeHelper.FindElementsInHostCoordinates(Point, UIElement, bool)`: the elements under
/// `point` (in host/root coordinates), top-most first followed by their ancestors.
pub fn hit_test_point(
    root: &ContentRoot,
    point: Point,
    include_all_elements: bool,
) -> Vec<Strong<DependencyObject>> {
    let point = PointF {
        x: point.x as f32,
        y: point.y as f32,
    };
    if !point.x.is_finite() || !point.y.is_finite() {
        return Vec::new();
    }
    hit_test_root(root, HitTarget::Point(point), include_all_elements)
}

/// `VisualTreeHelper.FindElementsInHostCoordinates(Rect, UIElement, bool)`: the elements
/// intersecting `rect` (in host/root coordinates), top-most first followed by their ancestors.
pub fn hit_test_rect(
    root: &ContentRoot,
    rect: RectF,
    include_all_elements: bool,
) -> Vec<Strong<DependencyObject>> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
    {
        return Vec::new();
    }
    hit_test_root(root, HitTarget::Rect(rect), include_all_elements)
}

/// The top-most element at `point` (`VisualTreeHelper.HitTest`, the single-result walk).
pub fn top_most_element_at(
    root: &ContentRoot,
    point: Point,
) -> Option<Strong<DependencyObject>> {
    hit_test_point(root, point, false).into_iter().next()
}

/// The point walk from an explicit root element (used by `VisualTreeHelper` with a subtree).
pub(crate) fn hit_test_element_point(
    root: &Strong<DependencyObject>,
    point: Point,
    include_all_elements: bool,
) -> Vec<Strong<DependencyObject>> {
    let point = PointF {
        x: point.x as f32,
        y: point.y as f32,
    };
    if !point.x.is_finite() || !point.y.is_finite() {
        return Vec::new();
    }
    hit_test_from_root(root, HitTarget::Point(point), include_all_elements)
}

/// The rect walk from an explicit root element.
pub(crate) fn hit_test_element_rect(
    root: &Strong<DependencyObject>,
    rect: RectF,
    include_all_elements: bool,
) -> Vec<Strong<DependencyObject>> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
    {
        return Vec::new();
    }
    hit_test_from_root(root, HitTarget::Rect(rect), include_all_elements)
}

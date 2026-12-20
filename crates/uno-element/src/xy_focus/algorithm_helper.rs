//! XY focus algorithm helpers: primary/secondary axis distances, shadow percentage and the
//! rectangle/polygon geometry the projection cone test uses.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/focus/XYFocus/AlgorithmHelper.cpp
//!   winui@14364e6c src/dxaml/xcp/components/math/inlined.cpp
//!   winui@14364e6c src/dxaml/xcp/components/math/math.cpp
//!   winui@14364e6c src/dxaml/xcp/pal/inc/xcpmath.h (DoRectsIntersect, DoesRectContainRect,
//!     IsEmptyRect, DoPolygonsIntersect, IsEntirelyContained)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/XYFocus.AlgorithmHelper.cs
//!   uno@2644c82a6f src/Uno.WinRT/Helpers/MathHelpers.cs
//!
//! Geometry is computed in `f64` like the upstream C++/C# (`double`), on `Windows.Foundation.Rect`
//! (`uno_types::Rect`).

use uno_types::Rect;

use crate::focus_events::FocusNavigationDirection;

/// A `(first, second)` interval: the shadow/manifold vocabulary of `XYFocusAlgorithms.cpp`.
pub type Manifold = (f64, f64);

/// `Windows.Foundation.Point` in `f64`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Point {
    pub x: f64,
    pub y: f64,
}

/// `Rect.Left`.
pub(crate) fn left(rect: Rect) -> f64 {
    rect.x
}

/// `Rect.Top`.
pub(crate) fn top(rect: Rect) -> f64 {
    rect.y
}

/// `Rect.Right`.
pub(crate) fn right(rect: Rect) -> f64 {
    rect.x + rect.width
}

/// `Rect.Bottom`.
pub(crate) fn bottom(rect: Rect) -> f64 {
    rect.y + rect.height
}

/// `XYFocusAlgorithmHelper.IsLeft`.
pub(crate) fn is_left(direction: FocusNavigationDirection) -> bool {
    direction == FocusNavigationDirection::Left
}

/// `XYFocusAlgorithmHelper.IsRight`.
pub(crate) fn is_right(direction: FocusNavigationDirection) -> bool {
    direction == FocusNavigationDirection::Right
}

/// `XYFocusAlgorithmHelper.IsUp`.
pub(crate) fn is_up(direction: FocusNavigationDirection) -> bool {
    direction == FocusNavigationDirection::Up
}

/// `XYFocusAlgorithmHelper.IsDown`.
pub(crate) fn is_down(direction: FocusNavigationDirection) -> bool {
    direction == FocusNavigationDirection::Down
}

/// `CalculatePrimaryAxisDistance` (AlgorithmHelper.cpp:9-37): the gap along `direction`'s axis,
/// or `-1` when the candidate is not in that direction (or is the focused element itself).
pub(crate) fn calculate_primary_axis_distance(
    direction: FocusNavigationDirection,
    bounds: Rect,
    candidate_bounds: Rect,
) -> f64 {
    let mut primary_axis_distance = -1.0;
    let is_overlapping = do_rects_intersect(bounds, candidate_bounds);

    if bounds == candidate_bounds {
        // We shouldn't be calculating the distance from ourselves.
        return -1.0;
    }

    if is_left(direction)
        && (right(candidate_bounds) <= left(bounds)
            || (is_overlapping && left(candidate_bounds) <= left(bounds)))
    {
        primary_axis_distance = (left(bounds) - right(candidate_bounds)).abs();
    } else if is_right(direction)
        && (left(candidate_bounds) >= right(bounds)
            || (is_overlapping && right(candidate_bounds) >= right(bounds)))
    {
        primary_axis_distance = (left(candidate_bounds) - right(bounds)).abs();
    } else if is_up(direction)
        && (bottom(candidate_bounds) <= top(bounds)
            || (is_overlapping && top(candidate_bounds) <= top(bounds)))
    {
        primary_axis_distance = (top(bounds) - bottom(candidate_bounds)).abs();
    } else if is_down(direction)
        && (top(candidate_bounds) >= bottom(bounds)
            || (is_overlapping && bottom(candidate_bounds) >= bottom(bounds)))
    {
        primary_axis_distance = (top(candidate_bounds) - bottom(bounds)).abs();
    }

    primary_axis_distance
}

/// `CalculateSecondaryAxisDistance` (AlgorithmHelper.cpp:39-58): the gap along the axis
/// perpendicular to `direction`.
pub(crate) fn calculate_secondary_axis_distance(
    direction: FocusNavigationDirection,
    bounds: Rect,
    candidate_bounds: Rect,
) -> f64 {
    if is_left(direction) || is_right(direction) {
        if top(candidate_bounds) < top(bounds) {
            (top(bounds) - bottom(candidate_bounds)).abs()
        } else {
            (top(candidate_bounds) - bottom(bounds)).abs()
        }
    } else if left(candidate_bounds) < left(bounds) {
        (left(bounds) - right(candidate_bounds)).abs()
    } else {
        (left(candidate_bounds) - right(bounds)).abs()
    }
}

/// `CalculatePercentInShadow` (AlgorithmHelper.cpp:61-92): the fraction of the potential
/// interval inside the reference interval; `0` when disjoint, `1` when the reference has zero
/// length (or the potential covers it).
pub(crate) fn calculate_percent_in_shadow(
    reference_manifold: Manifold,
    potential_manifold: Manifold,
) -> f64 {
    if reference_manifold.0 > potential_manifold.1 || reference_manifold.1 <= potential_manifold.0 {
        // Potential is not in the reference's shadow.
        return 0.0;
    }

    let mut shadow = reference_manifold.1.min(potential_manifold.1)
        - reference_manifold.0.max(potential_manifold.0);
    shadow = shadow.abs();

    let potential_edge_length = (potential_manifold.1 - potential_manifold.0).abs();
    let reference_edge_length = (reference_manifold.1 - reference_manifold.0).abs();

    let mut comparison_edge_length = reference_edge_length;
    if comparison_edge_length >= potential_edge_length {
        comparison_edge_length = potential_edge_length;
    }

    let mut percent_in_shadow = 1.0;
    if comparison_edge_length != 0.0 {
        percent_in_shadow = (shadow / comparison_edge_length).min(1.0);
    }

    percent_in_shadow
}

/// `MathHelpers.DoRectsIntersect` (math.cpp): strict overlap of two rectangles.
pub(crate) fn do_rects_intersect(a: Rect, b: Rect) -> bool {
    (left(a) < right(b)) && (top(a) < bottom(b)) && (right(a) > left(b)) && (bottom(a) > top(b))
}

/// `MathHelpers.IsEmptyRect`: `Rect.IsEmpty` or a non-positive extent. `!(w > 0)` also rejects
/// NaN (T-05-39).
pub(crate) fn is_empty_rect(rect: Rect) -> bool {
    rect.width <= 0.0 || rect.width.is_nan() || rect.height <= 0.0 || rect.height.is_nan()
}

/// `MathHelpers.DoesRectContainRect`: inclusive containment (a rect contains itself).
pub(crate) fn does_rect_contain_rect(container: Rect, contained: Rect) -> bool {
    (left(container) <= left(contained))
        && (top(container) <= top(contained))
        && (right(container) >= right(contained))
        && (bottom(container) >= bottom(contained))
}

fn subtract(from: Point, to: Point) -> Point {
    Point {
        x: to.x - from.x,
        y: to.y - from.y,
    }
}

fn dot_product(a: Point, b: Point) -> f64 {
    a.x * b.x + a.y * b.y
}

/// `MathHelpers.RectToPoints` (MathHelpers.cs:54-70): the four corners in counter-clockwise
/// winding order.
pub(crate) fn rect_to_points(rect: Rect) -> [Point; 4] {
    let mut points = [
        Point {
            x: left(rect),
            y: top(rect),
        },
        Point {
            x: left(rect),
            y: bottom(rect),
        },
        Point {
            x: right(rect),
            y: bottom(rect),
        },
        Point {
            x: right(rect),
            y: top(rect),
        },
    ];
    if points.len() > 2 {
        let vec1 = subtract(points[0], points[1]);
        let vec2 = subtract(points[1], points[2]);
        let last_index = points.len() - 1;
        // If the cross-product is positive (i.e. the winding is CW), reverse the order.
        if vec1.x * vec2.y - vec2.x * vec1.y > 0.0 {
            for i in 0..points.len() / 2 {
                points.swap(i, last_index - i);
            }
        }
    }
    points
}

/// `MathHelpers.WhichSide` (MathHelpers.cs:155-205): `-1` when every point is outside the edge,
/// `1` when every point is inside, `0` when the polygon straddles the edge.
fn which_side(polygon: &[Point], current: Point, edge: Point) -> i32 {
    let mut positive = 0u32;
    let mut negative = 0u32;
    let mut zero = 0u32;

    // The outward facing normal to the edge is the transposed edge.
    let edge_normal = Point {
        x: edge.y,
        y: -edge.x,
    };

    for point in polygon {
        // Vector from the current point to each point in this polygon.
        let current_vec = subtract(current, *point);
        let dot = dot_product(current_vec, edge_normal);
        if dot > 0.0 {
            positive += 1;
        } else if dot < 0.0 {
            negative += 1;
        } else {
            zero += 1;
        }
        // Early out on a crossing or an overlapping edge.
        if (positive > 0 && negative > 0) || zero > 0 {
            return 0;
        }
    }

    if positive > 0 { 1 } else { -1 }
}

/// `MathHelpers.DoPolygonsIntersect` (MathHelpers.cs:87-118): both polygons must be wound
/// counter-clockwise.
pub(crate) fn do_polygons_intersect(poly_a: &[Point], poly_b: &[Point]) -> bool {
    let count_a = poly_a.len();
    for i in 0..count_a {
        let edge = subtract(poly_a[i], poly_a[(i + 1) % count_a]);
        if which_side(poly_b, poly_a[i], edge) < 0 {
            return false;
        }
    }
    let count_b = poly_b.len();
    for i in 0..count_b {
        let edge = subtract(poly_b[i], poly_b[(i + 1) % count_b]);
        if which_side(poly_a, poly_b[i], edge) < 0 {
            return false;
        }
    }
    true
}

/// `MathHelpers.IsEntirelyContained` (MathHelpers.cs:126-143).
pub(crate) fn is_entirely_contained(poly_a: &[Point], poly_b: &[Point]) -> bool {
    let count_b = poly_b.len();
    for i in 0..count_b {
        let edge = subtract(poly_b[i], poly_b[(i + 1) % count_b]);
        if which_side(poly_a, poly_b[i], edge) <= 0 {
            return false;
        }
    }
    true
}

//! `ScrollViewer` snap point resolution (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.SnapPoints.cs
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp:12550
//!
//! Uno's `ScrollViewer.SnapPoints.cs` (429 lines) is the managed ScrollViewer's snap point
//! logic: `AdjustOffsetsForSnapPoints` asks the content's `IScrollSnapPointsInfo` for the
//! irregular or regular snap points along an axis and moves a requested offset onto the
//! nearest mandatory snap point (or the next one in the direction of travel for `*Single`).
//! The port keeps the same shape:
//! - `adjust_offsets_for_snap_points` is the entry point for a programmatic request and the resting
//!   snap after a motion (`can_bypass_single: true`, the nearest point), and for a finger that lifts
//!   (`can_bypass_single: false`).
//! - `adjust_offset_with_mandatory_snap_points` handles only `Mandatory` and `MandatorySingle`;
//!   optional snap types never move an offset here (they only change how inertia is settled in
//!   `scroll_content_presenter_managed::dm_on_inertia_starting`).
//! - `get_scroll_snap_points` and `copy_motion_snap_points` scale and align the provider's
//!   points for the viewport and zoom factor.
//! - `adjust_zoom_factor_for_snap_points` is WinUI's `AdjustZoomFactorWithMandatorySnapPoints`: Uno has
//!   no zoom snap points (`tracking/deviations/13-08-zoom-inertia.md`).
//!
//! Three deliberate differences from Uno's file: with regular `*Single` points a finger that lifts goes
//! to the next point from where it lifts, as the system component of WinUI does, and not to the point
//! nearest to one interval further, which is right only from a snap point
//! (tracking/deviations/13-05-end-of-a-swipe.md); `CopyMotionSnapPoints` clamps each point to the
//! axis's own scrollable range (`Extent * zoom - Viewport`) rather than `ScrollableWidth` for
//! both axes (Uno's line 415 uses `ScrollableWidth` for vertical points too, which would clamp
//! every vertical snap point to 0 when the content does not scroll horizontally); and a
//! provider whose snap points are regular returns an empty irregular list instead of throwing.
//! WinUI's `ScrollViewer_Partial.cpp` clamps with the axis's extent (`CopyMotionSnapPointsFromVector`).

use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_SCROLLVIEWER_EXTENTHEIGHT, PROP_SCROLLVIEWER_EXTENTWIDTH,
    PROP_SCROLLVIEWER_HORIZONTALOFFSET, PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSALIGNMENT,
    PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSTYPE, PROP_SCROLLVIEWER_VERTICALOFFSET,
    PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE,
    PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTWIDTH, PROP_SCROLLVIEWER_ZOOMFACTOR,
    PROP_SCROLLVIEWER_ZOOMSNAPPOINTSTYPE,
    TYPE_STACKPANEL, TYPE_ITEMSPRESENTER,
};
use uno_props::{DependencyObject, Value};

use crate::content_control::ContentControl;
use crate::double_collection::DoubleCollection;
use crate::items_presenter::ItemsPresenter;
use crate::scrolling::{scroll_content_presenter_managed, scroll_viewer};
use crate::stack_panel::StackPanel;

/// `SnapPointsType` values.
pub(crate) const SNAP_POINTS_TYPE_NONE: i64 = 0;
pub(crate) const SNAP_POINTS_TYPE_MANDATORY: i64 = 2;
pub(crate) const SNAP_POINTS_TYPE_OPTIONAL_SINGLE: i64 = 3;
pub(crate) const SNAP_POINTS_TYPE_MANDATORY_SINGLE: i64 = 4;
/// `SnapPointsAlignment` values.
pub(crate) const SNAP_ALIGNMENT_NEAR: i64 = 0;
pub(crate) const SNAP_ALIGNMENT_CENTER: i64 = 1;
pub(crate) const SNAP_ALIGNMENT_FAR: i64 = 2;
/// `Orientation` values.
const ORIENTATION_VERTICAL: i64 = 0;
const ORIENTATION_HORIZONTAL: i64 = 1;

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

/// Whether `content` implements `IScrollSnapPointsInfo` (`StackPanel` and `ItemsPresenter`).
fn is_snap_points_info(content: &DependencyObject) -> bool {
    let type_index = content.type_index();
    is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index)
        || type_index == TypeIndex(TYPE_ITEMSPRESENTER)
}

fn are_snap_points_regular(content: &DependencyObject, horizontal: bool) -> bool {
    let type_index = content.type_index();
    if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        return if horizontal {
            StackPanel::are_horizontal_snap_points_regular(content)
        } else {
            StackPanel::are_vertical_snap_points_regular(content)
        };
    }
    if type_index == TypeIndex(TYPE_ITEMSPRESENTER) {
        return if horizontal {
            ItemsPresenter::are_horizontal_snap_points_regular(content)
        } else {
            ItemsPresenter::are_vertical_snap_points_regular(content)
        };
    }
    false
}

fn get_irregular_snap_points(content: &DependencyObject, horizontal: bool, alignment: i64) -> Vec<f32> {
    let orientation = if horizontal { ORIENTATION_HORIZONTAL } else { ORIENTATION_VERTICAL };
    let type_index = content.type_index();
    if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        return StackPanel::get_irregular_snap_points(content, orientation, alignment);
    }
    if type_index == TypeIndex(TYPE_ITEMSPRESENTER) {
        return ItemsPresenter::get_irregular_snap_points(content, orientation, alignment).unwrap_or_default();
    }
    Vec::new()
}

fn get_regular_snap_points(content: &DependencyObject, horizontal: bool, alignment: i64) -> (f32, f32) {
    let orientation = if horizontal { ORIENTATION_HORIZONTAL } else { ORIENTATION_VERTICAL };
    let type_index = content.type_index();
    if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        return StackPanel::get_regular_snap_points(content, orientation, alignment);
    }
    if type_index == TypeIndex(TYPE_ITEMSPRESENTER) {
        return ItemsPresenter::get_regular_snap_points(content, orientation, alignment);
    }
    (0.0, 0.0)
}

/// `AdjustOffsetsForSnapPoints` (`ScrollViewer.SnapPoints.cs:14-51`).
pub(crate) fn adjust_offsets_for_snap_points(
    scroll_viewer: &DependencyObject,
    horizontal_offset: &mut Option<f64>,
    vertical_offset: &mut Option<f64>,
    zoom_factor: Option<f32>,
    can_bypass_single: bool,
) {
    let content = match ContentControl::content(scroll_viewer) {
        Value::Object(content) if is_snap_points_info(&content) => Some(content),
        _ => None,
    };
    let Some(content) = content else {
        return;
    };

    // Where the finger lets go. The properties lag while an update waits.
    let release = if can_bypass_single {
        None
    } else {
        scroll_viewer::presenter(scroll_viewer)
            .map(|presenter| scroll_content_presenter_managed::target_offsets(&presenter))
    };
    let zoom_factor = zoom_factor.unwrap_or_else(|| get_f64(scroll_viewer, PROP_SCROLLVIEWER_ZOOMFACTOR) as f32);

    if let Some(target) = horizontal_offset.as_mut() {
        let viewport = adjust_pixel_viewport_dim(get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH));
        let extent = get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTWIDTH);
        let current = if can_bypass_single {
            *target
        } else {
            release.map_or_else(|| get_f64(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALOFFSET), |(h, _)| h)
        };
        adjust_offset_with_mandatory_snap_points(
            scroll_viewer,
            &content,
            true,
            0.0,
            last_offset(extent, zoom_factor, viewport),
            current,
            viewport,
            zoom_factor,
            target,
        );
    }

    if let Some(target) = vertical_offset.as_mut() {
        let viewport = adjust_pixel_viewport_dim(get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT));
        let extent = get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT);
        let current = if can_bypass_single {
            *target
        } else {
            release.map_or_else(|| get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET), |(_, v)| v)
        };
        adjust_offset_with_mandatory_snap_points(
            scroll_viewer,
            &content,
            false,
            0.0,
            last_offset(extent, zoom_factor, viewport),
            current,
            viewport,
            zoom_factor,
            target,
        );
    }
}

/// The end of the scrollable range (`AdjustTargetHorizontalOffset`, ScrollViewer_Partial.cpp).
fn last_offset(extent: f64, zoom_factor: f32, viewport: f64) -> f64 {
    (extent * f64::from(zoom_factor) - viewport).max(0.0)
}

/// `AdjustPixelViewportDim` (`ScrollViewer.SnapPoints.cs:53-60`): round down to an integer.
fn adjust_pixel_viewport_dim(viewport: f64) -> f64 {
    (viewport as i64) as f64
}

/// The snap points of one axis after alignment and zoom scaling.
struct ScrollSnapPoints {
    are_regular: bool,
    regular_offset: f32,
    regular_interval: f32,
    irregular: Vec<f32>,
}

/// `GetScrollSnapPoints` (`ScrollViewer.SnapPoints.cs:210-369`).
#[allow(clippy::too_many_arguments)]
fn get_scroll_snap_points(
    scroll_viewer: &DependencyObject,
    content: &DependencyObject,
    horizontal: bool,
    snap_points_type: i64,
    zoom_factor: f32,
    static_zoom_factor: f32,
    max_offset: f64,
    viewport: f64,
) -> ScrollSnapPoints {
    let mut result = ScrollSnapPoints {
        are_regular: false,
        regular_offset: 0.0,
        regular_interval: 0.0,
        irregular: Vec::new(),
    };
    if snap_points_type == SNAP_POINTS_TYPE_NONE {
        return result;
    }

    let alignment = if horizontal {
        get_enum(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSALIGNMENT)
    } else {
        get_enum(scroll_viewer, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT)
    };
    let are_regular = are_snap_points_regular(content, horizontal);
    let mut offset: f32 = 0.0;
    let mut interval: f32 = 0.0;
    let irregular = if are_regular {
        let (regular_offset, regular_interval) = get_regular_snap_points(content, horizontal, alignment);
        offset = regular_offset;
        interval = regular_interval;
        Vec::new()
    } else {
        get_irregular_snap_points(content, horizontal, alignment)
    };

    if are_regular {
        match alignment {
            SNAP_ALIGNMENT_NEAR => {
                offset *= static_zoom_factor;
            }
            SNAP_ALIGNMENT_CENTER => {
                if interval <= 0.0 {
                    interval = 0.0;
                } else {
                    if viewport >= f64::from(interval * zoom_factor) {
                        offset *= zoom_factor;
                        offset -= (viewport / 2.0) as f32;
                        if static_zoom_factor == 1.0 {
                            offset /= zoom_factor;
                        }
                        offset = first_point_in_content(offset, interval * static_zoom_factor);
                    } else {
                        offset -= (viewport / (2.0 * f64::from(zoom_factor))) as f32;
                        offset *= static_zoom_factor;
                    }
                    result.regular_offset = offset;
                }
            }
            SNAP_ALIGNMENT_FAR => {
                offset *= static_zoom_factor;
            }
            _ => {}
        }
        if alignment != SNAP_ALIGNMENT_CENTER || interval > 0.0 {
            result.regular_offset = offset;
        }
        result.regular_interval = interval * static_zoom_factor;
        result.are_regular = true;
    } else {
        result.irregular = copy_motion_snap_points(
            &irregular,
            alignment,
            viewport,
            zoom_factor,
            static_zoom_factor,
            max_offset as f32,
        );
    }
    result
}

/// The first of the points `step` apart, counted from `offset`, that is not before the content. In
/// one calculation: an app chooses the step, and adding a tiny one never ends.
fn first_point_in_content(offset: f32, step: f32) -> f32 {
    if offset >= 0.0 {
        return offset;
    }
    if !(step > 0.0 && step.is_finite()) {
        return 0.0;
    }
    let (offset, step) = (f64::from(offset), f64::from(step));
    (offset + (-offset / step).ceil() * step).max(0.0) as f32
}

/// The next of the regular points from `current`, forwards or backwards, inside the range. On a point
/// (within 0.001 of an interval) it is the one after it.
fn next_regular_snap_point(
    current: f64,
    forwards: bool,
    regular_offset: f64,
    interval: f64,
    (min_offset, max_offset): (f64, f64),
) -> f64 {
    const ON_POINT: f64 = 0.001;
    let at = (current - regular_offset) / interval;
    let steps = match (at.round(), forwards) {
        (point, true) if (at - point).abs() < ON_POINT => point + 1.0,
        (point, false) if (at - point).abs() < ON_POINT => point - 1.0,
        (_, true) => at.ceil(),
        (_, false) => at.floor(),
    };
    let mut next = regular_offset + steps.max(0.0) * interval;
    if next > max_offset + ON_POINT * interval {
        next -= interval;
    }
    next.clamp(min_offset, max_offset)
}

/// `CopyMotionSnapPoints` (`ScrollViewer.SnapPoints.cs:371-427`) for scroll (not zoom) points.
fn copy_motion_snap_points(
    snap_points: &[f32],
    alignment: i64,
    viewport: f64,
    zoom_factor: f32,
    static_zoom_factor: f32,
    max_offset: f32,
) -> Vec<f32> {
    let mut result = Vec::with_capacity(snap_points.len());
    for point in snap_points {
        let mut snap_point = *point;
        snap_point *= zoom_factor;
        let adjusted = match alignment {
            SNAP_ALIGNMENT_NEAR => snap_point,
            SNAP_ALIGNMENT_CENTER => snap_point - (viewport / 2.0) as f32,
            SNAP_ALIGNMENT_FAR => snap_point - viewport as f32,
            _ => snap_point,
        };
        let mut clamped = adjusted.clamp(0.0, max_offset);
        if static_zoom_factor == 1.0 {
            clamped /= zoom_factor;
        }
        result.push(clamped);
    }
    result
}

/// `AdjustOffsetWithMandatorySnapPoints` (`ScrollViewer.SnapPoints.cs:62-208`).
#[allow(clippy::too_many_arguments)]
fn adjust_offset_with_mandatory_snap_points(
    scroll_viewer: &DependencyObject,
    content: &DependencyObject,
    horizontal: bool,
    min_offset: f64,
    max_offset: f64,
    current_offset: f64,
    viewport: f64,
    zoom_factor: f32,
    target_offset: &mut f64,
) {
    let snap_points_type = if horizontal {
        get_enum(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSTYPE)
    } else {
        get_enum(scroll_viewer, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE)
    };
    if snap_points_type != SNAP_POINTS_TYPE_MANDATORY && snap_points_type != SNAP_POINTS_TYPE_MANDATORY_SINGLE {
        return;
    }

    let points = get_scroll_snap_points(
        scroll_viewer,
        content,
        horizontal,
        snap_points_type,
        zoom_factor,
        zoom_factor,
        max_offset,
        viewport,
    );

    let use_current_for_single =
        snap_points_type == SNAP_POINTS_TYPE_MANDATORY_SINGLE && *target_offset != current_offset;
    let sign_factor = if *target_offset > current_offset { 1.0 } else { -1.0 };

    let mut closest_snap_point = 0.0f64;
    let mut smallest_distance = f64::MAX;

    if points.are_regular && points.regular_interval > 0.0 {
        let regular_offset = f64::from(points.regular_offset);
        let regular_interval = f64::from(points.regular_interval);
        if use_current_for_single {
            if regular_offset.is_finite() && regular_interval.is_finite() {
                *target_offset = next_regular_snap_point(
                    current_offset,
                    sign_factor > 0.0,
                    regular_offset,
                    regular_interval,
                    (min_offset, max_offset),
                );
            }
            return;
        }
        if *target_offset <= regular_offset {
            closest_snap_point = regular_offset;
        } else {
            closest_snap_point = ((*target_offset - regular_offset) / regular_interval).round_ties_even()
                * regular_interval
                + regular_offset;
        }
        if closest_snap_point > max_offset {
            closest_snap_point -= regular_interval;
        }
        if closest_snap_point >= min_offset && closest_snap_point <= max_offset {
            *target_offset = closest_snap_point;
        }
    } else if !points.irregular.is_empty() {
        if use_current_for_single {
            for snap_point in &points.irregular {
                let snap_point = f64::from(*snap_point);
                if snap_point >= min_offset
                    && snap_point <= max_offset
                    && sign_factor * (snap_point - current_offset) > 0.0
                    && sign_factor * (snap_point - current_offset) < smallest_distance
                {
                    smallest_distance = sign_factor * (snap_point - current_offset);
                    closest_snap_point = snap_point;
                }
            }
            if smallest_distance == f64::MAX {
                for snap_point in &points.irregular {
                    if smallest_distance == 0.0 {
                        break;
                    }
                    let snap_point = f64::from(*snap_point);
                    if snap_point >= min_offset
                        && snap_point <= max_offset
                        && sign_factor * (current_offset - snap_point) >= 0.0
                        && sign_factor * (current_offset - snap_point) < smallest_distance
                    {
                        smallest_distance = sign_factor * (current_offset - snap_point);
                        closest_snap_point = snap_point;
                    }
                }
            }
        } else {
            for snap_point in &points.irregular {
                let snap_point = f64::from(*snap_point);
                if snap_point >= min_offset
                    && snap_point <= max_offset
                    && (*target_offset - snap_point).abs() < smallest_distance
                {
                    smallest_distance = (*target_offset - snap_point).abs();
                    closest_snap_point = snap_point;
                }
            }
        }
        *target_offset = closest_snap_point;
    }
}

/// The snap points type of an axis (`HorizontalSnapPointsType`/`VerticalSnapPointsType`).
pub(crate) fn snap_points_type(scroll_viewer: &DependencyObject, horizontal: bool) -> i64 {
    if horizontal {
        get_enum(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSTYPE)
    } else {
        get_enum(scroll_viewer, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE)
    }
}

/// The snap type of an axis that counts items, if it asks for whole items: only the mandatory kinds
/// with the alignment Near do (`AdjustLogicalOffsetWithMandatorySnapPoints`,
/// ScrollViewer_Partial.cpp:12320-12337).
pub(crate) fn mandatory_item_type(scroll_viewer: &DependencyObject, horizontal: bool) -> Option<i64> {
    let alignment = if horizontal {
        PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSALIGNMENT
    } else {
        PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT
    };
    let snap_type = snap_points_type(scroll_viewer, horizontal);
    (matches!(snap_type, SNAP_POINTS_TYPE_MANDATORY | SNAP_POINTS_TYPE_MANDATORY_SINGLE)
        && get_enum(scroll_viewer, alignment) == SNAP_ALIGNMENT_NEAR)
        .then_some(snap_type)
}

/// Whether either axis has snap points configured (other than `None`).
pub(crate) fn has_any_snap_points(scroll_viewer: &DependencyObject) -> bool {
    snap_points_type(scroll_viewer, true) != SNAP_POINTS_TYPE_NONE
        || snap_points_type(scroll_viewer, false) != SNAP_POINTS_TYPE_NONE
}

/// Whether an axis snaps after inertia as a single step (`OptionalSingle` or `MandatorySingle`).
pub(crate) fn is_single_snap_points_type(snap_type: i64) -> bool {
    snap_type == SNAP_POINTS_TYPE_OPTIONAL_SINGLE || snap_type == SNAP_POINTS_TYPE_MANDATORY_SINGLE
}

/// Whether the content is a scroll snap points provider with snap points on `horizontal`.
pub(crate) fn axis_has_snap_points(scroll_viewer: &DependencyObject, horizontal: bool) -> bool {
    let content = match ContentControl::content(scroll_viewer) {
        Value::Object(content) if is_snap_points_info(&content) => content,
        _ => return false,
    };
    if are_snap_points_regular(&content, horizontal) {
        let (_, interval) = get_regular_snap_points(
            &content,
            horizontal,
            if horizontal {
                get_enum(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSALIGNMENT)
            } else {
                get_enum(scroll_viewer, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT)
            },
        );
        return interval > 0.0;
    }
    !get_irregular_snap_points(
        &content,
        horizontal,
        if horizontal {
            get_enum(scroll_viewer, PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSALIGNMENT)
        } else {
            get_enum(scroll_viewer, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT)
        },
    )
    .is_empty()
}

/// `AdjustZoomFactorWithMandatorySnapPoints` (ScrollViewer_Partial.cpp:12550): the nearest of the
/// `ZoomSnapPoints` inside the limits, for both mandatory kinds. The others, and a list without such a
/// point, leave the zoom factor.
pub(crate) fn adjust_zoom_factor_for_snap_points(scroll_viewer: &DependencyObject, zoom: f32) -> f32 {
    let kind = get_enum(scroll_viewer, PROP_SCROLLVIEWER_ZOOMSNAPPOINTSTYPE);
    if !matches!(kind, SNAP_POINTS_TYPE_MANDATORY | SNAP_POINTS_TYPE_MANDATORY_SINGLE) {
        return zoom;
    }
    let (Some(points), Some(presenter)) =
        (scroll_viewer::zoom_snap_points(scroll_viewer), scroll_viewer::presenter(scroll_viewer))
    else {
        return zoom;
    };
    let limits = scroll_content_presenter_managed::zoom_bounds(&presenter);
    nearest_zoom_snap_point(&DoubleCollection::values(&points), limits, zoom)
}

/// Of two at the same distance the first one of the list. The limits are finite and positive, so no entry
/// that is not, is inside them.
fn nearest_zoom_snap_point(points: &[f64], (min, max): (f32, f32), zoom: f32) -> f32 {
    let inside = points.iter().map(|point| *point as f32).filter(|point| (min..=max).contains(point));
    inside.min_by(|a, b| (a - zoom).abs().total_cmp(&(b - zoom).abs())).unwrap_or(zoom)
}

/// `AdjustOffsetsForSnapPoints` helper for the resting snap after a motion that ends at these offsets:
/// returns the snapped `(horizontal, vertical)` offsets when they are more than half a pixel away.
pub(crate) fn resting_snap_offsets(
    scroll_viewer: &DependencyObject,
    (horizontal, vertical): (f64, f64),
) -> Option<(f64, f64)> {
    if !has_any_snap_points(scroll_viewer) {
        return None;
    }
    let mut h = Some(horizontal);
    let mut v = Some(vertical);
    // Nothing moves any more: the nearest point, also with single snap points.
    adjust_offsets_for_snap_points(scroll_viewer, &mut h, &mut v, None, true);
    let snapped_h = h.unwrap_or(horizontal);
    let snapped_v = v.unwrap_or(vertical);
    if (snapped_h - horizontal).abs() > 0.5 || (snapped_v - vertical).abs() > 0.5 {
        Some((snapped_h, snapped_v))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{first_point_in_content, last_offset, nearest_zoom_snap_point, next_regular_snap_point};

    #[test]
    fn only_points_inside_the_limits_count() {
        let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0, 1e300, 0.49, 4.01];
        assert_eq!(nearest_zoom_snap_point(&bad, (0.5, 4.0), 1.3), 1.3);
        assert_eq!(nearest_zoom_snap_point(&[], (0.5, 4.0), 1.3), 1.3);
        let mixed = [&bad[..], &[4.0, 2.0, 1.0, 0.5]].concat();
        for (zoom, expected) in [(1.3, 1.0), (1.6, 2.0), (1.5, 2.0), (100.0, 4.0), (0.01, 0.5)] {
            assert_eq!(nearest_zoom_snap_point(&mixed, (0.5, 4.0), zoom), expected, "{zoom}");
        }
        // The first of the list wins when two are as near.
        assert_eq!(nearest_zoom_snap_point(&[1.0, 2.0], (0.5, 4.0), 1.5), 1.0);
    }

    #[test]
    fn the_next_regular_point_lies_in_the_direction_of_the_speed() {
        // (current, forwards, first point, interval, end of the range, expected)
        for (current, forwards, first, interval, end, expected) in [
            (170.0, true, 0.0, 100.0, 800.0, 200.0),
            (120.0, true, 0.0, 100.0, 800.0, 200.0),
            (170.0, false, 0.0, 100.0, 800.0, 100.0),
            (100.0, true, 0.0, 100.0, 800.0, 200.0),
            (100.0, false, 0.0, 100.0, 800.0, 0.0),
            // Within 0.001 of an interval it stands on the point, on both sides of it.
            (99.95, true, 0.0, 100.0, 800.0, 200.0),
            (100.05, false, 0.0, 100.0, 800.0, 0.0),
            (99.8, true, 0.0, 100.0, 800.0, 100.0),
            (100.2, false, 0.0, 100.0, 800.0, 100.0),
            // The ends of the range.
            (0.0, false, 0.0, 100.0, 800.0, 0.0),
            (800.0, true, 0.0, 100.0, 800.0, 800.0),
            (210.0, true, 0.0, 100.0, 250.0, 200.0),
            (10.0, true, 0.0, 100.0, 0.0, 0.0),
            // Before the first point both ways lead to it.
            (10.0, true, 30.0, 100.0, 800.0, 30.0),
            (10.0, false, 30.0, 100.0, 800.0, 30.0),
            // The last point is not lost to the rounding of an interval of single precision.
            (2980.0, true, 0.0, f64::from(33.4f32), 3006.0 - 1e-4, 3006.0 - 1e-4),
        ] {
            let next = next_regular_snap_point(current, forwards, first, interval, (0.0, end));
            assert!((next - expected).abs() < 1e-9, "from {current}, forwards {forwards}: {next}, expected {expected}");
        }
    }

    #[test]
    fn a_page_of_a_decimal_width_is_a_point() {
        let width = f64::from(301.333_f32);
        let end = last_offset(5.0 * 301.333, 1.0, 301.0);
        for page in 0..4 {
            // The presenter keeps the offset in another precision.
            let stands = f64::from((f64::from(page) * 301.333) as f32);
            let next = next_regular_snap_point(stands, true, 0.0, width, (0.0, end));
            assert!((next - f64::from(page + 1) * width).abs() < 0.01, "from page {page}: {next}");
            let back = next_regular_snap_point(next, false, 0.0, width, (0.0, end));
            assert!((back - stands).abs() < 0.01, "back to page {page}: {back}");
        }
    }

    #[test]
    fn the_first_centred_point_is_found_without_counting() {
        assert_eq!(first_point_in_content(-75.0, 50.0), 25.0);
        assert_eq!(first_point_in_content(-100.0, 50.0), 0.0);
        assert_eq!(first_point_in_content(12.0, 50.0), 12.0);
        for step in [1e-6, 1e-30, 0.0, -1.0, f32::NAN, f32::INFINITY] {
            let first = first_point_in_content(-100.0, step);
            assert!((0.0..=1e-5).contains(&first), "step {step}: {first}");
        }
    }

    /// From a tiny interval the content does not leave its range.
    #[test]
    fn a_tiny_interval_stays_in_the_range() {
        for interval in [1e-6, 1e-30, f64::from(f32::MIN_POSITIVE)] {
            for forwards in [true, false] {
                let next = next_regular_snap_point(180.0, forwards, 0.0, interval, (0.0, 800.0));
                assert!((next - 180.0).abs() < 1e-3, "interval {interval}: {next}");
            }
        }
    }
}

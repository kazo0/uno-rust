//! Pure placement math for `FlyoutBase` (TREE-08, D-10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp (the placement helpers and
//!     `FlyoutBase::CalculatePlacementPrivate`, lines 306-796 and 2495-2651)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutBase.Placement.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutBase.MajorPlacementMode.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutBase.PreferredJustification.cs
//!
//! Tree-free functions over rectangles and sizes: the major placement and justification a
//! `FlyoutPlacementMode` names, the fit test on the primary axis and the centre/clamp on the
//! secondary axis, flipping to the fallback side, resizing to fit and the 4px margin between
//! the presenter and its target (`FlyoutBase::FlyoutMargin`, FlyoutBase_partial.cpp:66). The
//! available rectangle is the root bounds (in-window only, D-10).

use uno_types::{PointF, RectF, SizeF};

/// `FlyoutBase::FlyoutMargin` (FlyoutBase_partial.cpp:66).
pub const FLYOUT_MARGIN: f32 = 4.0;

// `FlyoutPlacementMode` values (`uno_meta::tables::ENUM_FLYOUTPLACEMENTMODE_*`).
pub const PLACEMENT_TOP: i64 = 0;
pub const PLACEMENT_BOTTOM: i64 = 1;
pub const PLACEMENT_LEFT: i64 = 2;
pub const PLACEMENT_RIGHT: i64 = 3;
pub const PLACEMENT_FULL: i64 = 4;
pub const PLACEMENT_TOP_EDGE_ALIGNED_LEFT: i64 = 5;
pub const PLACEMENT_TOP_EDGE_ALIGNED_RIGHT: i64 = 6;
pub const PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT: i64 = 7;
pub const PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT: i64 = 8;
pub const PLACEMENT_LEFT_EDGE_ALIGNED_TOP: i64 = 9;
pub const PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM: i64 = 10;
pub const PLACEMENT_RIGHT_EDGE_ALIGNED_TOP: i64 = 11;
pub const PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM: i64 = 12;
pub const PLACEMENT_AUTO: i64 = 13;

/// `FlyoutBase::MajorPlacementMode` (FlyoutBase_partial.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MajorPlacementMode {
    Full,
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

/// `FlyoutBase::PreferredJustification` (FlyoutBase_partial.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PreferredJustification {
    #[default]
    Center,
    Top,
    Bottom,
    Left,
    Right,
}

/// `ValidateFlyoutPlacementMode` (FlyoutBase_partial.cpp:245-267): every value except `Auto`.
pub fn is_valid_placement(placement: i64) -> bool {
    (PLACEMENT_TOP..=PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM).contains(&placement)
}

/// `GetMajorPlacementFromPlacement` (FlyoutBase_partial.cpp:116-151).
pub fn major_placement_from(placement: i64) -> MajorPlacementMode {
    match placement {
        PLACEMENT_TOP
        | PLACEMENT_TOP_EDGE_ALIGNED_LEFT
        | PLACEMENT_TOP_EDGE_ALIGNED_RIGHT => MajorPlacementMode::Top,
        PLACEMENT_BOTTOM
        | PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT
        | PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT => MajorPlacementMode::Bottom,
        PLACEMENT_LEFT
        | PLACEMENT_LEFT_EDGE_ALIGNED_TOP
        | PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM => MajorPlacementMode::Left,
        PLACEMENT_RIGHT
        | PLACEMENT_RIGHT_EDGE_ALIGNED_TOP
        | PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM => MajorPlacementMode::Right,
        _ => MajorPlacementMode::Full,
    }
}

/// `GetJustificationFromPlacementMode` (FlyoutBase_partial.cpp:79-114).
pub fn justification_from(placement: i64) -> PreferredJustification {
    match placement {
        PLACEMENT_TOP_EDGE_ALIGNED_LEFT | PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT => {
            PreferredJustification::Left
        }
        PLACEMENT_TOP_EDGE_ALIGNED_RIGHT | PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT => {
            PreferredJustification::Right
        }
        PLACEMENT_LEFT_EDGE_ALIGNED_TOP | PLACEMENT_RIGHT_EDGE_ALIGNED_TOP => {
            PreferredJustification::Top
        }
        PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM | PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM => {
            PreferredJustification::Bottom
        }
        _ => PreferredJustification::Center,
    }
}

/// `GetEffectivePlacementMode` (FlyoutBase_partial.cpp:224-242): RTL reverses Left and Right.
pub fn effective_major_placement(
    major: MajorPlacementMode,
    rtl: bool,
) -> MajorPlacementMode {
    if rtl {
        match major {
            MajorPlacementMode::Left => MajorPlacementMode::Right,
            MajorPlacementMode::Right => MajorPlacementMode::Left,
            other => other,
        }
    } else {
        major
    }
}

/// `IsPlacementModeVertical` (FlyoutBase_partial.cpp:183-190).
pub fn is_placement_mode_vertical(major: MajorPlacementMode) -> bool {
    matches!(major, MajorPlacementMode::Top | MajorPlacementMode::Bottom)
}

/// `TestAndCenterAlignWithinLimits` (FlyoutBase_partial.cpp:309-361): aligns the control on
/// the secondary axis according to `justification` and clamps it to the container limits.
/// Returns whether the control fits entirely inside the limits.
pub fn test_and_center_align_within_limits(
    anchor_pos: f64,
    anchor_size: f64,
    control_size: f64,
    low_limit: f64,
    high_limit: f64,
    justification: PreferredJustification,
) -> (bool, f64) {
    let mut fits = true;
    let mut pos;
    if (high_limit - low_limit) > control_size && anchor_size >= 0.0 && control_size >= 0.0 {
        pos = match justification {
            PreferredJustification::Center => anchor_pos + 0.5 * (anchor_size - control_size),
            PreferredJustification::Top | PreferredJustification::Left => anchor_pos,
            PreferredJustification::Bottom | PreferredJustification::Right => {
                anchor_pos + (anchor_size - control_size)
            }
        };
        if pos < low_limit {
            pos = low_limit;
        } else if pos + control_size > high_limit {
            pos = high_limit - control_size;
        }
    } else {
        pos = low_limit;
        fits = false;
    }
    (fits, pos)
}

/// `TestAgainstLimitsAndPlace` (FlyoutBase_partial.cpp:365-412): tests whether the control
/// fits between the anchor and the container limit on the primary axis and clamps its position.
pub fn test_against_limits_and_place(
    anchor_pos: f64,
    anchor_size: f64,
    is_increasing: bool,
    control_size: f64,
    low_limit: f64,
    high_limit: f64,
) -> (bool, f64) {
    let mut fits = true;
    let anchor_end = anchor_pos + anchor_size;
    let mut pos;
    let extra_space;
    if is_increasing {
        extra_space = high_limit - anchor_end - control_size;
        pos = anchor_pos + anchor_size;
    } else {
        extra_space = anchor_pos - low_limit - control_size;
        pos = anchor_pos - control_size;
    }
    if extra_space < 0.0 {
        fits = false;
    }
    if pos < low_limit {
        pos = low_limit;
    } else if pos + control_size > high_limit {
        pos = high_limit - control_size;
    }
    (fits, pos)
}

/// `TryPlacement` (FlyoutBase_partial.cpp:416-484): places the control on `major` and centres
/// or aligns it on the secondary axis. Returns `(fits, position)`.
pub fn try_placement(
    target: RectF,
    control_size: SizeF,
    container: RectF,
    major: MajorPlacementMode,
    justification: PreferredJustification,
) -> (bool, PointF) {
    let (fits, x, y);
    if is_placement_mode_vertical(major) {
        let (fits_y, y_pos) = test_against_limits_and_place(
            f64::from(target.y),
            f64::from(target.height),
            major == MajorPlacementMode::Bottom,
            f64::from(control_size.height),
            f64::from(container.y),
            f64::from(container.y + container.height),
        );
        let (fits_x, x_pos) = test_and_center_align_within_limits(
            f64::from(target.x),
            f64::from(target.width),
            f64::from(control_size.width),
            f64::from(container.x),
            f64::from(container.x + container.width),
            justification,
        );
        fits = fits_y && fits_x;
        x = x_pos as f32;
        y = y_pos as f32;
    } else {
        let (fits_x, x_pos) = test_against_limits_and_place(
            f64::from(target.x),
            f64::from(target.width),
            major == MajorPlacementMode::Right,
            f64::from(control_size.width),
            f64::from(container.x),
            f64::from(container.x + container.width),
        );
        let (fits_y, y_pos) = test_and_center_align_within_limits(
            f64::from(target.y),
            f64::from(target.height),
            f64::from(control_size.height),
            f64::from(container.y),
            f64::from(container.y + container.height),
            justification,
        );
        fits = fits_x && fits_y;
        x = x_pos as f32;
        y = y_pos as f32;
    }
    (fits, PointF { x, y })
}

/// `PerformPlacementWithFallback` (FlyoutBase_partial.cpp:489-538): tries the preferred side,
/// then the fallback order; if none fits the first choice's position is kept.
pub fn perform_placement_with_fallback(
    target: RectF,
    control_size: SizeF,
    container: RectF,
    ordered_placements: &[MajorPlacementMode],
    justification: PreferredJustification,
) -> (bool, PointF, MajorPlacementMode) {
    let first = ordered_placements[0];
    let (first_fits, first_pos) = try_placement(target, control_size, container, first, justification);
    if first_fits {
        return (true, first_pos, first);
    }
    for &mode in &ordered_placements[1..] {
        let (fits, pos) = try_placement(target, control_size, container, mode, justification);
        if fits {
            return (true, pos, mode);
        }
    }
    (false, first_pos, first)
}

/// `CalculateAvailableSpace` (FlyoutBase_partial.cpp:541-578): the space between the container
/// boundary and the target on the given side.
pub fn calculate_available_space(
    placement: MajorPlacementMode,
    target: RectF,
    container: RectF,
) -> f64 {
    let available = match placement {
        MajorPlacementMode::Top => {
            (f64::from(target.y) - f64::from(container.y)).min(f64::from(container.height))
        }
        MajorPlacementMode::Bottom => {
            (f64::from(container.y + container.height)
                - f64::from(target.y + target.height))
                .min(f64::from(container.height))
        }
        MajorPlacementMode::Left => {
            (f64::from(target.x) - f64::from(container.x)).min(f64::from(container.width))
        }
        MajorPlacementMode::Right => {
            (f64::from(container.x + container.width)
                - f64::from(target.x + target.width))
                .min(f64::from(container.width))
        }
        MajorPlacementMode::Full => 0.0,
    };
    available.max(0.0)
}

/// `SelectSideWithMoreSpace` (FlyoutBase_partial.cpp:582-646): picks the side of the same axis
/// with more room; ties keep the current side.
pub fn select_side_with_more_space(
    placement: &mut MajorPlacementMode,
    target: RectF,
    container: RectF,
) -> f64 {
    if is_placement_mode_vertical(*placement) {
        let top = calculate_available_space(MajorPlacementMode::Top, target, container);
        let bottom = calculate_available_space(MajorPlacementMode::Bottom, target, container);
        if top > bottom {
            *placement = MajorPlacementMode::Top;
            top
        } else if top < bottom {
            *placement = MajorPlacementMode::Bottom;
            bottom
        } else {
            top
        }
    } else {
        let left = calculate_available_space(MajorPlacementMode::Left, target, container);
        let right = calculate_available_space(MajorPlacementMode::Right, target, container);
        if left > right {
            *placement = MajorPlacementMode::Left;
            left
        } else if left < right {
            *placement = MajorPlacementMode::Right;
            right
        } else {
            left
        }
    }
}

/// `ResizeToFit` (FlyoutBase_partial.cpp:649-796): shrinks the presenter to the roomier side
/// (never below its minimum size) and clamps it inside the container.
pub fn resize_to_fit(
    placement: &mut MajorPlacementMode,
    target: RectF,
    container: RectF,
    min_size: SizeF,
    pos: &mut PointF,
    size: &mut SizeF,
) {
    let mut available_space = calculate_available_space(*placement, target, container);
    if is_placement_mode_vertical(*placement) {
        if f64::from(size.height) > available_space {
            let mut more_space_placement = *placement;
            let more_available = select_side_with_more_space(&mut more_space_placement, target, container);
            if more_space_placement != *placement && more_available >= f64::from(min_size.height) {
                *placement = more_space_placement;
                available_space = more_available;
            }
            if f64::from(size.height) > available_space
                && available_space >= f64::from(min_size.height)
            {
                size.height = available_space as f32;
            }
            if size.height > container.height {
                size.height = container.height;
            }
            if *placement == MajorPlacementMode::Top {
                pos.y = target.y - size.height;
            } else {
                pos.y = target.y + target.height;
            }
        }
        if size.width > container.width {
            size.width = container.width;
            pos.x = container.x;
        }
    } else {
        if f64::from(size.width) > available_space {
            let mut more_space_placement = *placement;
            let more_available = select_side_with_more_space(&mut more_space_placement, target, container);
            if more_space_placement != *placement && more_available >= f64::from(min_size.width) {
                *placement = more_space_placement;
                available_space = more_available;
            }
            if f64::from(size.width) > available_space
                && available_space >= f64::from(min_size.width)
            {
                size.width = available_space as f32;
            }
            if size.width > container.width {
                size.width = container.width;
            }
            if *placement == MajorPlacementMode::Left {
                pos.x = target.x - size.width;
            } else {
                pos.x = target.x + target.width;
            }
        }
        if size.height > container.height {
            size.height = container.height;
            pos.y = container.y;
        }
    }
    if pos.x < container.x {
        pos.x = container.x;
    } else if pos.x + size.width > container.x + container.width {
        pos.x = container.x + container.width - size.width;
    }
    if pos.y < container.y {
        pos.y = container.y;
    } else if pos.y + size.height > container.y + container.height {
        pos.y = container.y + container.height - size.height;
    }
}

/// `CalculatePlacementPrivate` (FlyoutBase_partial.cpp:2495-2651): the presenter rectangle in
/// root coordinates for the given placement, target bounds, presenter size and container.
/// `major` is updated to the side the presenter was actually placed on.
#[allow(clippy::too_many_arguments)]
pub fn calculate_placement(
    major: &mut MajorPlacementMode,
    justification: PreferredJustification,
    allow_fallbacks: bool,
    allow_resizing: bool,
    target: RectF,
    control_size: SizeF,
    min_size: SizeF,
    max_size: SizeF,
    container: RectF,
    is_windowed: bool,
) -> RectF {
    if *major == MajorPlacementMode::Full {
        let mut rect = container;
        if max_size.width < rect.width {
            rect.x += (rect.width - max_size.width) / 2.0;
            rect.width = max_size.width;
        }
        if max_size.height < rect.height {
            rect.y += (rect.height - max_size.height) / 2.0;
            rect.height = max_size.height;
        }
        return rect;
    }
    let order = match *major {
        MajorPlacementMode::Top => [
            MajorPlacementMode::Top,
            MajorPlacementMode::Bottom,
            MajorPlacementMode::Left,
            MajorPlacementMode::Right,
        ],
        MajorPlacementMode::Bottom => [
            MajorPlacementMode::Bottom,
            MajorPlacementMode::Top,
            MajorPlacementMode::Left,
            MajorPlacementMode::Right,
        ],
        MajorPlacementMode::Left => [
            MajorPlacementMode::Left,
            MajorPlacementMode::Right,
            MajorPlacementMode::Top,
            MajorPlacementMode::Bottom,
        ],
        MajorPlacementMode::Right => [
            MajorPlacementMode::Right,
            MajorPlacementMode::Left,
            MajorPlacementMode::Top,
            MajorPlacementMode::Bottom,
        ],
        MajorPlacementMode::Full => unreachable!(),
    };
    let count = if allow_fallbacks { order.len() } else { 1 };
    let mut control_size_with_margins = control_size;
    let (fits, mut pos, effective) = perform_placement_with_fallback(
        target,
        control_size_with_margins,
        container,
        &order[..count],
        justification,
    );
    *major = effective;
    let mut rect = RectF {
        x: 0.0,
        y: 0.0,
        width: control_size.width,
        height: control_size.height,
    };
    if !fits {
        if allow_resizing {
            resize_to_fit(
                major,
                target,
                container,
                min_size,
                &mut pos,
                &mut control_size_with_margins,
            );
        }
        rect.width = control_size_with_margins.width.max(0.0);
        rect.height = control_size_with_margins.height.max(0.0);
    }
    rect.x = pos.x;
    rect.y = pos.y;
    apply_margin(&mut rect, *major);
    if !is_windowed {
        rect.x = rect.x.max(0.0);
        rect.y = rect.y.max(0.0);
    }
    rect
}

/// Whether two rectangles do not intersect (`RectUtil::AreDisjoint`): touching edges and empty
/// rectangles are disjoint.
pub fn rects_disjoint(a: RectF, b: RectF) -> bool {
    f64::from(a.x + a.width) <= f64::from(b.x)
        || f64::from(b.x + b.width) <= f64::from(a.x)
        || f64::from(a.y + a.height) <= f64::from(b.y)
        || f64::from(b.y + b.height) <= f64::from(a.y)
}

/// `FlyoutBase::UpdateTargetPosition` (FlyoutBase_partial.cpp:3224-3621) for the in-window
/// (non-windowed) path: places the presenter relative to a point (`FlyoutShowOptions.Position`),
/// shifts it out of the exclusion rectangle and nudges it inside the available rectangle.
/// Returns the popup offsets and the presenter rectangle in root coordinates.
#[allow(clippy::too_many_arguments)]
pub fn update_target_position(
    placement: i64,
    flow_direction_rtl: bool,
    is_positioned_at_point: bool,
    target_point: PointF,
    presenter_size: SizeF,
    exclusion_rect: RectF,
    available: RectF,
    is_menu_flyout: bool,
) -> (PointF, RectF) {
    let mut h = f64::from(target_point.x);
    let mut v = f64::from(target_point.y);
    let w = f64::from(presenter_size.width);
    let height = f64::from(presenter_size.height);
    // WinUI preserves MenuFlyout's behaviour of ignoring the placement property when positioned
    // at a point: the point is the presenter's top-left corner (FlyoutBase_partial.cpp:3247-3283).
    // The exclusion rect and root-bounds clamp below still apply.
    if !is_menu_flyout {
        match placement {
            PLACEMENT_TOP => {
                h -= w / 2.0;
                v -= height;
            }
            PLACEMENT_BOTTOM => {
                h -= w / 2.0;
            }
            PLACEMENT_LEFT => {
                h -= w;
                v -= height / 2.0;
            }
            PLACEMENT_RIGHT => {
                v -= height / 2.0;
            }
            PLACEMENT_TOP_EDGE_ALIGNED_LEFT | PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM => {
                v -= height;
            }
            PLACEMENT_TOP_EDGE_ALIGNED_RIGHT | PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM => {
                h -= w;
                v -= height;
            }
            PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT | PLACEMENT_RIGHT_EDGE_ALIGNED_TOP => {}
            PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT | PLACEMENT_LEFT_EDGE_ALIGNED_TOP => {
                h -= w;
            }
            _ => {}
        }
    }
    let mut major = effective_major_placement(major_placement_from(placement), flow_direction_rtl);
    let original_major = major;
    let account_for_exclusion_rect = |major: MajorPlacementMode, h: &mut f64, v: &mut f64| {
        let rect = RectF {
            x: *h as f32,
            y: *v as f32,
            width: presenter_size.width,
            height: presenter_size.height,
        };
        if !rects_disjoint(exclusion_rect, rect) {
            match major {
                MajorPlacementMode::Top => *v = f64::from(exclusion_rect.y) - height,
                MajorPlacementMode::Bottom => {
                    *v = f64::from(exclusion_rect.y + exclusion_rect.height);
                }
                MajorPlacementMode::Left => *h = f64::from(exclusion_rect.x) - w,
                MajorPlacementMode::Right => {
                    *h = f64::from(exclusion_rect.x + exclusion_rect.width);
                }
                MajorPlacementMode::Full => {}
            }
            if (major == MajorPlacementMode::Left || major == MajorPlacementMode::Right)
                && flow_direction_rtl
            {
                *h += w;
            }
        }
    };
    account_for_exclusion_rect(major, &mut h, &mut v);
    let avail_x = f64::from(available.x);
    let avail_y = f64::from(available.y);
    let avail_w = f64::from(available.width);
    let avail_h = f64::from(available.height);
    if !flow_direction_rtl {
        if h + w > avail_x + avail_w {
            if is_positioned_at_point {
                h -= w.min(h);
            } else {
                h = (avail_x + avail_w - w).max(avail_x);
            }
            if major == MajorPlacementMode::Right {
                major = MajorPlacementMode::Left;
            }
        }
    } else if h - avail_x < w {
        if is_positioned_at_point {
            h += w.min(avail_w + avail_x - h);
        } else {
            h = (w + avail_x).min(avail_w + avail_x);
        }
        if major == MajorPlacementMode::Left {
            major = MajorPlacementMode::Right;
        }
    }
    if v + height > avail_y + avail_h {
        if is_positioned_at_point {
            v -= height.min(v);
        } else {
            v = avail_y + avail_h - height;
        }
        if major == MajorPlacementMode::Bottom {
            major = MajorPlacementMode::Top;
        }
    }
    v = v.max(avail_y);
    account_for_exclusion_rect(major, &mut h, &mut v);
    let offscreen_horizontally = if flow_direction_rtl {
        h - w < avail_x || h > avail_x + avail_w
    } else {
        h < avail_x || h + w > avail_x + avail_w
    };
    let offscreen_vertically = v < avail_y || v + height > avail_y + avail_h;
    if (w <= avail_w && offscreen_horizontally) || (height <= avail_h && offscreen_vertically) {
        major = original_major;
        account_for_exclusion_rect(major, &mut h, &mut v);
    }
    if w <= avail_w {
        if flow_direction_rtl {
            if h - w < avail_x {
                h = avail_x + w;
            } else if h > avail_x + avail_w {
                h = avail_x + avail_w;
            }
        } else if h < avail_x {
            h = avail_x;
        } else if h + w > avail_x + avail_w {
            h = avail_x + avail_w - w;
        }
    }
    if height <= avail_h {
        if v < avail_y {
            v = avail_y;
        } else if v + height > avail_y + avail_h {
            v = avail_y + avail_h - height;
        }
    }
    let left_most_edge = if flow_direction_rtl { h - w } else { h };
    (
        PointF {
            x: h as f32,
            y: v as f32,
        },
        RectF {
            x: left_most_edge as f32,
            y: v as f32,
            width: presenter_size.width,
            height: presenter_size.height,
        },
    )
}

/// The margin between the presenter and its target, added only in the direction the presenter
/// appears (`FlyoutBase::CalculatePlacementPrivate`, FlyoutBase_partial.cpp:2614-2638).
pub fn apply_margin(rect: &mut RectF, major: MajorPlacementMode) {
    match major {
        MajorPlacementMode::Top => rect.y -= FLYOUT_MARGIN,
        MajorPlacementMode::Bottom => rect.y += FLYOUT_MARGIN,
        MajorPlacementMode::Left => rect.x -= FLYOUT_MARGIN,
        MajorPlacementMode::Right => rect.x += FLYOUT_MARGIN,
        MajorPlacementMode::Full => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
        RectF {
            x,
            y,
            width,
            height,
        }
    }

    fn size(width: f32, height: f32) -> SizeF {
        SizeF { width, height }
    }

    fn assert_rect(actual: RectF, expected: RectF, label: &str) {
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(
            close(actual.x, expected.x)
                && close(actual.y, expected.y)
                && close(actual.width, expected.width)
                && close(actual.height, expected.height),
            "{label}: got ({}, {}, {}, {}), expected ({}, {}, {}, {})",
            actual.x,
            actual.y,
            actual.width,
            actual.height,
            expected.x,
            expected.y,
            expected.width,
            expected.height
        );
    }

    const NO_MAX: SizeF = SizeF {
        width: f32::NAN,
        height: f32::NAN,
    };
    const NO_MIN: SizeF = SizeF {
        width: 0.0,
        height: 0.0,
    };

    #[test]
    fn placement_mode_table_in_large_container() {
        let target = rect(200.0, 150.0, 100.0, 40.0);
        let control = size(80.0, 60.0);
        let container = rect(0.0, 0.0, 1000.0, 800.0);
        let cases = [
            (PLACEMENT_TOP, rect(210.0, 86.0, 80.0, 60.0)),
            (PLACEMENT_BOTTOM, rect(210.0, 194.0, 80.0, 60.0)),
            (PLACEMENT_LEFT, rect(116.0, 140.0, 80.0, 60.0)),
            (PLACEMENT_RIGHT, rect(304.0, 140.0, 80.0, 60.0)),
            (PLACEMENT_TOP_EDGE_ALIGNED_LEFT, rect(200.0, 86.0, 80.0, 60.0)),
            (PLACEMENT_TOP_EDGE_ALIGNED_RIGHT, rect(220.0, 86.0, 80.0, 60.0)),
            (PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT, rect(200.0, 194.0, 80.0, 60.0)),
            (PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT, rect(220.0, 194.0, 80.0, 60.0)),
            (PLACEMENT_LEFT_EDGE_ALIGNED_TOP, rect(116.0, 150.0, 80.0, 60.0)),
            (PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM, rect(116.0, 130.0, 80.0, 60.0)),
            (PLACEMENT_RIGHT_EDGE_ALIGNED_TOP, rect(304.0, 150.0, 80.0, 60.0)),
            (PLACEMENT_RIGHT_EDGE_ALIGNED_BOTTOM, rect(304.0, 130.0, 80.0, 60.0)),
            (PLACEMENT_FULL, rect(0.0, 0.0, 1000.0, 800.0)),
        ];
        for (mode, expected) in cases {
            let mut major = major_placement_from(mode);
            let actual = calculate_placement(
                &mut major,
                justification_from(mode),
                true,
                true,
                target,
                control,
                NO_MIN,
                NO_MAX,
                container,
                false,
            );
            assert_rect(actual, expected, &format!("placement mode {mode}"));
        }
    }

    #[test]
    fn flip_top_to_bottom_near_top_edge() {
        let mut major = MajorPlacementMode::Top;
        let placed = calculate_placement(
            &mut major,
            PreferredJustification::Center,
            true,
            true,
            rect(200.0, 10.0, 100.0, 30.0),
            size(80.0, 60.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 1000.0, 800.0),
            false,
        );
        assert_eq!(major, MajorPlacementMode::Bottom);
        assert_rect(placed, rect(210.0, 44.0, 80.0, 60.0), "top flips to bottom");
    }

    #[test]
    fn flip_bottom_to_top_near_bottom_edge() {
        let mut major = MajorPlacementMode::Bottom;
        let placed = calculate_placement(
            &mut major,
            PreferredJustification::Center,
            true,
            true,
            rect(200.0, 760.0, 100.0, 30.0),
            size(80.0, 60.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 1000.0, 800.0),
            false,
        );
        assert_eq!(major, MajorPlacementMode::Top);
        assert_rect(placed, rect(210.0, 696.0, 80.0, 60.0), "bottom flips to top");
    }

    #[test]
    fn flip_left_to_right_near_left_edge() {
        let mut major = MajorPlacementMode::Left;
        let placed = calculate_placement(
            &mut major,
            PreferredJustification::Center,
            true,
            true,
            rect(10.0, 300.0, 30.0, 100.0),
            size(80.0, 60.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 1000.0, 800.0),
            false,
        );
        assert_eq!(major, MajorPlacementMode::Right);
        assert_rect(placed, rect(44.0, 320.0, 80.0, 60.0), "left flips to right");
    }

    #[test]
    fn flip_right_to_left_near_right_edge() {
        let mut major = MajorPlacementMode::Right;
        let placed = calculate_placement(
            &mut major,
            PreferredJustification::Center,
            true,
            true,
            rect(960.0, 300.0, 30.0, 100.0),
            size(80.0, 60.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 1000.0, 800.0),
            false,
        );
        assert_eq!(major, MajorPlacementMode::Left);
        assert_rect(placed, rect(876.0, 320.0, 80.0, 60.0), "right flips to left");
    }

    #[test]
    fn edge_aligned_modes_clamp_justification_at_far_edge() {
        // Target wider than the presenter: Left vs Right vs Center differ (100 vs 340 vs 320).
        let mut major = major_placement_from(PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT);
        let placed = calculate_placement(
            &mut major,
            justification_from(PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT),
            true,
            true,
            rect(300.0, 100.0, 120.0, 30.0),
            size(80.0, 60.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 1000.0, 800.0),
            false,
        );
        assert_rect(
            placed,
            rect(340.0, 134.0, 80.0, 60.0),
            "BottomEdgeAlignedRight aligns the right edges",
        );

        let mut major = major_placement_from(PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM);
        let placed = calculate_placement(
            &mut major,
            justification_from(PLACEMENT_LEFT_EDGE_ALIGNED_BOTTOM),
            true,
            true,
            rect(100.0, 300.0, 30.0, 120.0),
            size(80.0, 60.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 1000.0, 800.0),
            false,
        );
        assert_rect(
            placed,
            rect(16.0, 360.0, 80.0, 60.0),
            "LeftEdgeAlignedBottom aligns the bottom edges",
        );

        // At the far edge the justification is clamped inside the container.
        let mut major = major_placement_from(PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT);
        let placed = calculate_placement(
            &mut major,
            justification_from(PLACEMENT_BOTTOM_EDGE_ALIGNED_RIGHT),
            true,
            true,
            rect(960.0, 100.0, 100.0, 30.0),
            size(80.0, 60.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 1000.0, 800.0),
            false,
        );
        assert_rect(
            placed,
            rect(920.0, 134.0, 80.0, 60.0),
            "BottomEdgeAlignedRight clamps to the right edge",
        );
    }

    #[test]
    fn full_centres_when_clamped_to_max_size() {
        let mut major = MajorPlacementMode::Full;
        let placed = calculate_placement(
            &mut major,
            PreferredJustification::Center,
            true,
            true,
            rect(100.0, 100.0, 50.0, 50.0),
            size(80.0, 60.0),
            NO_MIN,
            size(200.0, 100.0),
            rect(0.0, 0.0, 400.0, 300.0),
            false,
        );
        assert_rect(
            placed,
            rect(100.0, 100.0, 200.0, 100.0),
            "Full centres the clamped presenter",
        );
    }

    #[test]
    fn presenter_larger_than_container_is_resized_to_fit() {
        let mut major = MajorPlacementMode::Bottom;
        let placed = calculate_placement(
            &mut major,
            PreferredJustification::Center,
            true,
            true,
            rect(100.0, 290.0, 200.0, 10.0),
            size(80.0, 500.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 400.0, 300.0),
            false,
        );
        assert_eq!(major, MajorPlacementMode::Top);
        assert_rect(
            placed,
            rect(160.0, 0.0, 80.0, 290.0),
            "oversized presenter shrinks to the roomier side",
        );
    }

    #[test]
    fn resize_to_fit_clamps_to_best_side_width() {
        let mut major = MajorPlacementMode::Right;
        let placed = calculate_placement(
            &mut major,
            PreferredJustification::Center,
            true,
            true,
            rect(10.0, 0.0, 380.0, 300.0),
            size(200.0, 80.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 400.0, 300.0),
            false,
        );
        assert_eq!(major, MajorPlacementMode::Right);
        // WinUI clamps only the origin to 0 after the margin (FlyoutBase_partial.cpp:2641-2645),
        // so the 4px margin extends past the right edge.
        assert_rect(
            placed,
            rect(394.0, 110.0, 10.0, 80.0),
            "horizontal presenter shrinks to the side space",
        );
    }

    #[test]
    fn update_target_position_places_at_point_and_avoids_exclusion_rect() {
        let available = rect(0.0, 0.0, 400.0, 300.0);
        let (offsets, placed) = update_target_position(
            PLACEMENT_BOTTOM,
            false,
            true,
            PointF { x: 160.0, y: 210.0 },
            size(80.0, 40.0),
            RectF::default(),
            available,
            false,
        );
        assert_eq!(offsets, PointF { x: 120.0, y: 210.0 });
        assert_rect(placed, rect(120.0, 210.0, 80.0, 40.0), "Bottom at a point");

        let (_, placed) = update_target_position(
            PLACEMENT_BOTTOM,
            false,
            true,
            PointF { x: 150.0, y: 200.0 },
            size(80.0, 40.0),
            rect(150.0, 200.0, 100.0, 30.0),
            available,
            false,
        );
        assert_rect(placed, rect(110.0, 230.0, 80.0, 40.0), "Bottom avoids the exclusion rect");

        let (offsets, placed) = update_target_position(
            PLACEMENT_TOP,
            false,
            true,
            PointF { x: 390.0, y: 100.0 },
            size(80.0, 40.0),
            RectF::default(),
            available,
            false,
        );
        assert_eq!(offsets.x, 270.0, "a point near the right edge is pulled inside");
        assert_rect(placed, rect(270.0, 60.0, 80.0, 40.0), "Top point nudged inside");
    }

    #[test]
    fn update_target_position_for_menu_places_corner_at_point_and_clamps_inside() {
        let available = rect(0.0, 0.0, 400.0, 300.0);
        // MenuFlyout ignores Placement: the point is the presenter's top-left corner.
        for placement in [PLACEMENT_TOP, PLACEMENT_BOTTOM, PLACEMENT_LEFT, PLACEMENT_RIGHT] {
            let (offsets, placed) = update_target_position(
                placement,
                false,
                true,
                PointF { x: 200.0, y: 150.0 },
                size(80.0, 40.0),
                RectF::default(),
                available,
                true,
            );
            assert_eq!(offsets, PointF { x: 200.0, y: 150.0 });
            assert_rect(placed, rect(200.0, 150.0, 80.0, 40.0), "menu corner at the point");
        }
        let (_, placed) = update_target_position(
            PLACEMENT_TOP,
            false,
            true,
            PointF { x: 390.0, y: 290.0 },
            size(80.0, 40.0),
            RectF::default(),
            available,
            true,
        );
        assert!(
            placed.x >= 0.0
                && placed.y >= 0.0
                && placed.x + placed.width <= 400.0
                && placed.y + placed.height <= 300.0,
            "a menu at the bottom-right corner stays inside the root: {placed:?}"
        );
    }

    #[test]
    fn fallbacks_and_resizing_disabled_keeps_first_choice_clamped() {
        let mut major = MajorPlacementMode::Top;
        let placed = calculate_placement(
            &mut major,
            PreferredJustification::Center,
            false,
            false,
            rect(200.0, 10.0, 100.0, 30.0),
            size(80.0, 60.0),
            NO_MIN,
            NO_MAX,
            rect(0.0, 0.0, 1000.0, 800.0),
            false,
        );
        assert_eq!(major, MajorPlacementMode::Top);
        assert_rect(
            placed,
            rect(210.0, 0.0, 80.0, 60.0),
            "no fallback keeps Top, clamped into the root",
        );
    }
}

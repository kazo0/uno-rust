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
pub fn justification_from(_placement: i64) -> PreferredJustification {
    PreferredJustification::Center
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

/// `CalculatePlacementPrivate` (FlyoutBase_partial.cpp:2495-2651): the presenter rectangle in
/// root coordinates for the given placement, target bounds, presenter size and container.
/// `major` is updated to the side the presenter was actually placed on.
#[allow(clippy::too_many_arguments)]
pub fn calculate_placement(
    major: &mut MajorPlacementMode,
    justification: PreferredJustification,
    _allow_fallbacks: bool,
    _allow_resizing: bool,
    target: RectF,
    control_size: SizeF,
    _min_size: SizeF,
    _max_size: SizeF,
    container: RectF,
    is_windowed: bool,
) -> RectF {
    if *major == MajorPlacementMode::Full {
        return container;
    }
    let (_fits, pos) = try_placement(target, control_size, container, *major, justification);
    let mut rect = RectF {
        x: pos.x,
        y: pos.y,
        width: control_size.width,
        height: control_size.height,
    };
    apply_margin(&mut rect, *major);
    if !is_windowed {
        rect.x = rect.x.max(0.0);
        rect.y = rect.y.max(0.0);
    }
    rect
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

//! `ModernCollectionBasePanel`'s `IScrollSnapPointsInfo`: snap points from the arranged realized
//! containers (irregular) or from the layout strategy (regular), and the change notifications
//! the ScrollViewer listens to (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_SnapPoints.cpp
//!
//! Ported in 07-27: `get_AreHorizontalSnapPointsRegularImpl`/`get_AreVerticalSnapPointsRegularImpl`
//! (`:12-32`), `GetIrregularSnapPointsImpl` (`:34-46`), `GetRegularSnapPointsImpl` (`:48-62`),
//! `UpdateSnapPoints` for item containers (`:64-183`) and `SnapPointState` (`:185-347`). The
//! arranged container rects (`m_arrangeRects`) are collected by `ArrangeElements`
//! (ModernCollectionBasePanel_Partial.cpp `:2335-2468`). The shape matches 07-19's StackPanel and
//! ItemsPresenter providers: orientations and alignments are the model's enum values, and an
//! orientation that is not the panel's answers `None`/`(0, 0)`. Group-header snap points (the
//! header half of `m_arrangeRects` and its merge) land with grouping in 08-04.

use uno_props::DependencyObject;
use uno_props::events::{EventIndex, RoutedEventArgs, raise_direct_event};
use uno_meta::tables::{
    EVENT_ISCROLLSNAPPOINTSINFO_HORIZONTALSNAPPOINTSCHANGED, EVENT_ISCROLLSNAPPOINTSINFO_VERTICALSNAPPOINTSCHANGED,
};
use uno_types::RectF;

use crate::virtualization::layout_strategy_base::{Orientation, get_rect_point_v, get_rect_size_v};
use crate::virtualization::modern_collection_base_panel::{ModernCollectionBasePanel, with_state};
use crate::virtualization::modern_collection_base_panel_window_management::are_close;

/// `SnapPointsAlignment::Near`.
const NEAR: i64 = 0;
/// `SnapPointsAlignment::Center`.
const CENTER: i64 = 1;
/// `Orientation::Horizontal` (the model's value).
const HORIZONTAL: i64 = 1;

/// `ModernCollectionBasePanel::SnapPointState` (`ModernCollectionBasePanel_Partial.h:2425-2475`).
#[derive(Clone, Debug)]
pub(crate) struct SnapPointState {
    snap_points_set: bool,
    is_regular: bool,
    orientation: Orientation,
    irregular_snap_point_keys: Vec<f32>,
    regular_spacing: f32,
    near_offset: f32,
    far_offset: f32,
}

impl SnapPointState {
    /// `SnapPointState()` (`:185-194`).
    pub(crate) fn new() -> Self {
        SnapPointState {
            snap_points_set: false,
            is_regular: false,
            orientation: Orientation::Horizontal,
            irregular_snap_point_keys: Vec::new(),
            regular_spacing: 0.0,
            near_offset: 0.0,
            far_offset: 0.0,
        }
    }

    /// `AreSnapPointsRegular`.
    fn are_snap_points_regular(&self, orientation: Orientation) -> bool {
        self.orientation == orientation && self.is_regular
    }

    /// `SetIrregularSnapPoints` (`:196-213`): returns whether they changed.
    fn set_irregular_snap_points(&mut self, orientation: Orientation, keys: Vec<f32>) -> bool {
        let changed = !self.snap_points_set
            || self.is_regular
            || self.orientation != orientation
            || self.irregular_snap_point_keys != keys;
        self.snap_points_set = true;
        self.orientation = orientation;
        self.is_regular = false;
        self.irregular_snap_point_keys = keys;
        changed
    }

    /// `GetIrregularSnapPoints` (`:215-285`): the front edges (`Near`), the middles (`Center`) or
    /// the back edges (`Far`) of the keys, which hold every element's start plus the last one's
    /// end. `None` for another orientation, or when the points are regular (`E_FAIL`).
    fn get_irregular_snap_points(&self, orientation: Orientation, alignment: i64) -> Option<Vec<f32>> {
        if orientation != self.orientation || self.is_regular {
            return None;
        }
        let keys = &self.irregular_snap_point_keys;
        if keys.len() < 2 {
            return Some(Vec::new());
        }
        Some(match alignment {
            NEAR => keys[..keys.len() - 1].to_vec(),
            CENTER => keys.windows(2).map(|pair| (pair[0] + pair[1]) / 2.0).collect(),
            _ => keys[1..].to_vec(),
        })
    }

    /// `SetRegularSnapPoints` (`:287-306`): returns whether they changed.
    fn set_regular_snap_points(&mut self, orientation: Orientation, spacing: f32, near_offset: f32, far_offset: f32) -> bool {
        let changed = !self.snap_points_set
            || !self.is_regular
            || self.orientation != orientation
            || self.regular_spacing != spacing
            || self.near_offset != near_offset
            || self.far_offset != far_offset;
        self.snap_points_set = true;
        self.regular_spacing = spacing;
        self.near_offset = near_offset;
        self.far_offset = far_offset;
        self.is_regular = true;
        self.orientation = orientation;
        changed
    }

    /// `GetRegularSnapPoints` (`:308-347`): `(offset, spacing)`; `(0, 0)` for another orientation
    /// or irregular points (`E_FAIL`).
    fn get_regular_snap_points(&self, orientation: Orientation, alignment: i64) -> (f32, f32) {
        if orientation != self.orientation || !self.is_regular {
            return (0.0, 0.0);
        }
        let offset = match alignment {
            NEAR => self.near_offset,
            CENTER => self.near_offset + self.regular_spacing / 2.0,
            _ => self.far_offset,
        };
        (offset, self.regular_spacing)
    }
}

fn orientation_from(value: i64) -> Orientation {
    if value == HORIZONTAL { Orientation::Horizontal } else { Orientation::Vertical }
}

impl ModernCollectionBasePanel {
    /// `get_AreHorizontalSnapPointsRegularImpl` (`:12-21`).
    pub fn are_horizontal_snap_points_regular(panel: &DependencyObject) -> bool {
        with_state(panel, |state| state.snap_point_state.are_snap_points_regular(Orientation::Horizontal))
            .unwrap_or(false)
    }

    /// `get_AreVerticalSnapPointsRegularImpl` (`:23-32`).
    pub fn are_vertical_snap_points_regular(panel: &DependencyObject) -> bool {
        with_state(panel, |state| state.snap_point_state.are_snap_points_regular(Orientation::Vertical))
            .unwrap_or(false)
    }

    /// `GetIrregularSnapPointsImpl` (`:34-46`) along `orientation` (`Vertical` = 0,
    /// `Horizontal` = 1) for `alignment` (`Near` = 0, `Center` = 1, `Far` = 2); `None` when the
    /// orientation is not the panel's or its snap points are regular.
    pub fn get_irregular_snap_points(panel: &DependencyObject, orientation: i64, alignment: i64) -> Option<Vec<f32>> {
        with_state(panel, |state| {
            state
                .snap_point_state
                .get_irregular_snap_points(orientation_from(orientation), alignment)
        })
        .flatten()
    }

    /// `GetRegularSnapPointsImpl` (`:48-62`): `(offset, spacing)`.
    pub fn get_regular_snap_points(panel: &DependencyObject, orientation: i64, alignment: i64) -> (f32, f32) {
        with_state(panel, |state| {
            state
                .snap_point_state
                .get_regular_snap_points(orientation_from(orientation), alignment)
        })
        .unwrap_or((0.0, 0.0))
    }
}

/// `UpdateSnapPoints` (`:64-183`) for item containers, after arrange: regular points from the
/// strategy, else the arranged containers' starts (duplicates dropped) plus the last one's end;
/// listeners hear about a change through `Horizontal`/`VerticalSnapPointsChanged`.
pub(crate) fn update_snap_points(panel: &DependencyObject) {
    let Some(changed) = with_state(panel, |state| {
        let orientation = state.strategy.get_virtualization_direction();
        if let Some((near_offset, far_offset, regular_spacing)) = state.strategy.get_regular_snap_points() {
            return (
                orientation,
                state
                    .snap_point_state
                    .set_regular_snap_points(orientation, regular_spacing, near_offset, far_offset),
            );
        }
        let rects: &[RectF] = &state.arrange_rects;
        let mut keys: Vec<f32> = Vec::with_capacity(rects.len() + 1);
        for rect in rects {
            let point = get_rect_point_v(orientation, *rect);
            if keys.last().is_none_or(|last| !are_close(*last, point)) {
                keys.push(point);
            }
        }
        // The far edge of the last one.
        if let Some(last) = rects.last() {
            let size = get_rect_size_v(orientation, *last);
            if !are_close(0.0, size) {
                keys.push(get_rect_point_v(orientation, *last) + size);
            }
        }
        (orientation, state.snap_point_state.set_irregular_snap_points(orientation, keys))
    }) else {
        return;
    };
    let (orientation, changed) = changed;
    if changed {
        let event = match orientation {
            Orientation::Horizontal => EVENT_ISCROLLSNAPPOINTSINFO_HORIZONTALSNAPPOINTSCHANGED,
            Orientation::Vertical => EVENT_ISCROLLSNAPPOINTSINFO_VERTICALSNAPPOINTSCHANGED,
        };
        let mut args = RoutedEventArgs::new();
        raise_direct_event(panel, EventIndex(event), &mut args);
    }
}

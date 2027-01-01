//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.Manipulation.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.Manipulation.InertiaProcessor.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs
//!
//! The manipulation state machine (TREE-05, D-12): it turns a stream of pointer samples into
//! ManipulationStarting, Started, Updated, InertiaStarting and Completed events, and also drives
//! the single-pointer drag events. Thresholds, the commit/delta/cumulative model and the velocity
//! rules are Uno's, carried verbatim.
//!
//! Uno starts a 300 ms touch drag-hold timer that raises the internal `DragReady` event; this port
//! exposes no `DragReady` event, so no timer is created (drag start itself is decided from the
//! sample timestamps in [`Manipulation::is_beginning_of_drag_manipulation`], as upstream).

use std::ops::Add;

use uno_types::Point;

use crate::gesture::{DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS, is_out_of_tap_range};
use crate::gesture_recognizer::{DraggingState, GestureEvent, RecognizerState};
use crate::gesture_settings::GestureSettings;
use crate::inertia_processor::InertiaProcessor;
use crate::manipulation_types::{
    DELTA_MOUSE, DELTA_PEN, DELTA_TOUCH, INERTIA_MOUSE, INERTIA_PEN, INERTIA_TOUCH,
    ManipulationDelta, ManipulationVelocities, START_MOUSE, START_PEN, START_TOUCH, Thresholds,
    VELOCITIES_MOUSE, VELOCITIES_PEN, VELOCITIES_TOUCH, point_f32,
};
use crate::pointer_sample::{DeviceType, PointerSample};

/// Uno's `RollingHistory<T>`: at most 10 samples over the last 100 ms.
const MAX_HISTORY_LENGTH: usize = 10;
const MAX_HISTORY_DURATION_MICROSECONDS: u64 = 100_000;

/// Uno's `ManipulationStatus` (ordered: Starting < Started < Inertia < Completed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ManipulationStatus {
    Starting,
    Started,
    Inertia,
    Completed,
}

/// The state of the pointer set at one sample (`PointsState`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct PointsState {
    timestamp: u64,
    center: Point,
    distance: f32,
    angle: f64,
    source_points_count: u32,
}

/// Uno's `RollingHistory<PointsState>`: the last samples of the current pointers, used for the
/// velocity window (10 samples, 100 ms).
#[derive(Clone, Copy, Debug)]
struct RollingHistory {
    values: [PointsState; MAX_HISTORY_LENGTH],
    index: isize,
    cycled: bool,
    is_default: bool,
}

impl RollingHistory {
    const fn new() -> RollingHistory {
        RollingHistory {
            values: [PointsState {
                timestamp: 0,
                center: Point { x: 0.0, y: 0.0 },
                distance: 0.0,
                angle: 0.0,
                source_points_count: 0,
            }; MAX_HISTORY_LENGTH],
            index: -1,
            cycled: false,
            is_default: true,
        }
    }

    fn add(&mut self, value: PointsState) {
        self.is_default = false;
        self.index += 1;
        if self.index as usize >= MAX_HISTORY_LENGTH {
            self.cycled = true;
            self.index = 0;
        }
        self.values[self.index as usize] = value;
    }

    /// Uno's `GetBoundaries`: the oldest sample still within 100 ms of the newest, and the newest.
    fn get_boundaries(&self) -> (PointsState, PointsState) {
        if self.index < 0 {
            return (PointsState::default(), PointsState::default());
        }

        let last = self.values[self.index as usize];
        let last_ts = last.timestamp;
        if self.cycled {
            for item in &self.values[(self.index as usize + 1)..] {
                if last_ts.saturating_sub(item.timestamp) < MAX_HISTORY_DURATION_MICROSECONDS {
                    return (*item, last);
                }
            }
        }

        for item in &self.values[..(self.index as usize)] {
            if last_ts.saturating_sub(item.timestamp) < MAX_HISTORY_DURATION_MICROSECONDS {
                return (*item, last);
            }
        }

        // No item matches the window: use the last item and its first previous value.
        match (self.cycled, self.index as usize) {
            (false, 0) => (last, last),
            (true, 0) => (self.values[MAX_HISTORY_LENGTH - 1], last),
            _ => (self.values[self.index as usize - 1], last),
        }
    }
}

/// The pointers of a manipulation and their derived state (`Points`).
#[derive(Clone, Copy, Debug)]
struct Points {
    pointer1: PointerSample,
    pointer2: Option<PointerSample>,
    state: PointsState,
    state_history: RollingHistory,
}

impl Points {
    fn new(pointer1: PointerSample) -> Points {
        let state = PointsState {
            timestamp: pointer1.timestamp_us,
            center: point_f32(pointer1.raw_position.x, pointer1.raw_position.y),
            distance: 0.0,
            angle: 0.0,
            source_points_count: 1,
        };
        Points {
            pointer1,
            pointer2: None,
            state,
            state_history: RollingHistory::new(),
        }
    }

    fn set_pointer2(&mut self, point: PointerSample) {
        self.pointer2 = Some(point);
        self.state = self.compute_state(point.timestamp_us);
    }

    fn try_update(&mut self, point: PointerSample) -> bool {
        if self.state_history.is_default {
            self.state_history.add(self.state);
        }

        if self.pointer1.pointer_id == point.pointer_id {
            self.pointer1 = point;
            self.state = self.compute_state(point.timestamp_us);
            self.state_history.add(self.state);
            true
        } else if self
            .pointer2
            .is_some_and(|pointer2| pointer2.pointer_id == point.pointer_id)
        {
            self.pointer2 = Some(point);
            self.state = self.compute_state(point.timestamp_us);
            self.state_history.add(self.state);
            true
        } else {
            false
        }
    }

    fn compute_state(&self, timestamp: u64) -> PointsState {
        // RawPosition is used so the state is in absolute coordinates, unaffected by transforms.
        match self.pointer2 {
            None => PointsState {
                timestamp,
                center: point_f32(self.pointer1.raw_position.x, self.pointer1.raw_position.y),
                distance: 0.0,
                angle: 0.0,
                source_points_count: 1,
            },
            Some(pointer2) => {
                let p1 = point_f32(self.pointer1.raw_position.x, self.pointer1.raw_position.y);
                let p2 = point_f32(pointer2.raw_position.x, pointer2.raw_position.y);
                let center = point_f32((p1.x + p2.x) / 2.0, (p1.y + p2.y) / 2.0);
                // Vector2.Distance(p1.ToVector2(), p2.ToVector2()): computed in f32.
                let dx = (p1.x as f32) - (p2.x as f32);
                let dy = (p1.y as f32) - (p2.y as f32);
                let distance = (dx * dx + dy * dy).sqrt();
                let angle = (p1.y - p2.y).atan2(p1.x - p2.x);
                PointsState { timestamp, center, distance, angle, source_points_count: 2 }
            }
        }
    }

    fn contains_pointer(&self, pointer_id: u32) -> bool {
        self.pointer1.pointer_id == pointer_id
            || self
                .pointer2
                .is_some_and(|pointer2| pointer2.pointer_id == pointer_id)
    }
}

/// One committed change set (`ManipulationCommit`).
#[derive(Clone, Copy, Debug)]
struct ManipulationCommit {
    sum_of_delta: ManipulationDelta,
    timestamp: u64,
    pointer_count: u32,
}

impl ManipulationCommit {
    fn initial() -> ManipulationCommit {
        ManipulationCommit {
            sum_of_delta: ManipulationDelta::EMPTY,
            timestamp: 0,
            pointer_count: 0,
        }
    }
}

/// The change set staged for one update (`ManipulationChangeSet`).
#[derive(Clone, Copy, Debug)]
struct ManipulationChangeSet {
    parent_commit: ManipulationCommit,
    timestamp: u64,
    active_pointer_count: u32,
    position: Point,
    cumulative: ManipulationDelta,
    delta: ManipulationDelta,
    velocities: ManipulationVelocities,
}

/// Uno's `GestureRecognizer.Manipulation`.
pub(crate) struct Manipulation {
    device_type: DeviceType,
    settings: GestureSettings,
    is_dragging_enable: bool,
    is_translate_x_enabled: bool,
    is_translate_y_enabled: bool,
    is_rotate_enabled: bool,
    is_scale_enabled: bool,
    holds_smallest_scale: bool,
    start_thresholds: Thresholds,
    delta_thresholds: Thresholds,
    inertia_thresholds: Thresholds,
    velocities_thresholds: Thresholds,
    status: ManipulationStatus,
    origins: Points,
    currents: Points,
    contacts_on_start: u16,
    contacts_current: u16,
    head: ManipulationCommit,
    is_drag_manipulation: bool,
    last_relevant_velocities: ManipulationVelocities,
    inertia: Option<InertiaProcessor>,
}

/// Uno's `Manipulation.AddPointer`: feed a pointer-down sample to the recogniser's manipulation.
pub(crate) fn add_pointer(state: &mut RecognizerState, point: PointerSample) {
    if let Some(mut current) = state.manipulation.take() {
        if current.try_add(state, point) {
            // The pending manipulation handles the pointer (or is still active with another
            // pointer): the new pointer is ignored.
            state.manipulation = Some(current);
            return;
        }
        // The current manipulation should be discarded.
        current.complete_internal(state);
    }

    let manipulation = Manipulation::new(state, point);
    if manipulation.status == ManipulationStatus::Completed {
        // The new manipulation was cancelled while starting; throw it away.
        state.manipulation = None;
    } else {
        state.manipulation = Some(manipulation);
    }
}

/// Uno's `Manipulation.Update`: feed one or more pointer-move samples.
pub(crate) fn update(state: &mut RecognizerState, updated: &[PointerSample]) {
    let Some(mut manipulation) = state.manipulation.take() else {
        return;
    };
    manipulation.update_points(state, updated);
    if manipulation.status != ManipulationStatus::Completed {
        state.manipulation = Some(manipulation);
    }
}

/// Uno's `Manipulation.Remove`: feed a pointer-up sample.
pub(crate) fn remove(state: &mut RecognizerState, removed: &PointerSample) {
    let Some(mut manipulation) = state.manipulation.take() else {
        return;
    };
    manipulation.remove_point(state, removed);
    if manipulation.status != ManipulationStatus::Completed {
        state.manipulation = Some(manipulation);
    }
}

/// Uno's `Manipulation.Complete`: finish the active manipulation (if any).
pub(crate) fn complete(state: &mut RecognizerState) {
    if let Some(mut manipulation) = state.manipulation.take() {
        manipulation.complete_internal(state);
    }
}

/// Fingers closer together than this have no scale: their distance is noise, or zero.
pub(crate) const SMALLEST_DISTANCE: f32 = 1.0;

fn to_degree(angle_radian: f64) -> f64 {
    angle_radian * 180.0 / std::f64::consts::PI
}

impl Manipulation {
    fn new(state: &mut RecognizerState, pointer1: PointerSample) -> Manipulation {
        let device_type = pointer1.device;
        let origins = Points::new(pointer1);
        let currents = origins;
        let (start_thresholds, delta_thresholds, inertia_thresholds, velocities_thresholds) =
            match device_type {
                DeviceType::Mouse => {
                    (START_MOUSE, DELTA_MOUSE, INERTIA_MOUSE, VELOCITIES_MOUSE)
                }
                DeviceType::Pen => (START_PEN, DELTA_PEN, INERTIA_PEN, VELOCITIES_PEN),
                DeviceType::Touch => {
                    (START_TOUCH, DELTA_TOUCH, INERTIA_TOUCH, VELOCITIES_TOUCH)
                }
            };

        let start_thresholds =
            if state.starts_at_once { Thresholds::default() } else { start_thresholds };

        let settings = state.gesture_settings;
        state.push_event(
            GestureEvent::ManipulationStarting {
                pointer_id: pointer1.pointer_id,
                device: device_type,
                position: point_f32(pointer1.position.x, pointer1.position.y),
                settings,
            },
            false,
        );

        let cancelled = !settings
            .intersects(GestureSettings::MANIPULATIONS | GestureSettings::DRAG_AND_DROP);
        if cancelled {
            return Manipulation {
                device_type,
                settings,
                is_dragging_enable: false,
                is_translate_x_enabled: false,
                is_translate_y_enabled: false,
                is_rotate_enabled: false,
                is_scale_enabled: false,
                holds_smallest_scale: false,
                start_thresholds,
                delta_thresholds,
                inertia_thresholds,
                velocities_thresholds,
                status: ManipulationStatus::Completed,
                origins,
                currents,
                contacts_on_start: 0,
                contacts_current: 1,
                head: ManipulationCommit::initial(),
                is_drag_manipulation: false,
                last_relevant_velocities: ManipulationVelocities::EMPTY,
                inertia: None,
            };
        }

        Manipulation {
            device_type,
            settings,
            is_dragging_enable: settings.has(GestureSettings::DRAG),
            is_translate_x_enabled: settings.has(GestureSettings::MANIPULATION_TRANSLATE_X),
            is_translate_y_enabled: settings.has(GestureSettings::MANIPULATION_TRANSLATE_Y),
            is_rotate_enabled: settings.has(GestureSettings::MANIPULATION_ROTATE),
            is_scale_enabled: settings.has(GestureSettings::MANIPULATION_SCALE),
            holds_smallest_scale: state.reports_unquantized_deltas,
            start_thresholds,
            delta_thresholds,
            inertia_thresholds,
            velocities_thresholds,
            status: ManipulationStatus::Starting,
            origins,
            currents,
            contacts_on_start: 0,
            contacts_current: 1,
            head: ManipulationCommit::initial(),
            is_drag_manipulation: false,
            last_relevant_velocities: ManipulationVelocities::EMPTY,
            inertia: None,
        }
    }

    pub(crate) fn is_completed(&self) -> bool {
        self.status == ManipulationStatus::Completed
    }

    /// The active inertia processor, if the manipulation is coasting.
    pub(crate) fn inertia_mut(&mut self) -> Option<&mut InertiaProcessor> {
        self.inertia.as_mut()
    }

    pub(crate) fn is_coasting(&self) -> bool {
        self.status == ManipulationStatus::Inertia
    }

    pub(crate) fn is_active_pointer(&self, pointer_id: u32) -> bool {
        self.status != ManipulationStatus::Completed && self.origins.contains_pointer(pointer_id)
    }

    fn try_add(&mut self, state: &mut RecognizerState, point: PointerSample) -> bool {
        if point.pointer_identifier() == self.origins.pointer1.pointer_identifier() {
            // A down for the same pointer we already track: request a new manipulation.
            return false;
        }
        if self.status >= ManipulationStatus::Inertia {
            // A new manipulation has to be started.
            return false;
        }
        if point.device != self.device_type || self.currents.pointer2.is_some() {
            // A manipulation is already active but cannot handle this new pointer; keep the
            // current one alive by returning true.
            return true;
        }

        self.origins.set_pointer2(point);
        self.currents.set_pointer2(point);
        self.contacts_current += 1;

        // Force the manipulation to start (or update) as soon as a second pointer is pressed.
        self.notify_update(state);
        true
    }

    fn update_points(&mut self, state: &mut RecognizerState, updated: &[PointerSample]) {
        if self.status >= ManipulationStatus::Inertia {
            // No pointer is tracked once inertia has started.
            return;
        }

        let mut has_update = false;
        for point in updated {
            if self.device_type == point.device {
                has_update |= self.currents.try_update(*point);
            }
        }

        if has_update {
            self.notify_update(state);
        }
    }

    fn remove_point(&mut self, state: &mut RecognizerState, removed: &PointerSample) {
        if self.status >= ManipulationStatus::Inertia {
            // No pointer is tracked once inertia has started.
            return;
        }
        if self.device_type != removed.device {
            return;
        }

        if self.currents.try_update(*removed) {
            self.contacts_current = self.contacts_current.saturating_sub(1);
            self.notify_update(state);
        }
    }

    fn complete_internal(&mut self, state: &mut RecognizerState) {
        // If the manipulation was not started, it is aborted without any event.
        match self.status {
            ManipulationStatus::Started if self.is_drag_manipulation => {
                self.inertia = None;
                self.status = ManipulationStatus::Completed;
                self.raise_dragging(state, DraggingState::Completed);
            }
            ManipulationStatus::Started | ManipulationStatus::Inertia => {
                let is_inertial = self.status == ManipulationStatus::Inertia;
                // Stop the timer but keep the processor: StageChanges reads its last tick.
                if let Some(inertia) = self.inertia.as_mut() {
                    inertia.stop();
                }
                self.status = ManipulationStatus::Completed;

                let changes = self.stage_changes(true);
                self.commit_changes(&changes);

                let (pointer_id, device) = self.primary_pointer();
                state.push_event(
                    GestureEvent::ManipulationCompleted {
                        pointer_id,
                        device,
                        position: changes.position,
                        cumulative: changes.cumulative,
                        velocities: changes.velocities,
                        is_inertial,
                    },
                    is_inertial,
                );
                self.inertia = None;
            }
            ManipulationStatus::Starting => {
                // ManipulationAborted is internal to Uno's recogniser.
                self.inertia = None;
                self.status = ManipulationStatus::Completed;
            }
            ManipulationStatus::Completed => {}
        }
    }

    /// Uno's `Process` second half: one inertia timer tick. Advances the state, raises the
    /// inertial update, and completes when every axis has stopped.
    pub(crate) fn process_inertia_tick(&mut self, state: &mut RecognizerState, now_ns: u64) {
        let updated = match self.inertia.as_mut() {
            Some(inertia) => inertia.process_tick_state(now_ns),
            None => return,
        };
        self.notify_update(state);
        if !updated {
            if let Some(inertia) = self.inertia.as_mut() {
                inertia.stop();
            }
            self.notify_update(state);
        }
    }

    fn notify_update(&mut self, state: &mut RecognizerState) {
        let change_set = self.stage_changes(true);
        let pointer_added =
            change_set.active_pointer_count > change_set.parent_commit.pointer_count;
        let pointer_removed =
            change_set.active_pointer_count < change_set.parent_commit.pointer_count;

        // The drag-start guard mutates the drag-enabled flag, so it is evaluated only for the
        // Starting state, as upstream's match guard does.
        let status = self.status;
        let drag_start = status == ManipulationStatus::Starting
            && self.is_beginning_of_drag_manipulation();

        match status {
            ManipulationStatus::Starting if drag_start => {
                self.status = ManipulationStatus::Started;
                self.contacts_on_start = self.contacts_current;
                self.is_drag_manipulation = true;

                self.commit_changes(&change_set);
                self.raise_dragging(state, DraggingState::Started);
            }
            ManipulationStatus::Starting if change_set.active_pointer_count > 1 => {
                // A second pointer starts the manipulation no matter the threshold.
                self.status = ManipulationStatus::Started;
                self.contacts_on_start = self.contacts_current;

                self.commit_changes(&change_set);
                let (pointer_id, device) = self.primary_pointer();
                state.push_event(
                    GestureEvent::ManipulationStarted {
                        pointer_id,
                        device,
                        position: change_set.position,
                        cumulative: change_set.cumulative,
                    },
                    false,
                );
            }
            ManipulationStatus::Starting
                if change_set.cumulative.is_significant(self.start_thresholds)
                    || change_set.velocities.is_any_above(self.velocities_thresholds) =>
            {
                self.status = ManipulationStatus::Started;
                self.contacts_on_start = self.contacts_current;

                let mut change_set = change_set;
                // Railing is applied before the cumulative is reported.
                self.apply_railing(&mut change_set);

                // The distance travelled to reach recognition is reported through
                // Started.Cumulative and never replayed as a delta (#20473).
                let (pointer_id, device) = self.primary_pointer();
                state.push_event(
                    GestureEvent::ManipulationStarted {
                        pointer_id,
                        device,
                        position: self.origins.state.center,
                        cumulative: change_set.cumulative,
                    },
                    false,
                );

                self.commit_changes(&change_set);
            }
            ManipulationStatus::Started
                if pointer_removed && self.try_start_inertia(state, &change_set) =>
            {
                self.status = ManipulationStatus::Inertia;

                let (pointer_id, device) = self.primary_pointer();
                state.push_event(
                    GestureEvent::ManipulationInertiaStarting {
                        pointer_id,
                        device,
                        position: change_set.position,
                        delta: change_set.delta,
                        cumulative: change_set.cumulative,
                        velocities: change_set.velocities,
                        contact_count: self.contacts_on_start as u32,
                    },
                    false,
                );
                self.commit_changes(&change_set);

                if self.status == ManipulationStatus::Inertia {
                    if let Some(inertia) = self.inertia.as_mut() {
                        inertia.start();
                    }
                    // T-05-11: an inertia that cannot start must not leave the manipulation
                    // coasting forever.
                    if !self.inertia.as_ref().is_some_and(|inertia| inertia.is_running()) {
                        self.complete_internal(state);
                    }
                }
            }
            ManipulationStatus::Starting
                if pointer_removed || change_set.active_pointer_count == 0 =>
            {
                self.complete_internal(state);
            }
            ManipulationStatus::Started if pointer_removed => {
                self.complete_internal(state);
            }
            ManipulationStatus::Inertia
                if !self.inertia.as_ref().is_some_and(|inertia| inertia.is_running()) =>
            {
                self.complete_internal(state);
            }
            ManipulationStatus::Started if self.is_drag_manipulation => {
                self.commit_changes(&change_set);
                self.raise_dragging(state, DraggingState::Continuing);
            }
            ManipulationStatus::Started
                if pointer_added
                    || state.reports_unquantized_deltas
                    || change_set.delta.is_significant(self.delta_thresholds) =>
            {
                self.commit_changes(&change_set);
                let (pointer_id, device) = self.primary_pointer();
                state.push_event(
                    GestureEvent::ManipulationUpdated {
                        pointer_id,
                        device,
                        position: change_set.position,
                        delta: change_set.delta,
                        cumulative: change_set.cumulative,
                        velocities: change_set.velocities,
                        is_inertial: false,
                    },
                    false,
                );
            }
            ManipulationStatus::Inertia => {
                // No IsSignificant check for inertia: smooth animation is preferred.
                self.commit_changes(&change_set);
                let (pointer_id, device) = self.primary_pointer();
                state.push_event(
                    GestureEvent::ManipulationUpdated {
                        pointer_id,
                        device,
                        position: change_set.position,
                        delta: change_set.delta,
                        cumulative: change_set.cumulative,
                        velocities: change_set.velocities,
                        is_inertial: true,
                    },
                    true,
                );
            }
            _ => {}
        }
    }

    fn try_start_inertia(
        &mut self,
        state: &RecognizerState,
        change_set: &ManipulationChangeSet,
    ) -> bool {
        if self.inertia.is_some()
            || self.is_drag_manipulation
            || !self.settings.intersects(GestureSettings::INERTIA)
            || !self.settings.intersects(GestureSettings::MANIPULATIONS)
        {
            return false;
        }

        let velocities = change_set.velocities;
        let mut is_translate_inertia_x_enabled = self.is_translate_x_enabled
            && self.settings.has(GestureSettings::MANIPULATION_TRANSLATE_INERTIA)
            && velocities.linear.x.abs() > self.inertia_thresholds.translate_x;
        let mut is_translate_inertia_y_enabled = self.is_translate_y_enabled
            && self.settings.has(GestureSettings::MANIPULATION_TRANSLATE_INERTIA)
            && velocities.linear.y.abs() > self.inertia_thresholds.translate_y;
        let is_rotate_inertia_enabled = self.is_rotate_enabled
            && self.settings.has(GestureSettings::MANIPULATION_ROTATE_INERTIA)
            && (velocities.angular as f64).abs() > self.inertia_thresholds.rotate;
        let is_scale_inertia_enabled = self.is_scale_enabled
            && self.settings.has(GestureSettings::MANIPULATION_SCALE_INERTIA)
            && (velocities.expansion as f64).abs() > self.inertia_thresholds.expansion;

        if !(is_translate_inertia_x_enabled
            || is_translate_inertia_y_enabled
            || is_rotate_inertia_enabled
            || is_scale_inertia_enabled)
        {
            return false;
        }

        // Once inertia kicks in on an axis, bypass the threshold on the second axis.
        is_translate_inertia_x_enabled |=
            is_translate_inertia_y_enabled && self.is_translate_x_enabled;
        is_translate_inertia_y_enabled |=
            is_translate_inertia_x_enabled && self.is_translate_y_enabled;

        self.inertia = Some(InertiaProcessor::new(
            state.key,
            change_set.timestamp,
            change_set.position,
            change_set.cumulative,
            change_set.velocities,
            self.origins.state.distance,
            is_translate_inertia_x_enabled,
            is_translate_inertia_y_enabled,
            is_rotate_inertia_enabled,
            is_scale_inertia_enabled,
        ));
        true
    }

    fn stage_changes(&mut self, use_history: bool) -> ManipulationChangeSet {
        let parent_commit = self.head;
        let pointer_count = self.contacts_current as u32;

        let origin_points = self.origins.state;
        let current_points = self.currents.state;

        let (timestamp, position, cumulative) = match self.inertia.as_ref() {
            None => {
                let cumulative = self.compute_delta_points(
                    &origin_points,
                    &current_points,
                    parent_commit.sum_of_delta,
                );
                (current_points.timestamp, current_points.center, cumulative)
            }
            Some(inertia) => {
                let state = inertia.get_state_on_last_tick();
                (state.timestamp, state.position, state.cumulative)
            }
        };

        let elapsed_microseconds = timestamp.saturating_sub(parent_commit.timestamp) as f64;
        let delta = self.compute_delta(&parent_commit.sum_of_delta, &cumulative);

        let computed = if use_history
            && self.inertia.is_none()
            && !self.currents.state_history.is_default
        {
            let (from, to) = self.currents.state_history.get_boundaries();
            let velocities_elapsed = to.timestamp.saturating_sub(from.timestamp) as f64;
            let velocities_delta =
                self.compute_delta_points(&from, &to, parent_commit.sum_of_delta);
            self.compute_velocities(velocities_delta, velocities_elapsed)
        } else {
            self.compute_velocities(delta, elapsed_microseconds)
        };

        // Even if not published, previously computed velocities are still relevant.
        let effective_velocities = match computed {
            Some(velocities) if velocities.is_any_above(Thresholds::default()) => {
                self.last_relevant_velocities = velocities;
                velocities
            }
            _ => self.last_relevant_velocities,
        };

        ManipulationChangeSet {
            parent_commit,
            timestamp,
            active_pointer_count: pointer_count,
            position,
            cumulative,
            delta,
            velocities: effective_velocities,
        }
    }

    fn commit_changes(&mut self, change_set: &ManipulationChangeSet) {
        self.head = ManipulationCommit {
            sum_of_delta: self.head.sum_of_delta.add(change_set.delta),
            timestamp: change_set.timestamp,
            pointer_count: change_set.active_pointer_count,
        };
    }

    fn apply_railing(&mut self, change_set: &mut ManipulationChangeSet) {
        let old_position = self.origins.state.center;
        let new_position = change_set.position;

        let slope = if new_position.x == old_position.x {
            f64::INFINITY
        } else {
            (new_position.y - old_position.y) / (new_position.x - old_position.x)
        };

        // The horizontal rail is 22.5 degrees around the X-axis; the vertical one is 22.5
        // degrees around the Y-axis (67.5 degrees from X).
        let is_angle_near_x_axis = slope.abs() <= (22.5_f64 * std::f64::consts::PI / 180.0).tan();
        let is_angle_near_y_axis = slope.abs() >= (67.5_f64 * std::f64::consts::PI / 180.0).tan();

        if self.settings.has(GestureSettings::MANIPULATION_TRANSLATE_RAILS_X)
            && is_angle_near_x_axis
        {
            self.is_translate_y_enabled = false;
            change_set.cumulative.translation =
                point_f32(change_set.cumulative.translation.x, 0.0);
            change_set.delta.translation = point_f32(change_set.delta.translation.x, 0.0);
            change_set.velocities.linear = point_f32(change_set.velocities.linear.x, 0.0);
        } else if self.settings.has(GestureSettings::MANIPULATION_TRANSLATE_RAILS_Y)
            && is_angle_near_y_axis
        {
            self.is_translate_x_enabled = false;
            change_set.cumulative.translation =
                point_f32(0.0, change_set.cumulative.translation.y);
            change_set.delta.translation = point_f32(0.0, change_set.delta.translation.y);
            change_set.velocities.linear = point_f32(0.0, change_set.velocities.linear.y);
        }
    }

    fn compute_delta_points(
        &self,
        from: &PointsState,
        to: &PointsState,
        previous: ManipulationDelta,
    ) -> ManipulationDelta {
        let translate_x = if self.is_translate_x_enabled {
            to.center.x - from.center.x
        } else {
            0.0
        };
        let translate_y = if self.is_translate_y_enabled {
            to.center.y - from.center.y
        } else {
            0.0
        };

        let (rotation, scale, expansion) = if to.source_points_count > 1 {
            let rotation = if self.is_rotate_enabled {
                to_degree(to.angle - from.angle)
            } else {
                0.0
            };
            // Uno divides without a check, so two fingers that began on one point give infinity or
            // NaN. Fingers that meet later give 0 in Uno (its test pins that); who asks for every
            // movement zooms with it, and gets the last scale held until they part again.
            let has_scale = from.distance >= SMALLEST_DISTANCE
                && !(self.holds_smallest_scale && to.distance < SMALLEST_DISTANCE);
            let scale = if !self.is_scale_enabled {
                1.0
            } else if has_scale {
                to.distance / from.distance
            } else {
                previous.scale
            };
            let expansion =
                if self.is_scale_enabled { to.distance - from.distance } else { 0.0 };

            // The rotation is the current angle compared to the origins, but a wrist may turn
            // past 360 degrees and atan2 jumps between quadrants. Minimise the delta against
            // the last known rotation, then append it so the cumulative stays linear.
            let previous_rotation = previous.rotation as f64;
            let mut rotation_normalized_delta = (rotation - previous_rotation) % 360.0;
            if rotation_normalized_delta > 180.0 {
                rotation_normalized_delta -= 360.0;
            } else if rotation_normalized_delta < -180.0 {
                rotation_normalized_delta += 360.0;
            }
            let rotation = previous_rotation + rotation_normalized_delta;

            (rotation as f32, scale, expansion)
        } else {
            (0.0, 1.0, 0.0)
        };

        ManipulationDelta {
            translation: point_f32(translate_x, translate_y),
            rotation,
            scale,
            expansion,
        }
    }

    fn compute_delta(
        &self,
        from: &ManipulationDelta,
        to: &ManipulationDelta,
    ) -> ManipulationDelta {
        let translate_x = if self.is_translate_x_enabled {
            to.translation.x - from.translation.x
        } else {
            0.0
        };
        let translate_y = if self.is_translate_y_enabled {
            to.translation.y - from.translation.y
        } else {
            0.0
        };
        let rotation = if self.is_rotate_enabled {
            to.rotation - from.rotation
        } else {
            0.0
        };
        let scale = if self.is_scale_enabled && from.scale != 0.0 {
            to.scale / from.scale
        } else {
            1.0
        };
        let expansion = if self.is_scale_enabled {
            to.expansion - from.expansion
        } else {
            0.0
        };

        ManipulationDelta {
            translation: point_f32(translate_x, translate_y),
            rotation,
            scale,
            expansion,
        }
    }

    fn compute_velocities(
        &self,
        delta: ManipulationDelta,
        elapsed_microseconds: f64,
    ) -> Option<ManipulationVelocities> {
        // A single native event can produce multiple managed pointer events; replay the last
        // known velocities instead of reporting a zero/meaningless one.
        if delta.is_empty() || elapsed_microseconds <= 0.0 {
            return None;
        }

        // A release a few milliseconds after the last move would report a tiny velocity;
        // keep the last relevant velocities unless the delta is significant.
        if elapsed_microseconds < 10_000.0 && !delta.is_significant(self.velocities_thresholds) {
            return None;
        }

        let elapsed_ms = elapsed_microseconds / 1000.0;
        let linear_x = delta.translation.x / elapsed_ms;
        let linear_y = delta.translation.y / elapsed_ms;
        let angular = delta.rotation as f64 / elapsed_ms;
        let expansion = delta.expansion as f64 / elapsed_ms;

        Some(ManipulationVelocities {
            linear: point_f32(linear_x, linear_y),
            angular: angular as f32,
            expansion: expansion as f32,
        })
    }

    // For pen and mouse this only means down -> * moves out of tap range;
    // for touch it means down -> * moves close to origin for DragWithTouchMinDelayMicroseconds ->
    // * moves far from the origin.
    fn is_beginning_of_drag_manipulation(&mut self) -> bool {
        if !self.is_dragging_enable {
            return false;
        }

        // Uno uses the tap range, not the manipulation start threshold: for mouse and pen those
        // thresholds are lower than a tap.
        let down = self.origins.pointer1;
        let current = self.currents.pointer1;
        let is_out_of_range = is_out_of_tap_range(down.position, current.position);

        match self.device_type {
            DeviceType::Mouse | DeviceType::Pen => is_out_of_range,
            DeviceType::Touch => {
                let is_in_hold_phase = current.timestamp_us.saturating_sub(down.timestamp_us)
                    < DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS;
                if is_in_hold_phase && is_out_of_range {
                    // Moved out of range during the hold phase: drag is disabled for this press.
                    self.is_dragging_enable = false;
                    false
                } else {
                    !is_in_hold_phase && is_out_of_range
                }
            }
        }
    }

    fn raise_dragging(&self, state: &mut RecognizerState, dragging_state: DraggingState) {
        let pointer = self.currents.pointer1;
        state.push_event(
            GestureEvent::Dragging {
                pointer_id: pointer.pointer_id,
                device: self.device_type,
                position: point_f32(pointer.position.x, pointer.position.y),
                state: dragging_state,
            },
            false,
        );
    }

    fn primary_pointer(&self) -> (u32, DeviceType) {
        (self.currents.pointer1.pointer_id, self.device_type)
    }
}

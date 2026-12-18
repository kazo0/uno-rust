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
use crate::manipulation_types::{
    DELTA_MOUSE, DELTA_PEN, DELTA_TOUCH, ManipulationDelta, ManipulationVelocities, START_MOUSE,
    START_PEN, START_TOUCH, Thresholds, VELOCITIES_MOUSE, VELOCITIES_PEN, VELOCITIES_TOUCH,
    point_f32,
};
use crate::pointer_sample::{DeviceType, PointerSample};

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

/// The pointers of a manipulation and their derived state (`Points`).
#[derive(Clone, Copy, Debug)]
struct Points {
    pointer1: PointerSample,
    state: PointsState,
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
        Points { pointer1, state }
    }

    fn try_update(&mut self, point: PointerSample) -> bool {
        if self.pointer1.pointer_id == point.pointer_id {
            self.pointer1 = point;
            self.state = self.compute_state(point.timestamp_us);
            true
        } else {
            false
        }
    }

    fn compute_state(&self, timestamp: u64) -> PointsState {
        PointsState {
            timestamp,
            center: point_f32(self.pointer1.raw_position.x, self.pointer1.raw_position.y),
            distance: 0.0,
            angle: 0.0,
            source_points_count: 1,
        }
    }

    fn contains_pointer(&self, pointer_id: u32) -> bool {
        self.pointer1.pointer_id == pointer_id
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
    is_dragging_enable: bool,
    is_translate_x_enabled: bool,
    is_translate_y_enabled: bool,
    is_rotate_enabled: bool,
    is_scale_enabled: bool,
    start_thresholds: Thresholds,
    delta_thresholds: Thresholds,
    velocities_thresholds: Thresholds,
    status: ManipulationStatus,
    origins: Points,
    currents: Points,
    contacts_on_start: u16,
    contacts_current: u16,
    head: ManipulationCommit,
    is_drag_manipulation: bool,
    last_relevant_velocities: ManipulationVelocities,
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

impl Manipulation {
    fn new(state: &mut RecognizerState, pointer1: PointerSample) -> Manipulation {
        let device_type = pointer1.device;
        let origins = Points::new(pointer1);
        let currents = origins;
        let (start_thresholds, delta_thresholds, velocities_thresholds) = match device_type {
            DeviceType::Mouse => (START_MOUSE, DELTA_MOUSE, VELOCITIES_MOUSE),
            DeviceType::Pen => (START_PEN, DELTA_PEN, VELOCITIES_PEN),
            DeviceType::Touch => (START_TOUCH, DELTA_TOUCH, VELOCITIES_TOUCH),
        };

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
                is_dragging_enable: false,
                is_translate_x_enabled: false,
                is_translate_y_enabled: false,
                is_rotate_enabled: false,
                is_scale_enabled: false,
                start_thresholds,
                delta_thresholds,
                velocities_thresholds,
                status: ManipulationStatus::Completed,
                origins,
                currents,
                contacts_on_start: 0,
                contacts_current: 1,
                head: ManipulationCommit::initial(),
                is_drag_manipulation: false,
                last_relevant_velocities: ManipulationVelocities::EMPTY,
            };
        }

        Manipulation {
            device_type,
            is_dragging_enable: settings.has(GestureSettings::DRAG),
            is_translate_x_enabled: settings.has(GestureSettings::MANIPULATION_TRANSLATE_X),
            is_translate_y_enabled: settings.has(GestureSettings::MANIPULATION_TRANSLATE_Y),
            is_rotate_enabled: settings.has(GestureSettings::MANIPULATION_ROTATE),
            is_scale_enabled: settings.has(GestureSettings::MANIPULATION_SCALE),
            start_thresholds,
            delta_thresholds,
            velocities_thresholds,
            status: ManipulationStatus::Starting,
            origins,
            currents,
            contacts_on_start: 0,
            contacts_current: 1,
            head: ManipulationCommit::initial(),
            is_drag_manipulation: false,
            last_relevant_velocities: ManipulationVelocities::EMPTY,
        }
    }

    pub(crate) fn is_coasting(&self) -> bool {
        self.status == ManipulationStatus::Inertia
    }

    pub(crate) fn is_active_pointer(&self, pointer_id: u32) -> bool {
        self.status != ManipulationStatus::Completed && self.origins.contains_pointer(pointer_id)
    }

    fn try_add(&mut self, _state: &mut RecognizerState, point: PointerSample) -> bool {
        if point.pointer_identifier() == self.origins.pointer1.pointer_identifier() {
            // A down for the same pointer we already track: request a new manipulation.
            return false;
        }
        if self.status >= ManipulationStatus::Inertia {
            // A new manipulation has to be started.
            return false;
        }
        // Single-pointer engine: a second pointer is ignored, but the current manipulation
        // stays alive.
        true
    }

    fn update_points(&mut self, state: &mut RecognizerState, updated: &[PointerSample]) {
        if self.status >= ManipulationStatus::Inertia {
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
                self.status = ManipulationStatus::Completed;
                self.raise_dragging(state, DraggingState::Completed);
            }
            ManipulationStatus::Started | ManipulationStatus::Inertia => {
                let is_inertial = self.status == ManipulationStatus::Inertia;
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
                    false,
                );
            }
            ManipulationStatus::Starting => {
                // ManipulationAborted is internal to Uno's recogniser.
                self.status = ManipulationStatus::Completed;
            }
            ManipulationStatus::Completed => {}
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
            ManipulationStatus::Starting
                if change_set.cumulative.is_significant(self.start_thresholds)
                    || change_set.velocities.is_any_above(self.velocities_thresholds) =>
            {
                self.status = ManipulationStatus::Started;
                self.contacts_on_start = self.contacts_current;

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
            ManipulationStatus::Starting
                if pointer_removed || change_set.active_pointer_count == 0 =>
            {
                self.complete_internal(state);
            }
            ManipulationStatus::Started if pointer_removed => {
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
            _ => {}
        }
    }

    fn stage_changes(&mut self, _use_history: bool) -> ManipulationChangeSet {
        let parent_commit = self.head;
        let pointer_count = self.contacts_current as u32;

        let origin_points = self.origins.state;
        let current_points = self.currents.state;

        let timestamp = current_points.timestamp;
        let position = current_points.center;
        let cumulative =
            self.compute_delta_points(&origin_points, &current_points, parent_commit.sum_of_delta);

        let elapsed_microseconds = timestamp.saturating_sub(parent_commit.timestamp) as f64;
        let delta = self.compute_delta(&parent_commit.sum_of_delta, &cumulative);

        let computed = self.compute_velocities(delta, elapsed_microseconds);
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

        let _ = previous;
        // Single-pointer engine: rotation, scale and expansion need two pointers.
        ManipulationDelta {
            translation: point_f32(translate_x, translate_y),
            rotation: 0.0,
            scale: 1.0,
            expansion: 0.0,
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
        let scale = if self.is_scale_enabled {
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

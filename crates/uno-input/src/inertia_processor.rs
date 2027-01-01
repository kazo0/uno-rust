//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.Manipulation.InertiaProcessor.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs
//!
//! Uno's inertia processor (TREE-05, D-12): after a fast release the manipulation coasts on a
//! 30 Hz `DispatcherTimer` on the pump clock (never a wall clock or a thread, D-18/ABI-05),
//! decelerating each axis with Uno's defaults or a caller-supplied deceleration / desired end.
//!
//! All time comes from the pump: the timer's first tick starts `DEFAULT_FRAME_PER_SECONDS` after
//! the pump time at which inertia started, and each tick's elapsed time is the pump time since
//! then. A non-finite or non-positive deceleration is rejected (T-05-11) and every run reaches
//! Completed.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};

use uno_dispatch::{DispatcherQueue, DispatcherTimer, EventToken};
use uno_types::Point;

use crate::gesture_recognizer::recognizer_state;
use crate::manipulation::SMALLEST_DISTANCE;
use crate::manipulation_types::{ManipulationDelta, ManipulationVelocities, point_f32};

/// Uno's `DispatcherInertiaProcessorTimer.DefaultFramePerSeconds`.
pub const DEFAULT_FRAME_PER_SECONDS: f64 = 30.0;

/// Uno's `InertiaProcessor.DefaultDesiredDisplacementDeceleration`.
pub const DEFAULT_DESIRED_DISPLACEMENT_DECELERATION: f64 = 0.001;
/// Uno's `InertiaProcessor.DefaultDesiredRotationDeceleration`.
pub const DEFAULT_DESIRED_ROTATION_DECELERATION: f64 = 0.0001;
/// Uno's `InertiaProcessor.DefaultDesiredExpansionDeceleration`.
pub const DEFAULT_DESIRED_EXPANSION_DECELERATION: f64 = 0.001;

/// Uno's `InertiaProcessor._defaultDurationMs`.
const DEFAULT_DURATION_MS: f64 = 1000.0;

/// Why an inertia parameter was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InertiaError {
    /// There is no active inertia run to configure.
    NoActiveInertia,
    /// The value is not finite.
    InvalidParameter,
    /// The deceleration is not finite or not positive, so the run could never complete (T-05-11).
    InvalidDeceleration,
}

impl fmt::Display for InertiaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InertiaError::NoActiveInertia => write!(f, "no active inertia run"),
            InertiaError::InvalidParameter => write!(f, "inertia parameter must be finite"),
            InertiaError::InvalidDeceleration => {
                write!(f, "inertia deceleration must be finite and positive")
            }
        }
    }
}

impl std::error::Error for InertiaError {}

/// The state of the manipulation at the last inertia tick (`ManipulationState`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct InertiaState {
    pub timestamp: u64,
    pub position: Point,
    pub cumulative: ManipulationDelta,
}

#[derive(Clone, Copy)]
enum DeltaProperty {
    TranslationX,
    TranslationY,
    Rotation,
    Expansion,
}

fn get_property(property: DeltaProperty, delta: &ManipulationDelta) -> f64 {
    match property {
        DeltaProperty::TranslationX => delta.translation.x,
        DeltaProperty::TranslationY => delta.translation.y,
        DeltaProperty::Rotation => delta.rotation as f64,
        DeltaProperty::Expansion => delta.expansion as f64,
    }
}

fn set_property(property: DeltaProperty, delta: &mut ManipulationDelta, value: f64) {
    match property {
        DeltaProperty::TranslationX => {
            delta.translation = point_f32(value, delta.translation.y);
        }
        DeltaProperty::TranslationY => {
            delta.translation = point_f32(delta.translation.x, value);
        }
        DeltaProperty::Rotation => delta.rotation = value as f32,
        DeltaProperty::Expansion => delta.expansion = value as f32,
    }
}

static NEXT_INERTIA_KEY: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    /// Inertia timer key -> the recognizer that owns the inertia run.
    static INERTIA_OWNERS: RefCell<HashMap<usize, usize>> = RefCell::new(HashMap::new());
}

/// Uno's `DispatcherInertiaProcessorTimer` tick: advance the owning manipulation's inertia.
extern "C" fn on_inertia_tick(ctx: *mut c_void) {
    let inertia_key = ctx as usize;
    let Some(recognizer_key) =
        INERTIA_OWNERS.with(|m| m.borrow().get(&inertia_key).copied())
    else {
        return;
    };
    let Some(inner) = recognizer_state(recognizer_key) else {
        return;
    };
    let now_ns = DispatcherQueue::get_for_current_thread()
        .and_then(|q| q.now_ns())
        .unwrap_or(0);

    let notify = {
        let mut state = inner.borrow_mut();
        let mut manipulation = state.manipulation.take();
        if let Some(manipulation) = manipulation.as_mut() {
            manipulation.process_inertia_tick(&mut state, now_ns);
        }
        let still_active = manipulation.as_ref().is_some_and(|m| !m.is_completed());
        if still_active {
            state.manipulation = manipulation;
        }
        state.take_notify()
    };

    if let Some((notify_fn, ctx)) = notify {
        notify_fn(ctx as *mut c_void);
    }
}

/// Uno's `GestureRecognizer.Manipulation.InertiaProcessor`.
pub struct InertiaProcessor {
    recognizer_key: usize,
    t0: u64,
    start_ns: u64,
    position0: Point,
    cumulative0: ManipulationDelta,
    velocities0: ManipulationVelocities,
    origins_distance: f32,
    state_on_last_tick: InertiaState,
    timer: Option<DispatcherTimer>,
    token: Option<EventToken>,
    key: usize,
    is_running: bool,
    is_translate_inertia_x_enabled: bool,
    is_translate_inertia_y_enabled: bool,
    is_rotate_inertia_enabled: bool,
    is_scale_inertia_enabled: bool,
    desired_displacement: f64,
    desired_displacement_deceleration: f64,
    desired_rotation: f64,
    desired_rotation_deceleration: f64,
    desired_expansion: f64,
    desired_expansion_deceleration: f64,
}

impl InertiaProcessor {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        recognizer_key: usize,
        timestamp: u64,
        position: Point,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
        origins_distance: f32,
        is_translate_inertia_x_enabled: bool,
        is_translate_inertia_y_enabled: bool,
        is_rotate_inertia_enabled: bool,
        is_scale_inertia_enabled: bool,
    ) -> InertiaProcessor {
        InertiaProcessor {
            recognizer_key,
            t0: timestamp,
            start_ns: 0,
            position0: position,
            cumulative0: cumulative,
            velocities0: velocities,
            origins_distance,
            state_on_last_tick: InertiaState { timestamp, position, cumulative },
            timer: None,
            token: None,
            key: 0,
            is_running: false,
            is_translate_inertia_x_enabled,
            is_translate_inertia_y_enabled,
            is_rotate_inertia_enabled,
            is_scale_inertia_enabled,
            desired_displacement: f64::NAN,
            desired_displacement_deceleration: f64::NAN,
            desired_rotation: f64::NAN,
            desired_rotation_deceleration: f64::NAN,
            desired_expansion: f64::NAN,
            desired_expansion_deceleration: f64::NAN,
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        self.is_running
    }

    pub(crate) fn get_state_on_last_tick(&self) -> InertiaState {
        self.state_on_last_tick
    }

    /// Uno's `Start`: configure the decelerations and start the 30 Hz pump timer.
    pub(crate) fn start(&mut self) {
        if self.timer.is_some() {
            return;
        }
        self.complete_configuration();

        let timer = DispatcherTimer::new();
        let interval_ticks =
            (1000.0 / DEFAULT_FRAME_PER_SECONDS * 10_000.0).round() as i64;
        if timer.set_interval(interval_ticks).is_err() {
            self.is_running = false;
            return;
        }
        let key = NEXT_INERTIA_KEY.fetch_add(1, Ordering::Relaxed);
        let token = timer.add_tick(on_inertia_tick, key as *mut c_void);
        INERTIA_OWNERS.with(|m| m.borrow_mut().insert(key, self.recognizer_key));
        let start_ns = DispatcherQueue::get_for_current_thread()
            .and_then(|q| q.now_ns())
            .unwrap_or(0);
        if timer.start().is_err() {
            timer.remove_tick(token);
            INERTIA_OWNERS.with(|m| m.borrow_mut().remove(&key));
            self.is_running = false;
            return;
        }
        self.key = key;
        self.token = Some(token);
        self.timer = Some(timer);
        self.start_ns = start_ns;
        self.is_running = true;
    }

    /// Uno's `Dispose`/`Stop`: stop the timer and unregister the tick.
    pub(crate) fn stop(&mut self) {
        if let Some(timer) = self.timer.take() {
            if let Some(token) = self.token.take() {
                timer.remove_tick(token);
            }
            let _ = timer.stop();
            let _ = INERTIA_OWNERS.try_with(|m| m.borrow_mut().remove(&self.key));
        }
        self.is_running = false;
    }

    /// Uno's `Process` first half: advance the state to the pump time `now_ns`; returns whether
    /// any axis is still moving.
    pub(crate) fn process_tick_state(&mut self, now_ns: u64) -> bool {
        let elapsed_ms = now_ns.saturating_sub(self.start_ns) as f64 / 1_000_000.0;
        let previous = self.state_on_last_tick.cumulative;
        let mut current = previous;
        let updated = self.update_cumulative(elapsed_ms, &mut current);
        let elapsed_us = (elapsed_ms * 1000.0) as u64;
        self.state_on_last_tick = InertiaState {
            timestamp: self.t0 + elapsed_us,
            position: point_f32(
                self.position0.x + current.translation.x,
                self.position0.y + current.translation.y,
            ),
            cumulative: current,
        };
        updated
    }

    fn complete_configuration(&mut self) {
        // Displacement takes over deceleration (Uno's comment: "As of 2021-07-21, according to
        // test, Displacement takes over Deceleration").
        if !self.desired_displacement.is_nan() {
            let v0 =
                (self.velocities0.linear.x.abs() + self.velocities0.linear.y.abs()) / 2.0;
            self.desired_displacement_deceleration =
                Self::get_deceleration_from_desired_displacement(v0, self.desired_displacement);
        }
        if !self.desired_rotation.is_nan() {
            self.desired_rotation_deceleration = Self::get_deceleration_from_desired_displacement(
                self.velocities0.angular as f64,
                self.desired_rotation,
            );
        }
        if !self.desired_expansion.is_nan() {
            self.desired_expansion_deceleration = Self::get_deceleration_from_desired_displacement(
                self.velocities0.expansion as f64,
                self.desired_expansion,
            );
        }

        if self.desired_displacement_deceleration.is_nan() {
            self.desired_displacement_deceleration = DEFAULT_DESIRED_DISPLACEMENT_DECELERATION;
        }
        if self.desired_rotation_deceleration.is_nan() {
            self.desired_rotation_deceleration = DEFAULT_DESIRED_ROTATION_DECELERATION;
        }
        if self.desired_expansion_deceleration.is_nan() {
            self.desired_expansion_deceleration = DEFAULT_DESIRED_EXPANSION_DECELERATION;
        }

        // T-05-11: a non-finite or non-positive deceleration can never reach completion; reject
        // it and keep the default.
        if !self.desired_displacement_deceleration.is_finite()
            || self.desired_displacement_deceleration <= 0.0
        {
            self.desired_displacement_deceleration = DEFAULT_DESIRED_DISPLACEMENT_DECELERATION;
        }
        if !self.desired_rotation_deceleration.is_finite()
            || self.desired_rotation_deceleration <= 0.0
        {
            self.desired_rotation_deceleration = DEFAULT_DESIRED_ROTATION_DECELERATION;
        }
        if !self.desired_expansion_deceleration.is_finite()
            || self.desired_expansion_deceleration <= 0.0
        {
            self.desired_expansion_deceleration = DEFAULT_DESIRED_EXPANSION_DECELERATION;
        }
    }

    fn update_cumulative(&self, t: f64, cumulative: &mut ManipulationDelta) -> bool {
        let mut is_updated = false;
        if self.is_translate_inertia_x_enabled {
            is_updated |= self.update_axis(
                DeltaProperty::TranslationX,
                cumulative,
                self.velocities0.linear.x,
                self.desired_displacement_deceleration,
                t,
            );
        }
        if self.is_translate_inertia_y_enabled {
            is_updated |= self.update_axis(
                DeltaProperty::TranslationY,
                cumulative,
                self.velocities0.linear.y,
                self.desired_displacement_deceleration,
                t,
            );
        }
        if self.is_rotate_inertia_enabled {
            is_updated |= self.update_axis(
                DeltaProperty::Rotation,
                cumulative,
                self.velocities0.angular as f64,
                self.desired_rotation_deceleration,
                t,
            );
        }
        if self.is_scale_inertia_enabled
            && self.update_axis(
                DeltaProperty::Expansion,
                cumulative,
                self.velocities0.expansion as f64,
                self.desired_expansion_deceleration,
                t,
            )
        {
            if self.origins_distance >= SMALLEST_DISTANCE {
                cumulative.scale =
                    (self.origins_distance + cumulative.expansion) / self.origins_distance;
            }
            is_updated = true;
        }
        is_updated
    }

    fn update_axis(
        &self,
        property: DeltaProperty,
        cumulative: &mut ManipulationDelta,
        v0: f64,
        d: f64,
        t: f64,
    ) -> bool {
        if Self::is_completed(v0, d, t) {
            return false;
        }
        let current = get_property(property, cumulative);
        let updated = get_property(property, &self.cumulative0) + Self::get_value(v0, d, t);
        if current == updated {
            return false;
        }
        set_property(property, cumulative, updated);
        true
    }

    /// Uno's `GetValue`: displacement at time `t` (ms) from velocity `v0` and deceleration `d`.
    pub fn get_value(v0: f64, d: f64, t: f64) -> f64 {
        if v0 >= 0.0 {
            v0 * t - d * t * t
        } else {
            -(-v0 * t - d * t * t)
        }
    }

    /// Uno's `IsCompleted`: the derivative of `GetValue` has reached zero.
    fn is_completed(v0: f64, d: f64, t: f64) -> bool {
        v0.abs() - d * 2.0 * t <= 0.0
    }

    /// Uno's `GetCompletionTime`: the time (ms) at which the motion stops.
    pub fn get_completion_time(v0: f64, d: f64) -> f64 {
        v0.abs() / (2.0 * d)
    }

    /// Uno's `GetDecelerationFromDesiredDuration`.
    pub fn get_deceleration_from_desired_duration(v0: f64, duration_ms: f64) -> f64 {
        v0.abs() / (2.0 * duration_ms)
    }

    /// Uno's `GetDecelerationFromDesiredDisplacement` (carried verbatim, including its use of
    /// the default duration in the denominator).
    pub fn get_deceleration_from_desired_displacement(
        v0: f64,
        displacement: f64,
    ) -> f64 {
        Self::get_deceleration_from_desired_displacement_with_duration(
            v0,
            displacement,
            DEFAULT_DURATION_MS,
        )
    }

    pub fn get_deceleration_from_desired_displacement_with_duration(
        v0: f64,
        displacement: f64,
        duration_ms: f64,
    ) -> f64 {
        (v0 * duration_ms - displacement) / (DEFAULT_DURATION_MS * DEFAULT_DURATION_MS)
    }

    fn validate_deceleration(value: f64) -> Result<(), InertiaError> {
        if !value.is_finite() || value <= 0.0 {
            Err(InertiaError::InvalidDeceleration)
        } else {
            Ok(())
        }
    }

    pub(crate) fn set_desired_displacement_deceleration(
        &mut self,
        value: f64,
    ) -> Result<(), InertiaError> {
        Self::validate_deceleration(value)?;
        self.desired_displacement_deceleration = value;
        self.complete_configuration();
        Ok(())
    }

    pub(crate) fn set_desired_rotation_deceleration(
        &mut self,
        value: f64,
    ) -> Result<(), InertiaError> {
        Self::validate_deceleration(value)?;
        self.desired_rotation_deceleration = value;
        self.complete_configuration();
        Ok(())
    }

    pub(crate) fn set_desired_expansion_deceleration(
        &mut self,
        value: f64,
    ) -> Result<(), InertiaError> {
        Self::validate_deceleration(value)?;
        self.desired_expansion_deceleration = value;
        self.complete_configuration();
        Ok(())
    }

    pub(crate) fn set_desired_displacement(&mut self, value: f64) -> Result<(), InertiaError> {
        if !value.is_finite() {
            return Err(InertiaError::InvalidParameter);
        }
        let v0 = (self.velocities0.linear.x.abs() + self.velocities0.linear.y.abs()) / 2.0;
        let deceleration = Self::get_deceleration_from_desired_displacement(v0, value);
        Self::validate_deceleration(deceleration)?;
        self.desired_displacement = value;
        self.complete_configuration();
        Ok(())
    }

    pub(crate) fn set_desired_rotation(&mut self, value: f64) -> Result<(), InertiaError> {
        if !value.is_finite() {
            return Err(InertiaError::InvalidParameter);
        }
        let deceleration = Self::get_deceleration_from_desired_displacement(
            self.velocities0.angular as f64,
            value,
        );
        Self::validate_deceleration(deceleration)?;
        self.desired_rotation = value;
        self.complete_configuration();
        Ok(())
    }

    pub(crate) fn set_desired_expansion(&mut self, value: f64) -> Result<(), InertiaError> {
        if !value.is_finite() {
            return Err(InertiaError::InvalidParameter);
        }
        let deceleration = Self::get_deceleration_from_desired_displacement(
            self.velocities0.expansion as f64,
            value,
        );
        Self::validate_deceleration(deceleration)?;
        self.desired_expansion = value;
        self.complete_configuration();
        Ok(())
    }
}

impl Drop for InertiaProcessor {
    fn drop(&mut self) {
        self.stop();
    }
}

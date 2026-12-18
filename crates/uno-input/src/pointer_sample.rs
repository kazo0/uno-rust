//! The gesture engine's input record: one raw pointer sample (device, time, position,
//! pressure, buttons) as handed to [`crate::gesture_recognizer::GestureRecognizer`].
//! `uno-element` converts host `window_input` events into this type (plan 05-10).

use uno_types::Point;

/// Pointer device kind (`Windows.Devices.Input.PointerDeviceType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DeviceType {
    #[default]
    Touch,
    Pen,
    Mouse,
}

/// One pointer sample. `timestamp_us` is the event timestamp in microseconds; the engine
/// never reads a clock.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PointerSample {
    pub pointer_id: u32,
    pub device: DeviceType,
    pub timestamp_us: u64,
    pub position: Point,
    pub raw_position: Point,
    pub pressure: f32,
    pub is_in_contact: bool,
    pub is_left_button: bool,
    pub is_right_button: bool,
    pub is_barrel_button: bool,
    pub is_eraser: bool,
}

impl PointerSample {
    /// Uno's `PointerIdentifier`: device type in the high word, pointer id in the low word.
    pub fn pointer_identifier(&self) -> u64 {
        ((self.device as u64) << 32) | self.pointer_id as u64
    }
}

/// Uno's `GetPointerIdentifier`: the pointer id plus the button bits that make one physical
/// pointer distinguishable from another button state.
pub(crate) fn identifier_with_buttons(sample: &PointerSample) -> u64 {
    let mut identifier = sample.pointer_id as u64;
    if sample.is_left_button {
        identifier |= 1 << 32;
    }
    if sample.is_right_button {
        identifier |= 1 << 34;
    }
    if sample.is_barrel_button {
        identifier |= 1 << 37;
    }
    if sample.is_eraser {
        identifier |= 1 << 38;
    }
    identifier
}

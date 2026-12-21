//! Browser input boundary (10-04, T-10-10): DOM pointer, wheel, key and window packets crossing
//! from `apps/catalog/web/input.js`, validated here and routed once through `window_input`.

use uno_host::input_event::InputEvent;

/// Why a packet was refused at the boundary. A refused packet changes no state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    /// Not implemented yet.
    Unimplemented,
}

/// One DOM pointer or wheel packet, as `input.js` sends it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerPacket {
    /// `UNO_INPUT_POINTER_*` kind (1..=9).
    pub kind: u32,
    /// DOM `pointerId`.
    pub pointer_id: u32,
    /// 0 touch, 1 pen, 2 mouse.
    pub device: u32,
    /// Window DIPs.
    pub x: f64,
    /// Window DIPs.
    pub y: f64,
    /// DOM `buttons` bits plus [`STATE_PRIMARY`].
    pub state: u32,
    /// DOM `button` (`-1` none).
    pub button: i32,
    /// `VirtualKeyModifiers` bits.
    pub modifiers: u32,
    /// DOM `pressure`.
    pub pressure: f64,
    /// DOM `tiltX`.
    pub tilt_x: f64,
    /// DOM `tiltY`.
    pub tilt_y: f64,
    /// DOM `twist`.
    pub twist: f64,
    /// DOM `width`.
    pub contact_width: f64,
    /// DOM `height`.
    pub contact_height: f64,
    /// DOM `deltaY` (wheel) or `deltaX` (hwheel).
    pub wheel: f64,
    /// DOM `deltaMode`.
    pub delta_mode: u32,
}

/// [`PointerPacket::state`] bit: the DOM pointer is primary.
pub const STATE_PRIMARY: u32 = 1 << 16;

/// Builds the core event for a pointer packet.
pub fn pointer_event(_packet: &PointerPacket, _timestamp_ns: u64) -> Result<InputEvent<'static>, Reject> {
    Err(Reject::Unimplemented)
}

/// Builds the core event for a key packet.
pub fn key_event(_kind: u32, _key: u32, _modifiers: u32, _repeat: u32, _timestamp_ns: u64) -> Result<InputEvent<'static>, Reject> {
    Err(Reject::Unimplemented)
}

/// Builds an `Activated` / `Deactivated` event.
pub fn window_event(_kind: u32, _timestamp_ns: u64) -> Result<InputEvent<'static>, Reject> {
    Err(Reject::Unimplemented)
}

/// The next capture request the core made: `(pointer_id, capture)`.
pub fn take_capture() -> Option<(u32, bool)> {
    None
}

impl crate::BrowserHost {
    /// Routes one validated event at `now_ms`; returns whether it was handled.
    pub fn input(&mut self, _event: &InputEvent<'_>, _now_ms: f64) -> Result<bool, crate::HostError> {
        Ok(false)
    }
}

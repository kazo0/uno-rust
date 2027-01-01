//! Platform-neutral input vocabulary between a host and the core (D-04, TREE-04).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Pointers.cs
//!     (the pointer fields a real host produces: position, contact, pressure, tilt, twist,
//!     wheel delta, device kind, button states)
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Keyboard.cs
//!     (key, scan code, repeat count, modifier state)
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Controls/TextBox/Win32ImeTextBoxExtension.cs
//!     (composition text, caret range and clause attributes)
//!
//! Nothing here names an OS type, message or scan-code semantic: every host maps its own
//! event source into [`InputEvent`], and the core consumes one vocabulary (D-04). A host
//! builds the value with [`InputEvent::new`] and its setters, then calls
//! [`InputEvent::validate`] at the boundary before dispatch (T-05-03).

/// `InputKind::PointerEnter` wire discriminant.
pub const UNO_INPUT_POINTER_ENTER: u32 = 1;
/// `InputKind::PointerLeave` wire discriminant.
pub const UNO_INPUT_POINTER_LEAVE: u32 = 2;
/// `InputKind::PointerMove` wire discriminant.
pub const UNO_INPUT_POINTER_MOVE: u32 = 3;
/// `InputKind::PointerDown` wire discriminant.
pub const UNO_INPUT_POINTER_DOWN: u32 = 4;
/// `InputKind::PointerUp` wire discriminant.
pub const UNO_INPUT_POINTER_UP: u32 = 5;
/// `InputKind::PointerWheel` wire discriminant.
pub const UNO_INPUT_POINTER_WHEEL: u32 = 6;
/// `InputKind::PointerHWheel` wire discriminant.
pub const UNO_INPUT_POINTER_HWHEEL: u32 = 7;
/// `InputKind::PointerCancel` wire discriminant.
pub const UNO_INPUT_POINTER_CANCEL: u32 = 8;
/// `InputKind::PointerCaptureLost` wire discriminant.
pub const UNO_INPUT_POINTER_CAPTURE_LOST: u32 = 9;
/// `InputKind::KeyDown` wire discriminant.
pub const UNO_INPUT_KEY_DOWN: u32 = 10;
/// `InputKind::KeyUp` wire discriminant.
pub const UNO_INPUT_KEY_UP: u32 = 11;
/// `InputKind::Character` wire discriminant.
pub const UNO_INPUT_CHARACTER: u32 = 12;
/// `InputKind::CompositionStart` wire discriminant.
pub const UNO_INPUT_COMPOSITION_START: u32 = 13;
/// `InputKind::CompositionUpdate` wire discriminant.
pub const UNO_INPUT_COMPOSITION_UPDATE: u32 = 14;
/// `InputKind::CompositionCommit` wire discriminant.
pub const UNO_INPUT_COMPOSITION_COMMIT: u32 = 15;
/// `InputKind::CompositionCancel` wire discriminant.
pub const UNO_INPUT_COMPOSITION_CANCEL: u32 = 16;
/// `InputKind::Resize` wire discriminant.
pub const UNO_INPUT_RESIZE: u32 = 17;
/// `InputKind::ScaleChanged` wire discriminant.
pub const UNO_INPUT_SCALE_CHANGED: u32 = 18;
/// `InputKind::Activated` wire discriminant.
pub const UNO_INPUT_ACTIVATED: u32 = 19;
/// `InputKind::Deactivated` wire discriminant.
pub const UNO_INPUT_DEACTIVATED: u32 = 20;

/// Pointer is in contact with the digitizer (pressed or touching).
pub const UNO_INPUT_FLAG_IN_CONTACT: u32 = 1 << 0;
/// Pointer is in range of the digitizer (hover).
pub const UNO_INPUT_FLAG_IN_RANGE: u32 = 1 << 1;
/// Pointer is the primary pointer: the first finger (or pen) while no other one is down. A press
/// with this flag ends every older finger that the core still has.
pub const UNO_INPUT_FLAG_PRIMARY: u32 = 1 << 2;
/// Left button is pressed.
pub const UNO_INPUT_FLAG_LEFT_BUTTON: u32 = 1 << 3;
/// Right button is pressed.
pub const UNO_INPUT_FLAG_RIGHT_BUTTON: u32 = 1 << 4;
/// Middle button is pressed.
pub const UNO_INPUT_FLAG_MIDDLE_BUTTON: u32 = 1 << 5;
/// XButton1 is pressed.
pub const UNO_INPUT_FLAG_X1_BUTTON: u32 = 1 << 6;
/// XButton2 is pressed.
pub const UNO_INPUT_FLAG_X2_BUTTON: u32 = 1 << 7;
/// Pen barrel button is pressed.
pub const UNO_INPUT_FLAG_BARREL: u32 = 1 << 8;
/// Pen is in eraser mode.
pub const UNO_INPUT_FLAG_ERASER: u32 = 1 << 9;
/// Pen is inverted.
pub const UNO_INPUT_FLAG_INVERTED: u32 = 1 << 10;
/// Key event carries an extended-key flag.
pub const UNO_INPUT_FLAG_KEY_EXTENDED: u32 = 1 << 11;
/// Key event: the key was already down (auto-repeat).
pub const UNO_INPUT_FLAG_KEY_WAS_DOWN: u32 = 1 << 12;
/// Key event: the menu (Alt) key was down.
pub const UNO_INPUT_FLAG_KEY_MENU: u32 = 1 << 13;

/// The kind of a platform-neutral input event.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputKind {
    /// Pointer entered the window or an element's bounds.
    PointerEnter = UNO_INPUT_POINTER_ENTER,
    /// Pointer left the window or an element's bounds.
    PointerLeave = UNO_INPUT_POINTER_LEAVE,
    /// Pointer moved.
    PointerMove = UNO_INPUT_POINTER_MOVE,
    /// Pointer button or contact went down.
    PointerDown = UNO_INPUT_POINTER_DOWN,
    /// Pointer button or contact went up.
    PointerUp = UNO_INPUT_POINTER_UP,
    /// Vertical wheel delta.
    PointerWheel = UNO_INPUT_POINTER_WHEEL,
    /// Horizontal wheel delta.
    PointerHWheel = UNO_INPUT_POINTER_HWHEEL,
    /// Pointer input was cancelled by the system.
    PointerCancel = UNO_INPUT_POINTER_CANCEL,
    /// Pointer capture was lost.
    PointerCaptureLost = UNO_INPUT_POINTER_CAPTURE_LOST,
    /// Key pressed.
    KeyDown = UNO_INPUT_KEY_DOWN,
    /// Key released.
    KeyUp = UNO_INPUT_KEY_UP,
    /// A character was received.
    Character = UNO_INPUT_CHARACTER,
    /// IME composition started.
    CompositionStart = UNO_INPUT_COMPOSITION_START,
    /// IME composition text, clauses or caret changed.
    CompositionUpdate = UNO_INPUT_COMPOSITION_UPDATE,
    /// IME composition was committed as text.
    CompositionCommit = UNO_INPUT_COMPOSITION_COMMIT,
    /// IME composition was cancelled.
    CompositionCancel = UNO_INPUT_COMPOSITION_CANCEL,
    /// The window or surface was resized.
    Resize = UNO_INPUT_RESIZE,
    /// The rasterization scale changed.
    ScaleChanged = UNO_INPUT_SCALE_CHANGED,
    /// The window became active.
    Activated = UNO_INPUT_ACTIVATED,
    /// The window became inactive.
    Deactivated = UNO_INPUT_DEACTIVATED,
}

impl InputKind {
    /// Every kind, in wire-discriminant order.
    pub const ALL: [InputKind; 20] = [
        InputKind::PointerEnter,
        InputKind::PointerLeave,
        InputKind::PointerMove,
        InputKind::PointerDown,
        InputKind::PointerUp,
        InputKind::PointerWheel,
        InputKind::PointerHWheel,
        InputKind::PointerCancel,
        InputKind::PointerCaptureLost,
        InputKind::KeyDown,
        InputKind::KeyUp,
        InputKind::Character,
        InputKind::CompositionStart,
        InputKind::CompositionUpdate,
        InputKind::CompositionCommit,
        InputKind::CompositionCancel,
        InputKind::Resize,
        InputKind::ScaleChanged,
        InputKind::Activated,
        InputKind::Deactivated,
    ];

    /// The fixed wire discriminant.
    pub fn as_u32(self) -> u32 {
        self as u32
    }

    /// Parses a wire discriminant; `None` for an unknown value.
    pub fn from_u32(value: u32) -> Option<InputKind> {
        InputKind::ALL.into_iter().find(|k| k.as_u32() == value)
    }
}

/// The device that produced a pointer event (`Microsoft.UI.Input.PointerDeviceType` values).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerDeviceKind {
    /// Touch contact.
    Touch = 0,
    /// Pen or stylus.
    Pen = 1,
    /// Mouse or trackpad.
    Mouse = 2,
}

impl PointerDeviceKind {
    /// Parses a `PointerDeviceType` value; `None` for an unknown value.
    pub fn from_u32(value: u32) -> Option<PointerDeviceKind> {
        match value {
            0 => Some(PointerDeviceKind::Touch),
            1 => Some(PointerDeviceKind::Pen),
            2 => Some(PointerDeviceKind::Mouse),
            _ => None,
        }
    }
}

/// One IME composition clause: a run of `text` with one display attribute.
///
/// `start` and `len` are UTF-16 code-unit offsets into [`InputEvent::text`], matching the
/// WinRT IME contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CompositionClause {
    /// UTF-16 code-unit offset of the run start.
    pub start: u32,
    /// Run length in UTF-16 code units.
    pub len: u32,
    /// Host-defined display attribute for the run (the host's IME attribute value).
    pub attribute: u32,
}

/// A malformed [`InputEvent`] rejected at the boundary (T-05-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputError {
    /// A numeric field was NaN or infinite.
    NonFinite(&'static str),
    /// A `Resize` event carried a negative width or height.
    InvalidSize(&'static str),
    /// A `ScaleChanged` event carried a zero or negative scale.
    NonPositiveScale,
    /// The composition caret range runs past the text.
    CaretOutOfRange {
        /// `caret_start + caret_len`.
        end: u32,
        /// Length of `text` in UTF-16 code units.
        text_len: u32,
    },
    /// A composition clause runs past the text.
    ClauseOutOfRange {
        /// Clause start offset in UTF-16 code units.
        start: u32,
        /// Clause length in UTF-16 code units.
        len: u32,
        /// Length of `text` in UTF-16 code units.
        text_len: u32,
    },
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InputError::NonFinite(field) => write!(f, "input field `{field}` is not finite"),
            InputError::InvalidSize(field) => write!(f, "resize field `{field}` is negative"),
            InputError::NonPositiveScale => write!(f, "scale-changed event has non-positive scale"),
            InputError::CaretOutOfRange { end, text_len } => {
                write!(f, "composition caret end {end} runs past text length {text_len}")
            }
            InputError::ClauseOutOfRange { start, len, text_len } => {
                write!(f, "composition clause {start}+{len} runs past text length {text_len}")
            }
        }
    }
}

impl std::error::Error for InputError {}

/// One platform-neutral input event.
///
/// Text and clause slices are borrowed for the duration of dispatch, so no raw pointer
/// crosses this boundary. Coordinates and sizes are window-relative DIPs; caret and clause
/// offsets are UTF-16 code units of [`InputEvent::text`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputEvent<'a> {
    /// What happened.
    pub kind: InputKind,
    /// Host timestamp in nanoseconds.
    pub timestamp_ns: u64,
    /// Pointer identifier from the host.
    pub pointer_id: u32,
    /// Device kind for pointer events.
    pub device: PointerDeviceKind,
    /// Pointer X in window-relative DIPs.
    pub x: f64,
    /// Pointer Y in window-relative DIPs.
    pub y: f64,
    /// Bitmask of the `UNO_INPUT_FLAG_*` constants.
    pub flags: u32,
    /// `Microsoft.UI.Input.PointerUpdateKind` value for pointer transitions.
    pub update_kind: u32,
    /// `Windows.System.VirtualKeyModifiers` bits.
    pub modifiers: u32,
    /// Pen/touch pressure (`0.0..=1.0`).
    pub pressure: f32,
    /// Pen X tilt.
    pub tilt_x: f32,
    /// Pen Y tilt.
    pub tilt_y: f32,
    /// Pen twist.
    pub twist: f32,
    /// Contact rectangle width in DIPs.
    pub contact_width: f64,
    /// Contact rectangle height in DIPs.
    pub contact_height: f64,
    /// Wheel delta (vertical or horizontal, per `kind`).
    pub wheel_delta: i32,
    /// `Windows.System.VirtualKey` value for key events.
    pub key: u32,
    /// Host scan code for key events.
    pub scan_code: u32,
    /// Auto-repeat count for key events.
    pub repeat_count: u32,
    /// Text for `Character` and composition events.
    pub text: &'a str,
    /// IME caret start in UTF-16 code units of `text`.
    pub caret_start: u32,
    /// IME caret length in UTF-16 code units of `text`.
    pub caret_len: u32,
    /// IME composition clauses, offsets in UTF-16 code units of `text`.
    pub clauses: &'a [CompositionClause],
    /// Surface width in DIPs for `Resize` events.
    pub width: f64,
    /// Surface height in DIPs for `Resize` events.
    pub height: f64,
    /// Rasterization scale for `ScaleChanged` events.
    pub scale: f64,
}

impl<'a> InputEvent<'a> {
    /// A neutral event of `kind` at `timestamp_ns`.
    pub fn new(kind: InputKind, timestamp_ns: u64) -> InputEvent<'a> {
        InputEvent {
            kind,
            timestamp_ns,
            pointer_id: 0,
            device: PointerDeviceKind::Touch,
            x: 0.0,
            y: 0.0,
            flags: 0,
            update_kind: 0,
            modifiers: 0,
            pressure: 0.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            twist: 0.0,
            contact_width: 0.0,
            contact_height: 0.0,
            wheel_delta: 0,
            key: 0,
            scan_code: 0,
            repeat_count: 0,
            text: "",
            caret_start: 0,
            caret_len: 0,
            clauses: &[],
            width: 0.0,
            height: 0.0,
            scale: 1.0,
        }
    }

    /// Sets pointer identity, device and position.
    pub fn with_pointer(
        mut self,
        pointer_id: u32,
        device: PointerDeviceKind,
        x: f64,
        y: f64,
    ) -> Self {
        self.pointer_id = pointer_id;
        self.device = device;
        self.x = x;
        self.y = y;
        self
    }

    /// Sets the `UNO_INPUT_FLAG_*` bitmask.
    pub fn with_flags(mut self, flags: u32) -> Self {
        self.flags = flags;
        self
    }

    /// Sets the `PointerUpdateKind` value.
    pub fn with_update_kind(mut self, update_kind: u32) -> Self {
        self.update_kind = update_kind;
        self
    }

    /// Sets the `VirtualKeyModifiers` bits.
    pub fn with_modifiers(mut self, modifiers: u32) -> Self {
        self.modifiers = modifiers;
        self
    }

    /// Sets pressure.
    pub fn with_pressure(mut self, pressure: f32) -> Self {
        self.pressure = pressure;
        self
    }

    /// Sets pen tilt.
    pub fn with_tilt(mut self, tilt_x: f32, tilt_y: f32) -> Self {
        self.tilt_x = tilt_x;
        self.tilt_y = tilt_y;
        self
    }

    /// Sets pen twist.
    pub fn with_twist(mut self, twist: f32) -> Self {
        self.twist = twist;
        self
    }

    /// Sets the contact rectangle size.
    pub fn with_contact_size(mut self, width: f64, height: f64) -> Self {
        self.contact_width = width;
        self.contact_height = height;
        self
    }

    /// Sets the wheel delta.
    pub fn with_wheel_delta(mut self, wheel_delta: i32) -> Self {
        self.wheel_delta = wheel_delta;
        self
    }

    /// Sets key identity, scan code and repeat count.
    pub fn with_key(mut self, key: u32, scan_code: u32, repeat_count: u32) -> Self {
        self.key = key;
        self.scan_code = scan_code;
        self.repeat_count = repeat_count;
        self
    }

    /// Sets text (character or IME composition).
    pub fn with_text(mut self, text: &'a str) -> Self {
        self.text = text;
        self
    }

    /// Sets the IME caret range in UTF-16 code units.
    pub fn with_caret(mut self, caret_start: u32, caret_len: u32) -> Self {
        self.caret_start = caret_start;
        self.caret_len = caret_len;
        self
    }

    /// Sets the IME composition clauses.
    pub fn with_clauses(mut self, clauses: &'a [CompositionClause]) -> Self {
        self.clauses = clauses;
        self
    }

    /// Sets the surface size for `Resize`.
    pub fn with_size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Sets the rasterization scale for `ScaleChanged`.
    pub fn with_scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }

    /// Validates the host-supplied event at the boundary (T-05-03).
    ///
    /// Rejects non-finite coordinates, pressure, tilt, twist, size or scale; a negative width
    /// or height on a `Resize` event (zero is accepted); a non-positive scale on a
    /// `ScaleChanged` event; and composition caret or clause ranges that run past the UTF-16
    /// length of `text`.
    pub fn validate(&self) -> Result<(), InputError> {
        if !self.x.is_finite() {
            return Err(InputError::NonFinite("x"));
        }
        if !self.y.is_finite() {
            return Err(InputError::NonFinite("y"));
        }
        if !self.pressure.is_finite() {
            return Err(InputError::NonFinite("pressure"));
        }
        if !self.tilt_x.is_finite() {
            return Err(InputError::NonFinite("tilt_x"));
        }
        if !self.tilt_y.is_finite() {
            return Err(InputError::NonFinite("tilt_y"));
        }
        if !self.twist.is_finite() {
            return Err(InputError::NonFinite("twist"));
        }
        if !self.contact_width.is_finite() {
            return Err(InputError::NonFinite("contact_width"));
        }
        if !self.contact_height.is_finite() {
            return Err(InputError::NonFinite("contact_height"));
        }
        if !self.width.is_finite() {
            return Err(InputError::NonFinite("width"));
        }
        if !self.height.is_finite() {
            return Err(InputError::NonFinite("height"));
        }
        if !self.scale.is_finite() {
            return Err(InputError::NonFinite("scale"));
        }
        if self.kind == InputKind::ScaleChanged && self.scale <= 0.0 {
            return Err(InputError::NonPositiveScale);
        }
        if self.kind == InputKind::Resize {
            if self.width < 0.0 {
                return Err(InputError::InvalidSize("width"));
            }
            if self.height < 0.0 {
                return Err(InputError::InvalidSize("height"));
            }
        }
        let text_len = self.text.encode_utf16().count() as u32;
        let caret_end = u64::from(self.caret_start) + u64::from(self.caret_len);
        if caret_end > u64::from(text_len) {
            return Err(InputError::CaretOutOfRange {
                end: self.caret_start.saturating_add(self.caret_len),
                text_len,
            });
        }
        for clause in self.clauses {
            let end = u64::from(clause.start) + u64::from(clause.len);
            if end > u64::from(text_len) {
                return Err(InputError::ClauseOutOfRange {
                    start: clause.start,
                    len: clause.len,
                    text_len,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_input_kind_constant_round_trips() {
        let expected = [
            (InputKind::PointerEnter, UNO_INPUT_POINTER_ENTER),
            (InputKind::PointerLeave, UNO_INPUT_POINTER_LEAVE),
            (InputKind::PointerMove, UNO_INPUT_POINTER_MOVE),
            (InputKind::PointerDown, UNO_INPUT_POINTER_DOWN),
            (InputKind::PointerUp, UNO_INPUT_POINTER_UP),
            (InputKind::PointerWheel, UNO_INPUT_POINTER_WHEEL),
            (InputKind::PointerHWheel, UNO_INPUT_POINTER_HWHEEL),
            (InputKind::PointerCancel, UNO_INPUT_POINTER_CANCEL),
            (InputKind::PointerCaptureLost, UNO_INPUT_POINTER_CAPTURE_LOST),
            (InputKind::KeyDown, UNO_INPUT_KEY_DOWN),
            (InputKind::KeyUp, UNO_INPUT_KEY_UP),
            (InputKind::Character, UNO_INPUT_CHARACTER),
            (InputKind::CompositionStart, UNO_INPUT_COMPOSITION_START),
            (InputKind::CompositionUpdate, UNO_INPUT_COMPOSITION_UPDATE),
            (InputKind::CompositionCommit, UNO_INPUT_COMPOSITION_COMMIT),
            (InputKind::CompositionCancel, UNO_INPUT_COMPOSITION_CANCEL),
            (InputKind::Resize, UNO_INPUT_RESIZE),
            (InputKind::ScaleChanged, UNO_INPUT_SCALE_CHANGED),
            (InputKind::Activated, UNO_INPUT_ACTIVATED),
            (InputKind::Deactivated, UNO_INPUT_DEACTIVATED),
        ];
        assert_eq!(expected.len(), InputKind::ALL.len());
        for (i, (kind, wire)) in expected.into_iter().enumerate() {
            assert_eq!(kind.as_u32(), wire);
            assert_eq!(wire, i as u32 + 1);
            assert_eq!(InputKind::from_u32(wire), Some(kind));
            assert_eq!(InputKind::ALL[i], kind);
        }
        assert_eq!(InputKind::from_u32(0), None);
        assert_eq!(InputKind::from_u32(99), None);
    }

    #[test]
    fn pointer_device_kind_round_trips() {
        assert_eq!(PointerDeviceKind::Touch as u32, 0);
        assert_eq!(PointerDeviceKind::Pen as u32, 1);
        assert_eq!(PointerDeviceKind::Mouse as u32, 2);
        for kind in [PointerDeviceKind::Touch, PointerDeviceKind::Pen, PointerDeviceKind::Mouse] {
            assert_eq!(PointerDeviceKind::from_u32(kind as u32), Some(kind));
        }
        assert_eq!(PointerDeviceKind::from_u32(3), None);
    }

    #[test]
    fn valid_events_pass_validation() {
        let event = InputEvent::new(InputKind::PointerMove, 10)
            .with_pointer(1, PointerDeviceKind::Pen, 12.5, 7.25)
            .with_pressure(0.5)
            .with_tilt(0.1, -0.2)
            .with_twist(5.0)
            .with_contact_size(4.0, 3.0)
            .with_flags(UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_PRIMARY);
        assert_eq!(event.validate(), Ok(()));

        // "a😀" is 3 UTF-16 code units (1 + 2), so a caret ending at 3 is in range.
        let text = "a\u{1F600}";
        let ime = InputEvent::new(InputKind::CompositionUpdate, 11)
            .with_text(text)
            .with_caret(2, 1)
            .with_clauses(&[CompositionClause { start: 0, len: 3, attribute: 1 }]);
        assert_eq!(ime.validate(), Ok(()));

        let resize = InputEvent::new(InputKind::Resize, 12).with_size(800.0, 600.0);
        assert_eq!(resize.validate(), Ok(()));
        let scale = InputEvent::new(InputKind::ScaleChanged, 13).with_scale(1.5);
        assert_eq!(scale.validate(), Ok(()));
    }

    #[test]
    fn validate_rejects_non_finite_coordinates() {
        let nan_x = InputEvent::new(InputKind::PointerMove, 1).with_pointer(0, PointerDeviceKind::Mouse, f64::NAN, 0.0);
        assert_eq!(nan_x.validate(), Err(InputError::NonFinite("x")));
        let inf_y = InputEvent::new(InputKind::PointerMove, 1).with_pointer(0, PointerDeviceKind::Mouse, 0.0, f64::INFINITY);
        assert_eq!(inf_y.validate(), Err(InputError::NonFinite("y")));
    }

    #[test]
    fn validate_rejects_non_finite_pressure() {
        let event = InputEvent::new(InputKind::PointerMove, 1).with_pressure(f32::NAN);
        assert_eq!(event.validate(), Err(InputError::NonFinite("pressure")));
        let event = InputEvent::new(InputKind::PointerMove, 1).with_tilt(f32::INFINITY, 0.0);
        assert_eq!(event.validate(), Err(InputError::NonFinite("tilt_x")));
        let event = InputEvent::new(InputKind::PointerMove, 1).with_twist(f32::NAN);
        assert_eq!(event.validate(), Err(InputError::NonFinite("twist")));
    }

    #[test]
    fn validate_rejects_non_finite_size_and_scale() {
        let size = InputEvent::new(InputKind::Resize, 1).with_size(f64::NAN, 10.0);
        assert_eq!(size.validate(), Err(InputError::NonFinite("width")));
        let size = InputEvent::new(InputKind::Resize, 1).with_size(10.0, f64::INFINITY);
        assert_eq!(size.validate(), Err(InputError::NonFinite("height")));
        let scale = InputEvent::new(InputKind::ScaleChanged, 1).with_scale(f64::INFINITY);
        assert_eq!(scale.validate(), Err(InputError::NonFinite("scale")));
    }

    #[test]
    fn validate_rejects_negative_resize_dimensions() {
        let width = InputEvent::new(InputKind::Resize, 1).with_size(-1.0, 10.0);
        assert_eq!(width.validate(), Err(InputError::InvalidSize("width")));
        let height = InputEvent::new(InputKind::Resize, 1).with_size(10.0, -0.5);
        assert_eq!(height.validate(), Err(InputError::InvalidSize("height")));
        let zero = InputEvent::new(InputKind::Resize, 1).with_size(0.0, 0.0);
        assert_eq!(zero.validate(), Ok(()), "a zero-size resize is accepted");
    }

    #[test]
    fn validate_rejects_non_positive_scale_on_scale_changed() {
        let zero = InputEvent::new(InputKind::ScaleChanged, 1).with_scale(0.0);
        assert_eq!(zero.validate(), Err(InputError::NonPositiveScale));
        let negative = InputEvent::new(InputKind::ScaleChanged, 1).with_scale(-1.0);
        assert_eq!(negative.validate(), Err(InputError::NonPositiveScale));
    }

    #[test]
    fn validate_rejects_caret_past_text_in_utf16_units() {
        // "a😀" is 3 UTF-16 code units, 2 Rust chars: caret 2+2 is past the end.
        let event = InputEvent::new(InputKind::CompositionUpdate, 1)
            .with_text("a\u{1F600}")
            .with_caret(2, 2);
        assert_eq!(
            event.validate(),
            Err(InputError::CaretOutOfRange { end: 4, text_len: 3 })
        );
        let empty = InputEvent::new(InputKind::CompositionUpdate, 1).with_caret(1, 0);
        assert_eq!(
            empty.validate(),
            Err(InputError::CaretOutOfRange { end: 1, text_len: 0 })
        );
    }

    #[test]
    fn validate_rejects_clause_past_text() {
        let clauses = [CompositionClause { start: 1, len: 3, attribute: 0 }];
        let event = InputEvent::new(InputKind::CompositionUpdate, 1)
            .with_text("ab")
            .with_clauses(&clauses);
        assert_eq!(
            event.validate(),
            Err(InputError::ClauseOutOfRange { start: 1, len: 3, text_len: 2 })
        );
    }
}

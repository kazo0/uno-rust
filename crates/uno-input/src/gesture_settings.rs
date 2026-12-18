//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureSettings.cs
//!
//! `Microsoft.UI.Input.GestureSettings` flags. The engine is internal (D-14), so the flags
//! are a plain newtype rather than a public API-model enum; every member and value is
//! carried verbatim from upstream.

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};

/// `Microsoft.UI.Input.GestureSettings`: the set of gestures a
/// [`crate::gesture_recognizer::GestureRecognizer`] recognises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct GestureSettings(u32);

impl GestureSettings {
    /// Disable support for gestures and manipulations.
    pub const NONE: GestureSettings = GestureSettings(0);
    /// Enable support for the tap gesture.
    pub const TAP: GestureSettings = GestureSettings(1);
    /// Enable support for the double-tap gesture.
    pub const DOUBLE_TAP: GestureSettings = GestureSettings(2);
    /// Enable support for the press and hold gesture (touch or pen).
    pub const HOLD: GestureSettings = GestureSettings(4);
    /// Enable support for the press and hold gesture through the left mouse button.
    pub const HOLD_WITH_MOUSE: GestureSettings = GestureSettings(8);
    /// Enable support for a right-tap interaction.
    pub const RIGHT_TAP: GestureSettings = GestureSettings(16);
    /// Enable support for the slide or swipe gesture (single contact).
    pub const DRAG: GestureSettings = GestureSettings(32);
    pub const MANIPULATION_TRANSLATE_X: GestureSettings = GestureSettings(64);
    pub const MANIPULATION_TRANSLATE_Y: GestureSettings = GestureSettings(128);
    pub const MANIPULATION_TRANSLATE_RAILS_X: GestureSettings = GestureSettings(256);
    pub const MANIPULATION_TRANSLATE_RAILS_Y: GestureSettings = GestureSettings(512);
    pub const MANIPULATION_ROTATE: GestureSettings = GestureSettings(1024);
    pub const MANIPULATION_SCALE: GestureSettings = GestureSettings(2048);
    pub const MANIPULATION_TRANSLATE_INERTIA: GestureSettings = GestureSettings(4096);
    pub const MANIPULATION_ROTATE_INERTIA: GestureSettings = GestureSettings(8192);
    pub const MANIPULATION_SCALE_INERTIA: GestureSettings = GestureSettings(16384);
    pub const CROSS_SLIDE: GestureSettings = GestureSettings(32768);
    pub const MANIPULATION_MULTIPLE_FINGER_PANNING: GestureSettings = GestureSettings(65536);

    /// A combination of all "manipulation" flags (`GestureSettingsHelper.Manipulations`).
    pub const MANIPULATIONS: GestureSettings = Self::MANIPULATION_TRANSLATE_X
        .union(Self::MANIPULATION_TRANSLATE_Y)
        .union(Self::MANIPULATION_TRANSLATE_RAILS_X)
        .union(Self::MANIPULATION_TRANSLATE_RAILS_Y)
        .union(Self::MANIPULATION_TRANSLATE_INERTIA)
        .union(Self::MANIPULATION_ROTATE)
        .union(Self::MANIPULATION_ROTATE_INERTIA)
        .union(Self::MANIPULATION_SCALE)
        .union(Self::MANIPULATION_SCALE_INERTIA)
        .union(Self::MANIPULATION_MULTIPLE_FINGER_PANNING);

    /// A combination of all "gesture" flags (`GestureSettingsHelper.Gestures`).
    pub const GESTURES: GestureSettings = Self::TAP
        .union(Self::DOUBLE_TAP)
        .union(Self::HOLD)
        .union(Self::HOLD_WITH_MOUSE)
        .union(Self::RIGHT_TAP)
        .union(Self::CROSS_SLIDE);

    /// Gesture flags the recogniser can raise (`GestureSettingsHelper.SupportedGestures`).
    pub const SUPPORTED_GESTURES: GestureSettings = Self::TAP
        .union(Self::DOUBLE_TAP)
        .union(Self::HOLD)
        .union(Self::HOLD_WITH_MOUSE)
        .union(Self::RIGHT_TAP);

    /// A combination of all "drag and drop" flags (`GestureSettingsHelper.DragAndDrop`).
    pub const DRAG_AND_DROP: GestureSettings = Self::DRAG;

    /// A combination of all "inertia" flags (`GestureSettingsHelper.Inertia`).
    pub const INERTIA: GestureSettings = Self::MANIPULATION_TRANSLATE_INERTIA
        .union(Self::MANIPULATION_SCALE_INERTIA)
        .union(Self::MANIPULATION_ROTATE_INERTIA);

    /// The raw flag bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// True when every flag in `other` is set (`HasFlag`).
    pub const fn has(self, other: GestureSettings) -> bool {
        self.0 & other.0 == other.0
    }

    /// True when at least one flag in `other` is set.
    pub const fn intersects(self, other: GestureSettings) -> bool {
        self.0 & other.0 != 0
    }

    /// True when no flag is set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Bitwise union of two flag sets.
    pub const fn union(self, other: GestureSettings) -> GestureSettings {
        GestureSettings(self.0 | other.0)
    }
}

impl BitOr for GestureSettings {
    type Output = GestureSettings;

    fn bitor(self, rhs: GestureSettings) -> GestureSettings {
        self.union(rhs)
    }
}

impl BitOrAssign for GestureSettings {
    fn bitor_assign(&mut self, rhs: GestureSettings) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for GestureSettings {
    type Output = GestureSettings;

    fn bitand(self, rhs: GestureSettings) -> GestureSettings {
        GestureSettings(self.0 & rhs.0)
    }
}

impl BitAndAssign for GestureSettings {
    fn bitand_assign(&mut self, rhs: GestureSettings) {
        self.0 &= rhs.0;
    }
}

impl Not for GestureSettings {
    type Output = GestureSettings;

    fn not(self) -> GestureSettings {
        GestureSettings(!self.0)
    }
}

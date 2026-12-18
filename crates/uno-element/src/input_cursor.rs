//! Input cursors (TREE-04): `Microsoft.UI.Input.InputCursor`, `InputSystemCursor` and the
//! `UIElement.ProtectedCursor` resolution up the element's ancestor chain.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/input/InputServices.cpp (SetCursor :970, UpdateCursor :1058)
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/UIElement_Partial.cpp
//!     (get_ProtectedCursor / put_ProtectedCursor)
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Pointers.cs:46-72
//!   uno@2644c82a6f src/Uno.WinRT/Generated/3.0.0.0/Microsoft.UI.Input/InputSystemCursorShape.cs
//! Implements: Microsoft.UI.Input.InputCursor, Microsoft.UI.Input.InputSystemCursor, Microsoft.UI.Input.InputSystemCursorShape
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs
//!
//! `CInputServices::UpdateCursor` resolves the cursor from the element under the pointer up its
//! ancestor chain through `ProtectedCursor`, defaulting to Arrow when no element sets one, and
//! only tells the host (`HostServices.set_cursor`) when the resolved shape changes. While a
//! pointer is captured the capture owner supplies the cursor (plan 05-06 `pointer_input`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_UIELEMENT_PROTECTEDCURSOR, TYPE_INPUTCURSOR, TYPE_INPUTSYSTEMCURSOR,
};
use uno_props::{ClassVTable, DependencyObject, Value};

/// `InputSystemCursorShape.Arrow`: the default cursor when no element in the chain sets one.
pub const ARROW: u32 = 0;
/// `InputSystemCursorShape.Cross`.
pub const CROSS: u32 = 1;
/// `InputSystemCursorShape.Hand`.
pub const HAND: u32 = 3;
/// `InputSystemCursorShape.Help`.
pub const HELP: u32 = 4;
/// `InputSystemCursorShape.IBeam`.
pub const IBEAM: u32 = 5;
/// `InputSystemCursorShape.SizeAll`.
pub const SIZE_ALL: u32 = 6;
/// `InputSystemCursorShape.SizeNortheastSouthwest`.
pub const SIZE_NORTHEAST_SOUTHWEST: u32 = 7;
/// `InputSystemCursorShape.SizeNorthSouth`.
pub const SIZE_NORTH_SOUTH: u32 = 8;
/// `InputSystemCursorShape.SizeNorthwestSoutheast`.
pub const SIZE_NORTHWEST_SOUTHEAST: u32 = 9;
/// `InputSystemCursorShape.SizeWestEast`.
pub const SIZE_WEST_EAST: u32 = 10;
/// `InputSystemCursorShape.UniversalNo`.
pub const UNIVERSAL_NO: u32 = 11;
/// `InputSystemCursorShape.UpArrow`.
pub const UP_ARROW: u32 = 12;
/// `InputSystemCursorShape.Wait`.
pub const WAIT: u32 = 13;
/// `InputSystemCursorShape.Pin`.
pub const PIN: u32 = 14;
/// `InputSystemCursorShape.Person`.
pub const PERSON: u32 = 15;
/// `InputSystemCursorShape.AppStarting`.
pub const APP_STARTING: u32 = 16;

/// `Microsoft.UI.Input.InputSystemCursorShape` (values match the API model; 2 is unused,
/// matching WinUI `CoreCursorType.Custom`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum InputSystemCursorShape {
    /// Arrow (default).
    Arrow = 0,
    /// Crosshair.
    Cross = 1,
    /// Hand (link pointer).
    Hand = 3,
    /// Help question mark.
    Help = 4,
    /// Text I-beam.
    IBeam = 5,
    /// Four-way move.
    SizeAll = 6,
    /// Diagonal resize NE-SW.
    SizeNortheastSouthwest = 7,
    /// Vertical resize.
    SizeNorthSouth = 8,
    /// Diagonal resize NW-SE.
    SizeNorthwestSoutheast = 9,
    /// Horizontal resize.
    SizeWestEast = 10,
    /// Not-allowed.
    UniversalNo = 11,
    /// Up arrow.
    UpArrow = 12,
    /// Busy.
    Wait = 13,
    /// Pin.
    Pin = 14,
    /// Person.
    Person = 15,
    /// Background busy.
    AppStarting = 16,
}

impl InputSystemCursorShape {
    /// The `InputSystemCursorShape` value sent to the host.
    pub fn as_u32(self) -> u32 {
        self as u32
    }

    /// Parses a shape value; `None` for an unknown value (including the unused 2).
    pub fn from_u32(value: u32) -> Option<Self> {
        Some(match value {
            0 => Self::Arrow,
            1 => Self::Cross,
            3 => Self::Hand,
            4 => Self::Help,
            5 => Self::IBeam,
            6 => Self::SizeAll,
            7 => Self::SizeNortheastSouthwest,
            8 => Self::SizeNorthSouth,
            9 => Self::SizeNorthwestSoutheast,
            10 => Self::SizeWestEast,
            11 => Self::UniversalNo,
            12 => Self::UpArrow,
            13 => Self::Wait,
            14 => Self::Pin,
            15 => Self::Person,
            16 => Self::AppStarting,
            _ => return None,
        })
    }
}

/// The shape stored on an `InputSystemCursor` object (`InputSystemCursor.CursorShape`).
struct InputSystemCursorData {
    shape: u32,
}

static INPUT_CURSOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INPUTCURSOR),
    ..ClassVTable::EMPTY
};

static INPUT_SYSTEM_CURSOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INPUTSYSTEMCURSOR),
    base: Some(&INPUT_CURSOR_VTABLE),
    ..ClassVTable::EMPTY
};

/// `Microsoft.UI.Input.InputCursor`: the base class of a cursor object stored in
/// `UIElement.ProtectedCursor`.
pub struct InputCursor;

impl InputCursor {
    /// Whether `cursor` is an `InputCursor` (base or `InputSystemCursor`).
    pub fn is_cursor(cursor: &DependencyObject) -> bool {
        matches!(
            cursor.type_index(),
            TypeIndex(TYPE_INPUTCURSOR) | TypeIndex(TYPE_INPUTSYSTEMCURSOR)
        )
    }
}

/// `Microsoft.UI.Input.InputSystemCursor`: a cursor created from an `InputSystemCursorShape`.
pub struct InputSystemCursor;

impl InputSystemCursor {
    /// `InputSystemCursor.Create(type)`: creates a system cursor for `shape`.
    pub fn create(shape: InputSystemCursorShape) -> Strong<DependencyObject> {
        let cursor = DependencyObject::with_type(TypeIndex(TYPE_INPUTSYSTEMCURSOR), &INPUT_SYSTEM_CURSOR_VTABLE);
        cursor.set_class_data(InputSystemCursorData {
            shape: shape.as_u32(),
        });
        cursor
    }

    /// `InputSystemCursor.CursorShape` as an `InputSystemCursorShape` value; [`ARROW`] for an
    /// object that is not a system cursor.
    pub fn cursor_shape(cursor: &DependencyObject) -> u32 {
        cursor
            .class_data::<InputSystemCursorData, _>(|data| data.shape)
            .unwrap_or(ARROW)
    }
}

/// `CInputServices::UpdateCursor` resolution: the `ProtectedCursor` of `element` or its nearest
/// ancestor that sets one, as an `InputSystemCursorShape` value; [`ARROW`] when none does.
pub fn resolve_cursor(element: &DependencyObject) -> u32 {
    if let Value::Object(cursor) = element.get_value(PropertyIndex(PROP_UIELEMENT_PROTECTEDCURSOR)) {
        return InputSystemCursor::cursor_shape(&cursor);
    }
    let mut parent = element.parent();
    while let Some(node) = parent {
        if let Value::Object(cursor) = node.get_value(PropertyIndex(PROP_UIELEMENT_PROTECTEDCURSOR)) {
            return InputSystemCursor::cursor_shape(&cursor);
        }
        parent = node.parent();
    }
    ARROW
}

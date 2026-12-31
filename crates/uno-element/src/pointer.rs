//! Pointer event-args model (TREE-04): `Pointer`, `PointerPoint`, `PointerPointProperties`
//! and `PointerRoutedEventArgs`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/input/PointerEventArgs.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PointerRoutedEventArgs_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Pointer.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/PointerRoutedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Input.PointerRoutedEventArgs, Microsoft.UI.Xaml.Input.Pointer, Microsoft.UI.Input.PointerPoint, Microsoft.UI.Input.PointerPointProperties
//!
//! These are plain value structs built from the platform-neutral `InputEvent` (plan 05-02)
//! and carried as the `RoutedEventArgs` payload slot (plan 05-02) on every pointer routed
//! event. `PointerRoutedEventArgs::get_current_point` maps the window position into the
//! element's local space through the inverse of `UIElement::transform_to_visual`
//! (`CPointerPoint::GetTransformedPoint`); `None` returns window-relative coordinates.

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_types::{Matrix, Point, Rect};

use uno_host::input_event::PointerDeviceKind;

/// `Microsoft.UI.Input.PointerDeviceType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PointerDeviceType {
    /// Touch contact.
    #[default]
    Touch,
    /// Pen or stylus.
    Pen,
    /// Mouse or trackpad.
    Mouse,
}

impl From<PointerDeviceKind> for PointerDeviceType {
    fn from(kind: PointerDeviceKind) -> Self {
        match kind {
            PointerDeviceKind::Touch => PointerDeviceType::Touch,
            PointerDeviceKind::Pen => PointerDeviceType::Pen,
            PointerDeviceKind::Mouse => PointerDeviceType::Mouse,
        }
    }
}

/// `Microsoft.UI.Xaml.Input.Pointer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Pointer {
    /// `Pointer.PointerId`.
    pub pointer_id: i32,
    /// `Pointer.PointerDeviceType`.
    pub device_type: PointerDeviceType,
    /// `Pointer.IsInContact`.
    pub is_in_contact: bool,
    /// `Pointer.IsInRange`.
    pub is_in_range: bool,
}

impl Pointer {
    /// `Pointer.PointerId`.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `Pointer.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.device_type
    }

    /// `Pointer.IsInContact`.
    pub fn is_in_contact(&self) -> bool {
        self.is_in_contact
    }

    /// `Pointer.IsInRange`.
    pub fn is_in_range(&self) -> bool {
        self.is_in_range
    }
}

/// `Microsoft.UI.Input.PointerPointProperties`: every pointer field the host carries.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PointerPointProperties {
    /// `IsLeftButtonPressed`.
    pub is_left_button_pressed: bool,
    /// `IsRightButtonPressed`.
    pub is_right_button_pressed: bool,
    /// `IsMiddleButtonPressed`.
    pub is_middle_button_pressed: bool,
    /// `IsXButton1Pressed`.
    pub is_xbutton1_pressed: bool,
    /// `IsXButton2Pressed`.
    pub is_xbutton2_pressed: bool,
    /// `IsBarrelButtonPressed`.
    pub is_barrel_button_pressed: bool,
    /// `IsEraser`.
    pub is_eraser: bool,
    /// `IsInverted`.
    pub is_inverted: bool,
    /// `IsPrimary`.
    pub is_primary: bool,
    /// `IsInRange`.
    pub is_in_range: bool,
    /// `IsCanceled`.
    pub is_canceled: bool,
    /// `Pressure`.
    pub pressure: f32,
    /// `XTilt`.
    pub x_tilt: f32,
    /// `YTilt`.
    pub y_tilt: f32,
    /// `Twist`.
    pub twist: f32,
    /// `ContactRect` (origin at the pointer position, sized by the host's contact rectangle).
    pub contact_rect: Rect,
    /// `MouseWheelDelta`.
    pub mouse_wheel_delta: i32,
    /// `IsHorizontalMouseWheel`.
    pub is_horizontal_mouse_wheel: bool,
    /// `PointerUpdateKind` wire value.
    pub pointer_update_kind: u32,
}

/// `Microsoft.UI.Input.PointerPoint`: one pointer sample in window coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PointerPoint {
    /// `PointerId`.
    pub pointer_id: i32,
    /// `PointerDeviceType`.
    pub device_type: PointerDeviceType,
    /// `Timestamp` in microseconds (the host's `timestamp_ns / 1000`).
    pub timestamp: i64,
    /// `Position` in window-relative DIPs.
    pub position: Point,
    /// `Properties`.
    pub properties: PointerPointProperties,
}

/// `Microsoft.UI.Xaml.Input.PointerRoutedEventArgs`, carried in the `RoutedEventArgs` payload.
///
/// `Handled` and `OriginalSource` stay on the shared `RoutedEventArgs` (`RoutedEventArgs::handled`,
/// `RoutedEventArgs::original_source`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PointerRoutedEventArgs {
    pointer: Pointer,
    key_modifiers: u32,
    is_generated: bool,
    current_point: PointerPoint,
    intermediate_points: Vec<PointerPoint>,
}

impl PointerRoutedEventArgs {
    /// Builds the args for one pointer event. `intermediate_points` are the coalesced samples
    /// the host delivered with the event (WinUI `GetIntermediatePoints`); the host contract
    /// delivers one sample per event, so the current point is the only entry.
    pub fn new(
        pointer: Pointer,
        key_modifiers: u32,
        current_point: PointerPoint,
        intermediate_points: Vec<PointerPoint>,
    ) -> Self {
        PointerRoutedEventArgs {
            pointer,
            key_modifiers,
            is_generated: false,
            current_point,
            intermediate_points,
        }
    }

    /// `PointerRoutedEventArgs.Pointer`.
    pub fn pointer(&self) -> Pointer {
        self.pointer
    }

    /// `PointerRoutedEventArgs.KeyModifiers` (`Windows.System.VirtualKeyModifiers` bits).
    pub fn key_modifiers(&self) -> u32 {
        self.key_modifiers
    }

    /// `PointerRoutedEventArgs.IsGenerated`.
    pub fn is_generated(&self) -> bool {
        self.is_generated
    }

    /// Marks the args as generated (replayed) input.
    pub fn set_is_generated(&mut self, is_generated: bool) {
        self.is_generated = is_generated;
    }

    /// The current point in window-relative coordinates.
    pub fn current_point(&self) -> PointerPoint {
        self.current_point
    }

    /// `PointerRoutedEventArgs.GetCurrentPoint(relativeTo)`: the current point mapped into
    /// `relative_to`'s local space through the inverse of its transform to the root, or
    /// window-relative coordinates for `None` (or when the transform is singular/not live).
    pub fn get_current_point(&self, relative_to: Option<&Strong<DependencyObject>>) -> PointerPoint {
        let mut point = self.current_point;
        if let Some(element) = relative_to {
            point.position = window_to_element(element, point.position);
        }
        point
    }

    /// `PointerRoutedEventArgs.GetIntermediatePoints(relativeTo)`: the delivered samples,
    /// mapped like [`Self::get_current_point`].
    pub fn get_intermediate_points(
        &self,
        relative_to: Option<&Strong<DependencyObject>>,
    ) -> Vec<PointerPoint> {
        self.intermediate_points
            .iter()
            .map(|point| {
                let mut mapped = *point;
                if let Some(element) = relative_to {
                    mapped.position = window_to_element(element, mapped.position);
                }
                mapped
            })
            .collect()
    }
}

/// Maps a window point into `element`'s local space: the inverse of `transform_to_visual`
/// (`element local -> tree root`). A singular or non-finite matrix leaves the point unchanged.
pub(crate) fn window_to_element(element: &Strong<DependencyObject>, point: Point) -> Point {
    let matrix = crate::ui_element::UIElement::transform_to_visual(element, None);
    let inverse = invert_matrix(&matrix);
    Point {
        x: point.x * inverse.m11 + point.y * inverse.m21 + inverse.offset_x,
        y: point.x * inverse.m12 + point.y * inverse.m22 + inverse.offset_y,
    }
}

/// Maps a window-space vector (a delta or velocity) into `element`'s local space: the linear
/// part of the inverse of `transform_to_visual`, with no translation applied.
pub(crate) fn window_vector_to_element(
    element: &Strong<DependencyObject>,
    vector: Point,
) -> Point {
    let matrix = crate::ui_element::UIElement::transform_to_visual(element, None);
    let inverse = invert_matrix(&matrix);
    Point {
        x: vector.x * inverse.m11 + vector.y * inverse.m21,
        y: vector.x * inverse.m12 + vector.y * inverse.m22,
    }
}

/// The counterpart of [`window_vector_to_element`]: a vector of `element` as it is on the screen.
pub(crate) fn element_vector_to_window(element: &Strong<DependencyObject>, vector: Point) -> Point {
    let matrix = crate::ui_element::UIElement::transform_to_visual(element, None);
    Point {
        x: vector.x * matrix.m11 + vector.y * matrix.m21,
        y: vector.x * matrix.m12 + vector.y * matrix.m22,
    }
}

pub(crate) fn invert_matrix(matrix: &Matrix) -> Matrix {
    let det = matrix.m11 * matrix.m22 - matrix.m12 * matrix.m21;
    if det == 0.0 || !det.is_finite() {
        return Matrix::IDENTITY;
    }
    let inv = 1.0 / det;
    let inverse = Matrix {
        m11: matrix.m22 * inv,
        m12: -matrix.m12 * inv,
        m21: -matrix.m21 * inv,
        m22: matrix.m11 * inv,
        offset_x: (matrix.m21 * matrix.offset_y - matrix.m22 * matrix.offset_x) * inv,
        offset_y: (matrix.m12 * matrix.offset_x - matrix.m11 * matrix.offset_y) * inv,
    };
    if [inverse.m11, inverse.m12, inverse.m21, inverse.m22, inverse.offset_x, inverse.offset_y]
        .iter()
        .all(|value| value.is_finite())
    {
        inverse
    } else {
        Matrix::IDENTITY
    }
}

//! Gesture and manipulation event-args (TREE-05, D-14): the ten routed-event args structs
//! `UIElement`'s gesture events carry in the `RoutedEventArgs` payload.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/TappedRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/DoubleTappedRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/RightTappedRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/HoldingRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/ManipulationStartingRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/ManipulationStartedRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/ManipulationDeltaRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/ManipulationInertiaStartingRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/ManipulationCompletedRoutedEventArgs.cs
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContextRequestedEventArgs_Partial.cpp
//! Implements: Microsoft.UI.Xaml.Input.TappedRoutedEventArgs, Microsoft.UI.Xaml.Input.DoubleTappedRoutedEventArgs, Microsoft.UI.Xaml.Input.RightTappedRoutedEventArgs, Microsoft.UI.Xaml.Input.HoldingRoutedEventArgs, Microsoft.UI.Xaml.Input.ManipulationStartingRoutedEventArgs, Microsoft.UI.Xaml.Input.ManipulationStartedRoutedEventArgs, Microsoft.UI.Xaml.Input.ManipulationDeltaRoutedEventArgs, Microsoft.UI.Xaml.Input.ManipulationInertiaStartingRoutedEventArgs, Microsoft.UI.Xaml.Input.ManipulationCompletedRoutedEventArgs, Microsoft.UI.Xaml.Input.ContextRequestedEventArgs
//!
//! Only these args types enter the public surface (D-14): the recogniser itself stays in
//! `uno-input`. Gesture args carry the window position and map it into `relativeTo` on demand
//! (`get_position`, the counterpart of `GetPosition(UIElement)`); manipulation args already
//! carry their `position`, `delta`, `cumulative` and `velocities` in the container element's
//! parent coordinate space (plan 05-10). `Handled` and `OriginalSource` stay on the shared
//! `RoutedEventArgs`.

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_types::Point;

use crate::live_tree::is_live;
use crate::pointer::{PointerDeviceType, window_to_element};
use crate::popup::{is_popup, popup_child};

pub use uno_input::gesture_recognizer::HoldingState;
pub use uno_input::manipulation_types::{ManipulationDelta, ManipulationVelocities};

fn map_position(position: Point, relative_to: Option<&Strong<DependencyObject>>) -> Point {
    match relative_to {
        Some(element) => window_to_element(element, position),
        None => position,
    }
}

/// `Microsoft.UI.Xaml.Input.TappedRoutedEventArgs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TappedRoutedEventArgs {
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    position: Point,
}

impl TappedRoutedEventArgs {
    pub(crate) fn new(
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        position: Point,
    ) -> Self {
        TappedRoutedEventArgs {
            pointer_device_type,
            pointer_id,
            position,
        }
    }

    /// `TappedRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id that produced the tap.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `TappedRoutedEventArgs.GetPosition(relativeTo)`: the tap position in `relative_to`'s
    /// local space, or window-relative coordinates for `None`.
    pub fn get_position(&self, relative_to: Option<&Strong<DependencyObject>>) -> Point {
        map_position(self.position, relative_to)
    }
}

/// `Microsoft.UI.Xaml.Input.DoubleTappedRoutedEventArgs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoubleTappedRoutedEventArgs {
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    position: Point,
}

impl DoubleTappedRoutedEventArgs {
    pub(crate) fn new(
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        position: Point,
    ) -> Self {
        DoubleTappedRoutedEventArgs {
            pointer_device_type,
            pointer_id,
            position,
        }
    }

    /// `DoubleTappedRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id that produced the double tap.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `DoubleTappedRoutedEventArgs.GetPosition(relativeTo)`.
    pub fn get_position(&self, relative_to: Option<&Strong<DependencyObject>>) -> Point {
        map_position(self.position, relative_to)
    }
}

/// `Microsoft.UI.Xaml.Input.RightTappedRoutedEventArgs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RightTappedRoutedEventArgs {
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    position: Point,
}

impl RightTappedRoutedEventArgs {
    pub(crate) fn new(
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        position: Point,
    ) -> Self {
        RightTappedRoutedEventArgs {
            pointer_device_type,
            pointer_id,
            position,
        }
    }

    /// `RightTappedRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id that produced the right tap.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `RightTappedRoutedEventArgs.GetPosition(relativeTo)`.
    pub fn get_position(&self, relative_to: Option<&Strong<DependencyObject>>) -> Point {
        map_position(self.position, relative_to)
    }
}

/// `Microsoft.UI.Xaml.Input.HoldingRoutedEventArgs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoldingRoutedEventArgs {
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    position: Point,
    holding_state: HoldingState,
}

impl HoldingRoutedEventArgs {
    pub(crate) fn new(
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        position: Point,
        holding_state: HoldingState,
    ) -> Self {
        HoldingRoutedEventArgs {
            pointer_device_type,
            pointer_id,
            position,
            holding_state,
        }
    }

    /// `HoldingRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id of the held contact.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `HoldingRoutedEventArgs.HoldingState`.
    pub fn holding_state(&self) -> HoldingState {
        self.holding_state
    }

    /// `HoldingRoutedEventArgs.GetPosition(relativeTo)`.
    pub fn get_position(&self, relative_to: Option<&Strong<DependencyObject>>) -> Point {
        map_position(self.position, relative_to)
    }
}

/// `Microsoft.UI.Xaml.Input.ManipulationStartingRoutedEventArgs`.
#[derive(Clone)]
pub struct ManipulationStartingRoutedEventArgs {
    container: Strong<DependencyObject>,
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    mode: u32,
    position: Point,
}

impl ManipulationStartingRoutedEventArgs {
    pub(crate) fn new(
        container: Strong<DependencyObject>,
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        mode: u32,
        position: Point,
    ) -> Self {
        ManipulationStartingRoutedEventArgs {
            container,
            pointer_device_type,
            pointer_id,
            mode,
            position,
        }
    }

    /// `ManipulationStartingRoutedEventArgs.Container`: the element that owns the recogniser.
    pub fn container(&self) -> &Strong<DependencyObject> {
        &self.container
    }

    /// `ManipulationStartingRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id that started the manipulation.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `ManipulationStartingRoutedEventArgs.Mode`: the container's `ManipulationMode` bits.
    pub fn mode(&self) -> u32 {
        self.mode
    }

    /// The manipulation position in the container's parent space.
    pub fn position(&self) -> Point {
        self.position
    }
}

/// `Microsoft.UI.Xaml.Input.ManipulationStartedRoutedEventArgs`.
#[derive(Clone)]
pub struct ManipulationStartedRoutedEventArgs {
    container: Strong<DependencyObject>,
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    position: Point,
    cumulative: ManipulationDelta,
}

impl ManipulationStartedRoutedEventArgs {
    pub(crate) fn new(
        container: Strong<DependencyObject>,
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        position: Point,
        cumulative: ManipulationDelta,
    ) -> Self {
        ManipulationStartedRoutedEventArgs {
            container,
            pointer_device_type,
            pointer_id,
            position,
            cumulative,
        }
    }

    /// `ManipulationStartedRoutedEventArgs.Container`.
    pub fn container(&self) -> &Strong<DependencyObject> {
        &self.container
    }

    /// `ManipulationStartedRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id that started the manipulation.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `ManipulationStartedRoutedEventArgs.Position` (container's parent space).
    pub fn position(&self) -> Point {
        self.position
    }

    /// `ManipulationStartedRoutedEventArgs.Cumulative`.
    pub fn cumulative(&self) -> ManipulationDelta {
        self.cumulative
    }
}

/// `Microsoft.UI.Xaml.Input.ManipulationDeltaRoutedEventArgs`.
#[derive(Clone)]
pub struct ManipulationDeltaRoutedEventArgs {
    container: Strong<DependencyObject>,
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    position: Point,
    delta: ManipulationDelta,
    cumulative: ManipulationDelta,
    velocities: ManipulationVelocities,
    is_inertial: bool,
    complete_requested: bool,
}

impl ManipulationDeltaRoutedEventArgs {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        container: Strong<DependencyObject>,
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        position: Point,
        delta: ManipulationDelta,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
        is_inertial: bool,
    ) -> Self {
        ManipulationDeltaRoutedEventArgs {
            container,
            pointer_device_type,
            pointer_id,
            position,
            delta,
            cumulative,
            velocities,
            is_inertial,
            complete_requested: false,
        }
    }

    /// `ManipulationDeltaRoutedEventArgs.Container`.
    pub fn container(&self) -> &Strong<DependencyObject> {
        &self.container
    }

    /// `ManipulationDeltaRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id of the manipulation.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `ManipulationDeltaRoutedEventArgs.Position` (container's parent space).
    pub fn position(&self) -> Point {
        self.position
    }

    /// `ManipulationDeltaRoutedEventArgs.Delta`.
    pub fn delta(&self) -> ManipulationDelta {
        self.delta
    }

    /// `ManipulationDeltaRoutedEventArgs.Cumulative`.
    pub fn cumulative(&self) -> ManipulationDelta {
        self.cumulative
    }

    /// `ManipulationDeltaRoutedEventArgs.Velocities`.
    pub fn velocities(&self) -> ManipulationVelocities {
        self.velocities
    }

    /// `ManipulationDeltaRoutedEventArgs.IsInertial`.
    pub fn is_inertial(&self) -> bool {
        self.is_inertial
    }

    /// `ManipulationDeltaRoutedEventArgs.Complete()`: ask the recogniser to complete the
    /// gesture (a `ManipulationCompleted` follows and no further delta is raised).
    pub fn complete(&mut self) {
        self.complete_requested = true;
    }

    /// Whether a handler requested completion (`Complete()`), consumed by the raiser.
    pub(crate) fn take_complete_request(&mut self) -> bool {
        std::mem::take(&mut self.complete_requested)
    }
}

/// `Microsoft.UI.Xaml.Input.ManipulationInertiaStartingRoutedEventArgs`.
#[derive(Clone)]
pub struct ManipulationInertiaStartingRoutedEventArgs {
    container: Strong<DependencyObject>,
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    position: Point,
    delta: ManipulationDelta,
    cumulative: ManipulationDelta,
    velocities: ManipulationVelocities,
    desired_displacement: Option<f64>,
    desired_displacement_deceleration: Option<f64>,
    desired_rotation: Option<f64>,
    desired_rotation_deceleration: Option<f64>,
    desired_expansion: Option<f64>,
    desired_expansion_deceleration: Option<f64>,
}

impl ManipulationInertiaStartingRoutedEventArgs {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        container: Strong<DependencyObject>,
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        position: Point,
        delta: ManipulationDelta,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
    ) -> Self {
        ManipulationInertiaStartingRoutedEventArgs {
            container,
            pointer_device_type,
            pointer_id,
            position,
            delta,
            cumulative,
            velocities,
            desired_displacement: None,
            desired_displacement_deceleration: None,
            desired_rotation: None,
            desired_rotation_deceleration: None,
            desired_expansion: None,
            desired_expansion_deceleration: None,
        }
    }

    /// `ManipulationInertiaStartingRoutedEventArgs.Container`.
    pub fn container(&self) -> &Strong<DependencyObject> {
        &self.container
    }

    /// `ManipulationInertiaStartingRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id of the manipulation.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// The manipulation position in the container's parent space.
    pub fn position(&self) -> Point {
        self.position
    }

    /// `ManipulationInertiaStartingRoutedEventArgs.Delta`.
    pub fn delta(&self) -> ManipulationDelta {
        self.delta
    }

    /// `ManipulationInertiaStartingRoutedEventArgs.Cumulative`.
    pub fn cumulative(&self) -> ManipulationDelta {
        self.cumulative
    }

    /// `ManipulationInertiaStartingRoutedEventArgs.Velocities`.
    pub fn velocities(&self) -> ManipulationVelocities {
        self.velocities
    }

    /// `TranslationBehavior.DesiredDisplacement` (px).
    pub fn set_desired_displacement(&mut self, value: f64) {
        self.desired_displacement = Some(value);
    }

    /// `TranslationBehavior.DesiredDeceleration` (px/ms²).
    pub fn set_desired_displacement_deceleration(&mut self, value: f64) {
        self.desired_displacement_deceleration = Some(value);
    }

    /// `RotationBehavior.DesiredRotation` (degrees).
    pub fn set_desired_rotation(&mut self, value: f64) {
        self.desired_rotation = Some(value);
    }

    /// `RotationBehavior.DesiredDeceleration` (degrees/ms²).
    pub fn set_desired_rotation_deceleration(&mut self, value: f64) {
        self.desired_rotation_deceleration = Some(value);
    }

    /// `ExpansionBehavior.DesiredExpansion` (px).
    pub fn set_desired_expansion(&mut self, value: f64) {
        self.desired_expansion = Some(value);
    }

    /// `ExpansionBehavior.DesiredDeceleration` (px/ms²).
    pub fn set_desired_expansion_deceleration(&mut self, value: f64) {
        self.desired_expansion_deceleration = Some(value);
    }

    /// The requested desired displacement, when a handler set one.
    pub fn desired_displacement(&self) -> Option<f64> {
        self.desired_displacement
    }

    /// The requested displacement deceleration, when a handler set one.
    pub fn desired_displacement_deceleration(&self) -> Option<f64> {
        self.desired_displacement_deceleration
    }

    /// The requested desired rotation, when a handler set one.
    pub fn desired_rotation(&self) -> Option<f64> {
        self.desired_rotation
    }

    /// The requested rotation deceleration, when a handler set one.
    pub fn desired_rotation_deceleration(&self) -> Option<f64> {
        self.desired_rotation_deceleration
    }

    /// The requested desired expansion, when a handler set one.
    pub fn desired_expansion(&self) -> Option<f64> {
        self.desired_expansion
    }

    /// The requested expansion deceleration, when a handler set one.
    pub fn desired_expansion_deceleration(&self) -> Option<f64> {
        self.desired_expansion_deceleration
    }
}

/// `Microsoft.UI.Xaml.Input.ManipulationCompletedRoutedEventArgs`.
#[derive(Clone)]
pub struct ManipulationCompletedRoutedEventArgs {
    container: Strong<DependencyObject>,
    pointer_device_type: PointerDeviceType,
    pointer_id: i32,
    position: Point,
    cumulative: ManipulationDelta,
    velocities: ManipulationVelocities,
    is_inertial: bool,
}

impl ManipulationCompletedRoutedEventArgs {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        container: Strong<DependencyObject>,
        pointer_device_type: PointerDeviceType,
        pointer_id: i32,
        position: Point,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
        is_inertial: bool,
    ) -> Self {
        ManipulationCompletedRoutedEventArgs {
            container,
            pointer_device_type,
            pointer_id,
            position,
            cumulative,
            velocities,
            is_inertial,
        }
    }

    /// `ManipulationCompletedRoutedEventArgs.Container`.
    pub fn container(&self) -> &Strong<DependencyObject> {
        &self.container
    }

    /// `ManipulationCompletedRoutedEventArgs.PointerDeviceType`.
    pub fn pointer_device_type(&self) -> PointerDeviceType {
        self.pointer_device_type
    }

    /// The pointer id of the manipulation.
    pub fn pointer_id(&self) -> i32 {
        self.pointer_id
    }

    /// `ManipulationCompletedRoutedEventArgs.Position` (container's parent space).
    pub fn position(&self) -> Point {
        self.position
    }

    /// `ManipulationCompletedRoutedEventArgs.Cumulative`.
    pub fn cumulative(&self) -> ManipulationDelta {
        self.cumulative
    }

    /// `ManipulationCompletedRoutedEventArgs.Velocities`.
    pub fn velocities(&self) -> ManipulationVelocities {
        self.velocities
    }

    /// `ManipulationCompletedRoutedEventArgs.IsInertial`.
    pub fn is_inertial(&self) -> bool {
        self.is_inertial
    }
}

/// `Microsoft.UI.Xaml.Input.ContextRequestedEventArgs`. `Handled` and `OriginalSource` stay on
/// the shared `RoutedEventArgs`. The public constructor is `default()`: args without a position.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContextRequestedEventArgs {
    /// The window position, or `None` for a request without one (WinUI's `(-1, -1)`).
    global_point: Option<Point>,
}

impl ContextRequestedEventArgs {
    pub(crate) fn new(global_point: Option<Point>) -> Self {
        ContextRequestedEventArgs { global_point }
    }

    /// `ContextRequestedEventArgs.TryGetPosition(relativeTo)`: the position in `relative_to`'s
    /// local space, or window-relative for `None`. Returns nothing for a request from the
    /// keyboard or from an automation client.
    pub fn try_get_position(
        &self,
        relative_to: Option<&Strong<DependencyObject>>,
    ) -> Option<Point> {
        let point = self.global_point?;
        let target = match relative_to {
            // A closed popup has no visuals of its own, so its child stands in.
            Some(popup) if is_popup(popup) && !is_live(popup) => popup_child(popup),
            other => other.cloned(),
        };
        Some(match target {
            None => point,
            Some(element) if is_live(&element) => window_to_element(&element, point),
            Some(_) => Point::default(),
        })
    }
}

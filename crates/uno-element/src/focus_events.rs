//! Focus event-args (TREE-06): `FocusState`, the changing-focus pair
//! (`GettingFocusEventArgs`/`LosingFocusEventArgs`), the `FocusManager` static-event args and
//! `FocusMovementResult`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GettingFocusEventArgs_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/LosingFocusEventArgs_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/components/focus/inc/FocusMovement.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/GettingFocusEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/LosingFocusEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/FocusManagerGotFocusEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/FocusManagerLostFocusEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Input.GettingFocusEventArgs, Microsoft.UI.Xaml.Input.LosingFocusEventArgs, Microsoft.UI.Xaml.Input.FocusManagerGotFocusEventArgs, Microsoft.UI.Xaml.Input.FocusManagerLostFocusEventArgs, Microsoft.UI.Xaml.Input.FocusMovementResult
//!
//! The element-level `GettingFocus`/`LosingFocus` routed events carry these structs in the
//! `RoutedEventArgs` payload slot, the same way pointer events carry `PointerRoutedEventArgs`;
//! the `FocusManager` static events receive them in a `RoutedEventArgs` payload too. A handler
//! reads `args.payload_mut::<GettingFocusEventArgs>()` to inspect and mutate the changing-focus
//! state (`try_cancel`, `try_set_new_focused_element`). `Handled` stays on the shared
//! `RoutedEventArgs`.

use uno_base::Strong;
use uno_props::DependencyObject;

/// `Microsoft.UI.Xaml.FocusState`: the input mode through which an element obtained focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FocusState {
    /// `FocusState.Unfocused` (0).
    #[default]
    Unfocused,
    /// `FocusState.Pointer` (1).
    Pointer,
    /// `FocusState.Keyboard` (2).
    Keyboard,
    /// `FocusState.Programmatic` (3).
    Programmatic,
}

impl FocusState {
    /// The API-model enum value (`FocusState` values are 0..3).
    pub fn as_enum_value(self) -> i64 {
        match self {
            FocusState::Unfocused => 0,
            FocusState::Pointer => 1,
            FocusState::Keyboard => 2,
            FocusState::Programmatic => 3,
        }
    }

    /// Parses a `Value::Enum` payload; unknown values read as `Unfocused`.
    pub(crate) fn from_enum_value(value: i64) -> FocusState {
        match value {
            1 => FocusState::Pointer,
            2 => FocusState::Keyboard,
            3 => FocusState::Programmatic,
            _ => FocusState::Unfocused,
        }
    }
}

/// `Microsoft.UI.Xaml.Input.FocusNavigationDirection`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FocusNavigationDirection {
    /// `Next` (0).
    #[default]
    Next,
    /// `Previous` (1).
    Previous,
    /// `Up` (2).
    Up,
    /// `Down` (3).
    Down,
    /// `Left` (4).
    Left,
    /// `Right` (5).
    Right,
    /// `None` (6): a programmatic focus change with no navigation direction.
    None,
}

/// `Microsoft.UI.Xaml.Input.FocusInputDeviceKind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FocusInputDeviceKind {
    /// `None` (0): no device (programmatic).
    #[default]
    None,
    /// `Mouse` (1).
    Mouse,
    /// `Touch` (2).
    Touch,
    /// `Pen` (3).
    Pen,
    /// `Keyboard` (4).
    Keyboard,
    /// `GameController` (5).
    GameController,
}

/// The state shared by `GettingFocusEventArgs` and `LosingFocusEventArgs`
/// (`CChangingFocusEventArgs` in focusmgr.cpp; Uno's `IChangingFocusEventArgs`).
#[derive(Clone)]
struct ChangingFocusArgs {
    old_focused_element: Option<Strong<DependencyObject>>,
    new_focused_element: Option<Strong<DependencyObject>>,
    focus_state: FocusState,
    direction: FocusNavigationDirection,
    input_device: FocusInputDeviceKind,
    can_cancel_or_redirect_focus: bool,
    correlation_id: u64,
    cancel: bool,
    handled: bool,
}

impl ChangingFocusArgs {
    fn new(
        old_focused_element: Option<Strong<DependencyObject>>,
        new_focused_element: Option<Strong<DependencyObject>>,
        focus_state: FocusState,
        direction: FocusNavigationDirection,
        input_device: FocusInputDeviceKind,
        can_cancel_or_redirect_focus: bool,
        correlation_id: u64,
    ) -> Self {
        ChangingFocusArgs {
            old_focused_element,
            new_focused_element,
            focus_state,
            direction,
            input_device,
            can_cancel_or_redirect_focus,
            correlation_id,
            cancel: false,
            handled: false,
        }
    }

    fn try_cancel(&mut self) -> bool {
        if self.can_cancel_or_redirect_focus {
            self.cancel = true;
            true
        } else {
            false
        }
    }

    /// `TrySetNewFocusedElement(element)`: a redirect is accepted only when the change is
    /// cancellable and the target is focusable (plan 05-12; a non-focusable target returns
    /// false and leaves the original target in place).
    fn try_set_new_focused_element(
        &mut self,
        element: Option<&Strong<DependencyObject>>,
    ) -> bool {
        if !self.can_cancel_or_redirect_focus {
            return false;
        }
        if let Some(element) = element
            && !crate::focus_properties::is_focusable(element)
        {
            return false;
        }
        self.new_focused_element = element.cloned();
        true
    }
}

macro_rules! changing_focus_args_impl {
    ($name:ident) => {
        impl $name {
            #[allow(clippy::too_many_arguments)]
            pub(crate) fn new(
                old_focused_element: Option<Strong<DependencyObject>>,
                new_focused_element: Option<Strong<DependencyObject>>,
                focus_state: FocusState,
                direction: FocusNavigationDirection,
                input_device: FocusInputDeviceKind,
                can_cancel_or_redirect_focus: bool,
                correlation_id: u64,
            ) -> Self {
                $name(ChangingFocusArgs::new(
                    old_focused_element,
                    new_focused_element,
                    focus_state,
                    direction,
                    input_device,
                    can_cancel_or_redirect_focus,
                    correlation_id,
                ))
            }

            /// `OldFocusedElement`.
            pub fn old_focused_element(&self) -> Option<&Strong<DependencyObject>> {
                self.0.old_focused_element.as_ref()
            }

            /// `NewFocusedElement`.
            pub fn new_focused_element(&self) -> Option<&Strong<DependencyObject>> {
                self.0.new_focused_element.as_ref()
            }

            /// Sets `NewFocusedElement` directly (the property setter; the manager validates a
            /// redirected target before applying it).
            pub fn set_new_focused_element(
                &mut self,
                element: Option<Strong<DependencyObject>>,
            ) {
                self.0.new_focused_element = element;
            }

            /// `FocusState`: the state the new element will receive.
            pub fn focus_state(&self) -> FocusState {
                self.0.focus_state
            }

            /// `Direction`.
            pub fn direction(&self) -> FocusNavigationDirection {
                self.0.direction
            }

            /// `InputDevice`.
            pub fn input_device(&self) -> FocusInputDeviceKind {
                self.0.input_device
            }

            /// `CorrelationId`: the same id is carried by every args of one focus change.
            pub fn correlation_id(&self) -> u64 {
                self.0.correlation_id
            }

            /// `Cancel`.
            pub fn cancel(&self) -> bool {
                self.0.cancel
            }

            /// Sets `Cancel` directly.
            pub fn set_cancel(&mut self, cancel: bool) {
                self.0.cancel = cancel;
            }

            /// `TryCancel()`: true when the change was marked cancelled (false when the change
            /// is not cancellable, e.g. a window-activation change).
            pub fn try_cancel(&mut self) -> bool {
                self.0.try_cancel()
            }

            /// `TrySetNewFocusedElement(element)`.
            pub fn try_set_new_focused_element(
                &mut self,
                element: Option<&Strong<DependencyObject>>,
            ) -> bool {
                self.0.try_set_new_focused_element(element)
            }

            /// `Handled`.
            pub fn handled(&self) -> bool {
                self.0.handled
            }

            /// Sets `Handled`.
            pub fn set_handled(&mut self, handled: bool) {
                self.0.handled = handled;
            }
        }
    };
}

/// `Microsoft.UI.Xaml.Input.GettingFocusEventArgs`.
#[derive(Clone)]
pub struct GettingFocusEventArgs(ChangingFocusArgs);

changing_focus_args_impl!(GettingFocusEventArgs);

/// `Microsoft.UI.Xaml.Input.LosingFocusEventArgs`.
#[derive(Clone)]
pub struct LosingFocusEventArgs(ChangingFocusArgs);

changing_focus_args_impl!(LosingFocusEventArgs);

/// `Microsoft.UI.Xaml.Input.FocusManagerGotFocusEventArgs`: the `FocusManager.GotFocus` payload.
#[derive(Clone)]
pub struct FocusManagerGotFocusEventArgs {
    new_focused_element: Option<Strong<DependencyObject>>,
    correlation_id: u64,
}

impl FocusManagerGotFocusEventArgs {
    pub(crate) fn new(
        new_focused_element: Option<Strong<DependencyObject>>,
        correlation_id: u64,
    ) -> Self {
        FocusManagerGotFocusEventArgs {
            new_focused_element,
            correlation_id,
        }
    }

    /// `NewFocusedElement`.
    pub fn new_focused_element(&self) -> Option<&Strong<DependencyObject>> {
        self.new_focused_element.as_ref()
    }

    /// `CorrelationId`.
    pub fn correlation_id(&self) -> u64 {
        self.correlation_id
    }
}

/// `Microsoft.UI.Xaml.Input.FocusManagerLostFocusEventArgs`: the `FocusManager.LostFocus` payload.
#[derive(Clone)]
pub struct FocusManagerLostFocusEventArgs {
    old_focused_element: Option<Strong<DependencyObject>>,
    correlation_id: u64,
}

impl FocusManagerLostFocusEventArgs {
    pub(crate) fn new(
        old_focused_element: Option<Strong<DependencyObject>>,
        correlation_id: u64,
    ) -> Self {
        FocusManagerLostFocusEventArgs {
            old_focused_element,
            correlation_id,
        }
    }

    /// `OldFocusedElement`.
    pub fn old_focused_element(&self) -> Option<&Strong<DependencyObject>> {
        self.old_focused_element.as_ref()
    }

    /// `CorrelationId`.
    pub fn correlation_id(&self) -> u64 {
        self.correlation_id
    }
}

/// `Microsoft.UI.Xaml.Input.FocusMovementResult`: the outcome of one focus change.
///
/// `succeeded` is WinUI's public `FocusMovementResult.Succeeded` (`WasMoved() && !WasCanceled()`,
/// `FocusAsyncOperation.h:55`): a change cancelled by a `LosingFocus`/`GettingFocus` handler has
/// `was_moved == true`, `was_canceled == true` and `succeeded == false`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FocusMovementResult {
    /// `FocusMovementResult.Succeeded`.
    pub succeeded: bool,
    /// `FocusMovementResult` core `WasMoved()`.
    pub was_moved: bool,
    /// `FocusMovementResult` core `WasCanceled()`.
    pub was_canceled: bool,
}

impl FocusMovementResult {
    pub(crate) fn moved() -> FocusMovementResult {
        FocusMovementResult {
            succeeded: true,
            was_moved: true,
            was_canceled: false,
        }
    }

    pub(crate) fn canceled() -> FocusMovementResult {
        FocusMovementResult {
            succeeded: false,
            was_moved: true,
            was_canceled: true,
        }
    }
}

//! Navigation family vtables (Phase 7 plan 07-05): `Frame`, `Page` navigation and the
//! navigation history/cache machinery (CTRL-01, APP-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

use std::fmt;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_props::{ClassVTable, DependencyObject, Value};

pub mod frame;
pub mod navigation_cache;
pub mod navigation_history;
pub mod page_stack_entry;
pub mod page_stack_entry_tracker_collection;

pub use frame::{Frame, NavigationError};
pub use navigation_history::MAX_NAVIGATION_STATE_BYTES;
pub use page_stack_entry::PageStackEntry;
pub use page_stack_entry_tracker_collection::PageStackEntryTrackerCollection;

/// `Microsoft.UI.Xaml.Navigation.NavigationMode` (values 0..3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NavigationMode {
    /// `NavigationMode.New` (0): navigating to a new page instance.
    #[default]
    New,
    /// `NavigationMode.Back` (1): going backward in the stack.
    Back,
    /// `NavigationMode.Forward` (2): going forward in the stack.
    Forward,
    /// `NavigationMode.Refresh` (3): navigating to the current page.
    Refresh,
}

impl NavigationMode {
    /// The API-model enum value.
    pub const fn as_enum_value(self) -> i64 {
        match self {
            NavigationMode::New => 0,
            NavigationMode::Back => 1,
            NavigationMode::Forward => 2,
            NavigationMode::Refresh => 3,
        }
    }

}

/// `Microsoft.UI.Xaml.Navigation.NavigationEventArgs` as the Frame events and Page overrides
/// see it. The model type is metadata-only (no Rust object yet), so the event carries this
/// plain struct in the `RoutedEventArgs` payload slot, the same way pointer and focus events
/// carry their args.
#[derive(Clone)]
pub struct NavigationEventArgs {
    /// `NavigationEventArgs.Content` (`None` for `NavigationStopped`).
    pub content: Option<Strong<DependencyObject>>,
    /// `NavigationEventArgs.NavigationMode`.
    pub navigation_mode: NavigationMode,
    /// `NavigationEventArgs.NavigationTransitionInfo`.
    pub navigation_transition_info: Option<Strong<DependencyObject>>,
    /// `NavigationEventArgs.Parameter`.
    pub parameter: Value,
    /// `NavigationEventArgs.SourcePageType`.
    pub source_page_type: Option<TypeIndex>,
}

/// `Microsoft.UI.Xaml.Navigation.NavigatingCancelEventArgs` (also carried in the `Navigating`
/// event payload and passed to `Page.OnNavigatingFrom`; a handler that sets `cancel` stops the
/// navigation).
#[derive(Clone)]
pub struct NavigatingCancelEventArgs {
    /// `NavigatingCancelEventArgs.Cancel`.
    pub cancel: bool,
    /// `NavigatingCancelEventArgs.NavigationMode`.
    pub navigation_mode: NavigationMode,
    /// `NavigatingCancelEventArgs.NavigationTransitionInfo`.
    pub navigation_transition_info: Option<Strong<DependencyObject>>,
    /// `NavigatingCancelEventArgs.Parameter`.
    pub parameter: Value,
    /// `NavigatingCancelEventArgs.SourcePageType`.
    pub source_page_type: Option<TypeIndex>,
}

/// `Microsoft.UI.Xaml.Navigation.NavigationFailedEventArgs`.
#[derive(Clone)]
pub struct NavigationFailedEventArgs {
    /// `NavigationFailedEventArgs.Exception`: the failure code.
    pub exception: i32,
    /// `NavigationFailedEventArgs.Handled`.
    pub handled: bool,
    /// `NavigationFailedEventArgs.SourcePageType`.
    pub source_page_type: Option<TypeIndex>,
}

/// `Microsoft.UI.Xaml.Navigation.FrameNavigationOptions` (the `NavigateToType` options). The
/// model type is metadata-only, so the Rust API passes this plain struct.
#[derive(Clone, Default)]
pub struct FrameNavigationOptions {
    /// `FrameNavigationOptions.IsNavigationStackEnabled` (default `true`).
    pub is_navigation_stack_enabled: bool,
    /// `FrameNavigationOptions.TransitionInfoOverride`.
    pub transition_info_override: Option<Strong<DependencyObject>>,
}

impl FrameNavigationOptions {
    /// Options with stack updates enabled and no transition override.
    pub fn new() -> Self {
        FrameNavigationOptions {
            is_navigation_stack_enabled: true,
            transition_info_override: None,
        }
    }
}

static NAVIGATION_VTABLES: [&ClassVTable; 2] = [
    Frame::class_vtable(),
    PageStackEntry::class_vtable(),
];

/// Every class vtable owned by the navigation family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &NAVIGATION_VTABLES
}

impl fmt::Display for NavigationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NavigationError::NotAPage => f.write_str("type is not assignable to Page"),
            NavigationError::UnknownType => f.write_str("unknown page type"),
            NavigationError::Activation(error) => write!(f, "page activation failed: {error}"),
            NavigationError::CannotGoBack => f.write_str("no page in the back stack"),
            NavigationError::CannotGoForward => f.write_str("no page in the forward stack"),
            NavigationError::InvalidState => f.write_str("invalid navigation state"),
            NavigationError::UnsupportedParameter => {
                f.write_str("navigation parameter type cannot be serialized")
            }
            NavigationError::ContentNotAPage => f.write_str("frame content is not a Page"),
            NavigationError::NullSourcePageType => f.write_str("SourcePageType cannot be null"),
            NavigationError::FrameNavigating => f.write_str("frame is navigating"),
            NavigationError::EntryOwnedByAnotherFrame => {
                f.write_str("PageStackEntry is already owned by another frame")
            }
            NavigationError::Collection(error) => write!(f, "page stack edit failed: {error}"),
            NavigationError::Property(error) => write!(f, "frame property write failed: {error}"),
        }
    }
}

impl std::error::Error for NavigationError {}

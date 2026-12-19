//! Navigation family vtables: `Frame`, `Page` navigation and the navigation history/cache
//! machinery (Phase 7 plan 07-05, CTRL-01, APP-02), plus the `NavigationView` family (Phase 8
//! plan 08-15, CTRL-03).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

use std::fmt;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{
    TYPE_NAVIGATIONVIEW, TYPE_NAVIGATIONVIEWITEM, TYPE_NAVIGATIONVIEWITEMHEADER,
    TYPE_NAVIGATIONVIEWITEMPRESENTER, TYPE_NAVIGATIONVIEWITEMSEPARATOR,
};
use uno_props::{ClassVTable, DependencyObject, Value};

pub mod frame;
pub mod navigation_cache;
pub mod navigation_history;
pub mod navigation_view;
pub mod navigation_view_automation_peer;
pub mod navigation_view_item;
pub mod navigation_view_item_automation_peer;
pub mod navigation_view_item_base;
pub mod navigation_view_item_header;
pub mod navigation_view_item_presenter;
pub mod navigation_view_item_presenter_template_settings;
pub mod navigation_view_item_separator;
pub mod navigation_view_template_settings;
pub mod page_stack_entry;
pub mod page_stack_entry_tracker_collection;

pub use frame::{Frame, NavigationError};
pub use navigation_history::MAX_NAVIGATION_STATE_BYTES;
pub use navigation_view::{
    BACK_BUTTON_VISIBLE_AUTO, BACK_BUTTON_VISIBLE_COLLAPSED, BACK_BUTTON_VISIBLE_VISIBLE,
    DISPLAY_MODE_COMPACT, DISPLAY_MODE_EXPANDED, DISPLAY_MODE_MINIMAL,
    NavigationView, NavigationViewBackRequestedEventArgs, NavigationViewDisplayModeChangedEventArgs,
    NavigationViewItemCollapsedEventArgs, NavigationViewItemExpandingEventArgs,
    NavigationViewItemInvokedEventArgs, NavigationViewPaneClosingEventArgs,
    NavigationViewSelectionChangedEventArgs, OVERFLOW_LABEL_MODE_MORE_LABEL,
    OVERFLOW_LABEL_MODE_NO_LABEL, PANE_DISPLAY_MODE_AUTO, PANE_DISPLAY_MODE_LEFT,
    PANE_DISPLAY_MODE_LEFT_COMPACT, PANE_DISPLAY_MODE_LEFT_MINIMAL, PANE_DISPLAY_MODE_TOP,
    SELECTION_FOLLOWS_FOCUS_DISABLED, SELECTION_FOLLOWS_FOCUS_ENABLED,
    SHOULDER_NAVIGATION_ALWAYS, SHOULDER_NAVIGATION_NEVER,
    SHOULDER_NAVIGATION_WHEN_SELECTION_FOLLOWS_FOCUS,
};
pub use navigation_view_automation_peer::NavigationViewAutomationPeer;
pub use navigation_view_item::NavigationViewItem;
pub use navigation_view_item_automation_peer::NavigationViewItemAutomationPeer;
pub use navigation_view_item_base::{
    NavigationViewItemBase, POSITION_LEFT_FOOTER, POSITION_LEFT_NAV, POSITION_TOP_FOOTER,
    POSITION_TOP_OVERFLOW, POSITION_TOP_PRIMARY,
};
pub use navigation_view_item_header::NavigationViewItemHeader;
pub use navigation_view_item_presenter::NavigationViewItemPresenter;
pub use navigation_view_item_presenter_template_settings::NavigationViewItemPresenterTemplateSettings;
pub use navigation_view_item_separator::NavigationViewItemSeparator;
pub use navigation_view_template_settings::{COLLAPSED, VISIBLE, NavigationViewTemplateSettings};
pub use page_stack_entry::PageStackEntry;
pub use page_stack_entry_tracker_collection::PageStackEntryTrackerCollection;

/// The nearest `NavigationView` ancestor of `element`, if any.
pub(crate) fn find_navigation_view(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = element.parent();
    while let Some(node) = current {
        if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEW), node.type_index()) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

/// The nearest `NavigationViewItem` ancestor of `element` (a presenter's owning item), if any.
pub(crate) fn find_item_ancestor(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = element.parent();
    while let Some(node) = current {
        if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), node.type_index()) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

/// Recomputes an item's visual state after a position/depth/closed-compact change.
pub(crate) fn refresh_item_visual_state(item: &Strong<DependencyObject>) {
    let type_index = item.type_index();
    if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMHEADER), type_index) {
        navigation_view_item_header::update_header_visual_state(item);
        navigation_view_item_header::update_header_indentation(item);
    } else if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMSEPARATOR), type_index) {
        navigation_view_item_separator::update_separator_visual_state(item);
        navigation_view_item_separator::update_separator_indentation(item);
    } else if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), type_index) {
        navigation_view_item::update_item_indentation(item);
        navigation_view_item::update_visual_state(item, false);
    } else if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER), type_index) {
        // The presenter has no item-level states of its own; the owning item drives it.
    }
}

/// Sets the closed-compact flag of a `NavigationViewItem`.
pub(crate) fn set_item_closed_compact(item: &Strong<DependencyObject>, is_closed_compact: bool) {
    navigation_view_item::set_closed_compact(item, is_closed_compact);
}

/// Sets the closed-compact flag of a header/separator (the shared base data).
pub(crate) fn set_base_item_closed_compact(
    item: &Strong<DependencyObject>,
    is_closed_compact: bool,
) {
    let changed = navigation_view_item_base::with_base_data_mut(item, |data| {
        if data.is_closed_compact == is_closed_compact {
            false
        } else {
            data.is_closed_compact = is_closed_compact;
            true
        }
    })
    .unwrap_or(false);
    if changed {
        refresh_item_visual_state(item);
    }
}

/// `OnNavigationViewItemIsSelectedPropertyChanged`: an `IsSelected` change on a container
/// follows the owning NavigationView's `SelectedItem`.
pub(crate) fn on_item_is_selected_changed(item: &Strong<DependencyObject>) {
    navigation_view::on_item_is_selected_changed(item);
}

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

static NAVIGATION_VTABLES: [&ClassVTable; 10] = [
    Frame::class_vtable(),                                    // 281 TYPE_FRAME
    PageStackEntry::class_vtable(),                           // 861 TYPE_PAGESTACKENTRY
    NavigationView::class_vtable(),                           // 1076 TYPE_NAVIGATIONVIEW
    NavigationViewItem::class_vtable(),                       // 1081 TYPE_NAVIGATIONVIEWITEM
    NavigationViewItemBase::class_vtable(),                   // 1082 TYPE_NAVIGATIONVIEWITEMBASE
    NavigationViewItemHeader::class_vtable(),                 // 1085 TYPE_NAVIGATIONVIEWITEMHEADER
    NavigationViewItemSeparator::class_vtable(),              // 1087 TYPE_NAVIGATIONVIEWITEMSEPARATOR
    NavigationViewTemplateSettings::class_vtable(),           // 1094 TYPE_NAVIGATIONVIEWTEMPLATESETTINGS
    NavigationViewItemPresenter::class_vtable(),              // 1100 TYPE_NAVIGATIONVIEWITEMPRESENTER
    NavigationViewItemPresenterTemplateSettings::class_vtable(), // 1101 TYPE_NAVIGATIONVIEWITEMPRESENTERTEMPLATESETTINGS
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

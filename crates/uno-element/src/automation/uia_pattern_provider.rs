//! The UIA pattern provider interfaces and their dispatch (A11Y-01, D-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/UIAPatternProvider.cpp
//! Implements: Microsoft.UI.Xaml.Automation.Provider.IInvokeProvider, Microsoft.UI.Xaml.Automation.Provider.IToggleProvider, Microsoft.UI.Xaml.Automation.Provider.ISelectionProvider, Microsoft.UI.Xaml.Automation.Provider.ISelectionItemProvider, Microsoft.UI.Xaml.Automation.Provider.IValueProvider, Microsoft.UI.Xaml.Automation.Provider.IRangeValueProvider, Microsoft.UI.Xaml.Automation.Provider.IExpandCollapseProvider, Microsoft.UI.Xaml.Automation.Provider.IScrollProvider, Microsoft.UI.Xaml.Automation.Provider.IGridProvider, Microsoft.UI.Xaml.Automation.Provider.IWindowProvider, Microsoft.UI.Xaml.Automation.Provider.ITextProvider
//!
//! WinUI's core wraps every managed provider in a `CManaged*Provider` whose methods call
//! `AutomationPeer_UIAPatternInvoke(object, pattern, method number, args)`. Here a provider
//! class carries one `*ProviderFns` table per pattern it implements, on the `patterns` slot of
//! its `AutomationPeerOverrides` (inherited along the base chain), and each module below is
//! that pattern's set of wrappers: it finds the table on the provider's class, checks the
//! provider and the arguments, and calls the slot.
//!
//! Checks (T-07-21): every call fails with `ElementNotAvailable` once an element-backed
//! provider's owner is gone; an action (a method that changes state) on a provider whose peer
//! reports `IsEnabled == false` fails with `ElementNotEnabled` (UIA's contract for actions on
//! disabled elements, which WinUI's control peers each check before acting); numeric arguments
//! must be finite and enum arguments inside their enum, else `InvalidArgument`. A provider whose
//! class does not implement the pattern fails with `NotSupported` (WinUI's failed interface
//! query).
//!
//! Text ranges (`ITextRangeProvider`) travel as opaque provider objects; their own pattern
//! belongs to the text controls that create them.

use uno_base::Strong;
use uno_props::DependencyObject;
use uno_types::Point;

use super::automation_peer::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, PeerList,
};

type Peer = Strong<DependencyObject>;
type R<T> = AutomationResult<T>;

/// `PatternInterface` values (`Microsoft.UI.Xaml.Automation.Peers.PatternInterface`; the
/// `ENUM_PATTERNINTERFACE_*` table constants are member ids, not values).
pub const PATTERN_INVOKE: i64 = 0;
pub const PATTERN_SELECTION: i64 = 1;
pub const PATTERN_VALUE: i64 = 2;
pub const PATTERN_RANGE_VALUE: i64 = 3;
pub const PATTERN_SCROLL: i64 = 4;
pub const PATTERN_SCROLL_ITEM: i64 = 5;
pub const PATTERN_EXPAND_COLLAPSE: i64 = 6;
pub const PATTERN_GRID: i64 = 7;
pub const PATTERN_GRID_ITEM: i64 = 8;
pub const PATTERN_WINDOW: i64 = 10;
pub const PATTERN_SELECTION_ITEM: i64 = 11;
pub const PATTERN_TOGGLE: i64 = 15;
pub const PATTERN_TEXT: i64 = 17;
pub const PATTERN_ITEM_CONTAINER: i64 = 18;
pub const PATTERN_DRAG: i64 = 24;

/// `IInvokeProvider` (`CManagedInvokeProvider`, UIAPatternProvider.cpp:59).
pub struct InvokeProviderFns {
    pub invoke: fn(&Peer) -> R<()>,
}

/// `IToggleProvider` (`CManagedToggleProvider`, :812-826).
pub struct ToggleProviderFns {
    pub toggle: fn(&Peer) -> R<()>,
    /// A `ToggleState` value.
    pub toggle_state: fn(&Peer) -> R<i64>,
}

/// `ISelectionProvider` (`CManagedSelectionProvider`, :529-595).
pub struct SelectionProviderFns {
    pub can_select_multiple: fn(&Peer) -> R<bool>,
    pub get_selection: fn(&Peer) -> R<PeerList>,
    pub is_selection_required: fn(&Peer) -> R<bool>,
}

/// `ISelectionItemProvider` (`CManagedSelectionItemProvider`, UIAPatternProvider.cpp:602-680):
/// RadioButton (08-02), the selector items and TabViewItem implement it.
pub struct SelectionItemProviderFns {
    pub add_to_selection: fn(&Peer) -> R<()>,
    pub is_selected: fn(&Peer) -> R<bool>,
    pub remove_from_selection: fn(&Peer) -> R<()>,
    pub select: fn(&Peer) -> R<()>,
    /// The selection container's provider, `None` when the item has none.
    pub selection_container: fn(&Peer) -> R<Option<Peer>>,
}

/// `IItemContainerProvider` (`CManagedItemContainerProvider`, UIAPatternProvider.cpp:681-760):
/// `FindItemByProperty(startAfter, propertyId, value)`. The value travels as its string form
/// (the `Automation` property values the selector peers compare are strings).
pub type FindItemByPropertyFn = fn(&Peer, Option<&Peer>, i64, &str) -> R<Option<Peer>>;

pub struct ItemContainerProviderFns {
    pub find_item_by_property: FindItemByPropertyFn,
}

/// `IValueProvider` (`CManagedValueProvider`, :950-977).
pub struct ValueProviderFns {
    pub is_read_only: fn(&Peer) -> R<bool>,
    pub set_value: fn(&Peer, &str) -> R<()>,
    pub value: fn(&Peer) -> R<String>,
}

/// `IRangeValueProvider` (`CManagedRangeValueProvider`, :296-412; method numbers 0-6).
pub struct RangeValueProviderFns {
    pub is_read_only: fn(&Peer) -> R<bool>,
    pub large_change: fn(&Peer) -> R<f64>,
    pub maximum: fn(&Peer) -> R<f64>,
    pub minimum: fn(&Peer) -> R<f64>,
    pub set_value: fn(&Peer, f64) -> R<()>,
    pub small_change: fn(&Peer) -> R<f64>,
    pub value: fn(&Peer) -> R<f64>,
}

/// `IExpandCollapseProvider` (`CManagedExpandCollapseProvider`, :94-132; method numbers 0-2).
pub struct ExpandCollapseProviderFns {
    pub collapse: fn(&Peer) -> R<()>,
    pub expand: fn(&Peer) -> R<()>,
    /// An `ExpandCollapseState` value.
    pub expand_collapse_state: fn(&Peer) -> R<i64>,
}

/// `IScrollProvider` (`CManagedScrollProvider`, :421-493; method numbers 0-7).
pub struct ScrollProviderFns {
    pub horizontally_scrollable: fn(&Peer) -> R<bool>,
    pub horizontal_scroll_percent: fn(&Peer) -> R<f64>,
    pub horizontal_view_size: fn(&Peer) -> R<f64>,
    /// `Scroll(horizontalAmount, verticalAmount)`, two `ScrollAmount` values.
    pub scroll: fn(&Peer, i64, i64) -> R<()>,
    pub set_scroll_percent: fn(&Peer, f64, f64) -> R<()>,
    pub vertically_scrollable: fn(&Peer) -> R<bool>,
    pub vertical_scroll_percent: fn(&Peer) -> R<f64>,
    pub vertical_view_size: fn(&Peer) -> R<f64>,
}

/// `IGridProvider` (`CManagedGridProvider`, :184-215).
pub struct GridProviderFns {
    pub column_count: fn(&Peer) -> R<i32>,
    pub get_item: fn(&Peer, i32, i32) -> R<Option<Peer>>,
    pub row_count: fn(&Peer) -> R<i32>,
}

/// `IWindowProvider` (`CManagedWindowProvider`, :979-1058).
pub struct WindowProviderFns {
    pub close: fn(&Peer) -> R<()>,
    /// A `WindowInteractionState` value.
    pub interaction_state: fn(&Peer) -> R<i64>,
    pub is_modal: fn(&Peer) -> R<bool>,
    pub is_topmost: fn(&Peer) -> R<bool>,
    pub maximizable: fn(&Peer) -> R<bool>,
    pub minimizable: fn(&Peer) -> R<bool>,
    /// `SetVisualState`, a `WindowVisualState` value.
    pub set_visual_state: fn(&Peer, i64) -> R<()>,
    /// A `WindowVisualState` value.
    pub visual_state: fn(&Peer) -> R<i64>,
    pub wait_for_input_idle: fn(&Peer, i32) -> R<bool>,
}

/// `ITextProvider` (`CManagedTextProvider`, :1068-1330).
pub struct TextProviderFns {
    pub document_range: fn(&Peer) -> R<Option<Peer>>,
    pub get_selection: fn(&Peer) -> R<PeerList>,
    pub get_visible_ranges: fn(&Peer) -> R<PeerList>,
    pub range_from_child: fn(&Peer, &Peer) -> R<Option<Peer>>,
    pub range_from_point: fn(&Peer, Point) -> R<Option<Peer>>,
    /// A `SupportedTextSelection` value.
    pub supported_text_selection: fn(&Peer) -> R<i64>,
}

/// The pattern interfaces a provider class implements.
pub struct PatternProviders {
    pub invoke: Option<&'static InvokeProviderFns>,
    pub toggle: Option<&'static ToggleProviderFns>,
    pub selection: Option<&'static SelectionProviderFns>,
    pub selection_item: Option<&'static SelectionItemProviderFns>,
    pub item_container: Option<&'static ItemContainerProviderFns>,
    pub value: Option<&'static ValueProviderFns>,
    pub range_value: Option<&'static RangeValueProviderFns>,
    pub expand_collapse: Option<&'static ExpandCollapseProviderFns>,
    pub scroll: Option<&'static ScrollProviderFns>,
    pub grid: Option<&'static GridProviderFns>,
    pub window: Option<&'static WindowProviderFns>,
    pub text: Option<&'static TextProviderFns>,
}

impl PatternProviders {
    /// No pattern (classes name theirs and finish with `..PatternProviders::NONE`).
    pub const NONE: PatternProviders = PatternProviders {
        invoke: None,
        toggle: None,
        selection: None,
        selection_item: None,
        item_container: None,
        value: None,
        range_value: None,
        expand_collapse: None,
        scroll: None,
        grid: None,
        window: None,
        text: None,
    };
}

/// The most derived table `pick` finds on the provider's class chain.
fn fns<T: 'static>(
    provider: &Peer,
    pick: fn(&'static PatternProviders) -> Option<&'static T>,
) -> R<&'static T> {
    provider
        .class()
        .overrides_chain::<AutomationPeerOverrides>()
        .find_map(|table| table.patterns.and_then(pick))
        .ok_or(AutomationError::NotSupported)
}

/// Whether `provider` implements `pattern`. A pattern outside the eleven has no table here, so any
/// provider passes.
pub fn provides(provider: &Peer, pattern: i64) -> bool {
    match pattern {
        PATTERN_INVOKE => fns(provider, |p| p.invoke).is_ok(),
        PATTERN_TOGGLE => fns(provider, |p| p.toggle).is_ok(),
        PATTERN_SELECTION => fns(provider, |p| p.selection).is_ok(),
        PATTERN_SELECTION_ITEM => fns(provider, |p| p.selection_item).is_ok(),
        PATTERN_ITEM_CONTAINER => fns(provider, |p| p.item_container).is_ok(),
        PATTERN_VALUE => fns(provider, |p| p.value).is_ok(),
        PATTERN_RANGE_VALUE => fns(provider, |p| p.range_value).is_ok(),
        PATTERN_EXPAND_COLLAPSE => fns(provider, |p| p.expand_collapse).is_ok(),
        PATTERN_SCROLL => fns(provider, |p| p.scroll).is_ok(),
        PATTERN_GRID => fns(provider, |p| p.grid).is_ok(),
        PATTERN_WINDOW => fns(provider, |p| p.window).is_ok(),
        PATTERN_TEXT => fns(provider, |p| p.text).is_ok(),
        _ => true,
    }
}

/// A getter: the provider's owner, if it has one, must still exist.
fn alive(provider: &Peer) -> R<()> {
    AutomationPeer::element_owner(provider).map(drop)
}

/// An action: alive, and enabled.
fn enabled(provider: &Peer) -> R<()> {
    alive(provider)?;
    if AutomationPeer::is_enabled(provider)? {
        Ok(())
    } else {
        Err(AutomationError::ElementNotEnabled)
    }
}

fn finite(value: f64) -> bool {
    value.is_finite()
}

/// `ScrollAmount`: LargeDecrement 0 .. SmallIncrement 4.
fn scroll_amount(value: i64) -> bool {
    (0..=4).contains(&value)
}

/// `WindowVisualState`: Normal 0, Maximized 1, Minimized 2.
fn window_visual_state(value: i64) -> bool {
    (0..=2).contains(&value)
}

/// One wrapper per interface member: `fn name(args) -> ret, guard [, if valid]`; the wrapper
/// calls the table slot of the same name.
macro_rules! wrappers {
    ($pattern:ident: $( $(#[$doc:meta])* fn $name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty, $guard:ident $(, if $valid:expr)?; )*) => {
        $(
            $(#[$doc])*
            pub fn $name(provider: &Peer $(, $arg: $ty)*) -> R<$ret> {
                let table = super::fns(provider, |p| p.$pattern)?;
                super::$guard(provider)?;
                $( if !$valid { return Err(AutomationError::InvalidArgument); } )?
                (table.$name)(provider $(, $arg)*)
            }
        )*
    };
}

/// `IInvokeProvider`.
pub mod invoke {
    use super::*;
    wrappers! { invoke:
        /// `Invoke` (method 0).
        fn invoke() -> (), enabled;
    }
}

/// `IToggleProvider`.
pub mod toggle {
    use super::*;
    wrappers! { toggle:
        /// `Toggle` (method 0).
        fn toggle() -> (), enabled;
        /// `ToggleState` (method 1).
        fn toggle_state() -> i64, alive;
    }
}

/// `ISelectionProvider`.
pub mod selection {
    use super::*;
    wrappers! { selection:
        /// `CanSelectMultiple` (method 0).
        fn can_select_multiple() -> bool, alive;
        /// `GetSelection` (method 1).
        fn get_selection() -> PeerList, alive;
        /// `IsSelectionRequired` (method 2).
        fn is_selection_required() -> bool, alive;
    }
}

/// `ISelectionItemProvider`.
pub mod selection_item {
    use super::*;
    wrappers! { selection_item:
        /// `AddToSelection` (method 0).
        fn add_to_selection() -> (), enabled;
        /// `IsSelected` (method 1).
        fn is_selected() -> bool, alive;
        /// `RemoveFromSelection` (method 2).
        fn remove_from_selection() -> (), enabled;
        /// `Select` (method 3).
        fn select() -> (), enabled;
        /// `SelectionContainer` (method 4).
        fn selection_container() -> Option<Peer>, alive;
    }
}

/// `IItemContainerProvider`.
pub mod item_container {
    use super::*;
    wrappers! { item_container:
        /// `FindItemByProperty(startAfter, propertyId, value)` (method 0).
        fn find_item_by_property(start_after: Option<&Peer>, property_id: i64, value: &str) -> Option<Peer>, alive;
    }
}

/// `IValueProvider`.
pub mod value {
    use super::*;
    wrappers! { value:
        /// `IsReadOnly` (method 0).
        fn is_read_only() -> bool, alive;
        /// `SetValue` (method 1).
        fn set_value(value: &str) -> (), enabled;
        /// `Value` (method 2).
        fn value() -> String, alive;
    }
}

/// `IRangeValueProvider`.
pub mod range_value {
    use super::*;
    wrappers! { range_value:
        /// `IsReadOnly` (method 0).
        fn is_read_only() -> bool, alive;
        /// `LargeChange` (method 1).
        fn large_change() -> f64, alive;
        /// `Maximum` (method 2).
        fn maximum() -> f64, alive;
        /// `Minimum` (method 3).
        fn minimum() -> f64, alive;
        /// `SetValue` (method 4).
        fn set_value(value: f64) -> (), enabled, if finite(value);
        /// `SmallChange` (method 5).
        fn small_change() -> f64, alive;
        /// `Value` (method 6).
        fn value() -> f64, alive;
    }
}

/// `IExpandCollapseProvider`.
pub mod expand_collapse {
    use super::*;
    wrappers! { expand_collapse:
        /// `Collapse` (method 0).
        fn collapse() -> (), enabled;
        /// `Expand` (method 1).
        fn expand() -> (), enabled;
        /// `ExpandCollapseState` (method 2).
        fn expand_collapse_state() -> i64, alive;
    }
}

/// `IScrollProvider`.
pub mod scroll {
    use super::*;
    wrappers! { scroll:
        /// `HorizontallyScrollable` (method 0).
        fn horizontally_scrollable() -> bool, alive;
        /// `HorizontalScrollPercent` (method 1).
        fn horizontal_scroll_percent() -> f64, alive;
        /// `HorizontalViewSize` (method 2).
        fn horizontal_view_size() -> f64, alive;
        /// `Scroll` (method 3).
        fn scroll(horizontal: i64, vertical: i64) -> (), enabled,
            if scroll_amount(horizontal) && scroll_amount(vertical);
        /// `SetScrollPercent` (method 4). The range (`[0, 100]` or `NoScroll`) is the peer's.
        fn set_scroll_percent(horizontal: f64, vertical: f64) -> (), enabled,
            if finite(horizontal) && finite(vertical);
        /// `VerticallyScrollable` (method 5).
        fn vertically_scrollable() -> bool, alive;
        /// `VerticalScrollPercent` (method 6).
        fn vertical_scroll_percent() -> f64, alive;
        /// `VerticalViewSize` (method 7).
        fn vertical_view_size() -> f64, alive;
    }
}

/// `IGridProvider`.
pub mod grid {
    use super::*;
    wrappers! { grid:
        /// `ColumnCount`.
        fn column_count() -> i32, alive;
        /// `GetItem(row, column)`.
        fn get_item(row: i32, column: i32) -> Option<Peer>, alive, if row >= 0 && column >= 0;
        /// `RowCount`.
        fn row_count() -> i32, alive;
    }
}

/// `IWindowProvider`.
pub mod window {
    use super::*;
    wrappers! { window:
        /// `Close`.
        fn close() -> (), enabled;
        /// `InteractionState`.
        fn interaction_state() -> i64, alive;
        /// `IsModal`.
        fn is_modal() -> bool, alive;
        /// `IsTopmost`.
        fn is_topmost() -> bool, alive;
        /// `Maximizable`.
        fn maximizable() -> bool, alive;
        /// `Minimizable`.
        fn minimizable() -> bool, alive;
        /// `SetVisualState`.
        fn set_visual_state(state: i64) -> (), enabled, if window_visual_state(state);
        /// `VisualState`.
        fn visual_state() -> i64, alive;
        /// `WaitForInputIdle(milliseconds)`.
        fn wait_for_input_idle(milliseconds: i32) -> bool, alive, if milliseconds >= 0;
    }
}

/// `ITextProvider`.
pub mod text {
    use super::*;
    wrappers! { text:
        /// `DocumentRange`.
        fn document_range() -> Option<Peer>, alive;
        /// `GetSelection`.
        fn get_selection() -> PeerList, alive;
        /// `GetVisibleRanges`.
        fn get_visible_ranges() -> PeerList, alive;
        /// `RangeFromChild(child)`.
        fn range_from_child(child: &Peer) -> Option<Peer>, alive;
        /// `RangeFromPoint(point)`.
        fn range_from_point(point: Point) -> Option<Peer>, alive, if finite(point.x) && finite(point.y);
        /// `SupportedTextSelection`.
        fn supported_text_selection() -> i64, alive;
    }
}

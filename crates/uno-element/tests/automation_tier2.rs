//! Cross-family automation pattern suite (SC4, A11Y-02, CTRL-02, CTRL-03): every Tier 2,
//! NavigationView and TabView control, activated by its API-model name, gets its automation peer
//! from `FrameworkElementAutomationPeer::create_peer_for_element`, and that peer answers
//! `GetPattern` for the control patterns its WinUI peer implements (`*AutomationPeer::GetPatternCore`).
//! The per-family suites (buttons.rs, range.rs, dropdowns.rs, ...) exercise each pattern's
//! behaviour; this suite proves no peer is missing a pattern.

use uno_element::activate;
use uno_element::automation::uia_pattern_provider::{
    PATTERN_EXPAND_COLLAPSE, PATTERN_INVOKE, PATTERN_RANGE_VALUE, PATTERN_SELECTION,
    PATTERN_SELECTION_ITEM, PATTERN_TOGGLE, PATTERN_VALUE,
};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};

const INVOKE: (i64, &str) = (PATTERN_INVOKE, "Invoke");
const TOGGLE: (i64, &str) = (PATTERN_TOGGLE, "Toggle");
const SELECTION: (i64, &str) = (PATTERN_SELECTION, "Selection");
const SELECTION_ITEM: (i64, &str) = (PATTERN_SELECTION_ITEM, "SelectionItem");
const VALUE: (i64, &str) = (PATTERN_VALUE, "Value");
const RANGE_VALUE: (i64, &str) = (PATTERN_RANGE_VALUE, "RangeValue");
const EXPAND_COLLAPSE: (i64, &str) = (PATTERN_EXPAND_COLLAPSE, "ExpandCollapse");

/// Each control (by API-model name) and the patterns its peer must report.
const PEERS: &[(&str, &[(i64, &str)])] = &[
    // Buttons (ButtonAutomationPeer, RepeatButtonAutomationPeer, HyperlinkButtonAutomationPeer).
    ("Microsoft.UI.Xaml.Controls.Button", &[INVOKE]),
    ("Microsoft.UI.Xaml.Controls.Primitives.RepeatButton", &[INVOKE]),
    ("Microsoft.UI.Xaml.Controls.HyperlinkButton", &[INVOKE]),
    ("Microsoft.UI.Xaml.Controls.AppBarButton", &[INVOKE]),
    // Toggles (ToggleButtonAutomationPeer, CheckBox, ToggleSwitch, RadioButton).
    ("Microsoft.UI.Xaml.Controls.Primitives.ToggleButton", &[TOGGLE]),
    ("Microsoft.UI.Xaml.Controls.CheckBox", &[TOGGLE]),
    ("Microsoft.UI.Xaml.Controls.AppBarToggleButton", &[TOGGLE]),
    ("Microsoft.UI.Xaml.Controls.ToggleSwitch", &[TOGGLE]),
    ("Microsoft.UI.Xaml.Controls.RadioButton", &[SELECTION_ITEM]),
    // Range (RangeBaseAutomationPeer, ProgressBar, ProgressRing, Slider).
    ("Microsoft.UI.Xaml.Controls.Slider", &[RANGE_VALUE]),
    ("Microsoft.UI.Xaml.Controls.ProgressBar", &[RANGE_VALUE]),
    // ProgressRing: see `progress_ring_reports_range_value_only_when_determinate`.
    // Text input (PasswordBox Value, NumberBox RangeValue, AutoSuggestBox Value/Invoke).
    ("Microsoft.UI.Xaml.Controls.PasswordBox", &[VALUE]),
    ("Microsoft.UI.Xaml.Controls.NumberBox", &[RANGE_VALUE]),
    ("Microsoft.UI.Xaml.Controls.AutoSuggestBox", &[VALUE, INVOKE]),
    // Selectors and items.
    ("Microsoft.UI.Xaml.Controls.ComboBox", &[SELECTION, EXPAND_COLLAPSE]),
    ("Microsoft.UI.Xaml.Controls.ListBox", &[SELECTION]),
    ("Microsoft.UI.Xaml.Controls.ListView", &[SELECTION]),
    ("Microsoft.UI.Xaml.Controls.GridView", &[SELECTION]),
    ("Microsoft.UI.Xaml.Controls.FlipView", &[SELECTION]),
    // Commands and layout (AppBarAutomationPeer, ExpanderAutomationPeer).
    ("Microsoft.UI.Xaml.Controls.CommandBar", &[EXPAND_COLLAPSE]),
    ("Microsoft.UI.Xaml.Controls.Expander", &[EXPAND_COLLAPSE]),
    // Menus (MenuFlyoutSubItemAutomationPeer).
    ("Microsoft.UI.Xaml.Controls.MenuFlyoutSubItem", &[EXPAND_COLLAPSE]),
    // NavigationView and TabView.
    ("Microsoft.UI.Xaml.Controls.NavigationView", &[SELECTION]),
    ("Microsoft.UI.Xaml.Controls.NavigationViewItem", &[INVOKE, SELECTION_ITEM]),
    ("Microsoft.UI.Xaml.Controls.TabView", &[SELECTION]),
    ("Microsoft.UI.Xaml.Controls.TabViewItem", &[INVOKE, SELECTION_ITEM]),
];

/// The patterns `type_name`'s peer is missing out of `expected`.
fn missing_patterns(type_name: &str, expected: &[(i64, &str)]) -> Vec<String> {
    let control = activate(type_name).unwrap_or_else(|e| panic!("{type_name} activates: {e:?}"));
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(&control) else {
        return vec![format!("{type_name}: no automation peer")];
    };
    expected
        .iter()
        .filter(|(pattern, _)| !matches!(AutomationPeer::get_pattern(&peer, *pattern), Ok(Some(_))))
        .map(|(_, name)| format!("{type_name}: no {name} pattern"))
        .collect()
}

/// Every Tier 2 / NavigationView / TabView peer reports each of its patterns.
#[test]
fn every_tier2_peer_reports_its_patterns() {
    let failures: Vec<String> = PEERS
        .iter()
        .flat_map(|(type_name, patterns)| missing_patterns(type_name, patterns))
        .collect();
    assert!(failures.is_empty(), "peer pattern failures:\n{}", failures.join("\n"));
}

/// Invoke is reported by every button-family peer, and not by toggle-family peers (WinUI's
/// ToggleButtonAutomationPeer answers Toggle, not Invoke).
#[test]
fn invoke_and_toggle_are_distinct_families() {
    for type_name in ["Microsoft.UI.Xaml.Controls.Primitives.ToggleButton", "Microsoft.UI.Xaml.Controls.CheckBox"] {
        let control = activate(type_name).expect("activates");
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&control).expect("peer");
        assert!(
            matches!(AutomationPeer::get_pattern(&peer, PATTERN_INVOKE), Ok(None)),
            "{type_name} has no Invoke pattern"
        );
    }
}

/// RangeValue peers are not Selection peers, and Selection peers are not RangeValue peers.
#[test]
fn range_value_and_selection_are_distinct_families() {
    for (type_name, absent) in [
        ("Microsoft.UI.Xaml.Controls.Slider", PATTERN_SELECTION),
        ("Microsoft.UI.Xaml.Controls.ListView", PATTERN_RANGE_VALUE),
    ] {
        let control = activate(type_name).expect("activates");
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&control).expect("peer");
        assert!(matches!(AutomationPeer::get_pattern(&peer, absent), Ok(None)), "{type_name}: pattern {absent} absent");
    }
}

/// `ProgressRingAutomationPeer::GetPatternCore` (ProgressRingAutomationPeer.cpp:18-33): RangeValue
/// only while the ring is determinate (`IsIndeterminate` defaults to true).
#[test]
fn progress_ring_reports_range_value_only_when_determinate() {
    let ring = activate("Microsoft.UI.Xaml.Controls.ProgressRing").expect("activates");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&ring).expect("peer");
    assert!(matches!(AutomationPeer::get_pattern(&peer, PATTERN_RANGE_VALUE), Ok(None)), "indeterminate: no RangeValue");
    uno_element::range::ProgressRing::set_is_indeterminate(&ring, false).expect("IsIndeterminate");
    assert!(matches!(AutomationPeer::get_pattern(&peer, PATTERN_RANGE_VALUE), Ok(Some(_))), "determinate: RangeValue");
}

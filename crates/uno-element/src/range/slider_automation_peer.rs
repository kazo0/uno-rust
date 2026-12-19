//! `Microsoft.UI.Xaml.Automation.Peers.SliderAutomationPeer`: the peer `Slider.
//! OnCreateAutomationPeer` returns, with the RangeValue pattern (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SliderAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/SliderAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.SliderAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleSlider.cs
//!
//! Derives from `RangeBaseAutomationPeer`, which supplies the RangeValue pattern (value, range,
//! changes, `IsReadOnly` = not enabled, validated `SetValue`). `GetClassNameCore` is `"Slider"`
//! (:59-67), the control type `Slider` (:69-73), the clickable point NaN, NaN (:75-80) and the
//! orientation the owner's `Orientation` (:82-104). `ChildIsAcceptable` (:109-141) also rejects
//! the `HorizontalTemplate`/`VerticalTemplate` part when it is not `Visible`; Visibility has two
//! values, so that is the element peer's own collapsed check and needs no override (the
//! `scroll_bar_automation_peer.rs` precedent). The constructor needs an owner, so the type is not
//! registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_SLIDERAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};
use uno_types::Point;

use crate::automation::{AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};
use crate::range::slider::Slider;
use crate::scrolling::RangeBaseAutomationPeer;

/// `AutomationControlType.Slider`.
const CONTROL_TYPE_SLIDER: i64 = 15;
/// `AutomationOrientation.Horizontal` / `Vertical`.
const AUTOMATION_ORIENTATION_HORIZONTAL: i64 = 1;
const AUTOMATION_ORIENTATION_VERTICAL: i64 = 2;
/// `Orientation.Horizontal`.
const ORIENTATION_HORIZONTAL: i64 = 1;

static SLIDER_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(|_| Ok("Slider".to_owned())),
    get_automation_control_type_core: Some(|_| Ok(CONTROL_TYPE_SLIDER)),
    get_clickable_point_core: Some(|_| Ok(Point { x: f64::NAN, y: f64::NAN })),
    get_orientation_core: Some(get_orientation_core),
    ..AutomationPeerOverrides::NONE
};

static SLIDER_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SLIDERAUTOMATIONPEER),
    base: Some(RangeBaseAutomationPeer::class_vtable()),
    overrides: Some(&SLIDER_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetOrientationCore` (:82-104).
fn get_orientation_core(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let horizontal = Slider::orientation(&*FrameworkElementAutomationPeer::owner(peer)?) == ORIENTATION_HORIZONTAL;
    Ok(if horizontal { AUTOMATION_ORIENTATION_HORIZONTAL } else { AUTOMATION_ORIENTATION_VERTICAL })
}

/// `Slider::OnCreateAutomationPeer` (Slider_Partial.cpp:690-724).
pub(super) fn on_create_automation_peer(slider: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(slider, &SLIDER_AUTOMATION_PEER_VTABLE))
}

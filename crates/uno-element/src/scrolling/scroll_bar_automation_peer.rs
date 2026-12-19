//! `Microsoft.UI.Xaml.Automation.Peers.ScrollBarAutomationPeer`: the peer `ScrollBar.
//! OnCreateAutomationPeer` returns (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollBarAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ScrollBarAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ScrollBarAutomationPeer
//!
//! Derives from `RangeBaseAutomationPeer` (RangeValue pattern). `GetClassNameCore` is
//! `"ScrollBar"` (:60-68), the control type `ScrollBar` (:70-74), the clickable point NaN, NaN
//! (:76-81), the orientation follows the owner's `Orientation` (:83-105), `IsContentElement` is
//! false (:107-116; `IsControlElement` keeps the element peer's rule), and `GetNameCore` falls
//! back to the `UIA_SCROLLBAR_HORIZONTAL`/`UIA_SCROLLBAR_VERTICAL` resources ("Horizontal",
//! "Vertical", Microsoft.UI.Xaml.Common.rc:129-130) when the element has no name (:154-183).
//!
//! `ChildIsAcceptable` (:120-152) also rejects the `HorizontalRoot`/`VerticalRoot` part when it
//! is not `Visible`; Visibility has two values, so that is the element peer's own collapsed
//! check (`framework_element_automation_peer.rs`) and needs no override. The constructor needs an
//! owner, so the type is not registered for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_SCROLLBARAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};
use uno_types::Point;

use crate::automation::{AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};
use crate::scrolling::range_base_automation_peer::RangeBaseAutomationPeer;
use crate::scrolling::scroll_bar::ScrollBar;

/// `AutomationControlType.ScrollBar`.
const CONTROL_TYPE_SCROLL_BAR: i64 = 14;
/// `AutomationOrientation.Horizontal` / `Vertical`.
const AUTOMATION_ORIENTATION_HORIZONTAL: i64 = 1;
const AUTOMATION_ORIENTATION_VERTICAL: i64 = 2;
/// `Orientation.Horizontal`.
const ORIENTATION_HORIZONTAL: i64 = 1;

static SCROLL_BAR_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_clickable_point_core: Some(get_clickable_point_core),
    get_orientation_core: Some(get_orientation_core),
    is_content_element_core: Some(is_content_element_core),
    get_name_core: Some(get_name_core),
    ..AutomationPeerOverrides::NONE
};

static SCROLL_BAR_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCROLLBARAUTOMATIONPEER),
    base: Some(RangeBaseAutomationPeer::class_vtable()),
    overrides: Some(&SCROLL_BAR_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn is_horizontal(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(ScrollBar::orientation(&*FrameworkElementAutomationPeer::owner(peer)?) == ORIENTATION_HORIZONTAL)
}

/// `GetClassNameCore` (ScrollBarAutomationPeer_Partial.cpp:60-68).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ScrollBar".to_owned())
}

/// `GetAutomationControlTypeCore` (:70-74).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_SCROLL_BAR)
}

/// `GetClickablePointCore` (:76-81): a ScrollBar has no single clickable point.
fn get_clickable_point_core(_peer: &Strong<DependencyObject>) -> AutomationResult<Point> {
    Ok(Point { x: f64::NAN, y: f64::NAN })
}

/// `GetOrientationCore` (:83-105).
fn get_orientation_core(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(if is_horizontal(peer)? { AUTOMATION_ORIENTATION_HORIZONTAL } else { AUTOMATION_ORIENTATION_VERTICAL })
}

/// `IsContentElementCore` (:107-116).
fn is_content_element_core(_peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(false)
}

/// `GetNameCore` (:154-183): the element peer's name, else the orientation's resource string.
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    Ok(if is_horizontal(peer)? { "Horizontal" } else { "Vertical" }.to_owned())
}

/// `ScrollBar::OnCreateAutomationPeer` (ScrollBar_Partial.cpp:661-680).
pub(super) fn on_create_automation_peer(scroll_bar: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(scroll_bar, &SCROLL_BAR_AUTOMATION_PEER_VTABLE))
}

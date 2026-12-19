//! `Microsoft.UI.Xaml.Automation.Peers.InfoBarAutomationPeer`: the peer `InfoBar` returns,
//! reporting `StatusBar` and the opened/closed notification events (CTRL-02, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBarAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/InfoBarAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.InfoBarAutomationPeer
//!
//! `GetAutomationControlTypeCore` is `AutomationControlType.StatusBar` (:14-17) and
//! `GetClassNameCore` is `"InfoBar"` (:19-22). `RaiseOpenedEvent` (:24-31) and `RaiseClosedEvent`
//! (:33-43) raise `RaiseNotificationEvent(AutomationNotificationKind.Other, processing,
//! displayString, activityId)` with `GetProcessingForSeverity` (:45-56) choosing
//! `ImportantAll` for `Error`/`Warning` and `CurrentThenMostRecent` otherwise. The automation
//! event sink carries no notification payload yet (no `RaiseNotificationEvent` slot), so the
//! notification is raised as a bare `AutomationEvents.Notification` event when a listener exists;
//! the display string and processing are computed and passed by the InfoBar as WinUI does.
//! Like the other owner-bound peers, the type is not registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_INFOBARAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::layout_controls::info_bar::{INFO_BAR_SEVERITY_ERROR, INFO_BAR_SEVERITY_WARNING};

/// `AutomationControlType.StatusBar`.
const CONTROL_TYPE_STATUS_BAR: i64 = 17;
/// `AutomationEvents.Notification`.
pub const EVENT_NOTIFICATION: i64 = 30;
/// `AutomationNotificationProcessing.ImportantAll`.
pub const NOTIFICATION_IMPORTANT_ALL: i64 = 0;
/// `AutomationNotificationProcessing.CurrentThenMostRecent`.
pub const NOTIFICATION_CURRENT_THEN_MOST_RECENT: i64 = 4;

static INFO_BAR_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_class_name_core: Some(get_class_name_core),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static INFO_BAR_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INFOBARAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&INFO_BAR_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetAutomationControlTypeCore` (InfoBarAutomationPeer.cpp:14-17).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_STATUS_BAR)
}

/// `GetClassNameCore` (:19-22).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("InfoBar".to_owned())
}

/// `GetProcessingForSeverity` (:45-56): `ImportantAll` for error and warning, else
/// `CurrentThenMostRecent`.
pub fn processing_for_severity(severity: i64) -> i64 {
    if severity == INFO_BAR_SEVERITY_ERROR || severity == INFO_BAR_SEVERITY_WARNING {
        NOTIFICATION_IMPORTANT_ALL
    } else {
        NOTIFICATION_CURRENT_THEN_MOST_RECENT
    }
}

fn raise_notification(peer: &Strong<DependencyObject>) {
    if AutomationPeer::listener_exists(EVENT_NOTIFICATION) {
        AutomationPeer::raise_automation_event(peer, EVENT_NOTIFICATION);
    }
}

/// Entry points for `InfoBarAutomationPeer`.
pub struct InfoBarAutomationPeer;

impl InfoBarAutomationPeer {
    /// Creates the peer for `info_bar` (`InfoBar::OnCreateAutomationPeer`, InfoBar.cpp:30-33).
    pub fn create(info_bar: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_with_vtable(info_bar, &INFO_BAR_AUTOMATION_PEER_VTABLE)
    }

    /// `RaiseOpenedEvent` (:24-31): the notification when the bar becomes visible.
    pub fn raise_opened_event(
        peer: &Strong<DependencyObject>,
        severity: i64,
        _display_string: &str,
    ) {
        let _processing = processing_for_severity(severity);
        raise_notification(peer);
    }

    /// `RaiseClosedEvent` (:33-43): the notification when the bar closes.
    pub fn raise_closed_event(
        peer: &Strong<DependencyObject>,
        severity: i64,
        _display_string: &str,
    ) {
        let _processing = processing_for_severity(severity);
        raise_notification(peer);
    }
}

/// `InfoBar::OnCreateAutomationPeer` (InfoBar.cpp:30-33).
pub(super) fn on_create_automation_peer(
    info_bar: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(InfoBarAutomationPeer::create(info_bar))
}

//! `Microsoft.UI.Xaml.Controls.InfoBar`: the inline notification bar with severities, an icon,
//! a close button, an action button and closing events (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBar.cpp
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBarAutomationPeer.cpp
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBar.idl
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/InfoBar/InfoBar.cs
//! Implements: Microsoft.UI.Xaml.Controls.InfoBar
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_InfoBar.cs
//!
//! **Template.** `OnApplyTemplate` (InfoBar.cpp:35-75) hooks the `CloseButton` part's `Click`
//! (raising `CloseButtonClick`, setting `IsOpen` false with reason `CloseButton`), gives the
//! close button its localized `AutomationProperties.Name` ("Close") and `ToolTip` ("Close") when
//! unnamed, sets the `StandardIcon` part's automation name from the severity and the bar's
//! localized landmark type ("InfoBar"), then runs `UpdateVisibility(m_notifyOpen, true)`,
//! `UpdateSeverity`, `UpdateIcon`, `UpdateIconVisibility`, `UpdateCloseButton`, `UpdateForeground`
//! and `UpdateContentPosition`.
//!
//! **States.** `UpdateVisibility` (:162-208) goes to `InfoBarVisible`/`InfoBarCollapsed` and sets
//! `AutomationProperties.AccessibilityView` to `Control`/`Raw`; `UpdateSeverity` (:210-233) goes
//! to `Informational`/`Success`/`Warning`/`Error`; `UpdateIconVisibility` (:248-251) to
//! `StandardIconVisible`/`UserIconVisible`/`NoIconVisible`; `UpdateCloseButton` (:253-257) to
//! `CloseButtonVisible`/`CloseButtonCollapsed`; `UpdateForeground` (:263-267) to
//! `ForegroundNotSet`/`ForegroundSet`; `UpdateContentPosition` (:269-275) to
//! `BannerContent`/`NoBannerContent`.
//!
//! **Closing.** `OnIsOpenPropertyChanged` (:111-124) resets the close reason to `Programmatic`
//! and shows the bar when opening; when closing it runs `RaiseClosingEvent` (:84-102), which
//! raises `Closing` with a cancelable `InfoBarClosingEventArgs` (`Reason` read-only) and, if a
//! handler sets `Cancel`, restores `IsOpen` to true; otherwise it updates visibility and raises
//! `Closed` with `InfoBarClosedEventArgs` (:104-109). `CloseButtonClick` raises before the
//! reason is set and `IsOpen` cleared (:77-82).
//!
//! **Icon.** `UpdateIcon` (:235-246) fills `InfoBarTemplateSettings.IconElement` from
//! `IconSource` through `IconSource::CreateIconElement` (`SharedHelpers::MakeIconElementFrom`).
//! The notification display strings of `InfoBarAutomationPeer` are built from the severity icon
//! name, title and message (`SR_InfoBarOpenedNotification` "%1!s! %2!s! %3!s!", en-GB
//! Resources.resw).

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_INFOBAR_CLOSEBUTTONCLICK, EVENT_INFOBAR_CLOSED,
    EVENT_INFOBAR_CLOSING, PROP_CONTROL_FOREGROUND, PROP_INFOBAR_ACTIONBUTTON,
    PROP_INFOBAR_CLOSEBUTTONCOMMAND, PROP_INFOBAR_CLOSEBUTTONCOMMANDPARAMETER,
    PROP_INFOBAR_CLOSEBUTTONSTYLE, PROP_INFOBAR_CONTENT, PROP_INFOBAR_CONTENTTEMPLATE,
    PROP_INFOBAR_ICONSOURCE, PROP_INFOBAR_ISCLOSABLE, PROP_INFOBAR_ISICONVISIBLE,
    PROP_INFOBAR_ISOPEN, PROP_INFOBAR_MESSAGE, PROP_INFOBAR_SEVERITY, PROP_INFOBAR_TEMPLATESETTINGS,
    PROP_INFOBAR_TITLE, TYPE_INFOBARAUTOMATIONPEER, TYPE_INFOBAR,
};
use uno_props::events::{
    self, EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn,
};
use uno_props::namescope;
use uno_props::{ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, Value};

use crate::automation::automation_properties::{self, ACCESSIBILITY_VIEW_CONTROL, ACCESSIBILITY_VIEW_RAW};
use crate::automation::automation_event_sink::EVENT_NOTIFICATION;
use crate::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use crate::content_control::ContentControl;
use crate::control::{
    CONTROL_VTABLE, Control, ControlData, control_drain_class_data, create_control_with,
};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::icons::icon_source::IconSource;
use crate::layout_controls::info_bar_automation_peer::{self, InfoBarAutomationPeer};
use crate::layout_controls::info_bar_template_settings::InfoBarTemplateSettings;
use crate::tool_tip::ToolTip;
use crate::visual_state_manager::VisualStateManager;

/// `InfoBarSeverity` (API-model values).
pub const INFO_BAR_SEVERITY_INFORMATIONAL: i64 = 0;
pub const INFO_BAR_SEVERITY_SUCCESS: i64 = 1;
pub const INFO_BAR_SEVERITY_WARNING: i64 = 2;
pub const INFO_BAR_SEVERITY_ERROR: i64 = 3;

/// `InfoBarCloseReason` (API-model values).
pub const INFO_BAR_CLOSE_REASON_CLOSE_BUTTON: i64 = 0;
pub const INFO_BAR_CLOSE_REASON_PROGRAMMATIC: i64 = 1;

/// Template part names (`c_closeButtonName`, `c_iconTextBlockName`, InfoBar.cpp:15-16).
const CLOSE_BUTTON: &str = "CloseButton";
const STANDARD_ICON: &str = "StandardIcon";

/// Localized strings (`src/controls/dev/InfoBar/Strings/en-GB/Resources.resw`).
const CLOSE_BUTTON_NAME: &str = "Close";
const CLOSE_BUTTON_TOOLTIP: &str = "Close";
const CUSTOM_LANDMARK_NAME: &str = "InfoBar";
const CLOSED_NOTIFICATION: &str = "InfoBar dismissed";
const ICON_SEVERITY_NAMES: [&str; 4] = [
    "Informational icon",
    "Success icon",
    "Warning icon",
    "Error icon",
];

pub(crate) static INFO_BAR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INFOBAR),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_info_bar),
    on_property_changed: Some(info_bar_property_changed),
    drain_class_data: Some(info_bar_drain_class_data),
    on_apply_template: Some(info_bar_on_apply_template),
    default_value: Some(info_bar_default_value),
    on_create_automation_peer: Some(info_bar_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

#[derive(Default)]
struct InfoBarData {
    apply_template_called: bool,
    notify_open: bool,
    is_visible: bool,
    last_close_reason: i64,
    close_button: Option<Strong<DependencyObject>>,
    close_button_token: Option<HandlerToken>,
}

fn with_data_mut<R>(
    info_bar: &DependencyObject,
    f: impl FnOnce(&mut InfoBarData) -> R,
) -> Option<R> {
    info_bar
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<InfoBarData>())
                .map(f)
        })
        .flatten()
}

fn with_data<R>(info_bar: &DependencyObject, f: impl FnOnce(&InfoBarData) -> R) -> Option<R> {
    info_bar
        .class_data::<ControlData, _>(|data| {
            data.extra
                .as_ref()
                .and_then(|extra| extra.downcast_ref::<InfoBarData>())
                .map(f)
        })
        .flatten()
}

fn prop_bool(info_bar: &DependencyObject, property: u32, default: bool) -> bool {
    match info_bar.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn prop_enum(info_bar: &DependencyObject, property: u32, default: i64) -> i64 {
    match info_bar.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => default,
    }
}

fn prop_string(info_bar: &DependencyObject, property: u32) -> String {
    match info_bar.get_value(PropertyIndex(property)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

fn create_info_bar(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_control_with(type_index, &INFO_BAR_VTABLE);
    object.class_data_mut::<ControlData, _>(|data| data.extra = Some(Box::new(InfoBarData::default())));
    // `InfoBar::InfoBar` (InfoBar.cpp:19-28): TemplateSettings is created with the control.
    let settings = InfoBarTemplateSettings::create();
    let _ = object.set_value_internal(
        PropertyIndex(PROP_INFOBAR_TEMPLATESETTINGS),
        Value::Object(settings),
    );
    object
}

/// `IsOpen` false, `Severity` Informational, `IsIconVisible`/`IsClosable` true (InfoBar.idl).
fn info_bar_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_INFOBAR_ISOPEN => Some(Value::Bool(false)),
        PROP_INFOBAR_SEVERITY => Some(Value::Enum(INFO_BAR_SEVERITY_INFORMATIONAL)),
        PROP_INFOBAR_ISICONVISIBLE | PROP_INFOBAR_ISCLOSABLE => Some(Value::Bool(true)),
        _ => None,
    }
}

fn info_bar_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    control_drain_class_data(object, out);
    let extra = object
        .class_data_mut::<ControlData, _>(|data| data.extra.take())
        .flatten();
    let Some(Ok(data)) = extra.map(|extra| extra.downcast::<InfoBarData>()) else {
        return;
    };
    if let Some(button) = data.close_button {
        out.push(button);
    }
}

fn info_bar_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = INFO_BAR_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(info_bar) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_INFOBAR_ISOPEN => on_is_open_property_changed(&info_bar),
        PROP_INFOBAR_TITLE | PROP_INFOBAR_MESSAGE | PROP_INFOBAR_ACTIONBUTTON => {
            update_content_position(&info_bar)
        }
        PROP_INFOBAR_SEVERITY => update_severity(&info_bar),
        PROP_INFOBAR_ICONSOURCE => {
            update_icon(&info_bar);
            update_icon_visibility(&info_bar);
        }
        PROP_INFOBAR_ISICONVISIBLE => update_icon_visibility(&info_bar),
        PROP_INFOBAR_ISCLOSABLE => update_close_button(&info_bar),
        PROP_CONTROL_FOREGROUND => update_foreground(&info_bar),
        _ => {}
    }
}

fn info_bar_on_apply_template(control: &Strong<DependencyObject>) {
    // `InfoBar::OnApplyTemplate` (InfoBar.cpp:35-75).
    with_data_mut(control, |data| data.apply_template_called = true);

    if let Some((old_button, old_token)) = with_data_mut(control, |data| {
        (data.close_button.take(), data.close_button_token.take())
    })
    .and_then(|(button, token)| Some((button?, token?)))
    {
        remove_handler_record(&old_button, old_token);
    }

    if let Some(close_button) = Control::get_template_child(control, CLOSE_BUTTON) {
        let token = add_handler_record(
            &close_button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            on_close_button_click,
            std::ptr::null_mut(),
            None,
            false,
        );
        if automation_properties::get_name(&close_button).is_empty() {
            let _ = automation_properties::set_name(&close_button, CLOSE_BUTTON_NAME);
        }
        // The close button's tooltip ("Close").
        let tooltip = ToolTip::create();
        let _ = ContentControl::set_content(&tooltip, Value::Str(CLOSE_BUTTON_TOOLTIP.into()));
        let _ = crate::tool_tip_service::set_tool_tip(&close_button, Value::Object(tooltip));
        with_data_mut(control, |data| {
            data.close_button = Some(close_button);
            data.close_button_token = Some(token);
        });
    }

    if let Some(icon_text_block) = Control::get_template_child(control, STANDARD_ICON) {
        let severity = prop_enum(control, PROP_INFOBAR_SEVERITY, INFO_BAR_SEVERITY_INFORMATIONAL);
        let _ = automation_properties::set_name(&icon_text_block, icon_severity_name(severity));
    }

    let _ = automation_properties::set_localized_landmark_type(control, CUSTOM_LANDMARK_NAME);

    let (notify, _) = with_data(control, |data| data.notify_open).map_or((false, false), |notify| (notify, false));
    update_visibility(control, notify, true);
    with_data_mut(control, |data| data.notify_open = false);

    update_severity(control);
    update_icon(control);
    update_icon_visibility(control);
    update_close_button(control);
    update_foreground(control);
    update_content_position(control);
}

fn icon_severity_name(severity: i64) -> &'static str {
    ICON_SEVERITY_NAMES[severity.clamp(0, 3) as usize]
}

extern "C" fn on_close_button_click(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    // `InfoBar::OnCloseButtonClick` (InfoBar.cpp:77-82): the sender is the templated button.
    let Some(info_bar) = namescope::templated_parent(sender).filter(|parent| is_info_bar(parent)) else {
        return;
    };
    raise_info_bar_event(&info_bar, EVENT_INFOBAR_CLOSEBUTTONCLICK);
    with_data_mut(&info_bar, |data| data.last_close_reason = INFO_BAR_CLOSE_REASON_CLOSE_BUTTON);
    let _ = info_bar.set_value(PropertyIndex(PROP_INFOBAR_ISOPEN), Value::Bool(false));
}

fn is_info_bar(object: &DependencyObject) -> bool {
    object.type_index() == TypeIndex(TYPE_INFOBAR)
}

fn raise_info_bar_event(info_bar: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(info_bar.clone()));
    events::raise_direct_event(info_bar, EventIndex(event), &mut args);
}

/// `InfoBarClosingEventArgs`: the payload of `Closing` (`Cancel` is writable; `Reason` is
/// read-only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InfoBarClosingEventArgs {
    reason: i64,
    cancel: bool,
}

impl InfoBarClosingEventArgs {
    /// Fresh args with `reason` and `Cancel` false.
    pub fn new(reason: InfoBarCloseReason) -> Self {
        Self {
            reason: reason as i64,
            cancel: false,
        }
    }

    /// `InfoBarClosingEventArgs.Reason`.
    pub fn reason(&self) -> InfoBarCloseReason {
        InfoBarCloseReason::from_i64(self.reason)
    }

    /// `InfoBarClosingEventArgs.Cancel`.
    pub fn cancel(&self) -> bool {
        self.cancel
    }

    /// Sets `InfoBarClosingEventArgs.Cancel`; `true` keeps the bar open.
    pub fn set_cancel(&mut self, cancel: bool) {
        self.cancel = cancel;
    }
}

/// `InfoBarClosedEventArgs`: the payload of `Closed` (`Reason` is read-only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InfoBarClosedEventArgs {
    reason: i64,
}

impl InfoBarClosedEventArgs {
    /// Fresh args with `reason`.
    pub fn new(reason: InfoBarCloseReason) -> Self {
        Self {
            reason: reason as i64,
        }
    }

    /// `InfoBarClosedEventArgs.Reason`.
    pub fn reason(&self) -> InfoBarCloseReason {
        InfoBarCloseReason::from_i64(self.reason)
    }
}

/// `InfoBarCloseReason` (API-model values).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InfoBarCloseReason {
    #[default]
    CloseButton = 0,
    Programmatic = 1,
}

impl InfoBarCloseReason {
    fn from_i64(value: i64) -> Self {
        match value {
            0 => Self::CloseButton,
            _ => Self::Programmatic,
        }
    }
}

/// `InfoBarSeverity` (API-model values).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InfoBarSeverity {
    #[default]
    Informational = 0,
    Success = 1,
    Warning = 2,
    Error = 3,
}

impl InfoBarSeverity {
    fn from_i64(value: i64) -> Self {
        match value {
            1 => Self::Success,
            2 => Self::Warning,
            3 => Self::Error,
            _ => Self::Informational,
        }
    }
}

/// `InfoBar::RaiseClosingEvent` (InfoBar.cpp:84-102).
fn raise_closing_event(info_bar: &Strong<DependencyObject>) {
    let reason = with_data(info_bar, |data| data.last_close_reason)
        .unwrap_or(INFO_BAR_CLOSE_REASON_PROGRAMMATIC);
    let reason = InfoBarCloseReason::from_i64(reason);
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(info_bar.clone()));
    args.set_payload(InfoBarClosingEventArgs::new(reason));
    events::raise_direct_event(info_bar, EventIndex(EVENT_INFOBAR_CLOSING), &mut args);
    let cancelled = args
        .payload::<InfoBarClosingEventArgs>()
        .is_some_and(InfoBarClosingEventArgs::cancel);
    if !cancelled {
        update_visibility(info_bar, true, true);
        let mut closed = RoutedEventArgs::new();
        closed.set_original_source(Some(info_bar.clone()));
        closed.set_payload(InfoBarClosedEventArgs::new(reason));
        events::raise_direct_event(info_bar, EventIndex(EVENT_INFOBAR_CLOSED), &mut closed);
    } else {
        // The developer changed Cancel to true: revert IsOpen to true.
        let _ = info_bar.set_value(PropertyIndex(PROP_INFOBAR_ISOPEN), Value::Bool(true));
    }
}

/// `InfoBar::OnIsOpenPropertyChanged` (InfoBar.cpp:111-124).
fn on_is_open_property_changed(info_bar: &Strong<DependencyObject>) {
    if prop_bool(info_bar, PROP_INFOBAR_ISOPEN, false) {
        with_data_mut(info_bar, |data| data.last_close_reason = INFO_BAR_CLOSE_REASON_PROGRAMMATIC);
        update_visibility(info_bar, true, true);
    } else {
        raise_closing_event(info_bar);
    }
}

/// `InfoBar::UpdateVisibility` (InfoBar.cpp:162-208).
fn update_visibility(info_bar: &Strong<DependencyObject>, notify: bool, force: bool) {
    let apply_template_called = with_data(info_bar, |data| data.apply_template_called).unwrap_or(false);
    if !apply_template_called {
        // ApplyTemplate has not run yet: the update repeats from OnApplyTemplate.
        with_data_mut(info_bar, |data| data.notify_open = true);
        return;
    }
    let is_open = prop_bool(info_bar, PROP_INFOBAR_ISOPEN, false);
    let is_visible = with_data(info_bar, |data| data.is_visible).unwrap_or(false);
    if !(force || is_open != is_visible) {
        return;
    }
    let peer = if notify && AutomationPeer::listener_exists(EVENT_NOTIFICATION) {
        FrameworkElementAutomationPeer::from_element(info_bar)
            .filter(|peer| peer.type_index() == TypeIndex(TYPE_INFOBARAUTOMATIONPEER))
    } else {
        None
    };
    if is_open {
        if let Some(peer) = &peer {
            let severity = prop_enum(info_bar, PROP_INFOBAR_SEVERITY, INFO_BAR_SEVERITY_INFORMATIONAL);
            #[cfg(test)]
            MESSAGE_BUILDS.set(MESSAGE_BUILDS.get() + 1);
            let notification = format!(
                "{} {} {}",
                icon_severity_name(severity),
                prop_string(info_bar, PROP_INFOBAR_TITLE),
                prop_string(info_bar, PROP_INFOBAR_MESSAGE)
            );
            InfoBarAutomationPeer::raise_opened_event(peer, severity, &notification);
        }
        VisualStateManager::go_to_state(info_bar, "InfoBarVisible", false);
        let _ = automation_properties::set_accessibility_view(info_bar, ACCESSIBILITY_VIEW_CONTROL);
        with_data_mut(info_bar, |data| data.is_visible = true);
    } else {
        if let Some(peer) = &peer {
            let severity = prop_enum(info_bar, PROP_INFOBAR_SEVERITY, INFO_BAR_SEVERITY_INFORMATIONAL);
            InfoBarAutomationPeer::raise_closed_event(peer, severity, CLOSED_NOTIFICATION);
        }
        VisualStateManager::go_to_state(info_bar, "InfoBarCollapsed", false);
        let _ = automation_properties::set_accessibility_view(info_bar, ACCESSIBILITY_VIEW_RAW);
        with_data_mut(info_bar, |data| data.is_visible = false);
    }
}

/// `InfoBar::UpdateSeverity` (InfoBar.cpp:210-233).
fn update_severity(info_bar: &Strong<DependencyObject>) {
    let severity = prop_enum(info_bar, PROP_INFOBAR_SEVERITY, INFO_BAR_SEVERITY_INFORMATIONAL);
    let state = match InfoBarSeverity::from_i64(severity) {
        InfoBarSeverity::Success => "Success",
        InfoBarSeverity::Warning => "Warning",
        InfoBarSeverity::Error => "Error",
        InfoBarSeverity::Informational => "Informational",
    };
    if let Some(icon_text_block) = Control::get_template_child(info_bar, STANDARD_ICON) {
        let _ = automation_properties::set_name(&icon_text_block, icon_severity_name(severity));
    }
    VisualStateManager::go_to_state(info_bar, state, false);
}

/// `InfoBar::UpdateIcon` (InfoBar.cpp:235-246).
fn update_icon(info_bar: &Strong<DependencyObject>) {
    let Value::Object(settings) =
        info_bar.get_value(PropertyIndex(PROP_INFOBAR_TEMPLATESETTINGS))
    else {
        return;
    };
    let icon = match info_bar.get_value(PropertyIndex(PROP_INFOBAR_ICONSOURCE)) {
        Value::Object(source) => IconSource::create_icon_element(&source),
        _ => None,
    };
    let _ = InfoBarTemplateSettings::set_icon_element(&settings, icon.as_ref());
}

/// `InfoBar::UpdateIconVisibility` (InfoBar.cpp:248-251).
fn update_icon_visibility(info_bar: &Strong<DependencyObject>) {
    let is_icon_visible = prop_bool(info_bar, PROP_INFOBAR_ISICONVISIBLE, true);
    let has_source = matches!(
        info_bar.get_value(PropertyIndex(PROP_INFOBAR_ICONSOURCE)),
        Value::Object(_)
    );
    let state = if is_icon_visible {
        if has_source { "UserIconVisible" } else { "StandardIconVisible" }
    } else {
        "NoIconVisible"
    };
    VisualStateManager::go_to_state(info_bar, state, false);
}

/// `InfoBar::UpdateCloseButton` (InfoBar.cpp:253-257).
fn update_close_button(info_bar: &Strong<DependencyObject>) {
    let state = if prop_bool(info_bar, PROP_INFOBAR_ISCLOSABLE, true) {
        "CloseButtonVisible"
    } else {
        "CloseButtonCollapsed"
    };
    VisualStateManager::go_to_state(info_bar, state, false);
}

/// `InfoBar::UpdateForeground` (InfoBar.cpp:263-267): `ForegroundSet` when `Foreground` has a
/// local value, else `ForegroundNotSet`.
fn update_foreground(info_bar: &Strong<DependencyObject>) {
    let state = if info_bar.read_local_value(PropertyIndex(PROP_CONTROL_FOREGROUND)) == LocalValue::Unset {
        "ForegroundNotSet"
    } else {
        "ForegroundSet"
    };
    VisualStateManager::go_to_state(info_bar, state, false);
}

/// `InfoBar::UpdateContentPosition` (InfoBar.cpp:269-275).
fn update_content_position(info_bar: &Strong<DependencyObject>) {
    let title_empty = prop_string(info_bar, PROP_INFOBAR_TITLE).is_empty();
    let message_empty = prop_string(info_bar, PROP_INFOBAR_MESSAGE).is_empty();
    let no_action = matches!(
        info_bar.get_value(PropertyIndex(PROP_INFOBAR_ACTIONBUTTON)),
        Value::Null
    );
    let state = if title_empty && message_empty && no_action {
        "NoBannerContent"
    } else {
        "BannerContent"
    };
    VisualStateManager::go_to_state(info_bar, state, false);
}

fn add_event_handler(
    info_bar: &Strong<DependencyObject>,
    event: u32,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    events::add_handler_record(info_bar, EventIndex(event), handler, ctx, release, false)
}

/// `InfoBar.CloseButtonClick += handler`.
pub fn add_close_button_click_handler(
    info_bar: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(info_bar, EVENT_INFOBAR_CLOSEBUTTONCLICK, handler, ctx, release)
}

/// `InfoBar.Closing += handler`.
pub fn add_closing_handler(
    info_bar: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(info_bar, EVENT_INFOBAR_CLOSING, handler, ctx, release)
}

/// `InfoBar.Closed += handler`.
pub fn add_closed_handler(
    info_bar: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(info_bar, EVENT_INFOBAR_CLOSED, handler, ctx, release)
}

/// Removes a handler added by one of the `add_*_handler` functions.
pub fn remove_handler(info_bar: &DependencyObject, token: HandlerToken) -> bool {
    events::remove_handler_record(info_bar, token).is_some()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.InfoBar`.
pub struct InfoBar;

impl InfoBar {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &INFO_BAR_VTABLE
    }

    /// Creates a closed `InfoBar` with no title or message.
    pub fn create() -> Strong<DependencyObject> {
        create_info_bar(TypeIndex(TYPE_INFOBAR))
    }

    /// `InfoBar.IsOpen` (default false).
    pub fn is_open(info_bar: &DependencyObject) -> bool {
        prop_bool(info_bar, PROP_INFOBAR_ISOPEN, false)
    }

    /// Sets `InfoBar.IsOpen`.
    pub fn set_is_open(info_bar: &DependencyObject, open: bool) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_ISOPEN), Value::Bool(open))
    }

    /// `InfoBar.Severity` (default `Informational`).
    pub fn severity(info_bar: &DependencyObject) -> InfoBarSeverity {
        InfoBarSeverity::from_i64(prop_enum(info_bar, PROP_INFOBAR_SEVERITY, INFO_BAR_SEVERITY_INFORMATIONAL))
    }

    /// Sets `InfoBar.Severity`.
    pub fn set_severity(
        info_bar: &DependencyObject,
        severity: InfoBarSeverity,
    ) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_SEVERITY), Value::Enum(severity as i64))
    }

    /// `InfoBar.Title`.
    pub fn title(info_bar: &DependencyObject) -> String {
        prop_string(info_bar, PROP_INFOBAR_TITLE)
    }

    /// Sets `InfoBar.Title`.
    pub fn set_title(info_bar: &DependencyObject, title: &str) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_TITLE), Value::Str(title.into()))
    }

    /// `InfoBar.Message`.
    pub fn message(info_bar: &DependencyObject) -> String {
        prop_string(info_bar, PROP_INFOBAR_MESSAGE)
    }

    /// Sets `InfoBar.Message`.
    pub fn set_message(info_bar: &DependencyObject, message: &str) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_MESSAGE), Value::Str(message.into()))
    }

    /// `InfoBar.IconSource`.
    pub fn icon_source(info_bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match info_bar.get_value(PropertyIndex(PROP_INFOBAR_ICONSOURCE)) {
            Value::Object(source) => Some(source),
            _ => None,
        }
    }

    /// Sets `InfoBar.IconSource`.
    pub fn set_icon_source(
        info_bar: &DependencyObject,
        source: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        info_bar.set_value(
            PropertyIndex(PROP_INFOBAR_ICONSOURCE),
            source.map_or(Value::Null, |source| Value::Object(source.clone())),
        )
    }

    /// `InfoBar.IsIconVisible` (default true).
    pub fn is_icon_visible(info_bar: &DependencyObject) -> bool {
        prop_bool(info_bar, PROP_INFOBAR_ISICONVISIBLE, true)
    }

    /// Sets `InfoBar.IsIconVisible`.
    pub fn set_is_icon_visible(
        info_bar: &DependencyObject,
        visible: bool,
    ) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_ISICONVISIBLE), Value::Bool(visible))
    }

    /// `InfoBar.IsClosable` (default true).
    pub fn is_closable(info_bar: &DependencyObject) -> bool {
        prop_bool(info_bar, PROP_INFOBAR_ISCLOSABLE, true)
    }

    /// Sets `InfoBar.IsClosable`.
    pub fn set_is_closable(info_bar: &DependencyObject, closable: bool) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_ISCLOSABLE), Value::Bool(closable))
    }

    /// `InfoBar.CloseButtonCommand`.
    pub fn close_button_command(info_bar: &DependencyObject) -> Value {
        info_bar.get_value(PropertyIndex(PROP_INFOBAR_CLOSEBUTTONCOMMAND))
    }

    /// Sets `InfoBar.CloseButtonCommand`.
    pub fn set_close_button_command(
        info_bar: &DependencyObject,
        command: Value,
    ) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_CLOSEBUTTONCOMMAND), command)
    }

    /// `InfoBar.CloseButtonCommandParameter`.
    pub fn close_button_command_parameter(info_bar: &DependencyObject) -> Value {
        info_bar.get_value(PropertyIndex(PROP_INFOBAR_CLOSEBUTTONCOMMANDPARAMETER))
    }

    /// Sets `InfoBar.CloseButtonCommandParameter`.
    pub fn set_close_button_command_parameter(
        info_bar: &DependencyObject,
        parameter: Value,
    ) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_CLOSEBUTTONCOMMANDPARAMETER), parameter)
    }

    /// `InfoBar.CloseButtonStyle`.
    pub fn close_button_style(info_bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match info_bar.get_value(PropertyIndex(PROP_INFOBAR_CLOSEBUTTONSTYLE)) {
            Value::Object(style) => Some(style),
            _ => None,
        }
    }

    /// Sets `InfoBar.CloseButtonStyle`.
    pub fn set_close_button_style(
        info_bar: &DependencyObject,
        style: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        info_bar.set_value(
            PropertyIndex(PROP_INFOBAR_CLOSEBUTTONSTYLE),
            style.map_or(Value::Null, |style| Value::Object(style.clone())),
        )
    }

    /// `InfoBar.ActionButton`.
    pub fn action_button(info_bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match info_bar.get_value(PropertyIndex(PROP_INFOBAR_ACTIONBUTTON)) {
            Value::Object(button) => Some(button),
            _ => None,
        }
    }

    /// Sets `InfoBar.ActionButton`.
    pub fn set_action_button(
        info_bar: &DependencyObject,
        button: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        info_bar.set_value(
            PropertyIndex(PROP_INFOBAR_ACTIONBUTTON),
            button.map_or(Value::Null, |button| Value::Object(button.clone())),
        )
    }

    /// `InfoBar.Content`.
    pub fn content(info_bar: &DependencyObject) -> Value {
        info_bar.get_value(PropertyIndex(PROP_INFOBAR_CONTENT))
    }

    /// Sets `InfoBar.Content`.
    pub fn set_content(info_bar: &DependencyObject, content: Value) -> Result<(), PropertyError> {
        info_bar.set_value(PropertyIndex(PROP_INFOBAR_CONTENT), content)
    }

    /// `InfoBar.ContentTemplate`.
    pub fn content_template(info_bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match info_bar.get_value(PropertyIndex(PROP_INFOBAR_CONTENTTEMPLATE)) {
            Value::Object(template) => Some(template),
            _ => None,
        }
    }

    /// Sets `InfoBar.ContentTemplate`.
    pub fn set_content_template(
        info_bar: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        info_bar.set_value(
            PropertyIndex(PROP_INFOBAR_CONTENTTEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// `InfoBar.TemplateSettings`: the `InfoBarTemplateSettings` created with the control.
    pub fn template_settings(info_bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match info_bar.get_value(PropertyIndex(PROP_INFOBAR_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }
}

#[cfg(test)]
thread_local! {
    static MESSAGE_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn infobar_skips_message_formatting_without_a_listener_even_with_a_cached_peer() {
    use crate::automation::automation_event_sink::{
        register_notification_receiver, unregister_automation_event_sink,
    };
    let bar = InfoBar::create();
    info_bar_on_apply_template(&bar);
    let _peer = FrameworkElementAutomationPeer::from_element(&bar).expect("peer");
    InfoBar::set_is_open(&bar, true).unwrap();
    InfoBar::set_is_open(&bar, false).unwrap();
    assert_eq!(MESSAGE_BUILDS.get(), 0);
    let receiver = register_notification_receiver(|_, _, _| {}, 0);
    InfoBar::set_is_open(&bar, true).unwrap();
    assert_eq!(MESSAGE_BUILDS.get(), 1);
    unregister_automation_event_sink(receiver);
}

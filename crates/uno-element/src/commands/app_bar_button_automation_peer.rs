//! `Microsoft.UI.Xaml.Automation.Peers.AppBarButtonAutomationPeer`: the peer
//! `AppBarButton.OnCreateAutomationPeer` returns, with the Invoke pattern (CTRL-02, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBarButtonAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AppBar/AppBarButton/AppBarButtonAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.AppBarButtonAutomationPeer
//!
//! Derives from `ButtonAutomationPeer` (Invoke). `GetPatternCore` (:62-84) reports
//! `ExpandCollapse` only when the button has a cascading sub-menu helper, which this port does
//! not have (see `app_bar_button.rs`), so it never reports it and otherwise defers to the
//! Button peer. `GetClassNameCore` is `"AppBarButton"` (:87-94); `GetNameCore` (:97-113) is
//! `FrameworkElementAutomationPeer::GetNameCore` (skipping ButtonBase's content fallback), else
//! the `Label`; `GetLocalizedControlTypeCore` is the `UIA_AP_APPBAR_BUTTON` string
//! `"app bar button"` (:116-119, Microsoft.UI.Xaml.Common.rc:177); `GetAcceleratorKeyCore`
//! (:121-136) falls back to the trimmed `KeyboardAcceleratorTextOverride`
//! (`AutomationPeer::GetTrimmedKeyboardAcceleratorTextOverrideStatic`,
//! AutomationPeer_Partial.cpp:1077-1102); `IsKeyboardFocusableCore` (:138-158) uses
//! `AppBarButtonHelpers::IsKeyboardFocusable` inside a CommandBar. The peer holds its owner
//! weakly and is not registered for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_APPBARBUTTONAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use super::{
    CommandBar, CommandBarTemplateSettings, ElementKind, app_bar, app_bar_button_helpers,
    command_bar, element_kind,
};
use crate::automation::{
    AutomationError, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
    automation_properties as ap,
};
use crate::ui_element::is_collapsed;
use crate::buttons::button_automation_peer::BUTTON_AUTOMATION_PEER_VTABLE;

static APP_BAR_BUTTON_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    get_name_core: Some(get_name_core),
    get_position_in_set_core: Some(get_position_in_set_core),
    get_size_of_set_core: Some(get_size_of_set_core),
    get_localized_control_type_core: Some(get_localized_control_type_core),
    get_accelerator_key_core: Some(get_accelerator_key_core),
    is_keyboard_focusable_core: Some(is_keyboard_focusable_core),
    ..AutomationPeerOverrides::NONE
};

static APP_BAR_BUTTON_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARBUTTONAUTOMATIONPEER),
    base: Some(&BUTTON_AUTOMATION_PEER_VTABLE),
    overrides: Some(&APP_BAR_BUTTON_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("AppBarButton".to_owned())
}

enum SetProperty {
    Position,
    Size,
}

/// CommandBar_Partial.cpp:3459-3690. Search the current sets in order. The items
/// owner's templated parent also leads back to the bar from inside its popup.
fn command_set_value(peer: &Strong<DependencyObject>, property: SetProperty) -> AutomationResult<i32> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let Some(bar) = command_bar::find_parent_command_bar_for_element(&owner) else {
        return Ok(-1);
    };
    for primary in [true, false] {
        let commands = if primary {
            CommandBar::dynamic_primary_commands(&bar)
        } else {
            CommandBar::dynamic_secondary_commands(&bar)
        };
        let mut count = 0;
        let mut found = false;
        for command in commands {
            if is_collapsed(&command)
                || !matches!(element_kind(&command), Some(ElementKind::Button | ElementKind::ToggleButton))
            {
                continue;
            }
            count += 1;
            if command.ptr_eq(&owner) {
                if matches!(property, SetProperty::Position) {
                    return Ok(count);
                }
                found = true;
            }
        }
        if found {
            // AppBar caches the template's ExpandButton or MoreButton. Compare
            // each value before writing, as a change can trigger another query.
            if primary && let Some(more) = app_bar::expand_button(&bar)
                && let Some(settings) = CommandBar::command_bar_template_settings(&bar)
                && CommandBarTemplateSettings::effective_overflow_button_visibility(&settings) == 0
            {
                count += 1;
                if ap::get_size_of_set(&more) != count {
                    ap::set_size_of_set(&more, count).map_err(|_| AutomationError::InvalidOperation)?;
                }
                if ap::get_position_in_set(&more) != count {
                    ap::set_position_in_set(&more, count).map_err(|_| AutomationError::InvalidOperation)?;
                }
            }
            return Ok(count);
        }
    }
    Ok(-1)
}

pub(crate) fn get_position_in_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    match FrameworkElementAutomationPeer::get_position_in_set_core(peer)? {
        -1 => command_set_value(peer, SetProperty::Position),
        position => Ok(position),
    }
}

pub(crate) fn get_size_of_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
    match FrameworkElementAutomationPeer::get_size_of_set_core(peer)? {
        -1 => command_set_value(peer, SetProperty::Size),
        size => Ok(size),
    }
}

/// `GetNameCore` shared by both app-bar button peers.
pub(crate) fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(app_bar_button_helpers::label(&owner).unwrap_or_default())
}

fn get_localized_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("app bar button".to_owned())
}

/// `GetTrimmedKeyboardAcceleratorTextOverrideStatic` (AutomationPeer_Partial.cpp:1077-1102):
/// empty when the text is empty or only spaces; otherwise the text with trailing spaces
/// trimmed (WinUI trims the end of the original string, so leading spaces stay).
pub(crate) fn trimmed_keyboard_accelerator_text(text: &str) -> String {
    if text.trim_start_matches(' ').is_empty() {
        String::new()
    } else {
        text.trim_end_matches(' ').to_owned()
    }
}

/// `GetAcceleratorKeyCore` shared by both app-bar button peers.
pub(crate) fn get_accelerator_key_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let key = FrameworkElementAutomationPeer::get_accelerator_key_core(peer)?;
    if !key.is_empty() {
        return Ok(key);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let text = app_bar_button_helpers::keyboard_accelerator_text(&owner).unwrap_or_default();
    Ok(trimmed_keyboard_accelerator_text(&text))
}

/// `IsKeyboardFocusableCore` shared by both app-bar button peers.
pub(crate) fn is_keyboard_focusable_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if super::command_bar::find_parent_command_bar_for_element(&owner).is_some() {
        Ok(app_bar_button_helpers::is_keyboard_focusable(&owner))
    } else {
        FrameworkElementAutomationPeer::is_keyboard_focusable_core(peer)
    }
}

/// `AppBarButton::OnCreateAutomationPeer` (AppBarButton_Partial.cpp:356-376).
pub(crate) fn on_create_automation_peer(button: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(button, &APP_BAR_BUTTON_AUTOMATION_PEER_VTABLE))
}

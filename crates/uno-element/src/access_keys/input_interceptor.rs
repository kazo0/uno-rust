//! The access-key input entry (`AKInputInterceptor`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/InputInterceptor.h
//!
//! `TryProcessInputForAccessKey` is called by `KeyboardInputProcessor.cpp` at :146 (key down
//! and key up, before XAML routes them) and at :674 (before a character reaches
//! `CharacterReceived`). Before display mode is entered, an Alt or menu-key message first asks
//! the tree whether any element has an access key (`DoesTreeContainAKElement`); if none does,
//! Alt behaves as an ordinary key. The message is then evaluated by the mode container and, if
//! it is an access-key message, sent to the scope tree. The message counts as handled when it
//! was invoked or display mode is active, except for Escape and for inputs that force an exit
//! (those flow through to XAML; `ShouldMarkHandled`, InputInterceptor.h:642-656).
//!
//! `ProcessPointerInput` exits display mode on pointer down, up and wheel
//! (InputInterceptor.h:588-601).

use std::rc::Rc;

use super::mode_container::{
    AkInputMessage, VIRTUAL_KEY_ESCAPE, is_left_alt_key, is_menu_key_down,
};
use super::scope_tree;
use super::tree_analyzer;
use crate::content_root::ContentRootState;

/// `AccessKeyExport::IsValid` (AKExport.cpp:54): the export needs a visual tree and a focus
/// manager. The port's content root always owns a focus manager, so a root visual is the
/// visual-tree half.
pub(crate) fn is_valid(root_state: &Rc<ContentRootState>) -> bool {
    root_state.root_visual().is_some()
}

/// Whether display mode is active for this root (`AKModeContainer::GetIsActive`).
pub(crate) fn export_active(root_state: &Rc<ContentRootState>) -> bool {
    root_state.ak_export().borrow().container.is_active()
}

/// `AKInputInterceptor::TryProcessInputForAccessKey` (InputInterceptor.h:557-564): returns
/// whether the message was handled (consumed by the access-key layer).
pub(crate) fn try_process_input_for_access_key(
    root_state: &Rc<ContentRootState>,
    message: &AkInputMessage,
) -> bool {
    if !is_valid(root_state) {
        return false;
    }
    try_process_key_impl(root_state, message)
}

/// `AKInputInterceptor::ProcessPointerInput` (InputInterceptor.h:588-601): a pointer press,
/// release or wheel while display mode is on exits it (hiding the shown scope).
pub(crate) fn process_pointer_input(root_state: &Rc<ContentRootState>) {
    if !is_valid(root_state) {
        return;
    }
    if export_active(root_state) {
        scope_tree::exit_scope(root_state, true);
        scope_tree::set_container_active(root_state, false);
    }
}

/// `AKInputInterceptor::TryProcessKeyImpl` (InputInterceptor.h:604-640).
fn try_process_key_impl(root_state: &Rc<ContentRootState>, message: &AkInputMessage) -> bool {
    // Before entering display mode, verify the tree has at least one access key; otherwise Alt
    // is an ordinary key (InputInterceptor.h:611-625).
    if !export_active(root_state) && (is_left_alt_key(message) || is_menu_key_down(message))
        && !tree_analyzer::does_tree_contain_ak_element(root_state)
    {
        return false;
    }

    let evaluation = {
        let mut export = root_state.ak_export().borrow_mut();
        export.container.evaluate_access_key_mode(message)
    };
    if evaluation.active_changed {
        // `AKOnIsActiveChanged` (AccessKeyManager_partial.cpp:64-88): clear the KeyTips on a
        // mode change, then update the thread-wide display-mode state.
        crate::key_tip_manager::on_access_key_mode_changed(root_state);
        crate::access_key_manager::on_root_active_changed();
    }

    let mut key_processed = false;
    if evaluation.should_evaluate {
        // The character code is the virtual key for key messages and the character itself for
        // `XCP_CHAR` (InputInterceptor.h:635).
        key_processed = scope_tree::process_character(root_state, message.key_code as u16);
    }

    should_mark_handled(root_state, key_processed, message)
}

/// `AKInputInterceptor::ShouldMarkHandled` (InputInterceptor.h:642-656).
fn should_mark_handled(
    root_state: &Rc<ContentRootState>,
    handled: bool,
    message: &AkInputMessage,
) -> bool {
    let (force_quit, is_active) = {
        let export = root_state.ak_export().borrow();
        (
            export.container.should_forcibly_exit_ak_mode(),
            export.container.is_active(),
        )
    };
    // `IsInExcludeList`: an input that forces an exit flows through to XAML.
    let excluded = force_quit;
    !excluded && (handled || is_active) && message.key_code != VIRTUAL_KEY_ESCAPE
}

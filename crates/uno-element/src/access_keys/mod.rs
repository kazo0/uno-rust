//! WinUI access keys (TREE-06): the Alt-driven display mode, scopes, key matching, the three
//! `UIElement` access-key events and the per-root export object.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/Export/AKExport.cpp
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/AKExport.h
//!
//! One file per upstream file: `access_key` (AccessKey.cpp/.h), `mode_container`
//! (ModeContainer.cpp/.h), `input_interceptor` (InputInterceptor.h), `owner`
//! (AccessKeysOwner.h, AccessKeysEvents.h, AccessKeysEvents.Specializations.h), `scope`
//! (Scope.h), `scope_tree` (ScopeTree.h), `scope_builder` (ScopeBuilder.h), `tree_analyzer`
//! (TreeAnalyzer.h, plus the folded `VisualTreeAdapter.h` and `AKCommon.h`) and `parser`
//! (AccessKeysParser.cpp/.h).
//!
//! **Per-root export.** WinUI keeps one `AccessKeyExport` on each `CContentRoot`
//! (`ContentRoot.h:101`); this port stores [`AkExport`] in `ContentRootState::ak_export`. The
//! static `AccessKeyManager` surface lives in `access_key_manager.rs`.
//!
//! **Call sites** (each at the place upstream calls the export):
//!   - `KeyboardInputProcessor.cpp:146, :674` -> `keyboard::process_key_down`,
//!     `process_key_up`, `process_character` (`try_process_input_for_access_key`).
//!   - `PointerInputProcessor.cpp:532, :603, :652` -> `pointer_input::process_pointer`
//!     (`process_pointer_input`).
//!   - `focusmgr.cpp:2138` -> `focus_manager::update_focus_locked` (`update_scope`).
//!   - `uielement.cpp:799` (Visibility), `:1014` (AccessKey), `:1487` (Enter), `:6230`
//!     (IsEnabled), `depends.cpp:1304` (Leave) -> the property-change and tree hooks below.
//!   - `AccessKeyManager_partial.cpp:129, :152, :166` -> `access_key_manager`.
//!   - Window deactivation -> `input_manager::dispatch` (`InputKind::Deactivated`). The pinned
//!     upstream `GetAKExport()` call sites do not include deactivation (the nearest is
//!     `ProcessWindowMove` / `UWPWindowImpl` size change); the plan's must-have requires it.
//!
//! **Borrow discipline (ADR 0003, T-05-48).** No `RefCell` borrow of `ak_export` is held across
//! an access-key event handler: the scope tree updates state in short borrows and raises the
//! snapshotted events after releasing them.

mod access_key;
mod input_interceptor;
mod mode_container;
mod owner;
mod parser;
mod scope;
mod scope_builder;
mod scope_tree;
mod tree_analyzer;

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;

use crate::content_root::{ContentRoot, ContentRootState, root_state_for_element};
use crate::live_tree::is_live_object;

pub use access_key::{AccessKey, MAX_ACCESS_KEY_LENGTH};
pub use owner::{
    AccessKeyDisplayDismissedEventArgs, AccessKeyDisplayRequestedEventArgs, AccessKeyInvokedEventArgs,
};
pub(crate) use mode_container::{
    AkInputMessage, ModeContainer, message_from_character, message_from_key_event,
};
pub use parser::{is_valid_access_key, try_parse_access_key};
pub(crate) use tree_analyzer::{is_access_key_scope, is_valid_ak_owner_type};

/// The per-root access-key export (`AccessKeys::AccessKeyExport`, AKExport.h:227-253).
#[derive(Default)]
pub struct AkExport {
    /// `m_container`: the Alt state machine (`AKModeContainer`).
    pub(crate) container: ModeContainer,
    /// `m_scopeTree`: the current scope stack (`AKScopeTree`).
    pub(crate) scope_tree: scope_tree::ScopeTree,
}

impl AkExport {
    /// Whether display mode is active for this root (`AKModeContainer::GetIsActive`).
    pub(crate) fn is_active(&self) -> bool {
        self.container.is_active()
    }
}

/// `AccessKeyExport::TryProcessInputForAccessKey` (AKExport.cpp:69-84): called for key down,
/// key up and characters before XAML processes them; returns whether the input was consumed.
pub(crate) fn try_process_input_for_access_key(
    root: &ContentRoot,
    message: &AkInputMessage,
) -> bool {
    input_interceptor::try_process_input_for_access_key(root.state(), message)
}

/// Whether display mode is active for `root`.
pub(crate) fn is_display_mode_active(root: &ContentRoot) -> bool {
    input_interceptor::export_active(root.state())
}

/// `AccessKeyExport::ProcessPointerInput` (AKExport.cpp:96-104): pointer down, up and wheel
/// exit display mode.
pub(crate) fn process_pointer_input(root: &ContentRoot) {
    input_interceptor::process_pointer_input(root.state());
}

/// `AccessKeyExport::UpdateScope` (AKExport.cpp:86-94): rebuild the current scope after a
/// focus change (`focusmgr.cpp:2138`). A no-op while display mode is off.
pub(crate) fn update_scope(root_state: &Rc<ContentRootState>) {
    scope_tree::update_scope(root_state);
}

/// `AccessKeyExport::CleanupAndExitCurrentScope` (AKExport.cpp:180-188).
pub(crate) fn cleanup_and_exit_current_scope(root_state: &Rc<ContentRootState>) {
    if input_interceptor::is_valid(root_state) {
        let is_active = input_interceptor::export_active(root_state);
        scope_tree::exit_scope(root_state, is_active);
    }
}

/// `AccessKeyExport::ExitAccessKeyMode` (AKExport.cpp:190-195): hide the current scope and
/// turn display mode off for this root.
pub(crate) fn exit_access_key_mode_state(root_state: &Rc<ContentRootState>) {
    cleanup_and_exit_current_scope(root_state);
    scope_tree::set_container_active(root_state, false);
}

/// [`exit_access_key_mode_state`] for a content root.
pub(crate) fn exit_access_key_mode(root: &ContentRoot) {
    exit_access_key_mode_state(root.state());
}

/// `AccessKeyExport::EnterAccessKeyMode` (AKExport.cpp:197-205): turn display mode on for this
/// root and enter the focused element's scope (or the root scope).
pub(crate) fn enter_access_key_mode(root_state: &Rc<ContentRootState>) {
    if input_interceptor::export_active(root_state) {
        return;
    }
    scope_tree::set_container_active(root_state, true);
    scope_tree::enter_scope_for_focus(root_state);
}

/// `AccessKeyExport::OnIsEnabledChanged` (AKExport.cpp:137-145).
fn on_is_enabled_changed(
    root_state: &Rc<ContentRootState>,
    element: &Strong<DependencyObject>,
    is_enabled: bool,
) {
    scope_tree::on_is_enabled_changed(root_state, element, is_enabled);
}

/// `AccessKeyExport::OnVisibilityChanged` (AKExport.cpp:147-155).
fn on_visibility_changed(
    root_state: &Rc<ContentRootState>,
    element: &Strong<DependencyObject>,
    visible: bool,
) {
    scope_tree::on_visibility_changed(root_state, element, visible);
}

/// `CUIElement::OnPropertySet` -> `UIElement_AccessKey` (uielement.cpp:1009-1019): an
/// `AccessKey` change on a live element joins the current scope while display mode is on.
pub(crate) fn on_access_key_property_changed(element: &DependencyObject) {
    if !is_live_object(element) {
        return;
    }
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    if !input_interceptor::export_active(&root_state) {
        return;
    }
    let Some(element) = Weak::from_ref(element).upgrade() else {
        return;
    };
    scope_tree::add_element(&root_state, &element);
}

/// A scope-defining property changed (`IsAccessKeyScope`, `AccessKeyScopeOwner`): while display
/// mode is on the current scope is rebuilt. Upstream has no property hook for these; the
/// plan's Task 2 asks for one (the `CommandBar` call site rebuilds the scope the same way,
/// CommandBar_Partial.cpp:4126).
pub(crate) fn on_scope_property_changed(element: &DependencyObject) {
    if !is_live_object(element) {
        return;
    }
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    if !input_interceptor::export_active(&root_state) {
        return;
    }
    scope_tree::update_scope(&root_state);
}

/// `CUIElement::OnPropertySet` -> `UIElement_Visibility` (uielement.cpp:792-806): a visibility
/// change on a live element updates the current scope while display mode is on.
pub(crate) fn on_visibility_property_changed(element: &DependencyObject, visible: bool) {
    if !is_live_object(element) {
        return;
    }
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    if !input_interceptor::export_active(&root_state) {
        return;
    }
    let Some(element) = Weak::from_ref(element).upgrade() else {
        return;
    };
    on_visibility_changed(&root_state, &element, visible);
}

/// `CUIElement::SetIsEnabled` (uielement.cpp:6228-6237): an enabled change on a live element
/// updates the current scope while display mode is on.
pub(crate) fn on_is_enabled_property_changed(element: &DependencyObject, is_enabled: bool) {
    if !is_live_object(element) {
        return;
    }
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    if !input_interceptor::export_active(&root_state) {
        return;
    }
    let Some(element) = Weak::from_ref(element).upgrade() else {
        return;
    };
    on_is_enabled_changed(&root_state, &element, is_enabled);
}

/// `CUIElement::EnterImpl` (uielement.cpp:1485-1490): an element entering the live tree joins
/// the current scope while display mode is on.
pub(crate) fn on_element_entering(element: &Strong<DependencyObject>) {
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    if !input_interceptor::export_active(&root_state) {
        return;
    }
    scope_tree::add_element(&root_state, element);
}

/// `CDependencyObject::LeaveImpl` (depends.cpp:1300-1307): an element leaving the live tree
/// leaves the current scope while display mode is on.
pub(crate) fn on_element_leaving(element: &Strong<DependencyObject>) {
    let Some(root_state) = root_state_for_element(element) else {
        return;
    };
    if !input_interceptor::export_active(&root_state) {
        return;
    }
    scope_tree::remove_element(&root_state, element);
}

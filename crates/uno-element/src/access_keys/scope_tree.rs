//! The per-root scope stack and its input handling (`AKScopeTree`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/ScopeTree.h
//!
//! The scope tree holds the current [`Scope`] (the root scope or a scope entered through a
//! scope owner), processes typed characters and Escape, enters a scope on focus changes
//! (`UpdateScope`, called by `focusmgr.cpp:2138`), and updates the current scope when an
//! access-key element enters or leaves the tree or changes `IsEnabled`/`Visibility` while
//! display mode is on (`AddElement`, `RemoveElement`, `OnIsEnabledChanged`,
//! `OnVisibilityChanged`).
//!
//! **Re-entrancy (ADR 0003, T-05-48).** Every entry point here borrows the root's export
//! (`ContentRootState::ak_export`) for short state updates only, then drops the borrow before
//! raising any access-key event: an `AccessKeyInvoked` handler may remove its element (which
//! re-enters `RemoveElement`) or call `AccessKeyManager::exit_display_mode()` (which re-enters
//! `ExitScope`). Scope owner lists are snapshotted into event lists before anything is raised.

use std::cell::RefCell;
use std::rc::Rc;

use uno_base::Strong;
use uno_props::DependencyObject;

use super::mode_container::{ALT, ESC};
use super::owner::{OwnerEvent, raise_owner_event};
use super::scope::{InvokeOutcome, Scope};
use super::scope_builder;
use super::tree_analyzer;
use crate::content_root::ContentRootState;
use crate::focus_events::{FocusNavigationDirection, FocusState};
use crate::focus_manager::{FocusMovement, set_focused_element};

/// `AccessKeys::AKScopeTree` (ScopeTree.h:395-779).
#[derive(Default)]
pub struct ScopeTree {
    /// `m_current`: the scope currently shown, shared so an invoke keeps it alive across a
    /// re-entrant handler (ScopeTree.h:684-685).
    current: Option<Rc<RefCell<Scope>>>,
}

/// Whether the root's display mode is on (`AKModeContainer::GetIsActive`).
fn active(root_state: &Rc<ContentRootState>) -> bool {
    root_state.ak_export().borrow().container.is_active()
}

/// `GetFocusedElementNoRef` (ScopeTree.h:602-610).
fn focused_element(root_state: &Rc<ContentRootState>) -> Option<Strong<DependencyObject>> {
    root_state.focus_state().borrow().focused_element()
}

fn same_element(
    a: Option<&Strong<DependencyObject>>,
    b: Option<&Strong<DependencyObject>>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.ptr_eq(b),
        _ => false,
    }
}

/// Sets the root's display-mode flag and notifies the thread-wide `AccessKeyManager` state
/// when it changed (`SetIsActive` -> `AKOnIsActiveChanged`).
pub(crate) fn set_container_active(root_state: &Rc<ContentRootState>, new_value: bool) {
    let changed = {
        let mut export = root_state.ak_export().borrow_mut();
        export.container.set_is_active(new_value)
    };
    if changed {
        // `AKOnIsActiveChanged` (AccessKeyManager_partial.cpp:64-88): clear the KeyTips on a
        // mode change, then update the thread-wide display-mode state.
        crate::key_tip_manager::on_access_key_mode_changed(root_state);
        crate::access_key_manager::on_root_active_changed();
    }
}

fn raise_events(events: Vec<OwnerEvent>) {
    for event in events {
        raise_owner_event(event);
    }
}

/// `AKScopeTree::ProcessCharacter` (ScopeTree.h:406-448): handles one access-key message
/// character (the Alt key code, Escape, or a typed character) and returns `wasInvoked`.
pub(crate) fn process_character(root_state: &Rc<ContentRootState>, character: u16) -> bool {
    let was_active = active(root_state);
    let (force_quit, mode_changed) = {
        let export = root_state.ak_export().borrow();
        (
            export.container.should_forcibly_exit_ak_mode(),
            export.container.has_ak_mode_changed(),
        )
    };

    // Leaving display mode with Alt, or an input that forces an exit: hide the shown scope.
    // Entering display mode with Alt sets `has_ak_mode_changed`: build the root scope.
    if (!was_active && character == ALT) || force_quit {
        exit_scope(root_state, true);
    } else if mode_changed {
        update_scope_impl(root_state, was_active, focused_element(root_state).as_ref());
    }

    let mut was_invoked = false;
    if character == ESC {
        process_escape_key(root_state);
    } else if character != ALT {
        was_invoked = process_normal_key(root_state, character, was_active);
    }

    let is_active = active(root_state);
    let was_deactivated = was_active && !is_active;
    // A hotkey invocation never activates display mode but sets `has_ak_mode_changed`; the
    // scope it built is exited silently (no hide events, since nothing was shown).
    let was_hotkey_invocation = !is_active && {
        let export = root_state.ak_export().borrow();
        export.container.has_ak_mode_changed()
    };
    if was_deactivated || was_hotkey_invocation {
        exit_scope(root_state, was_active);
    }

    was_invoked
}

/// `AKScopeTree::UpdateScope` (ScopeTree.h:451-460): called by the focus manager after every
/// focus change (`focusmgr.cpp:2138`). A no-op while display mode is off.
pub(crate) fn update_scope(root_state: &Rc<ContentRootState>) {
    if !active(root_state) {
        return;
    }
    update_scope_impl(root_state, true, focused_element(root_state).as_ref());
}

/// `AKScopeTree::EnterScope()` (ScopeTree.h:462-465): the programmatic entry
/// (`AccessKeyExport::EnterAccessKeyMode`, AKExport.cpp:197-205) enters the scope of the
/// focused element, or the root scope.
pub(crate) fn enter_scope_for_focus(root_state: &Rc<ContentRootState>) {
    update_scope_impl(root_state, true, focused_element(root_state).as_ref());
}

/// `AKScopeTree::UpdateScopeImpl` (ScopeTree.h:579-600).
fn update_scope_impl(
    root_state: &Rc<ContentRootState>,
    is_active: bool,
    scope_element: Option<&Strong<DependencyObject>>,
) {
    let new_owner = if is_active {
        scope_element.and_then(tree_analyzer::scope_owner_of)
    } else {
        None
    };

    if is_active {
        let unchanged = {
            let export = root_state.ak_export().borrow();
            export.scope_tree.current.as_ref().is_some_and(|current| {
                let old_owner = current
                    .borrow()
                    .get_scope_parent()
                    .and_then(|parent| parent.upgrade());
                same_element(new_owner.as_ref(), old_owner.as_ref())
            })
        };
        if unchanged {
            return;
        }
    }

    enter_scope(root_state, new_owner, is_active);
}

/// `AKScopeTree::ExitScope` (ScopeTree.h:467-480): hides the current scope's owners when
/// `is_active` and drops it.
pub(crate) fn exit_scope(root_state: &Rc<ContentRootState>, is_active: bool) {
    let events = exit_scope_events(root_state, is_active);
    raise_events(events);
}

fn exit_scope_events(root_state: &Rc<ContentRootState>, is_active: bool) -> Vec<OwnerEvent> {
    let mut export = root_state.ak_export().borrow_mut();
    let Some(current) = export.scope_tree.current.take() else {
        return Vec::new();
    };
    if is_active {
        current.borrow().hide_access_keys()
    } else {
        Vec::new()
    }
}

/// `AKScopeTree::EnterScope(element, isActive)` (ScopeTree.h:744-763).
fn enter_scope(
    root_state: &Rc<ContentRootState>,
    element: Option<Strong<DependencyObject>>,
    is_active: bool,
) {
    let Some(new_scope) = scope_builder::construct_scope(root_state, element.as_ref()) else {
        // The new scope is invalid (no access-key owners): keep the current scope.
        return;
    };

    let hide_events = exit_scope_events(root_state, is_active);
    raise_events(hide_events);

    let show_events = if is_active {
        new_scope.show_access_keys()
    } else {
        Vec::new()
    };
    {
        let mut export = root_state.ak_export().borrow_mut();
        export.scope_tree.current = Some(Rc::new(RefCell::new(new_scope)));
    }
    raise_events(show_events);
}

/// `AKScopeTree::AddElement` (ScopeTree.h:487-511): an element entered the tree while display
/// mode is on.
pub(crate) fn add_element(root_state: &Rc<ContentRootState>, element: &Strong<DependencyObject>) {
    let current = {
        let export = root_state.ak_export().borrow();
        export.scope_tree.current.clone()
    };
    let Some(current) = current else {
        return;
    };
    if !tree_analyzer::is_valid_ak_element(element) {
        return;
    }

    let owner = tree_analyzer::scope_owner_of(element);
    let scope_parent = current
        .borrow()
        .get_scope_parent()
        .and_then(|parent| parent.upgrade());

    if current
        .borrow()
        .should_element_entering_tree_update_scope(owner.as_ref())
    {
        update_scope_impl(root_state, true, Some(element));
    } else if same_element(owner.as_ref(), scope_parent.as_ref()) {
        let events = current.borrow_mut().add_to_access_key_owner(element);
        raise_events(events);
    }
}

/// `AKScopeTree::RemoveElement` (ScopeTree.h:513-537): an element left the tree while display
/// mode is on.
pub(crate) fn remove_element(root_state: &Rc<ContentRootState>, element: &Strong<DependencyObject>) {
    let current = {
        let export = root_state.ak_export().borrow();
        export.scope_tree.current.clone()
    };
    let Some(current) = current else {
        return;
    };
    if !tree_analyzer::is_access_key(element) {
        return;
    }

    let owner = tree_analyzer::scope_owner_of(element);
    let scope_parent = current
        .borrow()
        .get_scope_parent()
        .and_then(|parent| parent.upgrade());

    if same_element(owner.as_ref(), scope_parent.as_ref()) {
        let events = current.borrow_mut().remove_from_access_key_owner(element);
        raise_events(events);
    } else if scope_parent
        .as_ref()
        .is_some_and(|parent| parent.ptr_eq(element))
        && tree_analyzer::is_valid_ak_element(element)
    {
        // The scope owner itself is being removed: rebuild the whole scope.
        update_scope_impl(root_state, true, Some(element));
    }
}

/// `AKScopeTree::OnIsEnabledChanged` (ScopeTree.h:539-556).
pub(crate) fn on_is_enabled_changed(
    root_state: &Rc<ContentRootState>,
    element: &Strong<DependencyObject>,
    is_enabled: bool,
) {
    let has_current = {
        let export = root_state.ak_export().borrow();
        export.scope_tree.current.is_some()
    };
    if has_current && tree_analyzer::is_access_key(element) {
        if is_enabled {
            add_element(root_state, element);
        } else {
            remove_element(root_state, element);
        }
    }
}

/// `AKScopeTree::OnVisibilityChanged` (ScopeTree.h:558-575).
pub(crate) fn on_visibility_changed(
    root_state: &Rc<ContentRootState>,
    element: &Strong<DependencyObject>,
    visible: bool,
) {
    let has_current = {
        let export = root_state.ak_export().borrow();
        export.scope_tree.current.is_some()
    };
    if has_current && tree_analyzer::is_access_key(element) {
        if visible {
            add_element(root_state, element);
        } else {
            remove_element(root_state, element);
        }
    }
}

/// `AKScopeTree::ProcessEscapeKey` (ScopeTree.h:612-634).
fn process_escape_key(root_state: &Rc<ContentRootState>) {
    let current = {
        let export = root_state.ak_export().borrow();
        export.scope_tree.current.clone()
    };
    let Some(current) = current else {
        return;
    };
    if current.borrow().is_scope_filtering_input() {
        let events = current.borrow_mut().process_escape_key();
        raise_events(events);
    } else {
        back_out_to_next_valid_parent_scope(root_state, &current);
    }
}

/// `AKScopeTree::BackOutToNextValidParentScope` (ScopeTree.h:639-670): walk up the scope
/// parents until a valid scope is entered; exit display mode when none is found.
fn back_out_to_next_valid_parent_scope(
    root_state: &Rc<ContentRootState>,
    initial_scope: &Rc<RefCell<Scope>>,
) {
    let mut tries_left = 100;
    let mut scope_parent = initial_scope
        .borrow()
        .get_scope_parent()
        .and_then(|parent| parent.upgrade());
    while let Some(parent) = scope_parent {
        update_scope_impl(root_state, active(root_state), Some(&parent));
        let current = {
            let export = root_state.ak_export().borrow();
            export.scope_tree.current.clone()
        };
        let did_scope_change = match current {
            Some(current) => !Rc::ptr_eq(&current, initial_scope),
            None => true,
        };
        if did_scope_change {
            return;
        }
        // The scope is unchanged when the parent scope has no access keys: back out again.
        scope_parent = tree_analyzer::scope_owner_of(&parent);
        if tries_left == 0 {
            break;
        }
        tries_left -= 1;
    }

    // Walked all the way up without finding a valid scope: exit display mode.
    set_container_active(root_state, false);
}

/// `AKScopeTree::ProcessNormalKey` (ScopeTree.h:680-742): invoke on a direct match, narrow
/// the visuals on a partial match.
fn process_normal_key(
    root_state: &Rc<ContentRootState>,
    character: u16,
    was_active: bool,
) -> bool {
    let current = {
        let export = root_state.ak_export().borrow();
        export.scope_tree.current.clone()
    };
    let Some(current) = current else {
        return false;
    };

    let outcome = current.borrow_mut().invoke(character, was_active);
    match outcome {
        InvokeOutcome::Direct { owner, element } => {
            // Invoke can be re-entrant: `current` keeps the scope alive across the handler.
            let invoke_found_valid_pattern = owner.invoke();
            current
                .borrow_mut()
                .record_invoke_pattern(invoke_found_valid_pattern);

            if !invoke_found_valid_pattern && crate::focus_properties::is_focusable(&element) {
                // No automation pattern was found: give the element focus (ScopeTree.h:705-715).
                let movement = FocusMovement::new(
                    Some(element.clone()),
                    FocusNavigationDirection::None,
                    FocusState::Keyboard,
                );
                let _ = set_focused_element(root_state, movement);
            }

            if tree_analyzer::is_scope_owner(&element) {
                // A hotkey invoking a scope owner activates display mode so the scope does not
                // go stale; EnterScope enters it (ScopeTree.h:718-727).
                if !was_active {
                    set_container_active(root_state, true);
                }
                enter_scope(root_state, Some(element), was_active);
            } else if tree_analyzer::dismiss_on_invoked(&element) {
                // SetIsActive(false) propagates exiting the scope to `process_character`.
                set_container_active(root_state, false);
            } else if was_active {
                // Not dismissing on invoke: refresh the visuals of the current scope.
                let events = {
                    let export = root_state.ak_export().borrow();
                    export
                        .scope_tree
                        .current
                        .as_ref()
                        .map(|current| current.borrow().show_access_keys())
                        .unwrap_or_default()
                };
                raise_events(events);
            }
            true
        }
        InvokeOutcome::Filtered { attempted, events } => {
            raise_events(events);
            attempted
        }
    }
}

//! An access-key scope: the owners of one scope, the typed-key accumulator and matching
//! (`AKScope`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/Scope.h
//!
//! A scope holds the access-key owners reachable from its scope owner (or from every visible
//! root for the root scope). Characters typed in display mode accumulate in
//! `inputAccumulator`: a direct match invokes the owner and clears the accumulator; a partial
//! match (the accumulator is a prefix of at least one key) narrows the visuals — matching
//! owners get `AccessKeyDisplayRequested` with the pressed keys, the rest
//! `AccessKeyDisplayDismissed` — and keeps the accumulator; no match pops the last character
//! (Scope.h:137-187). Escape backs the accumulator off one character, or one surrogate pair.
//!
//! The C++ scope calls `owner->Invoke()` / `owner->ShowAccessKey()` directly while iterating an
//! `unordered_map`; a handler can re-enter the tree. This port never calls out while holding a
//! borrow: each method updates the accumulator and returns the events to raise, which the
//! scope tree raises after releasing the borrow (ADR 0003, T-05-48).

use std::collections::HashMap;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;

use super::access_key::{AccessKey, is_high_surrogate, is_low_surrogate, is_surrogate_pair};
use super::owner::{AccessKeyOwner, OwnerEvent};
use super::tree_analyzer::get_access_key;

/// `AKInvokeReturnParams` (AKCommon.h:15-20): what the last direct invoke found.
#[derive(Clone, Default)]
pub(crate) struct InvokeReturnParams {
    /// An owner matched the typed key sequence and was invoked.
    pub invoke_attempted: bool,
    /// The owner's invoke found a valid pattern (`AKOwner::Invoke` returned handled).
    pub invoke_found_valid_pattern: bool,
    /// The element that was invoked.
    pub invoked_element: Option<Weak<DependencyObject>>,
}

/// The outcome of one typed character against a scope.
pub(crate) enum InvokeOutcome {
    /// A direct match: invoke `owner`'s element (the event is raised by the caller).
    Direct {
        owner: Rc<AccessKeyOwner>,
        element: Strong<DependencyObject>,
    },
    /// No direct match: `events` narrow the visuals; `attempted` is `wasInvoked` upstream
    /// (true for a partial match, false for no match or a high surrogate mid-pair).
    Filtered {
        attempted: bool,
        events: Vec<OwnerEvent>,
    },
}

/// `AccessKeys::AKScope` (Scope.h:122-367).
pub(crate) struct Scope {
    input_accumulator: Vec<u16>,
    access_key_owners: HashMap<AccessKey, Rc<AccessKeyOwner>>,
    scope_parent: Option<Weak<DependencyObject>>,
    last_invoke_result: InvokeReturnParams,
}

impl Scope {
    /// `AKScope(scopeParentElement, initList)` (Scope.h:126-135): duplicate keys keep the
    /// first owner (`std::unordered_map::insert`).
    pub(crate) fn new(
        scope_parent: Option<&Strong<DependencyObject>>,
        init_list: Vec<(Strong<DependencyObject>, AccessKey)>,
    ) -> Self {
        let mut access_key_owners = HashMap::with_capacity(init_list.len());
        for (element, access_key) in init_list {
            access_key_owners
                .entry(access_key)
                .or_insert_with(|| Rc::new(AccessKeyOwner::new(&element, access_key)));
        }
        Scope {
            input_accumulator: Vec::new(),
            access_key_owners,
            scope_parent: scope_parent.map(Strong::downgrade),
            last_invoke_result: InvokeReturnParams::default(),
        }
    }

    /// `AKScope::Invoke` (Scope.h:137-187).
    pub(crate) fn invoke(&mut self, character: u16, allow_partial_matching: bool) -> InvokeOutcome {
        let input_accumulator_surrogate_flag = self
            .input_accumulator
            .last()
            .is_some_and(|&unit| is_high_surrogate(unit));
        self.input_accumulator.push(character);
        let key_to_match = AccessKey::from_units(&self.input_accumulator);

        if let Some((owner, element)) = self.try_invoke_direct_match(&key_to_match) {
            self.input_accumulator.clear();
            return InvokeOutcome::Direct { owner, element };
        }

        if allow_partial_matching && self.has_partial_match(&key_to_match) {
            if is_high_surrogate(character) {
                // In the middle of a surrogate pair: do not update the visual state yet.
                return InvokeOutcome::Filtered {
                    attempted: false,
                    events: Vec::new(),
                };
            }
            let events = self.update_partial_match_access_key_visibility(&key_to_match);
            return InvokeOutcome::Filtered {
                attempted: true,
                events,
            };
        }

        if allow_partial_matching
            && input_accumulator_surrogate_flag
            && is_low_surrogate(character)
        {
            // No match in the middle of a surrogate pair: remove the whole pair.
            self.input_accumulator.pop();
        }

        if self.input_accumulator.len() > 1 {
            // Keep filtering: pop only the last character.
            self.input_accumulator.pop();
        } else {
            self.input_accumulator.clear();
        }
        InvokeOutcome::Filtered {
            attempted: false,
            events: Vec::new(),
        }
    }

    /// `AKScope::ShowAccessKeys` (Scope.h:190-199): an event for every owner, with no keys
    /// pressed. Owners are snapshotted before any event is raised.
    pub(crate) fn show_access_keys(&self) -> Vec<OwnerEvent> {
        let owners: Vec<Rc<AccessKeyOwner>> = self.access_key_owners.values().cloned().collect();
        owners
            .iter()
            .filter_map(|owner| owner.show_event(""))
            .collect()
    }

    /// `AKScope::HideAccessKeys` (Scope.h:201-210).
    pub(crate) fn hide_access_keys(&self) -> Vec<OwnerEvent> {
        let owners: Vec<Rc<AccessKeyOwner>> = self.access_key_owners.values().cloned().collect();
        owners.iter().filter_map(|owner| owner.hide_event()).collect()
    }

    /// `AKScope::AddToAccessKeyOwner` (Scope.h:212-232): an element entered the tree during
    /// display mode. A matching owner is added and shown with the keys pressed so far.
    pub(crate) fn add_to_access_key_owner(
        &mut self,
        element: &Strong<DependencyObject>,
    ) -> Vec<OwnerEvent> {
        let access_string = get_access_key(element);
        let owner = Rc::new(AccessKeyOwner::new(element, AccessKey::from_string(&access_string)));

        if !access_string.is_empty() && !self.contains_owner(owner.access_key()) {
            self.access_key_owners
                .insert(*owner.access_key(), owner.clone());
        }

        // Show even when the owner was not added: an element added to the scope may have
        // failed to fire earlier (nested flyout scenarios, Scope.h:222-229).
        let key_to_match = AccessKey::from_units(&self.input_accumulator);
        if key_to_match.is_partial_match(owner.access_key()) {
            owner.show_event(&key_to_match.as_string()).into_iter().collect()
        } else {
            Vec::new()
        }
    }

    /// `AKScope::RemoveFromAccessKeyOwner` (Scope.h:234-259): an element left the tree during
    /// display mode. Only the owner that is the same element is removed (bug 8455086).
    pub(crate) fn remove_from_access_key_owner(
        &mut self,
        element: &Strong<DependencyObject>,
    ) -> Vec<OwnerEvent> {
        let access_string = get_access_key(element);
        let owner = Rc::new(AccessKeyOwner::new(element, AccessKey::from_string(&access_string)));
        let key_to_match = AccessKey::from_units(&self.input_accumulator);

        if !access_string.is_empty() && self.contains_owner(owner.access_key()) {
            let key = *owner.access_key();
            let is_same = self
                .access_key_owners
                .get(&key)
                .is_some_and(|tracked| tracked.is_element(element));
            if is_same {
                self.access_key_owners.remove(&key);
                if key_to_match.is_partial_match(&key) {
                    return owner.hide_event().into_iter().collect();
                }
            }
        }
        Vec::new()
    }

    /// `AKScope::ShouldElementEnteringTreeUpdateScope` (Scope.h:261-264): the element that
    /// last matched a direct invocation (even if no pattern was found) is re-entering the tree.
    pub(crate) fn should_element_entering_tree_update_scope(
        &self,
        scope_owner: Option<&Strong<DependencyObject>>,
    ) -> bool {
        if !self.last_invoke_result.invoke_attempted {
            return false;
        }
        match (&self.last_invoke_result.invoked_element, scope_owner) {
            (Some(invoked), Some(owner)) => invoked
                .upgrade()
                .is_some_and(|element| element.ptr_eq(owner)),
            (None, None) => true,
            _ => false,
        }
    }

    /// `GetScopeParent`: the element that owns this scope (`None` for the root scope).
    pub(crate) fn get_scope_parent(&self) -> Option<Weak<DependencyObject>> {
        self.scope_parent.clone()
    }

    /// `IsScopeFilteringInput`: the accumulator holds typed keys.
    pub(crate) fn is_scope_filtering_input(&self) -> bool {
        !self.input_accumulator.is_empty()
    }

    /// `AKScope::ProcessEscapeKey` (Scope.h:274-291): back off one typed character (or
    /// surrogate pair) and re-filter the visuals.
    pub(crate) fn process_escape_key(&mut self) -> Vec<OwnerEvent> {
        if self.is_scope_filtering_input() {
            let popped = self.input_accumulator.pop().unwrap_or(0);
            if self
                .input_accumulator
                .last()
                .is_some_and(|&previous| is_surrogate_pair(previous, popped))
            {
                self.input_accumulator.pop();
            }
            let key_to_match = AccessKey::from_units(&self.input_accumulator);
            return self.update_partial_match_access_key_visibility(&key_to_match);
        }
        Vec::new()
    }

    /// Records whether the last direct invoke found a valid pattern
    /// (`invokeResult.invokeFoundValidPattern = owner->Invoke()`, Scope.h:313).
    pub(crate) fn record_invoke_pattern(&mut self, found_valid_pattern: bool) {
        self.last_invoke_result.invoke_found_valid_pattern = found_valid_pattern;
    }

    /// `TryInvokeDirectMatch` (Scope.h:303-323).
    fn try_invoke_direct_match(
        &mut self,
        input_key: &AccessKey,
    ) -> Option<(Rc<AccessKeyOwner>, Strong<DependencyObject>)> {
        let owners: Vec<Rc<AccessKeyOwner>> = self.access_key_owners.values().cloned().collect();
        for owner in owners {
            if owner.access_key().equals(input_key) {
                let element = owner.element()?;
                self.last_invoke_result = InvokeReturnParams {
                    invoke_attempted: true,
                    invoke_found_valid_pattern: true,
                    invoked_element: Some(element.downgrade()),
                };
                return Some((owner, element));
            }
        }
        None
    }

    /// `HasPartialMatch` (Scope.h:327-339).
    fn has_partial_match(&self, input_key: &AccessKey) -> bool {
        self.access_key_owners
            .values()
            .any(|owner| input_key.is_partial_match(owner.access_key()))
    }

    /// `UpdatePartialMatchAccessKeyVisibility` (Scope.h:341-360): show the owners whose key
    /// still matches and hide the rest.
    fn update_partial_match_access_key_visibility(&self, input_key: &AccessKey) -> Vec<OwnerEvent> {
        let owners: Vec<Rc<AccessKeyOwner>> = self.access_key_owners.values().cloned().collect();
        let mut events = Vec::new();
        for owner in owners {
            let event = if input_key.is_partial_match(owner.access_key()) {
                owner.show_event(&input_key.as_string())
            } else {
                owner.hide_event()
            };
            if let Some(event) = event {
                events.push(event);
            }
        }
        events
    }

    /// `ContainsOwner` (Scope.h:362-365).
    fn contains_owner(&self, access_key: &AccessKey) -> bool {
        self.access_key_owners.contains_key(access_key)
    }
}

//! Keyboard accelerator matching and the ordered accelerator search (TREE-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/KeyboardAccelerator/KeyboardAcceleratorUtility.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/KeyboardAccelerator/KeyboardAcceleratorUtility.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs
//!
//! `ProcessKeyboardAccelerators` runs for each element of the KeyDown bubble, as WinUI's
//! `CUIElement::OnKeyDown` / `Control::OnKeyDown` class handlers do (`uielement.cpp:11947`,
//! `Control_Partial.cpp:493`): local accelerators in the element's own `KeyboardAccelerators`
//! collection, then accelerators anywhere in the root's live tree whose `ScopeOwner` is that
//! element, then the element's `ProcessKeyboardAccelerators` event. Marking any of these handled
//! marks the `KeyRoutedEventArgs` handled and stops the rest of the route. After the bubble, if
//! the key is still unhandled, `ProcessGlobalAccelerators` (`KeyboardInputProcessor.cpp:181-185`)
//! scans the live tree for accelerators with no `ScopeOwner` (`AcceleratorIsGlobalPolicy`).
//! `TryInvokeKeyboardAccelerator` (`uielement.cpp:15070`) searches one element's subtree
//! depth-first with locally scoped accelerators skipped (`IsAcceleratorLocallyScoped`).
//!
//! The live tree is walked from the root visual in pre-order, the same order WinUI registers
//! live collections (`KeyboardAcceleratorCollection.Enter`). WinUI's Enter also walks object-valued
//! properties, and `CFlyout::EnterImpl` / `CMenuFlyout::EnterImpl` / `CMenuFlyoutSubItem::EnterImpl`
//! (core `Flyout.cpp`, `MenuFlyout.cpp`, `MenuFlyoutSubItem.cpp`) give a flyout's content or items
//! a "dead enter" (`fIsForKeyboardAccelerator`, not live) that registers their accelerators too;
//! the walk follows `UIElement.ContextFlyout`, `Button.Flyout` and `FlyoutBase.AttachedFlyout` the
//! same way. A dead-entered collection's visibility is checked on its first live ancestor
//! (`ProcessAllLiveAccelerators` walks `GetParentInternal` to the first `IsActive` parent), which
//! for content of a closed flyout is the element holding the flyout.
//!
//! The search ends before an `Invoked` or `ProcessKeyboardAccelerators` handler runs (T-05-41): a
//! handler may remove or add accelerators without a borrow panic or an endless walk. The first
//! matching accelerator in a collection is tried even when its handler leaves `Handled` false
//! (`ProcessAllLiveAccelerators`: "We found an accelerator to try invoking - even if it wasn't
//! handled, we don't need to look any further").
//!
//! [`run_accelerator_before_text_input`] is not in WinUI's sources: a TextBox or a PasswordBox asks
//! it for the accelerator of a key that the box would take
//! (`tracking/deviations/14-07-accelerator-before-text-box.md`).

use std::collections::HashSet;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS, PROP_BUTTON_FLYOUT, PROP_UIELEMENT_CONTEXTFLYOUT,
    PROP_UIELEMENT_KEYBOARDACCELERATORS, TYPE_BUTTON, TYPE_CONTENTDIALOG,
};
use uno_props::events::EventIndex;
use uno_props::{DependencyObject, RoutedEventArgs, Value};

use crate::content_root::{ContentRoot, most_recent_root_state, root_state_for_element};
use crate::event_manager::raise_direct_event;
use crate::focus_properties::{are_all_ancestors_visible, is_enabled, is_visible};
use crate::keyboard::{
    KeyRoutedEventArgs, VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT,
    VIRTUAL_KEY_MODIFIER_WINDOWS, accelerator_ran, set_accelerator_ran,
};
use crate::keyboard_accelerator::{
    KeyboardAccelerator, KeyboardAcceleratorCollection, ProcessKeyboardAcceleratorEventArgs,
};
use crate::live_tree::{children_of, is_live};
use crate::ui_element::is_ui_element;

/// `Windows.System.VirtualKey::None`.
const VIRTUAL_KEY_NONE: u32 = 0;
/// `Windows.System.VirtualKey::Back`.
const VIRTUAL_KEY_BACK: u32 = 8;
/// `Windows.System.VirtualKey::Tab`.
const VIRTUAL_KEY_TAB: u32 = 9;
/// `Windows.System.VirtualKey::Enter`.
const VIRTUAL_KEY_ENTER: u32 = 13;
/// `Windows.System.VirtualKey::Escape`.
const VIRTUAL_KEY_ESCAPE: u32 = 27;
/// `Windows.System.VirtualKey::Space`.
const VIRTUAL_KEY_SPACE: u32 = 32;
/// `Windows.System.VirtualKey::Down`.
const VIRTUAL_KEY_DOWN: u32 = 40;
/// `Windows.System.VirtualKey::Snapshot`.
const VIRTUAL_KEY_SNAPSHOT: u32 = 44;
/// `Windows.System.VirtualKey::Delete`.
const VIRTUAL_KEY_DELETE: u32 = 46;
/// `Windows.System.VirtualKey::Number0`.
const VIRTUAL_KEY_NUMBER0: u32 = 48;
/// `Windows.System.VirtualKey::Z`.
const VIRTUAL_KEY_Z: u32 = 90;
/// `Windows.System.VirtualKey::NumberPad0`.
const VIRTUAL_KEY_NUMBERPAD0: u32 = 96;
/// `Windows.System.VirtualKey::Divide`.
const VIRTUAL_KEY_DIVIDE: u32 = 111;
/// `Windows.System.VirtualKey::F1`.
const VIRTUAL_KEY_F1: u32 = 112;
/// `Windows.System.VirtualKey::F24`.
const VIRTUAL_KEY_F24: u32 = 135;
/// `VK_OEM_1` (`0xBA`, `;:` for US): the start of the valid OEM symbol keys.
const VK_OEM_1: u32 = 0xBA;
/// `VK_OEM_3` (`0xC0`, `` `~ `` for US): exclusive end of the valid OEM symbol keys.
const VK_OEM_3: u32 = 0xC0;

/// `KEY_MODIFIER_ALT` (`paltypes.h`): swapped with `Control` relative to `VirtualKeyModifiers`.
const KEY_MODIFIER_ALT: u32 = 0x0001;
/// `KEY_MODIFIER_CTRL` (`paltypes.h`).
const KEY_MODIFIER_CTRL: u32 = 0x0002;
/// `KEY_MODIFIER_SHIFT` (`paltypes.h`).
const KEY_MODIFIER_SHIFT: u32 = 0x0004;
/// `KEY_MODIFIER_WINDOWS` (`paltypes.h`).
const KEY_MODIFIER_WINDOWS: u32 = 0x0008;

/// `KeyboardAcceleratorPolicyFn`: which accelerators the current pass considers.
type KeyboardAcceleratorPolicyFn = fn(&DependencyObject, Option<&Strong<DependencyObject>>) -> bool;

/// `KeyboardAcceleratorUtility::MapVirtualKeyModifiersToIntegersModifiers`: maps
/// `Windows.System.VirtualKeyModifiers` bits to the `KEY_MODIFIER_*` integers the validity check
/// expects. `Control` and `Menu` are swapped; the upstream `Menu` arm assigns rather than ORs
/// (`keyModifiers = KEY_MODIFIER_ALT`), and the port keeps that literal behaviour.
pub fn map_virtual_key_modifiers_to_integers_modifiers(virtual_key_modifiers: u32) -> u32 {
    let mut key_modifiers = 0;
    if virtual_key_modifiers & VIRTUAL_KEY_MODIFIER_CONTROL != 0 {
        key_modifiers |= KEY_MODIFIER_CTRL;
    }
    if virtual_key_modifiers & VIRTUAL_KEY_MODIFIER_MENU != 0 {
        key_modifiers = KEY_MODIFIER_ALT;
    }
    if virtual_key_modifiers & VIRTUAL_KEY_MODIFIER_SHIFT != 0 {
        key_modifiers |= KEY_MODIFIER_SHIFT;
    }
    if virtual_key_modifiers & VIRTUAL_KEY_MODIFIER_WINDOWS != 0 {
        key_modifiers |= KEY_MODIFIER_WINDOWS;
    }
    key_modifiers
}

/// `KeyboardAcceleratorUtility::IsKeyValidForAccelerators`: the keys that may be accelerators —
/// alphanumeric, numpad, function keys, the OEM symbol keys and the non-symbol access keys
/// (Enter, Escape, Backspace, Ctrl+Tab, Space..Down, Snapshot..Delete).
pub fn is_key_valid_for_accelerators(original_key: u32, modifier_keys: u32) -> bool {
    let is_alpha_numeric = (VIRTUAL_KEY_NUMBER0..=VIRTUAL_KEY_Z).contains(&original_key);
    let is_numpad_key = (VIRTUAL_KEY_NUMBERPAD0..=VIRTUAL_KEY_DIVIDE).contains(&original_key);
    let is_function_key = (VIRTUAL_KEY_F1..=VIRTUAL_KEY_F24).contains(&original_key);
    let is_oem_symbol_key = (VK_OEM_1..VK_OEM_3).contains(&original_key);
    let is_valid_non_symbol_access_key = original_key == VIRTUAL_KEY_ENTER
        || original_key == VIRTUAL_KEY_ESCAPE
        || original_key == VIRTUAL_KEY_BACK
        || ((modifier_keys & KEY_MODIFIER_CTRL != 0) && original_key == VIRTUAL_KEY_TAB)
        || (VIRTUAL_KEY_SPACE..=VIRTUAL_KEY_DOWN).contains(&original_key)
        || (VIRTUAL_KEY_SNAPSHOT..=VIRTUAL_KEY_DELETE).contains(&original_key);
    is_alpha_numeric
        || is_numpad_key
        || is_function_key
        || is_oem_symbol_key
        || is_valid_non_symbol_access_key
}

/// `KeyboardAcceleratorUtility::TextInputHasPriorityForKey` (KeyboardAcceleratorUtility.cpp:357-375):
/// whether a key that nobody handled belongs to the text input that has the focus and not to a
/// global accelerator.
pub fn text_input_has_priority_for_key(original_key: u32, is_ctrl_pressed: bool, is_alt_pressed: bool) -> bool {
    !(is_ctrl_pressed
        || is_alt_pressed
        || (VIRTUAL_KEY_F1..=VIRTUAL_KEY_F24).contains(&original_key)
        || original_key == VIRTUAL_KEY_ESCAPE
        || original_key == VIRTUAL_KEY_SNAPSHOT)
}

/// The accelerator-level half of `ShouldRaiseAcceleratorEvent`: enabled, `Key` equals the pressed
/// key, and `Modifiers` equals the pressed modifier set exactly. An accelerator with `Key` unset
/// (`VirtualKey::None`) never matches.
pub fn matches(accelerator: &DependencyObject, key: u32, modifiers: u32) -> bool {
    key != VIRTUAL_KEY_NONE
        && KeyboardAccelerator::is_enabled(accelerator)
        && KeyboardAccelerator::key(accelerator) == key
        && KeyboardAccelerator::modifiers(accelerator) == modifiers
}

/// `KeyboardAcceleratorUtility::ShouldRaiseAcceleratorEvent`: the accelerator matches and its
/// owner element and every ancestor are visible.
fn should_raise_accelerator_event(
    key: u32,
    modifiers: u32,
    accelerator: &DependencyObject,
    owner: &DependencyObject,
) -> bool {
    matches(accelerator, key, modifiers) && is_visible(owner) && are_all_ancestors_visible(owner)
}

/// `AcceleratorIsGlobalPolicy`: the accelerator has no `ScopeOwner`.
fn accelerator_is_global_policy(
    accelerator: &DependencyObject,
    _owner: Option<&Strong<DependencyObject>>,
) -> bool {
    KeyboardAccelerator::scope_owner(accelerator).is_none()
}

/// `AcceleratorIsOwnedPolicy`: the accelerator's `ScopeOwner` is the element being processed.
fn accelerator_is_owned_policy(
    accelerator: &DependencyObject,
    owner: Option<&Strong<DependencyObject>>,
) -> bool {
    let Some(owner) = owner else {
        return false;
    };
    KeyboardAccelerator::scope_owner(accelerator).is_some_and(|scope| scope.ptr_eq(owner))
}

/// `IsAcceleratorLocallyScoped`: true when the accelerator has a `ScopeOwner` that is neither
/// the focused element nor one of its ancestors. No focused element means the scope is
/// considered valid (false).
fn is_accelerator_locally_scoped(
    focused_element: Option<&Strong<DependencyObject>>,
    accelerator: &DependencyObject,
) -> bool {
    let Some(focused) = focused_element else {
        return false;
    };
    let Some(scope_owner) = KeyboardAccelerator::scope_owner(accelerator) else {
        return false;
    };
    if scope_owner.ptr_eq(focused) {
        return false;
    }
    let mut parent = focused.parent();
    while let Some(current) = parent {
        if current.ptr_eq(&scope_owner) {
            return false;
        }
        parent = current.parent();
    }
    true
}

/// `RaiseKeyboardAcceleratorInvoked` (KeyboardAcceleratorUtility.cpp:69-89): raises the
/// accelerator's `Invoked`; when no handler marks it handled, the default action runs on the
/// accelerator's parent element (`KeyboardAutomationInvoker::InvokeAutomationAction`, e.g. a
/// Button's Click, a ToggleButton's toggle). Returns whether either handled the key.
fn raise_keyboard_accelerator_invoked(
    accelerator: &Strong<DependencyObject>,
    accelerator_parent_element: &Strong<DependencyObject>,
) -> bool {
    crate::keyboard_accelerator::raise_keyboard_accelerator_invoked(
        accelerator,
        accelerator_parent_element,
    ) || crate::keyboard_automation_invoker::invoke_automation_action(accelerator_parent_element)
}

/// An accelerator that matches the key, and the element of its collection.
type FoundAccelerator = (Strong<DependencyObject>, Strong<DependencyObject>);

/// The search of `ProcessAllLiveAccelerators`: walks the live accelerator collections in order to the
/// first enabled, visible match that the policy accepts.
fn find_live_accelerator(
    original_key: u32,
    key_modifiers: u32,
    all_live_accelerators: &[LiveAcceleratorCollection],
    owner: Option<&Strong<DependencyObject>>,
    policy_fn: KeyboardAcceleratorPolicyFn,
    focused_element: Option<&Strong<DependencyObject>>,
    is_call_from_try_invoke: bool,
) -> Option<FoundAccelerator> {
    // Dead collections need no cleanup here: every collection in the list was collected from a
    // live tree and stays alive in the snapshot.
    for live in all_live_accelerators {
        let Some(accelerator_parent) = live.collection.parent() else {
            continue;
        };
        for accelerator in KeyboardAcceleratorCollection::items(&live.collection) {
            if policy_fn(&accelerator, owner)
                && should_raise_accelerator_event(
                    original_key,
                    key_modifiers,
                    &accelerator,
                    &live.visibility_owner,
                )
            {
                // If the parent is disabled search for the next accelerator with enabled parent.
                if is_ui_element(&accelerator_parent) && !is_enabled(&accelerator_parent) {
                    continue;
                }
                // Through TryInvokeKeyboardAccelerator the whole subtree is traversed, so a match
                // whose ScopeOwner is not the focused element or one of its ancestors is skipped.
                if is_call_from_try_invoke
                    && is_accelerator_locally_scoped(focused_element, &accelerator)
                {
                    continue; // check for another accelerator.
                }
                // We found an accelerator to try invoking - even if it wasn't handled, we don't
                // need to look any further.
                return Some((accelerator, accelerator_parent));
            }
        }
    }
    None
}

/// One entry of the content root's live accelerator list (`KACollectionAndRefCountPair`).
#[derive(Clone)]
pub(crate) struct LiveAcceleratorCollection {
    collection: Strong<DependencyObject>,
    /// The element `ShouldRaiseAcceleratorEvent` checks for visibility: the collection's first
    /// live ancestor, or, for a dead-entered collection whose parent chain does not reach the
    /// live tree (content of a closed flyout), the live element holding the flyout.
    visibility_owner: Strong<DependencyObject>,
}

/// The flyouts an element's Enter reaches through its object-valued properties:
/// `UIElement.ContextFlyout`, `Button.Flyout` and the attached `FlyoutBase.AttachedFlyout`.
// ponytail: WinUI enters every object-valued property; only these three can hold a flyout in
// this port. Walk the element's effective values if another flyout-valued property arrives.
fn flyouts_of(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let mut flyouts = Vec::new();
    if let Value::Object(flyout) = element.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) {
        flyouts.push(flyout);
    }
    if is_assignable_from(TypeIndex(TYPE_BUTTON), element.type_index())
        && let Value::Object(flyout) = element.get_value(PropertyIndex(PROP_BUTTON_FLYOUT))
    {
        flyouts.push(flyout);
    }
    if let Some(flyout) = crate::flyout_base::get_attached_flyout(element) {
        flyouts.push(flyout);
    }
    flyouts
}

/// The elements a dead enter reaches from `object` besides its visual children: a flyout's
/// content (`CFlyout::EnterImpl`) or menu items (`CMenuFlyout::EnterImpl`), and a
/// `MenuFlyoutSubItem`'s items (`CMenuFlyoutSubItem::EnterImpl`).
fn dead_enter_targets(object: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    if crate::menu_flyout_sub_item::MenuFlyoutSubItem::is_menu_flyout_sub_item(object) {
        return crate::menu_flyout::keyboard_accelerator_flyout_items(
            &crate::menu_flyout_sub_item::MenuFlyoutSubItem::items(object),
        );
    }
    if crate::menu_flyout::MenuFlyout::is_menu_flyout(object) {
        return crate::menu_flyout::keyboard_accelerator_flyout_items(
            &crate::menu_flyout::MenuFlyout::items(object),
        );
    }
    crate::flyout::keyboard_accelerator_content(object)
        .into_iter()
        .collect()
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

/// The first live element on `element`'s parent chain, `element` included.
fn first_live_ancestor(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if is_live(&node) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

/// The accelerator collections in the live tree rooted at `root`, in pre-order (WinUI's live
/// collection registration order), with the dead-entered collections of the flyouts the live
/// elements hold (an element's properties enter before its children, `CDependencyObject::
/// EnterImpl` before `CUIElement::EnterImpl`'s child walk). A flyout shared by several elements
/// or reachable from its own content registers once (T-08-50: no endless walk).
fn live_accelerator_collections(root: &Strong<DependencyObject>) -> Vec<LiveAcceleratorCollection> {
    let mut collections = Vec::new();
    let mut visited = HashSet::new();
    // (element, the live element whose property started the dead enter, if any)
    let mut stack: Vec<(Strong<DependencyObject>, Option<Strong<DependencyObject>>)> =
        vec![(root.clone(), None)];
    while let Some((element, dead_enter_origin)) = stack.pop() {
        if dead_enter_origin.is_none() && !is_live(&element) {
            continue;
        }
        if !visited.insert(address(&element)) {
            continue;
        }
        if let Value::Object(collection) =
            element.get_value(PropertyIndex(PROP_UIELEMENT_KEYBOARDACCELERATORS))
            && KeyboardAcceleratorCollection::is_collection(&collection)
        {
            let visibility_owner = first_live_ancestor(&element)
                .or_else(|| dead_enter_origin.clone())
                .unwrap_or_else(|| element.clone());
            collections.push(LiveAcceleratorCollection {
                collection,
                visibility_owner,
            });
        }
        let origin = dead_enter_origin.unwrap_or_else(|| element.clone());
        let children = children_of(&element);
        stack.extend(
            children
                .into_iter()
                .rev()
                .map(|child| (child, (!is_live(&element)).then(|| origin.clone()))),
        );
        let mut targets = dead_enter_targets(&element);
        for flyout in flyouts_of(&element) {
            if visited.insert(address(&flyout)) {
                targets.extend(dead_enter_targets(&flyout));
            }
        }
        stack.extend(
            targets
                .into_iter()
                .rev()
                .map(|target| (target, Some(origin.clone()))),
        );
    }
    collections
}

/// The search of `KeyboardAcceleratorUtility::ProcessLocalAccelerators`: the accelerators in
/// `element`'s own `KeyboardAccelerators` collection. A disabled element never invokes; the first
/// matching accelerator stops the collection's search.
fn find_local_accelerator(
    original_key: u32,
    key_modifiers: u32,
    element: &Strong<DependencyObject>,
    focused_element: Option<&Strong<DependencyObject>>,
    is_call_from_try_invoke: bool,
) -> Option<FoundAccelerator> {
    // If the element is disabled, none of its accelerators are considered invocable anyway, so
    // we can bail out early in that case.
    if is_ui_element(element) && !is_enabled(element) {
        return None;
    }
    let Value::Object(collection) =
        element.get_value(PropertyIndex(PROP_UIELEMENT_KEYBOARDACCELERATORS))
    else {
        return None;
    };
    if !KeyboardAcceleratorCollection::is_collection(&collection) {
        return None;
    }
    // The collection's parent is the element that owns it; a collection set directly on the
    // property falls back to the element.
    let collection_parent = collection.parent().unwrap_or_else(|| element.clone());
    for accelerator in KeyboardAcceleratorCollection::items(&collection) {
        if should_raise_accelerator_event(
            original_key,
            key_modifiers,
            &accelerator,
            &collection_parent,
        ) {
            if is_call_from_try_invoke
                && is_accelerator_locally_scoped(focused_element, &accelerator)
            {
                continue; // check for another accelerator.
            }
            // We found an accelerator to try invoking - even if it wasn't handled, we don't
            // need to look any further.
            return Some((accelerator, collection_parent));
        }
    }
    None
}

/// The search of `KeyboardAcceleratorUtility::ProcessOwnedAccelerators`: accelerators in the root's
/// live collections whose `ScopeOwner` is `element`.
fn find_owned_accelerator(
    original_key: u32,
    key_modifiers: u32,
    all_live_accelerators: &[LiveAcceleratorCollection],
    element: &Strong<DependencyObject>,
    focused_element: Option<&Strong<DependencyObject>>,
    is_call_from_try_invoke: bool,
) -> Option<FoundAccelerator> {
    find_live_accelerator(
        original_key,
        key_modifiers,
        all_live_accelerators,
        Some(element),
        accelerator_is_owned_policy,
        focused_element,
        is_call_from_try_invoke,
    )
}

/// `KeyboardAcceleratorUtility::ProcessKeyboardAccelerators`: the per-element accelerator pass
/// in WinUI's order — local accelerators, owned accelerators, then the element's
/// `ProcessKeyboardAccelerators` event. Returns `(ran, handled, handled_should_not_impede_text_input)`;
/// `ran` also when the accelerator left the key unhandled.
pub(crate) fn process_keyboard_accelerators(
    original_key: u32,
    key_modifiers: u32,
    all_live_accelerators: &[LiveAcceleratorCollection],
    element: &Strong<DependencyObject>,
    focused_element: Option<&Strong<DependencyObject>>,
    is_call_from_try_invoke: bool,
) -> (bool, bool, bool) {
    let mut ran = false;
    let mut run = |found: Option<FoundAccelerator>| {
        ran |= found.is_some();
        found.is_some_and(|(accelerator, parent)| raise_keyboard_accelerator_invoked(&accelerator, &parent))
    };
    if run(find_local_accelerator(
        original_key,
        key_modifiers,
        element,
        focused_element,
        is_call_from_try_invoke,
    )) || run(find_owned_accelerator(
        original_key,
        key_modifiers,
        all_live_accelerators,
        element,
        focused_element,
        is_call_from_try_invoke,
    )) {
        return (true, true, false);
    }
    if is_ui_element(element) {
        // `UIElement_RaiseProcessKeyboardAccelerators`: the protected OnProcessKeyboardAccelerators
        // virtual runs first, then the public event.
        let (handled, should_not_impede) = raise_process_keyboard_accelerators(element, original_key, key_modifiers);
        return (ran, handled, should_not_impede);
    }
    (ran, false, false)
}

/// `UIElement::RaiseProcessKeyboardAcceleratorsStatic` (UIElement_Partial.cpp:1553-1591): the
/// protected `OnProcessKeyboardAccelerators` virtual runs with `Key` and `Modifiers`, and the
/// public `ProcessKeyboardAccelerators` event is raised with the same args only when the virtual
/// left them unhandled. Returns `(handled, handled_should_not_impede_text_input)`.
fn raise_process_keyboard_accelerators(
    element: &Strong<DependencyObject>,
    key: u32,
    modifiers: u32,
) -> (bool, bool) {
    let mut process_args = ProcessKeyboardAcceleratorEventArgs::new(key, modifiers);
    crate::ui_element::on_process_keyboard_accelerators_protected(element, &mut process_args);
    if process_args.handled() {
        return (true, process_args.handled_should_not_impede_text_input());
    }
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(element.clone()));
    args.set_payload(process_args);
    let routed_handled = raise_direct_event(
        element,
        EventIndex(EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS),
        &mut args,
    );
    let payload = args
        .payload::<ProcessKeyboardAcceleratorEventArgs>()
        .copied()
        .unwrap_or_default();
    (
        payload.handled() || routed_handled,
        payload.handled_should_not_impede_text_input(),
    )
}

/// The live accelerator collections of the content root that owns `root`.
pub(crate) fn live_accelerator_collections_for_root(
    root: &ContentRoot,
) -> Vec<LiveAcceleratorCollection> {
    match root.root_visual() {
        Some(root_visual) => live_accelerator_collections(&root_visual),
        None => Vec::new(),
    }
}

/// `UIElement::TryInvokeKeyboardAcceleratorImpl` (`UIElement_Partial.cpp:1617`): searches
/// `element`'s subtree depth-first, calling `ProcessKeyboardAccelerators` on each enabled
/// UIElement with `isCallFromTryInvoke = true`, and writes the outcome into `args`.
pub fn try_invoke_keyboard_accelerator(
    element: &Strong<DependencyObject>,
    args: &mut ProcessKeyboardAcceleratorEventArgs,
) {
    let key = args.key();
    let modifiers = args.modifiers();
    if !is_key_valid_for_accelerators(key, map_virtual_key_modifiers_to_integers_modifiers(modifiers))
    {
        return;
    }
    // `VisualTree::GetFocusManagerForElement` / `GetContentRootForElement`: an element outside
    // every live tree (the content of a closed flyout) resolves through the main content root.
    let state = root_state_for_element(element).or_else(most_recent_root_state);
    let (focused, all_live_accelerators) = match state {
        Some(state) => (
            state.focus_state().borrow().focused_element(),
            state
                .root_visual()
                .map(|root| live_accelerator_collections(&root))
                .unwrap_or_default(),
        ),
        None => (None, Vec::new()),
    };
    let mut handled = false;
    let mut handled_should_not_impede_text_input = false;
    try_invoke_in_subtree(
        focused.as_ref(),
        element,
        &all_live_accelerators,
        key,
        modifiers,
        &mut handled,
        &mut handled_should_not_impede_text_input,
    );
    args.set_handled(handled);
    args.set_handled_should_not_impede_text_input(handled_should_not_impede_text_input);
}

/// `CUIElement::TryInvokeKeyboardAccelerator` (`uielement.cpp:15070`): process the element, then
/// recurse into each enabled UIElement child until one is handled.
fn try_invoke_in_subtree(
    focused_element: Option<&Strong<DependencyObject>>,
    element: &Strong<DependencyObject>,
    all_live_accelerators: &[LiveAcceleratorCollection],
    key: u32,
    modifiers: u32,
    handled: &mut bool,
    handled_should_not_impede_text_input: &mut bool,
) {
    let (_, element_handled, element_should_not_impede) = process_keyboard_accelerators(
        key,
        modifiers,
        all_live_accelerators,
        element,
        focused_element,
        true,
    );
    *handled |= element_handled;
    *handled_should_not_impede_text_input |= element_should_not_impede;
    if *handled {
        return;
    }
    for child in children_of(element) {
        if is_ui_element(&child) && is_enabled(&child) {
            try_invoke_in_subtree(
                focused_element,
                &child,
                all_live_accelerators,
                key,
                modifiers,
                handled,
                handled_should_not_impede_text_input,
            );
            if *handled {
                return;
            }
        }
    }
}

/// `KeyboardAcceleratorUtility::ProcessGlobalAccelerators`: the accelerators with no `ScopeOwner`
/// anywhere in the root's live tree (`KeyboardInputProcessor.cpp:181-185`).
pub(crate) fn process_global_accelerators(
    root: &ContentRoot,
    original_key: u32,
    key_modifiers: u32,
) -> bool {
    let Some(root_visual) = root.root_visual() else {
        return false;
    };
    let collections = live_accelerator_collections(&root_visual);
    find_global_accelerator(original_key, key_modifiers, &collections)
        .is_some_and(|(accelerator, parent)| raise_keyboard_accelerator_invoked(&accelerator, &parent))
}

fn find_global_accelerator(
    original_key: u32,
    key_modifiers: u32,
    all_live_accelerators: &[LiveAcceleratorCollection],
) -> Option<FoundAccelerator> {
    find_live_accelerator(
        original_key,
        key_modifiers,
        all_live_accelerators,
        None,
        accelerator_is_global_policy,
        None,
        false,
    )
}

/// Before `text_control` acts on a key that it gives up (`text_editing::gives_up_key`): runs the
/// accelerator that matches, in the order of the key route, and returns whether there is one. Then the
/// key is handled and the control does nothing, whatever the handler says (D-11). The control has to
/// run it: left alone, the key would go to a ScrollViewer around it before a global accelerator is
/// looked at.
pub(crate) fn run_accelerator_before_text_input(
    text_control: &Strong<DependencyObject>,
    args: &mut RoutedEventArgs,
) -> bool {
    let Some((key, modifiers)) = args.payload::<KeyRoutedEventArgs>().map(|args| (args.key(), args.modifiers())) else {
        return false;
    };
    if !crate::text_editing::gives_up_key(key, modifiers) {
        return false;
    }
    // One of the control itself, or with the control as its scope, has run already.
    if accelerator_ran(args) {
        args.set_handled(true);
        return true;
    }
    let Some(mut top) = root_state_for_element(text_control).and_then(|state| state.root_visual()) else {
        return false;
    };
    let mut route = Vec::new();
    let mut current = text_control.parent();
    while let Some(element) = current {
        // Nothing behind a modal dialog runs (`ContentDialog::OnLayoutRootProcessKeyboardAccelerators`).
        if is_assignable_from(TypeIndex(TYPE_CONTENTDIALOG), element.type_index()) {
            top = crate::control::Control::template_root(&element).unwrap_or(element);
            break;
        }
        current = element.parent();
        route.push(element);
    }
    let collections = live_accelerator_collections(&top);
    let found = route
        .iter()
        .find_map(|element| {
            find_local_accelerator(key, modifiers, element, None, false)
                .or_else(|| find_owned_accelerator(key, modifiers, &collections, element, None, false))
        })
        .or_else(|| find_global_accelerator(key, modifiers, &collections));
    let Some((accelerator, parent)) = found else {
        return false;
    };
    set_accelerator_ran(args);
    args.set_handled(true);
    raise_keyboard_accelerator_invoked(&accelerator, &parent);
    true
}

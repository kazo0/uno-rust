//! Keyboard accelerator matching and the global accelerator search (TREE-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/KeyboardAccelerator/KeyboardAcceleratorUtility.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/KeyboardAccelerator/KeyboardAcceleratorUtility.mux.cs
//!
//! `ProcessGlobalAccelerators` (`KeyboardInputProcessor.cpp:181-185`) runs after
//! `ProcessXCPKeydown` returns: when the key is still unhandled and valid for accelerators
//! (`IsKeyValidForAccelerators`), every accelerator in the root's live tree with no `ScopeOwner`
//! (`AcceleratorIsGlobalPolicy`) is matched and the first enabled, visible match is invoked.
//! The live tree is walked from the root visual in pre-order, the same order WinUI registers
//! live collections (`KeyboardAcceleratorCollection.Enter`).
//!
//! Every candidate list is snapshotted before an `Invoked` handler runs (T-05-41): a handler may
//! remove or add accelerators without a borrow panic or an endless walk. The first matching
//! accelerator in a collection is tried even when its handler leaves `Handled` false
//! (`ProcessAllLiveAccelerators`: "We found an accelerator to try invoking - even if it wasn't
//! handled, we don't need to look any further").

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_UIELEMENT_KEYBOARDACCELERATORS;
use uno_props::{DependencyObject, Value};

use crate::content_root::ContentRoot;
use crate::focus_properties::{are_all_ancestors_visible, is_enabled, is_visible};
use crate::keyboard::{
    VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT,
    VIRTUAL_KEY_MODIFIER_WINDOWS,
};
use crate::keyboard_accelerator::{
    KeyboardAccelerator, KeyboardAcceleratorCollection, raise_keyboard_accelerator_invoked,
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
    let is_oem_symbol_key = VK_OEM_1 <= original_key && original_key < VK_OEM_3;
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

/// `ProcessAllLiveAccelerators`: walks the live accelerator collections in order; the first
/// enabled, visible match that the policy accepts is invoked. Returns whether it was handled.
fn process_all_live_accelerators(
    original_key: u32,
    key_modifiers: u32,
    all_live_accelerators: &[Strong<DependencyObject>],
    owner: Option<&Strong<DependencyObject>>,
    policy_fn: KeyboardAcceleratorPolicyFn,
    focused_element: Option<&Strong<DependencyObject>>,
    is_call_from_try_invoke: bool,
) -> bool {
    // Snapshot every candidate before raising any event (T-05-41): an `Invoked` handler may
    // mutate a collection. Dead collections need no cleanup here: every collection in the list
    // was collected from a live tree and stays alive in the snapshot.
    let candidates: Vec<(Strong<DependencyObject>, Vec<Strong<DependencyObject>>)> =
        all_live_accelerators
            .iter()
            .filter_map(|collection| {
                let parent = collection.parent()?;
                Some((parent, KeyboardAcceleratorCollection::items(collection)))
            })
            .collect();
    for (accelerator_parent, accelerators) in candidates {
        for accelerator in accelerators {
            if policy_fn(&accelerator, owner)
                && should_raise_accelerator_event(
                    original_key,
                    key_modifiers,
                    &accelerator,
                    &accelerator_parent,
                )
            {
                // If the parent is disabled search for the next accelerator with enabled parent.
                if is_ui_element(&accelerator_parent) && !is_enabled(&accelerator_parent) {
                    continue;
                }
                // Locally scoped accelerators are skipped only when TryInvoke traverses the whole
                // subtree (`IsAcceleratorLocallyScoped`, added by the ordered search).
                let _ = (focused_element, is_call_from_try_invoke);
                // We found an accelerator to try invoking - even if it wasn't handled, we don't
                // need to look any further.
                return raise_keyboard_accelerator_invoked(&accelerator, &accelerator_parent);
            }
        }
    }
    false
}

/// The accelerator collections in the live tree rooted at `root`, in pre-order (WinUI's live
/// collection registration order).
fn live_accelerator_collections(root: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let mut collections = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(element) = stack.pop() {
        if !is_live(&element) {
            continue;
        }
        if let Value::Object(collection) =
            element.get_value(PropertyIndex(PROP_UIELEMENT_KEYBOARDACCELERATORS))
            && KeyboardAcceleratorCollection::is_collection(&collection)
        {
            collections.push(collection);
        }
        let children = children_of(&element);
        stack.extend(children.into_iter().rev());
    }
    collections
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
    process_all_live_accelerators(
        original_key,
        key_modifiers,
        &collections,
        None,
        accelerator_is_global_policy,
        None,
        false,
    )
}

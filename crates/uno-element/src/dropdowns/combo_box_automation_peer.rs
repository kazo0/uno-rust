//! `Microsoft.UI.Xaml.Automation.Peers.ComboBoxAutomationPeer` and
//! `ComboBoxItemAutomationPeer` (A11Y-01, CTRL-04, SC4).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ComboBoxAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ComboBoxItemAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ComboBoxAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ComboBoxAutomationPeer, Microsoft.UI.Xaml.Automation.Peers.ComboBoxItemAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleComboBox.cs
//!
//! `ComboBoxAutomationPeer` derives from `SelectorAutomationPeer` (so the Selection and
//! ItemContainer patterns come from the base) and adds the **ExpandCollapse** pattern
//! (`GetPatternCore` returns the peer for `PatternInterface.ExpandCollapse`; `Expand`/`Collapse`
//! set `IsDropDownOpen`; `ExpandCollapseState` reports Expanded/Collapsed), the **Value** pattern
//! when the ComboBox is editable (`IsReadOnly` is `!IsEnabled || !IsEditable`; `Value` is
//! `SelectionBoxItem`; `SetValue` fails with `InvalidOperation`), class name `"ComboBox"`,
//! control type `ComboBox`, name from `Header`, help text from `PlaceholderText` when nothing is
//! selected, and children: the realised item peers while the dropdown is open, with the
//! editable TextBox peer first.
//!
//! `ComboBoxItemAutomationPeer` derives from `FrameworkElementAutomationPeer` with the
//! SelectionItem pattern (its `Select` selects the item and collapses the ComboBox, like WinUI's
//! `ComboBoxItemDataAutomationPeer::SelectImpl`), class name `"ComboBoxItem"` and control type
//! `ListItem`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_COMBOBOX_HEADER, PROP_COMBOBOX_ISDROPDOWNOPEN, PROP_COMBOBOX_PLACEHOLDERTEXT, PROP_COMBOBOX_SELECTIONBOXITEM,
    PROP_CONTROL_ISENABLED, PROP_SELECTOR_SELECTEDINDEX, TYPE_COMBOBOX,
    TYPE_COMBOBOXAUTOMATIONPEER, TYPE_COMBOBOXITEMAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{
    ExpandCollapseProviderFns, PATTERN_EXPAND_COLLAPSE, PATTERN_VALUE, PatternProviders,
    SelectionItemProviderFns, ValueProviderFns,
};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer,
};
use crate::dropdowns::combo_box;
use crate::items_control::ItemsControl;
use crate::selectors::selector;
use crate::selectors::selector_automation_peer::{
    SELECTOR_AUTOMATION_PEER_VTABLE, item_add_to_selection,
    item_get_pattern_core, item_is_selected, item_remove_from_selection, item_selection_container,
    item_level, item_position_in_set, item_size_of_set, selector_get_pattern_core,
};

type Peer = Strong<DependencyObject>;
type R<T> = AutomationResult<T>;

/// `AutomationControlType.ComboBox`.
const CONTROL_TYPE_COMBO_BOX: i64 = 3;
/// `AutomationControlType.ListItem`.
const CONTROL_TYPE_LIST_ITEM: i64 = 7;
/// `ExpandCollapseState.Collapsed`.
const EXPAND_COLLAPSE_COLLAPSED: i64 = 0;
/// `ExpandCollapseState.Expanded`.
const EXPAND_COLLAPSE_EXPANDED: i64 = 1;

static EXPAND_COLLAPSE: ExpandCollapseProviderFns = ExpandCollapseProviderFns {
    collapse,
    expand,
    expand_collapse_state,
};

static VALUE: ValueProviderFns = ValueProviderFns {
    is_read_only,
    set_value,
    value,
};

static COMBO_BOX_ITEM_SELECTION_ITEM: SelectionItemProviderFns = SelectionItemProviderFns {
    add_to_selection: item_add_to_selection,
    is_selected: item_is_selected,
    remove_from_selection: item_remove_from_selection,
    select: item_select,
    selection_container: item_selection_container,
};

static COMBO_BOX_PATTERNS: PatternProviders = PatternProviders {
    expand_collapse: Some(&EXPAND_COLLAPSE),
    value: Some(&VALUE),
    ..PatternProviders::NONE
};

static COMBO_BOX_ITEM_PATTERNS: PatternProviders = PatternProviders {
    selection_item: Some(&COMBO_BOX_ITEM_SELECTION_ITEM),
    ..PatternProviders::NONE
};

static COMBO_BOX_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_children_core: Some(get_children_core),
    get_class_name_core: Some(get_class_name_core),
    get_name_core: Some(get_name_core),
    get_help_text_core: Some(get_help_text_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&COMBO_BOX_PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static COMBO_BOX_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMBOBOXAUTOMATIONPEER),
    base: Some(&SELECTOR_AUTOMATION_PEER_VTABLE),
    overrides: Some(&COMBO_BOX_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn owner_combo(peer: &Peer) -> R<Option<Strong<DependencyObject>>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(is_combo_box_type(&owner).then_some(owner))
}

fn is_combo_box_type(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_COMBOBOX), element.type_index())
}

/// `ComboBoxAutomationPeer::GetPatternCore` (ComboBoxAutomationPeer_Partial.cpp:60-100).
fn get_pattern_core(peer: &Peer, pattern: i64) -> R<Option<Peer>> {
    if pattern == PATTERN_EXPAND_COLLAPSE {
        return Ok(Some(peer.clone()));
    }
    if pattern == PATTERN_VALUE {
        let owner = FrameworkElementAutomationPeer::owner(peer)?;
        return Ok(combo_box::is_editable(&owner).then(|| peer.clone()));
    }
    selector_get_pattern_core(peer, pattern)
}

/// `ComboBoxAutomationPeer::GetChildrenCore` (:102-175): the item peers while the dropdown is
/// open, and the editable TextBox peer first when editable.
fn get_children_core(peer: &Peer) -> R<Vec<Peer>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let mut children = Vec::new();
    if combo_box::is_drop_down_open(&owner) {
        let count = selector::item_values(&owner).len() as u32;
        for index in 0..count {
            if let Some(container) = ItemsControl::container_from_index(&owner, index)
                && let Some(item_peer) = FrameworkElementAutomationPeer::create_peer_for_element(&container)
            {
                children.push(item_peer);
            }
        }
    }
    if combo_box::is_editable(&owner)
        && let Some(editable) = combo_box::editable_text(&owner)
        && let Some(editable_peer) = FrameworkElementAutomationPeer::create_peer_for_element(&editable)
    {
        children.insert(0, editable_peer);
    }
    Ok(children)
}

/// `ComboBoxAutomationPeer::GetClassNameCore` (:177-185).
fn get_class_name_core(_peer: &Peer) -> R<String> {
    Ok("ComboBox".to_owned())
}

/// `ComboBoxAutomationPeer::GetNameCore` (:187-211): the base name, else the Header.
fn get_name_core(peer: &Peer) -> R<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    if !name.is_empty() {
        return Ok(name);
    }
    let Some(owner) = owner_combo(peer)? else {
        return Ok(String::new());
    };
    Ok(value_string(&owner.get_value(PropertyIndex(PROP_COMBOBOX_HEADER))))
}

/// `ComboBoxAutomationPeer::GetAutomationControlTypeCore` (:213-220).
fn get_automation_control_type_core(_peer: &Peer) -> R<i64> {
    Ok(CONTROL_TYPE_COMBO_BOX)
}

/// `ComboBoxAutomationPeer::GetHelpTextCore` (:222-247): the base help text, else the
/// PlaceholderText while nothing is selected.
fn get_help_text_core(peer: &Peer) -> R<String> {
    let help = FrameworkElementAutomationPeer::get_help_text_core(peer)?;
    if !help.is_empty() {
        return Ok(help);
    }
    let Some(owner) = owner_combo(peer)? else {
        return Ok(String::new());
    };
    let selected_index = match owner.get_value(PropertyIndex(PROP_SELECTOR_SELECTEDINDEX)) {
        Value::I32(index) => index,
        _ => -1,
    };
    if selected_index < 0 {
        return Ok(value_string(
            &owner.get_value(PropertyIndex(PROP_COMBOBOX_PLACEHOLDERTEXT)),
        ));
    }
    Ok(String::new())
}

/// `ExpandCollapseState` (ComboBoxAutomationPeer_Partial.cpp:294-306).
fn expand_collapse_state(peer: &Peer) -> R<i64> {
    Ok(match owner_combo(peer)? {
        Some(owner) if combo_box::is_drop_down_open(&owner) => EXPAND_COLLAPSE_EXPANDED,
        _ => EXPAND_COLLAPSE_COLLAPSED,
    })
}

/// `Expand` (:272-282).
fn expand(peer: &Peer) -> R<()> {
    if let Some(owner) = owner_combo(peer)? {
        let _ = owner.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(true));
    }
    Ok(())
}

/// `Collapse` (:284-294).
fn collapse(peer: &Peer) -> R<()> {
    if let Some(owner) = owner_combo(peer)? {
        let _ = owner.set_value(PropertyIndex(PROP_COMBOBOX_ISDROPDOWNOPEN), Value::Bool(false));
    }
    Ok(())
}

/// `IValueProvider.IsReadOnly` (:249-270).
fn is_read_only(peer: &Peer) -> R<bool> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let enabled = matches!(owner.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true));
    Ok(!enabled || !combo_box::is_editable(&owner))
}

/// `IValueProvider.SetValue` (:272-282): an editable ComboBox's value is read-only through UIA.
fn set_value(_peer: &Peer, _value: &str) -> R<()> {
    Err(AutomationError::InvalidOperation)
}

/// `IValueProvider.Value`: the selection box item's string form.
fn value(peer: &Peer) -> R<String> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(value_string(
        &owner.get_value(PropertyIndex(PROP_COMBOBOX_SELECTIONBOXITEM)),
    ))
}

/// A `Value`'s string form (`FrameworkElement.GetStringFromObject` for the value kinds the port
/// carries).
pub(crate) fn value_string(value: &Value) -> String {
    match value {
        Value::Str(text) => text.to_string(),
        Value::I32(number) => number.to_string(),
        Value::I64(number) => number.to_string(),
        Value::F64(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Enum(number) => number.to_string(),
        Value::Object(object) => {
            if is_assignable_from(TypeIndex(uno_meta::tables::TYPE_CONTENTCONTROL), object.type_index()) {
                value_string(&crate::content_control::ContentControl::content(object))
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

/// `ComboBoxItemDataAutomationPeer::SelectImpl`: select the item and collapse the ComboBox.
fn item_select(peer: &Peer) -> R<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let selector = selector::parent_selector(&owner).ok_or(AutomationError::ElementNotAvailable)?;
    let index = ItemsControl::index_from_container(&selector, &owner);
    if index < 0 {
        return Err(AutomationError::ElementNotAvailable);
    }
    selector::request_set_index(&selector, index);
    if combo_box::is_combo_box(&selector) {
        combo_box::on_item_clicked(&selector);
    }
    Ok(())
}

/// `ComboBoxItemAutomationPeer::GetPatternCore`: SelectionItem when the parent selector has the
/// Selection pattern.
fn item_pattern_core(peer: &Peer, pattern: i64) -> R<Option<Peer>> {
    item_get_pattern_core(peer, pattern)
}

fn item_class_name(_peer: &Peer) -> R<String> {
    Ok("ComboBoxItem".to_owned())
}

fn item_control_type(_peer: &Peer) -> R<i64> {
    Ok(CONTROL_TYPE_LIST_ITEM)
}

static COMBO_BOX_ITEM_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(item_pattern_core),
    get_position_in_set_core: Some(item_position_in_set),
    get_size_of_set_core: Some(item_size_of_set),
    get_level_core: Some(item_level),
    get_class_name_core: Some(item_class_name),
    get_automation_control_type_core: Some(item_control_type),
    patterns: Some(&COMBO_BOX_ITEM_PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static COMBO_BOX_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMBOBOXITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&COMBO_BOX_ITEM_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `RaiseExpandCollapseAutomationEvent` (ComboBoxAutomationPeer_Partial.cpp:308-330): an
/// `ExpandCollapseState` property change when a listener exists for `PropertyChanged`.
pub(crate) fn raise_expand_collapse_automation_event(peer: &Peer, is_open: bool) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let (old_state, new_state) = if is_open {
        (EXPAND_COLLAPSE_COLLAPSED, EXPAND_COLLAPSE_EXPANDED)
    } else {
        (EXPAND_COLLAPSE_EXPANDED, EXPAND_COLLAPSE_COLLAPSED)
    };
    AutomationPeer::raise_property_changed_event(
        peer,
        automation_property::EXPAND_COLLAPSE_STATE,
        &Value::Enum(old_state),
        &Value::Enum(new_state),
    );
}

/// `ComboBox::OnCreateAutomationPeer` (ComboBox_Partial.cpp): a `ComboBoxAutomationPeer`.
pub(super) fn on_create_automation_peer(
    combo: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        combo,
        &COMBO_BOX_AUTOMATION_PEER_VTABLE,
    ))
}

/// `ComboBoxItem::OnCreateAutomationPeer`: a `ComboBoxItemAutomationPeer`.
pub(super) fn on_create_item_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &COMBO_BOX_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}

/// Entry points for `Microsoft.UI.Xaml.Automation.Peers.ComboBoxAutomationPeer`.
pub struct ComboBoxAutomationPeer;

impl ComboBoxAutomationPeer {
    /// Creates the peer for `combo` (`ComboBox::OnCreateAutomationPeer`).
    pub fn create(combo: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_with_vtable(combo, &COMBO_BOX_AUTOMATION_PEER_VTABLE)
    }
}

//! `Microsoft.UI.Xaml.Controls.AutoSuggestBox`: the text box with an in-window suggestion
//! list (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AutoSuggestBox_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AutoSuggestBox/AutoSuggestBox.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AutoSuggestBox/AutoSuggestBox.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.AutoSuggestBox
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AutoSuggestBox.cs
//!
//! `AutoSuggestBox` extends `ItemsControl` (the suggestion source) and wraps an embedded
//! `TextBox` (`TextBox` template part) with a `Popup` (`SuggestionsPopup`) holding a `Border`
//! (`SuggestionsContainer`) and a `ListView` (`SuggestionsList`), the same composition as Uno's
//! managed control. The suggestion list opens in-window through the Phase 5 popup layer
//! (`popup.rs`, D-10): no separate OS window. `IsSuggestionListOpen` drives the popup;
//! `MaxSuggestionListHeight` bounds the popup child; the list is a `ListView` whose virtualising
//! panel realises only the visible containers (T-08-13).
//!
//! **Text and events.** Setting `Text` writes the embedded `TextBox` with reason
//! `ProgrammaticChange`; a user edit in the `TextBox` (`TextChangedEventArgs.IsUserModifyingText`)
//! raises `TextChanged` with reason `UserInput` and records `_userInput`; choosing a suggestion
//! writes the item's text (or `TextMemberPath` member) with reason `SuggestionChosen`. A
//! suggestion click or Enter raises `QuerySubmitted` with the chosen suggestion and closes the
//! list. Up/Down move the suggestion list selection (wrapping through `-1`, restoring
//! `_userInput`), Escape reverts and closes, focus loss and popup light dismiss close the list.
//!
//! **Automation.** `AutoSuggestBoxAutomationPeer` (`auto_suggest_box_automation_peer.rs`) keeps
//! WinUI's Invoke pattern and Group control type, and adds the Value pattern (CTRL-04).
//!
//! **Query button.** `SetTextBoxQueryButtonIcon` puts `QueryIcon` into the embedded TextBox's
//! `QueryButton` (a `SymbolIcon` gets FontSize 0 so it inherits the button's
//! `AutoSuggestBoxIconFontSize`) and collapses the button when there is no icon.
//!
//! Not ported: the input-pane (SIP) overlay and scroll alignment, `AutoMaximizeSuggestionArea` full-window maximisation, the
//! `UpwardTransform` list reversal, and the 150 ms TextChanged debounce timer (events are
//! raised synchronously, as Uno's managed implementation does).

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, property_by_name};
use uno_meta::tables::{
    EVENT_AUTOSUGGESTBOX_QUERYSUBMITTED, EVENT_AUTOSUGGESTBOX_SUGGESTIONCHOSEN,
    EVENT_AUTOSUGGESTBOX_TEXTCHANGED, EVENT_BUTTONBASE_CLICK, EVENT_FRAMEWORKELEMENT_LOADED,
    EVENT_FRAMEWORKELEMENT_SIZECHANGED,
    EVENT_LISTVIEWBASE_ITEMCLICK, EVENT_POPUP_CLOSED,
    EVENT_TEXTBOX_TEXTCHANGED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN,
    EVENT_UIELEMENT_LOSTFOCUS, PROP_AUTOSUGGESTBOX_HEADER, PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN,
    PROP_AUTOSUGGESTBOX_MAXSUGGESTIONLISTHEIGHT, PROP_AUTOSUGGESTBOX_PLACEHOLDERTEXT,
    PROP_AUTOSUGGESTBOX_QUERYICON, PROP_CONTENTCONTROL_CONTENT, PROP_UIELEMENT_VISIBILITY, TYPE_SYMBOLICON,
    PROP_AUTOSUGGESTBOX_TEXT, PROP_AUTOSUGGESTBOX_TEXTMEMBERPATH,
    PROP_AUTOSUGGESTBOX_UPDATETEXTONSELECT, PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_POPUP_DESIREDPLACEMENT, PROP_POPUP_ISLIGHTDISMISSENABLED, PROP_POPUP_PLACEMENTTARGET,
    PROP_POPUP_SHOULDCONSTRAINTOROOTBOUNDS, PROP_TEXTBOX_HEADER, PROP_TEXTBOX_PLACEHOLDERTEXT,
    TYPE_AUTOSUGGESTBOX, TYPE_LISTVIEW, TYPE_POPUP,
    TYPE_TEXTBOX,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::automation::FrameworkElementAutomationPeer;
use crate::host_driver::drop_dead;
use crate::icons::symbol_icon::SymbolIcon;
use crate::control::Control;
use crate::dropdowns::auto_suggest_box_automation_peer;
use crate::event_manager::{add_handler_record, raise_routed_event};
use crate::focus_events::FocusState;
use crate::focus_manager::focused_element_for;
use crate::item_collection::ItemCollection;
use crate::items_control::{ITEMS_CONTROL_VTABLE, ItemsControl, ItemsControlOverrides};
use crate::keyboard::KeyRoutedEventArgs;
use crate::popup;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::selectors::list_view_base::ItemClickEventArgs;
use crate::selectors::list_view_item::ListViewItem;
use crate::selectors::selector;
use crate::text_editing::text_box::TextChangedEventArgs;
use crate::text_editing::{TextBox, utf16_len};
use crate::ui_element::UIElement;

/// `AutoSuggestionBoxTextChangeReason.UserInput`.
pub const AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT: i64 = 0;
/// `AutoSuggestionBoxTextChangeReason.ProgrammaticChange`.
pub const AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE: i64 = 1;
/// `AutoSuggestionBoxTextChangeReason.SuggestionChosen`.
pub const AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_SUGGESTION_CHOSEN: i64 = 2;

/// `PopupPlacementMode.BottomEdgeAlignedLeft` (`Popup::PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT`).
const SUGGESTIONS_PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT: i64 = 7;
/// Any `FrameworkElement` type index (the `SuggestionsContainer` part is a `Border`).
const TYPE_FRAMEWORKELEMENT_ANY: u32 = 16;

const VK_TAB: u32 = 9;
const VK_ENTER: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_UP: u32 = 38;
const VK_DOWN: u32 = 40;

/// Per-AutoSuggestBox state (`AutoSuggestBox` members; the `ItemsControl` base owns
/// `ControlData::extra`).
#[derive(Default)]
struct AutoSuggestBoxData {
    text_box: Option<Strong<DependencyObject>>,
    popup: Option<Strong<DependencyObject>>,
    suggestions_container: Option<Strong<DependencyObject>>,
    suggestions_list: Option<Strong<DependencyObject>>,
    query_button: Option<Strong<DependencyObject>>,
    /// `_textChangeReason`: the reason for the next embedded TextBox `TextChanged`.
    pending_reason: i64,
    /// Re-entrancy guard while `Text` and `TextBox.Text` are mirrored.
    syncing: bool,
    /// `_userInput`: the text the user last typed, restored on Escape and wrap-around.
    user_input: String,
    /// `m_ignoreSelectionChanges`: ignore suggestion-list selection changes while syncing.
    ignore_selection_changes: bool,
    /// `m_suppressSuggestionListVisibility`: a popup close moving focus back into the control
    /// must not reopen the list from `GotFocus` (AutoSuggestBox_Partial.cpp:400, :951).
    suppress_suggestion_list_visibility: bool,
}

static AUTO_SUGGEST_BOX_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    get_container_for_item_override: Some(get_container_for_item),
    on_items_changed: Some(on_items_changed),
    ..ItemsControlOverrides::NONE
};

pub(crate) static AUTO_SUGGEST_BOX_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_AUTOSUGGESTBOX),
    base: Some(&ITEMS_CONTROL_VTABLE),
    create: Some(create_auto_suggest_box),
    validate_set: ITEMS_CONTROL_VTABLE.validate_set,
    on_property_changed: Some(auto_suggest_box_property_changed),
    for_each_child: ITEMS_CONTROL_VTABLE.for_each_child,
    drain_class_data: ITEMS_CONTROL_VTABLE.drain_class_data,
    overrides: Some(&AUTO_SUGGEST_BOX_OVERRIDES),
    on_apply_template: Some(on_apply_template),
    on_create_automation_peer: Some(auto_suggest_box_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_auto_suggest_box(type_index: TypeIndex) -> Strong<DependencyObject> {
    let control = ItemsControl::create_derived(type_index, &AUTO_SUGGEST_BOX_VTABLE);
    register_data(&control);
    with_data_mut(&control, |data| {
        data.pending_reason = AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE;
    });
    for (event, handler, handled_events_too) in [
        (
            EVENT_TEXTBOX_TEXTCHANGED,
            on_text_box_text_changed as RoutedEventHandlerFn,
            false,
        ),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn, true),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn, false),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn, false),
        (
            EVENT_FRAMEWORKELEMENT_SIZECHANGED,
            on_size_changed as RoutedEventHandlerFn,
            false,
        ),
    ] {
        add_handler_record(
            &control,
            EventIndex(event),
            handler,
            std::ptr::null_mut(),
            None,
            handled_events_too,
        );
    }
    control
}

thread_local! {
    static AUTO_SUGGEST_BOXES: RefCell<Vec<(Weak<DependencyObject>, AutoSuggestBoxData)>> =
        const { RefCell::new(Vec::new()) };
}

/// Adds the popup of every control to `popups`.
pub(crate) fn add_popups(popups: &mut Vec<Strong<DependencyObject>>) {
    AUTO_SUGGEST_BOXES.with_borrow(|list| popups.extend(list.iter().filter_map(|(_, data)| data.popup.clone())));
}

/// Drops the parts of controls that are gone, and says whether there was one.
pub(crate) fn drop_dead_data() -> bool {
    AUTO_SUGGEST_BOXES.with(|list| drop_dead(list, |(control, _)| control))
}

fn register_data(control: &Strong<DependencyObject>) {
    AUTO_SUGGEST_BOXES.with(|list| {
        list.borrow_mut().push((control.downgrade(), AutoSuggestBoxData::default()));
    });
}

fn with_data<R>(control: &DependencyObject, f: impl FnOnce(&AutoSuggestBoxData) -> R) -> Option<R> {
    drop_dead_data();
    AUTO_SUGGEST_BOXES.with(|list| {
        let list = list.borrow();
        let (_, data) = list
            .iter()
            .find(|(weak, _)| weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, control)))?;
        Some(f(data))
    })
}

fn with_data_mut<R>(
    control: &DependencyObject,
    f: impl FnOnce(&mut AutoSuggestBoxData) -> R,
) -> Option<R> {
    drop_dead_data();
    AUTO_SUGGEST_BOXES.with(|list| {
        let mut list = list.borrow_mut();
        let (_, data) = list
            .iter_mut()
            .find(|(weak, _)| weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, control)))?;
        Some(f(data))
    })
}

/// Whether an AutoSuggestBox control is enabled (`Control.IsEnabled`).
pub(crate) fn is_enabled(control: &DependencyObject) -> bool {
    !matches!(
        control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)),
        Value::Bool(false)
    )
}

/// Whether `object` is an `AutoSuggestBox` (or derived).
pub(crate) fn is_auto_suggest_box(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_AUTOSUGGESTBOX), object.type_index())
}

fn text_box(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(control, |data| data.text_box.clone()).flatten()
}

fn suggestions_list(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(control, |data| data.suggestions_list.clone()).flatten()
}

fn bool_property(control: &DependencyObject, property: u32, default: bool) -> bool {
    match control.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn prop_bool(control: &DependencyObject, property: u32) -> bool {
    bool_property(control, property, false)
}

/// `AutoSuggestBox.Text`.
pub fn text(control: &DependencyObject) -> String {
    match control.get_value(PropertyIndex(PROP_AUTOSUGGESTBOX_TEXT)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

/// `AutoSuggestBox.MaxSuggestionListHeight`.
pub fn max_suggestion_list_height(control: &DependencyObject) -> f64 {
    match control.get_value(PropertyIndex(PROP_AUTOSUGGESTBOX_MAXSUGGESTIONLISTHEIGHT)) {
        Value::F64(height) => height,
        _ => f64::INFINITY,
    }
}

/// `AutoSuggestBox.UpdateTextOnSelect` (default true).
pub fn update_text_on_select(control: &DependencyObject) -> bool {
    bool_property(control, PROP_AUTOSUGGESTBOX_UPDATETEXTONSELECT, true)
}

/// `AutoSuggestBox.TextMemberPath`.
pub fn text_member_path(control: &DependencyObject) -> String {
    match control.get_value(PropertyIndex(PROP_AUTOSUGGESTBOX_TEXTMEMBERPATH)) {
        Value::Str(path) => path.to_string(),
        _ => String::new(),
    }
}

/// `AutoSuggestBox.IsSuggestionListOpen`.
pub fn is_suggestion_list_open(control: &DependencyObject) -> bool {
    prop_bool(control, PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN)
}

fn display_text(value: &Value) -> String {
    match value {
        Value::Str(text) => text.to_string(),
        Value::I32(number) => number.to_string(),
        Value::I64(number) => number.to_string(),
        Value::F64(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Enum(number) => number.to_string(),
        _ => String::new(),
    }
}

/// `AutoSuggestBox.GetObjectText`: a string item is its text; another object is read through
/// `TextMemberPath` when set, else its string form.
fn object_text(item: &Value, member_path: &str) -> String {
    match item {
        Value::Str(text) => text.to_string(),
        Value::Object(object) => {
            if !member_path.is_empty()
                && let Some(property) = property_by_name(object.type_index(), member_path)
            {
                let value = object.get_value(property);
                if value != Value::Null {
                    return display_text(&value);
                }
            }
            display_text(item)
        }
        other => display_text(other),
    }
}

/// `Visibility.Visible` / `Visibility.Collapsed`.
const VISIBILITY_VISIBLE: i64 = 0;
const VISIBILITY_COLLAPSED: i64 = 1;

// --- Template ---------------------------------------------------------------------------------

/// `AutoSuggestBox::OnApplyTemplate` (AutoSuggestBox_Partial.cpp:165-358, Uno
/// AutoSuggestBox.cs:49-91): look up the TextBox, popup, suggestions container and list parts.
fn on_apply_template(control: &Strong<DependencyObject>) {
    let embedded = Control::get_template_child(control, "TextBox")
        .filter(|child| is_assignable_from(TypeIndex(TYPE_TEXTBOX), child.type_index()));
    let popup_part = Control::get_template_child(control, "SuggestionsPopup")
        .filter(|child| is_assignable_from(TypeIndex(TYPE_POPUP), child.type_index()));
    let container = Control::get_template_child(control, "SuggestionsContainer").filter(|child| {
        is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT_ANY), child.type_index())
    });
    let list = Control::get_template_child(control, "SuggestionsList")
        .filter(|child| is_assignable_from(TypeIndex(TYPE_LISTVIEW), child.type_index()));
    let query_button = embedded
        .as_ref()
        .and_then(|text_box| Control::get_template_child(text_box, "QueryButton"));

    if let Some(popup) = &popup_part {
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_PLACEMENTTARGET),
            Value::Object(control.clone()),
        );
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_DESIREDPLACEMENT),
            Value::Enum(SUGGESTIONS_PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT),
        );
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_ISLIGHTDISMISSENABLED),
            Value::Bool(true),
        );
        let _ = popup.set_value(
            PropertyIndex(PROP_POPUP_SHOULDCONSTRAINTOROOTBOUNDS),
            Value::Bool(true),
        );
        add_handler_record(
            popup,
            EventIndex(EVENT_POPUP_CLOSED),
            on_popup_closed as RoutedEventHandlerFn,
            std::ptr::null_mut(),
            None,
            false,
        );
    }
    if let Some(list) = &list {
        add_handler_record(
            list,
            EventIndex(EVENT_LISTVIEWBASE_ITEMCLICK),
            on_suggestion_item_click as RoutedEventHandlerFn,
            std::ptr::null_mut(),
            None,
            false,
        );
    }
    if let Some(button) = &query_button {
        add_handler_record(
            button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            on_query_button_click as RoutedEventHandlerFn,
            std::ptr::null_mut(),
            None,
            false,
        );
    } else if let Some(embedded) = &embedded {
        // `OnTextBoxLoaded` (AutoSuggestBox_Partial.cpp:710-740): the TextBox's own template (and
        // its QueryButton) may only exist once it has loaded.
        add_handler_record(
            embedded,
            EventIndex(EVENT_FRAMEWORKELEMENT_LOADED),
            on_text_box_loaded as RoutedEventHandlerFn,
            std::ptr::null_mut(),
            None,
            false,
        );
    }

    with_data_mut(control, |data| {
        data.text_box = embedded.clone();
        data.popup = popup_part;
        data.suggestions_container = container;
        data.suggestions_list = list;
        data.query_button = query_button;
    });
    set_text_box_query_button_icon(control);

    if let Some(embedded) = &embedded {
        sync_text_box_properties(control, embedded);
        // `UpdateTextBox`: the current `Text` is written to the template's TextBox.
        let current = text(control);
        if TextBox::text(embedded) != current {
            update_text_box_text(control, &current, AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE);
        }
    }
    layout_popup(control);
    mirror_suggestions(control);
}

/// `AutoSuggestBox::SetTextBoxQueryButtonIcon` (AutoSuggestBox_Partial.cpp:801-832): the query
/// button shows `QueryIcon` (a SymbolIcon's FontSize is set to 0 so its TextBlock inherits the
/// button's FontSize) and is collapsed when there is none.
fn set_text_box_query_button_icon(control: &DependencyObject) {
    let Some(button) = with_data(control, |data| data.query_button.clone()).flatten() else {
        return;
    };
    match control.get_value(PropertyIndex(PROP_AUTOSUGGESTBOX_QUERYICON)) {
        Value::Object(icon) => {
            if icon.type_index() == TypeIndex(TYPE_SYMBOLICON) {
                SymbolIcon::set_font_size(&icon, 0.0);
            }
            let _ = button.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(VISIBILITY_VISIBLE));
            let _ = button.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Object(icon));
        }
        _ => {
            let _ = button.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(VISIBILITY_COLLAPSED));
        }
    }
}

/// Mirrors the AutoSuggestBox properties the Fluent template binds to the embedded TextBox.
fn sync_text_box_properties(control: &DependencyObject, embedded: &DependencyObject) {
    if let Value::Str(placeholder) =
        control.get_value(PropertyIndex(PROP_AUTOSUGGESTBOX_PLACEHOLDERTEXT))
    {
        let _ = embedded.set_value(
            PropertyIndex(PROP_TEXTBOX_PLACEHOLDERTEXT),
            Value::Str(placeholder),
        );
    }
    let header = control.get_value(PropertyIndex(PROP_AUTOSUGGESTBOX_HEADER));
    if header != Value::Null {
        let _ = embedded.set_value(PropertyIndex(PROP_TEXTBOX_HEADER), header);
    }
}

// --- Text and events --------------------------------------------------------------------------

/// `UpdateTextBoxText` (AutoSuggestBox_Partial.cpp:2668-2698, Uno UpdateTextFromSuggestion):
/// writes the embedded TextBox with `reason` as the reason for the resulting TextChanged.
fn update_text_box_text(control: &Strong<DependencyObject>, new_text: &str, reason: i64) {
    let Some(embedded) = text_box(control) else {
        return;
    };
    if TextBox::text(&embedded) == new_text {
        return;
    }
    with_data_mut(control, |data| data.pending_reason = reason);
    let _ = TextBox::set_text(&embedded, new_text);
    let _ = TextBox::select(&embedded, utf16_len(new_text) as i32, 0);
    with_data_mut(control, |data| {
        data.pending_reason = AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE;
    });
}

/// `AutoSuggestBox::OnTextBoxTextChanged` (AutoSuggestBox_Partial.cpp:451-504, Uno
/// OnTextBoxTextChanged/OnTextChanged): mirror the TextBox text into `Text`, refresh the
/// suggestion list, record `_userInput` for a user edit and raise `TextChanged`.
extern "C" fn on_text_box_text_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if !is_auto_suggest_box(&control) {
        return;
    }
    let Some(embedded) = text_box(&control) else {
        return;
    };
    let from_embedded = args
        .original_source()
        .is_some_and(|source| source.ptr_eq(&embedded));
    if !from_embedded {
        return;
    }
    let new_text = TextBox::text(&embedded);
    let pending = with_data_mut(&control, |data| {
        std::mem::replace(
            &mut data.pending_reason,
            AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE,
        )
    })
    .unwrap_or(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE);
    let user_modifying = args
        .payload::<TextChangedEventArgs>()
        .is_some_and(TextChangedEventArgs::is_user_modifying_text);
    let reason = if pending != AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE {
        pending
    } else if user_modifying {
        AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT
    } else {
        AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE
    };

    with_data_mut(&control, |data| data.syncing = true);
    let _ = control.set_value(PropertyIndex(PROP_AUTOSUGGESTBOX_TEXT), Value::Str(new_text.as_str().into()));
    with_data_mut(&control, |data| data.syncing = false);

    if reason == AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT {
        with_data_mut(&control, |data| data.user_input = new_text.clone());
    }

    mirror_suggestions(&control);
    if reason == AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT {
        update_suggestion_list_visibility(&control);
    } else if suggestion_count(&control) == 0 && is_suggestion_list_open(&control) {
        let _ = control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
            Value::Bool(false),
        );
    }

    let mut event_args = RoutedEventArgs::new();
    event_args.set_original_source(Some(control.clone()));
    event_args.set_payload(AutoSuggestBoxTextChangedEventArgs {
        reason,
        original_text: new_text,
        owner: Some(control.downgrade()),
    });
    raise_routed_event(
        &control,
        EventIndex(EVENT_AUTOSUGGESTBOX_TEXTCHANGED),
        &mut event_args,
    );
}

fn auto_suggest_box_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ITEMS_CONTROL_VTABLE.on_property_changed {
        base(object, change);
    }
    let Some(control) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_AUTOSUGGESTBOX_TEXT => {
            if with_data(&control, |data| data.syncing).unwrap_or(false) {
                return;
            }
            let new_text = match &change.new_value {
                Value::Str(text) => text.to_string(),
                _ => String::new(),
            };
            update_text_box_text(
                &control,
                &new_text,
                AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE,
            );
        }
        PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN => {
            let open = matches!(change.new_value, Value::Bool(true));
            on_is_suggestion_list_open_changed(&control, open);
        }
        PROP_AUTOSUGGESTBOX_MAXSUGGESTIONLISTHEIGHT => layout_popup(&control),
        PROP_AUTOSUGGESTBOX_QUERYICON => set_text_box_query_button_icon(&control),
        PROP_AUTOSUGGESTBOX_PLACEHOLDERTEXT | PROP_AUTOSUGGESTBOX_HEADER => {
            if let Some(embedded) = text_box(&control) {
                sync_text_box_properties(&control, &embedded);
            }
        }
        _ => {}
    }
}

fn suggestion_count(control: &DependencyObject) -> usize {
    ItemCollection::size(&ItemsControl::items(control)) as usize
}

/// `UpdateSuggestionListItemsSource`: mirror the Items into the suggestion list.
fn mirror_suggestions(control: &Strong<DependencyObject>) -> usize {
    let Some(list) = suggestions_list(control) else {
        return suggestion_count(control);
    };
    let items = ItemsControl::items(control);
    let values: Vec<Value> = (0..ItemCollection::size(&items))
        .filter_map(|index| ItemCollection::get_at(&items, index).ok())
        .collect();
    let count = values.len();
    let list_items = ItemsControl::items(&list);
    let current: Vec<Value> = (0..ItemCollection::size(&list_items))
        .filter_map(|index| ItemCollection::get_at(&list_items, index).ok())
        .collect();
    if current != values {
        ItemCollection::replace_all(&list_items, values);
    }
    layout_popup(control);
    count
}

/// `UpdateSuggestionListVisibility` (AutoSuggestBox_Partial.cpp:1283-1317): the list is open
/// while there are items and `MaxSuggestionListHeight` is positive. Callers gate on the TextBox
/// being focused (UserInput typing, an items change while focused, GotFocus with text).
fn update_suggestion_list_visibility(control: &Strong<DependencyObject>) {
    let open = suggestion_count(control) > 0 && max_suggestion_list_height(control) > 0.0;
    if open != is_suggestion_list_open(control) {
        let _ = control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
            Value::Bool(open),
        );
    }
}

/// `AutoSuggestBox::OnItemsChanged` (AutoSuggestBox_Partial.cpp:1500-1563): the suggestion
/// list follows the items, visibility updates while the TextBox is focused, and the list
/// announces a layout invalidation to automation clients.
fn on_items_changed(control: &Strong<DependencyObject>, _change: uno_props::CollectionChange, _index: u32) {
    mirror_suggestions(control);
    if text_box_is_focused(control) {
        update_suggestion_list_visibility(control);
    } else if suggestion_count(control) == 0 && is_suggestion_list_open(control) {
        let _ = control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
            Value::Bool(false),
        );
    }
    raise_suggestions_layout_invalidated(control);
}

fn raise_suggestions_layout_invalidated(control: &DependencyObject) {
    use crate::automation::AutomationPeer;
    use crate::automation::automation_event_sink::EVENT_LAYOUT_INVALIDATED;
    if !AutomationPeer::listener_exists(EVENT_LAYOUT_INVALIDATED) {
        return;
    }
    let Some(list) = suggestions_list(control) else {
        return;
    };
    if let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(&list) {
        AutomationPeer::raise_automation_event(&peer, EVENT_LAYOUT_INVALIDATED);
    }
}

/// `OnSizeChanged` (AutoSuggestBox.cs:428-434): the suggestions container follows the
/// control's width.
extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    layout_popup(&control);
}

/// `AutoSuggestBox::LayoutPopup` (AutoSuggestBox.cs:180-330): the suggestions container takes
/// the control's width and the `MaxSuggestionListHeight` bound (T-08-13).
fn layout_popup(control: &DependencyObject) {
    let Some(container) = with_data(control, |data| data.suggestions_container.clone()).flatten() else {
        return;
    };
    let width = UIElement::render_size(control).width as f64;
    if width > 0.0
        && container.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)) != Value::F64(width)
    {
        let _ = container.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width));
    }
    let max_height = max_suggestion_list_height(control);
    if max_height.is_finite()
        && max_height > 0.0
        && container.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MAXHEIGHT)) != Value::F64(max_height)
    {
        let _ = container.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MAXHEIGHT),
            Value::F64(max_height),
        );
    }
}

/// `OnIsSuggestionListOpenChanged` (AutoSuggestBox_Partial.cpp:380-430): open or close the
/// template Popup in-window; closing clears the suggestion list selection.
fn on_is_suggestion_list_open_changed(control: &Strong<DependencyObject>, open: bool) {
    let Some(popup_part) = with_data(control, |data| data.popup.clone()).flatten() else {
        return;
    };
    if open {
        let _ = popup_part.set_value(
            PropertyIndex(PROP_POPUP_PLACEMENTTARGET),
            Value::Object(control.clone()),
        );
        let _ = popup_part.set_value(
            PropertyIndex(PROP_POPUP_DESIREDPLACEMENT),
            Value::Enum(SUGGESTIONS_PLACEMENT_BOTTOM_EDGE_ALIGNED_LEFT),
        );
        let _ = popup_part.set_value(
            PropertyIndex(PROP_POPUP_ISLIGHTDISMISSENABLED),
            Value::Bool(true),
        );
        layout_popup(control);
        popup::set_open(&popup_part, true);
        if let Some(embedded) = text_box(control)
            && !text_box_is_focused(control)
        {
            let _ = UIElement::focus(&embedded, FocusState::Programmatic);
        }
    } else {
        with_data_mut(control, |data| data.suppress_suggestion_list_visibility = true);
        if popup::is_open(&popup_part) {
            popup::set_open(&popup_part, false);
        }
        if let Some(list) = suggestions_list(control) {
            with_data_mut(control, |data| data.ignore_selection_changes = true);
            let _ = selector::set_selected_index(&list, -1);
            with_data_mut(control, |data| data.ignore_selection_changes = false);
        }
    }
}

/// `OnPopupClosed` (AutoSuggestBox.cs:437-440): a popup closed from outside (light dismiss)
/// syncs `IsSuggestionListOpen` back to false.
extern "C" fn on_popup_closed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let mut current = sender.parent();
    while let Some(parent) = current {
        if is_auto_suggest_box(&parent) {
            if is_suggestion_list_open(&parent) {
                let _ = parent.set_value(
                    PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
                    Value::Bool(false),
                );
            }
            return;
        }
        current = parent.parent();
    }
}

fn text_box_is_focused(control: &DependencyObject) -> bool {
    let Some(embedded) = text_box(control) else {
        return false;
    };
    focused_element_for(control).is_some_and(|focused| focused.ptr_eq(&embedded))
}

fn has_focus(control: &DependencyObject) -> bool {
    let Some(focused) = focused_element_for(control) else {
        return false;
    };
    let mut current = Some(focused);
    while let Some(element) = current {
        if std::ptr::eq(&*element, control) {
            return true;
        }
        current = element.parent();
    }
    false
}

/// `OnGotFocus` (AutoSuggestBox_Partial.cpp:933-991): expand the list when the TextBox has text.
extern "C" fn on_got_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let suppressed = with_data_mut(&control, |data| {
        std::mem::replace(&mut data.suppress_suggestion_list_visibility, false)
    })
    .unwrap_or(false);
    if suppressed {
        return;
    }
    if text_box_is_focused(&control)
        && text_box(&control).is_some_and(|embedded| !TextBox::text(&embedded).is_empty())
    {
        mirror_suggestions(&control);
        update_suggestion_list_visibility(&control);
    }
}

/// `OnLostFocus` (AutoSuggestBox_Partial.cpp:885-931, Uno OnLostFocus): close the suggestion
/// list when focus leaves the control.
extern "C" fn on_lost_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if !has_focus(&control) && is_suggestion_list_open(&control) {
        let _ = control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
            Value::Bool(false),
        );
    }
}

// --- Suggestion selection ---------------------------------------------------------------------

/// `ChoseItem` (Uno AutoSuggestBox.cs:566-576): update the text (when `UpdateTextOnSelect`),
/// raise `SuggestionChosen` and move the caret to the end.
fn choose_item(control: &Strong<DependencyObject>, item: Value) {
    if update_text_on_select(control) {
        let value = object_text(&item, &text_member_path(control));
        update_text_box_text(
            control,
            &value,
            AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_SUGGESTION_CHOSEN,
        );
    }
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(control.clone()));
    args.set_payload(AutoSuggestBoxSuggestionChosenEventArgs { selected_item: item });
    raise_routed_event(
        control,
        EventIndex(EVENT_AUTOSUGGESTBOX_SUGGESTIONCHOSEN),
        &mut args,
    );
    if let Some(embedded) = text_box(control) {
        let len = utf16_len(&TextBox::text(&embedded));
        let _ = TextBox::select(&embedded, len as i32, 0);
    }
}

/// `SubmitQuery`/`SubmitSearch` (AutoSuggestBox_Partial.cpp:857-884): raise `QuerySubmitted`
/// with the query text and chosen suggestion, then close the suggestion list.
fn submit_search(control: &Strong<DependencyObject>, chosen: Option<Value>) {
    let query_text = text_box(control)
        .map(|embedded| TextBox::text(&embedded))
        .unwrap_or_else(|| text(control));
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(control.clone()));
    args.set_payload(AutoSuggestBoxQuerySubmittedEventArgs {
        chosen_suggestion: chosen.unwrap_or(Value::Null),
        query_text,
    });
    raise_routed_event(
        control,
        EventIndex(EVENT_AUTOSUGGESTBOX_QUERYSUBMITTED),
        &mut args,
    );
    let _ = control.set_value(
        PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
        Value::Bool(false),
    );
}

/// `ProgrammaticSubmitQuery`: submit the current query with no chosen suggestion.
pub(crate) fn programmatic_submit_query(control: &Strong<DependencyObject>) {
    submit_search(control, None);
}

/// `OnListViewItemClick` (AutoSuggestBox_Partial.cpp:2413-2437, Uno
/// OnSuggestionListItemClick): choosing a clicked suggestion submits it.
extern "C" fn on_suggestion_item_click(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(clicked) = args.payload::<ItemClickEventArgs>().map(ItemClickEventArgs::clicked_item) else {
        return;
    };
    let Some(control) = owning_auto_suggest_box(sender) else {
        return;
    };
    choose_item(&control, clicked.clone());
    submit_search(&control, Some(clicked));
}

/// `OnQueryButtonClick` (AutoSuggestBox_Partial.cpp:768-776): submit the current text.
/// `OnTextBoxLoaded` (AutoSuggestBox_Partial.cpp:710-740): finds the TextBox's `QueryButton`,
/// attaches the click handler once and shows the query icon.
extern "C" fn on_text_box_loaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(control) = owning_auto_suggest_box(sender) else {
        return;
    };
    if with_data(&control, |data| data.query_button.is_none()).unwrap_or(false)
        && let Some(button) = Control::get_template_child(sender, "QueryButton")
    {
        add_handler_record(
            &button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            on_query_button_click as RoutedEventHandlerFn,
            std::ptr::null_mut(),
            None,
            false,
        );
        with_data_mut(&control, |data| data.query_button = Some(button));
    }
    set_text_box_query_button_icon(&control);
}

extern "C" fn on_query_button_click(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(control) = owning_auto_suggest_box(sender) else {
        return;
    };
    submit_search(&control, None);
}

fn owning_auto_suggest_box(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = Some(Weak::from_ref(element).upgrade()?);
    while let Some(node) = current {
        if is_auto_suggest_box(&node) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

// --- Keyboard ---------------------------------------------------------------------------------

/// `OnTextBoxPostKeyDown` (Uno AutoSuggestBox.cs:491-519) / `OnKeyDown`
/// (AutoSuggestBox_Partial.cpp:993-1176). Registered with `handled_events_too`: the embedded
/// TextBox runs first and may mark Enter handled.
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    // It ran in place of the key (14-07).
    if args.handled() && crate::keyboard::accelerator_ran(args) {
        return;
    }
    let Some(control) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if !is_auto_suggest_box(&control) {
        return;
    }
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>() else {
        return;
    };
    let key = key_args.key();
    let open = is_suggestion_list_open(&control);
    match key {
        VK_ENTER => {
            let chosen = if open {
                suggestions_list(&control).and_then(|list| {
                    let item = selector::selected_item(&list);
                    (item != Value::Null).then_some(item)
                })
            } else {
                None
            };
            submit_search(&control, chosen);
            args.set_handled(true);
        }
        VK_UP | VK_DOWN if open => {
            handle_up_down_keys(&control, key);
            args.set_handled(true);
        }
        VK_ESCAPE if open => {
            revert_text_to_user_input(&control);
            let _ = control.set_value(
                PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
                Value::Bool(false),
            );
            if let Some(embedded) = text_box(&control)
                && !text_box_is_focused(&control)
            {
                let _ = UIElement::focus(&embedded, FocusState::Keyboard);
            }
            args.set_handled(true);
        }
        VK_TAB if open => {
            revert_text_to_user_input(&control);
            let _ = control.set_value(
                PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
                Value::Bool(false),
            );
        }
        _ => {}
    }
}

/// `HandleUpDownKeys` (Uno AutoSuggestBox.cs:521-548): Up/Down move the suggestion list
/// selection, wrapping through `-1` (the user's typed text).
fn handle_up_down_keys(control: &Strong<DependencyObject>, key: u32) {
    let Some(list) = suggestions_list(control) else {
        return;
    };
    let count = selector::item_values(&list).len() as i32;
    if count <= 0 {
        return;
    }
    let current = selector::selected_index(&list);
    let next = if key == VK_UP {
        current.rem_euclid(count) - if current == -1 { 0 } else { 1 }
    } else {
        let index_plus_one = current + 1;
        index_plus_one.rem_euclid(count) - if index_plus_one == count { 1 } else { 0 }
    };
    let _ = selector::set_selected_index(&list, next);
    if next == -1 {
        revert_text_to_user_input(control);
    } else {
        let item = selector::selected_item(&list);
        if item != Value::Null {
            choose_item(control, item);
        }
    }
}

/// `RevertTextToUserInput` (Uno AutoSuggestBox.cs:578-584): clear the suggestion selection
/// and restore the user's typed text as a programmatic change.
fn revert_text_to_user_input(control: &Strong<DependencyObject>) {
    if let Some(list) = suggestions_list(control) {
        with_data_mut(control, |data| data.ignore_selection_changes = true);
        let _ = selector::set_selected_index(&list, -1);
        with_data_mut(control, |data| data.ignore_selection_changes = false);
    }
    let user_input = with_data(control, |data| data.user_input.clone()).unwrap_or_default();
    update_text_box_text(
        control,
        &user_input,
        AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE,
    );
}

// --- Containers and events --------------------------------------------------------------------

fn get_container_for_item(_control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    ListViewItem::create()
}

pub use crate::dropdowns::auto_suggest_box_event_args::{
    AutoSuggestBoxQuerySubmittedEventArgs, AutoSuggestBoxSuggestionChosenEventArgs,
    AutoSuggestBoxTextChangedEventArgs,
};

/// Entry points for `Microsoft.UI.Xaml.Controls.AutoSuggestBox`; instances are
/// `Strong<DependencyObject>`.
pub struct AutoSuggestBox;

impl AutoSuggestBox {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &AUTO_SUGGEST_BOX_VTABLE
    }

    /// Creates an empty `AutoSuggestBox`.
    pub fn create() -> Strong<DependencyObject> {
        create_auto_suggest_box(TypeIndex(TYPE_AUTOSUGGESTBOX))
    }

    /// `AutoSuggestBox.Text`.
    pub fn text(control: &DependencyObject) -> String {
        text(control)
    }

    /// Sets `AutoSuggestBox.Text`.
    pub fn set_text(control: &DependencyObject, value: &str) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_AUTOSUGGESTBOX_TEXT), Value::Str(value.into()))
    }

    /// `AutoSuggestBox.MaxSuggestionListHeight`.
    pub fn max_suggestion_list_height(control: &DependencyObject) -> f64 {
        max_suggestion_list_height(control)
    }

    /// Sets `AutoSuggestBox.MaxSuggestionListHeight`.
    pub fn set_max_suggestion_list_height(
        control: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_MAXSUGGESTIONLISTHEIGHT),
            Value::F64(value),
        )
    }

    /// `AutoSuggestBox.UpdateTextOnSelect`.
    pub fn update_text_on_select(control: &DependencyObject) -> bool {
        update_text_on_select(control)
    }

    /// Sets `AutoSuggestBox.UpdateTextOnSelect`.
    pub fn set_update_text_on_select(
        control: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_UPDATETEXTONSELECT),
            Value::Bool(value),
        )
    }

    /// `AutoSuggestBox.TextMemberPath`.
    pub fn text_member_path(control: &DependencyObject) -> String {
        text_member_path(control)
    }

    /// Sets `AutoSuggestBox.TextMemberPath`.
    pub fn set_text_member_path(
        control: &DependencyObject,
        value: &str,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_TEXTMEMBERPATH),
            Value::Str(value.into()),
        )
    }

    /// `AutoSuggestBox.PlaceholderText`.
    pub fn placeholder_text(control: &DependencyObject) -> String {
        match control.get_value(PropertyIndex(PROP_AUTOSUGGESTBOX_PLACEHOLDERTEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `AutoSuggestBox.PlaceholderText`.
    pub fn set_placeholder_text(control: &DependencyObject, value: &str) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_PLACEHOLDERTEXT),
            Value::Str(value.into()),
        )
    }

    /// `AutoSuggestBox.IsSuggestionListOpen`.
    pub fn is_suggestion_list_open(control: &DependencyObject) -> bool {
        is_suggestion_list_open(control)
    }

    /// Sets `AutoSuggestBox.IsSuggestionListOpen`.
    pub fn set_is_suggestion_list_open(
        control: &DependencyObject,
        open: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
            Value::Bool(open),
        )
    }

    /// `ChoseItem` (Uno internal): choose `item` as the suggestion.
    pub fn choose_item(control: &Strong<DependencyObject>, item: Value) {
        choose_item(control, item);
    }

    /// `AutoSuggestBox.IsEnabled`.
    pub fn is_enabled(control: &DependencyObject) -> bool {
        is_enabled(control)
    }
}

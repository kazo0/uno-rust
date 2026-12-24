//! `Microsoft.UI.Xaml.Controls.PasswordBox`: the shared [`TextEditModel`] behind a masked
//! display, with the reveal button, the password input scope and its automation peer (CTRL-02,
//! CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PasswordBox_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/PasswordBox/PasswordBox.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/PasswordBox/PasswordBox.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/PasswordBox/PasswordBox.Host.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/PasswordBox/PasswordRevealMode.cs
//! Implements: Microsoft.UI.Xaml.Controls.PasswordBox
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_PasswordBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_PasswordBox.skia.cs
//!
//! WinUI's `CPasswordBox` edits through the closed windowless RichEdit, so, as for TextBox (D-05,
//! `tracking/deviations/08-04-text-input-uno-source.md`), Uno's `TextBoxCore` with
//! `ITextBoxHost.IsPassword` is the behavioural source and the shared [`TextEditModel`] owns the
//! password, the UTF-16 caret/selection and the (always empty) composition.
//!
//! **Masking.** The display `TextBlock` shows `PasswordChar` once per UTF-16 code unit of the
//! password (Uno `TextBoxView.UpdateDisplayBlockText`, `new string(passwordChar, text.Length)`),
//! so the model's UTF-16 selection maps onto the display unchanged; the cleartext is shown only
//! while revealed (`PasswordRevealMode.Visible`, or the reveal button held in `Peek`).
//! `PasswordChar` must be exactly one UTF-16 code unit (Uno `OnPasswordCharChangedPartial`); any
//! other value is refused with `PropertyError::InvalidValue`.
//!
//! **Reveal.** `OnApplyTemplate` finds `RevealButton` (PasswordBox_Partial.cpp:559) and reveals
//! while it is pressed (Uno `BeginReveal`/`EndReveal` on PointerPressed and on
//! PointerReleased/Exited/Canceled/CaptureLost, handled events too; WinUI follows the button's
//! `IsPressed`, :919-951). `ButtonStates` shows the button only while focused, non-empty and
//! `_isButtonEnabled`: on focus from unfocused, `_isButtonEnabled` becomes
//! `IsPasswordRevealButtonEnabled` when only that property is set, else true only in `Peek` with
//! an empty password (a pre-filled password cannot be revealed), and clearing the password in
//! `Peek` re-enables it (Uno `OnRevealButtonFocusStateChanged`, `OnPasswordChanged`).
//!
//! **Secrecy (T-08-07).** The password is never logged or persisted; Ctrl+C/Ctrl+X/Ctrl+Insert
//! do nothing (Uno `TextBoxCore.CopySelectionToClipboard`/`CutSelectionToClipboard` return early
//! for a password), there is no `BeforeTextChanging`/`TextChanging`/`SelectionChanged`, the
//! input scope is `Password` so the IME stays disabled (T-05-33), and the automation peer reports
//! a masked value.
//!
//! **Header.** `UpdateHeaderPresenterVisibility` realizes the deferred `HeaderContentPresenter`
//! when `Header` or `HeaderTemplate` is set and collapses it otherwise.
//!
//! Not ported: touch selection grippers, the `Description` presenter
//! beyond its template bindings, `ContextMenuOpening` and the touch selection flyout.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use uno_appmodel::clipboard::Clipboard;
use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherTimer;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_PASSWORDBOX_PASSWORDCHANGED, EVENT_PASSWORDBOX_PASTE, EVENT_UIELEMENT_CHARACTERRECEIVED,
    EVENT_UIELEMENT_CONTEXTREQUESTED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN,
    EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_RIGHTTAPPED, PROP_CONTROL_FOREGROUND,
    PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_PASSWORDBOX_CANPASTECLIPBOARDCONTENT,
    PROP_PASSWORDBOX_HEADER, PROP_PASSWORDBOX_HEADERTEMPLATE, PROP_PASSWORDBOX_ISPASSWORDREVEALBUTTONENABLED,
    PROP_PASSWORDBOX_MAXLENGTH, PROP_PASSWORDBOX_PASSWORD, PROP_PASSWORDBOX_PASSWORDCHAR,
    PROP_PASSWORDBOX_PASSWORDREVEALMODE, PROP_PASSWORDBOX_PLACEHOLDERTEXT,
    PROP_PASSWORDBOX_PREVENTKEYBOARDDISPLAYONPROGRAMMATICFOCUS,
    PROP_PASSWORDBOX_SELECTIONHIGHLIGHTCOLOR, PROP_TEXTBLOCK_TEXTWRAPPING, PROP_UIELEMENT_CONTEXTFLYOUT,
    PROP_UIELEMENT_VISIBILITY, TYPE_CONTENTCONTROL, TYPE_CONTENTPRESENTER, TYPE_FLYOUTBASE,
    TYPE_PASSWORDBOX,
};
use uno_props::events::raise_direct_event;
use uno_props::{
    ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, RoutedEventArgs,
    SolidColorBrush, StructValue, Value,
};
use uno_types::Thickness;

use super::TextEditModel;
use super::password_box_automation_peer;
use super::text_box::TextControlPasteEventArgs;
use crate::border::Border;
use crate::content_control::ContentControl;
use crate::content_presenter::ContentPresenter;
use crate::control::{CONTROL_VTABLE, Control, ControlData, control_drain_class_data, create_control_with};
use crate::documents::text_highlighter::TextHighlighter;
use crate::documents::text_highlighter_collection::TextHighlighterCollection;
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::focus_events::FocusState;
use crate::grid::Grid;
use crate::keyboard::{CharacterReceivedRoutedEventArgs, KeyRoutedEventArgs};
use crate::panel::Panel;
use crate::routed_event::{EventIndex, HandlerToken, RoutedEventHandlerFn};
use crate::text_block::{self, TextBlock};
use crate::text_input::{
    INPUT_SCOPE_PASSWORD, TextInputClient, notify_caret_changed, register_client, unregister_client,
};
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;
use crate::visual_state_manager::VisualStateManager;

/// `Windows.System.VirtualKey` values the editing keys use.
const VK_BACK: u32 = 8;
const VK_RETURN: u32 = 13;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;
const VK_INSERT: u32 = 45;
const VK_DELETE: u32 = 46;
const VK_A: u32 = 65;
const VK_C: u32 = 67;
const VK_V: u32 = 86;
const VK_X: u32 = 88;

/// `VirtualKeyModifiers` bits.
const MODIFIER_CONTROL: u32 = 1;
const MODIFIER_SHIFT: u32 = 4;

/// `Visibility.Visible` / `Visibility.Collapsed`.
const VISIBLE: i64 = 0;
const COLLAPSED: i64 = 1;

/// `PasswordRevealMode` (PasswordRevealMode.cs).
pub const PASSWORD_REVEAL_MODE_PEEK: i64 = 0;
/// `PasswordRevealMode.Hidden`: the password is always obscured.
pub const PASSWORD_REVEAL_MODE_HIDDEN: i64 = 1;
/// `PasswordRevealMode.Visible`: the password is never obscured.
pub const PASSWORD_REVEAL_MODE_VISIBLE: i64 = 2;

/// The default mask on Skia desktop (Uno `PasswordBox.DefaultPasswordChar`: U+25CF, the
/// character WinUI uses).
pub const DEFAULT_PASSWORD_CHAR: &str = "\u{25CF}";

/// Caret blink interval: 530 ms in 100-ns `TimeSpan` ticks (Uno's `CaretBlinkInterval`).
const CARET_BLINK_TICKS: i64 = 530 * 10_000;
/// Default selection highlight when `SelectionHighlightColor` is unset.
const DEFAULT_SELECTION_HIGHLIGHT: &str = "#FF0078D4";

/// Per-PasswordBox state (the `TextBoxCore`/`TextBoxView` members Uno's PasswordBox uses).
struct PasswordBoxData {
    model: TextEditModel,
    drag: Option<super::PointerDrag>,
    pending_high: Option<u16>,
    is_pointer_over: bool,
    /// `_isButtonEnabled` (Uno PasswordBox.cs).
    is_button_enabled: bool,
    /// `TextBoxView._isPasswordRevealed`.
    revealed: bool,
    editor: Option<Weak<DependencyObject>>,
    caret: Option<Weak<DependencyObject>>,
    placeholder: Option<Weak<DependencyObject>>,
    reveal_button: Option<Weak<DependencyObject>>,
    highlighter: Option<Weak<DependencyObject>>,
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
    caret_timer: Option<DispatcherTimer>,
    caret_visible: bool,
    /// Set while the control writes `Password` itself so the property hook ignores it.
    syncing: bool,
    last_editor_text: String,
}

impl Default for PasswordBoxData {
    fn default() -> Self {
        PasswordBoxData {
            model: TextEditModel::new(),
            drag: None,
            pending_high: None,
            is_pointer_over: false,
            is_button_enabled: true,
            revealed: false,
            editor: None,
            caret: None,
            placeholder: None,
            reveal_button: None,
            highlighter: None,
            part_handlers: Vec::new(),
            caret_timer: None,
            caret_visible: true,
            syncing: false,
            last_editor_text: String::new(),
        }
    }
}

thread_local! {
    /// Weak references from a client context pointer (the PasswordBox address) to the control.
    static PASSWORD_BOXES: RefCell<HashMap<usize, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

fn upgrade_ctx(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    PASSWORD_BOXES.with(|boxes| boxes.borrow().get(&(ctx as usize)).and_then(Weak::upgrade))
}

fn with_data<R>(password_box: &DependencyObject, f: impl FnOnce(&mut PasswordBoxData) -> R) -> Option<R> {
    password_box
        .class_data_mut::<ControlData, _>(|data| {
            data.extra.as_mut().and_then(|extra| extra.downcast_mut::<PasswordBoxData>()).map(f)
        })
        .flatten()
}

fn data<R: Default>(password_box: &DependencyObject, f: impl FnOnce(&PasswordBoxData) -> R) -> R {
    password_box
        .class_data::<ControlData, _>(|data| {
            data.extra.as_ref().and_then(|extra| extra.downcast_ref::<PasswordBoxData>()).map(f)
        })
        .flatten()
        .unwrap_or_default()
}

fn max_length(password_box: &DependencyObject) -> i32 {
    match password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_MAXLENGTH)) {
        Value::I32(value) => value,
        Value::F64(value) => value as i32,
        _ => 0,
    }
}

fn is_enabled(password_box: &DependencyObject) -> bool {
    !matches!(password_box.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false))
}

fn is_focused(password_box: &DependencyObject) -> bool {
    UIElement::focus_state(password_box) != FocusState::Unfocused
}

fn reveal_mode(password_box: &DependencyObject) -> i64 {
    match password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORDREVEALMODE)) {
        Value::Enum(mode) => mode,
        _ => PASSWORD_REVEAL_MODE_PEEK,
    }
}

fn is_reveal_button_enabled_property(password_box: &DependencyObject) -> bool {
    matches!(
        password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_ISPASSWORDREVEALBUTTONENABLED)),
        Value::Bool(true)
    )
}

/// `UseIsPasswordEnabledProperty`: `IsPasswordRevealButtonEnabled` is set locally and
/// `PasswordRevealMode` is not.
fn use_is_password_enabled_property(password_box: &DependencyObject) -> bool {
    !matches!(
        password_box.read_local_value(PropertyIndex(PROP_PASSWORDBOX_ISPASSWORDREVEALBUTTONENABLED)),
        LocalValue::Unset
    ) && matches!(
        password_box.read_local_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORDREVEALMODE)),
        LocalValue::Unset
    )
}

/// The mask character (`ITextBoxHost.PasswordChar`: the first unit of `PasswordChar`, or the
/// default when empty).
fn password_char(password_box: &DependencyObject) -> char {
    match password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORDCHAR)) {
        Value::Str(text) => text.chars().next(),
        _ => None,
    }
    .unwrap_or('\u{25CF}')
}

/// Whether `value` is a valid `PasswordChar`: exactly one UTF-16 code unit (`Length == 1`).
fn is_valid_password_char(value: &Value) -> bool {
    matches!(value, Value::Str(text) if text.encode_utf16().count() == 1)
}

pub(crate) static PASSWORD_BOX_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PASSWORDBOX),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_password_box),
    default_value: Some(password_box_default_value),
    validate_set: Some(password_box_validate_set),
    coerce_value: Some(password_box_coerce_value),
    on_property_changed: Some(password_box_property_changed),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(password_box_drain_class_data),
    on_apply_template: Some(password_box_on_apply_template),
    on_create_automation_peer: Some(password_box_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn password_box_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_PASSWORDBOX_PASSWORD | PROP_PASSWORDBOX_PLACEHOLDERTEXT => Some(Value::Str(String::new().into())),
        PROP_PASSWORDBOX_PASSWORDCHAR => Some(Value::Str(DEFAULT_PASSWORD_CHAR.into())),
        PROP_PASSWORDBOX_MAXLENGTH => Some(Value::I32(0)),
        PROP_PASSWORDBOX_PASSWORDREVEALMODE => Some(Value::Enum(PASSWORD_REVEAL_MODE_PEEK)),
        PROP_PASSWORDBOX_ISPASSWORDREVEALBUTTONENABLED
        | PROP_PASSWORDBOX_PREVENTKEYBOARDDISPLAYONPROGRAMMATICFOCUS => Some(Value::Bool(false)),
        PROP_PASSWORDBOX_CANPASTECLIPBOARDCONTENT => {
            Some(Value::Bool(PasswordBox::can_paste_clipboard_content(object)))
        }
        // `PasswordBox::GetDefaultValue2`: a `TextCommandBarFlyout` for both text flyouts (08-06).
        PROP_UIELEMENT_CONTEXTFLYOUT | uno_meta::tables::PROP_PASSWORDBOX_SELECTIONFLYOUT => Some(
            super::text_command_bar_flyout::default_flyout(object, property.0),
        ),
        _ => CONTROL_VTABLE.default_value.and_then(|base| base(object, property)),
    }
}

/// `PasswordChar` must be a single UTF-16 code unit (Uno throws `ArgumentException`; here a
/// typed error).
fn password_box_validate_set(
    _object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if property.0 == PROP_PASSWORDBOX_PASSWORDCHAR && !is_valid_password_char(value) {
        return Err(PropertyError::InvalidValue);
    }
    Ok(())
}

/// Coerces `Password` as `TextBoxCore.CoerceText` does for a single-line host: the text stops at
/// the first line ending and is truncated to `MaxLength` without splitting a surrogate pair.
fn password_box_coerce_value(object: &DependencyObject, property: PropertyIndex, value: Value) -> Value {
    if property.0 != PROP_PASSWORDBOX_PASSWORD {
        return value;
    }
    let raw = match value {
        Value::Str(raw) => raw.to_string(),
        _ => String::new(),
    };
    let mut model = TextEditModel::new();
    model.set_text(&raw, false, max_length(object));
    Value::Str(model.text().into())
}

fn password_box_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(password_box) = Weak::from_ref(object).upgrade() else {
        return;
    };
    if change.property.0 == PROP_CONTROL_FOREGROUND {
        if let Some(caret) = data(&password_box, |data| data.caret.as_ref().and_then(Weak::upgrade)) {
            super::refresh_caret_brush(&password_box, &caret);
        }
        return;
    }
    if data(&password_box, |data| data.syncing) {
        return;
    }
    match change.property.0 {
        PROP_PASSWORDBOX_PASSWORD => {
            let new_text = match &change.new_value {
                Value::Str(text) => text.to_string(),
                _ => String::new(),
            };
            let max = max_length(&password_box);
            with_data(&password_box, |data| {
                data.model.set_text(&new_text, false, max);
                data.pending_high = None;
            });
            after_password_changed(&password_box);
        }
        PROP_PASSWORDBOX_PASSWORDCHAR => {
            // Uno `OnPasswordCharChangedPartial`: refresh the mask; the selection survives.
            sync_ui(&password_box);
        }
        PROP_PASSWORDBOX_PASSWORDREVEALMODE | PROP_PASSWORDBOX_ISPASSWORDREVEALBUTTONENABLED => {
            check_reveal_mode_for_scope(&password_box);
        }
        PROP_PASSWORDBOX_HEADER | PROP_PASSWORDBOX_HEADERTEMPLATE => {
            update_header_presenter_visibility(&password_box);
            sync_ui(&password_box);
        }
        PROP_PASSWORDBOX_PLACEHOLDERTEXT
        | PROP_PASSWORDBOX_SELECTIONHIGHLIGHTCOLOR
        | PROP_UIELEMENT_VISIBILITY
        | PROP_CONTROL_ISENABLED => {
            if (change.property.0 == PROP_UIELEMENT_VISIBILITY
                && !matches!(change.new_value, Value::Enum(VISIBLE)))
                || !is_enabled(&password_box)
            {
                super::end_drag::<PasswordBox>(&password_box, None);
                with_data(&password_box, |data| data.is_pointer_over = false);
            }
            sync_ui(&password_box);
            update_visual_state(&password_box);
        }
        _ => {}
    }
}

fn password_box_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let parts = with_data(object, |data| {
        if let Some(timer) = data.caret_timer.take() {
            let _ = timer.stop();
        }
        data.editor = None;
        data.caret = None;
        data.placeholder = None;
        data.reveal_button = None;
        data.highlighter = None;
        std::mem::take(&mut data.part_handlers)
    })
    .unwrap_or_default();
    for (part, token) in parts {
        if let Some(part) = part.upgrade() {
            remove_handler_record(&part, token);
        }
    }
    unregister_client(object);
    // At thread exit the table may already be destroyed: nothing is left to remove then.
    let _ = PASSWORD_BOXES.try_with(|boxes| {
        boxes.borrow_mut().remove(&address(object));
    });
    control_drain_class_data(object, out);
}

fn create_password_box(type_index: TypeIndex) -> Strong<DependencyObject> {
    let password_box = create_control_with(type_index, &PASSWORD_BOX_VTABLE);
    password_box.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(PasswordBoxData::default()));
    });
    PASSWORD_BOXES.with(|boxes| {
        boxes
            .borrow_mut()
            .insert(address(&password_box), Strong::downgrade(&password_box));
    });
    for (event, handler) in [
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_CHARACTERRECEIVED, on_character_received as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_RIGHTTAPPED, on_right_tapped as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_CONTEXTREQUESTED, on_right_tapped as RoutedEventHandlerFn),
    ] {
        add_handler_record(&password_box, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    super::install_pointer_input::<PasswordBox>(&password_box);
    // The password input scope keeps the IME disabled while focused (T-05-33); the composition
    // callbacks are unreachable no-ops, as in Uno (`ITextBoxHost.RaiseTextComposition*`).
    register_client(
        &password_box,
        TextInputClient {
            ctx: address(&password_box) as *mut c_void,
            release: None,
            composition_started: on_composition_ignored,
            composition_updated: on_composition_updated_ignored,
            composition_committed: on_composition_committed_ignored,
            composition_cancelled: on_composition_ignored,
            caret_rect: on_caret_rect,
            input_scope: on_input_scope,
        },
    );
    password_box
}

// ---------------------------------------------------------------------------------------------
// Password changes

/// `OnPasswordChanged` after the model took the new password: raises `PasswordChanged`,
/// re-enables the reveal button for an emptied `Peek` box and refreshes the UI.
fn after_password_changed(password_box: &Strong<DependencyObject>) {
    let empty = data(password_box, |data| data.model.text().is_empty());
    if empty
        && (reveal_mode(password_box) == PASSWORD_REVEAL_MODE_PEEK
            || (use_is_password_enabled_property(password_box)
                && is_reveal_button_enabled_property(password_box)))
    {
        with_data(password_box, |data| data.is_button_enabled = true);
    }
    // `PasswordChanged` carries only RoutedEventArgs (Uno `ITextBoxHost.RaiseValueChanged`).
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(password_box.clone()));
    raise_direct_event(password_box, EventIndex(EVENT_PASSWORDBOX_PASSWORDCHANGED), &mut args);
    sync_ui(password_box);
    update_visual_state(password_box);
    notify_caret_changed(password_box);
}

/// Runs `op` on a scratch copy of the model; on a change commits it and syncs `Password`.
fn apply_model_op(
    password_box: &Strong<DependencyObject>,
    op: impl FnOnce(&mut TextEditModel, &mut Option<u16>, i32) -> bool,
) -> bool {
    let max = max_length(password_box);
    let old_text = data(password_box, |data| data.model.text().to_owned());
    let Some((mut scratch, mut pending)) =
        with_data(password_box, |data| (data.model.clone(), data.pending_high))
    else {
        return false;
    };
    if !op(&mut scratch, &mut pending, max) {
        with_data(password_box, |data| data.pending_high = pending);
        return false;
    }
    let text_changed = scratch.text() != old_text;
    let new_text = scratch.text().to_owned();
    with_data(password_box, |data| {
        data.model = scratch;
        data.pending_high = pending;
    });
    if text_changed {
        with_data(password_box, |data| data.syncing = true);
        let _ = password_box.set_value_internal(
            PropertyIndex(PROP_PASSWORDBOX_PASSWORD),
            Value::Str(new_text.as_str().into()),
        );
        with_data(password_box, |data| data.syncing = false);
        after_password_changed(password_box);
    } else {
        sync_ui(password_box);
        notify_caret_changed(password_box);
    }
    true
}

// ---------------------------------------------------------------------------------------------
// Reveal

/// `CheckRevealModeForScope`: `Visible` reveals; `Peek`, `Hidden` and the
/// `IsPasswordRevealButtonEnabled`-only configuration obscure.
fn check_reveal_mode_for_scope(password_box: &Strong<DependencyObject>) {
    let revealed = !use_is_password_enabled_property(password_box)
        && reveal_mode(password_box) == PASSWORD_REVEAL_MODE_VISIBLE;
    set_reveal_state(password_box, revealed);
}

/// `SetPasswordRevealState` / `TextBoxView.SetPasswordRevealState`.
fn set_reveal_state(password_box: &Strong<DependencyObject>, revealed: bool) {
    with_data(password_box, |data| data.revealed = revealed);
    sync_ui(password_box);
}

fn owning_password_box(part: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = part.parent();
    while let Some(element) = current {
        if element.type_index() == TypeIndex(TYPE_PASSWORDBOX) {
            return Weak::from_ref(&*element).upgrade();
        }
        current = element.parent();
    }
    None
}

/// `BeginReveal`: the reveal button was pressed.
extern "C" fn on_reveal_pressed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(password_box) = owning_password_box(sender) {
        set_reveal_state(&password_box, true);
    }
}

/// `EndReveal`: the reveal button was released, exited, cancelled or lost capture.
extern "C" fn on_reveal_released(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(password_box) = owning_password_box(sender) {
        check_reveal_mode_for_scope(&password_box);
    }
}

// ---------------------------------------------------------------------------------------------
// Rendering

/// The display text: the cleartext while revealed, else one mask per UTF-16 code unit.
fn display_text(password: &str, revealed: bool, mask: char) -> String {
    if revealed {
        password.to_owned()
    } else {
        std::iter::repeat_n(mask, password.encode_utf16().count()).collect()
    }
}

fn selection_brush(password_box: &DependencyObject) -> Strong<DependencyObject> {
    if let Value::Object(brush) =
        password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_SELECTIONHIGHLIGHTCOLOR))
        && SolidColorBrush::color(&brush).is_some()
    {
        return brush;
    }
    SolidColorBrush::from_string(DEFAULT_SELECTION_HIGHLIGHT)
        .unwrap_or_else(|_| SolidColorBrush::from_string("#FF000000").expect("default brush"))
}

struct UiSnapshot {
    display: String,
    empty: bool,
    start: u32,
    length: u32,
    editor: Option<Strong<DependencyObject>>,
    caret: Option<Strong<DependencyObject>>,
    placeholder: Option<Strong<DependencyObject>>,
    highlighter: Option<Strong<DependencyObject>>,
    caret_visible: bool,
}

fn snapshot(password_box: &DependencyObject) -> Option<UiSnapshot> {
    let mask = password_char(password_box);
    with_data(password_box, |data| UiSnapshot {
        display: display_text(data.model.text(), data.revealed, mask),
        empty: data.model.text().is_empty(),
        start: data.model.selection_start(),
        length: data.model.selection_length(),
        editor: data.editor.as_ref().and_then(Weak::upgrade),
        caret: data.caret.as_ref().and_then(Weak::upgrade),
        placeholder: data.placeholder.as_ref().and_then(Weak::upgrade),
        highlighter: data.highlighter.as_ref().and_then(Weak::upgrade),
        caret_visible: data.caret_visible,
    })
}

fn sync_ui(password_box: &Strong<DependencyObject>) {
    let Some(snap) = snapshot(password_box) else {
        return;
    };
    if let Some(editor) = &snap.editor {
        let changed = data(password_box, |data| data.last_editor_text != snap.display);
        if changed {
            with_data(password_box, |data| data.last_editor_text = snap.display.clone());
            let _ = TextBlock::set_text(editor, Value::Str(snap.display.as_str().into()));
        }
        let _ = editor.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXTWRAPPING), Value::Enum(0));
        if let Some(highlighter) = &snap.highlighter {
            let _ = TextHighlighter::set_background(highlighter, Some(&selection_brush(password_box)));
            TextHighlighter::clear_ranges(highlighter);
            if snap.length > 0 {
                let _ = TextHighlighter::add_range(highlighter, snap.start as i32, snap.length as i32);
            }
        }
    }
    if let Some(placeholder) = &snap.placeholder {
        let _ = placeholder.set_value(
            PropertyIndex(PROP_UIELEMENT_VISIBILITY),
            Value::Enum(if snap.empty { VISIBLE } else { COLLAPSED }),
        );
    }
    if let Some(caret) = &snap.caret {
        let show = is_focused(password_box) && is_enabled(password_box) && snap.caret_visible;
        if show {
            super::refresh_caret_brush(password_box, caret);
            let (x, y, height) = snap
                .editor
                .as_ref()
                .and_then(|editor| text_block::text_block_caret_position(editor, snap.start))
                .unwrap_or((0.0, 0.0, 16.0));
            let _ = caret.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(f64::from(height)));
            let _ = caret.set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
                Value::Struct(StructValue::Thickness(Thickness {
                    left: f64::from(x),
                    top: f64::from(y),
                    right: 0.0,
                    bottom: 0.0,
                })),
            );
        }
        let _ = caret.set_value(
            PropertyIndex(PROP_UIELEMENT_VISIBILITY),
            Value::Enum(if show { VISIBLE } else { COLLAPSED }),
        );
    }
}

/// `UpdateVisualState`: `CommonStates` as TextBox, `ButtonStates` from `CanShowButton &&
/// IsButtonEnabled` (Uno `TextBoxCore.UpdateButtonStatesCore`).
fn update_visual_state(password_box: &Strong<DependencyObject>) {
    let state = if !is_enabled(password_box) {
        "Disabled"
    } else if is_focused(password_box) {
        "Focused"
    } else if data(password_box, |data| data.is_pointer_over) {
        "PointerOver"
    } else {
        "Normal"
    };
    if crate::button::template_has_state(password_box, state) {
        VisualStateManager::go_to_state(password_box, state, false);
    }
    let button_state = if PasswordBox::is_reveal_button_visible(password_box) {
        "ButtonVisible"
    } else {
        "ButtonCollapsed"
    };
    if crate::button::template_has_state(password_box, button_state) {
        VisualStateManager::go_to_state(password_box, button_state, false);
    }
}

fn password_box_on_apply_template(password_box: &Strong<DependencyObject>) {
    super::end_drag::<PasswordBox>(password_box, None);
    let previous = with_data(password_box, |data| {
        data.editor = None;
        data.caret = None;
        data.placeholder = None;
        data.reveal_button = None;
        data.highlighter = None;
        data.last_editor_text.clear();
        std::mem::take(&mut data.part_handlers)
    })
    .unwrap_or_default();
    for (part, token) in previous {
        if let Some(part) = part.upgrade() {
            remove_handler_record(&part, token);
        }
    }

    if let Some(content_element) = Control::get_template_child(password_box, "ContentElement") {
        let editor = TextBlock::create();
        let highlighter = TextHighlighter::create();
        let collection = TextBlock::text_highlighters(&editor);
        let _ = TextHighlighterCollection::append(&collection, &highlighter);
        let caret = Border::create();
        super::refresh_caret_brush(password_box, &caret);
        let _ = caret.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(1.0));
        let _ = caret.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(16.0));
        let _ = caret.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT), Value::Enum(0));
        let _ = caret.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT), Value::Enum(0));
        let _ = caret.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(COLLAPSED));
        let container = Grid::create();
        if let Some(children) = Panel::children(&container) {
            let _ = UIElementCollection::append(&children, Value::Object(editor.clone()));
            let _ = UIElementCollection::append(&children, Value::Object(caret.clone()));
        }
        if is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), content_element.type_index()) {
            let _ = ContentControl::set_content(&content_element, Value::Object(container));
        } else if is_assignable_from(TypeIndex(TYPE_CONTENTPRESENTER), content_element.type_index()) {
            let _ = ContentPresenter::set_content(&content_element, Value::Object(container));
        }
        with_data(password_box, |data| {
            data.editor = Some(Strong::downgrade(&editor));
            data.caret = Some(Strong::downgrade(&caret));
            data.highlighter = Some(Strong::downgrade(&highlighter));
        });
    }
    if let Some(placeholder) = Control::get_template_child(password_box, "PlaceholderTextContentPresenter") {
        with_data(password_box, |data| data.placeholder = Some(Strong::downgrade(&placeholder)));
    }
    // `RegisterSetPasswordScope`: the reveal button reveals while pressed (handled events too,
    // because the button handles its own pointer events).
    if let Some(button) = Control::get_template_child(password_box, "RevealButton") {
        let mut tokens = Vec::new();
        for (event, handler) in [
            (EVENT_UIELEMENT_POINTERPRESSED, on_reveal_pressed as RoutedEventHandlerFn),
            (EVENT_UIELEMENT_POINTERRELEASED, on_reveal_released as RoutedEventHandlerFn),
            (EVENT_UIELEMENT_POINTEREXITED, on_reveal_released as RoutedEventHandlerFn),
            (EVENT_UIELEMENT_POINTERCANCELED, on_reveal_released as RoutedEventHandlerFn),
            (EVENT_UIELEMENT_POINTERCAPTURELOST, on_reveal_released as RoutedEventHandlerFn),
        ] {
            tokens.push(add_handler_record(&button, EventIndex(event), handler, std::ptr::null_mut(), None, true));
        }
        with_data(password_box, |data| {
            data.reveal_button = Some(Strong::downgrade(&button));
            for token in tokens {
                data.part_handlers.push((Strong::downgrade(&button), token));
            }
        });
    }
    update_header_presenter_visibility(password_box);
    check_reveal_mode_for_scope(password_box);
    sync_ui(password_box);
    update_visual_state(password_box);
}

/// `PasswordBox::UpdateHeaderPresenterVisibility` (PasswordBox_Partial.cpp:963-981): the
/// deferred `HeaderContentPresenter` is realized and shown when `Header` or `HeaderTemplate` is
/// set. `RequiredHeaderPresenter` is not in the pinned Fluent template.
fn update_header_presenter_visibility(password_box: &Strong<DependencyObject>) {
    if Control::template_root(password_box).is_none() {
        return;
    }
    let visible = password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_HEADER)) != Value::Null
        || password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_HEADERTEMPLATE)) != Value::Null;
    Control::conditionally_get_template_part_and_update_visibility(password_box, "HeaderContentPresenter", visible);
}

// ---------------------------------------------------------------------------------------------
// Focus, pointer and caret blink

fn start_caret_blink(password_box: &DependencyObject) {
    let ctx = address(password_box) as *mut c_void;
    with_data(password_box, |data| {
        data.caret_visible = true;
        if data.caret_timer.is_none() {
            let timer = DispatcherTimer::new();
            let _ = timer.set_interval(CARET_BLINK_TICKS);
            timer.add_tick(on_caret_blink_tick, ctx);
            data.caret_timer = Some(timer);
        }
        if let Some(timer) = &data.caret_timer {
            let _ = timer.start();
        }
    });
}

extern "C" fn on_caret_blink_tick(ctx: *mut c_void) {
    let Some(password_box) = upgrade_ctx(ctx) else {
        return;
    };
    if !is_focused(&password_box) {
        return;
    }
    with_data(&password_box, |data| data.caret_visible = !data.caret_visible);
    sync_ui(&password_box);
}

/// GotFocus: `OnRevealButtonFocusStateChanged` from unfocused recomputes `_isButtonEnabled`.
extern "C" fn on_got_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(password_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let enabled = if use_is_password_enabled_property(&password_box) {
        is_reveal_button_enabled_property(&password_box)
    } else {
        reveal_mode(&password_box) == PASSWORD_REVEAL_MODE_PEEK
            && data(&password_box, |data| data.model.text().is_empty())
    };
    with_data(&password_box, |data| data.is_button_enabled = enabled);
    start_caret_blink(&password_box);
    update_visual_state(&password_box);
    sync_ui(&password_box);
    notify_caret_changed(&password_box);
}

extern "C" fn on_lost_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(password_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    with_data(&password_box, |data| {
        data.caret_visible = false;
        if let Some(timer) = &data.caret_timer {
            let _ = timer.stop();
        }
    });
    update_visual_state(&password_box);
    sync_ui(&password_box);
}

extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(password_box) = Weak::from_ref(sender).upgrade() {
        with_data(&password_box, |data| data.is_pointer_over = true);
        update_visual_state(&password_box);
    }
}

extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(password_box) = Weak::from_ref(sender).upgrade() {
        with_data(&password_box, |data| data.is_pointer_over = false);
        update_visual_state(&password_box);
    }
}

impl super::PointerEditor for PasswordBox {
    fn display(owner: &DependencyObject) -> Option<Strong<DependencyObject>> {
        data(owner, |d| d.editor.as_ref().and_then(Weak::upgrade))
    }

    fn input<R: Default>(
        owner: &DependencyObject,
        f: impl FnOnce(&TextEditModel, &mut Option<super::PointerDrag>) -> R,
    ) -> R {
        with_data(owner, |d| f(&d.model, &mut d.drag)).unwrap_or_default()
    }

    fn select_range(owner: &Strong<DependencyObject>, start: u32, length: u32) -> bool {
        if PasswordBox::selection(owner) == (start, length) {
            return true;
        }
        start_caret_blink(owner);
        move_selection(owner, |model| {
            model.set_selection(start, length);
            true
        })
    }
}

extern "C" fn on_right_tapped(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(password_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Value::Object(flyout) = password_box.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) else {
        return;
    };
    if is_assignable_from(TypeIndex(TYPE_FLYOUTBASE), flyout.type_index())
        && crate::flyout_base::show_at(&flyout, &password_box).is_ok()
    {
        args.set_handled(true);
    }
}

// ---------------------------------------------------------------------------------------------
// Keyboard and character input

/// Moves the caret/selection through `op`; returns whether it moved. PasswordBox raises no
/// selection events (Uno `ITextBoxHost.RaiseSelectionChanging` always proceeds).
fn move_selection(password_box: &Strong<DependencyObject>, op: impl FnOnce(&mut TextEditModel) -> bool) -> bool {
    let moved = with_data(password_box, |data| op(&mut data.model)).unwrap_or(false);
    if moved {
        sync_ui(password_box);
        notify_caret_changed(password_box);
    }
    moved
}

extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(password_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>().cloned() else {
        return;
    };
    if !is_enabled(&password_box) {
        return;
    }
    let key = key_args.key();
    let modifiers = key_args.modifiers();
    let ctrl = modifiers & MODIFIER_CONTROL != 0;
    let shift = modifiers & MODIFIER_SHIFT != 0;
    let handled = match key {
        VK_BACK => apply_model_op(&password_box, |model, pending, _| {
            *pending = None;
            if ctrl { model.delete_previous_word() } else { model.delete_previous_code_point() }
        }),
        VK_DELETE => apply_model_op(&password_box, |model, pending, _| {
            *pending = None;
            if ctrl { model.delete_next_word() } else { model.delete_next_code_point() }
        }),
        VK_LEFT => move_selection(&password_box, |model| {
            if ctrl { model.move_word(false, shift) } else { model.move_left(shift) }
        }),
        VK_RIGHT => move_selection(&password_box, |model| {
            if ctrl { model.move_word(true, shift) } else { model.move_right(shift) }
        }),
        VK_HOME => move_selection(&password_box, |model| model.move_to_line_edge(false, ctrl, shift)),
        VK_END => move_selection(&password_box, |model| model.move_to_line_edge(true, ctrl, shift)),
        // Single line: Up extends to the start only with Shift; Down moves (or extends) to the end.
        VK_UP => shift
            && move_selection(&password_box, |model| {
                let (start, _) = model.selection_range();
                let changed = model.selection_start() != 0 || model.selection_length() != start;
                model.set_selection(0, start);
                changed
            }),
        VK_DOWN => move_selection(&password_box, |model| {
            let (start, end) = model.selection_range();
            let len = model.len_utf16();
            if end >= len && (shift || start == len) {
                return false;
            }
            if shift {
                model.set_selection(start, len - start);
            } else {
                model.set_selection(len, 0);
            }
            true
        }),
        VK_RETURN => true,
        VK_A if ctrl => {
            with_data(&password_box, |data| data.model.select_all());
            sync_ui(&password_box);
            notify_caret_changed(&password_box);
            true
        }
        // A password never reaches the clipboard (Uno `CopySelectionToClipboard`/
        // `CutSelectionToClipboard` return early for a password, T-08-07).
        VK_C | VK_X if ctrl => false,
        VK_INSERT if ctrl => false,
        VK_V if ctrl => {
            paste_clipboard(&password_box);
            false
        }
        VK_INSERT if shift => {
            paste_clipboard(&password_box);
            false
        }
        _ => false,
    };
    // A tap can already have placed the caret at the requested edge. Keep
    // line navigation from scrolling an ancestor when the range is unchanged.
    if handled || matches!(key, VK_HOME | VK_END) {
        args.set_handled(true);
    }
}

extern "C" fn on_character_received(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(password_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if !is_enabled(&password_box) {
        return;
    }
    let Some(character) = args
        .payload::<CharacterReceivedRoutedEventArgs>()
        .map(CharacterReceivedRoutedEventArgs::character)
    else {
        return;
    };
    if apply_model_op(&password_box, |model, pending, max| model.insert_code_unit(character, pending, max)) {
        args.set_handled(true);
    }
}

fn raise_paste(password_box: &DependencyObject) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextControlPasteEventArgs::default());
    raise_direct_event(password_box, EventIndex(EVENT_PASSWORDBOX_PASTE), &mut args);
    args.payload::<TextControlPasteEventArgs>()
        .is_some_and(TextControlPasteEventArgs::handled)
}

fn paste_clipboard(password_box: &Strong<DependencyObject>) -> bool {
    if raise_paste(password_box) {
        return false;
    }
    apply_model_op(password_box, |model, _, max| model.paste_from_clipboard(false, max))
}

// ---------------------------------------------------------------------------------------------
// IME seam: the password scope keeps the IME disabled, so composition never starts.

fn on_composition_ignored(_ctx: *mut c_void) {}

fn on_composition_updated_ignored(
    _ctx: *mut c_void,
    _text: &str,
    _caret_start: u32,
    _caret_len: u32,
    _clauses: &[uno_host::input_event::CompositionClause],
) {
}

fn on_composition_committed_ignored(_ctx: *mut c_void, _text: &str) {}

fn on_caret_rect(ctx: *mut c_void) -> uno_types::RectF {
    let fallback = uno_types::RectF {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };
    let Some(password_box) = upgrade_ctx(ctx) else {
        return fallback;
    };
    let Some(snap) = snapshot(&password_box) else {
        return fallback;
    };
    let Some(editor) = snap.editor else {
        return fallback;
    };
    let Some((x, y, height)) = text_block::text_block_caret_position(&editor, snap.start) else {
        return fallback;
    };
    let matrix = UIElement::transform_to_visual(&editor, None);
    uno_types::RectF {
        x: (matrix.m11 * f64::from(x) + matrix.m21 * f64::from(y) + matrix.offset_x) as f32,
        y: (matrix.m12 * f64::from(x) + matrix.m22 * f64::from(y) + matrix.offset_y) as f32,
        width: 1.0,
        height: height.max(1.0),
    }
}

fn on_input_scope(_ctx: *mut c_void) -> u32 {
    INPUT_SCOPE_PASSWORD
}

// ---------------------------------------------------------------------------------------------
// Public entry points

/// The commands a `TextCommandBarFlyout` offers for a PasswordBox: never Cut or Copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PasswordCommandBarState {
    /// Paste is available (the clipboard holds text).
    pub paste: bool,
    /// Select all is available (not everything is already selected).
    pub select_all: bool,
}

/// Entry points for `Microsoft.UI.Xaml.Controls.PasswordBox`.
pub struct PasswordBox;

impl PasswordBox {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PASSWORD_BOX_VTABLE
    }

    /// Creates an empty PasswordBox (`new PasswordBox()`).
    pub fn create() -> Strong<DependencyObject> {
        create_password_box(TypeIndex(TYPE_PASSWORDBOX))
    }

    /// `PasswordBox.Password` (coerced: single line, truncated to `MaxLength`).
    pub fn password(password_box: &DependencyObject) -> String {
        match password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORD)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `PasswordBox.Password`.
    pub fn set_password(password_box: &Strong<DependencyObject>, password: &str) -> Result<(), PropertyError> {
        password_box.set_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORD), Value::Str(password.into()))
    }

    /// `PasswordBox.PasswordChar`.
    pub fn password_char(password_box: &DependencyObject) -> String {
        match password_box.get_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORDCHAR)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `PasswordBox.PasswordChar`; anything but one UTF-16 code unit is
    /// `PropertyError::InvalidValue`.
    pub fn set_password_char(password_box: &Strong<DependencyObject>, value: &str) -> Result<(), PropertyError> {
        password_box.set_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORDCHAR), Value::Str(value.into()))
    }

    /// `PasswordBox.PasswordRevealMode` (`PASSWORD_REVEAL_MODE_*`).
    pub fn password_reveal_mode(password_box: &DependencyObject) -> i64 {
        reveal_mode(password_box)
    }

    /// Sets `PasswordBox.PasswordRevealMode`.
    pub fn set_password_reveal_mode(password_box: &Strong<DependencyObject>, mode: i64) -> Result<(), PropertyError> {
        password_box.set_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORDREVEALMODE), Value::Enum(mode))
    }

    /// `PasswordBox.SelectAll()`.
    pub fn select_all(password_box: &Strong<DependencyObject>) {
        with_data(password_box, |data| data.model.select_all());
        sync_ui(password_box);
        notify_caret_changed(password_box);
    }

    /// The internal `TextBoxCore.Select(start, length)` (WinUI exposes no selection API on
    /// PasswordBox): negative values are a typed error; out-of-range values clamp.
    pub fn select(password_box: &Strong<DependencyObject>, start: i32, length: i32) -> Result<(), PropertyError> {
        with_data(password_box, |data| data.model.select(start, length))
            .unwrap_or(Ok(()))
            .map_err(|_| PropertyError::InvalidValue)?;
        sync_ui(password_box);
        notify_caret_changed(password_box);
        Ok(())
    }

    /// The selection as UTF-16 `(start, length)`.
    pub fn selection(password_box: &DependencyObject) -> (u32, u32) {
        data(password_box, |data| (data.model.selection_start(), data.model.selection_length()))
    }

    /// `PasswordBox.PasteFromClipboard()`.
    pub fn paste_from_clipboard(password_box: &Strong<DependencyObject>) -> bool {
        paste_clipboard(password_box)
    }

    /// `PasswordBox.CanPasteClipboardContent`: the clipboard holds plain text.
    pub fn can_paste_clipboard_content(_password_box: &DependencyObject) -> bool {
        Clipboard::get_content().get_text().is_ok_and(|text| !text.is_empty())
    }

    /// Whether the password is currently shown in clear (`Visible`, or the reveal button held).
    pub fn is_password_revealed(password_box: &DependencyObject) -> bool {
        data(password_box, |data| data.revealed)
    }

    /// Whether `ButtonStates` shows the reveal button (`CanShowButton && IsButtonEnabled`).
    pub fn is_reveal_button_visible(password_box: &DependencyObject) -> bool {
        is_focused(password_box)
            && is_enabled(password_box)
            && data(password_box, |data| data.is_button_enabled && !data.model.text().is_empty())
    }

    /// The display TextBlock's current text (masked unless revealed), for tests.
    pub fn display_text(password_box: &DependencyObject) -> Option<String> {
        let editor = with_data(password_box, |data| data.editor.as_ref().and_then(Weak::upgrade)).flatten()?;
        match TextBlock::text(&editor) {
            Value::Str(text) => Some(text.to_string()),
            _ => Some(String::new()),
        }
    }

    /// The selection drawn as the highlighter range on the display block, when one is shown.
    pub fn selection_highlight_range(password_box: &DependencyObject) -> Option<(u32, u32)> {
        let highlighter =
            with_data(password_box, |data| data.highlighter.as_ref().and_then(Weak::upgrade)).flatten()?;
        let range = TextHighlighter::ranges_of(&highlighter).first().copied()?;
        Some((range.start_index.max(0) as u32, range.length.max(0) as u32))
    }

    /// The commands a `TextCommandBarFlyout` should offer: Cut and Copy never (T-08-07).
    pub fn command_bar_state(password_box: &DependencyObject) -> PasswordCommandBarState {
        let (start, length, len) = data(password_box, |data| {
            (data.model.selection_start(), data.model.selection_length(), data.model.len_utf16())
        });
        PasswordCommandBarState {
            paste: Self::can_paste_clipboard_content(password_box),
            select_all: len > 0 && !(start == 0 && length == len),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_counts_utf16_units_and_reveal_shows_cleartext() {
        assert_eq!(display_text("a\u{1F600}", false, '*'), "***");
        assert_eq!(display_text("abc", true, '*'), "abc");
        assert_eq!(display_text("", false, '*'), "");
    }

    #[test]
    fn password_char_must_be_one_utf16_unit() {
        assert!(is_valid_password_char(&Value::Str("*".into())));
        assert!(!is_valid_password_char(&Value::Str("".into())));
        assert!(!is_valid_password_char(&Value::Str("AB".into())));
        assert!(!is_valid_password_char(&Value::Str("\u{1F600}".into())));
        assert!(!is_valid_password_char(&Value::Null));
    }
}

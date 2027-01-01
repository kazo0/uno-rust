//! `Microsoft.UI.Xaml.Controls.NumberBox`: a templated `TextBox` (`InputBox`) with a numeric
//! `Value`, range coercion, validation, expression input, spin buttons and its automation peer
//! (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NumberBox/NumberBox.cpp
//!   winui@14364e6c src/controls/dev/NumberBox/NumberBox.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NumberBox/NumberBox.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NumberBox/NumberBox.h.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NumberBox/NumberBoxValueChangedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.NumberBox
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NumberBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NumberBox_UITest.cs
//!
//! The control wraps the template's `InputBox` TextBox, as WinUI and Uno do; the TextBox (and so
//! the shared [`super::TextEditModel`]) does all editing and NumberBox reads its text only when it
//! validates.
//! - Property changes (NumberBox.cpp `On*PropertyChanged`): `Value` coerces into
//!   `[Minimum, Maximum]` under `InvalidInputOverwritten`, raises `ValueChanged`
//!   ([`NumberBoxValueChangedEventArgs`]) and the peer's RangeValue.Value event, then rewrites the
//!   text, all under the `m_valueUpdating` guard (a nested `Value` write from a handler is stored
//!   without a second event, as in WinUI); `Minimum`/`Maximum` drag each other along
//!   (`CoerceMinimum`/`CoerceMaximum`) and re-coerce `Value`; `Text` runs `UpdateValueToText`.
//! - `ValidateInput`: the trimmed TextBox text is empty -> `Value = NaN`; otherwise it is parsed
//!   ([`number_box_parser::compute`] with `AcceptsExpression`, else the formatter's parse). A
//!   failure leaves `Value` untouched and, under `InvalidInputOverwritten`, rewrites the text from
//!   `Value`; under `Disabled` the text stays. The outcome is kept as a typed
//!   [`NumberBoxInputState`] (T-08-08): NaN, infinities and overflow never become `Value`, and no
//!   input panics.
//! - `StepValue`: validates pending text first, adds the step, wraps at the bounds with
//!   `IsWrapEnabled`, then moves the caret to the end. Spin buttons (`UpSpinButton`,
//!   `DownSpinButton`, `PopupUpSpinButton`, `PopupDownSpinButton`) step by `SmallChange`; Up/Down
//!   and PageUp/PageDown on the TextBox step by `SmallChange`/`LargeChange` (WinUI listens on
//!   PreviewKeyDown because TextBox eats Up/Down; here the handler takes handled events too);
//!   Enter on KeyUp validates and Escape restores the text.
//! - Visual states: `SpinButtonStates` (on the NumberBox and the TextBox),
//!   `UpSpinButtonEnabledStates`/`DownSpinButtonEnabledStates` and `CommonStates`.
//! - Focus: GotFocus selects all and opens the `UpDownPopup` in `Compact` mode; LostFocus
//!   validates and closes it. A NumberBox that leaves the live tree gets no LostFocus here, so
//!   [`on_element_leaving`] does the same when the text was edited.
//!
//! `NumberFormatter` is modelled as a [`NumberBoxFormatter`] of function pointers set with
//! [`NumberBox::set_number_formatter`] (WinRT `INumberFormatter2`/`INumberParser` objects do not
//! exist in this port); the default is the invariant [`number_box_parser::DECIMAL_FORMATTER`].
//!
//! Not ported: `PointerWheelChanged` stepping, the `InputScope` default (`Number`), the popup's
//! `ThemeShadow`, the localized spin-button names and the UIA name forwarding to the TextBox
//! (`ReevaluateForwardedUIAProperties`, which needs the localized "Minimum/Maximum value" strings).

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_NUMBERBOX_VALUECHANGED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN,
    EVENT_UIELEMENT_KEYUP, EVENT_UIELEMENT_LOSTFOCUS, PROP_CONTROL_ISENABLED, PROP_NUMBERBOX_ACCEPTSEXPRESSION,
    PROP_NUMBERBOX_HEADER, PROP_NUMBERBOX_HEADERTEMPLATE, PROP_NUMBERBOX_ISWRAPENABLED, PROP_NUMBERBOX_LARGECHANGE,
    PROP_NUMBERBOX_MAXIMUM, PROP_NUMBERBOX_MINIMUM, PROP_NUMBERBOX_PLACEHOLDERTEXT,
    PROP_NUMBERBOX_PREVENTKEYBOARDDISPLAYONPROGRAMMATICFOCUS, PROP_NUMBERBOX_SMALLCHANGE,
    PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE, PROP_NUMBERBOX_TEXT, PROP_NUMBERBOX_VALIDATIONMODE,
    PROP_NUMBERBOX_VALUE, TYPE_NUMBERBOX, TYPE_TEXTBOX,
};
use uno_props::events::raise_direct_event;
use uno_props::{ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, RoutedEventArgs, Value};

use super::TextBox;
use super::number_box_automation_peer;
use super::number_box_parser::{self, DECIMAL_FORMATTER, NumberBoxFormatter, NumberParseError};
use crate::control::{CONTROL_VTABLE, Control, ControlData, control_drain_class_data, create_control_with};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::keyboard::KeyRoutedEventArgs;
use crate::popup::Popup;
use crate::routed_event::{EventIndex, HandlerToken, RoutedEventHandlerFn};
use crate::visual_state_manager::VisualStateManager;

/// `NumberBoxSpinButtonPlacementMode` (NumberBox.idl:6-11).
pub const SPIN_BUTTON_PLACEMENT_HIDDEN: i64 = 0;
/// `NumberBoxSpinButtonPlacementMode.Compact`: the buttons live in the `UpDownPopup`.
pub const SPIN_BUTTON_PLACEMENT_COMPACT: i64 = 1;
/// `NumberBoxSpinButtonPlacementMode.Inline`: the buttons sit beside the text.
pub const SPIN_BUTTON_PLACEMENT_INLINE: i64 = 2;
/// `NumberBoxValidationMode.InvalidInputOverwritten` (NumberBox.idl:15-19).
pub const VALIDATION_MODE_INVALID_INPUT_OVERWRITTEN: i64 = 0;
/// `NumberBoxValidationMode.Disabled`: invalid text stays and out-of-range values are kept.
pub const VALIDATION_MODE_DISABLED: i64 = 1;

const VK_RETURN: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_PAGE_UP: u32 = 33;
const VK_PAGE_DOWN: u32 = 34;
const VK_UP: u32 = 38;
const VK_DOWN: u32 = 40;
const VK_GAMEPAD_A: u32 = 195;
const VK_GAMEPAD_B: u32 = 196;

/// `Microsoft.UI.Xaml.Controls.NumberBoxValueChangedEventArgs` payload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberBoxValueChangedEventArgs {
    old_value: f64,
    new_value: f64,
}

impl NumberBoxValueChangedEventArgs {
    /// `OldValue`.
    pub fn old_value(&self) -> f64 {
        self.old_value
    }

    /// `NewValue`.
    pub fn new_value(&self) -> f64 {
        self.new_value
    }
}

/// The outcome of the last `ValidateInput` (T-08-08).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum NumberBoxInputState {
    /// Nothing validated yet.
    #[default]
    Unvalidated,
    /// The text was empty: `Value` is NaN.
    Empty,
    /// The text parsed to this finite value.
    Valid(f64),
    /// The text was rejected; `Value` was left untouched.
    Invalid(NumberParseError),
}

/// Per-NumberBox state (NumberBox.h members).
struct NumberBoxData {
    /// `m_textBox`.
    text_box: Option<Weak<DependencyObject>>,
    /// `m_popup`.
    popup: Option<Weak<DependencyObject>>,
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
    /// `m_valueUpdating`.
    value_updating: bool,
    /// `m_textUpdating`.
    text_updating: bool,
    /// `NumberFormatter` (as a parse/format function pair).
    formatter: &'static NumberBoxFormatter,
    input_state: NumberBoxInputState,
    /// The TextBox text after the control wrote it last. Another text is an edit.
    written_text: String,
}

impl Default for NumberBoxData {
    fn default() -> Self {
        NumberBoxData {
            text_box: None,
            popup: None,
            part_handlers: Vec::new(),
            value_updating: false,
            text_updating: false,
            formatter: &DECIMAL_FORMATTER,
            input_state: NumberBoxInputState::Unvalidated,
            written_text: String::new(),
        }
    }
}

fn with_data<R>(number_box: &DependencyObject, f: impl FnOnce(&mut NumberBoxData) -> R) -> Option<R> {
    number_box
        .class_data_mut::<ControlData, _>(|data| {
            data.extra.as_mut().and_then(|extra| extra.downcast_mut::<NumberBoxData>()).map(f)
        })
        .flatten()
}

fn data<R: Default>(number_box: &DependencyObject, f: impl FnOnce(&NumberBoxData) -> R) -> R {
    number_box
        .class_data::<ControlData, _>(|data| {
            data.extra.as_ref().and_then(|extra| extra.downcast_ref::<NumberBoxData>()).map(f)
        })
        .flatten()
        .unwrap_or_default()
}

fn f64_property(number_box: &DependencyObject, property: u32) -> f64 {
    match number_box.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        Value::I32(value) => f64::from(value),
        _ => f64::NAN,
    }
}

fn enum_property(number_box: &DependencyObject, property: u32) -> i64 {
    match number_box.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

fn bool_property(number_box: &DependencyObject, property: u32) -> bool {
    matches!(number_box.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn text_box_of(number_box: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(number_box, |data| data.text_box.as_ref().and_then(Weak::upgrade)).flatten()
}

fn set_f64(number_box: &DependencyObject, property: u32, value: f64) {
    let _ = number_box.set_value(PropertyIndex(property), Value::F64(value));
}

fn go_to_state(control: &Strong<DependencyObject>, state: &str) {
    if crate::button::template_has_state(control, state) {
        VisualStateManager::go_to_state(control, state, false);
    }
}

pub(crate) static NUMBER_BOX_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NUMBERBOX),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_number_box),
    default_value: Some(number_box_default_value),
    on_property_changed: Some(number_box_property_changed),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(number_box_drain_class_data),
    on_apply_template: Some(number_box_on_apply_template),
    on_create_automation_peer: Some(number_box_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// The IDL defaults (NumberBox.idl:35-92).
fn number_box_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_NUMBERBOX_MINIMUM => Some(Value::F64(-f64::MAX)),
        PROP_NUMBERBOX_MAXIMUM => Some(Value::F64(f64::MAX)),
        PROP_NUMBERBOX_VALUE => Some(Value::F64(f64::NAN)),
        PROP_NUMBERBOX_SMALLCHANGE => Some(Value::F64(1.0)),
        PROP_NUMBERBOX_LARGECHANGE => Some(Value::F64(10.0)),
        PROP_NUMBERBOX_TEXT | PROP_NUMBERBOX_PLACEHOLDERTEXT => Some(Value::Str(String::new().into())),
        PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE => Some(Value::Enum(SPIN_BUTTON_PLACEMENT_HIDDEN)),
        PROP_NUMBERBOX_VALIDATIONMODE => Some(Value::Enum(VALIDATION_MODE_INVALID_INPUT_OVERWRITTEN)),
        PROP_NUMBERBOX_ISWRAPENABLED
        | PROP_NUMBERBOX_ACCEPTSEXPRESSION
        | PROP_NUMBERBOX_PREVENTKEYBOARDDISPLAYONPROGRAMMATICFOCUS => Some(Value::Bool(false)),
        _ => CONTROL_VTABLE.default_value.and_then(|base| base(object, property)),
    }
}

fn number_box_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(number_box) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_NUMBERBOX_VALUE => on_value_changed(&number_box, &change.old_value),
        PROP_NUMBERBOX_MINIMUM => {
            coerce_maximum(&number_box);
            coerce_value(&number_box);
            update_spin_button_enabled(&number_box);
        }
        PROP_NUMBERBOX_MAXIMUM => {
            coerce_minimum(&number_box);
            coerce_value(&number_box);
            update_spin_button_enabled(&number_box);
        }
        PROP_NUMBERBOX_SMALLCHANGE | PROP_NUMBERBOX_ISWRAPENABLED => update_spin_button_enabled(&number_box),
        PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE => update_spin_button_placement(&number_box),
        PROP_NUMBERBOX_TEXT => {
            if !data(&number_box, |data| data.text_updating) {
                update_value_to_text(&number_box);
            }
        }
        PROP_NUMBERBOX_HEADER | PROP_NUMBERBOX_HEADERTEMPLATE => update_header_presenter_state(&number_box),
        PROP_NUMBERBOX_VALIDATIONMODE => {
            validate_input(&number_box);
            update_spin_button_enabled(&number_box);
        }
        PROP_CONTROL_ISENABLED => update_visual_state_for_is_enabled_change(&number_box),
        _ => {}
    }
}

fn number_box_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let parts = with_data(object, |data| {
        data.text_box = None;
        data.popup = None;
        std::mem::take(&mut data.part_handlers)
    })
    .unwrap_or_default();
    for (part, token) in parts {
        if let Some(part) = part.upgrade() {
            remove_handler_record(&part, token);
        }
    }
    control_drain_class_data(object, out);
}

fn create_number_box(type_index: TypeIndex) -> Strong<DependencyObject> {
    let number_box = create_control_with(type_index, &NUMBER_BOX_VTABLE);
    number_box.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(NumberBoxData::default()));
    });
    add_handler_record(&number_box, EventIndex(EVENT_UIELEMENT_GOTFOCUS), on_got_focus, std::ptr::null_mut(), None, false);
    add_handler_record(&number_box, EventIndex(EVENT_UIELEMENT_LOSTFOCUS), on_lost_focus, std::ptr::null_mut(), None, false);
    number_box
}

// ---------------------------------------------------------------------------------------------
// Template

/// The NumberBox a template part belongs to (walks up to the templated parent).
fn owning_number_box(part: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = part.parent();
    while let Some(element) = current {
        if element.type_index() == TypeIndex(TYPE_NUMBERBOX) {
            return Weak::from_ref(&*element).upgrade();
        }
        current = element.parent();
    }
    None
}

/// `OnApplyTemplate` / `InitializeTemplate` (NumberBox.cpp).
fn number_box_on_apply_template(number_box: &Strong<DependencyObject>) {
    let previous = with_data(number_box, |data| {
        data.text_box = None;
        data.popup = None;
        std::mem::take(&mut data.part_handlers)
    })
    .unwrap_or_default();
    for (part, token) in previous {
        if let Some(part) = part.upgrade() {
            remove_handler_record(&part, token);
        }
    }
    let mut handlers = Vec::new();
    for (name, handler) in [
        ("DownSpinButton", on_spin_down_click as RoutedEventHandlerFn),
        ("UpSpinButton", on_spin_up_click as RoutedEventHandlerFn),
        ("PopupDownSpinButton", on_spin_down_click as RoutedEventHandlerFn),
        ("PopupUpSpinButton", on_spin_up_click as RoutedEventHandlerFn),
    ] {
        if let Some(button) = Control::get_template_child(number_box, name) {
            let token = add_handler_record(&button, EventIndex(EVENT_BUTTONBASE_CLICK), handler, std::ptr::null_mut(), None, false);
            handlers.push((Strong::downgrade(&button), token));
        }
    }
    let text_box = Control::get_template_child(number_box, "InputBox")
        .filter(|part| is_assignable_from(TypeIndex(TYPE_TEXTBOX), part.type_index()));
    if let Some(text_box) = &text_box {
        let down = add_handler_record(text_box, EventIndex(EVENT_UIELEMENT_KEYDOWN), on_text_box_key_down, std::ptr::null_mut(), None, true);
        let up = add_handler_record(text_box, EventIndex(EVENT_UIELEMENT_KEYUP), on_text_box_key_up, std::ptr::null_mut(), None, false);
        handlers.push((Strong::downgrade(text_box), down));
        handlers.push((Strong::downgrade(text_box), up));
    }
    let popup = Control::get_template_child(number_box, "UpDownPopup");
    with_data(number_box, |data| {
        data.text_box = text_box.as_ref().map(Strong::downgrade);
        data.popup = popup.as_ref().map(Strong::downgrade);
        data.part_handlers = handlers;
    });
    update_header_presenter_state(number_box);
    update_spin_button_placement(number_box);
    update_spin_button_enabled(number_box);
    update_visual_state_for_is_enabled_change(number_box);
    let value_unset = matches!(number_box.read_local_value(PropertyIndex(PROP_NUMBERBOX_VALUE)), LocalValue::Unset);
    let text_set = !matches!(number_box.read_local_value(PropertyIndex(PROP_NUMBERBOX_TEXT)), LocalValue::Unset);
    if value_unset && text_set {
        // Text was set but Value was not: Value follows the Text.
        update_value_to_text(number_box);
    } else {
        update_text_to_value(number_box);
    }
}

/// `UpdateHeaderPresenterState`: the lazy header presenter shows only for a non-empty header or
/// a header template.
fn update_header_presenter_state(number_box: &Strong<DependencyObject>) {
    let show = match number_box.get_value(PropertyIndex(PROP_NUMBERBOX_HEADER)) {
        Value::Null => false,
        Value::Str(text) => !text.is_empty(),
        _ => true,
    } || !matches!(
        number_box.get_value(PropertyIndex(PROP_NUMBERBOX_HEADERTEMPLATE)),
        Value::Null
    );
    Control::conditionally_get_template_part_and_update_visibility(number_box, "HeaderContentPresenter", show);
}

fn update_visual_state_for_is_enabled_change(number_box: &Strong<DependencyObject>) {
    let enabled = !matches!(number_box.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false));
    go_to_state(number_box, if enabled { "Normal" } else { "Disabled" });
}

/// `UpdateSpinButtonPlacement`.
fn update_spin_button_placement(number_box: &Strong<DependencyObject>) {
    let state = match enum_property(number_box, PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE) {
        SPIN_BUTTON_PLACEMENT_INLINE => "SpinButtonsVisible",
        SPIN_BUTTON_PLACEMENT_COMPACT => "SpinButtonsPopup",
        _ => "SpinButtonsCollapsed",
    };
    go_to_state(number_box, state);
    if let Some(text_box) = text_box_of(number_box) {
        go_to_state(&text_box, state);
    }
}

/// `UpdateSpinButtonEnabled`: both disabled for NaN; both enabled when wrapping or when
/// validation is disabled; otherwise by the bounds.
fn update_spin_button_enabled(number_box: &Strong<DependencyObject>) {
    let value = f64_property(number_box, PROP_NUMBERBOX_VALUE);
    let (mut up, mut down) = (false, false);
    if !value.is_nan() {
        if bool_property(number_box, PROP_NUMBERBOX_ISWRAPENABLED)
            || enum_property(number_box, PROP_NUMBERBOX_VALIDATIONMODE) != VALIDATION_MODE_INVALID_INPUT_OVERWRITTEN
        {
            (up, down) = (true, true);
        } else {
            up = value < f64_property(number_box, PROP_NUMBERBOX_MAXIMUM);
            down = value > f64_property(number_box, PROP_NUMBERBOX_MINIMUM);
        }
    }
    go_to_state(number_box, if up { "UpSpinButtonEnabled" } else { "UpSpinButtonDisabled" });
    go_to_state(number_box, if down { "DownSpinButtonEnabled" } else { "DownSpinButtonDisabled" });
}

// ---------------------------------------------------------------------------------------------
// Value, coercion and validation

/// `OnValuePropertyChanged`.
fn on_value_changed(number_box: &Strong<DependencyObject>, old: &Value) {
    if data(number_box, |data| data.value_updating) {
        return;
    }
    let old_value = match old {
        Value::F64(value) => *value,
        _ => f64::NAN,
    };
    with_data(number_box, |data| data.value_updating = true);
    coerce_value(number_box);
    let new_value = f64_property(number_box, PROP_NUMBERBOX_VALUE);
    if new_value != old_value && !(new_value.is_nan() && old_value.is_nan()) {
        // No class-data borrow is held across the handlers (re-entrant writes are stored without
        // a second event, as under WinUI's m_valueUpdating guard).
        let mut args = RoutedEventArgs::new();
        args.set_original_source(Some(number_box.clone()));
        args.set_payload(NumberBoxValueChangedEventArgs { old_value, new_value });
        raise_direct_event(number_box, EventIndex(EVENT_NUMBERBOX_VALUECHANGED), &mut args);
        number_box_automation_peer::raise_value_changed(number_box, old_value, new_value);
    }
    update_text_to_value(number_box);
    update_spin_button_enabled(number_box);
    with_data(number_box, |data| data.value_updating = false);
}

/// `CoerceMinimum`: `Minimum` follows a `Maximum` below it.
fn coerce_minimum(number_box: &Strong<DependencyObject>) {
    let max = f64_property(number_box, PROP_NUMBERBOX_MAXIMUM);
    if f64_property(number_box, PROP_NUMBERBOX_MINIMUM) > max {
        set_f64(number_box, PROP_NUMBERBOX_MINIMUM, max);
    }
}

/// `CoerceMaximum`: `Maximum` follows a `Minimum` above it.
fn coerce_maximum(number_box: &Strong<DependencyObject>) {
    let min = f64_property(number_box, PROP_NUMBERBOX_MINIMUM);
    if f64_property(number_box, PROP_NUMBERBOX_MAXIMUM) < min {
        set_f64(number_box, PROP_NUMBERBOX_MAXIMUM, min);
    }
}

/// `CoerceValue`: under `InvalidInputOverwritten` an out-of-range value moves to the nearest
/// bound (NaN stays).
fn coerce_value(number_box: &Strong<DependencyObject>) {
    let value = f64_property(number_box, PROP_NUMBERBOX_VALUE);
    let min = f64_property(number_box, PROP_NUMBERBOX_MINIMUM);
    let max = f64_property(number_box, PROP_NUMBERBOX_MAXIMUM);
    if !value.is_nan()
        && !(value >= min && value <= max)
        && enum_property(number_box, PROP_NUMBERBOX_VALIDATIONMODE) == VALIDATION_MODE_INVALID_INPUT_OVERWRITTEN
    {
        set_f64(number_box, PROP_NUMBERBOX_VALUE, if value > max { max } else { min });
    }
}

/// Shows `text`. The handlers of the TextBox may refuse or change it, so the text is read back.
fn write_text(number_box: &DependencyObject, text_box: &Strong<DependencyObject>, text: &str) {
    let _ = TextBox::set_text(text_box, text);
    let written = TextBox::text(text_box);
    with_data(number_box, |data| data.written_text = written);
}

/// `UpdateValueToText`: pushes `Text` into the TextBox and validates it.
fn update_value_to_text(number_box: &Strong<DependencyObject>) {
    if let Some(text_box) = text_box_of(number_box) {
        write_text(number_box, &text_box, &NumberBox::text(number_box));
        validate_input(number_box);
    }
}

/// `UpdateTextToValue`: the formatted, rounded `Value` (empty for NaN) into the TextBox and
/// `Text`.
fn update_text_to_value(number_box: &Strong<DependencyObject>) {
    let Some(text_box) = text_box_of(number_box) else {
        return;
    };
    let value = f64_property(number_box, PROP_NUMBERBOX_VALUE);
    let formatter = data(number_box, |data| Some(data.formatter)).unwrap_or(&DECIMAL_FORMATTER);
    let new_text = if value.is_nan() {
        String::new()
    } else {
        (formatter.format_double)(number_box_parser::round_for_display(value))
    };
    write_text(number_box, &text_box, &new_text);
    with_data(number_box, |data| data.text_updating = true);
    let _ = number_box.set_value(PropertyIndex(PROP_NUMBERBOX_TEXT), Value::Str(new_text.into()));
    with_data(number_box, |data| data.text_updating = false);
}

/// `trim` (NumberBox.cpp): the C whitespace set ` \n\r\t\f\v`.
fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\n', '\r', '\t', '\u{c}', '\u{b}'])
}

/// `ValidateInput`.
fn validate_input(number_box: &Strong<DependencyObject>) {
    let Some(text_box) = text_box_of(number_box) else {
        return;
    };
    let raw = TextBox::text(&text_box);
    let text = trim(&raw);
    if text.is_empty() {
        with_data(number_box, |data| data.input_state = NumberBoxInputState::Empty);
        set_f64(number_box, PROP_NUMBERBOX_VALUE, f64::NAN);
        return;
    }
    let formatter = data(number_box, |data| Some(data.formatter)).unwrap_or(&DECIMAL_FORMATTER);
    let parsed = if bool_property(number_box, PROP_NUMBERBOX_ACCEPTSEXPRESSION) {
        number_box_parser::compute(text, formatter.parse_double)
    } else {
        number_box_parser::parse(text, formatter.parse_double)
    };
    match parsed {
        Err(error) => {
            with_data(number_box, |data| data.input_state = NumberBoxInputState::Invalid(error));
            if enum_property(number_box, PROP_NUMBERBOX_VALIDATIONMODE) == VALIDATION_MODE_INVALID_INPUT_OVERWRITTEN {
                update_text_to_value(number_box);
            }
        }
        Ok(value) => {
            with_data(number_box, |data| data.input_state = NumberBoxInputState::Valid(value));
            if value == f64_property(number_box, PROP_NUMBERBOX_VALUE) {
                // Same value (3 typed as "1 + 2"): the text is still rewritten.
                update_text_to_value(number_box);
            } else {
                set_f64(number_box, PROP_NUMBERBOX_VALUE, value);
            }
        }
    }
}

/// `StepValue`.
fn step_value(number_box: &Strong<DependencyObject>, change: f64) {
    validate_input(number_box);
    let mut value = f64_property(number_box, PROP_NUMBERBOX_VALUE);
    if value.is_nan() {
        return;
    }
    value += change;
    if bool_property(number_box, PROP_NUMBERBOX_ISWRAPENABLED) {
        let max = f64_property(number_box, PROP_NUMBERBOX_MAXIMUM);
        let min = f64_property(number_box, PROP_NUMBERBOX_MINIMUM);
        if value > max {
            value = min;
        } else if value < min {
            value = max;
        }
    }
    set_f64(number_box, PROP_NUMBERBOX_VALUE, value);
    // `MoveCaretToTextEnd`.
    if let Some(text_box) = text_box_of(number_box) {
        let end = TextBox::text(&text_box).encode_utf16().count() as i32;
        let _ = TextBox::select(&text_box, end, 0);
    }
}

// ---------------------------------------------------------------------------------------------
// Events

extern "C" fn on_spin_down_click(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(number_box) = owning_number_box(sender) {
        let step = f64_property(&number_box, PROP_NUMBERBOX_SMALLCHANGE);
        step_value(&number_box, -step);
    }
}

extern "C" fn on_spin_up_click(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(number_box) = owning_number_box(sender) {
        let step = f64_property(&number_box, PROP_NUMBERBOX_SMALLCHANGE);
        step_value(&number_box, step);
    }
}

/// `OnNumberBoxKeyDown` (on the TextBox, handled events too, standing in for PreviewKeyDown).
extern "C" fn on_text_box_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    // It ran in place of the key (14-07).
    if args.handled() && crate::keyboard::accelerator_ran(args) {
        return;
    }
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::original_key) else {
        return;
    };
    let Some(number_box) = owning_number_box(sender) else {
        return;
    };
    let (property, sign) = match key {
        VK_UP => (PROP_NUMBERBOX_SMALLCHANGE, 1.0),
        VK_DOWN => (PROP_NUMBERBOX_SMALLCHANGE, -1.0),
        VK_PAGE_UP => (PROP_NUMBERBOX_LARGECHANGE, 1.0),
        VK_PAGE_DOWN => (PROP_NUMBERBOX_LARGECHANGE, -1.0),
        _ => return,
    };
    let step = f64_property(&number_box, property);
    step_value(&number_box, sign * step);
    args.set_handled(true);
}

/// `OnNumberBoxKeyUp`: Enter validates, Escape restores the text from `Value`.
extern "C" fn on_text_box_key_up(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::original_key) else {
        return;
    };
    let Some(number_box) = owning_number_box(sender) else {
        return;
    };
    match key {
        VK_RETURN | VK_GAMEPAD_A => validate_input(&number_box),
        VK_ESCAPE | VK_GAMEPAD_B => update_text_to_value(&number_box),
        _ => return,
    }
    args.set_handled(true);
}

/// `OnNumberBoxGotFocus`: selects the text; opens the popup in `Compact` mode.
extern "C" fn on_got_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(number_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if let Some(text_box) = text_box_of(&number_box) {
        TextBox::select_all(&text_box);
    }
    if enum_property(&number_box, PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE) == SPIN_BUTTON_PLACEMENT_COMPACT
        && let Some(popup) = with_data(&number_box, |data| data.popup.as_ref().and_then(Weak::upgrade)).flatten()
    {
        let _ = Popup::set_is_open(&popup, true);
    }
}

/// `OnNumberBoxLostFocus`: validates and closes the popup.
extern "C" fn on_lost_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(number_box) = Weak::from_ref(sender).upgrade() {
        validate_and_close_popup(&number_box);
    }
}

fn validate_and_close_popup(number_box: &Strong<DependencyObject>) {
    validate_input(number_box);
    if let Some(popup) = with_data(number_box, |data| data.popup.as_ref().and_then(Weak::upgrade)).flatten() {
        let _ = Popup::set_is_open(&popup, false);
    }
}

/// `element` leaves the live tree. WinUI raises its LostFocus one dispatcher pass later
/// (Control.cpp:372-396, eventmgr.cpp:1083-1107), which commits the text. The port drops that
/// event, so an edit is committed now, before the bindings of the NumberBox let go of their
/// sources. Without an edit nothing is: the shown text is rounded, and `Value` would change. While
/// `Value` changes, the text is either committed already or about to be replaced.
pub(crate) fn on_element_leaving(element: &Strong<DependencyObject>) {
    if !is_assignable_from(TypeIndex(TYPE_NUMBERBOX), element.type_index()) {
        return;
    }
    let Some(text_box) = text_box_of(element) else { return };
    let text = TextBox::text(&text_box);
    if with_data(element, |data| !data.value_updating && data.written_text != text) == Some(true) {
        validate_and_close_popup(element);
    }
}

// ---------------------------------------------------------------------------------------------
// Public entry points

/// Entry points for `Microsoft.UI.Xaml.Controls.NumberBox`.
pub struct NumberBox;

impl NumberBox {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NUMBER_BOX_VTABLE
    }

    /// Creates a NumberBox (`new NumberBox()`).
    pub fn create() -> Strong<DependencyObject> {
        create_number_box(TypeIndex(TYPE_NUMBERBOX))
    }

    /// `NumberBox.Value` (NaN when empty).
    pub fn value(number_box: &DependencyObject) -> f64 {
        f64_property(number_box, PROP_NUMBERBOX_VALUE)
    }

    /// Sets `NumberBox.Value` (coerced into range under `InvalidInputOverwritten`).
    pub fn set_value(number_box: &Strong<DependencyObject>, value: f64) -> Result<(), PropertyError> {
        number_box.set_value(PropertyIndex(PROP_NUMBERBOX_VALUE), Value::F64(value))
    }

    /// `NumberBox.Minimum`.
    pub fn minimum(number_box: &DependencyObject) -> f64 {
        f64_property(number_box, PROP_NUMBERBOX_MINIMUM)
    }

    /// Sets `NumberBox.Minimum` (a lower `Maximum` follows it).
    pub fn set_minimum(number_box: &Strong<DependencyObject>, value: f64) -> Result<(), PropertyError> {
        number_box.set_value(PropertyIndex(PROP_NUMBERBOX_MINIMUM), Value::F64(value))
    }

    /// `NumberBox.Maximum`.
    pub fn maximum(number_box: &DependencyObject) -> f64 {
        f64_property(number_box, PROP_NUMBERBOX_MAXIMUM)
    }

    /// Sets `NumberBox.Maximum` (a higher `Minimum` follows it).
    pub fn set_maximum(number_box: &Strong<DependencyObject>, value: f64) -> Result<(), PropertyError> {
        number_box.set_value(PropertyIndex(PROP_NUMBERBOX_MAXIMUM), Value::F64(value))
    }

    /// `NumberBox.SmallChange`.
    pub fn small_change(number_box: &DependencyObject) -> f64 {
        f64_property(number_box, PROP_NUMBERBOX_SMALLCHANGE)
    }

    /// `NumberBox.LargeChange`.
    pub fn large_change(number_box: &DependencyObject) -> f64 {
        f64_property(number_box, PROP_NUMBERBOX_LARGECHANGE)
    }

    /// `NumberBox.Text` (the last validated, formatted text).
    pub fn text(number_box: &DependencyObject) -> String {
        match number_box.get_value(PropertyIndex(PROP_NUMBERBOX_TEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `NumberBox.Text`: pushed to the TextBox and validated.
    pub fn set_text(number_box: &Strong<DependencyObject>, text: &str) -> Result<(), PropertyError> {
        number_box.set_value(PropertyIndex(PROP_NUMBERBOX_TEXT), Value::Str(text.into()))
    }

    /// `NumberFormatter`: replaces the formatter and rewrites the text
    /// (`OnNumberFormatterPropertyChanged`).
    pub fn set_number_formatter(number_box: &Strong<DependencyObject>, formatter: &'static NumberBoxFormatter) {
        with_data(number_box, |data| data.formatter = formatter);
        update_text_to_value(number_box);
    }

    /// The outcome of the last validation (typed; never a panic, T-08-08).
    pub fn input_state(number_box: &DependencyObject) -> NumberBoxInputState {
        data(number_box, |data| data.input_state)
    }

    /// The templated `InputBox` TextBox, when the template has one.
    pub fn text_box(number_box: &DependencyObject) -> Option<Strong<DependencyObject>> {
        text_box_of(number_box)
    }

    /// Validates the TextBox text now (what LostFocus and Enter do).
    pub fn validate(number_box: &Strong<DependencyObject>) {
        validate_input(number_box);
    }
}

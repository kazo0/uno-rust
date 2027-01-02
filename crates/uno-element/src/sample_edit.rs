//! Sample edit element (TREE-09, D-06, D-07): a focusable code-built element that proves the
//! internal text-input client seam.
//!
//! This is a sample for D-06/D-07, not public WinUI API and not `TextBox` (D-06, D-08). It
//! renders committed text and the open IME composition through the existing `TextBlock`: the
//! inlines are rebuilt on every change as `Run(before caret)`, `Underline(Run(composition))`,
//! `Run(after caret)`. Committed text arrives through the registered [`TextInputClient`];
//! plain printable characters arrive as `CharacterReceived` and Backspace deletes the previous
//! code point. No text is ever logged or persisted (T-05-33).
//!
//! Compiled only behind the `sample-edit` Cargo feature (binary-size rule); it is not in the
//! API model.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_CHARACTERRECEIVED, EVENT_UIELEMENT_KEYDOWN, PROP_TEXTBLOCK_FONTFAMILY,
    PROP_TEXTBLOCK_FONTSIZE,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{DependencyObject, Value};
use uno_types::RectF;

use crate::border::Border;
use crate::content_control::ContentControl;
use crate::font_family::FontFamily;
use crate::inline_collection::InlineCollection;
use crate::keyboard::{CharacterReceivedRoutedEventArgs, KeyRoutedEventArgs};
use crate::routed_event::EventIndex;
use crate::run::Run;
use crate::span::Underline;
use crate::text_block::TextBlock;
use crate::text_input::{
    INPUT_SCOPE_DEFAULT, TextInputClient, notify_caret_changed, register_client,
};
use crate::ui_element::UIElement;

/// `Windows.System.VirtualKey::Back`.
const VK_BACK: u32 = 8;
/// `InputScopeNameValue::Default` (the sample takes plain text).
const SAMPLE_INPUT_SCOPE: u32 = INPUT_SCOPE_DEFAULT;

/// Per-element sample state, keyed by the element's address. The callbacks receive the address
/// as their context pointer (never dereferenced; this crate is `forbid(unsafe_code)`).
///
/// ponytail: the registry keeps the element alive until the app ends; a real control
/// stores its state on the object, add that when `TextBox` implements the seam in Phase 8.
struct EditState {
    element: Strong<DependencyObject>,
    text_block: Strong<DependencyObject>,
    /// Committed text.
    text: String,
    /// Caret offset in UTF-16 code units into `text`.
    caret: u32,
    /// The open IME composition text (empty when none).
    composition: String,
    /// A high surrogate received from `CharacterReceived` waiting for its low half.
    pending_high: Option<u16>,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static EDITS: ManuallyDrop<RefCell<HashMap<usize, EditState>>> = ManuallyDrop::new(RefCell::new(HashMap::new()));
}

/// Lets go of every element, for an app that ends.
pub(crate) fn clear() {
    drop(EDITS.with(|it| it.take()));
}

fn ctx_of(element: &DependencyObject) -> *mut c_void {
    element as *const DependencyObject as usize as *mut c_void
}

fn with_state<R>(ctx: *mut c_void, f: impl FnOnce(&mut EditState) -> R) -> Option<R> {
    EDITS.with(|edits| edits.borrow_mut().get_mut(&(ctx as usize)).map(f))
}

fn insert_utf16(state: &mut EditState, units: &[u16]) {
    let mut buffer: Vec<u16> = state.text.encode_utf16().collect();
    let caret = (state.caret as usize).min(buffer.len());
    buffer.splice(caret..caret, units.iter().copied());
    state.text = String::from_utf16_lossy(&buffer);
    state.caret = (caret + units.len()) as u32;
}

/// Inserts one `CharacterReceived` UTF-16 code unit, pairing surrogate halves.
fn insert_code_unit(state: &mut EditState, unit: u16) {
    if let Some(high) = state.pending_high.take() {
        if (0xDC00..=0xDFFF).contains(&unit) {
            insert_utf16(state, &[high, unit]);
            return;
        }
        insert_utf16(state, &[0xFFFD]);
    }
    if (0xD800..=0xDBFF).contains(&unit) {
        state.pending_high = Some(unit);
    } else if unit >= 0x20 && unit != 0x7F {
        insert_utf16(state, &[unit]);
    }
}

fn delete_previous_code_point(state: &mut EditState) {
    let buffer: Vec<u16> = state.text.encode_utf16().collect();
    let caret = (state.caret as usize).min(buffer.len());
    if caret == 0 {
        return;
    }
    let mut start = caret - 1;
    if start > 0
        && (0xDC00..=0xDFFF).contains(&buffer[start])
        && (0xD800..=0xDBFF).contains(&buffer[start - 1])
    {
        start -= 1;
    }
    let mut next = Vec::with_capacity(buffer.len() - (caret - start));
    next.extend_from_slice(&buffer[..start]);
    next.extend_from_slice(&buffer[caret..]);
    state.text = String::from_utf16_lossy(&next);
    state.caret = start as u32;
}

fn append_run(collection: &Strong<DependencyObject>, text: &str) {
    let run = Run::create();
    let _ = Run::set_text(&run, text);
    let _ = InlineCollection::append(collection, Value::Object(run));
}

/// Rebuilds the TextBlock's inlines: `Run(before caret)`, `Underline(Run(composition))`,
/// `Run(after caret)`.
fn rebuild_inlines(state: &EditState) {
    let collection = TextBlock::inlines(&state.text_block);
    InlineCollection::clear(&collection);
    let units: Vec<u16> = state.text.encode_utf16().collect();
    let caret = (state.caret as usize).min(units.len());
    let before = String::from_utf16_lossy(&units[..caret]);
    let after = String::from_utf16_lossy(&units[caret..]);
    if !before.is_empty() {
        append_run(&collection, &before);
    }
    if !state.composition.is_empty() {
        let underline = Underline::create();
        let run = Run::create();
        let _ = Run::set_text(&run, &state.composition);
        let _ = InlineCollection::append(&Underline::inlines(&underline), Value::Object(run));
        let _ = InlineCollection::append(&collection, Value::Object(underline));
    }
    if !after.is_empty() {
        append_run(&collection, &after);
    }
}

/// Applies `change` to the element's state, rebuilds its inlines and re-sends the caret
/// rectangle (no state borrow is held while the host callback runs).
fn apply_and_refresh(ctx: *mut c_void, change: impl FnOnce(&mut EditState)) {
    let element = with_state(ctx, |state| {
        change(state);
        rebuild_inlines(state);
        state.element.clone()
    });
    if let Some(element) = element {
        notify_caret_changed(&element);
    }
}

fn on_composition_started(ctx: *mut c_void) {
    apply_and_refresh(ctx, |state| state.composition.clear());
}

fn on_composition_updated(
    ctx: *mut c_void,
    text: &str,
    _caret_start: u32,
    _caret_len: u32,
    _clauses: &[uno_host::input_event::CompositionClause],
) {
    apply_and_refresh(ctx, |state| state.composition = text.to_owned());
}

fn on_composition_committed(ctx: *mut c_void, text: &str) {
    apply_and_refresh(ctx, |state| {
        state.composition.clear();
        let units: Vec<u16> = text.encode_utf16().collect();
        insert_utf16(state, &units);
    });
}

fn on_composition_cancelled(ctx: *mut c_void) {
    apply_and_refresh(ctx, |state| state.composition.clear());
}

/// The caret rectangle in window DIPs: the right edge of the arranged text block (the caret is
/// at the end of the text in the sample's sequences).
///
/// ponytail: uses the text block's right edge; a per-character advance needs the shaping
/// layout and lands with `TextBox` in Phase 8.
fn on_caret_rect(ctx: *mut c_void) -> RectF {
    with_state(ctx, |state| {
        let size = UIElement::render_size(&state.text_block);
        let matrix = UIElement::transform_to_visual(&state.text_block, None);
        let right = f64::from(size.width);
        let x = matrix.m11 * right + matrix.m21 * 0.0 + matrix.offset_x;
        let y = matrix.m12 * right + matrix.m22 * 0.0 + matrix.offset_y;
        RectF {
            x: x as f32,
            y: y as f32,
            width: 1.0,
            height: size.height.max(1.0),
        }
    })
    .unwrap_or(RectF {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    })
}

fn on_input_scope(_ctx: *mut c_void) -> u32 {
    SAMPLE_INPUT_SCOPE
}

extern "C" fn on_character_received(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(character) = args
        .payload::<CharacterReceivedRoutedEventArgs>()
        .map(CharacterReceivedRoutedEventArgs::character)
    else {
        return;
    };
    apply_and_refresh(ctx, |state| insert_code_unit(state, character));
    args.set_handled(true);
}

extern "C" fn on_key_down(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(key) = args
        .payload::<KeyRoutedEventArgs>()
        .map(KeyRoutedEventArgs::key)
    else {
        return;
    };
    if key == VK_BACK {
        apply_and_refresh(ctx, |state| {
            state.pending_high = None;
            delete_previous_code_point(state);
        });
        args.set_handled(true);
    }
}


/// The sample edit element: a focusable `ContentControl` holding a `Border` and one `TextBlock`,
/// with a registered text-input client.
pub struct SampleEdit {
    element: Strong<DependencyObject>,
}

impl Default for SampleEdit {
    fn default() -> Self {
        SampleEdit::new()
    }
}

impl SampleEdit {
    /// Creates a sample edit element.
    pub fn new() -> SampleEdit {
        let control = ContentControl::create();
        let border = Border::create();
        let text_block = TextBlock::create();
        text_block
            .set_value(
                PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY),
                Value::Object(FontFamily::create("Noto Sans")),
            )
            .expect("TextBlock.FontFamily");
        text_block
            .set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(16.0))
            .expect("TextBlock.FontSize");
        let _ = Border::set_child(&border, Some(&text_block));
        let _ = ContentControl::set_content(&control, Value::Object(border));

        let ctx = ctx_of(&control);
        EDITS.with(|edits| {
            edits.borrow_mut().insert(
                ctx as usize,
                EditState {
                    element: control.clone(),
                    text_block: text_block.clone(),
                    text: String::new(),
                    caret: 0,
                    composition: String::new(),
                    pending_high: None,
                },
            );
        });
        register_client(
            &control,
            TextInputClient {
                ctx,
                release: None,
                composition_started: on_composition_started,
                composition_updated: on_composition_updated,
                composition_committed: on_composition_committed,
                composition_cancelled: on_composition_cancelled,
                caret_rect: on_caret_rect,
                input_scope: on_input_scope,
            },
        );
        UIElement::add_handler(
            &control,
            EventIndex(EVENT_UIELEMENT_CHARACTERRECEIVED),
            on_character_received,
            ctx,
            None,
            false,
        );
        UIElement::add_handler(
            &control,
            EventIndex(EVENT_UIELEMENT_KEYDOWN),
            on_key_down,
            ctx,
            None,
            false,
        );
        SampleEdit { element: control }
    }

    /// The focusable element to put in a tree and focus.
    pub fn element(&self) -> Strong<DependencyObject> {
        self.element.clone()
    }

    /// The committed text.
    pub fn text(&self) -> String {
        with_state(ctx_of(&self.element), |state| state.text.clone()).unwrap_or_default()
    }

    /// The open IME composition text (empty when none).
    pub fn composition_text(&self) -> String {
        with_state(ctx_of(&self.element), |state| state.composition.clone()).unwrap_or_default()
    }
}

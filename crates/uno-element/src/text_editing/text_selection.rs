//! `TextBlock` text selection: `IsTextSelectionEnabled`, `SelectedText`, `Select`/`SelectAll`,
//! pointer-drag, double-tap word and keyboard selection, the selection highlight and copy
//! (CTRL-02, SC3).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/common/TextSelectionManager.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextSelectionManager.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs
//! Implements: Microsoft.UI.Xaml.Controls.TextBlock
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs
//!
//! **Offsets.** The selection is an anchor and a moving end in UTF-16 code units of the
//! flattened inline text (the shared model of `text_editing/mod.rs`); every offset is clamped
//! to the text and moved off the low half of a surrogate pair, so a selection never splits a
//! code point (T-08-09). Nothing here works in UTF-8 bytes.
//!
//! **Input.** Following Uno's `TextBlock.cs` (which WinUI's closed `TextSelectionManager`
//! drives through `CTextBlock`), a mouse press puts a caret at the hit index and captures the
//! pointer, a move extends the moving end, a mouse tap clears the selection, a double tap
//! selects the word under the pointer with its trailing spaces (`UnicodeText.GetWordAt`),
//! Ctrl+A selects all and Ctrl+C copies. WinUI's `TextSelectionManager::OnKeyDown` also extends
//! the selection with Shift+Left/Right (one code point) and Shift+Home/End. The handlers are
//! installed on the first `IsTextSelectionEnabled = true` (Uno's `SubscribeToPointerEvents`),
//! so a plain TextBlock pays nothing.
//!
//! **Rendering.** The highlight is drawn while the block is focused (or a text flyout it opened
//! holds focus): `RenderSelection = IsTextSelectionEnabled && (IsFocused || forceFocused)`,
//! appended to the TextHighlighters as one `SelectionHighlightColor` background with a white
//! foreground (`TextBlock.Draw`).
//!
//! No `RefCell` borrow of the block's state is held while an event is raised or the clipboard
//! is written (ADR 0003).

use std::ffi::c_void;
use std::rc::Rc;

use uno_appmodel::clipboard::Clipboard;
use uno_appmodel::data_package::DataPackage;
use uno_base::{Strong, Weak};
use uno_gfx::Color;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_TEXTBLOCK_SELECTIONCHANGED, EVENT_UIELEMENT_CONTEXTREQUESTED,
    EVENT_UIELEMENT_DOUBLETAPPED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN,
    EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_RIGHTTAPPED,
    EVENT_UIELEMENT_TAPPED, PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED, PROP_TEXTBLOCK_SELECTEDTEXT,
    PROP_TEXTBLOCK_SELECTIONHIGHLIGHTCOLOR, PROP_UIELEMENT_CONTEXTFLYOUT,
};
use uno_props::{DependencyObject, RoutedEventArgs, Value};
use uno_text::TextHighlight;

use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::gesture_events::{DoubleTappedRoutedEventArgs, TappedRoutedEventArgs};
use crate::keyboard::KeyRoutedEventArgs;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::text_block;
use crate::ui_element::UIElement;

/// `DefaultBrushes.SelectionHighlightColor` (`#FF0078D4`).
pub const DEFAULT_SELECTION_HIGHLIGHT_COLOR: Color = 0xFF00_78D4;
/// `DefaultBrushes.SelectedTextForegroundColor` (white).
const SELECTED_TEXT_FOREGROUND: Color = 0xFFFF_FFFF;

const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_LEFT: u32 = 37;
const VK_RIGHT: u32 = 39;
const VK_A: u32 = 0x41;
const VK_C: u32 = 0x43;
const MODIFIER_CONTROL: u32 = 1;
const MODIFIER_SHIFT: u32 = 4;

/// Per-TextBlock selection state (`TextSelectionManager` members), kept in the block's class
/// data.
#[derive(Default)]
pub(crate) struct SelectionState {
    /// The anchor and moving end, UTF-16 units (`Selection.start`/`Selection.end`).
    pub(crate) anchor: u32,
    pub(crate) end: u32,
    /// `_isPressed`: a left mouse press started on the block.
    is_pressed: bool,
    /// `_selectionOnPointerPressed`: restored when the capture is lost.
    on_pressed: (u32, u32),
    /// The input handlers were installed (`SubscribeToPointerEvents`).
    handlers_installed: bool,
    /// `_renderSelection`.
    render_selection: bool,
    /// `_forceFocusedForContextFlyout`: a text flyout opened from the block holds focus.
    force_focused: bool,
}

fn state<R>(block: &DependencyObject, f: impl FnOnce(&mut SelectionState) -> R) -> Option<R> {
    text_block::with_selection_state(block, f)
}

/// `TextBlock.IsTextSelectionEnabled`.
pub fn is_text_selection_enabled(block: &DependencyObject) -> bool {
    matches!(
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED)),
        Value::Bool(true)
    )
}

/// Moves `offset` off the low half of a surrogate pair and clamps it to the text.
pub(crate) fn floor_units(units: &[u16], offset: u32) -> u32 {
    let offset = (offset as usize).min(units.len());
    let inside_pair = offset > 0
        && offset < units.len()
        && (0xDC00..=0xDFFF).contains(&units[offset])
        && (0xD800..=0xDBFF).contains(&units[offset - 1]);
    (if inside_pair { offset - 1 } else { offset }) as u32
}

/// The selection as stored: `(anchor, moving end)` in UTF-16 units.
pub fn selection(block: &DependencyObject) -> (u32, u32) {
    state(block, |s| (s.anchor, s.end)).unwrap_or_default()
}

/// The selection as an ordered `[start, end)` pair clamped to the current text.
pub fn selection_range(block: &DependencyObject) -> (u32, u32) {
    let len = text_block::text_units(block).len() as u32;
    let (anchor, end) = selection(block);
    let (anchor, end) = (anchor.min(len), end.min(len));
    (anchor.min(end), anchor.max(end))
}

/// `TextBlock.SelectedText`: the selected text, never splitting a code point.
pub fn selected_text(block: &DependencyObject) -> String {
    let units = text_block::text_units(block);
    let (start, end) = selection_range(block);
    String::from_utf16_lossy(&units[start as usize..end as usize])
}

/// `TextBlock.Select(start, end)` / the `Selection` setter: stores the anchor and moving end
/// (clamped, floored to code points), publishes `SelectedText` and raises `SelectionChanged`
/// when the range changed.
pub fn select(block: &DependencyObject, anchor: u32, end: u32) {
    let units = text_block::text_units(block);
    let anchor = floor_units(&units, anchor);
    let end = floor_units(&units, end);
    let changed = state(block, |s| {
        let changed = (s.anchor, s.end) != (anchor, end);
        s.anchor = anchor;
        s.end = end;
        changed
    })
    .unwrap_or(false);
    let (start, stop) = (anchor.min(end), anchor.max(end));
    let selected = String::from_utf16_lossy(&units[start as usize..stop as usize]);
    let _ = block.set_value_internal(
        PropertyIndex(PROP_TEXTBLOCK_SELECTEDTEXT),
        Value::Str(Rc::from(selected)),
    );
    if !changed {
        return;
    }
    UIElement::invalidate_render(block);
    if let Some(block) = Weak::from_ref(block).upgrade() {
        let mut args = RoutedEventArgs::new();
        crate::event_manager::raise_routed_event(
            &block,
            EventIndex(EVENT_TEXTBLOCK_SELECTIONCHANGED),
            &mut args,
        );
    }
}

/// `TextBlock.SelectAll()`: `Selection = (0, Text.Length)`.
pub fn select_all(block: &DependencyObject) {
    let len = text_block::text_units(block).len() as u32;
    select(block, 0, len);
}

/// `TextBlock.CopySelectionToClipboard()`: copies a non-empty selection; returns the copied text.
pub fn copy_selection_to_clipboard(block: &DependencyObject) -> Option<String> {
    let text = selected_text(block);
    if text.is_empty() {
        return None;
    }
    let mut package = DataPackage::new();
    package.set_text(&text);
    Clipboard::set_content(&package);
    Some(text)
}

/// Whether the selection highlight is currently drawn (`_renderSelection`).
pub fn is_selection_rendered(block: &DependencyObject) -> bool {
    state(block, |s| s.render_selection).unwrap_or(false)
}

/// The resolved `SelectionHighlightColor` (a null brush means the default color, like
/// `CTextBlock::UpdateSelectionHighlightColor`).
fn selection_highlight_color(block: &DependencyObject) -> Color {
    match block.get_value(PropertyIndex(PROP_TEXTBLOCK_SELECTIONHIGHLIGHTCOLOR)) {
        Value::Object(brush) => crate::brush_paint::text_color(&brush),
        _ => DEFAULT_SELECTION_HIGHLIGHT_COLOR,
    }
}

/// The selection highlighter `TextBlock.Draw` appends, when the selection is rendered and
/// non-empty and its color is not transparent.
pub(crate) fn selection_highlight(block: &DependencyObject) -> Option<TextHighlight> {
    if !is_selection_rendered(block) {
        return None;
    }
    let (start, end) = selection_range(block);
    let background = selection_highlight_color(block);
    if start == end || background >> 24 == 0 {
        return None;
    }
    Some(TextHighlight {
        start: start as usize,
        end: end as usize,
        background,
        foreground: SELECTED_TEXT_FOREGROUND,
    })
}

/// `UpdateSelectionRendering`: `IsTextSelectionEnabled && (IsFocused || forceFocused)`.
pub(crate) fn update_selection_rendering(block: &DependencyObject) {
    let render = is_text_selection_enabled(block)
        && (UIElement::focus_state(block) != FocusState::Unfocused
            || state(block, |s| s.force_focused).unwrap_or(false));
    let changed = state(block, |s| {
        let changed = s.render_selection != render;
        s.render_selection = render;
        changed
    })
    .unwrap_or(false);
    if changed {
        UIElement::invalidate_render(block);
    }
}

/// Keeps the highlight while a text flyout opened from the block takes focus
/// (`ShouldForceFocusedVisualState`); cleared on the next focus change.
pub(crate) fn set_force_focused(block: &DependencyObject, force: bool) {
    state(block, |s| s.force_focused = force);
    update_selection_rendering(block);
}

/// `OnIsTextSelectionEnabledChangedPartial`: installs the input handlers and refreshes the
/// highlight.
pub(crate) fn on_is_text_selection_enabled_changed(block: &DependencyObject) {
    if is_text_selection_enabled(block) {
        ensure_input_handlers(block);
    }
    update_selection_rendering(block);
}

/// Installs the TextBlock's pointer, gesture, keyboard and focus handlers once
/// (`SubscribeToPointerEvents`).
pub(crate) fn ensure_input_handlers(block: &DependencyObject) {
    let install = state(block, |s| !std::mem::replace(&mut s.handlers_installed, true))
        .unwrap_or(false);
    if !install {
        return;
    }
    let Some(block) = Weak::from_ref(block).upgrade() else {
        return;
    };
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERMOVED, on_pointer_moved as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_TAPPED, on_tapped as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_DOUBLETAPPED, on_double_tapped as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_focus_changed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_focus_changed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_RIGHTTAPPED, on_context_requested as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_CONTEXTREQUESTED, on_context_requested as RoutedEventHandlerFn),
    ] {
        add_handler_record(&block, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
}

/// The caret index nearest a block-local point (`GetCharacterIndexAtPoint(point, true)`).
fn index_at(block: &DependencyObject, x: f64, y: f64) -> Option<u32> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    text_block::text_block_index_at(block, x as f32, y as f32)
}

fn upgrade(sender: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(sender).upgrade()
}

extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(block) = upgrade(sender) else { return };
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>().cloned() else {
        return;
    };
    let point = pointer_args.get_current_point(Some(&block));
    if !point.properties.is_left_button_pressed {
        return;
    }
    state(&block, |s| s.is_pressed = true);
    if crate::text_editing::parsed_text::get_hyperlink_at(&block, point.position.x, point.position.y).is_some() {
        // `FindHyperlinkAt`: the hyperlink takes the press (`Hyperlink.SetPointerPressed`).
        if UIElement::capture_pointer(&block, &pointer_args.pointer()) {
            args.set_handled(true);
        }
        return;
    }
    if !is_text_selection_enabled(&block) || pointer_args.pointer().pointer_device_type() != PointerDeviceType::Mouse {
        return;
    }
    let previous = selection(&block);
    state(&block, |s| s.on_pressed = previous);
    if let Some(index) = index_at(&block, point.position.x, point.position.y) {
        select(&block, index, index);
    }
    args.set_handled(true);
    // Don't take focus while the context flyout is open.
    if !crate::text_editing::text_command_bar_flyout::is_open_flyout_of(&block) {
        UIElement::focus(&block, FocusState::Pointer);
    }
    UIElement::capture_pointer(&block, &pointer_args.pointer());
}

extern "C" fn on_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(block) = upgrade(sender) else { return };
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>().cloned() else {
        return;
    };
    let pressed = state(&block, |s| s.is_pressed).unwrap_or(false);
    if !pressed
        || !is_text_selection_enabled(&block)
        || pointer_args.pointer().pointer_device_type() != PointerDeviceType::Mouse
    {
        return;
    }
    let point = pointer_args.get_current_point(Some(&block));
    if let Some(index) = index_at(&block, point.position.x, point.position.y) {
        let (anchor, _) = selection(&block);
        select(&block, anchor, index);
    }
}

extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(block) = upgrade(sender) else { return };
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>().cloned() else {
        return;
    };
    let point = pointer_args.get_current_point(Some(&block));
    let hyperlink =
        crate::text_editing::parsed_text::get_hyperlink_at(&block, point.position.x, point.position.y);
    let was_pressed = state(&block, |s| std::mem::replace(&mut s.is_pressed, false)).unwrap_or(false);
    if was_pressed && is_text_selection_enabled(&block) && hyperlink.is_some() {
        // Releasing on a hyperlink selects nothing.
        select(&block, 0, 0);
    }
    UIElement::release_pointer_capture(&block, &pointer_args.pointer());
    if was_pressed && let Some(hyperlink) = hyperlink {
        // `Hyperlink.ReleasePointerPressed`: a press and release on the link clicks it.
        crate::text_editing::hyperlink::on_click(&hyperlink);
        args.set_handled(true);
    }
    if is_text_selection_enabled(&block) {
        args.set_handled(true);
    }
}

extern "C" fn on_pointer_capture_lost(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(block) = upgrade(sender) else { return };
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>().cloned() else {
        return;
    };
    let restore = state(&block, |s| {
        let was_pressed = std::mem::replace(&mut s.is_pressed, false);
        was_pressed.then_some(s.on_pressed)
    })
    .flatten();
    if let Some((anchor, end)) = restore
        && pointer_args.pointer().pointer_device_type() == PointerDeviceType::Mouse
    {
        select(&block, anchor, end);
    }
}

extern "C" fn on_tapped(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(block) = upgrade(sender) else { return };
    let Some(tap) = args.payload::<TappedRoutedEventArgs>().copied() else {
        return;
    };
    if is_text_selection_enabled(&block) && tap.pointer_device_type() == PointerDeviceType::Mouse {
        select(&block, 0, 0);
    }
}

extern "C" fn on_double_tapped(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(block) = upgrade(sender) else { return };
    let Some(tap) = args.payload::<DoubleTappedRoutedEventArgs>().copied() else {
        return;
    };
    if !is_text_selection_enabled(&block) {
        return;
    }
    let position = tap.get_position(Some(&block));
    // `GetCharacterIndexAtPoint(...) is var index and > 1` (TextBlock.cs OnDoubleTapped).
    if let Some(index) = index_at(&block, position.x, position.y)
        && index > 1
    {
        let units = text_block::text_units(&block);
        let (start, length) = word_at(&units, index, true);
        // `ParsedText.GetWordAt` (`parsed_text::get_word_at`) over the same units.
        select(&block, start, start + length);
    }
}

extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(block) = upgrade(sender) else { return };
    if !is_text_selection_enabled(&block) {
        return;
    }
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>().cloned() else {
        return;
    };
    let ctrl = key_args.modifiers() & MODIFIER_CONTROL != 0;
    let shift = key_args.modifiers() & MODIFIER_SHIFT != 0;
    let handled = match key_args.key() {
        VK_C if ctrl => {
            copy_selection_to_clipboard(&block);
            true
        }
        VK_A if ctrl => {
            select_all(&block);
            true
        }
        VK_LEFT | VK_RIGHT | VK_HOME | VK_END if shift => {
            extend_selection(&block, key_args.key());
            true
        }
        _ => false,
    };
    if handled {
        args.set_handled(true);
    }
}

/// `TextSelectionManager::OnKeyDown` with Shift: moves the selection's moving end one code point
/// (Left/Right) or to the text start/end (Home/End), keeping the anchor.
fn extend_selection(block: &DependencyObject, key: u32) {
    let units = text_block::text_units(block);
    let len = units.len() as u32;
    let (anchor, end) = selection(block);
    let end = end.min(len);
    let new_end = match key {
        VK_LEFT if end > 0 => floor_units(&units, end - 1),
        VK_RIGHT if end < len => {
            let high = (0xD800..=0xDBFF).contains(&units[end as usize]);
            (end + if high { 2 } else { 1 }).min(len)
        }
        VK_HOME => 0,
        VK_END => len,
        _ => end,
    };
    select(block, anchor.min(len), new_end);
}

extern "C" fn on_focus_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // GotFocus clears the forced state; LostFocus keeps the highlight only while a text flyout
    // opened from the block is taking focus (`ShouldForceFocusedVisualState`).
    let force = UIElement::focus_state(sender) == FocusState::Unfocused
        && crate::text_editing::text_command_bar_flyout::is_open_flyout_of(sender);
    state(sender, |s| s.force_focused = force);
    update_selection_rendering(sender);
}

/// `OnRightTapped` / `OnContextRequestedCore` (TextSelectionManager.cpp:895-938): a
/// selection-enabled block takes focus and shows its `ContextFlyout` at the pointer.
extern "C" fn on_context_requested(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(block) = upgrade(sender) else { return };
    if !is_text_selection_enabled(&block) {
        return;
    }
    let Value::Object(flyout) = block.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) else {
        return;
    };
    if !crate::flyout_base::is_flyout_base(&flyout) {
        return;
    }
    // OnRightTapped focuses the block before the popup saves its focus target. On dismissal
    // focus then returns to the block, keeping the new selection visible.
    if UIElement::focus_state(&block) == FocusState::Unfocused
        && !crate::flyout_base::is_open(&flyout)
    {
        UIElement::focus(&block, FocusState::Pointer);
    }
    if crate::flyout_base::show_at(&flyout, &block).is_ok() && crate::flyout_base::is_open(&flyout) {
        set_force_focused(&block, true);
        args.set_handled(true);
    }
}

/// `UnicodeText.GetWords` (UnicodeText.cs): the ICU word boundaries (without 0) with a run of
/// spaces after a non-space merged into the word before it, and consecutive single punctuation
/// or symbol segments merged.
fn word_boundaries(units: &[u16]) -> Vec<usize> {
    let is_punct_or_symbol = |unit: u16| {
        char::from_u32(u32::from(unit)).is_some_and(|c| c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace() && !c.is_control()))
    };
    let is_whitespace = |unit: u16| char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace);
    let boundaries: Vec<usize> = uno_text::word_breaks(units).into_iter().filter(|&b| b > 0).collect();
    let Some(&first) = boundaries.first() else {
        return Vec::new();
    };
    let mut words = vec![first];
    for &boundary in &boundaries[1..] {
        let last = *words.last().expect("non-empty");
        let punctuation_run = boundary - last == 1
            && is_punct_or_symbol(units[boundary - 1])
            && is_punct_or_symbol(units[last - 1]);
        let trailing_spaces = units[last..boundary].iter().all(|&unit| unit == u16::from(b' '))
            && !is_whitespace(units[last - 1]);
        if punctuation_run || trailing_spaces {
            words.pop();
        }
        words.push(boundary);
    }
    words
}

/// `UnicodeText.GetWordAt(index, right)`: the `(start, length)` of the word containing `index`;
/// on a boundary `right` picks the word after it.
pub(crate) fn word_at(units: &[u16], index: u32, right: bool) -> (u32, u32) {
    let words = word_boundaries(units);
    let len = units.len();
    let index = (index as usize).min(len);
    let (start, end) = if index == 0 {
        (0, words.first().copied().unwrap_or(0))
    } else if index == len {
        if words.len() <= 1 {
            (0, len)
        } else {
            (words[words.len() - 2], len)
        }
    } else {
        let mut previous = 0;
        let mut found = (0, len);
        for &boundary in &words {
            if index < boundary || (boundary == index && !right) {
                found = (previous, boundary);
                break;
            }
            previous = boundary;
        }
        found
    };
    (start as u32, (end - start) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_moves_off_a_low_surrogate_and_clamps() {
        let units: Vec<u16> = "a\u{1F6AB}b".encode_utf16().collect();
        assert_eq!(floor_units(&units, 2), 1);
        assert_eq!(floor_units(&units, 3), 3);
        assert_eq!(floor_units(&units, 99), 4);
        assert_eq!(floor_units(&[], 5), 0);
    }

    #[test]
    fn word_at_includes_trailing_spaces_and_keeps_line_breaks_apart() {
        let units: Vec<u16> = "\u{1F6AB} Hello world".encode_utf16().collect();
        assert_eq!(word_at(&units, 5, true), (3, 6), "\"Hello \"");
        let units: Vec<u16> = "FirstLine\r\n Second".encode_utf16().collect();
        assert_eq!(word_at(&units, 4, true), (0, 9), "\"FirstLine\"");
        assert_eq!(word_at(&units, 11, true), (11, 1), "\" \"");
        assert_eq!(word_at(&units, 15, true), (12, 6), "\"Second\"");
        assert_eq!(word_at(&[], 0, true), (0, 0));
    }
}

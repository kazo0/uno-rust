//! Text-editing family (Phase 8 plans 08-04, 08-05, 08-06): the shared [`TextEditModel`] with
//! its UTF-16 index bridge, `TextBox`, `PasswordBox`, `NumberBox` and the text command-bar
//! flyouts (CTRL-02, D-07).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextViewEditor.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextBoxView.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.Input.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.pointers.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/ImeSessionCoordinator.cs
//!
//! `text_selection` (08-06) keeps a TextBlock's selection in the same UTF-16 index space and
//! clamps it the same way ([`utf16_floor`] over the block's flattened inline text).
//!
//! WinUI's TextBox delegates editing to the closed windowless RichEdit control
//! (`winui@14364e6c src/dxaml/xcp/core/native/text/Controls/TextBoxView.h:62`), so Uno's managed
//! `TextViewEditor` is the portable behavioural source (D-05, RESEARCH Pattern 2). The
//! deviation is recorded in `tracking/deviations/08-04-text-input-uno-source.md`.
//!
//! **Positions.** Text is stored as UTF-8 (`String`); every public caret, selection and
//! composition position is a UTF-16 code-unit offset, matching WinUI and IMM32. Conversion
//! happens only at this boundary; an offset inside a surrogate pair is moved to the pair's
//! start by [`utf16_floor`], and inserts/deletes never split a pair (Pitfall 15, T-08-05).
//!
//! **Hostile input.** Offsets are clamped through [`utf16_floor`] and the text length; pasted
//! and inserted text is normalized, capped ([`MAX_PASTE_UTF16`]) and truncated to `MaxLength`;
//! unpaired surrogates become U+FFFD; `Select` returns a typed [`EditError`] instead of
//! panicking; no text is ever logged or persisted (T-05-33, T-08-05, T-08-06).

pub mod command_bar_flyout;
pub mod hyperlink;
pub mod hyperlink_automation_peer;
pub mod number_box;
pub mod number_box_automation_peer;
pub mod number_box_parser;
pub mod parsed_text;
pub mod password_box;
pub mod password_box_automation_peer;
pub mod text_box;
pub mod text_box_automation_peer;
pub mod text_command_bar_flyout;
pub mod text_event_args;
pub mod text_selection;

pub(crate) use crate::text_input::utf16_floor;
pub use command_bar_flyout::CommandBarFlyout;
pub use hyperlink::Hyperlink;
pub use number_box::NumberBox;
pub use password_box::PasswordBox;
pub use text_box::TextBox;
pub use text_command_bar_flyout::TextCommandBarFlyout;

use std::ffi::c_void;

use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CONTROL_FOREGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_UIELEMENT_VISIBILITY, TYPE_SOLIDCOLORBRUSH,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, Point, PointF, RectF, Thickness};

use uno_appmodel::clipboard::Clipboard;
use uno_appmodel::data_package::DataPackage;
use uno_base::{Strong, Weak};
use crate::text_input::notify_caret_changed;
use crate::{FocusState, PointerDeviceType, PointerRoutedEventArgs, RoutedEventArgs, TappedRoutedEventArgs, UIElement};

/// TextBoxCore.OnPointerPressedPartial. The display's transform already includes
/// the scroll presenter's negative arrange offset, padding and template chrome.
fn pointer_hit(
    owner: &Strong<DependencyObject>,
    editor: &Strong<DependencyObject>,
    position: &dyn Fn(&Strong<DependencyObject>) -> Point,
    dragging: bool,
) -> Option<u32> {
    let mut point = position(editor);
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    // A captured drag can cross the entire viewport between layout passes.
    // Extend past the line edge even if the previous sample scrolled it away.
    if dragging {
        let local = position(owner);
        if local.x < 0.0 {
            point.x = -1.0;
        } else if local.x >= f64::from(UIElement::render_size(owner).width) {
            point.x = f64::from(UIElement::render_size(editor).width) + 1.0;
        }
    }
    parsed_text::get_index_at(editor, point.x, point.y, true)
}

/// Whether a text control may act on `key` while Ctrl is down
/// (`InputUtility::Keyboard::TranslateEditKey`, winui KeyboardUtility.cpp:85-200). Ctrl with Alt is
/// AltGr and types a character; the table has no key with both. Enter is not in the table. Alt
/// without Ctrl is not decided here.
pub(crate) fn takes_edit_key(key: u32, modifiers: u32) -> bool {
    use crate::keyboard::{VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT};
    if modifiers & VIRTUAL_KEY_MODIFIER_CONTROL == 0 {
        return true;
    }
    if modifiers & VIRTUAL_KEY_MODIFIER_MENU != 0 {
        return key == 13; // Enter
    }
    // Back, Insert, Delete, A, C, X, Y and Z: `bCtrlOnly`.
    modifiers & VIRTUAL_KEY_MODIFIER_SHIFT == 0 || !matches!(key, 8 | 45 | 46 | 65 | 67 | 88 | 89 | 90)
}

/// The keys with Ctrl that a text control gives up when an accelerator of the app matches
/// (D-11 of phase 14): Back, Enter, End, Home, the arrows and Delete. A, C, X, V, Y, Z and Insert
/// stay with the control; that is the exception that the owner made.
pub(crate) fn gives_up_key(key: u32, modifiers: u32) -> bool {
    modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL != 0 && matches!(key, 8 | 13 | 35..=40 | 46)
}

/// `TextBox.OnPostKeyDown` and `PasswordBox.OnPostKeyDown` (Uno TextBox.cs:690-704,
/// PasswordBox.cs:575-589): a key that belongs to the text runs no global accelerator.
extern "C" fn on_process_keyboard_accelerators(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
    use crate::keyboard::{VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_MENU};
    if let Some(payload) = args.payload_mut::<crate::keyboard_accelerator::ProcessKeyboardAcceleratorEventArgs>()
        && crate::keyboard_accelerator_utility::text_input_has_priority_for_key(
            payload.key(),
            payload.modifiers() & VIRTUAL_KEY_MODIFIER_CONTROL != 0,
            payload.modifiers() & VIRTUAL_KEY_MODIFIER_MENU != 0,
        )
    {
        payload.set_handled_should_not_impede_text_input(true);
    }
}

fn primary_press(args: &PointerRoutedEventArgs) -> bool {
    let buttons = args.current_point().properties;
    // Neither the right button nor the barrel button of a pen moves the caret: they ask for the
    // context menu (`!IsRightButtonPressed`, TextBoxCore.pointers.cs).
    buttons.is_primary && !buttons.is_right_button_pressed && !buttons.is_barrel_button_pressed && !buttons.is_canceled
        && (buttons.is_left_button_pressed
            || (args.pointer().pointer_device_type() != crate::PointerDeviceType::Mouse
                && args.pointer().is_in_contact()))
}

/// Per-control capture. Keep the original anchor even when the selection crosses it.
#[derive(Clone, Copy)]
struct PointerDrag {
    pointer: crate::Pointer,
    /// `None` for a touch, which selects nothing and waits for its Tapped.
    anchor: Option<u32>,
}

/// Both editors have the same input geometry but different selection notifications.
/// Never hold a control data borrow across focus, layout, capture or event callbacks.
trait PointerEditor {
    fn display(owner: &DependencyObject) -> Option<Strong<DependencyObject>>;
    fn input<R: Default>(
        owner: &DependencyObject,
        f: impl FnOnce(&TextEditModel, &mut Option<PointerDrag>) -> R,
    ) -> R;
    fn select_range(owner: &Strong<DependencyObject>, start: u32, length: u32) -> bool;
    /// The element that draws the caret.
    fn caret(owner: &DependencyObject) -> Option<Strong<DependencyObject>>;
    /// Sets whether the next frame scrolls to the caret, and returns what was set.
    fn follow(owner: &DependencyObject, follow: bool) -> bool;
    fn pointer_focused(_owner: &Strong<DependencyObject>) {}
}

fn install_pointer_input<E: PointerEditor>(owner: &Strong<DependencyObject>) {
    use crate::{EventIndex, RoutedEventHandlerFn};
    use uno_meta::tables::{
        EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERCAPTURELOST,
        EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
        EVENT_UIELEMENT_TAPPED,
    };

    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERPRESSED, pointer_pressed::<E> as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERMOVED, pointer_dragged::<E> as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, pointer_dragged::<E> as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCANCELED, pointer_lost::<E> as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, pointer_lost::<E> as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_TAPPED, tapped::<E> as RoutedEventHandlerFn),
        (crate::FrameworkElement::UNLOADED.0, pointer_lost::<E> as RoutedEventHandlerFn),
    ] {
        UIElement::add_framework_handler(owner, EventIndex(event), handler, std::ptr::null_mut(), None,
            event != EVENT_UIELEMENT_POINTERPRESSED);
    }
}

fn enabled(owner: &DependencyObject) -> bool {
    !matches!(owner.get_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_ISENABLED)), Value::Bool(false))
}

fn can_select(owner: &DependencyObject) -> bool {
    enabled(owner) && UIElement::focus_state(owner) != FocusState::Unfocused
}

extern "C" fn pointer_pressed<E: PointerEditor>(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(owner) = Weak::from_ref(sender).upgrade() else { return };
    let Some(sample) = args.payload::<PointerRoutedEventArgs>() else { return };
    if !primary_press(sample)
        || !enabled(sender)
        || E::input(sender, |_, drag| drag.is_some_and(|drag| drag.anchor.is_some()))
    {
        return;
    }
    if sample.pointer().pointer_device_type() == PointerDeviceType::Touch {
        // "We handle touch on the PointerReleased end" (TextBoxCore.pointers.cs). A press in a
        // button of the template is handled before and does not come here.
        let press = PointerDrag { pointer: sample.pointer(), anchor: None };
        E::input(sender, |_, drag| *drag = Some(press));
        return;
    }
    let gaining_focus = UIElement::focus_state(sender) == FocusState::Unfocused;
    UIElement::focus(&owner, FocusState::Pointer);
    // Resolve the live display after focus callbacks, which can replace the template.
    let pointer = sample.pointer();
    if can_select(sender)
        && let Some(anchor) = apply_sample::<E>(&owner, &|to| sample.get_current_point(Some(to)).position, None)
        && can_select(sender)
        && UIElement::capture_pointer(&owner, &pointer)
    {
        E::input(sender, |_, drag| *drag = Some(PointerDrag { pointer, anchor: Some(anchor) }));
        if gaining_focus {
            E::pointer_focused(&owner);
        }
        args.set_handled(true);
    }
}

/// The tap of a touch gives the focus and places the caret.
extern "C" fn tapped<E: PointerEditor>(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(tap) = args.payload::<TappedRoutedEventArgs>().copied() else { return };
    let is_tap = |drag: &mut PointerDrag| drag.anchor.is_none() && drag.pointer.pointer_id() == tap.pointer_id();
    if E::input(sender, |_, drag| drag.take_if(is_tap)).is_none() || !enabled(sender) {
        return;
    }
    let Some(owner) = Weak::from_ref(sender).upgrade() else { return };
    let gaining_focus = UIElement::focus_state(sender) == FocusState::Unfocused;
    UIElement::focus(&owner, FocusState::Pointer);
    if can_select(sender) && apply_sample::<E>(&owner, &|to| tap.get_position(Some(to)), None).is_some() && gaining_focus {
        E::pointer_focused(&owner);
    }
}

extern "C" fn pointer_dragged<E: PointerEditor>(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(sample) = args.payload::<PointerRoutedEventArgs>() else { return };
    let Some(drag) = E::input(sender, |_, drag| *drag) else { return };
    if drag.anchor.is_none() || drag.pointer.pointer_id() != sample.pointer().pointer_id() {
        return;
    }
    if can_select(sender) && let Some(owner) = Weak::from_ref(sender).upgrade() {
        apply_sample::<E>(&owner, &|to| sample.get_current_point(Some(to)).position, drag.anchor);
        args.set_handled(true);
    }
    // process_up releases capture and raises PointerCaptureLost after the final sample.
}

extern "C" fn pointer_lost<E: PointerEditor>(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let id = args.payload::<PointerRoutedEventArgs>().map(|p| p.pointer().pointer_id());
    if let Some(owner) = Weak::from_ref(sender).upgrade() {
        end_drag::<E>(&owner, id);
    }
}

fn end_drag<E: PointerEditor>(owner: &Strong<DependencyObject>, id: Option<i32>) {
    let previous = E::input(owner, |_, drag| drag.take_if(|d| id.is_none_or(|i| d.pointer.pointer_id() == i)));
    if let Some(drag) = previous && drag.anchor.is_some() {
        UIElement::release_pointer_capture(owner, &drag.pointer);
    }
}

fn apply_sample<E: PointerEditor>(
    owner: &Strong<DependencyObject>,
    position: &dyn Fn(&Strong<DependencyObject>) -> Point,
    anchor: Option<u32>,
) -> Option<u32> {
    let display = E::display(owner)?;
    let hit = pointer_hit(owner, &display, position, anchor.is_some())?;
    let (fixed, moving) = E::input(owner, |model, _| (model.floor(anchor.unwrap_or(hit)), model.floor(hit)));
    if !E::select_range(owner, fixed.min(moving), fixed.abs_diff(moving)) {
        return None;
    }
    if can_select(owner) && let Some(display) = E::display(owner) {
        follow_pointer(owner, &display, moving);
    }
    Some(moving)
}

/// TextBoxCore.Input.cs UpdateScrolling. Compare in viewport coordinates so
/// template padding and the already-arranged scroll offset are accounted for once.
fn follow_pointer(owner: &DependencyObject, display: &Strong<DependencyObject>, moving: u32) {
    use crate::{Control, ScrollContentPresenter, scrolling::ScrollViewer};
    let Some(viewer) = Control::get_template_child(owner, "ContentElement") else { return };
    if viewer.type_index() != TypeIndex(uno_meta::tables::TYPE_SCROLLVIEWER) {
        return;
    }
    let Some(viewport) = ScrollViewer::presenter(&viewer) else { return };
    let Some((x, y, height)) = caret_position(display, moving) else { return };
    let m = UIElement::transform_to_visual(display, Some(&viewport));
    let left = m.m11 * f64::from(x) + m.m21 * f64::from(y) + m.offset_x;
    let top = m.m12 * f64::from(x) + m.m22 * f64::from(y) + m.offset_y;
    let width = f64::from(ScrollContentPresenter::viewport_width(&viewport));
    let viewport_height = f64::from(ScrollContentPresenter::viewport_height(&viewport));
    let dx = left.min(0.0) + (left + 2.0 - width).ceil().max(0.0);
    // Uno rounds only x up. Layout puts the scrolled text on whole pixels, so a fraction would cut the caret.
    let dy = top.min(0.0) + (top + f64::from(height) - viewport_height).ceil().max(0.0);
    if dx != 0.0 || dy != 0.0 {
        let _ = ScrollViewer::change_view_with_animation(
            &viewer,
            Some(ScrollViewer::horizontal_offset(&viewer) + dx),
            Some(ScrollViewer::vertical_offset(&viewer) + dy),
            None,
            true,
        );
    }
}

/// The caret before `index` in `display`: x, y and height. Behind the widest line it stands on the last
/// pixel of the block and not next to it, so it needs no room of its own and is never cut off.
fn caret_position(display: &DependencyObject, index: u32) -> Option<(f32, f32, f32)> {
    let (x, y, height) = crate::text_block::text_block_caret_position(display, index)?;
    Some((x.min(UIElement::render_size(display).width - 1.0).max(0.0), y, height))
}

/// After a change of the text or the selection: the next frame places the caret, scrolls to it and
/// tells the host. A selection leaves the view alone, because its start does not say which end moves.
fn caret_moved<E: PointerEditor>(owner: &Strong<DependencyObject>) {
    E::follow(owner, E::input(owner, |model, _| model.selection_length() == 0));
    notify_caret_changed(owner);
}

/// Shows or hides the caret element. [`update_caret`] places it.
fn show_caret<E: PointerEditor>(owner: &Strong<DependencyObject>, blink_on: bool) {
    let Some(caret) = E::caret(owner) else { return };
    let show = blink_on && can_select(owner);
    if show {
        refresh_caret_brush(owner, &caret);
    }
    let _ = caret.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(i64::from(!show)));
}

/// The part of `text_input::update_caret` that belongs to a TextBox and a PasswordBox: scrolls to the
/// caret if the text or the selection changed (`UpdateScrolling`, TextBoxCore.Input.cs:824-827), and
/// puts the caret element at its place in the layout of this frame.
pub(crate) fn update_caret(owner: &Strong<DependencyObject>) {
    fn update<E: PointerEditor>(owner: &Strong<DependencyObject>) {
        let index = E::input(owner, |model, _| model.selection_start());
        let Some(display) = E::display(owner) else { return };
        if E::follow(owner, false) {
            follow_pointer(owner, &display, index);
        }
        // Without a layout, that is without fonts, the caret stays where it is.
        let Some((caret, (x, y, height))) = E::caret(owner).zip(caret_position(&display, index)) else { return };
        let (x, y, height) = (f64::from(x), f64::from(y), f64::from(height));
        let _ = caret.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(height));
        // The right and bottom margins take the size back: the caret must not widen what it stands on.
        let margin = Thickness { left: x, top: y, right: -(x + 1.0), bottom: -(y + height) };
        let _ = caret.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN), Value::Struct(StructValue::Thickness(margin)));
    }
    for_editor(owner, update::<TextBox>, update::<PasswordBox>);
}

/// Calls the function for the type of `owner`; `None` when it is neither a TextBox nor a PasswordBox.
fn for_editor<R>(
    owner: &Strong<DependencyObject>,
    text_box: fn(&Strong<DependencyObject>) -> R,
    password_box: fn(&Strong<DependencyObject>) -> R,
) -> Option<R> {
    let is = |ty| uno_meta::metadata_api::is_assignable_from(TypeIndex(ty), owner.type_index());
    if is(uno_meta::tables::TYPE_TEXTBOX) {
        Some(text_box(owner))
    } else if is(uno_meta::tables::TYPE_PASSWORDBOX) {
        Some(password_box(owner))
    } else {
        None
    }
}

/// The caret before `index` in the text of `editor`, relative to `to`.
fn caret_rect(editor: &Strong<DependencyObject>, index: u32, to: Option<&Strong<DependencyObject>>) -> Option<RectF> {
    let (x, y, height) = caret_position(editor, index)?;
    let matrix = UIElement::transform_to_visual(editor, to);
    Some(RectF {
        x: (matrix.m11 * f64::from(x) + matrix.m21 * f64::from(y) + matrix.offset_x) as f32,
        y: (matrix.m12 * f64::from(x) + matrix.m22 * f64::from(y) + matrix.offset_y) as f32,
        width: 1.0,
        height: height.max(1.0),
    })
}

/// `GetContextMenuShowPosition` (TextBoxCore.Input.cs:932-954): where the keyboard opens the
/// context menu of a TextBox or PasswordBox, relative to it. `None` for another element, and
/// before the text has a layout.
pub(crate) fn context_menu_show_position(owner: &Strong<DependencyObject>) -> Option<PointF> {
    fn position<E: PointerEditor>(owner: &Strong<DependencyObject>) -> Option<PointF> {
        let (start, length) = E::input(owner, |model, _| (model.selection_start(), model.selection_length()));
        let right_to_left = matches!(
            owner.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
            Value::Enum(1)
        );
        let index = if right_to_left && length > 0 { start } else { start + length };
        let caret = caret_rect(&E::display(owner)?, index, Some(owner))?;
        Some(PointF { x: caret.x, y: caret.y + caret.height })
    }
    for_editor(owner, position::<TextBox>, position::<PasswordBox>).flatten()
}

/// Uno TextBoxCore.Input.cs GetOpaqueCaretBrush. The Border keeps the opaque copy
/// across blinks. Never change a shared foreground, even when its alpha is translucent.
fn refresh_caret_brush(owner: &DependencyObject, caret: &DependencyObject) {
    fn solid_color(value: Value) -> Option<Color> {
        match value {
            Value::Object(brush) if brush.type_index() == TypeIndex(TYPE_SOLIDCOLORBRUSH) => SolidColorBrush::color(&brush),
            _ => None,
        }
    }

    let foreground = solid_color(owner.get_value(PropertyIndex(PROP_CONTROL_FOREGROUND)))
        .or_else(|| crate::framework_element::default_text_foreground(owner).and_then(solid_color))
        .unwrap_or(Color::from_argb(255, 0, 0, 0));
    let opaque = Color { a: 255, ..foreground };
    let background = PropertyIndex(PROP_BORDER_BACKGROUND);
    if solid_color(caret.get_value(background)) == Some(opaque) {
        return;
    }
    let brush = SolidColorBrush::create();
    let _ = brush.set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), Value::Struct(StructValue::Color(opaque)));
    let _ = caret.set_value(background, Value::Object(brush));
}

/// The largest insert/paste accepted from one operation, in UTF-16 code units (documented
/// paste cap, T-08-05): 1,000,000 code units is far beyond any realistic clipboard payload.
pub const MAX_PASTE_UTF16: usize = 1_000_000;

/// A typed editing error; no user text or offset ever panics (T-08-05).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// `TextBox.Select` received a negative start or length (WinUI's `ArgumentException`).
    InvalidArgument,
}

/// The shared editing model: UTF-8 text storage, UTF-16 selection and IME composition.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct TextEditModel {
    text: String,
    selection_start: u32,
    selection_length: u32,
    composition: String,
    /// The start and length of the text that the open composition replaces; `None` when no
    /// composition is open. The selection may move meanwhile (Uno `_compositionStartIndex`).
    composition_range: Option<(u32, u32)>,
}

impl std::fmt::Debug for TextEditModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextEditModel")
            .field("selection_start", &self.selection_start)
            .field("selection_length", &self.selection_length)
            .finish_non_exhaustive()
    }
}

fn to_units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Converts UTF-16 units back to a `String`, replacing any unpaired surrogate with U+FFFD.
fn from_units(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// The UTF-16 length of `text`.
pub fn utf16_len(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

/// `TextBox` line-ending normalization (TextBoxCore `CoerceText`): with `AcceptsReturn` every
/// CR/LF pair and lone LF becomes CR; without it the text stops at the first line ending.
pub(crate) fn normalize_line_endings(text: &str, accepts_return: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if !accepts_return {
                    break;
                }
                out.push('\r');
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            '\n' => {
                if !accepts_return {
                    break;
                }
                out.push('\r');
            }
            _ => out.push(c),
        }
    }
    out
}

/// The code point starting at unit index `index`, and how many units it spans.
fn char_at(units: &[u16], index: usize) -> Option<(char, usize)> {
    let first = *units.get(index)?;
    if (0xD800..=0xDBFF).contains(&first)
        && let Some(&second) = units.get(index + 1)
        && (0xDC00..=0xDFFF).contains(&second)
    {
        let code = 0x10000 + (((first as u32 - 0xD800) << 10) | (second as u32 - 0xDC00));
        return char::from_u32(code).map(|c| (c, 2));
    }
    char::from_u32(first as u32).map(|c| (c, 1))
}

/// The code point ending at unit index `end` (exclusive), and how many units it spans.
fn char_before(units: &[u16], end: usize) -> Option<(char, usize)> {
    let last = *units.get(end.checked_sub(1)?)?;
    if (0xDC00..=0xDFFF).contains(&last)
        && let Some(&prev) = units.get(end.checked_sub(2)?)
        && (0xD800..=0xDBFF).contains(&prev)
    {
        let code = 0x10000 + (((prev as u32 - 0xD800) << 10) | (last as u32 - 0xDC00));
        return char::from_u32(code).map(|c| (c, 2));
    }
    char::from_u32(last as u32).map(|c| (c, 1))
}

/// Word class: letters/digits/underscore are one class; runs of other non-space symbols are
/// another (Uno's ICU word chunking groups `&(%&^(` as one segment); whitespace separates.
fn word_class(c: char) -> u8 {
    if c.is_alphanumeric() || c == '_' {
        1
    } else if c.is_whitespace() {
        0
    } else {
        2
    }
}

fn word_forward_end(units: &[u16], offset: usize) -> usize {
    let len = units.len();
    let mut index = offset.min(len);
    let Some((first, _)) = char_at(units, index) else {
        return len;
    };
    let class = word_class(first);
    if class != 0 {
        while let Some((c, span)) = char_at(units, index) {
            if word_class(c) != class {
                break;
            }
            index += span;
        }
    }
    while let Some((c, span)) = char_at(units, index) {
        if !c.is_whitespace() {
            break;
        }
        index += span;
    }
    index
}

fn word_backward_start(units: &[u16], offset: usize) -> usize {
    let mut index = offset.min(units.len());
    while let Some((c, span)) = char_before(units, index) {
        if !c.is_whitespace() {
            break;
        }
        index -= span;
    }
    let Some((last, _)) = char_before(units, index) else {
        return 0;
    };
    let class = word_class(last);
    while let Some((c, span)) = char_before(units, index) {
        if word_class(c) != class {
            break;
        }
        index -= span;
    }
    index
}

impl TextEditModel {
    /// An empty model with the caret at 0.
    pub fn new() -> TextEditModel {
        TextEditModel::default()
    }

    /// The committed text (UTF-8 storage; positions are UTF-16).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text length in UTF-16 code units.
    pub fn len_utf16(&self) -> u32 {
        utf16_len(&self.text)
    }

    /// The selection start in UTF-16 code units.
    pub fn selection_start(&self) -> u32 {
        self.selection_start
    }

    /// The selection length in UTF-16 code units.
    pub fn selection_length(&self) -> u32 {
        self.selection_length
    }

    /// The open IME composition text (empty when none).
    pub fn composition(&self) -> &str {
        &self.composition
    }

    /// The start and length of the text that the open composition replaces, `None` when no
    /// composition is open.
    pub(crate) fn composition_range(&self) -> Option<(u32, u32)> {
        self.composition_range
    }

    /// The selected text as a Rust `String` (never splits a code point).
    pub fn selected_text(&self) -> String {
        let units = to_units(&self.text);
        let start = self.selection_start as usize;
        let end = (start + self.selection_length as usize).min(units.len());
        if start >= end {
            return String::new();
        }
        from_units(&units[start..end])
    }

    /// Clamps `offset` to a UTF-16 code-point boundary inside the text ([`utf16_floor`]).
    pub fn floor(&self, offset: u32) -> u32 {
        utf16_floor(&self.text, offset).min(self.len_utf16())
    }

    /// The selection as a UTF-16 `[start, end)` pair, clamped to the text.
    pub fn selection_range(&self) -> (u32, u32) {
        let len = self.len_utf16();
        let start = self.floor(self.selection_start);
        let end = self.floor(start.saturating_add(self.selection_length)).min(len).max(start);
        (start, end)
    }

    /// Sets the selection, clamped to the text and floored to a code-point boundary.
    fn set_range(&mut self, start: u32, end: u32) {
        let len = self.len_utf16();
        let start = self.floor(start);
        let end = self.floor(end).min(len).max(start);
        self.selection_start = start;
        self.selection_length = end - start;
    }

    /// `TextBox.Select(start, length)`: negative values are a typed error; out-of-range values
    /// clamp (WinUI/Uno `When_Calling_Select_With_*`).
    pub fn select(&mut self, start: i32, length: i32) -> Result<(), EditError> {
        if start < 0 || length < 0 {
            return Err(EditError::InvalidArgument);
        }
        let len = self.len_utf16();
        let start = self.floor(start as u32).min(len);
        let end = self
            .floor(start.saturating_add(length as u32))
            .min(len)
            .max(start);
        self.selection_start = start;
        self.selection_length = end - start;
        Ok(())
    }

    /// `TextBox.SelectAll()`: the whole text, or (0, 0) when empty.
    pub fn select_all(&mut self) {
        self.selection_start = 0;
        self.selection_length = self.len_utf16();
    }

    /// Sets a clamped `[start, start + length)` selection (used by caret navigation and the
    /// `SelectionStart`/`SelectionLength` properties).
    pub fn set_selection(&mut self, start: u32, length: u32) {
        self.set_range(start, start.saturating_add(length));
    }

    /// Sets `SelectionStart`, keeping `SelectionLength` inside the text (TextBox's setter runs
    /// `Select(start, SelectionLength)`).
    pub fn set_selection_start(&mut self, start: i32) {
        let length = self.selection_length as i32;
        let _ = self.select(start, length);
    }

    /// Sets `SelectionLength` from the current start (TextBox's setter runs `Select`).
    pub fn set_selection_length(&mut self, length: i32) {
        let start = self.selection_start as i32;
        let _ = self.select(start, length);
    }

    /// Replaces the selection with `value` (UTF-8 text), normalized, capped and truncated to
    /// `max_length` (0 = unlimited). The line-ending rule applies to `value` only, so in a
    /// single-line box `value` ends at its first line ending and the text behind the caret stays,
    /// as in RichEdit. Returns whether the model changed.
    pub fn insert_str(&mut self, value: &str, accepts_return: bool, max_length: i32) -> bool {
        let units = to_units(value);
        self.replace_selection(&units, Some(accepts_return), max_length)
    }

    /// Replaces the selection with raw UTF-16 units; unpaired surrogates become U+FFFD and
    /// truncation never splits a surrogate pair.
    pub fn insert_utf16(&mut self, units: &[u16], max_length: i32) -> bool {
        let sanitized = sanitize_units(units);
        self.replace_selection(&sanitized, None, max_length)
    }

    /// One `CharacterReceived` code unit (plain-character path): surrogate halves pair via
    /// `pending_high`; control characters are dropped (Uno's `CharacterReceived` rule).
    pub fn insert_code_unit(
        &mut self,
        unit: u16,
        pending_high: &mut Option<u16>,
        max_length: i32,
    ) -> bool {
        if let Some(high) = pending_high.take() {
            if (0xDC00..=0xDFFF).contains(&unit) {
                return self.insert_utf16(&[high, unit], max_length);
            }
            // An unpaired high surrogate is sanitized to U+FFFD before the new unit.
            let replaced = self.insert_utf16(&[0xFFFD], max_length);
            let inserted = self.insert_code_unit(unit, pending_high, max_length);
            return replaced || inserted;
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            *pending_high = Some(unit);
            return false;
        }
        if (0xDC00..=0xDFFF).contains(&unit) {
            return self.insert_utf16(&[0xFFFD], max_length);
        }
        if unit >= 0x20 && unit != 0x7F {
            return self.insert_utf16(&[unit], max_length);
        }
        false
    }

    /// Enter key with `AcceptsReturn`: inserts a CR at the selection.
    pub fn insert_return(&mut self, max_length: i32) -> bool {
        self.replace_selection(&[b'\r' as u16], None, max_length)
    }

    /// All inserted text passes here. The caret stands behind what went in, so the new text gets
    /// its final form before it is counted: a cut to [`MAX_PASTE_UTF16`], the line endings
    /// (`None` keeps them), then a cut to the places that `max_length` leaves.
    fn replace_selection(
        &mut self,
        new_units: &[u16],
        line_ending_mode: Option<bool>,
        max_length: i32,
    ) -> bool {
        let mut units = to_units(&self.text);
        let (start, end) = self.selection_range();
        let (start, end) = (start as usize, (end as usize).min(units.len()));
        let mut take = whole_units(new_units, MAX_PASTE_UTF16);
        if new_units[..take].ends_with(&[b'\r' as u16]) && new_units.get(take) == Some(&(b'\n' as u16)) {
            take -= 1;
        }
        let mut inserted = new_units[..take].to_vec();
        if let Some(accepts_return) = line_ending_mode {
            inserted = to_units(&normalize_line_endings(&from_units(&inserted), accepts_return));
        }
        if max_length > 0 {
            let base_len = units.len() - (end - start);
            let available = (max_length as usize).saturating_sub(base_len);
            inserted.truncate(whole_units(&inserted, available));
        }
        let caret = (start + inserted.len()) as u32;
        units.splice(start..end, inserted);
        let mut text = from_units(&units);
        if max_length > 0 {
            // The text around it may be longer than a MaxLength that was set later.
            text = truncate_to_units(&text, max_length as usize);
        }
        let changed = text != self.text;
        self.text = text;
        self.selection_start = utf16_floor(&self.text, caret);
        self.selection_length = 0;
        changed
    }

    /// `TextBox.Text = value`: normalizes line endings, truncates to `MaxLength`, resets the
    /// selection to (0, 0) and clears the composition. Returns whether the text changed.
    pub fn set_text(&mut self, value: &str, accepts_return: bool, max_length: i32) -> bool {
        let mut normalized = normalize_line_endings(value, accepts_return);
        if max_length > 0 {
            normalized = truncate_to_units(&normalized, max_length as usize);
        }
        let changed = normalized != self.text;
        self.text = normalized;
        self.selection_start = 0;
        self.selection_length = 0;
        self.composition_cancelled();
        changed
    }

    fn delete_range(&mut self, start: u32, end: u32) -> bool {
        let mut units = to_units(&self.text);
        let (start, end) = (start as usize, (end as usize).min(units.len()));
        if start >= end {
            return false;
        }
        units.drain(start..end);
        self.text = from_units(&units);
        self.selection_start = start as u32;
        self.selection_length = 0;
        true
    }

    /// Deletes the selection, or the previous code point when nothing is selected.
    pub fn delete_previous_code_point(&mut self) -> bool {
        let (start, end) = self.selection_range();
        if start != end {
            return self.delete_range(start, end);
        }
        if start == 0 {
            return false;
        }
        let units = to_units(&self.text);
        let step = char_before(&units, start as usize).map_or(1, |(_, span)| span);
        self.delete_range(start - step as u32, start)
    }

    /// Deletes the selection, or the next code point when nothing is selected.
    pub fn delete_next_code_point(&mut self) -> bool {
        let (start, end) = self.selection_range();
        if start != end {
            return self.delete_range(start, end);
        }
        let units = to_units(&self.text);
        if start as usize >= units.len() {
            return false;
        }
        let step = char_at(&units, start as usize).map_or(1, |(_, span)| span);
        self.delete_range(start, start + step as u32)
    }

    /// Ctrl+Backspace: deletes the previous word (and any whitespace before it).
    pub fn delete_previous_word(&mut self) -> bool {
        let (start, end) = self.selection_range();
        if start != end {
            return self.delete_range(start, end);
        }
        if start == 0 {
            return false;
        }
        let units = to_units(&self.text);
        let target = word_backward_start(&units, start as usize) as u32;
        self.delete_range(target, start)
    }

    /// Ctrl+Delete: deletes the next word (and the whitespace after it).
    pub fn delete_next_word(&mut self) -> bool {
        let (start, end) = self.selection_range();
        if start != end {
            return self.delete_range(start, end);
        }
        let units = to_units(&self.text);
        if start as usize >= units.len() {
            return false;
        }
        let target = word_forward_end(&units, start as usize) as u32;
        self.delete_range(start, target)
    }

    /// IME composition started: the composition buffer is reset, and the composition will replace
    /// the selection of this moment.
    pub fn composition_started(&mut self) {
        self.composition.clear();
        let (start, end) = self.selection_range();
        self.composition_range = Some((start, end - start));
    }

    /// IME composition text changed.
    pub fn composition_updated(&mut self, text: &str) {
        self.composition.clear();
        self.composition.push_str(text);
    }

    /// IME composition committed: the composition replaces the range it started at (the selection
    /// when no composition is open) as plain text.
    pub fn composition_committed(
        &mut self,
        text: &str,
        accepts_return: bool,
        max_length: i32,
    ) -> bool {
        if let Some((start, length)) = self.composition_cancelled() {
            self.set_selection(start, length);
        }
        self.insert_str(text, accepts_return, max_length)
    }

    /// IME composition cancelled: the pre-composition text is untouched. Returns the range of the
    /// composition that was open.
    pub fn composition_cancelled(&mut self) -> Option<(u32, u32)> {
        self.composition.clear();
        self.composition_range.take()
    }

    /// Copies the selection to the core clipboard buffer (`Clipboard`/`DataPackage`); returns
    /// the copied text, or `None` when nothing is selected.
    pub fn copy_selection_to_clipboard(&self) -> Option<String> {
        let text = self.selected_text();
        if text.is_empty() {
            return None;
        }
        let mut package = DataPackage::new();
        package.set_text(&text);
        Clipboard::set_content(&package);
        Some(text)
    }

    /// Cuts the selection: copies it, then removes it from the text.
    pub fn cut_selection_to_clipboard(&mut self) -> Option<String> {
        let text = self.copy_selection_to_clipboard()?;
        let (start, end) = self.selection_range();
        self.delete_range(start, end);
        Some(text)
    }

    /// Pastes the clipboard's plain text at the selection (bounded paste, `MaxLength`).
    pub fn paste_from_clipboard(&mut self, accepts_return: bool, max_length: i32) -> bool {
        let Ok(text) = Clipboard::get_content().get_text() else {
            return false;
        };
        self.insert_str(&text, accepts_return, max_length)
    }

    /// The next word boundary from `offset` (Ctrl+Right / Ctrl+Shift+Right).
    pub fn word_forward(&self, offset: u32) -> u32 {
        let units = to_units(&self.text);
        word_forward_end(&units, self.floor(offset) as usize) as u32
    }

    /// The previous word boundary from `offset` (Ctrl+Left / Ctrl+Shift+Left).
    pub fn word_backward(&self, offset: u32) -> u32 {
        let units = to_units(&self.text);
        word_backward_start(&units, self.floor(offset) as usize) as u32
    }

    /// Moves the caret one code point left (collapsing a selection to its start); with `shift`
    /// extends or shrinks the selection instead. Returns whether anything changed.
    pub fn move_left(&mut self, shift: bool) -> bool {
        let (start, end) = self.selection_range();
        let units = to_units(&self.text);
        if shift {
            if start == 0 {
                return false;
            }
            let step = char_before(&units, start as usize).map_or(1, |(_, span)| span);
            let new_start = start - step as u32;
            self.selection_start = new_start;
            self.selection_length = end - new_start;
            true
        } else if start != end {
            self.selection_start = start;
            self.selection_length = 0;
            true
        } else if start == 0 {
            false
        } else {
            let step = char_before(&units, start as usize).map_or(1, |(_, span)| span);
            self.selection_start = start - step as u32;
            self.selection_length = 0;
            true
        }
    }

    /// Moves the caret one code point right (collapsing a selection to its end); with `shift`
    /// extends or shrinks the selection instead. Returns whether anything changed.
    pub fn move_right(&mut self, shift: bool) -> bool {
        let (start, end) = self.selection_range();
        let units = to_units(&self.text);
        let len = units.len() as u32;
        if shift {
            if end < len {
                let step = char_at(&units, end as usize).map_or(1, |(_, span)| span);
                let new_end = end + step as u32;
                self.selection_start = start;
                self.selection_length = new_end - start;
                true
            } else if start != end {
                let step = char_at(&units, start as usize).map_or(1, |(_, span)| span);
                self.selection_start = start + step as u32;
                self.selection_length = end - self.selection_start;
                true
            } else {
                false
            }
        } else if start != end {
            self.selection_start = end;
            self.selection_length = 0;
            true
        } else if start == len {
            false
        } else {
            let step = char_at(&units, start as usize).map_or(1, |(_, span)| span);
            self.selection_start = start + step as u32;
            self.selection_length = 0;
            true
        }
    }

    /// Ctrl+Left / Ctrl+Right: moves by word chunk; with `shift` extends or shrinks.
    pub fn move_word(&mut self, forward: bool, shift: bool) -> bool {
        let (start, end) = self.selection_range();
        let units = to_units(&self.text);
        let len = units.len() as u32;
        if shift {
            let edge = end;
            let new_edge = if forward {
                word_forward_end(&units, edge as usize) as u32
            } else {
                word_backward_start(&units, edge as usize) as u32
            };
            if new_edge == edge {
                return false;
            }
            if !forward && new_edge < start {
                self.selection_start = new_edge;
                self.selection_length = edge - new_edge;
            } else {
                self.selection_start = start;
                self.selection_length = new_edge.saturating_sub(start);
            }
            true
        } else if start != end {
            self.selection_start = if forward { end } else { start };
            self.selection_length = 0;
            true
        } else if forward {
            if start >= len {
                return false;
            }
            let target = word_forward_end(&units, start as usize) as u32;
            if target == start {
                return false;
            }
            self.selection_start = target;
            self.selection_length = 0;
            true
        } else {
            if start == 0 {
                return false;
            }
            let target = word_backward_start(&units, start as usize) as u32;
            if target == start {
                return false;
            }
            self.selection_start = target;
            self.selection_length = 0;
            true
        }
    }

    /// Home/End on the logical line (split at CR) containing `offset`: the line's bounds with
    /// the line break excluded from the end. `ctrl` moves to the text start/end instead.
    pub fn line_bounds(&self, offset: u32, ctrl: bool) -> (u32, u32) {
        let units = to_units(&self.text);
        let len = units.len() as u32;
        if ctrl {
            return (0, len);
        }
        let offset = self.floor(offset).min(len) as usize;
        let start = units[..offset]
            .iter()
            .rposition(|&unit| unit == b'\r' as u16)
            .map_or(0, |index| index + 1) as u32;
        let end = units[offset..]
            .iter()
            .position(|&unit| unit == b'\r' as u16)
            .map_or(units.len(), |index| offset + index) as u32;
        (start, end)
    }

    /// Moves to the line start (Home) or end (End); with `shift` extends the selection.
    pub fn move_to_line_edge(&mut self, end: bool, ctrl: bool, shift: bool) -> bool {
        let (start, current_end) = self.selection_range();
        let edge_offset = if shift { current_end } else { start };
        let (line_start, line_end) = self.line_bounds(edge_offset, ctrl);
        if shift {
            let new_start = if end {
                start
            } else {
                line_start.min(start)
            };
            let new_end = if end { line_end.max(start) } else { start };
            let changed = new_start != start || new_end != current_end;
            self.selection_start = new_start;
            self.selection_length = new_end - new_start;
            changed
        } else {
            let target = if end { line_end } else { line_start };
            let changed = start != target || current_end != start;
            self.selection_start = target;
            self.selection_length = 0;
            changed
        }
    }
}

/// Sanitizes raw UTF-16 units: a pair stays a pair, an unpaired surrogate becomes U+FFFD.
fn sanitize_units(units: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    let mut index = 0;
    while index < units.len() {
        let unit = units[index];
        if (0xD800..=0xDBFF).contains(&unit) {
            if let Some(&low) = units.get(index + 1)
                && (0xDC00..=0xDFFF).contains(&low)
            {
                out.push(unit);
                out.push(low);
                index += 2;
                continue;
            }
            out.push(0xFFFD);
        } else if (0xDC00..=0xDFFF).contains(&unit) {
            out.push(0xFFFD);
        } else {
            out.push(unit);
        }
        index += 1;
    }
    out
}

/// Truncates `text` to at most `max_units` UTF-16 code units without splitting a surrogate pair.
fn truncate_to_units(text: &str, max_units: usize) -> String {
    let units = to_units(text);
    if units.len() <= max_units {
        return text.to_owned();
    }
    from_units(&units[..whole_units(&units, max_units)])
}

/// How many of `units` fit into `max_units` without splitting a surrogate pair.
fn whole_units(units: &[u16], max_units: usize) -> usize {
    if units.len() <= max_units {
        return units.len();
    }
    match max_units.checked_sub(1) {
        Some(last) if (0xD800..=0xDBFF).contains(&units[last]) => last,
        _ => max_units,
    }
}

/// Every class vtable owned by the text-editing family, sorted by `TypeIndex` for binary
/// search.
static TEXT_EDITING_VTABLES: &[&ClassVTable] = &[
    PasswordBox::class_vtable(), // 351 TYPE_PASSWORDBOX
    TextBox::class_vtable(), // 451 TYPE_TEXTBOX
    Hyperlink::class_vtable(), // 518 TYPE_HYPERLINK
    CommandBarFlyout::class_vtable(), // 1064 TYPE_COMMANDBARFLYOUT
    NumberBox::class_vtable(), // 1095 TYPE_NUMBERBOX
    TextCommandBarFlyout::class_vtable(), // 1119 TYPE_TEXTCOMMANDBARFLYOUT
];

/// Every class vtable owned by the text-editing family, sorted by `TypeIndex`.
pub fn vtables() -> &'static [&'static ClassVTable] {
    TEXT_EDITING_VTABLES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_clamps_and_floors_surrogate_pairs() {
        let mut model = TextEditModel::new();
        assert!(model.set_text("a😀b", false, 0));
        // "a" is 1 unit, the emoji is 2 units (offsets 1..3), "b" is at 3.
        assert_eq!(model.select(2, 1), Ok(()));
        assert_eq!((model.selection_start(), model.selection_length()), (1, 0));
        assert_eq!(model.selected_text(), "");
        assert_eq!(model.select(-1, 0), Err(EditError::InvalidArgument));
        assert_eq!(model.select(0, -1), Err(EditError::InvalidArgument));
    }

    #[test]
    fn deleting_an_emoji_removes_the_whole_pair() {
        let mut model = TextEditModel::new();
        assert!(model.set_text("a😀", false, 0));
        model.select_all();
        assert!(model.delete_previous_code_point());
        assert_eq!(model.text(), "");
    }
}

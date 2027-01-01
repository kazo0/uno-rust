//! `Microsoft.UI.Xaml.Controls.TextBox`: the shared [`TextEditModel`] as an editable control
//! with caret, selection, clipboard, IME composition, context flyout and its automation peer
//! (CTRL-02, CTRL-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextBox_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextBox.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextBoxView.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextViewEditor.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/ImeSessionCoordinator.cs
//! Implements: Microsoft.UI.Xaml.Controls.TextBox
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.ContextFlyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox_TextCopies.skia.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleTextBox.cs
//!
//! WinUI delegates editing to the closed windowless RichEdit control
//! (`winui@14364e6c src/dxaml/xcp/core/native/text/Controls/TextBoxView.h:62`); Uno's managed
//! `TextViewEditor`/`TextBoxView` is the behavioural source (D-05,
//! `tracking/deviations/08-04-text-input-uno-source.md`). The shared [`TextEditModel`] owns the
//! text, the UTF-16 caret/selection and the IME composition buffer.
//!
//! **Template.** `OnApplyTemplate` looks up `ContentElement` (the Fluent ScrollViewer; a
//! ContentControl), `PlaceholderTextContentPresenter` (TextBlock) and `DeleteButton` (Button).
//! Inside `ContentElement` a `Grid` hosts the display `TextBlock` (the text, with the selection
//! range as a `TextHighlighter` background) and a 1px caret `Border` positioned from the
//! TextBlock's laid-out cluster geometry (`text_block_caret_position`). `CommonStates` runs
//! `Normal`/`PointerOver`/`Focused`/`Disabled`; `ButtonStates` runs `ButtonVisible`/
//! `ButtonCollapsed`.
//!
//! **Input.** KeyDown drives editing and navigation (Left/Right/Home/End/Up/Down, Backspace/
//! Delete, Ctrl+word/line/A/C/X/V/Z/Y, Shift-selection, Enter when `AcceptsReturn`); CharacterReceived
//! inserts typed characters with surrogate pairing; the Phase 5 [`TextInputClient`] seam drives
//! IME composition (`composition_started/updated/committed/cancelled`) and `notify_caret_changed`
//! runs after every caret move with no class-data borrow held. The composed text is on screen, but
//! `Text` has it only after the commit. `TextCompositionStarted`, `TextCompositionChanged` and
//! `TextCompositionEnded` come from the same four callbacks, and from any other change of the text
//! (`tracking/deviations/11-10-text-composition-events.md`). Caret blink uses a
//! `DispatcherTimer` on the dispatcher clock (never a clock read in core).
//!
//! **Clipboard.** Copy/cut/paste go through the Phase 6 `Clipboard`/`DataPackage` buffer with the
//! `TextControlPaste`, `TextControlCopyingToClipboard` and `TextControlCuttingToClipboard`
//! events (a handler's `Handled` skips the default). Pasted text is plain text only, capped and
//! truncated to `MaxLength`; no text is logged (T-08-06).
//!
//! **History.** Every edit goes through `apply_model_op`, which records the old text and both
//! selections when it commits the new model, before any event. A run of typing is one step. `Text`
//! from code, the delete button and an edit that `BeforeTextChanging` refuses clear the history, so
//! a removed text does not come back. The rules, and where they differ from Uno, are in
//! `tracking/deviations/261228-g44-text-box-undo-history.md`.
//!
//! **Context flyout.** `ContextFlyout` (from the Fluent style or the app) opens on RightTapped;
//! the command availability and execution for `TextCommandBarFlyout` (08-06) is exposed through
//! [`TextBox::command_bar_state`] and [`TextBox::execute_command`].
//!
//! **Header.** `UpdateHeaderPresenterVisibility` realizes the deferred `HeaderContentPresenter`
//! for a `HeaderTemplate` or a non-empty `Header` and collapses it otherwise.
//!
//! Not ported: touch grippers, spell-check, the description
//! presenter's layout beyond its template bindings, and the OS UIA host bridge.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use uno_appmodel::clipboard::Clipboard;
use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherTimer;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_FRAMEWORKELEMENT_SIZECHANGED, EVENT_TEXTBOX_BEFORETEXTCHANGING,
    EVENT_TEXTBOX_COPYINGTOCLIPBOARD, EVENT_TEXTBOX_CUTTINGTOCLIPBOARD, EVENT_TEXTBOX_PASTE,
    EVENT_TEXTBOX_SELECTIONCHANGED, EVENT_TEXTBOX_SELECTIONCHANGING, EVENT_TEXTBOX_TEXTCHANGED,
    EVENT_TEXTBOX_TEXTCHANGING, EVENT_TEXTBOX_TEXTCOMPOSITIONCHANGED,
    EVENT_TEXTBOX_TEXTCOMPOSITIONENDED, EVENT_TEXTBOX_TEXTCOMPOSITIONSTARTED,
    EVENT_UIELEMENT_CHARACTERRECEIVED,
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_LOSTFOCUS,
    EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS,
    PROP_CONTROL_FONTSIZE, PROP_CONTROL_FOREGROUND, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_TEXTBLOCK_TEXTALIGNMENT, PROP_TEXTBLOCK_TEXTWRAPPING, PROP_TEXTBOX_ACCEPTSRETURN,
    PROP_TEXTBOX_CANPASTECLIPBOARDCONTENT, PROP_TEXTBOX_CANREDO, PROP_TEXTBOX_CANUNDO,
    PROP_TEXTBOX_HEADER, PROP_TEXTBOX_HEADERTEMPLATE,
    PROP_TEXTBOX_ISREADONLY,
    PROP_TEXTBOX_MAXLENGTH, PROP_TEXTBOX_PLACEHOLDERTEXT, PROP_TEXTBOX_SELECTEDTEXT,
    PROP_TEXTBOX_SELECTIONHIGHLIGHTCOLOR, PROP_TEXTBOX_SELECTIONLENGTH, PROP_TEXTBOX_SELECTIONSTART,
    PROP_TEXTBOX_TEXT, PROP_TEXTBOX_TEXTALIGNMENT, PROP_TEXTBOX_TEXTWRAPPING,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_UIELEMENT_CONTEXTFLYOUT,
    PROP_UIELEMENT_VISIBILITY, TYPE_CONTENTCONTROL, TYPE_CONTENTPRESENTER,
    TYPE_SCROLLVIEWER, TYPE_TEXTBOX,
};
use uno_props::events::raise_direct_event;
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, SolidColorBrush,
    StructValue, Value,
};
use uno_types::Thickness;

use super::text_box_automation_peer;
use super::text_event_args::{
    TextCompositionChangedEventArgs, TextCompositionEndedEventArgs, TextCompositionStartedEventArgs,
};
use super::TextEditModel;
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
use crate::keyboard_accelerator::{KeyboardAccelerator, KeyboardAcceleratorCollection, ProcessKeyboardAcceleratorEventArgs};
use crate::panel::Panel;
use crate::routed_event::{EventIndex, HandlerToken, RoutedEventHandlerFn};
use crate::text_block::{
    self, TextBlock,
};
use crate::text_input::{
    INPUT_SCOPE_DEFAULT, TextInputClient, abandon_composition, notify_caret_changed, register_client,
    unregister_client,
};
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;
use crate::visual_state_manager::VisualStateManager;

// Re-exported helper constants (the table names the property ids; these are plain aliases).
const PROP_TEXTBOX_TEXT_ID: u32 = PROP_TEXTBOX_TEXT;

/// `Windows.System.VirtualKey` values the editing keys use.
const VK_BACK: u32 = 8;
const VK_TAB: u32 = 9;
const VK_RETURN: u32 = 13;
const VK_SHIFT: u32 = 16;
const VK_CONTROL: u32 = 17;
const VK_MENU: u32 = 18;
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
const VK_Z: u32 = 90;
const VK_Y: u32 = 89;

/// `VirtualKeyModifiers` bits.
const MODIFIER_CONTROL: u32 = 1;
const MODIFIER_MENU: u32 = 2;
const MODIFIER_SHIFT: u32 = 4;

/// `FocusState` is Unfocused when this is the state.
const FOCUS_UNFOCUSED: FocusState = FocusState::Unfocused;

/// `TextWrapping.NoWrap`.
const TEXT_WRAPPING_NO_WRAP: i64 = 1;

/// `ScrollBarVisibility.Disabled` / `ScrollBarVisibility.Hidden`.
const SCROLL_BAR_VISIBILITY_DISABLED: i64 = 0;
const SCROLL_BAR_VISIBILITY_HIDDEN: i64 = 2;

/// `Visibility.Visible` / `Visibility.Collapsed`.
const VISIBLE: i64 = 0;
const COLLAPSED: i64 = 1;

/// Caret blink interval: 530 ms in 100-ns `TimeSpan` ticks (Uno's `CaretBlinkInterval`).
const CARET_BLINK_TICKS: i64 = 530 * 10_000;

/// Default selection highlight when `SelectionHighlightColor` is unset.
const DEFAULT_SELECTION_HIGHLIGHT: &str = "#FF0078D4";

/// `Microsoft.UI.Xaml.Controls.TextBoxBeforeTextChangingEventArgs` payload.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct TextBoxBeforeTextChangingEventArgs {
    new_text: String,
    cancel: bool,
}

impl std::fmt::Debug for TextBoxBeforeTextChangingEventArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextBoxBeforeTextChangingEventArgs")
            .field("cancel", &self.cancel)
            .finish_non_exhaustive()
    }
}

impl TextBoxBeforeTextChangingEventArgs {
    /// `NewText`.
    pub fn new_text(&self) -> &str {
        &self.new_text
    }

    /// `Cancel`: set to refuse the text change.
    pub fn cancel(&self) -> bool {
        self.cancel
    }

    /// Sets `Cancel`.
    pub fn set_cancel(&mut self, cancel: bool) {
        self.cancel = cancel;
    }
}

/// `Microsoft.UI.Xaml.Controls.TextBoxTextChangingEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextBoxTextChangingEventArgs {
    is_content_changing: bool,
}

impl TextBoxTextChangingEventArgs {
    /// `IsContentChanging`.
    pub fn is_content_changing(&self) -> bool {
        self.is_content_changing
    }
}

/// `Microsoft.UI.Xaml.Controls.TextBoxSelectionChangingEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextBoxSelectionChangingEventArgs {
    selection_start: i32,
    selection_length: i32,
    cancel: bool,
}

impl TextBoxSelectionChangingEventArgs {
    /// `SelectionStart`.
    pub fn selection_start(&self) -> i32 {
        self.selection_start
    }

    /// `SelectionLength`.
    pub fn selection_length(&self) -> i32 {
        self.selection_length
    }

    /// `Cancel`: set to refuse the selection change.
    pub fn cancel(&self) -> bool {
        self.cancel
    }

    /// Sets `Cancel`.
    pub fn set_cancel(&mut self, cancel: bool) {
        self.cancel = cancel;
    }
}

/// `Microsoft.UI.Xaml.Controls.TextChangedEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextChangedEventArgs {
    is_user_modifying_text: bool,
}

impl TextChangedEventArgs {
    /// `IsUserModifyingText`: true when the change came from user editing (typing, key
    /// commands, paste, IME commit) rather than a programmatic `Text` write.
    pub fn is_user_modifying_text(&self) -> bool {
        self.is_user_modifying_text
    }
}

/// `Microsoft.UI.Xaml.Controls.TextControlPasteEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextControlPasteEventArgs {
    handled: bool,
}

impl TextControlPasteEventArgs {
    /// `Handled`: set to skip the default paste.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `Handled`.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }
}

/// `Microsoft.UI.Xaml.Controls.TextControlCopyingToClipboardEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextControlCopyingToClipboardEventArgs {
    handled: bool,
}

impl TextControlCopyingToClipboardEventArgs {
    /// `Handled`: set to skip the default copy.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `Handled`.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }
}

/// `Microsoft.UI.Xaml.Controls.TextControlCuttingToClipboardEventArgs` payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextControlCuttingToClipboardEventArgs {
    handled: bool,
}

impl TextControlCuttingToClipboardEventArgs {
    /// `Handled`: set to skip the default cut.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `Handled`.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }
}

/// The commands `TextCommandBarFlyout` (08-06) offers for a TextBox.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextCommandBarState {
    /// Cut is available (a selection exists and the box is not read-only).
    pub cut: bool,
    /// Copy is available (a selection exists).
    pub copy: bool,
    /// Paste is available (the box is not read-only and the clipboard holds text).
    pub paste: bool,
    /// Undo is available (a step to undo and the box is not read-only).
    pub undo: bool,
    /// Redo is available (a step to redo and the box is not read-only).
    pub redo: bool,
    /// Select all is available (not everything is already selected).
    pub select_all: bool,
}

/// One TextBox context command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextCommand {
    /// Cut the selection.
    Cut,
    /// Copy the selection.
    Copy,
    /// Paste the clipboard at the selection.
    Paste,
    /// Undo the last edit.
    Undo,
    /// Redo the edit that was undone last.
    Redo,
    /// Select the whole text.
    SelectAll,
}

/// How many steps the history keeps. WinUI does not set a limit on its RichEdit control; 100 is
/// the documented default of that control (`EM_SETUNDOLIMIT`).
const UNDO_LIMIT: usize = 100;

/// What an edit does to the history.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EditKind {
    /// Extends the open run of typing, or starts one.
    Typing,
    /// Is a step of its own.
    Step,
    /// Ctrl+Delete: a step of its own that selects the word when it brings it back.
    DeleteWord,
    /// Clears the history.
    Clear,
    Undo,
    Redo,
}

/// One undoable edit. No `Debug`: it holds what the user typed.
struct Step {
    /// The text on the other side of the edit: before it in `History::undo`, after it in
    /// `History::redo`.
    text: String,
    /// The start and length of the selection before and after the edit.
    before: (u32, u32),
    after: (u32, u32),
}

/// The steps to undo and to redo, the latest last (`TextBoxCore._history`). No `Debug`, as [`Step`].
#[derive(Default)]
struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// A run of typing is open: the next typed character extends the last step.
    typing: bool,
}

impl History {
    /// Records the edit from the model `old` to the model `new`.
    fn record(&mut self, kind: EditKind, old: TextEditModel, new: &TextEditModel) {
        match kind {
            EditKind::Clear => *self = History::default(),
            EditKind::Undo | EditKind::Redo => {
                let (from, to) = if kind == EditKind::Undo {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                // Nothing to move when a handler cleared the history meanwhile.
                if let Some(step) = from.pop() {
                    to.push(Step { text: old.text, ..step });
                }
            }
            _ if old.text == new.text => {}
            _ => {
                let mut before = (old.selection_start, old.selection_length);
                let after = (new.selection_start, new.selection_length);
                if kind == EditKind::Typing
                    && self.typing
                    && before.1 == 0
                    && let Some(step) = self.undo.last_mut()
                {
                    step.after = after;
                    return;
                }
                if kind == EditKind::DeleteWord && before.1 == 0 {
                    before.1 = old.len_utf16().saturating_sub(new.len_utf16());
                }
                self.typing = kind == EditKind::Typing;
                self.redo.clear();
                self.undo.push(Step { text: old.text, before, after });
                if self.undo.len() > UNDO_LIMIT {
                    self.undo.remove(0);
                }
            }
        }
    }
}

/// Per-TextBox state (the `TextBoxCore`/`TextBoxView` members), in `ControlData::extra`.
struct TextBoxData {
    model: TextEditModel,
    history: History,
    drag: Option<super::PointerDrag>,
    pointer_focus_range: Option<(u32, u32)>,
    pending_high: Option<u16>,
    is_pointer_over: bool,
    editor: Option<Weak<DependencyObject>>,
    /// The template's `ContentElement` (the Fluent ScrollViewer hosting the text view).
    content_element: Option<Weak<DependencyObject>>,
    caret: Option<Weak<DependencyObject>>,
    placeholder: Option<Weak<DependencyObject>>,
    delete_button: Option<Weak<DependencyObject>>,
    highlighter: Option<Weak<DependencyObject>>,
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
    caret_timer: Option<DispatcherTimer>,
    caret_visible: bool,
    /// Set while the control itself writes a dependency property (text/selection sync) so the
    /// property-changed hook does not treat it as an app write.
    syncing: bool,
    /// The last text written to the display TextBlock.
    last_editor_text: String,
}

impl Default for TextBoxData {
    fn default() -> Self {
        TextBoxData {
            model: TextEditModel::new(),
            history: History::default(),
            drag: None,
            pointer_focus_range: None,
            pending_high: None,
            is_pointer_over: false,
            editor: None,
            content_element: None,
            caret: None,
            placeholder: None,
            delete_button: None,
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
    /// Weak references from a `TextInputClient`'s context pointer (the TextBox address) to the
    /// TextBox, so client callbacks never keep a TextBox alive.
    static TEXT_BOXES: RefCell<HashMap<usize, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

fn ctx_of(element: &DependencyObject) -> *mut c_void {
    address(element) as *mut c_void
}

fn upgrade_ctx(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    TEXT_BOXES.with(|boxes| boxes.borrow().get(&(ctx as usize)).and_then(Weak::upgrade))
}

fn with_data<R>(text_box: &DependencyObject, f: impl FnOnce(&mut TextBoxData) -> R) -> Option<R> {
    text_box
        .class_data_mut::<ControlData, _>(|data| {
            data.extra.as_mut().and_then(|extra| extra.downcast_mut::<TextBoxData>()).map(f)
        })
        .flatten()
}

fn data<R: Default>(text_box: &DependencyObject, f: impl FnOnce(&TextBoxData) -> R) -> R {
    text_box
        .class_data::<ControlData, _>(|data| {
            data.extra.as_ref().and_then(|extra| extra.downcast_ref::<TextBoxData>()).map(f)
        })
        .flatten()
        .unwrap_or_default()
}

fn i32_property(element: &DependencyObject, property: u32) -> i32 {
    match element.get_value(PropertyIndex(property)) {
        Value::I32(value) => value,
        Value::F64(value) => value as i32,
        _ => 0,
    }
}

fn bool_property(element: &DependencyObject, property: u32) -> bool {
    matches!(element.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn accepts_return(text_box: &DependencyObject) -> bool {
    bool_property(text_box, PROP_TEXTBOX_ACCEPTSRETURN)
}

fn max_length(text_box: &DependencyObject) -> i32 {
    i32_property(text_box, PROP_TEXTBOX_MAXLENGTH)
}

fn is_read_only(text_box: &DependencyObject) -> bool {
    bool_property(text_box, PROP_TEXTBOX_ISREADONLY)
}

fn is_enabled(text_box: &DependencyObject) -> bool {
    !matches!(text_box.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false))
}

fn selection(text_box: &DependencyObject) -> (u32, u32) {
    data(text_box, |data| {
        (data.model.selection_start(), data.model.selection_length())
    })
}

pub(crate) static TEXT_BOX_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTBOX),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_text_box),
    default_value: Some(text_box_default_value),
    validate_set: Some(text_box_validate_set),
    coerce_value: Some(text_box_coerce_value),
    on_property_changed: Some(text_box_property_changed),
    drain_class_data: Some(text_box_drain_class_data),
    on_apply_template: Some(text_box_on_apply_template),
    on_create_automation_peer: Some(text_box_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn text_box_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_TEXTBOX_TEXT | PROP_TEXTBOX_PLACEHOLDERTEXT | PROP_TEXTBOX_SELECTEDTEXT => {
            Some(Value::Str(String::new().into()))
        }
        PROP_TEXTBOX_MAXLENGTH | PROP_TEXTBOX_SELECTIONSTART | PROP_TEXTBOX_SELECTIONLENGTH => {
            Some(Value::I32(0))
        }
        PROP_TEXTBOX_ACCEPTSRETURN | PROP_TEXTBOX_ISREADONLY => Some(Value::Bool(false)),
        PROP_TEXTBOX_CANPASTECLIPBOARDCONTENT => {
            Some(Value::Bool(TextBox::can_paste_clipboard_content(object)))
        }
        PROP_TEXTBOX_CANUNDO => Some(Value::Bool(TextBox::can_undo(object))),
        PROP_TEXTBOX_CANREDO => Some(Value::Bool(TextBox::can_redo(object))),
        // `TextBox::GetDefaultValue2`: a `TextCommandBarFlyout` for both text flyouts (08-06).
        PROP_UIELEMENT_CONTEXTFLYOUT | uno_meta::tables::PROP_TEXTBOX_SELECTIONFLYOUT => Some(
            super::text_command_bar_flyout::default_flyout(object, property.0),
        ),
        _ => CONTROL_VTABLE.default_value.and_then(|base| base(object, property)),
    }
}

/// `BeforeTextChanging` runs before the store mutates (an app `Text` write); cancelling refuses
/// the write with a typed error (T-08-05: never a panic).
fn text_box_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if property.0 == PROP_TEXTBOX_TEXT_ID && !data(object, |data| data.syncing) {
        let new_text = match value {
            Value::Str(text) => text.to_string(),
            Value::Null => String::new(),
            _ => return Ok(()),
        };
        if !raise_before_text_changing(object, &new_text) {
            if TextBox::text(object) != new_text {
                // WinUI writes the new text and then the old one, and each clears the history
                // (TextBox.cpp:119-168, 380-397).
                TextBox::clear_undo_redo_history(object);
            }
            return Err(PropertyError::InvalidValue);
        }
    }
    Ok(())
}

/// Coerces `Text`: line endings normalized for `AcceptsReturn` and truncated to `MaxLength`
/// (`TextBoxCore.CoerceText`).
fn text_box_coerce_value(object: &DependencyObject, property: PropertyIndex, value: Value) -> Value {
    if property.0 != PROP_TEXTBOX_TEXT_ID {
        return value;
    }
    let Value::Str(raw) = value else {
        return Value::Str(String::new().into());
    };
    let mut normalized = super::normalize_line_endings(&raw, accepts_return(object));
    let max = max_length(object);
    if max > 0 {
        let units: Vec<u16> = normalized.encode_utf16().collect();
        let max = max as usize;
        if units.len() > max {
            let mut take = max;
            if take > 0 && (0xD800..=0xDBFF).contains(&units[take - 1]) {
                take -= 1;
            }
            normalized = String::from_utf16_lossy(&units[..take]);
        }
    }
    Value::Str(normalized.into())
}

fn text_box_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(text_box) = Weak::from_ref(object).upgrade() else {
        return;
    };
    let property = change.property.0;
    if property == PROP_CONTROL_FOREGROUND {
        if let Some(caret) = data(&text_box, |data| data.caret.as_ref().and_then(Weak::upgrade)) {
            super::refresh_caret_brush(&text_box, &caret);
        }
        return;
    }
    if data(&text_box, |data| data.syncing) {
        return;
    }
    match property {
        PROP_TEXTBOX_TEXT => {
            let new_text = match &change.new_value {
                Value::Str(text) => text.to_string(),
                _ => String::new(),
            };
            let old_text = match &change.old_value {
                Value::Str(text) => text.to_string(),
                _ => String::new(),
            };
            let accepts = accepts_return(&text_box);
            let max = max_length(&text_box);
            let composition = with_data(&text_box, |data| {
                let composition = data.model.composition_range();
                data.pointer_focus_range = None;
                data.model.set_text(&new_text, accepts, max);
                data.history = History::default();
                data.pending_high = None;
                composition
            })
            .flatten();
            raise_text_events(&text_box, true, false, composition);
            text_box_automation_peer::raise_value_changed(&text_box, &change.old_value, &change.new_value);
            let _ = old_text;
            sync_selection_dps(&text_box);
            sync_ui(&text_box);
            update_visual_state(&text_box);
            notify_caret_changed(&text_box);
        }
        PROP_TEXTBOX_SELECTIONSTART => {
            let start = i32_property(&text_box, PROP_TEXTBOX_SELECTIONSTART);
            with_data(&text_box, |data| data.model.set_selection_start(start));
            after_selection_change(&text_box);
        }
        PROP_TEXTBOX_SELECTIONLENGTH => {
            let length = i32_property(&text_box, PROP_TEXTBOX_SELECTIONLENGTH);
            with_data(&text_box, |data| data.model.set_selection_length(length));
            after_selection_change(&text_box);
        }
        PROP_TEXTBOX_SELECTEDTEXT => {
            let new_text = match &change.new_value {
                Value::Str(text) => text.to_string(),
                _ => String::new(),
            };
            let accepts = accepts_return(&text_box);
            let max = max_length(&text_box);
            let inserted_units = new_text.encode_utf16().count() as u32;
            apply_model_op(&text_box, EditKind::Step, |model, _, _, _| {
                let changed = model.insert_str(&new_text, accepts, max);
                model.set_selection(model.selection_start(), inserted_units);
                changed || inserted_units > 0
            });
        }
        PROP_TEXTBOX_HEADER | PROP_TEXTBOX_HEADERTEMPLATE => {
            update_header_presenter_visibility(&text_box);
            sync_ui(&text_box);
            update_visual_state(&text_box);
        }
        PROP_TEXTBOX_TEXTWRAPPING => {
            on_text_wrapping_changed(&text_box);
            sync_ui(&text_box);
            update_visual_state(&text_box);
        }
        PROP_TEXTBOX_ISREADONLY
        | PROP_TEXTBOX_ACCEPTSRETURN
        | PROP_TEXTBOX_TEXTALIGNMENT
        | PROP_TEXTBOX_PLACEHOLDERTEXT
        | PROP_TEXTBOX_SELECTIONHIGHLIGHTCOLOR
        | PROP_UIELEMENT_VISIBILITY => {
            if property == PROP_UIELEMENT_VISIBILITY
                && !matches!(change.new_value, Value::Enum(VISIBLE))
            {
                super::end_drag::<TextBox>(&text_box, None);
                with_data(&text_box, |data| data.is_pointer_over = false);
            }
            sync_ui(&text_box);
            update_visual_state(&text_box);
        }
        PROP_CONTROL_ISENABLED => {
            if !is_enabled(&text_box) {
                super::end_drag::<TextBox>(&text_box, None);
                with_data(&text_box, |data| data.is_pointer_over = false);
            }
            sync_ui(&text_box);
            update_visual_state(&text_box);
        }
        _ => {}
    }
}

fn text_box_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let parts = with_data(object, |data| {
        if let Some(timer) = data.caret_timer.take() {
            let _ = timer.stop();
        }
        data.editor = None;
        data.content_element = None;
        data.caret = None;
        data.placeholder = None;
        data.delete_button = None;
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
    let _ = TEXT_BOXES.try_with(|boxes| {
        boxes.borrow_mut().remove(&address(object));
    });
    control_drain_class_data(object, out);
}

fn create_text_box(type_index: TypeIndex) -> Strong<DependencyObject> {
    let text_box = create_control_with(type_index, &TEXT_BOX_VTABLE);
    text_box.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(TextBoxData::default()));
    });
    TEXT_BOXES.with(|boxes| {
        boxes
            .borrow_mut()
            .insert(address(&text_box), Strong::downgrade(&text_box));
    });
    for (event, handler) in [
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_CHARACTERRECEIVED, on_character_received as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        // A finger that is taken away gives no Exited (Uno TextBox.cs:639 `OnPointerCaptureLost`).
        (EVENT_UIELEMENT_POINTERCANCELED, on_pointer_exited as RoutedEventHandlerFn),
        (
            EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS,
            on_process_keyboard_accelerators as RoutedEventHandlerFn,
        ),
        (EVENT_FRAMEWORKELEMENT_SIZECHANGED, on_size_changed as RoutedEventHandlerFn),
    ] {
        add_handler_record(&text_box, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    super::install_pointer_input::<TextBox>(&text_box);
    register_client(
        &text_box,
        TextInputClient {
            ctx: ctx_of(&text_box),
            release: None,
            composition_started: on_composition_started,
            composition_updated: on_composition_updated,
            composition_committed: on_composition_committed,
            composition_cancelled: on_composition_cancelled,
            caret_rect: on_caret_rect,
            input_scope: on_input_scope,
        },
    );
    text_box
}

// ---------------------------------------------------------------------------------------------
// Events

fn raise_before_text_changing(text_box: &DependencyObject, new_text: &str) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextBoxBeforeTextChangingEventArgs {
        new_text: new_text.to_owned(),
        cancel: false,
    });
    raise_direct_event(
        text_box,
        EventIndex(EVENT_TEXTBOX_BEFORETEXTCHANGING),
        &mut args,
    );
    !args
        .payload::<TextBoxBeforeTextChangingEventArgs>()
        .is_some_and(TextBoxBeforeTextChangingEventArgs::cancel)
}

/// Raises `TextChanging` and `TextChanged`. `composition` is the range of the composition that this
/// change ended: `TextCompositionEnded` comes between the two (Uno
/// `CancelCompositionOnExternalChange`, TextBoxCore.IME.cs:381-413, called at
/// TextBoxCore.Input.cs:1588).
fn raise_text_events(
    text_box: &Strong<DependencyObject>,
    is_content_changing: bool,
    is_user_modifying_text: bool,
    composition: Option<(u32, u32)>,
) {
    if composition.is_some() {
        abandon_composition(text_box);
    }
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextBoxTextChangingEventArgs {
        is_content_changing,
    });
    raise_direct_event(text_box, EventIndex(EVENT_TEXTBOX_TEXTCHANGING), &mut args);

    if let Some((start, _)) = composition {
        raise_composition_ended(text_box, start, 0);
    }

    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(text_box.clone()));
    args.set_payload(TextChangedEventArgs {
        is_user_modifying_text,
    });
    crate::event_manager::raise_routed_event(text_box, EventIndex(EVENT_TEXTBOX_TEXTCHANGED), &mut args);
}

fn raise_composition_ended(text_box: &DependencyObject, start: u32, length: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextCompositionEndedEventArgs {
        start_index: start as i32,
        length: length as i32,
    });
    raise_direct_event(text_box, EventIndex(EVENT_TEXTBOX_TEXTCOMPOSITIONENDED), &mut args);
}

fn raise_selection_changing(text_box: &DependencyObject, start: u32, length: u32) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextBoxSelectionChangingEventArgs {
        selection_start: start as i32,
        selection_length: length as i32,
        cancel: false,
    });
    raise_direct_event(
        text_box,
        EventIndex(EVENT_TEXTBOX_SELECTIONCHANGING),
        &mut args,
    );
    !args
        .payload::<TextBoxSelectionChangingEventArgs>()
        .is_some_and(TextBoxSelectionChangingEventArgs::cancel)
}

fn raise_selection_changed(text_box: &Strong<DependencyObject>) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(text_box.clone()));
    crate::event_manager::raise_routed_event(
        text_box,
        EventIndex(EVENT_TEXTBOX_SELECTIONCHANGED),
        &mut args,
    );
}

fn raise_paste(text_box: &DependencyObject) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextControlPasteEventArgs::default());
    raise_direct_event(text_box, EventIndex(EVENT_TEXTBOX_PASTE), &mut args);
    args.payload::<TextControlPasteEventArgs>()
        .is_some_and(TextControlPasteEventArgs::handled)
}

fn raise_copying(text_box: &DependencyObject) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextControlCopyingToClipboardEventArgs::default());
    raise_direct_event(text_box, EventIndex(EVENT_TEXTBOX_COPYINGTOCLIPBOARD), &mut args);
    args.payload::<TextControlCopyingToClipboardEventArgs>()
        .is_some_and(TextControlCopyingToClipboardEventArgs::handled)
}

fn raise_cutting(text_box: &DependencyObject) -> bool {
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextControlCuttingToClipboardEventArgs::default());
    raise_direct_event(text_box, EventIndex(EVENT_TEXTBOX_CUTTINGTOCLIPBOARD), &mut args);
    args.payload::<TextControlCuttingToClipboardEventArgs>()
        .is_some_and(TextControlCuttingToClipboardEventArgs::handled)
}

// ---------------------------------------------------------------------------------------------
// Model mutation

/// Runs `op` on a scratch copy of the model; on a change of the text raises `BeforeTextChanging`
/// (cancel aborts), commits the model, syncs the `Text` property and raises the text/selection
/// events. Returns whether the text or the selection changed. `op` returns whether the text did;
/// an edit that puts the same text over the selection only moves the caret. `kind` says what
/// becomes of the history.
fn apply_model_op(
    text_box: &Strong<DependencyObject>,
    kind: EditKind,
    op: impl FnOnce(&mut TextEditModel, &mut Option<u16>, bool, i32) -> bool,
) -> bool {
    let accepts = accepts_return(text_box);
    let max = max_length(text_box);
    let (old_start, old_len) = selection(text_box);
    let old_text = data(text_box, |data| data.model.text().to_owned());
    let Some((mut scratch, mut pending)) =
        with_data(text_box, |data| {
            data.history.typing &= kind == EditKind::Typing;
            (data.model.clone(), data.pending_high)
        })
    else {
        return false;
    };
    let old_pending = pending;
    if !op(&mut scratch, &mut pending, accepts, max)
        && (scratch.selection_start(), scratch.selection_length()) == (old_start, old_len)
    {
        // A high surrogate may be buffered even though the text did not change.
        with_data(text_box, |data| data.pending_high = pending);
        return false;
    }
    let new_text = scratch.text().to_owned();
    let text_changed = new_text != old_text;
    if text_changed && !raise_before_text_changing(text_box, &new_text) {
        with_data(text_box, |data| {
            data.pending_high = old_pending;
            // "we need to clear the undo stack" (TextBox.cpp:380-397).
            data.history = History::default();
        });
        return false;
    }
    let new_start = scratch.selection_start();
    let new_len = scratch.selection_length();
    let composition = with_data(text_box, |data| {
        // Read here and not from the copy: a BeforeTextChanging handler may have ended it.
        let composition = data.model.composition_range().filter(|_| text_changed);
        if text_changed {
            scratch.composition_cancelled();
        }
        data.pointer_focus_range = None;
        let old = std::mem::replace(&mut data.model, scratch);
        data.history.record(kind, old, &data.model);
        data.pending_high = pending;
        composition
    })
    .flatten();
    if text_changed {
        with_data(text_box, |data| data.syncing = true);
        let _ = text_box.set_value_internal(
            PropertyIndex(PROP_TEXTBOX_TEXT),
            Value::Str(new_text.as_str().into()),
        );
        with_data(text_box, |data| data.syncing = false);
        raise_text_events(text_box, true, true, composition);
        text_box_automation_peer::raise_value_changed(
            text_box,
            &Value::Str(old_text.as_str().into()),
            &Value::Str(new_text.as_str().into()),
        );
    }
    if (new_start != old_start || new_len != old_len)
        && raise_selection_changing_for_text_change(text_box, old_start, old_len, new_start, new_len)
    {
        raise_selection_changed(text_box);
    }
    sync_selection_dps(text_box);
    sync_ui(text_box);
    notify_caret_changed(text_box);
    true
}

/// Whether a press of the pointer holds the box (`HasPointerCapture`).
fn is_pointer_captured(text_box: &DependencyObject) -> bool {
    data(text_box, |data| data.drag.is_some_and(|drag| drag.anchor.is_some()))
}

/// `Undo` and `Redo`: brings back the text and the selection of the last step.
fn undo_or_redo(text_box: &Strong<DependencyObject>, kind: EditKind) {
    if is_read_only(text_box) || is_pointer_captured(text_box) {
        return;
    }
    let last_step = || {
        data(text_box, |data| {
            let (steps, undo) = match kind {
                EditKind::Undo => (&data.history.undo, true),
                _ => (&data.history.redo, false),
            };
            steps.last().map(|step| (step.text.clone(), if undo { step.before } else { step.after }))
        })
    };
    let Some((text, _)) = last_step() else {
        return;
    };
    let (accepts, max) = (accepts_return(text_box), max_length(text_box));
    if data(text_box, |data| !data.model.clone().set_text(&text, accepts, max)) {
        // The edit itself reports an ended composition only together with a change of the text.
        abandon_composition(text_box);
        end_composition(text_box);
    }
    // Read again: a handler may have cleared the history.
    let Some((text, (start, length))) = last_step() else {
        return;
    };
    apply_model_op(text_box, kind, |model, pending, accepts, max| {
        *pending = None;
        model.set_text(&text, accepts, max);
        model.set_selection(start, length);
        true
    });
}

/// Raises `SelectionChanging` for a text edit's selection move (not cancellable after the text
/// already changed); returns whether the selection changed.
fn raise_selection_changing_for_text_change(
    text_box: &DependencyObject,
    old_start: u32,
    old_len: u32,
    new_start: u32,
    new_len: u32,
) -> bool {
    if old_start == new_start && old_len == new_len {
        return false;
    }
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextBoxSelectionChangingEventArgs {
        selection_start: new_start as i32,
        selection_length: new_len as i32,
        cancel: false,
    });
    raise_direct_event(
        text_box,
        EventIndex(EVENT_TEXTBOX_SELECTIONCHANGING),
        &mut args,
    );
    true
}

fn end_typing(text_box: &DependencyObject) {
    with_data(text_box, |data| data.history.typing = false);
}

fn after_selection_change(text_box: &Strong<DependencyObject>) {
    end_typing(text_box);
    sync_selection_dps(text_box);
    raise_selection_changed(text_box);
    sync_ui(text_box);
    notify_caret_changed(text_box);
}

/// Sets the selection through `SelectionChanging` (cancel refuses the move); returns whether it
/// changed.
fn set_selection_with_events(text_box: &Strong<DependencyObject>, start: u32, length: u32) -> bool {
    let (old_start, old_len) = selection(text_box);
    let Some((new_start, new_len)) = with_data(text_box, |data| {
        let mut scratch = data.model.clone();
        scratch.set_selection(start, length);
        (scratch.selection_start(), scratch.selection_length())
    }) else {
        return false;
    };
    if new_start == old_start && new_len == old_len {
        return false;
    }
    if !raise_selection_changing(text_box, new_start, new_len) {
        return false;
    }
    with_data(text_box, |data| data.model.set_selection(new_start, new_len));
    after_selection_change(text_box);
    true
}

fn sync_selection_dps(text_box: &DependencyObject) {
    let (start, length, selected) = data(text_box, |data| {
        (
            data.model.selection_start() as i32,
            data.model.selection_length() as i32,
            data.model.selected_text(),
        )
    });
    with_data(text_box, |data| data.syncing = true);
    let _ = text_box.set_value_internal(PropertyIndex(PROP_TEXTBOX_SELECTIONSTART), Value::I32(start));
    let _ = text_box.set_value_internal(PropertyIndex(PROP_TEXTBOX_SELECTIONLENGTH), Value::I32(length));
    let _ = text_box.set_value_internal(
        PropertyIndex(PROP_TEXTBOX_SELECTEDTEXT),
        Value::Str(selected.into()),
    );
    with_data(text_box, |data| data.syncing = false);
}

// ---------------------------------------------------------------------------------------------
// Rendering (display TextBlock, selection highlight, caret)

fn display_text(text: &str, composition: &str, start: u32, length: u32) -> String {
    if composition.is_empty() {
        return text.to_owned();
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let start = (start as usize).min(units.len());
    let end = (start + length as usize).min(units.len());
    let mut out = Vec::with_capacity(units.len() + composition.len());
    out.extend_from_slice(&units[..start]);
    out.extend(composition.encode_utf16());
    out.extend_from_slice(&units[end..]);
    String::from_utf16_lossy(&out)
}

struct UiSnapshot {
    text: String,
    composition: String,
    /// The start and length of the text that the composition replaces on screen.
    composition_range: (u32, u32),
    start: u32,
    length: u32,
    editor: Option<Strong<DependencyObject>>,
    caret: Option<Strong<DependencyObject>>,
    placeholder: Option<Strong<DependencyObject>>,
    highlighter: Option<Strong<DependencyObject>>,
    caret_visible: bool,
}

fn snapshot(text_box: &DependencyObject) -> Option<UiSnapshot> {
    with_data(text_box, |data| UiSnapshot {
        text: data.model.text().to_owned(),
        composition: data.model.composition().to_owned(),
        composition_range: data.model.composition_range().unwrap_or_default(),
        start: data.model.selection_start(),
        length: data.model.selection_length(),
        editor: data.editor.as_ref().and_then(Weak::upgrade),
        caret: data.caret.as_ref().and_then(Weak::upgrade),
        placeholder: data.placeholder.as_ref().and_then(Weak::upgrade),
        highlighter: data.highlighter.as_ref().and_then(Weak::upgrade),
        caret_visible: data.caret_visible,
    })
}

fn selection_brush(text_box: &DependencyObject) -> Strong<DependencyObject> {
    if let Value::Object(brush) = text_box.get_value(PropertyIndex(PROP_TEXTBOX_SELECTIONHIGHLIGHTCOLOR))
        && uno_props::SolidColorBrush::color(&brush).is_some()
    {
        return brush;
    }
    SolidColorBrush::from_string(DEFAULT_SELECTION_HIGHLIGHT)
        .unwrap_or_else(|_| SolidColorBrush::from_string("#FF000000").expect("default brush"))
}

fn sync_ui(text_box: &Strong<DependencyObject>) {
    let Some(snap) = snapshot(text_box) else {
        return;
    };
    let focused = UIElement::focus_state(text_box) != FOCUS_UNFOCUSED;
    let enabled = is_enabled(text_box);
    let alignment = match text_box.get_value(PropertyIndex(PROP_TEXTBOX_TEXTALIGNMENT)) {
        Value::Enum(value) => value,
        _ => 0,
    };
    // `TextBoxView.SetWrapping` (uno@2644c82a6f TextBoxView.cs:100-106): the display block takes
    // the TextBox's `TextWrapping` as is (`NoWrap` = 1).
    let wrapping = match text_box.get_value(PropertyIndex(PROP_TEXTBOX_TEXTWRAPPING)) {
        Value::Enum(value) => value,
        _ => TEXT_WRAPPING_NO_WRAP,
    };
    let empty = snap.text.is_empty();

    if let Some(editor) = &snap.editor {
        let (start, length) = snap.composition_range;
        let display = display_text(&snap.text, &snap.composition, start, length);
        let changed = data(text_box, |data| data.last_editor_text != display);
        if changed {
            with_data(text_box, |data| data.last_editor_text = display.clone());
            let _ = TextBlock::set_text(editor, Value::Str(display.into()));
        }
        let _ = editor.set_value(
            PropertyIndex(PROP_TEXTBLOCK_TEXTALIGNMENT),
            Value::Enum(alignment),
        );
        let _ = editor.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXTWRAPPING), Value::Enum(wrapping));
        if let Some(highlighter) = &snap.highlighter {
            let _ = TextHighlighter::set_background(highlighter, Some(&selection_brush(text_box)));
            TextHighlighter::clear_ranges(highlighter);
            if snap.length > 0 && snap.composition.is_empty() {
                let _ = TextHighlighter::add_range(
                    highlighter,
                    snap.start as i32,
                    snap.length as i32,
                );
            }
        }
    }

    if let Some(placeholder) = &snap.placeholder {
        let _ = placeholder.set_value(
            PropertyIndex(PROP_UIELEMENT_VISIBILITY),
            Value::Enum(if empty { VISIBLE } else { COLLAPSED }),
        );
    }

    if let Some(caret) = &snap.caret {
        let show = focused && enabled && snap.caret_visible;
        if show {
            super::refresh_caret_brush(text_box, caret);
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

fn update_visual_state(text_box: &Strong<DependencyObject>) {
    let state = if !is_enabled(text_box) {
        "Disabled"
    } else if UIElement::focus_state(text_box) != FOCUS_UNFOCUSED {
        "Focused"
    } else if data(text_box, |data| data.is_pointer_over) {
        "PointerOver"
    } else {
        "Normal"
    };
    if crate::button::template_has_state(text_box, state) {
        VisualStateManager::go_to_state(text_box, state, false);
    }
    let button_state = if can_show_button(text_box) { "ButtonVisible" } else { "ButtonCollapsed" };
    if crate::button::template_has_state(text_box, button_state) {
        VisualStateManager::go_to_state(text_box, button_state, false);
    }
}

/// `TextBoxCore.UpdateButtonStatesCore` (uno@2644c82a6f TextBoxCore.cs:207, 528-546): the
/// delete button shows only for a focused, non-empty, editable, single-line, non-wrapping
/// TextBox wider than 5em (`CanShowButton && IsButtonEnabled && ActualWidth > FontSize * 5`).
/// `ButtonStates` alone drives the button's Visibility (the template collapses it).
fn can_show_button(text_box: &DependencyObject) -> bool {
    let font_size = match text_box.get_value(PropertyIndex(PROP_CONTROL_FONTSIZE)) {
        Value::F64(size) => size,
        _ => 14.0,
    };
    !data(text_box, |data| data.model.text().is_empty())
        && UIElement::focus_state(text_box) != FOCUS_UNFOCUSED
        && !is_read_only(text_box)
        && !accepts_return(text_box)
        && matches!(
            text_box.get_value(PropertyIndex(PROP_TEXTBOX_TEXTWRAPPING)),
            Value::Enum(TEXT_WRAPPING_NO_WRAP)
        )
        && is_enabled(text_box)
        && f64::from(UIElement::render_size(text_box).width) > font_size * 5.0
}

/// `TextBoxCore.OnSizeChanged` (TextBoxCore.cs:651-654): the delete button's width rule is
/// re-evaluated.
extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(text_box) = Weak::from_ref(sender).upgrade() {
        update_visual_state(&text_box);
    }
}

fn text_box_on_apply_template(text_box: &Strong<DependencyObject>) {
    super::end_drag::<TextBox>(text_box, None);
    // Detach handlers from a previous template.
    let previous = with_data(text_box, |data| {
        data.editor = None;
        data.content_element = None;
        data.caret = None;
        data.placeholder = None;
        data.delete_button = None;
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

    // The display TextBlock, selection highlighter and caret, hosted by `ContentElement`.
    if let Some(content_element) = Control::get_template_child(text_box, "ContentElement") {
        let editor = TextBlock::create();
        let highlighter = TextHighlighter::create();
        let collection = TextBlock::text_highlighters(&editor);
        let _ = TextHighlighterCollection::append(&collection, &highlighter);
        let _ = TextHighlighter::set_background(&highlighter, Some(&selection_brush(text_box)));

        let caret = Border::create();
        super::refresh_caret_brush(text_box, &caret);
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
        with_data(text_box, |data| {
            data.editor = Some(Strong::downgrade(&editor));
            data.content_element = Some(Strong::downgrade(&content_element));
            data.caret = Some(Strong::downgrade(&caret));
            data.highlighter = Some(Strong::downgrade(&highlighter));
        });
    }

    if let Some(placeholder) = Control::get_template_child(text_box, "PlaceholderTextContentPresenter") {
        with_data(text_box, |data| data.placeholder = Some(Strong::downgrade(&placeholder)));
    }
    if let Some(delete_button) = Control::get_template_child(text_box, "DeleteButton") {
        let token = add_handler_record(
            &delete_button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            on_delete_clicked,
            std::ptr::null_mut(),
            None,
            false,
        );
        with_data(text_box, |data| {
            data.delete_button = Some(Strong::downgrade(&delete_button));
            data.part_handlers.push((Strong::downgrade(&delete_button), token));
        });
    }
    update_header_presenter_visibility(text_box);
    on_text_wrapping_changed(text_box);
    sync_selection_dps(text_box);
    sync_ui(text_box);
    update_visual_state(text_box);
}

/// `TextBoxCore.OnTextWrappingChangedPartial` (uno@2644c82a6f TextBoxCore.Input.cs:488-497):
/// the template binds `ContentElement.HorizontalScrollBarVisibility` to `Hidden`, which lets the
/// ScrollViewer measure the text view at infinite width. A wrapping TextBox switches it to
/// `Disabled`, so the text view is measured at the box width and wraps; `NoWrap` restores
/// `Hidden`. Like Uno, this is a local write that replaces the template's binding.
fn on_text_wrapping_changed(text_box: &Strong<DependencyObject>) {
    let Some(content_element) =
        with_data(text_box, |data| data.content_element.as_ref().and_then(Weak::upgrade)).flatten()
    else {
        return;
    };
    if !is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), content_element.type_index()) {
        return;
    }
    let no_wrap = !matches!(
        text_box.get_value(PropertyIndex(PROP_TEXTBOX_TEXTWRAPPING)),
        Value::Enum(value) if value != TEXT_WRAPPING_NO_WRAP
    );
    let visibility = if no_wrap { SCROLL_BAR_VISIBILITY_HIDDEN } else { SCROLL_BAR_VISIBILITY_DISABLED };
    let _ = content_element.set_value(
        PropertyIndex(PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY),
        Value::Enum(visibility),
    );
}

/// `TextBox::ShouldHeaderBeVisible` (TextBox_Partial.cpp:1127-1176): a `HeaderTemplate`, or a
/// `Header` that is not an empty string.
fn should_header_be_visible(text_box: &DependencyObject) -> bool {
    if text_box.get_value(PropertyIndex(PROP_TEXTBOX_HEADERTEMPLATE)) != Value::Null {
        return true;
    }
    match text_box.get_value(PropertyIndex(PROP_TEXTBOX_HEADER)) {
        Value::Null => false,
        Value::Str(text) => !text.is_empty(),
        _ => true,
    }
}

/// `TextBox::UpdateHeaderPresenterVisibility` (TextBox_Partial.cpp:1185-1201): the deferred
/// `HeaderContentPresenter` is realized and shown only when the header should be visible.
/// `RequiredHeaderPresenter` is not in the pinned Fluent template and `IsValueRequired` is not
/// ported, so only the header part is updated.
fn update_header_presenter_visibility(text_box: &Strong<DependencyObject>) {
    if Control::template_root(text_box).is_none() {
        return;
    }
    let visible = should_header_be_visible(text_box);
    Control::conditionally_get_template_part_and_update_visibility(text_box, "HeaderContentPresenter", visible);
}

// ---------------------------------------------------------------------------------------------
// Focus, pointer and caret blink

extern "C" fn on_delete_clicked(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(button) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(parent) = button.parent() else {
        return;
    };
    // Walk up to the owning TextBox (the button's parent is the template root, whose parent is
    // the control).
    let mut current = Some(parent);
    while let Some(element) = current {
        if element.type_index() == TypeIndex(TYPE_TEXTBOX) {
            if let Some(text_box) = Weak::from_ref(&*element).upgrade() {
                let accepts = accepts_return(&text_box);
                let max = max_length(&text_box);
                apply_model_op(&text_box, EditKind::Clear, |model, _, _, _| {
                    let mut changed = false;
                    if model.selection_length() > 0 {
                        changed |= model.delete_previous_code_point();
                    }
                    changed |= model.set_text("", accepts, max);
                    changed
                });
            }
            return;
        }
        current = element.parent();
    }
}

fn start_caret_blink(text_box: &DependencyObject) {
    let ctx = address(text_box) as *mut c_void;
    with_data(text_box, |data| {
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

fn stop_caret_blink(text_box: &DependencyObject) {
    with_data(text_box, |data| {
        data.caret_visible = false;
        if let Some(timer) = &data.caret_timer {
            let _ = timer.stop();
        }
    });
}

extern "C" fn on_caret_blink_tick(ctx: *mut c_void) {
    let Some(text_box) = upgrade_ctx(ctx) else {
        return;
    };
    if UIElement::focus_state(&text_box) == FOCUS_UNFOCUSED {
        return;
    }
    with_data(&text_box, |data| data.caret_visible = !data.caret_visible);
    sync_ui(&text_box);
}

extern "C" fn on_got_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(text_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    start_caret_blink(&text_box);
    update_visual_state(&text_box);
    sync_ui(&text_box);
    notify_caret_changed(&text_box);
}

extern "C" fn finish_pointer_focus(ctx: *mut c_void) {
    let Some(owner) = upgrade_ctx(ctx) else { return };
    if let Some((start, length)) = with_data(&owner, |data| data.pointer_focus_range.take()).flatten()
        && UIElement::focus_state(&owner) == FocusState::Pointer
        && is_enabled(&owner)
        && selection(&owner) != (start, length)
    {
        set_selection_with_events(&owner, start, length);
    }
}

extern "C" fn on_lost_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(text_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    end_typing(&text_box);
    stop_caret_blink(&text_box);
    update_visual_state(&text_box);
    sync_ui(&text_box);
}

extern "C" fn on_pointer_entered(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(text_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    with_data(&text_box, |data| data.is_pointer_over = true);
    update_visual_state(&text_box);
}

extern "C" fn on_pointer_exited(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(text_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    with_data(&text_box, |data| data.is_pointer_over = false);
    update_visual_state(&text_box);
}

impl super::PointerEditor for TextBox {
    fn display(owner: &DependencyObject) -> Option<Strong<DependencyObject>> {
        data(owner, |d| d.editor.as_ref().and_then(Weak::upgrade))
    }

    fn input<R: Default>(
        owner: &DependencyObject,
        f: impl FnOnce(&TextEditModel, &mut Option<super::PointerDrag>) -> R,
    ) -> R {
        with_data(owner, |d| f(&d.model, &mut d.drag)).unwrap_or_default()
    }

    fn pointer_focused(owner: &Strong<DependencyObject>) {
        // Focus queues GotFocus. Queue behind it in the same turn so a bubbling
        // select-all cannot override an accepted press or its subsequent drag.
        if uno_dispatch::run_async(
            uno_dispatch::CoreDispatcherPriority::Normal,
            finish_pointer_focus,
            ctx_of(owner),
        ) {
            let range = selection(owner);
            with_data(owner, |data| data.pointer_focus_range = Some(range));
        }
    }

    fn select_range(owner: &Strong<DependencyObject>, start: u32, length: u32) -> bool {
        // A press ends the run of typing, also where the caret already is.
        end_typing(owner);
        if selection(owner) == (start, length) {
            return true;
        }
        if !set_selection_with_events(owner, start, length) || selection(owner) != (start, length) {
            return false;
        }
        with_data(owner, |data| {
            if data.pointer_focus_range.is_some() {
                data.pointer_focus_range = Some((start, length));
            }
        });
        if super::can_select(owner) {
            start_caret_blink(owner);
            sync_ui(owner);
        }
        true
    }
}

// ---------------------------------------------------------------------------------------------
// Keyboard and character input

fn has_matching_accelerator(text_box: &Strong<DependencyObject>, key: u32, modifiers: u32) -> bool {
    let collection = UIElement::keyboard_accelerators(text_box);
    let masked = modifiers & (MODIFIER_CONTROL | MODIFIER_MENU | MODIFIER_SHIFT);
    KeyboardAcceleratorCollection::items(&collection).iter().any(|accelerator| {
        KeyboardAccelerator::key(accelerator) == key
            && KeyboardAccelerator::modifiers(accelerator) & (MODIFIER_CONTROL | MODIFIER_MENU | MODIFIER_SHIFT) == masked
    })
}

/// `KeyboardAcceleratorUtility.TextInputHasPriorityForKey`: a key the text box consumes must not
/// also fire a keyboard accelerator.
fn text_input_has_priority(key: u32, modifiers: u32) -> bool {
    let ctrl = modifiers & MODIFIER_CONTROL != 0;
    let alt = modifiers & MODIFIER_MENU != 0;
    if alt {
        return false;
    }
    let navigation = matches!(
        key,
        VK_BACK | VK_TAB | VK_RETURN | VK_END | VK_HOME | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN | VK_DELETE
    );
    if navigation {
        return true;
    }
    if ctrl {
        return false;
    }
    // Typing keys: A-Z, 0-9, space and the OEM punctuation range.
    (0x41..=0x5A).contains(&key) || (0x30..=0x39).contains(&key) || key == 0x20 || (0xBA..=0xDF).contains(&key)
}

extern "C" fn on_process_keyboard_accelerators(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(payload) = args.payload::<ProcessKeyboardAcceleratorEventArgs>().copied() else {
        return;
    };
    if text_input_has_priority(payload.key(), payload.modifiers())
        && let Some(payload) = args.payload_mut::<ProcessKeyboardAcceleratorEventArgs>()
    {
        payload.set_handled_should_not_impede_text_input(true);
    }
    let _ = sender;
}

fn move_vertical(text_box: &Strong<DependencyObject>, up: bool, shift: bool) -> bool {
    let Some(snap) = snapshot(text_box) else {
        return false;
    };
    let (start, length) = (snap.start, snap.length);
    let end = start + length;
    let text_len = data(text_box, |data| data.model.len_utf16());
    // No layout (or an empty layout): treat the whole text as one line.
    let single_line_fallback = || {
        if up {
            if shift {
                return set_selection_with_events(text_box, 0, start);
            }
            return false;
        }
        if end < text_len {
            if shift {
                return set_selection_with_events(text_box, start, text_len - start);
            }
            return set_selection_with_events(text_box, text_len, 0);
        }
        false
    };
    let Some(editor) = snap.editor.as_ref() else {
        return single_line_fallback();
    };
    let lines = text_block::text_block_layout_lines(editor);
    if lines.is_empty() {
        return single_line_fallback();
    }
    let line_of = |offset: u32| -> usize {
        lines
            .iter()
            .enumerate()
            .rev()
            .find(|(_, (line_start, _))| *line_start <= offset)
            .map_or(0, |(index, _)| index)
    };
    let start_line = line_of(start);
    let end_line = line_of(end);
    let last = end_line + 1 >= lines.len();
    if up {
        if shift && end_line == 0 {
            return set_selection_with_events(text_box, 0, start);
        }
        if !shift && start_line == 0 {
            return false;
        }
    } else {
        if shift && last {
            return set_selection_with_events(text_box, start, text_len - start);
        }
        if !shift && last {
            if start == text_len {
                return false;
            }
            return set_selection_with_events(text_box, text_len, 0);
        }
    }
    let (anchor, edge_line) = if up {
        if shift || length > 0 { (start, end_line) } else { (start, start_line) }
    } else if shift || length > 0 {
        (start, end_line)
    } else {
        (start, start_line)
    };
    let target_line = if up {
        if edge_line > 0 { edge_line - 1 } else { edge_line }
    } else {
        if edge_line + 1 < lines.len() { edge_line + 1 } else { edge_line }
    };
    let (caret_x, _, _) = text_block::text_block_caret_position(editor, end)
        .or_else(|| text_block::text_block_caret_position(editor, start))
        .unwrap_or((0.0, 0.0, 16.0));
    let (_, line_y, line_height) = text_block::text_block_caret_position(
        editor,
        lines[target_line].0,
    )
    .unwrap_or((0.0, 0.0, 16.0));
    let target = text_block::text_block_index_at(editor, caret_x, line_y + line_height * 0.5)
        .unwrap_or(lines[target_line].0);
    let target = if target > 0
        && target == lines[target_line].1
        && matches!(text_units_char(text_box, target - 1), Some('\r' | ' '))
    {
        target - 1
    } else {
        target
    };
    if shift {
        if target >= anchor {
            set_selection_with_events(text_box, anchor, target - anchor)
        } else {
            set_selection_with_events(text_box, target, anchor - target)
        }
    } else {
        set_selection_with_events(text_box, target, 0)
    }
}

fn text_units_char(text_box: &DependencyObject, offset: u32) -> Option<char> {
    let text = data(text_box, |data| data.model.text().to_owned());
    text.encode_utf16().nth(offset as usize).and_then(|unit| char::from_u32(u32::from(unit)))
}

extern "C" fn on_key_down(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(text_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>().cloned() else {
        return;
    };
    let key = key_args.key();
    let modifiers = key_args.modifiers();
    let ctrl = modifiers & MODIFIER_CONTROL != 0;
    let alt = modifiers & MODIFIER_MENU != 0;
    let shift = modifiers & MODIFIER_SHIFT != 0;
    let edit_key = super::takes_edit_key(key, modifiers);
    let read_only = is_read_only(&text_box);
    if !is_enabled(&text_box) {
        return;
    }
    if edit_key && matches!(key, VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_UP | VK_DOWN) {
        // Also when the caret cannot move.
        end_typing(&text_box);
    }

    let handled = match key {
        _ if !edit_key => false,
        VK_BACK => {
            if read_only {
                false
            } else {
                let kind = if ctrl { EditKind::Step } else { EditKind::Typing };
                apply_model_op(&text_box, kind, |model, pending, _, _| {
                    *pending = None;
                    if ctrl {
                        model.delete_previous_word()
                    } else {
                        model.delete_previous_code_point()
                    }
                })
            }
        }
        VK_DELETE if shift && !alt => {
            cut_selection(&text_box);
            false
        }
        VK_DELETE => {
            if read_only {
                false
            } else {
                let kind = if ctrl { EditKind::DeleteWord } else { EditKind::Step };
                apply_model_op(&text_box, kind, |model, pending, _, _| {
                    *pending = None;
                    if ctrl {
                        model.delete_next_word()
                    } else {
                        model.delete_next_code_point()
                    }
                })
            }
        }
        VK_LEFT => {
            let (old_start, old_len) = selection(&text_box);
            let moved = with_data(&text_box, |data| {
                if ctrl {
                    data.model.move_word(false, shift)
                } else {
                    data.model.move_left(shift)
                }
            })
            .unwrap_or(false);
            if moved {
                let (new_start, new_len) = selection(&text_box);
                if raise_selection_changing(&text_box, new_start, new_len) {
                    after_selection_change(&text_box);
                    let _ = (old_start, old_len);
                } else {
                    with_data(&text_box, |data| data.model.set_selection(old_start, old_len));
                }
            }
            moved
        }
        VK_RIGHT => {
            let (old_start, old_len) = selection(&text_box);
            let moved = with_data(&text_box, |data| {
                if ctrl {
                    data.model.move_word(true, shift)
                } else {
                    data.model.move_right(shift)
                }
            })
            .unwrap_or(false);
            if moved {
                let (new_start, new_len) = selection(&text_box);
                if raise_selection_changing(&text_box, new_start, new_len) {
                    after_selection_change(&text_box);
                } else {
                    with_data(&text_box, |data| data.model.set_selection(old_start, old_len));
                }
            }
            moved
        }
        VK_HOME => {
            let (old_start, old_len) = selection(&text_box);
            let moved = with_data(&text_box, |data| {
                data.model.move_to_line_edge(false, ctrl, shift)
            })
            .unwrap_or(false);
            if moved {
                let (new_start, new_len) = selection(&text_box);
                if raise_selection_changing(&text_box, new_start, new_len) {
                    after_selection_change(&text_box);
                } else {
                    with_data(&text_box, |data| data.model.set_selection(old_start, old_len));
                }
            }
            moved
        }
        VK_END => {
            let (old_start, old_len) = selection(&text_box);
            let moved = with_data(&text_box, |data| {
                data.model.move_to_line_edge(true, ctrl, shift)
            })
            .unwrap_or(false);
            if moved {
                let (new_start, new_len) = selection(&text_box);
                if raise_selection_changing(&text_box, new_start, new_len) {
                    after_selection_change(&text_box);
                } else {
                    with_data(&text_box, |data| data.model.set_selection(old_start, old_len));
                }
            }
            moved
        }
        VK_UP => move_vertical(&text_box, true, shift),
        VK_DOWN => move_vertical(&text_box, false, shift),
        VK_RETURN => {
            if accepts_return(&text_box) && !read_only {
                apply_model_op(&text_box, EditKind::Typing, |model, _, _, max| model.insert_return(max));
            }
            true
        }
        VK_A if ctrl => {
            if has_matching_accelerator(&text_box, VK_A, modifiers) {
                // A custom accelerator overrides the control's Ctrl+A (08-04 tests).
                false
            } else {
                let (old_start, old_len) = selection(&text_box);
                let _ = (old_start, old_len);
                with_data(&text_box, |data| data.model.select_all());
                after_selection_change(&text_box);
                true
            }
        }
        VK_C if ctrl => {
            copy_selection(&text_box);
            false
        }
        VK_X if ctrl => {
            cut_selection(&text_box);
            false
        }
        VK_V if ctrl => {
            paste_clipboard(&text_box);
            false
        }
        VK_Z | VK_Y if ctrl && !is_pointer_captured(&text_box) => {
            undo_or_redo(&text_box, if key == VK_Z { EditKind::Undo } else { EditKind::Redo });
            true
        }
        VK_INSERT if ctrl => {
            copy_selection(&text_box);
            false
        }
        VK_INSERT if shift => {
            paste_clipboard(&text_box);
            false
        }
        _ => false,
    };
    // A tap can already have placed the caret at the requested edge. Keep
    // line navigation from scrolling an ancestor when the range is unchanged.
    if handled || matches!(key, VK_HOME | VK_END) {
        args.set_handled(true);
    }
    let _ = (VK_SHIFT, VK_CONTROL, VK_MENU);
}

extern "C" fn on_character_received(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(text_box) = Weak::from_ref(sender).upgrade() else {
        return;
    };
    if is_read_only(&text_box) || !is_enabled(&text_box) {
        return;
    }
    let Some(character) = args
        .payload::<CharacterReceivedRoutedEventArgs>()
        .map(CharacterReceivedRoutedEventArgs::character)
    else {
        return;
    };
    let consumed = apply_model_op(&text_box, EditKind::Typing, |model, pending, _, max| {
        model.insert_code_unit(character, pending, max)
    });
    if consumed {
        args.set_handled(true);
    }
}

// ---------------------------------------------------------------------------------------------
// Clipboard and context flyout

fn copy_selection(text_box: &Strong<DependencyObject>) {
    if raise_copying(text_box) {
        return;
    }
    let copied = with_data(text_box, |data| data.model.copy_selection_to_clipboard()).flatten();
    let _ = copied;
}

fn cut_selection(text_box: &Strong<DependencyObject>) {
    if raise_cutting(text_box) || is_read_only(text_box) {
        return;
    }
    cut(text_box);
}

/// Cuts the selection and returns its text, or `None` when nothing was cut.
fn cut(text_box: &Strong<DependencyObject>) -> Option<String> {
    let mut text = None;
    let committed = apply_model_op(text_box, EditKind::Step, |model, _, _, _| {
        text = model.cut_selection_to_clipboard();
        text.is_some()
    });
    text.filter(|_| committed)
}

fn paste_clipboard(text_box: &Strong<DependencyObject>) {
    if is_read_only(text_box) || raise_paste(text_box) {
        return;
    }
    apply_model_op(text_box, EditKind::Step, |model, _, accepts, max| {
        model.paste_from_clipboard(accepts, max)
    });
}

// ---------------------------------------------------------------------------------------------
// IME seam (Phase 5 `TextInputClient`)

fn on_composition_started(ctx: *mut c_void) {
    let Some(text_box) = upgrade_ctx(ctx) else {
        return;
    };
    if is_read_only(&text_box) {
        return;
    }
    // A host may start again without an end.
    end_composition(&text_box);
    let Some(Some((start, length))) = with_data(&text_box, |data| {
        data.model.composition_started();
        data.model.composition_range()
    }) else {
        return;
    };
    sync_ui(&text_box);
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextCompositionStartedEventArgs {
        start_index: start as i32,
        length: length as i32,
    });
    raise_direct_event(&text_box, EventIndex(EVENT_TEXTBOX_TEXTCOMPOSITIONSTARTED), &mut args);
}

fn on_composition_updated(
    ctx: *mut c_void,
    text: &str,
    _caret_start: u32,
    _caret_len: u32,
    _clauses: &[uno_host::input_event::CompositionClause],
) {
    let Some(text_box) = upgrade_ctx(ctx) else {
        return;
    };
    // Not composing: the box is, or was at the start, read-only.
    let Some((start, _)) = data(&text_box, |data| data.model.composition_range()) else {
        return;
    };
    if is_read_only(&text_box) {
        return;
    }
    with_data(&text_box, |data| data.model.composition_updated(text));
    sync_ui(&text_box);
    let mut args = RoutedEventArgs::new();
    args.set_payload(TextCompositionChangedEventArgs {
        start_index: start as i32,
        length: super::utf16_len(text) as i32,
    });
    raise_direct_event(&text_box, EventIndex(EVENT_TEXTBOX_TEXTCOMPOSITIONCHANGED), &mut args);
}

fn on_composition_committed(ctx: *mut c_void, text: &str) {
    let Some(text_box) = upgrade_ctx(ctx) else {
        return;
    };
    if is_read_only(&text_box) {
        end_composition(&text_box);
        return;
    }
    // A commit without a composition starts one first, as Uno's hosts do
    // (uno@2644c82a6f X11ImeTextBoxExtension.cs:127-138).
    if data(&text_box, |data| data.model.composition_range()).is_none() {
        on_composition_started(ctx);
    }
    // The composition closes before the text changes, so that no handler of that change ends it a
    // second time. It is `None` if a Started handler ended it; the text still goes in.
    let range = with_data(&text_box, |data| data.model.composition_cancelled()).flatten();
    let committed = apply_model_op(&text_box, EditKind::Typing, |model, _, accepts, max| {
        model.composition_range = range;
        model.composition_committed(text, accepts, max)
    });
    if !committed {
        sync_ui(&text_box);
    }
    if let Some((start, _)) = range {
        raise_composition_ended(&text_box, start, super::utf16_len(text));
    }
}

fn on_composition_cancelled(ctx: *mut c_void) {
    if let Some(text_box) = upgrade_ctx(ctx) {
        end_composition(&text_box);
    }
}

/// Drops the open composition, if any, and raises `TextCompositionEnded` with length 0.
fn end_composition(text_box: &Strong<DependencyObject>) {
    let range = with_data(text_box, |data| data.model.composition_cancelled()).flatten();
    if let Some((start, _)) = range {
        sync_ui(text_box);
        raise_composition_ended(text_box, start, 0);
    }
}

fn on_caret_rect(ctx: *mut c_void) -> uno_types::RectF {
    let fallback = uno_types::RectF {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };
    let Some(text_box) = upgrade_ctx(ctx) else {
        return fallback;
    };
    let Some(snap) = snapshot(&text_box) else {
        return fallback;
    };
    let Some(editor) = snap.editor else {
        return fallback;
    };
    super::caret_rect(&editor, snap.start, None).unwrap_or(fallback)
}

fn on_input_scope(_ctx: *mut c_void) -> u32 {
    INPUT_SCOPE_DEFAULT
}

// ---------------------------------------------------------------------------------------------
// Public entry points

/// Entry points for `Microsoft.UI.Xaml.Controls.TextBox`.
pub struct TextBox;

impl TextBox {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TEXT_BOX_VTABLE
    }

    /// Creates an empty TextBox (`new TextBox()`).
    pub fn create() -> Strong<DependencyObject> {
        create_text_box(TypeIndex(TYPE_TEXTBOX))
    }

    /// `TextBox.Text` (the coerced, normalized text).
    pub fn text(text_box: &DependencyObject) -> String {
        match text_box.get_value(PropertyIndex(PROP_TEXTBOX_TEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `TextBox.Text` (normalized, truncated to `MaxLength`; `BeforeTextChanging` may cancel
    /// the write with `PropertyError::InvalidValue`).
    pub fn set_text(text_box: &Strong<DependencyObject>, text: &str) -> Result<(), PropertyError> {
        text_box.set_value(
            PropertyIndex(PROP_TEXTBOX_TEXT),
            Value::Str(text.into()),
        )
    }

    /// `TextBox.SelectionStart` (UTF-16 code units).
    pub fn selection_start(text_box: &DependencyObject) -> i32 {
        data(text_box, |data| data.model.selection_start() as i32)
    }

    /// `TextBox.SelectionLength` (UTF-16 code units).
    pub fn selection_length(text_box: &DependencyObject) -> i32 {
        data(text_box, |data| data.model.selection_length() as i32)
    }

    /// `TextBox.SelectedText`.
    pub fn selected_text(text_box: &DependencyObject) -> String {
        data(text_box, |data| data.model.selected_text())
    }

    /// Sets `TextBox.SelectionStart` (clamped, keeping the length inside the text).
    pub fn set_selection_start(
        text_box: &Strong<DependencyObject>,
        start: i32,
    ) -> Result<(), PropertyError> {
        if start < 0 {
            return Err(PropertyError::InvalidValue);
        }
        let length = Self::selection_length(text_box).max(0) as u32;
        set_selection_with_events(text_box, start as u32, length);
        Ok(())
    }

    /// Sets `TextBox.SelectionLength` from the current start.
    pub fn set_selection_length(
        text_box: &Strong<DependencyObject>,
        length: i32,
    ) -> Result<(), PropertyError> {
        if length < 0 {
            return Err(PropertyError::InvalidValue);
        }
        let start = Self::selection_start(text_box).max(0) as u32;
        set_selection_with_events(text_box, start, length as u32);
        Ok(())
    }

    /// Sets `TextBox.SelectedText`: replaces the selection with `value` and selects it.
    pub fn set_selected_text(
        text_box: &Strong<DependencyObject>,
        value: &str,
    ) -> Result<(), PropertyError> {
        text_box.set_value(
            PropertyIndex(PROP_TEXTBOX_SELECTEDTEXT),
            Value::Str(value.into()),
        )
    }

    /// `TextBox.Select(start, length)`: negative values are a typed error; out-of-range values
    /// clamp.
    pub fn select(
        text_box: &Strong<DependencyObject>,
        start: i32,
        length: i32,
    ) -> Result<(), PropertyError> {
        if start < 0 || length < 0 {
            return Err(PropertyError::InvalidValue);
        }
        set_selection_with_events(text_box, start as u32, length as u32);
        Ok(())
    }

    /// `TextBox.SelectAll()`.
    pub fn select_all(text_box: &Strong<DependencyObject>) {
        with_data(text_box, |data| data.model.select_all());
        after_selection_change(text_box);
    }

    /// `TextBox.CanPasteClipboardContent`: the clipboard holds plain text and the box is
    /// editable.
    pub fn can_paste_clipboard_content(text_box: &DependencyObject) -> bool {
        if is_read_only(text_box) {
            return false;
        }
        Clipboard::get_content()
            .get_text()
            .is_ok_and(|text| !text.is_empty())
    }

    /// `TextBox.CopySelectionToClipboard()`.
    pub fn copy_selection_to_clipboard(text_box: &Strong<DependencyObject>) -> Option<String> {
        if raise_copying(text_box) {
            return None;
        }
        with_data(text_box, |data| data.model.copy_selection_to_clipboard()).flatten()
    }

    /// `TextBox.CutSelectionToClipboard()`.
    pub fn cut_selection_to_clipboard(text_box: &Strong<DependencyObject>) -> Option<String> {
        if is_read_only(text_box) || raise_cutting(text_box) {
            return None;
        }
        cut(text_box)
    }

    /// `TextBox.PasteFromClipboard()`.
    pub fn paste_from_clipboard(text_box: &Strong<DependencyObject>) -> bool {
        if is_read_only(text_box) || raise_paste(text_box) {
            return false;
        }
        apply_model_op(text_box, EditKind::Step, |model, _, accepts, max| {
            model.paste_from_clipboard(accepts, max)
        })
    }

    /// `TextBox.CanUndo`: the history has a step to undo, also while the box is read-only.
    pub fn can_undo(text_box: &DependencyObject) -> bool {
        data(text_box, |data| !data.history.undo.is_empty())
    }

    /// `TextBox.CanRedo`: the history has a step to redo, also while the box is read-only.
    pub fn can_redo(text_box: &DependencyObject) -> bool {
        data(text_box, |data| !data.history.redo.is_empty())
    }

    /// `TextBox.Undo()`. Does nothing on a read-only box, during a press of the pointer and with
    /// nothing to undo.
    pub fn undo(text_box: &Strong<DependencyObject>) {
        undo_or_redo(text_box, EditKind::Undo);
    }

    /// `TextBox.Redo()`, with the same limits as [`TextBox::undo`].
    pub fn redo(text_box: &Strong<DependencyObject>) {
        undo_or_redo(text_box, EditKind::Redo);
    }

    /// `TextBox.ClearUndoRedoHistory()`.
    pub fn clear_undo_redo_history(text_box: &DependencyObject) {
        with_data(text_box, |data| data.history = History::default());
    }

    /// The open IME composition text (empty when none).
    pub fn composition_text(text_box: &DependencyObject) -> String {
        data(text_box, |data| data.model.composition().to_owned())
    }

    /// The display TextBlock's current text (the editor part), for tests.
    pub fn editor_text(text_box: &DependencyObject) -> Option<String> {
        let editor = with_data(text_box, |data| data.editor.as_ref().and_then(Weak::upgrade)).flatten()?;
        match TextBlock::text(&editor) {
            Value::Str(text) => Some(text.to_string()),
            _ => Some(String::new()),
        }
    }

    /// The selection range drawn as the highlighter background, when a selection is shown.
    pub fn selection_highlight_range(text_box: &DependencyObject) -> Option<(u32, u32)> {
        let highlighter = with_data(text_box, |data| data.highlighter.as_ref().and_then(Weak::upgrade)).flatten()?;
        let range = TextHighlighter::ranges_of(&highlighter).first().copied()?;
        Some((range.start_index.max(0) as u32, range.length.max(0) as u32))
    }

    /// Whether the caret border is currently shown (focused and not blinked off).
    pub fn caret_visible(text_box: &DependencyObject) -> bool {
        let Some(caret) = with_data(text_box, |data| data.caret.as_ref().and_then(Weak::upgrade)).flatten() else {
            return false;
        };
        matches!(caret.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(VISIBLE))
    }

    /// The commands a `TextCommandBarFlyout` should offer for `text_box`.
    pub fn command_bar_state(text_box: &DependencyObject) -> TextCommandBarState {
        let (start, length) = selection(text_box);
        let len = data(text_box, |data| data.model.len_utf16());
        let has_selection = length > 0;
        let read_only = is_read_only(text_box);
        TextCommandBarState {
            cut: has_selection && !read_only,
            copy: has_selection,
            paste: Self::can_paste_clipboard_content(text_box),
            undo: !read_only && Self::can_undo(text_box),
            redo: !read_only && Self::can_redo(text_box),
            select_all: len > 0 && !(start == 0 && length == len),
        }
    }

    /// Runs one TextBox context command (the `TextCommandBarFlyout` handlers call this).
    pub fn execute_command(text_box: &Strong<DependencyObject>, command: TextCommand) {
        match command {
            TextCommand::Cut => {
                cut_selection(text_box);
            }
            TextCommand::Copy => copy_selection(text_box),
            TextCommand::Paste => paste_clipboard(text_box),
            TextCommand::Undo => Self::undo(text_box),
            TextCommand::Redo => Self::redo(text_box),
            TextCommand::SelectAll => Self::select_all(text_box),
        }
    }
}

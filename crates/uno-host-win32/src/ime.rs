//! IMM32 composition handling for the Win32 window hook (TREE-09, D-05, D-07).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Controls/TextBox/Win32ImeTextBoxExtension.cs
//!     (composition state machine: `_isComposing`, `_pendingResultText`, partial results,
//!     `GetResolvedLength` over `GCS_COMPATTR`, the Korean late-result order)
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Controls/TextBox/Win32ImeCaretManager.cs
//!     (IME enable/disable, composition and candidate window placement)
//!
//! Split in two: the pure state machine ([`ImeMessage`], [`ImeOutput`], [`ImeState`]) has no OS
//! calls and is unit-tested with recorded `WM_IME_*` message sequences; the OS part
//! ([`read_message`]) wraps IMM32 through `windows-sys` only (D-05). Composition buffers are read
//! with the two-call length protocol and rejected when the returned length is negative, odd (for
//! UTF-16 buffers) or above [`MAX_COMPOSITION_BUFFER_BYTES`] (T-05-36). Invalid UTF-16 is
//! converted with `String::from_utf16_lossy` (T-05-37). No composition or committed text is ever
//! logged (T-05-38).
//!
//! **Korean ordering (D-07).** The Korean IME can send `WM_IME_ENDCOMPOSITION` while the reading
//! is still displayed and deliver the final result in a following `WM_IME_COMPOSITION` carrying
//! only `GCS_RESULTSTR`. An end with displayed composition text is therefore held until the next
//! message shows whether a result follows: a result commits once with no cancel, anything else
//! cancels first. An end whose composition string is empty (the IME cleared it before ending, as
//! a cancel does) cancels immediately.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr;

use uno_host::input_event::{CompositionClause, InputEvent, InputKind};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::UI::Input::Ime::{
    ATTR_INPUT, CANDIDATEFORM, CFS_CANDIDATEPOS, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM,
    CPS_CANCEL, GCS_COMPATTR, GCS_COMPCLAUSE, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC, IACE_DEFAULT,
    IME_COMPOSITION_STRING, ISC_SHOWUICANDIDATEWINDOW, ISC_SHOWUICOMPOSITIONWINDOW,
    ImmAssociateContextEx, ImmGetCompositionStringW, ImmGetContext, ImmNotifyIME, ImmReleaseContext,
    ImmSetCandidateWindow, ImmSetCompositionWindow, NI_COMPOSITIONSTR,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_STARTCOMPOSITION,
};

/// Maximum byte length accepted from an IMM32 composition buffer (T-05-36).
pub const MAX_COMPOSITION_BUFFER_BYTES: i32 = 65536;

/// The kind of one IMM32 message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImeMessageKind {
    /// `WM_IME_STARTCOMPOSITION`.
    Start,
    /// `WM_IME_COMPOSITION`.
    Composition,
    /// `WM_IME_ENDCOMPOSITION`.
    End,
}

/// One IMM32 message with its composition buffers already read (see [`read_message`]).
///
/// `flags` is the `WM_IME_COMPOSITION` `lParam` (`GCS_*` bits). `composition` and `result` are
/// UTF-16 code units; `attributes` are the `GCS_COMPATTR` bytes (one per UTF-16 unit of the
/// composition string); `clauses` are the `GCS_COMPCLAUSE` boundary offsets; `cursor` is the
/// `GCS_CURSORPOS` position in UTF-16 units. An absent buffer is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImeMessage {
    /// Which `WM_IME_*` message this is.
    pub kind: ImeMessageKind,
    /// The `WM_IME_COMPOSITION` `lParam` `GCS_*` flags.
    pub flags: u32,
    /// `GCS_COMPSTR`: the current composition text.
    pub composition: Option<Vec<u16>>,
    /// `GCS_RESULTSTR`: the committed result text.
    pub result: Option<Vec<u16>>,
    /// `GCS_COMPATTR`: one attribute byte per UTF-16 unit of the composition text.
    pub attributes: Vec<u8>,
    /// `GCS_COMPCLAUSE`: clause boundary offsets in UTF-16 units.
    pub clauses: Vec<u32>,
    /// `GCS_CURSORPOS`: the composition cursor position in UTF-16 units.
    pub cursor: u32,
}

/// One state-machine output, ready to become a platform-neutral [`InputEvent`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeOutput {
    /// The composition started.
    Start,
    /// The composition text, caret or clauses changed.
    Update {
        /// Composition text (lossy UTF-16 conversion of the buffer).
        text: String,
        /// Caret start in UTF-16 code units of `text`.
        caret_start: u32,
        /// Caret length in UTF-16 code units of `text` (always 0).
        caret_len: u32,
        /// Clause runs over `text` in UTF-16 code units.
        clauses: Vec<CompositionClause>,
    },
    /// The composition committed as `text`.
    Commit {
        /// Committed text.
        text: String,
    },
    /// The composition was cancelled.
    Cancel,
}

/// The pure IMM32 composition state machine (Uno `Win32ImeTextBoxExtension.cs`).
#[derive(Debug, Default)]
pub struct ImeState {
    composing: bool,
    pending_result: Option<String>,
    last_composition: String,
    /// An end arrived with displayed text; a Korean late result may still follow (D-07).
    awaiting_result: bool,
}

impl ImeState {
    /// A fresh, idle state.
    pub fn new() -> ImeState {
        ImeState::default()
    }

    /// Whether a composition is currently open.
    pub fn is_composing(&self) -> bool {
        self.composing
    }

    /// Drops any composition state (window destroyed or focus lost).
    pub fn reset(&mut self) {
        *self = ImeState::default();
    }

    /// Runs one message through the state machine and returns the outputs it produces.
    pub fn on_message(&mut self, message: &ImeMessage) -> Vec<ImeOutput> {
        let mut outputs = Vec::new();
        match message.kind {
            ImeMessageKind::Start => {
                if self.awaiting_result {
                    // A new composition started before a late result arrived: the previous
                    // composition was cancelled.
                    outputs.push(ImeOutput::Cancel);
                }
                self.composing = true;
                self.pending_result = None;
                self.last_composition.clear();
                self.awaiting_result = false;
                outputs.push(ImeOutput::Start);
            }
            ImeMessageKind::Composition => self.on_composition(message, &mut outputs),
            ImeMessageKind::End => self.on_end(&mut outputs),
        }
        outputs
    }

    fn on_composition(&mut self, message: &ImeMessage, outputs: &mut Vec<ImeOutput>) {
        let result_text = message.result.as_deref().map(String::from_utf16_lossy);
        let composition_text = message.composition.as_deref().map(String::from_utf16_lossy);

        if self.awaiting_result {
            if let Some(result) = result_text.as_deref().filter(|text| !text.is_empty()) {
                // The late result commits once and is not a cancel (D-07).
                self.awaiting_result = false;
                self.pending_result = None;
                outputs.push(ImeOutput::Commit {
                    text: result.to_owned(),
                });
                if let Some(composition) = composition_text
                    .as_deref()
                    .filter(|text| !text.is_empty())
                {
                    self.composing = true;
                    self.last_composition = composition.to_owned();
                    outputs.push(self.update_output(composition, message));
                } else {
                    self.composing = false;
                    self.last_composition.clear();
                }
                return;
            }
            // No result followed the end: the composition was cancelled.
            self.awaiting_result = false;
            self.composing = false;
            self.last_composition.clear();
            outputs.push(ImeOutput::Cancel);
        }

        // A result and a new composition string in one message is a partial result
        // (`ReportPartialResult`): commit the result, then update the new composition.
        if let (Some(result), Some(composition)) =
            (result_text.as_deref(), composition_text.as_deref())
            && !result.is_empty()
            && !composition.is_empty()
        {
            self.pending_result = None;
            self.composing = true;
            self.last_composition = composition.to_owned();
            outputs.push(ImeOutput::Commit {
                text: result.to_owned(),
            });
            outputs.push(self.update_output(composition, message));
            return;
        }

        if let Some(result) = result_text {
            if self.composing {
                // Held until the composition ends (`_pendingResultText`).
                self.pending_result = Some(result);
            } else {
                // A result with no open composition and no start seen (Korean order): commit it
                // once, with no start.
                outputs.push(ImeOutput::Commit { text: result });
            }
            return;
        }

        if let Some(composition) = composition_text {
            if let Some(pending) = &self.pending_result {
                if composition.is_empty() {
                    return;
                }
                let pending = pending.clone();
                self.pending_result = None;
                self.composing = true;
                self.last_composition = composition.clone();
                outputs.push(ImeOutput::Commit { text: pending });
                outputs.push(self.update_output(&composition, message));
                return;
            }
            if composition.is_empty() && !self.composing {
                // Nothing is there and nothing was: the late end of a composition that
                // `cancel_composition` ended already.
                return;
            }
            self.composing = true;
            self.last_composition = composition.clone();
            outputs.push(self.update_output(&composition, message));
        }
    }

    fn on_end(&mut self, outputs: &mut Vec<ImeOutput>) {
        if self.awaiting_result {
            // A second end confirms that no late result is coming.
            self.awaiting_result = false;
            self.composing = false;
            self.last_composition.clear();
            outputs.push(ImeOutput::Cancel);
            return;
        }
        if !self.composing {
            return;
        }
        if let Some(result) = self.pending_result.take() {
            self.composing = false;
            self.last_composition.clear();
            outputs.push(ImeOutput::Commit { text: result });
            return;
        }
        if self.last_composition.is_empty() {
            self.composing = false;
            outputs.push(ImeOutput::Cancel);
            return;
        }
        // The Korean IME ends the composition while the reading is still displayed and sends
        // the result in a following message (D-07). Hold the cancel until the next message
        // resolves it; `composing` stays true so characters remain suppressed meanwhile.
        self.awaiting_result = true;
    }

    fn update_output(&self, text: &str, message: &ImeMessage) -> ImeOutput {
        let text_len = text.encode_utf16().count() as u32;
        ImeOutput::Update {
            text: text.to_owned(),
            caret_start: message.cursor.min(text_len),
            caret_len: 0,
            clauses: clauses_for(&message.attributes, &message.clauses, text_len),
        }
    }
}

/// Uno `Win32ImeTextBoxExtension.GetResolvedLength`: counts the leading composition units that
/// are already converted (any attribute other than `ATTR_INPUT`).
pub fn resolved_length(attributes: &[u8], composition_len: u32) -> u32 {
    let count = composition_len.min(attributes.len() as u32);
    for (index, &attribute) in attributes.iter().take(count as usize).enumerate() {
        if attribute == ATTR_INPUT as u8 {
            return index as u32;
        }
    }
    count
}

/// Builds composition clauses from the `GCS_COMPATTR` bytes, falling back to the
/// `GCS_COMPCLAUSE` boundary offsets when attributes are absent.
fn clauses_for(attributes: &[u8], boundaries: &[u32], text_len: u32) -> Vec<CompositionClause> {
    if text_len == 0 {
        return Vec::new();
    }
    if !attributes.is_empty() {
        let mut clauses = Vec::new();
        let mut start = 0u32;
        while start < text_len {
            let attribute = attributes
                .get(start as usize)
                .copied()
                .unwrap_or(ATTR_INPUT as u8) as u32;
            let mut end = start + 1;
            while end < text_len {
                let next = attributes
                    .get(end as usize)
                    .copied()
                    .unwrap_or(ATTR_INPUT as u8) as u32;
                if next != attribute {
                    break;
                }
                end += 1;
            }
            clauses.push(CompositionClause {
                start,
                len: end - start,
                attribute,
            });
            start = end;
        }
        return clauses;
    }
    let mut clauses = Vec::new();
    for pair in boundaries.windows(2) {
        let start = pair[0].min(text_len);
        let end = pair[1].min(text_len);
        if end > start {
            clauses.push(CompositionClause {
                start,
                len: end - start,
                attribute: 0,
            });
        }
    }
    clauses
}

/// Validates the byte length IMM32 returned for a buffer (T-05-36): a negative, zero, odd (for
/// UTF-16 buffers) or oversized length is rejected.
fn validate_buffer_length(byte_len: i32, utf16: bool) -> Option<usize> {
    if byte_len <= 0 || byte_len > MAX_COMPOSITION_BUFFER_BYTES {
        return None;
    }
    if utf16 && byte_len % 2 != 0 {
        return None;
    }
    Some(byte_len as usize)
}

/// Reads one buffer with the two-call length protocol: `first_len` is the length query result,
/// `fill` performs the read into a buffer sized from the validated length only. A malformed
/// length never reaches `fill` (T-05-36).
fn read_buffer(
    first_len: i32,
    fill: impl FnOnce(&mut [u8]) -> i32,
    utf16: bool,
) -> Option<Vec<u8>> {
    let byte_len = validate_buffer_length(first_len, utf16)?;
    let mut buffer = vec![0u8; byte_len];
    let written = validate_buffer_length(fill(&mut buffer), utf16)?;
    buffer.truncate(written);
    Some(buffer)
}

/// Reads one `ImmGetCompositionStringW` buffer of `index` from `himc` (T-05-36).
///
/// # Safety
/// `himc` must be a valid IME context from `ImmGetContext`.
unsafe fn read_imm_buffer(
    himc: HIMC,
    index: IME_COMPOSITION_STRING,
    utf16: bool,
) -> Option<Vec<u8>> {
    // SAFETY: null buffer with zero length is the documented length query.
    let first = unsafe { ImmGetCompositionStringW(himc, index, ptr::null_mut(), 0) };
    read_buffer(
        first,
        |buffer| {
            // SAFETY: buffer holds exactly the validated byte length.
            unsafe {
                ImmGetCompositionStringW(
                    himc,
                    index,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                )
            }
        },
        utf16,
    )
}

/// Reads a UTF-16 composition buffer. A zero length is an empty composition string when
/// `empty_on_zero` is set (Uno `GetCompositionString` returns `string.Empty` for `GCS_COMPSTR`)
/// and absent otherwise.
///
/// # Safety
/// `himc` must be a valid IME context from `ImmGetContext`.
unsafe fn read_utf16_buffer(
    himc: HIMC,
    index: IME_COMPOSITION_STRING,
    empty_on_zero: bool,
) -> Option<Vec<u16>> {
    if empty_on_zero {
        // SAFETY: null buffer with zero length is the documented length query.
        let first = unsafe { ImmGetCompositionStringW(himc, index, ptr::null_mut(), 0) };
        if first == 0 {
            return Some(Vec::new());
        }
    }
    // SAFETY: himc is a valid context; the length is validated before the read.
    let bytes = unsafe { read_imm_buffer(himc, index, true) }?;
    let (pairs, _) = bytes.as_chunks::<2>();
    Some(pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect())
}

/// Reads one IMM32 message and its composition buffers (T-05-36).
///
/// Returns `None` for a message that is not an IME composition message. A buffer whose length
/// IMM32 reports as negative, odd (for UTF-16 buffers) or above
/// [`MAX_COMPOSITION_BUFFER_BYTES`] is absent (`None`), and a message whose buffers are all
/// absent produces no event.
///
/// # Safety
/// `hwnd` must be a live window handle owned by the calling thread.
pub unsafe fn read_message(hwnd: HWND, msg: u32, lparam: LPARAM) -> Option<ImeMessage> {
    let kind = match msg {
        WM_IME_STARTCOMPOSITION => ImeMessageKind::Start,
        WM_IME_COMPOSITION => ImeMessageKind::Composition,
        WM_IME_ENDCOMPOSITION => ImeMessageKind::End,
        _ => return None,
    };
    let mut message = ImeMessage {
        kind,
        flags: 0,
        composition: None,
        result: None,
        attributes: Vec::new(),
        clauses: Vec::new(),
        cursor: 0,
    };
    if kind != ImeMessageKind::Composition {
        return Some(message);
    }
    let flags = lparam as u32;
    message.flags = flags;
    // SAFETY: hwnd is a live window handle on the calling thread.
    let himc = unsafe { ImmGetContext(hwnd) };
    if himc.is_null() {
        return Some(message);
    }
    if flags & GCS_RESULTSTR != 0 {
        // SAFETY: himc is a valid context on this thread.
        message.result = unsafe { read_utf16_buffer(himc, GCS_RESULTSTR, false) };
    }
    if flags & GCS_COMPSTR != 0 {
        // SAFETY: himc is a valid context on this thread.
        message.composition = unsafe { read_utf16_buffer(himc, GCS_COMPSTR, true) };
        // SAFETY: himc is a valid context on this thread; attributes are raw bytes.
        message.attributes =
            unsafe { read_imm_buffer(himc, GCS_COMPATTR, false) }.unwrap_or_default();
        // SAFETY: himc is a valid context on this thread; clause offsets are little-endian u32s.
        if let Some(bytes) = unsafe { read_imm_buffer(himc, GCS_COMPCLAUSE, false) }
            && bytes.len() % 4 == 0
        {
            let (words, _) = bytes.as_chunks::<4>();
            message.clauses = words.iter().map(|c| u32::from_le_bytes(*c)).collect();
        }
        // SAFETY: GCS_CURSORPOS returns the cursor position as the call's return value.
        let cursor = unsafe { ImmGetCompositionStringW(himc, GCS_CURSORPOS, ptr::null_mut(), 0) };
        if cursor > 0 {
            message.cursor = cursor as u32;
        }
    }
    // SAFETY: himc was returned by ImmGetContext on this thread for hwnd.
    unsafe {
        ImmReleaseContext(hwnd, himc);
    }
    Some(message)
}

/// Converts one state-machine output to a platform-neutral [`InputEvent`] (D-04).
pub fn output_to_event<'a>(output: &'a ImeOutput, timestamp_ns: u64) -> InputEvent<'a> {
    match output {
        ImeOutput::Start => InputEvent::new(InputKind::CompositionStart, timestamp_ns),
        ImeOutput::Update {
            text,
            caret_start,
            caret_len,
            clauses,
        } => InputEvent::new(InputKind::CompositionUpdate, timestamp_ns)
            .with_text(text)
            .with_caret(*caret_start, *caret_len)
            .with_clauses(clauses),
        ImeOutput::Commit { text } => {
            InputEvent::new(InputKind::CompositionCommit, timestamp_ns).with_text(text)
        }
        ImeOutput::Cancel => InputEvent::new(InputKind::CompositionCancel, timestamp_ns),
    }
}

thread_local! {
    static WINDOW_STATES: RefCell<HashMap<isize, ImeState>> = RefCell::new(HashMap::new());
    static COMPOSITION_OPEN: Cell<bool> = const { Cell::new(false) };
    /// The window whose composition [`cancel_composition`] is ending.
    static CANCELLING: Cell<Option<HWND>> = const { Cell::new(None) };
}

/// Runs `message` through the state kept for `hwnd`, updating the thread-local composition-open
/// flag and returning the outputs. No borrow is held while the caller delivers the events
/// (ADR 0003). What comes back from [`cancel_composition`] says nothing.
pub fn run_message(hwnd: HWND, message: &ImeMessage) -> Vec<ImeOutput> {
    if CANCELLING.get() == Some(hwnd) {
        return Vec::new();
    }
    let (outputs, composing) = WINDOW_STATES.with(|states| {
        let mut states = states.borrow_mut();
        let state = states.entry(hwnd as isize).or_default();
        let outputs = state.on_message(message);
        (outputs, state.is_composing())
    });
    COMPOSITION_OPEN.with(|flag| flag.set(composing));
    outputs
}

/// Drops the IME state kept for `hwnd` (called when the window is destroyed). A composition that is open
/// there goes too, or the next window would get no characters.
pub fn remove_window(hwnd: HWND) {
    let state = WINDOW_STATES.with_borrow_mut(|states| states.remove(&(hwnd as isize)));
    if state.is_some_and(|state| state.is_composing()) {
        COMPOSITION_OPEN.set(false);
    }
    PLACEMENTS.with(|placements| {
        placements.borrow_mut().remove(&(hwnd as isize));
    });
}

/// Whether a composition is open on the UI thread; key-press `Character` events are suppressed
/// while true (TREE-09).
pub fn composition_open() -> bool {
    COMPOSITION_OPEN.with(Cell::get)
}

/// `ImmAssociateContextEx` flags for the requested IME state: `0` disassociates the IME context,
/// `IACE_DEFAULT` associates the default context (`Win32ImeCaretManager.cs`).
pub fn associate_flags(enabled: bool) -> u32 {
    if enabled { IACE_DEFAULT } else { 0 }
}

/// Maps a caret rectangle in DIPs `(x, y, width, height)` at `scale` to client pixels:
/// `(x, y, exclusion_height)`. A non-positive or non-finite scale falls back to `1.0`.
pub fn candidate_position(rect_dips: (f64, f64, f64, f64), scale: f64) -> (i32, i32, i32) {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let px = |dip: f64| {
        if dip.is_finite() {
            (dip * scale).round() as i32
        } else {
            0
        }
    };
    (px(rect_dips.0), px(rect_dips.1), px(rect_dips.3))
}

/// `WM_IME_SETCONTEXT` `lParam` handling (D-05): the app draws its own composition text, so the
/// system composition window is suppressed while the candidate window is kept.
pub fn setcontext_lparam(lparam: isize) -> isize {
    let bits = lparam as u32;
    ((bits & !ISC_SHOWUICOMPOSITIONWINDOW) | ISC_SHOWUICANDIDATEWINDOW) as isize
}

/// `InputScopeNameValue::Password` and `NumericPassword`: the IME must stay disabled (T-05-38).
fn is_password_scope(scope: u32) -> bool {
    scope == 31 || scope == 63
}

/// Per-window IME state recorded for diagnostics and tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImePlacement {
    /// Whether the IME context is associated with the window.
    pub enabled: bool,
    /// The placed `(x, y, exclusion_height)` in client pixels when enabled.
    pub position: Option<(i32, i32, i32)>,
}

thread_local! {
    static PLACEMENTS: RefCell<HashMap<isize, ImePlacement>> = RefCell::new(HashMap::new());
}

#[cfg(test)]
thread_local! {
    /// How often [`apply_state`] associated a context.
    static ASSOCIATED: Cell<u32> = const { Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    /// What the input method of a test does when [`cancel_in_ime`] is called.
    static CANCEL_ANSWER: Cell<Option<fn(HWND)>> = const { Cell::new(None) };
}

/// The last IME state applied to `hwnd` (see [`apply_state`]).
pub fn placement_of(hwnd: HWND) -> Option<ImePlacement> {
    PLACEMENTS.with(|placements| placements.borrow().get(&(hwnd as isize)).copied())
}

/// Ends the composition that is open in `hwnd`, in its state and in the input method. The core has
/// told its client by now, so the messages that come back inside of the call are left out.
///
/// # Safety
/// `hwnd` must be a live window handle owned by the calling thread, or null.
unsafe fn cancel_composition(hwnd: HWND) {
    let was_open = WINDOW_STATES.with_borrow_mut(|states| {
        states.get_mut(&(hwnd as isize)).is_some_and(|state| {
            let was_open = state.is_composing();
            state.reset();
            was_open
        })
    });
    if !was_open {
        return;
    }
    COMPOSITION_OPEN.set(false);
    CANCELLING.set(Some(hwnd));
    // SAFETY: as the caller says, and no borrow is held.
    unsafe { cancel_in_ime(hwnd) };
    CANCELLING.set(None);
}

/// # Safety
/// As [`cancel_composition`].
unsafe fn cancel_in_ime(hwnd: HWND) {
    #[cfg(test)]
    if let Some(answer) = CANCEL_ANSWER.get() {
        answer(hwnd);
    }
    // SAFETY: hwnd is a live window handle on this thread, or null, which has no context; himc was
    // returned by ImmGetContext for it.
    unsafe {
        let himc = ImmGetContext(hwnd);
        if !himc.is_null() {
            ImmNotifyIME(himc, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            ImmReleaseContext(hwnd, himc);
        }
    }
}

/// Applies the core's requested IME state to `hwnd` (ABI-05, D-05): enables or disables the IME
/// context when that changes, and when enabled places the composition and candidate windows at the caret
/// rectangle in DIPs scaled by `scale` (`Win32ImeCaretManager.cs`). A password input scope keeps
/// the IME disabled (T-05-38). An "off" ends the open composition first, because nothing says that
/// `ImmAssociateContextEx` does.
///
/// # Safety
/// `hwnd` must be a live window handle owned by the calling thread, or null.
pub unsafe fn apply_state(
    hwnd: HWND,
    enabled: bool,
    caret_dips: (f64, f64, f64, f64),
    input_scope: u32,
    scale: f64,
) {
    let enabled = enabled && !is_password_scope(input_scope);
    if !enabled {
        // SAFETY: as the caller says.
        unsafe { cancel_composition(hwnd) };
    }
    let position = enabled.then(|| candidate_position(caret_dips, scale));
    let previous = PLACEMENTS.with(|placements| {
        placements.borrow_mut().insert(
            hwnd as isize,
            ImePlacement { enabled, position },
        )
    });
    // The core sends a new place with the frames, and a second "on" could end a composition. An "off"
    // always goes through: a password must not depend on the record of an old window with this handle.
    if !enabled || previous.is_none_or(|previous| !previous.enabled) {
        #[cfg(test)]
        ASSOCIATED.set(ASSOCIATED.get() + 1);
        // SAFETY: hwnd is a live window handle on this thread (a null handle is rejected harmlessly).
        unsafe {
            ImmAssociateContextEx(hwnd, ptr::null_mut(), associate_flags(enabled));
        }
    }
    if !enabled {
        return;
    }
    let (x, y, exclusion_height) = position.unwrap_or((0, 0, 0));
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let width_px = if caret_dips.2.is_finite() {
        (caret_dips.2 * scale).round().max(0.0) as i32
    } else {
        0
    };
    // SAFETY: hwnd is a live window handle on this thread; ImmGetContext returns null when no
    // context is associated.
    let himc = unsafe { ImmGetContext(hwnd) };
    if himc.is_null() {
        return;
    }
    let composition = COMPOSITIONFORM {
        dwStyle: CFS_POINT,
        ptCurrentPos: POINT { x, y },
        rcArea: RECT::default(),
    };
    let candidate = CANDIDATEFORM {
        dwIndex: 0,
        dwStyle: CFS_CANDIDATEPOS | CFS_EXCLUDE,
        ptCurrentPos: POINT { x, y },
        rcArea: RECT {
            left: x,
            top: y,
            right: x + width_px,
            bottom: y + exclusion_height,
        },
    };
    // SAFETY: both structs are valid for their calls; himc was returned by ImmGetContext.
    unsafe {
        ImmSetCompositionWindow(himc, &composition);
        ImmSetCandidateWindow(himc, &candidate);
        ImmReleaseContext(hwnd, himc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::Ime::{
        ATTR_FIXEDCONVERTED, ATTR_INPUT, ATTR_TARGET_CONVERTED, IACE_DEFAULT,
        ISC_SHOWUICANDIDATEWINDOW, ISC_SHOWUICOMPOSITIONWINDOW,
    };

    fn start_message() -> ImeMessage {
        ImeMessage {
            kind: ImeMessageKind::Start,
            flags: 0,
            composition: None,
            result: None,
            attributes: Vec::new(),
            clauses: Vec::new(),
            cursor: 0,
        }
    }

    fn composition_message(text: &str, cursor: u32) -> ImeMessage {
        ImeMessage {
            kind: ImeMessageKind::Composition,
            flags: GCS_COMPSTR,
            composition: Some(text.encode_utf16().collect()),
            result: None,
            attributes: Vec::new(),
            clauses: Vec::new(),
            cursor,
        }
    }

    fn attributed_composition_message(text: &str, attributes: &[u8], cursor: u32) -> ImeMessage {
        ImeMessage {
            kind: ImeMessageKind::Composition,
            flags: (GCS_COMPSTR | GCS_COMPATTR),
            composition: Some(text.encode_utf16().collect()),
            result: None,
            attributes: attributes.to_vec(),
            clauses: Vec::new(),
            cursor,
        }
    }

    fn result_message(text: &str) -> ImeMessage {
        ImeMessage {
            kind: ImeMessageKind::Composition,
            flags: GCS_RESULTSTR,
            composition: None,
            result: Some(text.encode_utf16().collect()),
            attributes: Vec::new(),
            clauses: Vec::new(),
            cursor: 0,
        }
    }

    fn end_message() -> ImeMessage {
        ImeMessage {
            kind: ImeMessageKind::End,
            flags: 0,
            composition: None,
            result: None,
            attributes: Vec::new(),
            clauses: Vec::new(),
            cursor: 0,
        }
    }

    fn update(text: &str, caret_start: u32, clauses: Vec<CompositionClause>) -> ImeOutput {
        ImeOutput::Update {
            text: text.to_owned(),
            caret_start,
            caret_len: 0,
            clauses,
        }
    }

    #[test]
    fn japanese_composition_sequence_produces_start_updates_clause_commit() {
        let mut state = ImeState::new();
        assert_eq!(state.on_message(&start_message()), vec![ImeOutput::Start]);
        assert!(state.is_composing());

        for (text, cursor) in [("k", 1), ("か", 1), ("かn", 2), ("かん", 2)] {
            assert_eq!(
                state.on_message(&composition_message(text, cursor)),
                vec![update(text, cursor, Vec::new())]
            );
        }

        let converted =
            attributed_composition_message("漢", &[ATTR_TARGET_CONVERTED as u8], 1);
        assert_eq!(
            state.on_message(&converted),
            vec![update(
                "漢",
                1,
                vec![CompositionClause {
                    start: 0,
                    len: 1,
                    attribute: ATTR_TARGET_CONVERTED,
                }]
            )]
        );

        // The result is held until the composition ends (Uno's `_pendingResultText`).
        assert!(state.on_message(&result_message("漢")).is_empty());
        assert_eq!(
            state.on_message(&end_message()),
            vec![ImeOutput::Commit {
                text: "漢".to_owned()
            }]
        );
        assert!(!state.is_composing());
        // Nothing follows the end.
        assert!(state.on_message(&end_message()).is_empty());
    }

    #[test]
    fn korean_late_result_after_end_commits_once_without_cancel() {
        let mut state = ImeState::new();
        let mut outputs = Vec::new();
        outputs.extend(state.on_message(&start_message()));
        for syllable in ["ㅎ", "하", "한"] {
            outputs.extend(state.on_message(&composition_message(syllable, 1)));
        }
        outputs.extend(state.on_message(&end_message()));
        outputs.extend(state.on_message(&result_message("한")));
        let commits: Vec<_> = outputs
            .iter()
            .filter(|output| matches!(output, ImeOutput::Commit { .. }))
            .collect();
        assert_eq!(
            commits,
            vec![&ImeOutput::Commit {
                text: "한".to_owned()
            }],
            "the late result commits exactly once: {outputs:?}"
        );
        assert!(
            !outputs.contains(&ImeOutput::Cancel),
            "the late result is not a cancel: {outputs:?}"
        );
        assert!(!state.is_composing());
    }

    #[test]
    fn korean_result_and_new_composition_in_one_message_commits_then_updates() {
        let mut state = ImeState::new();
        state.on_message(&start_message());
        state.on_message(&composition_message("한", 1));
        let partial = ImeMessage {
            kind: ImeMessageKind::Composition,
            flags: GCS_RESULTSTR | GCS_COMPSTR,
            composition: Some("ㅏ".encode_utf16().collect()),
            result: Some("한".encode_utf16().collect()),
            attributes: Vec::new(),
            clauses: Vec::new(),
            cursor: 1,
        };
        assert_eq!(
            state.on_message(&partial),
            vec![
                ImeOutput::Commit {
                    text: "한".to_owned()
                },
                update("ㅏ", 1, Vec::new()),
            ]
        );
        assert!(state.is_composing());
    }

    #[test]
    fn chinese_composition_sequence_updates_then_commits() {
        let mut state = ImeState::new();
        let mut outputs = Vec::new();
        outputs.extend(state.on_message(&start_message()));
        outputs.extend(state.on_message(&composition_message("n", 1)));
        outputs.extend(state.on_message(&composition_message("ni", 2)));
        outputs.extend(state.on_message(&result_message("你")));
        outputs.extend(state.on_message(&end_message()));
        assert_eq!(
            outputs,
            vec![
                ImeOutput::Start,
                update("n", 1, Vec::new()),
                update("ni", 2, Vec::new()),
                ImeOutput::Commit {
                    text: "你".to_owned()
                },
            ]
        );
    }

    #[test]
    fn end_without_result_cancels_once() {
        let mut state = ImeState::new();
        state.on_message(&start_message());
        state.on_message(&composition_message("か", 1));
        // The IME clears the composition string before ending a cancelled composition.
        state.on_message(&composition_message("", 0));
        assert_eq!(state.on_message(&end_message()), vec![ImeOutput::Cancel]);
        assert!(!state.is_composing());
        assert!(state.on_message(&end_message()).is_empty());

        // Start then end with no composition text at all also cancels.
        let mut empty = ImeState::new();
        empty.on_message(&start_message());
        assert_eq!(empty.on_message(&end_message()), vec![ImeOutput::Cancel]);
    }

    #[test]
    fn result_without_start_commits_without_start() {
        let mut state = ImeState::new();
        assert_eq!(
            state.on_message(&result_message("한")),
            vec![ImeOutput::Commit {
                text: "한".to_owned()
            }]
        );
        assert!(!state.is_composing());
    }

    #[test]
    fn resolved_length_and_clauses_match_attributes() {
        let attributes = [
            ATTR_TARGET_CONVERTED as u8,
            ATTR_TARGET_CONVERTED as u8,
            ATTR_INPUT as u8,
            ATTR_INPUT as u8,
        ];
        assert_eq!(resolved_length(&attributes, 4), 2);
        assert_eq!(
            clauses_for(&attributes, &[], 4),
            vec![
                CompositionClause {
                    start: 0,
                    len: 2,
                    attribute: ATTR_TARGET_CONVERTED,
                },
                CompositionClause {
                    start: 2,
                    len: 2,
                    attribute: ATTR_INPUT,
                },
            ]
        );
        // All input: nothing resolved. All fixed: the whole composition resolves.
        assert_eq!(resolved_length(&[ATTR_INPUT as u8; 3], 3), 0);
        assert_eq!(resolved_length(&[ATTR_FIXEDCONVERTED as u8; 4], 4), 4);
        // No attributes: nothing resolved.
        assert_eq!(resolved_length(&[], 4), 0);
    }

    #[test]
    fn unpaired_surrogate_is_replaced_and_utf16_length_is_unchanged() {
        let mut state = ImeState::new();
        state.on_message(&start_message());
        let message = ImeMessage {
            kind: ImeMessageKind::Composition,
            flags: GCS_COMPSTR,
            composition: Some(vec![u16::from(b'a'), 0xD800, u16::from(b'b')]),
            result: None,
            attributes: Vec::new(),
            clauses: Vec::new(),
            cursor: 3,
        };
        let outputs = state.on_message(&message);
        let ImeOutput::Update { text, .. } = &outputs[0] else {
            panic!("expected an update: {outputs:?}");
        };
        assert_eq!(text, "a\u{FFFD}b");
        assert_eq!(
            text.encode_utf16().count(),
            3,
            "the UTF-16 length is unchanged"
        );
    }

    #[test]
    fn read_message_rejects_negative_odd_and_oversized_buffer_lengths() {
        fn never(_: &mut [u8]) -> i32 {
            panic!("the buffer must not be read when the length is invalid")
        }
        assert_eq!(read_buffer(-1, never, true), None);
        assert_eq!(read_buffer(0, never, true), None);
        assert_eq!(read_buffer(3, never, true), None);
        assert_eq!(read_buffer(MAX_COMPOSITION_BUFFER_BYTES + 1, never, true), None);

        let bytes = read_buffer(
            4,
            |buffer| {
                assert_eq!(buffer.len(), 4);
                buffer.copy_from_slice(&[1, 0, 2, 0]);
                4
            },
            true,
        );
        assert_eq!(bytes, Some(vec![1, 0, 2, 0]));

        // A composition message whose buffers are all absent produces no event.
        let mut state = ImeState::new();
        state.on_message(&start_message());
        let empty = ImeMessage {
            kind: ImeMessageKind::Composition,
            flags: GCS_RESULTSTR | GCS_COMPSTR,
            composition: None,
            result: None,
            attributes: Vec::new(),
            clauses: Vec::new(),
            cursor: 0,
        };
        assert!(state.on_message(&empty).is_empty());
    }

    #[test]
    fn composition_open_flag_follows_composition_lifecycle() {
        let hwnd = 0x3001 as HWND;
        run_message(hwnd, &start_message());
        assert!(composition_open());
        run_message(hwnd, &composition_message("か", 1));
        assert!(composition_open());
        run_message(hwnd, &result_message("漢"));
        run_message(hwnd, &end_message());
        assert!(!composition_open(), "the commit closes the composition");

        run_message(hwnd, &start_message());
        assert!(composition_open());
        run_message(hwnd, &end_message());
        assert!(!composition_open(), "the cancel closes the composition");
        remove_window(hwnd);
    }

    #[test]
    fn candidate_position_scales_caret_dips_to_client_pixels() {
        assert_eq!(candidate_position((100.0, 50.0, 1.0, 20.0), 1.5), (150, 75, 30));
        assert_eq!(candidate_position((10.0, 20.0, 2.0, 16.0), 1.0), (10, 20, 16));
        // A non-positive scale falls back to 1.0.
        assert_eq!(candidate_position((10.0, 20.0, 2.0, 16.0), 0.0), (10, 20, 16));
    }

    #[test]
    fn apply_state_disables_and_re_enables_the_ime_context() {
        let hwnd: HWND = ptr::null_mut();
        // SAFETY: a null HWND is rejected harmlessly by the IMM32 calls.
        unsafe {
            apply_state(hwnd, true, (100.0, 50.0, 1.0, 20.0), 0, 1.5);
            assert_eq!(
                placement_of(hwnd),
                Some(ImePlacement {
                    enabled: true,
                    position: Some((150, 75, 30)),
                })
            );
            apply_state(hwnd, false, (100.0, 50.0, 1.0, 20.0), 0, 1.5);
            assert_eq!(
                placement_of(hwnd),
                Some(ImePlacement {
                    enabled: false,
                    position: None,
                })
            );
            // A password scope keeps the IME disabled even when the core asks for it.
            apply_state(hwnd, true, (100.0, 50.0, 1.0, 20.0), 31, 1.5);
            assert_eq!(
                placement_of(hwnd),
                Some(ImePlacement {
                    enabled: false,
                    position: None,
                })
            );
        }
        assert_eq!(associate_flags(false), 0);
        assert_eq!(associate_flags(true), IACE_DEFAULT);
    }

    /// The core sends the caret with the frames. Another call of `ImmAssociateContextEx` while the IME
    /// is on could end a composition.
    #[test]
    fn a_moved_caret_does_not_associate_the_context_again() {
        let hwnd: HWND = ptr::null_mut();
        // SAFETY: a null HWND is rejected harmlessly by the IMM32 calls.
        let calls = |enabled: bool, x: f64| unsafe {
            let before = ASSOCIATED.get();
            apply_state(hwnd, enabled, (x, 50.0, 1.0, 20.0), 0, 1.0);
            ASSOCIATED.get() - before
        };
        assert_eq!([calls(true, 10.0), calls(true, 20.0), calls(true, 30.0)], [1, 0, 0]);
        assert_eq!(placement_of(hwnd).and_then(|placement| placement.position), Some((30, 50, 20)));
        assert_eq!([calls(false, 0.0), calls(true, 30.0)], [1, 1], "off and on restarts the IME");
        // A new window can get the handle of a dead one, whose last state was "off".
        assert_eq!(calls(false, 0.0), 1);
        remove_window(hwnd);
        assert_eq!(placement_of(hwnd), None);
        assert_eq!(calls(false, 0.0), 1, "the IME of a new window is on");
    }

    thread_local! {
        /// For each [`cancel_in_ime`]: how often a context was associated before, and what the
        /// messages that came back said.
        static CANCELS: RefCell<Vec<(u32, Vec<ImeOutput>)>> = const { RefCell::new(Vec::new()) };
    }

    /// An input method that ends its composition inside of the call, and even commits its text.
    fn answer_at_once(hwnd: HWND) {
        let messages = [composition_message("か", 1), result_message("か"), composition_message("", 0), end_message()];
        let back = messages.map(|message| run_message(hwnd, &message));
        CANCELS.with_borrow_mut(|cancels| cancels.push((ASSOCIATED.get(), back.concat())));
    }

    /// Else no key of the next window would give a `Character`.
    #[test]
    fn a_window_that_goes_ends_its_open_composition() {
        let hwnd = 0x4321 as HWND;
        run_message(hwnd, &start_message());
        run_message(hwnd, &composition_message("か", 1));
        assert!(composition_open());
        remove_window(hwnd);
        assert!(!composition_open());
    }

    /// The client gets its cancel from the core, which then turns the input method off.
    #[test]
    fn off_ends_the_open_composition_of_the_window_once() {
        let (hwnd, other): (HWND, HWND) = (ptr::null_mut(), 0x3002 as HWND);
        CANCEL_ANSWER.set(Some(answer_at_once));
        // SAFETY: a null HWND is rejected harmlessly by the IMM32 calls.
        let apply = |enabled, scope| unsafe { apply_state(hwnd, enabled, (0.0, 0.0, 1.0, 20.0), scope, 1.0) };
        let compose = |hwnd, messages: &[ImeMessage]| {
            for message in messages {
                run_message(hwnd, message);
            }
        };
        let start = || [start_message(), composition_message("か", 1)];
        // A Korean input method shows its text until the result comes.
        let ended = || [start_message(), composition_message("한", 1), end_message()];
        apply(true, 0);
        for (what, messages, enabled, scope) in
            [("off", &start()[..], false, 0), ("a password", &start(), true, 31), ("after the end", &ended(), false, 0)]
        {
            compose(hwnd, messages);
            assert!(composition_open(), "{what}");
            let before = ASSOCIATED.get();
            apply(enabled, scope);
            assert_eq!(CANCELS.take(), [(before, Vec::new())], "{what}: once, before the context goes");
            assert!(!composition_open(), "{what}");
            apply(false, 0);
            assert_eq!(CANCELS.take(), [], "{what}: a second off");
            // An input method that answers later.
            for message in [composition_message("", 0), end_message()] {
                assert_eq!(run_message(hwnd, &message), [], "{what}: {message:?}");
            }
            assert!(!composition_open(), "{what}");
            apply(true, 0);
            assert_eq!(run_message(hwnd, &start_message()), [ImeOutput::Start], "{what}: the next one");
            assert_eq!(run_message(hwnd, &end_message()), [ImeOutput::Cancel], "{what}: the next one");
        }
        // A moved caret, and a composition in another window.
        compose(hwnd, &start());
        apply(true, 0);
        compose(hwnd, &[composition_message("", 0), end_message()]);
        compose(other, &start());
        apply(false, 0);
        assert_eq!(CANCELS.take(), []);
        assert!(composition_open(), "that of the other window");
        CANCEL_ANSWER.set(None);
        remove_window(hwnd);
        remove_window(other);
    }

    #[test]
    fn setcontext_suppresses_system_composition_window_and_keeps_candidate() {
        let both = (ISC_SHOWUICOMPOSITIONWINDOW | ISC_SHOWUICANDIDATEWINDOW) as isize;
        let updated = setcontext_lparam(both) as u32;
        assert_eq!(updated & ISC_SHOWUICOMPOSITIONWINDOW, 0);
        assert_ne!(updated & ISC_SHOWUICANDIDATEWINDOW, 0);
        let none = setcontext_lparam(0) as u32;
        assert_eq!(none & ISC_SHOWUICOMPOSITIONWINDOW, 0);
        assert_ne!(none & ISC_SHOWUICANDIDATEWINDOW, 0);
    }
}

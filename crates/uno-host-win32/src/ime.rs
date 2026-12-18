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
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Input::Ime::{
    ATTR_INPUT, GCS_COMPATTR, GCS_COMPCLAUSE, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC,
    IME_COMPOSITION_STRING, ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext,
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
}

/// Runs `message` through the state kept for `hwnd`, updating the thread-local composition-open
/// flag and returning the outputs. No borrow is held while the caller delivers the events
/// (ADR 0003).
pub fn run_message(hwnd: HWND, message: &ImeMessage) -> Vec<ImeOutput> {
    let (outputs, composing) = WINDOW_STATES.with(|states| {
        let mut states = states.borrow_mut();
        let state = states.entry(hwnd as isize).or_default();
        let outputs = state.on_message(message);
        (outputs, state.is_composing())
    });
    COMPOSITION_OPEN.with(|flag| flag.set(composing));
    outputs
}

/// Drops the IME state kept for `hwnd` (called when the window is destroyed).
pub fn remove_window(hwnd: HWND) {
    WINDOW_STATES.with(|states| {
        states.borrow_mut().remove(&(hwnd as isize));
    });
}

/// Whether a composition is open on the UI thread; key-press `Character` events are suppressed
/// while true (TREE-09).
pub fn composition_open() -> bool {
    COMPOSITION_OPEN.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::Ime::ATTR_TARGET_CONVERTED;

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
}

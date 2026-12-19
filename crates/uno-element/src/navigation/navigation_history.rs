//! `NavigationHistory`: the Frame's back/forward stacks, pending navigation and navigation
//! state serialisation (APP-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationHistory.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/NavigationHelpers.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Navigation/NavigationHistory.mux.cs
//!
//! WinUI splits navigations into a request (`NavigateNew`/`NavigatePrevious`/`NavigateNext`)
//! and a commit (`CommitNavigation`), so a cancelled navigation never changes the stacks. The
//! stacks are `PageStackEntryTrackerCollection` objects so app edits keep the frame consistent
//! (see `page_stack_entry_tracker_collection.rs`).
//!
//! **Navigation state format** (`NavigationHistory.cpp:690-912`, `NavigationHelpers.cpp`):
//! `<version>,<count>[,<currentIndex>,<entry>...]`, every field comma-terminated with the final
//! comma trimmed. An entry is `<typeNameLength>,<typeName>,<parameterType>,<parameter>...,
//! <transitionInfoType>,<transitionInfoState>`, where strings are `<length>,<text>,` (length 0
//! for null; the length counts UTF-16 code units, as `WindowsGetStringLen` and Uno's
//! `string.Length` do, so the format is shared with WinUI and Uno for non-ASCII text) and the parameter type is the WinRT `PropertyType` id. Supported parameters are
//! `string`, `bool`, the integer types, `f64` and `null`; any other type makes
//! `GetNavigationState` fail with `NavigationError::UnsupportedParameter`, as WinUI fails with
//! `ERROR_NAVIGATION_UNSUPPORTED_PARAM_TYPE_FOR_SERIALIZATION`.
//!
//! `SetNavigationState` is a bounded parser (T-07-06): the string is capped at 1 MiB, every
//! length and index is checked against the remaining input, and every entry's type must resolve
//! to a type assignable to `Page` before any page is activated. A malformed, truncated,
//! unknown-type or non-page state returns `NavigationError::InvalidState` and leaves the
//! existing history untouched (the whole state is parsed before anything is applied). No
//! indexing or unwrapping can panic.

use std::cell::RefCell;

use uno_base::Strong;
use uno_meta::metadata_api::{
    PropertyIndex, TypeIndex, is_assignable_from, type_by_name, type_info,
};
use uno_meta::tables::{PROP_FRAME_BACKSTACKDEPTH, TYPE_NAVIGATIONTRANSITIONINFO, TYPE_PAGE};
use uno_props::{DependencyObject, Value};

use crate::activation::activate_type;
use crate::navigation::frame::{FrameData, frame_data};
use crate::navigation::page_stack_entry::PageStackEntry;
use crate::navigation::page_stack_entry_tracker_collection::PageStackEntryTrackerCollection;
use crate::navigation::{NavigationError, NavigationMode};
use crate::simple_transitions::NavigationTransitionInfo;

/// The largest accepted navigation state string (T-07-06).
pub const MAX_NAVIGATION_STATE_BYTES: usize = 1024 * 1024;
/// A sanity bound on the serialized entry count (a valid state cannot exceed the byte cap).
const MAX_ENTRIES: u32 = 100_000;
const VERSION: u32 = 1;

/// `CNavigationHistory` state.
pub(crate) struct NavigationHistory {
    pub(crate) back_stack: Strong<DependencyObject>,
    pub(crate) forward_stack: Strong<DependencyObject>,
    pub(crate) current_entry: Option<Strong<DependencyObject>>,
    pub(crate) pending_entry: Option<Strong<DependencyObject>>,
    pub(crate) navigation_mode: NavigationMode,
    pub(crate) is_navigation_pending: bool,
    pub(crate) is_set_navigation_state_pending: bool,
}

impl NavigationHistory {
    /// `NavigationHistory::Create` (NavigationHistory.cpp:75-108).
    pub(crate) fn new(frame: &Strong<DependencyObject>) -> NavigationHistory {
        NavigationHistory {
            back_stack: PageStackEntryTrackerCollection::create(frame, true),
            forward_stack: PageStackEntryTrackerCollection::create(frame, false),
            current_entry: None,
            pending_entry: None,
            navigation_mode: NavigationMode::New,
            is_navigation_pending: false,
            is_set_navigation_state_pending: false,
        }
    }

    /// `NavigationHistory::ClearNavigationHistory` (NavigationHistory.cpp:52-72): clears the
    /// frame pointers on removed entries, empties both stacks and resets the pending state.
    /// The stacks raise `VectorChanged` to outside observers, so they are cleared with no
    /// `FrameData` borrow held, and the displaced entries drop after the borrow ends (ADR 0003).
    pub(crate) fn clear(data: &RefCell<FrameData>) {
        let (back_stack, forward_stack) = {
            let data = data.borrow();
            (data.history.back_stack.clone(), data.history.forward_stack.clone())
        };
        PageStackEntryTrackerCollection::clear_internal(&back_stack);
        PageStackEntryTrackerCollection::clear_internal(&forward_stack);
        let _displaced = {
            let history = &mut data.borrow_mut().history;
            history.is_navigation_pending = false;
            history.is_set_navigation_state_pending = false;
            history.navigation_mode = NavigationMode::New;
            (history.current_entry.take(), history.pending_entry.take())
        };
    }

    /// `NavigationHistory::NavigatePrevious` (NavigationHistory.cpp:110-129).
    pub(crate) fn navigate_previous(&mut self) -> Result<(), NavigationError> {
        let entry = PageStackEntryTrackerCollection::get_at_end(&self.back_stack)
            .ok_or(NavigationError::CannotGoBack)?;
        self.is_navigation_pending = true;
        self.navigation_mode = NavigationMode::Back;
        self.pending_entry = Some(entry);
        Ok(())
    }

    /// `NavigationHistory::NavigateNext` (NavigationHistory.cpp:131-150).
    pub(crate) fn navigate_next(&mut self) -> Result<(), NavigationError> {
        let entry = PageStackEntryTrackerCollection::get_at_end(&self.forward_stack)
            .ok_or(NavigationError::CannotGoForward)?;
        self.is_navigation_pending = true;
        self.navigation_mode = NavigationMode::Forward;
        self.pending_entry = Some(entry);
        Ok(())
    }

    /// `NavigationHistory::NavigateNew` (NavigationHistory.cpp:152-174).
    pub(crate) fn navigate_new(
        &mut self,
        frame: &Strong<DependencyObject>,
        source_page_type: TypeIndex,
        parameter: Value,
        transition_info: Option<&Strong<DependencyObject>>,
    ) -> Result<(), NavigationError> {
        let entry =
            PageStackEntry::create_in_frame(frame, source_page_type, parameter, transition_info)?;
        self.navigation_mode = NavigationMode::New;
        self.pending_entry = Some(entry);
        self.is_navigation_pending = true;
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Navigation state serialisation
// ---------------------------------------------------------------------------------------------

fn write_uint(buffer: &mut String, value: u32) {
    buffer.push_str(&value.to_string());
    buffer.push(',');
}

/// `NavigationHelpers::WriteHSTRINGToString`: `<length>,<text>,`, or `0,` for null/empty. The
/// length is `WindowsGetStringLen`: UTF-16 code units, not UTF-8 bytes.
fn write_string(buffer: &mut String, text: Option<&str>) {
    match text {
        Some(text) if !text.is_empty() => {
            write_uint(buffer, text.encode_utf16().count() as u32);
            buffer.push_str(text);
            buffer.push(',');
        }
        _ => write_uint(buffer, 0),
    }
}

fn write_parameter(buffer: &mut String, parameter: &Value) -> Result<(), NavigationError> {
    match parameter {
        Value::Null => write_uint(buffer, 0),
        Value::Str(text) => {
            write_uint(buffer, 12);
            write_string(buffer, Some(text));
        }
        Value::Bool(flag) => {
            write_uint(buffer, 11);
            write_string(buffer, Some(if *flag { "true" } else { "false" }));
        }
        Value::I32(value) => {
            write_uint(buffer, 4);
            write_string(buffer, Some(&value.to_string()));
        }
        Value::I64(value) => {
            write_uint(buffer, 6);
            write_string(buffer, Some(&value.to_string()));
        }
        Value::F64(value) => {
            write_uint(buffer, 9);
            write_string(buffer, Some(&value.to_string()));
        }
        Value::Enum(value) => {
            write_uint(buffer, 4);
            write_string(buffer, Some(&value.to_string()));
        }
        _ => return Err(NavigationError::UnsupportedParameter),
    }
    Ok(())
}

fn write_entry(buffer: &mut String, entry: &DependencyObject) -> Result<(), NavigationError> {
    let descriptor = PageStackEntry::descriptor(entry);
    write_string(buffer, Some(&descriptor));
    write_parameter(buffer, &PageStackEntry::parameter(entry))?;
    match PageStackEntry::navigation_transition_info(entry) {
        Some(info) => {
            let name = type_info(info.type_index())
                .map(|info| info.name().to_string())
                .ok_or(NavigationError::InvalidState)?;
            write_string(buffer, Some(&name));
            let state = NavigationTransitionInfo::navigation_state(&info);
            write_string(buffer, if state.is_empty() { None } else { Some(&state) });
        }
        None => write_string(buffer, None),
    }
    Ok(())
}

/// `NavigationHistory::GetNavigationState` (NavigationHistory.cpp:711-818).
pub(crate) fn serialize(frame: &DependencyObject) -> Result<String, NavigationError> {
    let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
    let (back, current, forward) = {
        let data = data.borrow();
        (
            PageStackEntryTrackerCollection::entries(&data.history.back_stack),
            data.history.current_entry.clone(),
            PageStackEntryTrackerCollection::entries(&data.history.forward_stack),
        )
    };

    // `GetNavigationState`: with no current entry the top of the back stack is the current page
    // and is not part of the serialized previous entries (NavigationHistory.cpp:771-778).
    let (previous, current, forward) = match current {
        Some(current) => (back, Some(current), forward),
        None if !back.is_empty() => {
            let mut back = back;
            let current = back.pop();
            (back, current, forward)
        }
        None => (Vec::new(), None, Vec::new()),
    };
    let total = previous.len() + usize::from(current.is_some()) + forward.len();

    let mut buffer = String::new();
    write_uint(&mut buffer, VERSION);
    write_uint(&mut buffer, total as u32);
    if total > 0 {
        write_uint(&mut buffer, previous.len() as u32);
        for entry in previous.iter().chain(current.iter()).chain(forward.iter()) {
            write_entry(&mut buffer, entry)?;
        }
    }
    if buffer.ends_with(',') {
        buffer.pop();
    }
    Ok(buffer)
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    /// Always on a char boundary: it only advances past ASCII commas/digits or whole strings.
    pos: usize,
}

impl Parser<'_> {
    fn read_uint(&mut self) -> Result<u32, NavigationError> {
        if self.pos >= self.bytes.len() {
            return Err(NavigationError::InvalidState);
        }
        let start = self.pos;
        let end = match self.bytes[start..].iter().position(|byte| *byte == b',') {
            Some(offset) => start + offset,
            None => self.bytes.len(),
        };
        if end == start {
            return Err(NavigationError::InvalidState);
        }
        let text =
            std::str::from_utf8(&self.bytes[start..end]).map_err(|_| NavigationError::InvalidState)?;
        if !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(NavigationError::InvalidState);
        }
        let value: u32 = text.parse().map_err(|_| NavigationError::InvalidState)?;
        self.pos = if end < self.bytes.len() { end + 1 } else { end };
        Ok(value)
    }

    fn read_string(&mut self) -> Result<Option<String>, NavigationError> {
        let length = self.read_uint()? as usize;
        if length == 0 {
            return Ok(None);
        }
        // Consume `length` UTF-16 code units; a count that ends inside a surrogate pair or
        // past the end of the input is malformed.
        let rest = &self.text[self.pos..];
        let (mut units, mut byte_len) = (0usize, 0usize);
        for ch in rest.chars() {
            if units >= length {
                break;
            }
            units += ch.len_utf16();
            byte_len += ch.len_utf8();
        }
        if units != length {
            return Err(NavigationError::InvalidState);
        }
        let text = rest[..byte_len].to_string();
        self.pos += byte_len;
        if self.pos < self.bytes.len() {
            if self.bytes[self.pos] != b',' {
                return Err(NavigationError::InvalidState);
            }
            self.pos += 1;
        }
        Ok(Some(text))
    }
}

fn parse_parameter(parser: &mut Parser<'_>) -> Result<Value, NavigationError> {
    let kind = parser.read_uint()?;
    let text = |parser: &mut Parser<'_>| -> Result<String, NavigationError> {
        parser.read_string()?.ok_or(NavigationError::InvalidState)
    };
    match kind {
        0 => Ok(Value::Null),
        1 | 3 | 5 => {
            let value: u32 = text(parser)?.parse().map_err(|_| NavigationError::InvalidState)?;
            Ok(Value::I32(value as i32))
        }
        2 => {
            let value: i16 = text(parser)?.parse().map_err(|_| NavigationError::InvalidState)?;
            Ok(Value::I32(value as i32))
        }
        4 => {
            let value: i32 = text(parser)?.parse().map_err(|_| NavigationError::InvalidState)?;
            Ok(Value::I32(value))
        }
        6 => {
            let value: i64 = text(parser)?.parse().map_err(|_| NavigationError::InvalidState)?;
            Ok(Value::I64(value))
        }
        7 => {
            let value: u64 = text(parser)?.parse().map_err(|_| NavigationError::InvalidState)?;
            Ok(Value::I64(value as i64))
        }
        8 => {
            let value: f32 = text(parser)?.parse().map_err(|_| NavigationError::InvalidState)?;
            Ok(Value::F64(value as f64))
        }
        9 => {
            let value: f64 = text(parser)?.parse().map_err(|_| NavigationError::InvalidState)?;
            Ok(Value::F64(value))
        }
        10 => {
            let value: u32 = text(parser)?.parse().map_err(|_| NavigationError::InvalidState)?;
            Ok(Value::I32(value as i32))
        }
        11 => match text(parser)?.to_ascii_lowercase().as_str() {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(NavigationError::InvalidState),
        },
        12 => {
            let value = parser.read_string()?.unwrap_or_default();
            Ok(Value::Str(value.into()))
        }
        _ => Err(NavigationError::InvalidState),
    }
}

fn parse_transition(parser: &mut Parser<'_>) -> Result<Option<Strong<DependencyObject>>, NavigationError> {
    let Some(type_name) = parser.read_string()? else {
        return Ok(None);
    };
    let type_index = type_by_name(&type_name).ok_or(NavigationError::InvalidState)?;
    if !is_assignable_from(TypeIndex(TYPE_NAVIGATIONTRANSITIONINFO), type_index) {
        return Err(NavigationError::InvalidState);
    }
    let info = if type_index == TypeIndex(TYPE_NAVIGATIONTRANSITIONINFO) {
        NavigationTransitionInfo::create()
    } else {
        activate_type(type_index).map_err(|_| NavigationError::InvalidState)?
    };
    if !is_assignable_from(TypeIndex(TYPE_NAVIGATIONTRANSITIONINFO), info.type_index()) {
        return Err(NavigationError::InvalidState);
    }
    if let Some(state) = parser.read_string()? {
        NavigationTransitionInfo::set_navigation_state(&info, &state);
    }
    Ok(Some(info))
}

fn parse_entry(
    frame: &Strong<DependencyObject>,
    parser: &mut Parser<'_>,
) -> Result<Strong<DependencyObject>, NavigationError> {
    let descriptor = parser.read_string()?.ok_or(NavigationError::InvalidState)?;
    let parameter = parse_parameter(parser)?;
    let transition = parse_transition(parser)?;
    PageStackEntry::create_from_descriptor(frame, &descriptor, parameter, transition.as_ref())
        .map_err(|_| NavigationError::InvalidState)
}

/// `NavigationHistory::SetNavigationState` (NavigationHistory.cpp:832-912): parses `state`,
/// then clears the history and fills the stacks. `suppress_navigate` appends the current entry
/// to the back stack and leaves no current entry (WinUI's `SetNavigationStateWithNavigationControl`
/// clears `Content` in that case).
pub(crate) fn parse_and_apply(
    frame: &Strong<DependencyObject>,
    state: &str,
    suppress_navigate: bool,
) -> Result<(), NavigationError> {
    if state.len() > MAX_NAVIGATION_STATE_BYTES {
        return Err(NavigationError::InvalidState);
    }
    let mut parser = Parser {
        text: state,
        bytes: state.as_bytes(),
        pos: 0,
    };
    let version = parser.read_uint()?;
    if version != VERSION {
        return Err(NavigationError::InvalidState);
    }
    let content_count = parser.read_uint()?;
    if content_count > MAX_ENTRIES {
        return Err(NavigationError::InvalidState);
    }
    let mut back_entries = Vec::new();
    let mut current_entry = None;
    let mut forward_entries = Vec::new();
    if content_count > 0 {
        let content_index = parser.read_uint()?;
        if content_index >= content_count {
            return Err(NavigationError::InvalidState);
        }
        let previous = content_index;
        let next = content_count - previous - 1;
        for _ in 0..previous {
            back_entries.push(parse_entry(frame, &mut parser)?);
        }
        let entry = parse_entry(frame, &mut parser)?;
        if suppress_navigate {
            back_entries.push(entry);
        } else {
            current_entry = Some(entry);
        }
        for _ in 0..next {
            forward_entries.push(parse_entry(frame, &mut parser)?);
        }
    }

    let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
    // No FrameData borrow is held while the stacks notify their observers (ADR 0003).
    NavigationHistory::clear(&data);
    let (back_stack, forward_stack) = {
        let data = data.borrow();
        (data.history.back_stack.clone(), data.history.forward_stack.clone())
    };
    for entry in &back_entries {
        PageStackEntryTrackerCollection::append_internal(&back_stack, entry);
    }
    for entry in &forward_entries {
        PageStackEntryTrackerCollection::append_internal(&forward_stack, entry);
    }
    let _old_current = {
        let mut data = data.borrow_mut();
        data.history.is_set_navigation_state_pending = !suppress_navigate;
        std::mem::replace(&mut data.history.current_entry, current_entry)
    };
    let back_depth = PageStackEntryTrackerCollection::size(&back_stack);
    frame
        .set_value(PropertyIndex(PROP_FRAME_BACKSTACKDEPTH), Value::I32(back_depth as i32))
        .map_err(NavigationError::Property)?;
    Ok(())
}

/// `NavigationHistory::CommitSetNavigationState` (NavigationHistory.cpp:383-421): enables
/// `CanGoBack`/`CanGoForward` and sets the source page types from the current entry.
pub(crate) fn commit_set_navigation_state(
    frame: &Strong<DependencyObject>,
) -> Result<(), NavigationError> {
    let data = frame_data(frame).ok_or(NavigationError::InvalidState)?;
    let (can_go_back, can_go_forward, source_page_type) = {
        let data = data.borrow();
        if !data.history.is_set_navigation_state_pending {
            return Err(NavigationError::InvalidState);
        }
        let back = PageStackEntryTrackerCollection::size(&data.history.back_stack);
        let forward = PageStackEntryTrackerCollection::size(&data.history.forward_stack);
        let source = data
            .history
            .current_entry
            .as_deref()
            .and_then(PageStackEntry::source_page_type);
        (back >= 1, forward >= 1, source)
    };
    frame
        .set_value(PropertyIndex(uno_meta::tables::PROP_FRAME_CANGOBACK), Value::Bool(can_go_back))
        .map_err(NavigationError::Property)?;
    frame
        .set_value(PropertyIndex(uno_meta::tables::PROP_FRAME_CANGOFORWARD), Value::Bool(can_go_forward))
        .map_err(NavigationError::Property)?;
    let mut data = data.borrow_mut();
    if let Some(source) = source_page_type {
        data.source_page_type = Some(source);
        data.current_source_page_type = Some(source);
    }
    data.history.is_set_navigation_state_pending = false;
    Ok(())
}

/// Whether `frame`'s content is a `Page` (used by `GetNavigationState` / `SetNavigationState`
/// to reject a non-page content, as WinUI's `IFCPTR(spIPage)` does).
pub(crate) fn content_page(frame: &DependencyObject) -> Result<Strong<DependencyObject>, NavigationError> {
    match crate::navigation::Frame::content(frame) {
        Value::Object(content) if is_assignable_from(TypeIndex(TYPE_PAGE), content.type_index()) => {
            Ok(content)
        }
        _ => Err(NavigationError::ContentNotAPage),
    }
}

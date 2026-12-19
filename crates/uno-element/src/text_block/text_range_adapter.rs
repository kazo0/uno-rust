//! `TextRangeAdapter`: the `ITextRangeProvider` ranges of a TextBlock's Text pattern (A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/common/textrangeadapter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextRangeAdapter_partial.cpp
//!   uno@2644c82a6f src/Uno.UI/DirectUI/TextRangeAdapter.cs
//! Implements: Microsoft.UI.Xaml.Automation.Provider.ITextRangeProvider
//!
//! A range is an internal object (it borrows `DependencyObject`'s type index) holding its
//! `TextAdapter`, its TextBlock (weakly) and two endpoints. WinUI's endpoints are
//! `CTextPointerWrapper`s into the TextBlock's text container; here they are UTF-16 code-unit
//! offsets into the flattened inline text (`Run` text, `\n` per `LineBreak`), the unit WinUI
//! reports at the pattern boundary. The text model elsewhere stays UTF-8; the conversion
//! happens when a range reads the text. The container has no reserved (element edge) positions,
//! so WinUI's "skip an empty position" retries never trigger and are not ported.
//!
//! Every call re-reads the text and clamps both endpoints to it, because the text can change
//! between calls (T-07-28); a call on a range whose TextBlock is gone fails with
//! `ElementNotAvailable`.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_DEPENDENCYOBJECT;
use uno_props::{ClassVTable, DependencyObject};

use super::automation_text;
use crate::automation::{AutomationError, AutomationResult};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

type Peer = Strong<DependencyObject>;
type R<T> = AutomationResult<T>;

static TEXT_RANGE_ADAPTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// A range's state (`CTextRangeAdapter::m_pTextAdapter`, `m_pTextOwner`, the two pointers).
struct TextRangeData {
    adapter: Peer,
    owner: Weak<DependencyObject>,
    start: usize,
    end: usize,
}

/// One range read for a call: the live owner, its current text and the clamped endpoints.
struct Range {
    adapter: Peer,
    owner: Peer,
    text: Vec<u16>,
    start: usize,
    end: usize,
}

impl Range {
    fn load(range: &DependencyObject) -> R<Range> {
        let (adapter, owner, start, end) = range
            .class_data::<TextRangeData, _>(|data| {
                (data.adapter.clone(), data.owner.clone(), data.start, data.end)
            })
            .ok_or(AutomationError::InvalidArgument)?;
        let owner = owner.upgrade().ok_or(AutomationError::ElementNotAvailable)?;
        let text = automation_text(&owner);
        let end = end.min(text.len());
        let start = start.min(end);
        Ok(Range {
            adapter,
            owner,
            text,
            start,
            end,
        })
    }
}

/// Entry points for TextBlock text ranges; ranges are `Strong<DependencyObject>`.
pub struct TextRangeAdapter;

impl TextRangeAdapter {
    /// `CTextRangeAdapter::Create` (textrangeadapter.cpp:19-39): a range of `owner`'s text
    /// from `start` to `end` (UTF-16 offsets), created by `adapter`.
    pub(super) fn create(adapter: &Peer, owner: &Peer, start: usize, end: usize) -> Peer {
        let range = DependencyObject::with_type(
            TEXT_RANGE_ADAPTER_VTABLE.type_index,
            &TEXT_RANGE_ADAPTER_VTABLE,
        );
        range.set_class_data(TextRangeData {
            adapter: adapter.clone(),
            owner: owner.downgrade(),
            start: start.min(end),
            end,
        });
        range
    }

    /// Whether `object` is a TextBlock text range (`ctl::is<ITextRangeAdapter>`).
    pub fn is_text_range_adapter(object: &DependencyObject) -> bool {
        std::ptr::eq(object.class(), &TEXT_RANGE_ADAPTER_VTABLE)
    }

    /// The range's endpoints as UTF-16 offsets, clamped to the current text.
    pub fn endpoints(range: &Peer) -> R<(usize, usize)> {
        let range = Range::load(range)?;
        Ok((range.start, range.end))
    }

    /// `Clone` (textrangeadapter.cpp:42-63): a new range with the same endpoints.
    pub fn clone(range: &Peer) -> R<Peer> {
        let this = Range::load(range)?;
        Ok(Self::create(&this.adapter, &this.owner, this.start, this.end))
    }

    /// `GetText(maxLength)` (textrangeadapter.cpp:567-597): the range's text. WinUI's core ignores
    /// `maxLength`; the UIA contract (and Uno's TextRangeAdapter.GetText) truncates to it, and a
    /// negative value means no limit.
    pub fn get_text(range: &Peer, max_length: i32) -> R<String> {
        let this = Range::load(range)?;
        let mut slice = &this.text[this.start..this.end];
        if let Ok(max) = usize::try_from(max_length)
            && slice.len() > max
        {
            slice = &slice[..max];
        }
        Ok(String::from_utf16_lossy(slice))
    }
}

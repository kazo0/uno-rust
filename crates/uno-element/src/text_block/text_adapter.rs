//! `TextAdapter`: the `ITextProvider` a `TextBlockAutomationPeer` returns for the Text pattern
//! (A11Y-01, D-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/common/textadapter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextAdapter_partial.cpp
//!   uno@2644c82a6f src/Uno.UI/DirectUI/TextAdapter.cs
//! Implements: Microsoft.UI.Xaml.Automation.Provider.ITextProvider
//!
//! WinUI splits the provider into the core `CTextAdapter` (the logic) and the projection
//! `TextAdapter` (marshalling); both are folded into this file. The adapter is an internal
//! object (no API-model type of its own, so it borrows `DependencyObject`'s type index) whose
//! class carries the `TextProviderFns` table, so `uia_pattern_provider::text` dispatches to it.
//! It holds its TextBlock weakly (`m_pOwnerNoRef`, `InvalidateOwner`): once the TextBlock is
//! gone every call fails with `ElementNotAvailable`.
//!
//! The text container is the TextBlock's flattened inline text (`Run` text, `\n` per
//! `LineBreak`) indexed in UTF-16 code units, WinUI's offset unit at the pattern boundary. The
//! text view is the TextBlock's last `UnicodeText` layout (`CTextBlock::GetTextView`); a block
//! that has not been measured has no view, so its visible ranges and `RangeFromPoint` are empty,
//! as WinUI's are without a view.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_DEPENDENCYOBJECT;
use uno_props::{ClassVTable, DependencyObject};
use uno_types::{Matrix, Point, PointF, RectF};

use super::text_range_adapter::TextRangeAdapter;
use super::{TextBlockData, automation_text, is_text_selection_enabled, padding, selection};
use crate::automation::automation_peer::AutomationPeerData;
use crate::automation::uia_pattern_provider::{PatternProviders, TextProviderFns};
use crate::automation::{
    AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
    PeerList,
};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::ui_element::UIElement;

type Peer = Strong<DependencyObject>;

/// `SupportedTextSelection` values.
pub const SUPPORTED_TEXT_SELECTION_NONE: i64 = 0;
pub const SUPPORTED_TEXT_SELECTION_SINGLE: i64 = 1;

/// `HORIZONTALADJUSTER` (textadapter.cpp:4): the inset from a line's edges at which
/// `GetVisibleRanges` samples its first and last text positions.
const HORIZONTAL_ADJUSTER: f32 = 0.75;

static TEXT_PROVIDER: TextProviderFns = TextProviderFns {
    document_range: TextAdapter::document_range,
    get_selection: TextAdapter::get_selection,
    get_visible_ranges: TextAdapter::get_visible_ranges,
    range_from_child: TextAdapter::range_from_child,
    range_from_point: TextAdapter::range_from_point,
    supported_text_selection: TextAdapter::supported_text_selection,
};

static PATTERNS: PatternProviders = PatternProviders {
    text: Some(&TEXT_PROVIDER),
    ..PatternProviders::NONE
};

static TEXT_ADAPTER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static TEXT_ADAPTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    overrides: Some(&TEXT_ADAPTER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// Entry points for the TextBlock Text pattern provider; providers are
/// `Strong<DependencyObject>`.
pub struct TextAdapter;

impl TextAdapter {
    /// `ActivateAutomationInstance(KnownTypeIndex::TextAdapter, ...)` + `put_Owner`
    /// (TextAdapter_partial.cpp:40-49): a provider for `owner`, held weakly.
    pub(super) fn create(owner: &Peer) -> Peer {
        let adapter =
            DependencyObject::with_type(TEXT_ADAPTER_VTABLE.type_index, &TEXT_ADAPTER_VTABLE);
        adapter.set_class_data(AutomationPeerData {
            owner: Some(owner.downgrade()),
            ..AutomationPeerData::default()
        });
        adapter
    }

    /// Whether `object` is a TextBlock Text pattern provider.
    pub fn is_text_adapter(object: &DependencyObject) -> bool {
        std::ptr::eq(object.class(), &TEXT_ADAPTER_VTABLE)
    }

    /// The owning TextBlock, or `ElementNotAvailable` once it is gone.
    pub fn owner(adapter: &DependencyObject) -> AutomationResult<Peer> {
        AutomationPeer::owner(adapter)
    }

    /// `DocumentRange` (`CTextAdapter::GetDocumentRange`, textadapter.cpp:19-35): the range from
    /// the content start to the content end.
    pub fn document_range(adapter: &Peer) -> AutomationResult<Option<Peer>> {
        let owner = Self::owner(adapter)?;
        let len = automation_text(&owner).len();
        Ok(Some(TextRangeAdapter::create(adapter, &owner, 0, len)))
    }

    /// `SupportedTextSelection` (`CTextAdapter::GetSupportedTextSelection`, textadapter.cpp:
    /// 40-55): `Single` while the TextBlock has a selection manager (`IsTextSelectionEnabled`).
    pub fn supported_text_selection(adapter: &Peer) -> AutomationResult<i64> {
        let owner = Self::owner(adapter)?;
        Ok(if is_text_selection_enabled(&owner) {
            SUPPORTED_TEXT_SELECTION_SINGLE
        } else {
            SUPPORTED_TEXT_SELECTION_NONE
        })
    }

    /// `GetSelection` (`CTextAdapter::GetSelection`, textadapter.cpp:60-96, with
    /// `GetSelectionEndPointers`, :465-547): the one selected range, cut to the document range,
    /// or none without a selection manager.
    pub fn get_selection(adapter: &Peer) -> AutomationResult<PeerList> {
        let owner = Self::owner(adapter)?;
        if !is_text_selection_enabled(&owner) {
            return Ok(Vec::new());
        }
        let len = automation_text(&owner).len();
        let (selection_start, selection_end) = selection(&owner, len);
        // GetSelectionEndPointers: the content start is 0 and the content end is `len`.
        let mut start = selection_start;
        let mut end = selection_end;
        if selection_end <= selection_start {
            end = start;
        }
        if selection_start > len {
            start = len;
        }
        if selection_end > len {
            end = len;
        }
        if end < start {
            std::mem::swap(&mut start, &mut end);
        }
        Ok(vec![TextRangeAdapter::create(adapter, &owner, start, end)])
    }

    /// `GetVisibleRanges` (`CTextAdapter::GetVisibleRanges`, textadapter.cpp:102-222): one range
    /// per laid-out line.
    pub fn get_visible_ranges(adapter: &Peer) -> AutomationResult<PeerList> {
        let owner = Self::owner(adapter)?;
        Ok(visible_line_ranges(&owner)
            .into_iter()
            .map(|(start, end)| TextRangeAdapter::create(adapter, &owner, start, end))
            .collect())
    }

    /// `RangeFromChild` (`CTextAdapter::RangeFromChild`, textadapter.cpp:227-275): for a child
    /// of the TextBlock's peer, the degenerate range at the child's clickable point. The
    /// `InlineUIContainer` branch needs a `PageNode` (RichTextBlock only) and the link branch a
    /// `Hyperlink`, which is not ported.
    pub fn range_from_child(adapter: &Peer, child: &Peer) -> AutomationResult<Option<Peer>> {
        let owner = Self::owner(adapter)?;
        let Some(peer) = FrameworkElementAutomationPeer::from_element(&owner) else {
            return Ok(None);
        };
        if !AutomationPeer::get_children(&peer)?
            .iter()
            .any(|candidate| candidate.ptr_eq(child))
        {
            return Ok(None);
        }
        let point = AutomationPeer::get_clickable_point(child)?;
        Self::range_from_point(adapter, point)
    }

    /// `RangeFromPoint` (`CTextAdapter::RangeFromPoint`, textadapter.cpp:371-405): the degenerate
    /// range at the text position nearest to `point` (window coordinates), or none without a
    /// text view.
    pub fn range_from_point(adapter: &Peer, point: Point) -> AutomationResult<Option<Peer>> {
        let owner = Self::owner(adapter)?;
        let Some(inverse) = invert(&UIElement::transform_to_visual(&owner, None)) else {
            return Ok(None);
        };
        let local = apply(&inverse, point.x, point.y);
        let (left, top, _, _) = padding(&owner);
        let content = PointF {
            x: local.0 as f32 - left,
            y: local.1 as f32 - top,
        };
        let len = automation_text(&owner).len();
        let position = owner
            .class_data::<TextBlockData, _>(|data| {
                data.layout.as_ref().map(|layout| layout.index_at(content))
            })
            .flatten();
        Ok(position.map(|position| {
            let position = position.min(len);
            TextRangeAdapter::create(adapter, &owner, position, position)
        }))
    }
}

/// `ITextView::TextRangeToTextBounds` in the TextBlock's local coordinates (the layout boxes
/// offset by the padding); empty without a text view.
pub(super) fn text_bounds(owner: &DependencyObject, start: usize, end: usize) -> Vec<RectF> {
    let (left, top, _, _) = padding(owner);
    owner
        .class_data::<TextBlockData, _>(|data| {
            data.layout
                .as_ref()
                .map(|layout| layout.range_bounds(start, end))
        })
        .flatten()
        .unwrap_or_default()
        .into_iter()
        .map(|rect| RectF {
            x: rect.x + left,
            y: rect.y + top,
            width: rect.width,
            height: rect.height,
        })
        .collect()
}

/// The `(start, end)` UTF-16 offsets of each visible line (`CTextAdapter::GetVisibleRanges`,
/// textadapter.cpp:102-222): the text bounds of the whole document, empty boxes excluded, each
/// box sampled at its vertical middle, `HORIZONTALADJUSTER` inside its left and right edges
/// (a box narrower than one pixel gives a degenerate range at its left edge), ends swapped for
/// a right-to-left line.
pub(super) fn visible_line_ranges(owner: &DependencyObject) -> Vec<(usize, usize)> {
    let len = automation_text(owner).len();
    owner
        .class_data::<TextBlockData, _>(|data| {
            let Some(layout) = data.layout.as_ref() else {
                return Vec::new();
            };
            layout
                .range_bounds(0, len)
                .into_iter()
                .filter(|rect| rect.width != 0.0 && rect.height != 0.0)
                .map(|rect| {
                    let y = rect.y + rect.height / 2.0;
                    let at = |x: f32| layout.index_at(PointF { x, y }).min(len);
                    let (start, end) = if rect.width < 1.0 {
                        let position = at(rect.x);
                        (position, position)
                    } else {
                        (
                            at(rect.x + HORIZONTAL_ADJUSTER),
                            at(rect.x + rect.width - HORIZONTAL_ADJUSTER),
                        )
                    };
                    (start.min(end), start.max(end))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Maps `(x, y)` through `matrix` (row-vector 3x2, as `transform_to_visual`).
pub(super) fn apply(matrix: &Matrix, x: f64, y: f64) -> (f64, f64) {
    (
        x * matrix.m11 + y * matrix.m21 + matrix.offset_x,
        x * matrix.m12 + y * matrix.m22 + matrix.offset_y,
    )
}

/// The inverse of an affine `matrix` (`ITransformer::ReverseTransform`), or `None` when it is
/// not invertible.
fn invert(matrix: &Matrix) -> Option<Matrix> {
    let determinant = matrix.m11 * matrix.m22 - matrix.m12 * matrix.m21;
    if determinant == 0.0 || !determinant.is_finite() {
        return None;
    }
    let m11 = matrix.m22 / determinant;
    let m12 = -matrix.m12 / determinant;
    let m21 = -matrix.m21 / determinant;
    let m22 = matrix.m11 / determinant;
    Some(Matrix {
        m11,
        m12,
        m21,
        m22,
        offset_x: -(matrix.offset_x * m11 + matrix.offset_y * m21),
        offset_y: -(matrix.offset_x * m12 + matrix.offset_y * m22),
    })
}

//! TextBlock automation tests (CTRL-04, A11Y-01): `TextBlockAutomationPeer` and the Text pattern
//! (`TextAdapter`, `TextRangeAdapter`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextBlockAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/textadapter.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/textrangeadapter.cpp

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::TextBlock;
use uno_element::automation::uia_pattern_provider::{self as uia, text};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::text_block::text_range_adapter::TextRangeAdapter;
use uno_props::{DependencyObject, Value};

type Peer = Strong<DependencyObject>;

fn text_block(text: &str) -> Peer {
    let block = TextBlock::create();
    TextBlock::set_text(&block, Value::Str(Rc::from(text))).expect("Text");
    block
}

fn text_provider(block: &Peer) -> Peer {
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(block).expect("peer");
    AutomationPeer::get_pattern(&peer, uia::PATTERN_TEXT)
        .expect("GetPattern")
        .expect("TextBlock implements the Text pattern")
}

fn document(block: &Peer) -> Peer {
    text::document_range(&text_provider(block))
        .expect("DocumentRange")
        .expect("a document range")
}

/// Tracer: TextBlock -> TextBlockAutomationPeer -> Text pattern -> DocumentRange -> GetText.
#[test]
fn tracer_document_range_get_text_returns_the_text() {
    let block = text_block("hello world");
    let range = document(&block);
    assert_eq!(
        TextRangeAdapter::get_text(&range, -1).expect("GetText"),
        "hello world"
    );
    assert_eq!(TextRangeAdapter::get_text(&range, 5).expect("GetText"), "hello");
    assert_eq!(TextRangeAdapter::endpoints(&range).expect("endpoints"), (0, 11));
}

/// `TextBlockAutomationPeer`: class name `TextBlock`, control type `Text`, the name falls back to
/// the text (`TextBlock::GetPlainText`) and `AutomationProperties.Name` wins over it; the Text
/// provider is created once.
#[test]
fn text_block_peer_reports_text_control_type_and_name() {
    let block = text_block("hello world");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&block).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).unwrap(), "TextBlock");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).unwrap(), 20);
    assert_eq!(AutomationPeer::get_localized_control_type(&peer).unwrap(), "text");
    assert_eq!(AutomationPeer::get_name(&peer).unwrap(), "hello world");
    assert!(AutomationPeer::get_children(&peer).unwrap().is_empty());
    assert!(text_provider(&block).ptr_eq(&text_provider(&block)));
    for other in [uia::PATTERN_INVOKE, uia::PATTERN_VALUE, uia::PATTERN_SCROLL] {
        assert!(AutomationPeer::get_pattern(&peer, other).unwrap().is_none());
    }

    uno_element::automation::automation_properties::set_name(&block, "Greeting").expect("Name");
    assert_eq!(AutomationPeer::get_name(&peer).unwrap(), "Greeting");
}

/// The provider and its ranges hold the TextBlock weakly: once it is gone every call fails with
/// `ElementNotAvailable`.
#[test]
fn text_pattern_calls_fail_once_the_text_block_is_gone() {
    use uno_element::automation::AutomationError;
    let block = text_block("abc");
    let provider = text_provider(&block);
    let range = document(&block);
    drop(block);
    assert_eq!(
        text::document_range(&provider).err(),
        Some(AutomationError::ElementNotAvailable)
    );
    assert_eq!(
        TextRangeAdapter::get_text(&range, -1).err(),
        Some(AutomationError::ElementNotAvailable)
    );
}

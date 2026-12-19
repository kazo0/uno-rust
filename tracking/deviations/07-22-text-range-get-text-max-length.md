kind: behaviour
files: crates/uno-element/src/text_block/text_range_adapter.rs
upstream: winui@14364e6c src/dxaml/xcp/core/text/common/textrangeadapter.cpp:567
reason: CTextRangeAdapter::GetText ignores maxLength and returns the whole range. The UIA ITextRangeProvider::GetText contract truncates to maxLength (-1 for no limit), and Uno's TextRangeAdapter.GetText (uno@2644c82a6f src/Uno.UI/DirectUI/TextRangeAdapter.cs:1031-1065) truncates, so the port truncates to maxLength UTF-16 units and treats any negative value as no limit.
evidence: tracer_document_range_get_text_returns_the_text in crates/uno-element/tests/text_block_automation.rs (GetText(5) of "hello world" is "hello").

kind: behaviour
files: crates/uno-element/src/page.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/Page_Partial.cpp:532
reason: The port paints the Background of a Page from the first record. WinUI sets the flag that allows it in `OnLoaded`, and so paints nothing before `Loaded`. The first frame shows the background either way.
evidence: crates/uno-element/tests/brushes.rs a_page_paints_its_background

kind: behaviour
files: crates/uno-element/src/page.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:2485
reason: The port fills the page's own box, from 0 by 0 to its actual size, as Uno does with its BorderVisual. In WinUI, `UserControlRenderBackground` (BaseContentRenderer.cpp:1246) starts the rectangle at the actual offset, which is the layout offset of the page and holds its margin. This difference is from reading the code. It was not seen in a running WinUI.
evidence: crates/uno-element/tests/brushes.rs a_page_paints_its_background, and uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Page/Page.cs (CreateElementVisual)

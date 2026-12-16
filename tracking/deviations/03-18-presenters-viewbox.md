# Plan 03-18 Viewbox and presenter deviations (D-02)

## Viewbox

`viewbox-stretch` matches the Uno oracle at 1.00/1.25/1.50/1.75 except nine `actual_offset`
x-values at 1.25 where WinUI's f32 arithmetic lands just above a half-device-pixel tie and
Uno's f64 arithmetic lands just below it. The Rust test asserts the WinUI value through
`assert_node_with_offset` (D-02).

The scene's slots are 120x88 and 24x8 at positions that are multiples of 8 so every scale lands
on whole device pixels: `CFrameworkElement::MeasureCore` floors the available size
(`framework.cpp:1544-1567`) while Uno's managed `MeasureOverride` path does not, and a fractional
slot would measure the framework's available-size rounding rather than Viewbox's scaling. The
child remains the plan's fixed 50x20 border.

kind: behaviour
files: crates/uno-element/src/viewbox.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/Viewbox.cpp:76-315
reason: The child visual's scale is stored as a layout transform on the element's visual (a row-vector 3x2 matrix applied by UIElement::sync_visual) instead of WinUI's internal Border + ScaleTransform, so the port has no hidden container element and the layout oracle's child numbers stay identical.
evidence: `viewbox_stretch_matches_oracle` asserts every Viewbox and child node against the oracle and the child's visual transform matrix against ComputeScaleFactor.

kind: behaviour
files: crates/uno-element/src/viewbox.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Viewbox/Viewbox.cs:152-155
reason: Uno sets Viewbox's default HorizontalAlignment/VerticalAlignment to Center under HAS_UNO; the default-value hook reproduces it so the oracle's offsets match.
evidence: `viewbox_stretch_matches_oracle` (offsets of centered Viewboxes at all four scales).

kind: behaviour
files: crates/uno-element/src/viewbox.rs, crates/uno-element/tests/panels_presenters.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/Viewbox.cpp:106-112
reason: At scale 1.25 the centered offset 176 + (120 - 50.4000015f32) / 2 = 210.800003f32 multiplies to 263.500004 device pixels; WinUI's XcpRound (floor(x + 0.5)) rounds to 264 while Uno's f64 path stays at 263.49999 and rounds to 263.
evidence: `viewbox_offset_override` overrides nine 1.25 offsets to the WinUI values: vb_0_1_a (211.2, 34.4), vb_1_1_a (211.2, 146.4), vb_2_1_a (211.2, 258.4), vb_3_1_a (211.2, 370.4), vb_0_0_b (115.2, 18.4), vb_1_0_b (115.2, 130.4), vb_2_0_b (115.2, 242.4), vb_3_0_b (115.2, 354.4), vb_3_2_a (301.6, 336.0) (352 + (120 - 221.600006f32) / 2 = 301.200012f32 -> *1.25 = 376.500015 -> 377 -> 301.6).

## ContentPresenter and ItemsPresenter

`presenters-content` matches the Uno oracle exactly at 1.00/1.25/1.50/1.75 for the ContentPresenter,
string-content and ItemsPresenter nodes, with no D-02 overrides. The ScrollContentPresenter
nodes in the same scene are checked by the Phase 7-adjacent Task 3 tests.

kind: behaviour
files: crates/uno-element/src/content_presenter.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/ContentPresenter.cpp:1156-1200
reason: Non-UIElement content generates a TextBlock child with Text = Content.ToString(); a non-UIElement DependencyObject shows its type name (the edge-probe assumption flagged in the plan). The TextBlock copies HorizontalContentAlignment/VerticalContentAlignment/TextWrapping/MaxLines from the presenter (Uno ContentPresenter.cs:1052-1057); the generated TextBlock is unnamed so the oracle records only the presenter's numbers.
evidence: `content_presenter_string_content_matches_oracle` asserts the presenter's desired size matches the oracle and the generated TextBlock's Text is "Hi" at all four scales.

kind: behaviour
files: crates/uno-element/src/items_presenter.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ItemsControl/ItemsPresenter.cs:190-256
reason: Uno's ItemsPresenter wraps Header/Footer in ContentControls; until Phase 4 templates exist the port hosts them in ContentPresenter children (same single-child layout path). ItemsControl coupling, HeaderTemplate/FooterTemplate and snap points stay Phase 4/Phase 7.
evidence: `items_presenter_header_footer_stacking`, `when_header_height_changed`, `when_footer_height_changed` assert the header/footer hosts, panel stretch and slot positions; `items_presenter_padding_matches_oracle` matches the standalone no-header oracle.

## ScrollContentPresenter

The `scp` and `scp_child` nodes of `presenters-content` match the Uno oracle exactly at all four
scales (desired 100x80, child 300x300 at (0,0,300,300), no overrides).

kind: behaviour
files: crates/uno-element/src/scroll_content_presenter.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollContentPresenter_Partial.cpp:2258-2316; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.Managed.cs:495-507
reason: WinUI computes a negated offset for direct manipulation and Uno applies it to the content visual's AnchorPoint; the port applies the negated offset to the child's arrange rect as the plan's behavior requires. Zoom is fixed at 1.0, there is no ScrollViewer/IScrollInfo owner, and snap points/BringIntoView/scroll input are Phase 7 (LAYT-05).
evidence: `scroll_content_presenter_offset_clamp` asserts the child slot and offset are the negated clamped offsets and that NaN offsets become 0; `scroll_content_presenter_clip` asserts the bounds clip follows CanContentRenderOutsideBounds.

# Plan 03-22 image deviations (D-02)

## Layout

`image-stretch` matches the Uno oracle at 1.00/1.25/1.50/1.75 except the nodes below, where the
Rust test asserts the WinUI value (`winui_override` in `crates/uno-element/tests/image.rs`).

kind: behaviour
files: crates/uno-element/src/image.rs, crates/uno-element/tests/image.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:1544-1567
reason: WinUI's CFrameworkElement::MeasureCore floors the available size to device pixels before MeasureOverride (30 * 1.25 = 37.5 -> 37 -> 29.6); Uno's FrameworkElement.MeasureCore (uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.Layout.cs:301-315) does not. Images measured in the fixed 60x30 slot therefore have desired heights of 29.6 (1.25) and 29.714285 (1.75) in the port and 30.4/30.285715 in Uno (the same rule as 03-21's shapes).
evidence: `image_png_opens_and_matches_oracle` overrides 8 desired sizes (none/fill/uniform/uniformtofill fixed at 1.25 and 1.75).

kind: behaviour
files: crates/uno-element/tests/image.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:2096-2131
reason: image_uniform_auto at 1.75 centres a 48-wide image in a 60-wide slot at x 250: the port (WinUI) rounds the arranged offset 256 once (448 device pixels exactly); Uno rounds the slot origin (437.5 -> 438) and then the offset (448.5 -> 449), giving 256.571.
evidence: `winui_override` entry for image_uniform_auto at 1.75.

kind: behaviour
files: crates/uno-element/src/image.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/imagebrush.cpp:350-367
reason: WinUI's natural size is the image source's layout size (GetLayoutWidth/Height: the decoded pixel size divided by the scale of the resolved resource qualifier). Uno's Skia Image uses the decoded pixel size (CompositionImageSurface.Size, uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionImageSurface.skia.cs:69). The oracle and goldens are Uno's, so the port follows Uno: the 48x36 scale-150 asset lays out at 48x36 DIPs at every scale.
evidence: `image_png_opens_and_matches_oracle` (desired 48x36 for the auto None image at all four scales).

## Rendering

kind: behaviour
files: crates/uno-element/src/image.rs
upstream: uno@2644c82a6f src/Uno.UI/Generated/3.0.0.0/Microsoft.UI.Xaml.Controls/Image.cs:10-31
reason: Image.NineGrid is [NotImplemented("__SKIA__")] in Uno; the port draws WinUI's nine-slice (DrawImageNineSlice with the NineGrid insets in image pixels). A golden region with a NineGrid image is excluded from the Uno comparison.
evidence: `image_nine_grid_keeps_corners` and the images-basic golden exclusion.

kind: behaviour
files: crates/uno-element/src/image.rs, tests/golden/images-basic-100.json, tests/golden/images-basic-150.json
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:1838-1880
reason: An Image whose Stretch overflows its slot (UniformToFill, None) is clipped to the slot by the FrameworkElement layout clip in WinUI and Uno. The port computes the clip flag (LayoutStorage.needs_clip) but no visual applies it yet (awaiting:phase7:layout-clip, shared with Given_ContainerVisual and Given_FlowDirection). The images-basic golden excludes the 5 DIP overflow strip of its UniformToFill WebP image.
evidence: images-basic-{100,150}.json `exclude` entries; `cargo xtask image-diff --all` PASS.

kind: environment
files: tests/golden/images-basic-100.json, tests/golden/images-basic-150.json
upstream: n/a
reason: 4 (100%) and 8 (150%) pixels inside the lossy WebP image differ by 5-14 per channel between the Uno capture (SkiaSharp 4.158.1) and the port (libSkiaSharp 4.159.0); the JPEG, GIF and PNG images decoded and sampled the same way match exactly, so the residual is attributed to the libwebp decoder in the two Skia builds. Within the frozen policy (T=4, F=0.0001): 0.0094% and 0.0084%.
evidence: `cargo xtask image-diff --all` (images-basic-100 differing=4/42440, images-basic-150 differing=8/95490).

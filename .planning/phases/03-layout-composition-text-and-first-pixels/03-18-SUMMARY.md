---
phase: 03-layout-composition-text-and-first-pixels
plan: 18
subsystem: panel-layout
tags: [layout, viewbox, contentpresenter, itemspresenter, scrollcontentpresenter, layout-transform, oracle, d-01, d-02, d-03, d-12, layt-02, t-03-40, t-03-41]

requires:
  - phase: 03
    provides: 03-04 LayoutStorage, UIElement measure/arrange wrappers, FrameworkElement MeasureCore/ArrangeCore, oracle test support
  - phase: 03
    provides: 03-06 update_layout loop, dirty-path invalidation, SizeChanged
  - phase: 03
    provides: 03-09 Border/StackPanel/Canvas layout and shared border/padding helpers
  - phase: 03
    provides: 03-12 element visuals, visual sync and composition frame
  - phase: 03
    provides: 03-16 TextBlock measure/arrange through UnicodeText and committed fonts
  - phase: 02
    provides: UIElement..FrameworkElement object model, API-model property metadata (TYPE_VIEWBOX = 471, TYPE_CONTENTPRESENTER = 259, TYPE_ITEMSPRESENTER = 322, TYPE_SCROLLCONTENTPRESENTER = 425)

provides:
  - uno_element::Viewbox (port of WinUI Viewbox.cpp) with ComputeScaleFactor/MeasureOverride/ArrangeOverride and the zero-size guard (T-03-40)
  - UIElement layout transform on visual sync (layout_transform: Option<[f32; 6]>) applied as the visual transform matrix
  - uno_element::ContentPresenter (ContentPresenter.cpp) with padding, content alignment, and generated TextBlock for non-UIElement content
  - uno_element::ItemsPresenter (Uno ItemsPresenter.cs) header/footer/padding stacking with ContentPresenter header/footer hosts
  - uno_element::ScrollContentPresenter (ScrollContentPresenter_Partial.cpp layout) extent, viewport, clamped offsets and bounds clip (T-03-41)
  - viewbox-stretch and presenters-content oracle scenes at 1.00/1.25/1.50/1.75
  - crates/uno-element/tests/panels_presenters.rs (18 tests)
  - three upstream test inventories (Given_Viewbox, Given_ContentPresenter, Given_ItemsPresenter) dispositioned; tracking/deviations/03-18-presenters-viewbox.md

affects: [03-19, 03-20 brushes (ContentPresenter background/border), 03-23 combined scene, Phase 4 templates (ContentPresenter/ItemsPresenter), Phase 7 scrolling/ItemsControl (LAYT-05, snap points), milestone-two C# projection]

actuals:
  tokens: 57363
  tasks: 3
  commits: 5
  plan_head_before: d45d50d4e652e54fa43f3cf52334a03abe93d442
  plan_head_after: e240a7ab5fa0d2633a330fb6f032a52880fe4d47

tech-stack:
  added: []
  patterns:
    - "Viewbox hosts its Child directly and pushes the computed scale as a layout transform ([sx,0,0,sy,0,0]) onto the child's visual; UIElement::sync_visual widens it into the visual's transform matrix"
    - "ContentPresenter's hosted visual child lives in class data (Content or generated TextBlock); replacing Content leaves/enters the live tree and maintains the weak parent link"
    - "Non-UIElement content converts through Content.ToString() (numbers/bools invariant, a DependencyObject shows its type name) into a generated TextBlock copying alignment/wrapping/max-lines"
    - "ItemsPresenter's header/footer hosts are ContentPresenters until Phase 4 ContentControl templates; set_items_panel mirrors ItemsControl placing the panel between them"
    - "ScrollContentPresenter keeps ScrollData state (viewport, extent f32; requested/computed offsets f64) in the ContentPresenter subclass slot, coerces offsets in VerifyScrollData and applies the negated offset to the child's arrange rect"

key-files:
  created:
    - crates/uno-element/src/viewbox.rs
    - crates/uno-element/src/content_presenter.rs
    - crates/uno-element/src/items_presenter.rs
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/tests/panels_presenters.rs
    - tools/oracles/layout-oracle/Scenes/PresenterScenes.cs
    - tests/oracle/layout/viewbox-stretch@{1.00,1.25,1.50,1.75}.json
    - tests/oracle/layout/presenters-content@{1.00,1.25,1.50,1.75}.json
    - tracking/deviations/03-18-presenters-viewbox.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Viewbox.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsPresenter.cs.json
  modified:
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs

key-decisions:
  - "Viewbox's child scale is a layout transform stored on the child's visual instead of WinUI's internal Border + ScaleTransform; Uno's Center/Center default alignment is reproduced by the default-value hook to match the oracle"
  - "Viewbox oracle slots are multiples of 8 so every scale lands on whole device pixels; nine 1.25 centered-offset ties assert the WinUI f32 value over Uno's f64 oracle (D-02)"
  - "ContentPresenter string content creates a generated TextBlock (Text = Content.ToString(); non-UIElement DependencyObject shows its type name); templates/DataContext/bindings are Phase 4"
  - "ItemsPresenter ports Uno's managed layout; Header/Footer are hosted by ContentPresenter children until Phase 4 ContentControl templates, and HeaderTemplate/FooterTemplate/snap points are deferred"
  - "ScrollContentPresenter applies the negated clamped offset to the child's arrange rect (WinUI computes it for DM, Uno sets Visual.AnchorPoint); scrolling input, ScrollViewer coupling, snap points and BringIntoView are LAYT-05 Phase 7"

patterns-established:
  - "Layout transforms live in ElementRenderState and are widened into the visual transform matrix during visual sync"
  - "ContentPresenter-shaped classes share content hosting, live-tree child maintenance and the border/padding helpers through ContentPresenterData.extra"
  - "Oracle scenes that need internal Uno setup (ItemsPresenter.SetItemsPanel/CreateHeaderAndFooter) use reflection so the scene records the same standalone state ItemsControl produces"

requirements-completed: [LAYT-02]

coverage:
  - id: D1
    description: "Viewbox ports Viewbox.cpp ComputeScaleFactor/MeasureOverride/ArrangeOverride in f32; child visual carries the scale; viewbox-stretch matches the Uno oracle at 100/125/150/175% (nine D-02 offset overrides); zero-size child stays finite (T-03-40); translated Given_Viewbox test passes"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_presenters.rs#viewbox_stretch_matches_oracle, #viewbox_zero_size_child_scale_is_finite, #when_content_should_center_with_min_width"
        status: pass
      - kind: other
        ref: "tests/oracle/layout/viewbox-stretch@{1.00,1.25,1.50,1.75}.json (4 files)"
        status: pass
    human_judgment: false
  - id: D2
    description: "ContentPresenter ports ContentPresenter.cpp layout with Padding and Horizontal/VerticalContentAlignment; non-UIElement content generates a TextBlock; replacing content unloads the old child; presenters-content matches the oracle at four scales; all four Given_ContentPresenter ported tests pass"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_presenters.rs#content_presenter_content_alignment_matches_oracle, #content_presenter_string_content_matches_oracle, #content_presenter_replace_content_unloads_old_child, #when_padding_set_in_size_changed, #when_content_alignment_set_default_alignment_not_overriden, #when_content_aligned_position_and_size"
        status: pass
      - kind: other
        ref: "tests/oracle/layout/presenters-content@{1.00,1.25,1.50,1.75}.json (4 files); Given_ContentPresenter.cs.json no undecided"
        status: pass
    human_judgment: false
  - id: D3
    description: "ItemsPresenter ports Uno header/footer/padding stacking; standalone padding scene matches the oracle; header/footer height-change and stacking tests pass; Given_ItemsPresenter tracker has no undecided"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_presenters.rs#items_presenter_padding_matches_oracle, #items_presenter_header_footer_stacking, #when_vertical_with_padding_only_panel, #when_header_height_changed, #when_footer_height_changed"
        status: pass
      - kind: other
        ref: "Given_ItemsPresenter.cs.json (2 ported, rest awaiting phase4/phase7, no undecided)"
        status: pass
    human_judgment: false
  - id: D4
    description: "ScrollContentPresenter ports extent/viewport/offset/clip layout math; per-axis infinite measure, offset clamp with NaN as 0 (T-03-41), and clip toggle pass; SCP oracle nodes match at four scales"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_presenters.rs#scroll_content_presenter_extent_matches_oracle, #scroll_content_presenter_per_axis_infinite_measure, #scroll_content_presenter_offset_clamp, #scroll_content_presenter_clip"
        status: pass
    human_judgment: false
  - id: D5
    description: "Plan-level gates: workspace tests, clippy -D warnings, stub-gate, core-purity and skia-gate exit 0; port-status --check has only two pre-existing Given_Grid awaiting:03-16 violations from completed plan 03-16 (out of 03-18 scope)"
    requirement: LAYT-02
    verification:
      - kind: other
        ref: "cargo test --workspace --no-fail-fast; cargo clippy --workspace --all-targets -- -D warnings; cargo xtask stub-gate; cargo xtask core-purity; cargo xtask skia-gate (all exit 0)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/test.log: 2 violations, both tracking/upstream-tests/.../Given_Grid.cs.json awaiting:03-16; zero violations for 03-18 files"
        status: fail
    human_judgment: false

duration: 8 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [18]: Viewbox and Presenters Summary

**Viewbox, ContentPresenter, ItemsPresenter and ScrollContentPresenter port their WinUI/Uno layout math, match the committed Uno oracles at 100/125/150/175% (Viewbox with nine documented f32 offset ties), and keep template/scrolling behaviour honestly deferred to Phases 4 and 7**

## Performance

- **Duration:** ~8 min (commit span 18:09–18:15 -0500)
- **Completed:** 2026-12-16
- **Tasks:** 3 (5 commits: Task 1 tracer; Task 2 RED + GREEN; Task 3 RED + GREEN)
- **Files modified:** 24 files (8324 insertions, 13 deletions)

## Accomplishments

- `viewbox.rs` ports `Viewbox.cpp`: `ComputeScaleFactor` (None/Fill/Uniform/UniformToFill x UpOnly/DownOnly/Both with the `IsCloseReal` zero-size guard), `MeasureOverride` measuring the child at infinity, and `ArrangeOverride` recomputing the scale and pushing it onto the child visual through the new `UIElement::layout_transform` slot (`ElementRenderState`), which `sync_visual` widens into the visual's transform matrix. Uno's `HAS_UNO` Center/Center default alignment is reproduced by the default-value hook. `viewbox-stretch` covers every Stretch x StretchDirection over the 50x20 child in 120x88 and 24x8 slots at four scales; nine 1.25 centered offsets assert WinUI's f32 value over Uno's f64 oracle (D-02). `viewbox_zero_size_child_scale_is_finite` covers T-03-40, and the translated `When_ContentShouldCenter_WithMinWidth` checks the concentric on-screen bounds through the visuals' world matrices.
- `content_presenter.rs` ports `ContentPresenter.cpp` measure/arrange: combined border/padding, child measured with the inner available size, desired = child desired + combined, arrange sizing by Horizontal/VerticalContentAlignment (Stretch = available, else desired) and `ComputeAlignmentOffset`. UIElement content is hosted directly; non-UIElement content (string, number, non-UIElement DependencyObject) generates a TextBlock with `Text = Content.ToString()` and copied alignment/wrapping/max-lines; replacing content leaves the old child (Unloaded fires), detaches it and enters the new one. `presenters-content` matches the oracle exactly at all four scales with no D-02 overrides.
- `items_presenter.rs` ports Uno's managed `ItemsPresenter` measure/arrange: header, items panel and footer stacked along the panel's physical orientation (StackPanel/VSWG orientation, default Horizontal), padding offset, panel stretched to leave footer room, footer desired subtracted. Header/Footer are hosted by ContentPresenter children (ContentControl templates are Phase 4); `set_items_panel` mirrors ItemsControl placing the panel between them. Tests cover the standalone padding oracle, header/footer stacking, the Uno padding-only layout numbers and both header/footer height-change tests.
- `scroll_content_presenter.rs` ports the layout methods of `ScrollContentPresenter_Partial.cpp`: per-axis infinite measure when `CanHorizontallyScroll`/`CanVerticallyScroll` (plus the FlowDirection infinite-width branch), extent = child desired, desired clamped to available, `VerifyScrollData`/`CoerceOffset`/`ValidateInputOffset` clamping offsets to `[0, extent - viewport]` with NaN as 0 (T-03-41), the child arranged at the negated offset stretched to at least the final size, and `UpdateClip` toggling an `InsetClip` on the visual unless `CanContentRenderOutsideBounds`. Scrolling input, snap points, ScrollViewer coupling, headers, zoom and BringIntoView are named as LAYT-05/Phase 7 in the header. The `scp`/`scp_child` oracle nodes match at four scales.
- Three Uno test inventories dispositioned: `Given_Viewbox` 1/1 ported; `Given_ContentPresenter` 4 ported, 17 awaiting Phase 4 binding/templates, 1 n/a (native host); `Given_ItemsPresenter` 2 ported, 13 awaiting Phase 4 templates/binding, 2 awaiting Phase 7; no `undecided` entries.

## Task Commits

1. **Task 1 (tracer): Viewbox stretch scaling** - `63c3eca` (feat)
2. **Task 2 RED: ContentPresenter and ItemsPresenter behaviour tests** - `3896c8c` (test; compile-failing on missing types)
3. **Task 2 GREEN: ContentPresenter and ItemsPresenter layout** - `4f36d97` (feat)
4. **Task 3 RED: ScrollContentPresenter layout behaviour tests** - `3503494` (test; compile-failing on missing type)
5. **Task 3 GREEN: ScrollContentPresenter extent, viewport and offsets** - `e240a7a` (feat)

**Plan metadata:** committed separately as `docs(03-18): complete Viewbox and presenters plan`

## Files Created/Modified

- `crates/uno-element/src/viewbox.rs` - Viewbox vtable, scale computation, measure/arrange, child property
- `crates/uno-element/src/content_presenter.rs` - ContentPresenter vtable, content hosting, generated TextBlock, measure/arrange, subclass extra slot
- `crates/uno-element/src/items_presenter.rs` - ItemsPresenter vtable, header/footer hosts, panel stacking, measure/arrange
- `crates/uno-element/src/scroll_content_presenter.rs` - ScrollContentPresenter vtable, scroll state, measure/arrange, offset coercion, clip
- `crates/uno-element/src/ui_element.rs` - `ElementRenderState.layout_transform`, `set_layout_transform`/`layout_transform`, visual matrix application; `visual` takes `&DependencyObject`
- `crates/uno-element/src/composition_target.rs` - closure for `UIElement::visual` signature change
- `crates/uno-element/src/framework_element.rs` - `is_close_real` shared with Viewbox
- `crates/uno-element/src/border.rs` - ContentPresenter/ScrollContentPresenter BorderThickness/Padding and ItemsPresenter Padding branches
- `crates/uno-element/src/{lib,activation}.rs` - exports and sorted VTABLES entries (ContentPresenter 259, ItemsPresenter 322, ScrollContentPresenter 425, Viewbox 471)
- `crates/uno-element/tests/panels_presenters.rs` - 18 tests (oracle, behaviour, translated suites)
- `tools/oracles/layout-oracle/Scenes/PresenterScenes.cs` - ViewboxStretchScene and PresentersContentScene
- `tests/oracle/layout/{viewbox-stretch,presenters-content}@*.json` - eight committed oracle files
- `tracking/deviations/03-18-presenters-viewbox.md`, three upstream-test inventories, `deferred-items.md` (unchanged; pre-existing item applies)

## Decisions Made

- **Layout transform instead of a hidden container:** Viewbox arranges its Child at the unscaled desired size and records the scale as a layout transform on the child's visual; the visual sync turns it into the visual transform matrix. Child layout numbers stay identical to WinUI's internal-Border arrangement.
- **Oracle slots device-pixel aligned:** `viewbox-stretch` uses 120x88 and 24x8 slots at multiples of 8 so every scale lands on whole device pixels; `CFrameworkElement::MeasureCore` floors available size while Uno's managed path does not, so fractional slots would measure framework rounding rather than Viewbox scaling.
- **String content via generated TextBlock:** non-UIElement content is converted with `Content.ToString()` semantics; a non-UIElement DependencyObject shows its type name (the plan's edge-probe assumption).
- **ItemsPresenter header/footer hosts are ContentPresenters:** ContentControl's default template is Phase 4; ContentPresenter gives the same single-child layout path. Uno's standalone ContentControl hosts measure 0 until templated, while the ItemsControl context in the upstream tests measures them, so the stacking test asserts the ItemsControl-context numbers directly.
- **ScrollContentPresenter applies offsets to the child arrange rect:** WinUI computes the negated offset for direct manipulation and Uno applies it to the content visual's `AnchorPoint`; the plan's behaviour asks for the negated offset on the child, which the test asserts.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] ContentPresenter/ScrollContentPresenter/ItemsPresenter border and padding helpers**
- **Found during:** Task 2 (`items_presenter_padding_matches_oracle` failed with desired missing padding)
- **Issue:** `element_padding`/`element_border_thickness` only recognized Border, Grid, RelativePanel and StackPanel, so ContentPresenter/ScrollContentPresenter Padding/BorderThickness and ItemsPresenter Padding were ignored.
- **Fix:** Added `TYPE_CONTENTPRESENTER` (BorderThickness/Padding) and `TYPE_ITEMSPRESENTER` (Padding) branches citing `ContentPresenter.cpp:1279-1291` and Uno `ItemsPresenter.cs`.
- **Files modified:** `crates/uno-element/src/border.rs`
- **Verification:** `items_presenter_padding_matches_oracle`, `items_presenter_header_footer_stacking`, `content_presenter_*` pass.
- **Committed in:** `4f36d97`

**2. [Rule 1 - Bug] `UIElement::visual` signature and iterator call site**
- **Found during:** Task 1 (visual sync call from arrange overrides needs `&DependencyObject`)
- **Issue:** `UIElement::visual` took `&Strong<DependencyObject>`, which a class override's `&DependencyObject` cannot produce; `composition_target` mapped the function item over `&Strong` iterators.
- **Fix:** `UIElement::visual` now takes `&DependencyObject` (deref coercion keeps existing callers); the `map` uses a closure.
- **Files modified:** `crates/uno-element/src/ui_element.rs`, `crates/uno-element/src/composition_target.rs`
- **Verification:** full workspace tests and clippy pass.
- **Committed in:** `63c3eca`

### Plan notes

- `viewbox-stretch` slots are 120x88 / 24x8 (plan text said 120x90 / 30x10); the sizes are documented in the scene and deviation file as a device-pixel-alignment choice.
- `ItemsPresenter` header/footer hosts are ContentPresenters rather than ContentControls until Phase 4 templates; recorded in `tracking/deviations/03-18-presenters-viewbox.md`.
- `when_vertical_with_padding_only_panel` and `items_presenter_header_footer_stacking` translate the upstream layout numbers without the snap-point assertions (Phase 7); the trackers mark the upstream tests `awaiting:phase7:...` while the Rust tests remain as extra coverage.

## TDD Gate Compliance

Plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active. Tasks 2 and 3 (`tdd="true"`) each landed a RED commit whose tests fail to compile on the missing types (`3896c8c`: unresolved `ContentPresenter`/`ItemsPresenter`; `3503494`: unresolved `ScrollContentPresenter`) followed by a GREEN implementation commit (`4f36d97`, `e240a7a`) where all 14 then 18 `panels_presenters` tests pass.

## Issues Encountered

- **Pre-existing `port-status --check` violations (out of scope):** `tracking/upstream-tests/.../Given_Grid.cs.json` still has two `awaiting:03-16:text-measure` entries after 03-16 completed (logged in `deferred-items.md` by 03-17). `port-status --check --test-log target/test.log` reports exactly those two violations and zero for 03-18 files.
- Oracle capture ran against the local Uno checkout (`X:\src\uno` at `2644c82a6f`); `cargo` is not on the default Bash PATH; tests ran with `$HOME/.cargo/bin` prepended and `UNO_SKIA_LIB` pointing at the cached 4.159.0 `libSkiaSharp.dll`.
- A temporary probe scene (`items-header-probe`) was used to confirm Uno's standalone ItemsPresenter header/footer behaviour and removed before the Task 2 commit; no probe JSON is committed.
- The first `viewbox-stretch` capture used 120x90/30x10 slots and exposed `MeasureCore`'s available-size floor difference at 1.25/1.75; the scene was realigned to device-pixel-aligned slots, leaving only nine genuine f32 offset ties at 1.25.

## Known Stubs

None.

## Threat Flags

None — T-03-40 is mitigated by the ported `IsCloseReal(contentSize, 0.0)` guard and `viewbox_zero_size_child_scale_is_finite`; T-03-41 by `coerce_offset`/`validate_input_offset` clamping to `[0, extent - viewport]` with NaN treated as 0 and `scroll_content_presenter_offset_clamp`. No new network, auth, file-access or schema surface.

## User Setup Required

None — oracle JSONs are committed; tests need libSkiaSharp via `tools/fetch-skia.ps1` (`UNO_SKIA_LIB`), same as earlier plans.

## Next Phase Readiness

- All LAYT-02 classes named by the phase are now ported or explicitly dispositioned (WrapGrid remains LAYT-03 in Phase 7).
- Follow-ups: Phase 4 templates/binding bring ContentPresenter's template, ContentControl header/footer hosts and DataContext flow; Phase 7 (LAYT-05) brings ScrollContentPresenter's scrolling input, ScrollViewer coupling, snap points, zoom and BringIntoView; the two stale Given_Grid tracker entries remain for a Grid-suite plan.
- Gates: `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask skia-gate` all exit 0; `port-status --check` has only the two pre-existing Given_Grid violations above.

---

## Self-Check: PASSED

- Created files exist on disk (`viewbox.rs`, `content_presenter.rs`, `items_presenter.rs`, `scroll_content_presenter.rs`, `panels_presenters.rs`, `PresenterScenes.cs`, 8 oracle JSONs, 3 tracker JSONs, `03-18-presenters-viewbox.md`, SUMMARY).
- Commits `63c3eca`, `3896c8c`, `4f36d97`, `3503494`, `e240a7a` are ancestors of HEAD (`git rev-list --count d45d50d..HEAD == 5`).
- Acceptance: `viewbox-stretch@*.json` count 4; `presenters-content@*.json` count 4; `panels_presenters --list` contains `viewbox_stretch_matches_oracle`, `content_alignment`, `string_content`, `replace_content`, `items_presenter_padding`, `scroll_content_presenter_extent`, `scroll_content_presenter_offset_clamp`, `scroll_content_presenter_clip`; tracker JSONs contain no `undecided`; 18 tests passed.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-16*

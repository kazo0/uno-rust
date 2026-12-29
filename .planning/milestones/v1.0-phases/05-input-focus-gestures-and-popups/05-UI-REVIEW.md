# Phase 05 — UI Review

**Audited:** 2026-12-18
**Baseline:** abstract 6-pillar standards (no UI-SPEC.md exists for this phase)
**Screenshots:** not captured (no dev server on localhost:3000/5173/8080; no web frontend — the UI surface is Rust composition code plus the `hello` Win32 sample)
**Interaction captures:** off (`interaction_capture: false`)

---

## Scope Determination — Framework UI Layer, Not a Web Frontend

Phase 05 is a Rust framework phase (`uno-element`, `uno-input`, `uno-host`, `uno-host-win32`, `uno-capi`), so the usual frontend grep targets (`src/**/*.tsx`, CSS, design tokens, `components.json`) do not exist. Unlike Phase 04 (no rendered UI at all, scored N/A), Phase 05 **does** produce rendered visuals that a user can see in `apps/hello`:

- System focus rectangle overlay (`crates/uno-element/src/focus_rect.rs`)
- KeyTip popups for access keys (`crates/uno-element/src/key_tip_manager.rs`)
- ToolTip / Flyout / MenuFlyout / Popup presenters (`tool_tip.rs`, `flyout_presenter.rs`, `flyout_base.rs`, `menu_flyout.rs`)
- Sample IME edit with an underlined composition run (`crates/uno-element/src/sample_edit.rs`)
- Live pointer inspector and IME sample panels in `apps/hello/src/scene.rs`

These are scored below. Items explicitly deferred by D-09/D-11 (default styles, theme transitions, templated presenters, automation peers) are still counted as findings where the user-visible result is affected, with the deferral named.

---

## Pillar Scores

| Pillar | Score | Key Finding |
|--------|-------|-------------|
| 1. Copywriting | 3/4 | Almost no end-user copy; `SampleEdit` has no placeholder or caret affordance, and the 9px pointer inspector line uses raw diagnostic abbreviations. |
| 2. Visuals | 2/4 | Focus rectangle and KeyTips are faithful and well-built, but ToolTip/Flyout/MenuFlyout presenters render with zero chrome (no background, padding, border, shadow), and none of the new visuals has pixel/golden coverage. |
| 3. Color | 3/4 | Disciplined and upstream-cited colours; the KeyTip Light and Default constants are identical hardcoded values and HighContrast/app overrides are not honoured (recorded deviation 05-23). |
| 4. Typography | 3/4 | Three sizes (12, 16, 9) and two families across phase surfaces; the 9px diagnostic text in `hello` is below a legible body size and will wrap/clip in its 208px block. |
| 5. Spacing | 3/4 | Upstream-pinned values (4/8/1/2/20) are consistent; `hello`'s live panels use hardcoded magic positions (100/176/244, 68px stride) and the pointer inspector overlaps the scene's shared-brush owners. |
| 6. Experience Design | 3/4 | Strong interaction coverage (per-input-mode tooltip delays, keyboard-only focus visuals, capture, light dismiss, cursor resolution, XY/Tab/access keys); `SampleEdit` draws no caret and reports the caret rect at the text block's right edge. |

**Overall: 17/24**

---

## Top 3 Priority Fixes

1. **Popup-layer presenters render as bare content** — A `ToolTip.ShowAt` or `Flyout.ShowAt` today shows an unstyled `TextBlock`/content floating over the window with no background or padding; a `MenuFlyout` opens an empty `StackPanel` — user impact: tooltips are unreadable over content and menus look broken. Fix: give the presenters the same constant-based fallback visuals `key_tip_manager.rs` already uses for its seven `KeyTip*` theme values (at minimum `ToolTip`: background, 4/8 padding, 12px font; `FlyoutPresenter`: background + padding; `MenuFlyoutPresenter`: min width/background), recorded as a Phase 6 replacement point in the existing deviation.

2. **No pixel/golden coverage for any Phase 5 visual** — `tests/golden/` has 17 goldens and all are Phase 3 scenes; the focus rectangle (`focus_visuals.rs`), KeyTips (`key_tips.rs`) and popup placement (`flyout.rs`, `tool_tip.rs`) are asserted only on element/visual-tree structure, and only the composition underline has an ink-bounds pixel check (`uno-host-headless/tests/text_input.rs:184`). A regression in overlay colour, thickness, ordering, or popup-root compositing would pass `image-diff --all`. Fix: add headless renders + goldens for (a) keyboard focus on a control (outer black/inner white), (b) an open KeyTip, (c) a tooltip placed at an edge, (d) the composition underline.

3. **`SampleEdit` has no caret and an approximate caret rectangle** — The sample rebuilds inlines as `Run / Underline(Run) / Run` with no insertion-point visual, and `on_caret_rect` (`sample_edit.rs:195-215`) returns the text block's right edge — user impact: the empty edit gives no visible focus/insertion feedback beyond the focus rect, and the IME candidate window is misplaced for any editing that is not at the end of the text (the owner's Japanese IME UAT depends on this). Fix: draw a 1px caret run/overlay at the caret offset, and compute the caret x from the shaped text prefix (`uno-text` line layout) rather than `size.width`; add placeholder copy to the empty edit.

---

## Detailed Findings

### Pillar 1: Copywriting (3/4)

- Framework user-facing copy is limited to KeyTip text, which is the app's `AccessKey` string (`key_tip_manager.rs:413-416`) — correct, not generic.
- `sample_edit.rs` creates an empty `TextBlock` inside a border-less `Border` (`sample_edit.rs:269-281`): no placeholder/hint text, no label inside the control. The `hello` panel adds a label above it (`scene.rs:486` "IME sample edit (click or Tab):"), so the sample is discoverable, but the control itself reads as an empty box.
- `PointerInspector::update_text` (`scene.rs:309-329`) formats `"{device} id=… p=… tilt=(…) L=… R=… M=… barrel=… eraser=…"` at 9px — fine for a diagnostic inspector, but `p=` / `L=` / `R=` / `M=` are unlabelled abbreviations and the string is long for the 208px block.
- No error/validation/empty-state copy exists to audit (framework returns `Result`/status codes, not user strings); no generic "Submit/OK/Cancel" patterns exist.

### Pillar 2: Visuals (2/4)

- **Focus visuals — good.** `focus_rect.rs` builds the WinUI fallback rectangle as a root-owned composition overlay: outer 2px black `0xFF000000`, inner 1px white `0xFFFFFFFF` (`focus_rect.rs:48-96`), margin via `ShrinkRectByThickness`, per-side thickness as four bars (`:286-341`), attached after the content visual and not hit-testable. `should_show` gates on `FocusState::Keyboard`, `UseSystemFocusVisuals`, live/visible/enabled (`:216-224`). Tests assert exact bar geometry and colours (`tests/focus_visuals.rs:180-285`).
- **KeyTips — good, with caveats.** `key_tip_manager.rs:75-134` holds the Light and Default dictionary values with generic.xaml citations: background `#FF767676`, foreground `#FFFFFFFF`, border thickness 1 with transparent brush (`0x00000000`, i.e. an invisible border), padding 4, font size 12, `XamlAutoFontFamily` (resolved to Segoe UI at `uno-text/src/font_details_cache.rs:101,208`). The two dictionaries are identical, so light and dark KeyTips look the same; HighContrast and app overrides are not honoured (recorded deviation `05-23-key-tip-theme-values.md`). Placement modes, offsets, target, RTL and edge clamping are tested (`tests/key_tips.rs:404-567`).
- **Popup-layer presenters — unstyled.** `flyout_presenter.rs:52-76` and `tool_tip.rs:196-229` host `Content` directly with no background, border, padding, corner radius, or shadow; `FlyoutPresenter.IsDefaultShadowEnabled` is stored only (`flyout_presenter.rs:101-118`); `menu_flyout.rs` builds an empty vertical `StackPanel` presenter (`05-20-menu-flyout-presenter.md`). Popups in-window only (D-10, recorded). A tooltip today is a bare text block floating over content.
- **Popup light-dismiss overlay draws no fill** — behaviour is implemented (press on the overlay layer dismisses the topmost popup) but `PopupLightDismissOverlayBackground` is not drawn (recorded `05-19-light-dismiss-overlay-fill.md`); with a non-light-dismiss popup or a `Transient` flyout there is no dimming to signal modality.
- **SampleEdit composition** renders through `Underline(Run(composition))` (`sample_edit.rs:129-149`), verified by an ink-bounds pixel check (`uno-host-headless/tests/text_input.rs:184-227`). No caret visual is drawn.
- **No pixel/golden coverage** for any Phase 5 visual (`tests/golden/` holds only the Phase 3 scenes; `image-diff --all` reports 17 goldens, none for focus/keytip/tooltip/flyout/popup).
- **Sample overlap** — the live pointer inspector (`scene.rs:375-395`: x 100..316, y 176..236, `#E6FFFFFF` background) completely covers the combined scene's two shared-brush owners at `OWNER_BOUNDS` (x 120..292, y 176..216). Live-only (the recolor check runs in deterministic mode), but two scene elements are hidden in the interactive window.

### Pillar 3: Color (3/4)

- Colours are upstream-cited and purposeful: focus rect black/white fallback (`focus_rect.rs:46-51`), KeyTip grey/white (`key_tip_manager.rs:79,98`), popup chrome deferred to Phase 6. No CSS/Tailwind/token system exists yet by design.
- Accent use is disciplined: the only accent colour is the pointer-pressed highlight `#FF1E88E5` in the sample (`scene.rs:396`), used on exactly the three inspector borders while pressed; scene colours (`#FF00897B` shared, `#FFD81B60` recolor) are Phase 3 data. No accent overuse.
- Contrast: `#FF1A1A1A` text on `#E6FFFFFF` panel is strong; `#FFFFFFFF` on `#FF767676` KeyTip is ~4.5:1 (borderline AA for 12px text); `#FF808080` unlabelled boxes on white are decorative.
- Deduction: the seven KeyTip colours are hardcoded constants (`key_tip_manager.rs:76-134`); Light and Default resolve to identical values, and HighContrast/app overrides are ignored (deviation 05-23, Phase 6 replaces them).
- Only solid-colour focus brushes are read; gradient/image brushes fall back to black/white (ponytail comment `focus_rect.rs:119-122`).

### Pillar 4: Typography (3/4)

- Distinct sizes in Phase 5 UI surfaces: 12.0 (KeyTip, `key_tip_manager.rs:102,133`), 16.0 (SampleEdit, `sample_edit.rs:278`), 9.0 (`hello` labels and inspector, `scene.rs:443,401`). Two families: `XamlAutoFontFamily` (→ Segoe UI) and `Noto Sans` (sample). Within the >4 sizes / >2 weights abstract threshold.
- KeyTip uses `XamlAutoFontFamily` as a literal string and the text stack special-cases it to the default family (`uno-text/src/font_details_cache.rs:208`); verified by `tests/key_tips.rs:905`.
- `hello`'s 9px diagnostic text is below a comfortable body size and the pointer line (~70 characters) wraps or clips inside its 208px-wide `TextBlock` (`scene.rs:400-402`); the panel is 60px tall with the text starting at y=32.
- SampleEdit hardcodes `Noto Sans` 16.0 rather than a theme default — acceptable for a feature-gated sample (D-06).

### Pillar 5: Spacing (3/4)

- Upstream spacing values are consistent and cited: KeyTip padding 4, border 1 (`key_tip_manager.rs:83-95`); focus rect thickness 2/1, margin 0 (`focus_rect.rs:79-93`); flyout margin 4px between presenter and target (`tests/flyout.rs:162`); tooltip mouse offset 20px (`tests/tool_tip.rs:311`). No arbitrary `[Npx]`-style values.
- `hello` live panels use hardcoded magic positions: inspector at margin `100,176` with 216x60; IME panel at `100,244` with 216x72; children at `4 + index * 68`, `4,20`, `4,48` (`scene.rs:378-486`). The live window is 320px tall (`main.rs:194-196` adds 80 to the 240px scene), so the IME panel bottom at 316 sits 4px from the window edge — fits, but tight.
- The inspector panel overlaps the two scene owners (see Pillar 2) — a layout collision in the demo, not a framework bug.
- No spacing token/scale system exists yet; spacing is layout-property based (Phase 6 theme).

### Pillar 6: Experience Design (3/4)

- **States:** loading N/A (no async); error handling is thorough at the boundaries (`InputEvent::validate`, C ABI `guard`, `Result`-returning APIs, `catch_unwind` around the window proc); empty state for `SampleEdit` is visually blank (see Pillar 1); disabled handling is covered (`focus_rect.rs:222-223` `AllowFocusWhenDisabled`, `focus_properties`).
- **Interaction feedback:** per-input-mode tooltip timing (mouse 2x, touch 1x, keyboard 2x, 5s duration, 200ms between-show — `05-21-tooltip-hover-time-source.md`), hover time from `HostServices` with 400ms fallback, cursor resolution across 17 shapes notifying only on change (`input_cursor.rs`), pointer capture, light dismiss, Escape closes popups, Tab/Shift+Tab/XY focus, access keys and KeyTips, keyboard accelerators. All covered by named tests (`05-VERIFICATION.md` 145/147).
- **Feedback gaps:** no caret in `SampleEdit`; caret rect is the text block's right edge (`sample_edit.rs:190-215`, ponytail comment) so the IME candidate window is wrong for mid-text editing; no popup open/close transitions (D-11 deferred, recorded); no popup chrome (Pillar 2).
- **Open gates / human checks:** `cargo xtask size` is over budget (4,260,352 vs 4,013,056) — an engineering gate, not a visual defect, but it blocks the phase's cross-cutting success condition; two human checks remain (real touch/pen hardware, Japanese IME typing in `hello`).

---

## Registry Safety

Registry audit skipped — `components.json` does not exist (shadcn not initialized; no third-party registries).

---

## Files Audited

- `crates/uno-element/src/focus_rect.rs`
- `crates/uno-element/src/key_tip_manager.rs`
- `crates/uno-element/src/tool_tip.rs`
- `crates/uno-element/src/flyout_presenter.rs`
- `crates/uno-element/src/flyout_base.rs`
- `crates/uno-element/src/sample_edit.rs`
- `crates/uno-element/src/input_cursor.rs`
- `apps/hello/src/main.rs`, `apps/hello/src/scene.rs`
- `crates/uno-element/tests/focus_visuals.rs`, `key_tips.rs`, `tool_tip.rs`, `flyout.rs`
- `crates/uno-host-headless/tests/text_input.rs`
- `crates/uno-text/src/font_details_cache.rs`
- `tracking/deviations/05-*.md`
- `.planning/phases/05-input-focus-gestures-and-popups/05-CONTEXT.md`, `05-VERIFICATION.md`, `05-REVIEW.md`, `05-REVIEW-DISPOSITION.md`, `05-15-SUMMARY.md`

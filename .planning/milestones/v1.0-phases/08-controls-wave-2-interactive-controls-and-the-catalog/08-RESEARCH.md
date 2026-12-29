# Phase 8: Controls Wave 2 - Interactive Controls and the Catalog - Research

**Researched:** 2026-12-18
**Domain:** Porting WinUI/Uno Tier 2 interactive controls, NavigationView and TabView, the shared text-editing core, the A11Y-02 accessibility pass, and the Skia Desktop control catalog with golden images
**Confidence:** MEDIUM. Upstream inventories, line counts, model gaps and existing seams were checked this session against the pinned sources. The three open gray areas (text input core, A11Y-02 scope, golden references) are recommendations with options, not owner-locked decisions. Repo state at research time predates Phase 6 and Phase 7 execution, so several cited seams do not exist yet.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Catalog app shape (discussed)
- **D-01:** **The catalog is a Rust app in `apps/catalog` on the existing winit/Win32 host, with pages authored as XAML files loaded by the Phase 6 runtime loader** under the embedded Fluent theme. The headless host mounts the same pages for golden images, Phase 9's compiler consumes the same XAML files, and Phase 10 runs the same pages in the browser. No code-built catalog pages. — **Reversibility:** costly — Phase 9's compiled-vs-loader parity (SC1) and Phase 10's Desktop-vs-WASM parity (SC3) are keyed to these XAML files and page structure; moving to another catalog form re-baselines both.
- **D-02:** **The catalog shell is a NavigationView hosting a Frame that navigates to `Page` subclasses** — items per control family, header, and a footer/settings area, following the WinUI Gallery layout. This dogfoods NavigationView (08-08) and Frame/Page navigation (Phase 7 APP-02) in the same app. — **Reversibility:** reversible — the shell is catalog-side and can be swapped without touching controls or the core.
- **D-03:** **Pages show persistent states in markup; transient states are driven by synthetic input.** Pages lay out representative persistent states (checked, disabled, expanded, error, empty, long text) in XAML. The golden-image runner synthesises hover, press and focus through the Phase 5 headless input helper (`window_input`). No catalog-only state-override mode: the page is identical for a human and for a golden capture. — **Reversibility:** reversible — additive test-driver code; a state-override mode could be added later if synthetic input proves insufficient.
- **D-04:** **Theme and text scale are exposed as catalog settings controls wired to host-supplied settings.** The catalog shell's settings area switches Light / Dark / HighContrast and text scale (100% / 150% / 200%). These controls drive the same host-supplied theme, high-contrast and text-scale settings that the Win32 host reads from `UISettings` (Phase 6 D-07 `HostServices`); the golden runner sets the same values programmatically. Makes SC2 demonstrable by hand and by goldens with one mechanism. — **Reversibility:** reversible — settings UI is catalog-side; the host settings slots are append-only `HostServices` additions.

### Carried forward (not re-decided)
- **D-05 [informational]:** WinUI C++ at `winui3/release/1.6-stable` `14364e6c` wins on disagreement except where Phase 5 D-12 says otherwise (gesture recogniser and inertia: Uno is the source of truth); Uno `2644c82a6f` guides; differences go to `tracking/deviations` with citations (Phase 2 D-13, Phase 3 D-02, Phase 7 D-13).
- **D-06 [informational]:** The Fluent theme corpus is Uno's `src/Uno.UI.FluentTheme` embedded in the binary (Phase 6 D-01..D-03); templates use the `TemplateFactory` recipe seam (Phase 4 D-05); the template-contract suite (CTRL-04) is keyed to it.
- **D-07 [informational]:** Popups are in-window only (Phase 5 D-10); the Phase 5 D-06 internal text-input client seam is what `TextBox` implements; clipboard and the `HostServices` OS side-effect slots exist from Phase 6 D-07.
- **D-08 [informational]:** The full WinUI UIA peer model, per-control peers, pattern interfaces, `OnCreateAutomationPeer` lifecycle and raising hooks are Phase 7 (D-04..D-06); the OS UIA host bridge was deferred to Phase 8 (Phase 7 D-05).
- **D-09 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22).
- **D-10 [informational]:** Dependencies are approved as a set per phase (Phase 1 D-13/D-15). No new crate is anticipated for the catalog; anything unanticipated is asked about before adding.
- **D-11 [informational]:** The 74 `awaiting:phase8:*` entries in `tracking/upstream-tests` are the work queue (TextBlock selection / `TextCommandBarFlyout`, Hyperlink, menu/accelerator items, theme-change entries, plus entries naming `Pivot`). Research triages entries that name controls outside the ROADMAP 08-01..08-10 plan list (e.g. `Pivot`, `Hyperlink`) and proposes where they belong; the plan list is not silently widened.

### Claude's Discretion
Not discussed this session — open for research/planning, and owner-confirmed before locking if a decision changes behaviour or adds a contract:
- **Text input core** — source of truth for TextBox/PasswordBox/NumberBox/AutoSuggestBox (WinUI C++ delegates to closed RichEdit; Uno's managed implementation is the likely reference) and whether one shared editing model with a UTF-16 index bridge serves all text controls and TextBlock selection.
- **A11Y-02 scope** — what the OS UIA/Win32 provider bridge delivers versus peer-tree + keyboard-only catalog verification; how high-contrast theme dictionaries and text scale factor are supplied (D-04 fixes only the catalog side).
- **Golden images** — where reference renders come from (`tools/oracles/uno-capture` vs existing baseline), the Light/Dark/HighContrast x text-scale x state matrix, golden file locations, and tolerance policy.
- Crate/module layout for Tier 2 controls within ARCHITECTURE.md's structure; where catalog XAML pages live and how they are embedded; which Uno test files are ported per plan and the plan order inside the phase; how much of the Phase 5-7 partial types is retrofitted per plan versus extended in place.

### Deferred Ideas (OUT OF SCOPE)
None — discussion stayed within phase scope.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| CTRL-02 | Tier 2 basic interactive — Button, HyperlinkButton, ToggleButton, CheckBox, RadioButton, ToggleSwitch, Slider, ProgressBar, ProgressRing, TextBox, PasswordBox, ComboBox, ListBox, ListView/GridView, FlipView, Flyout/MenuFlyout, ContentDialog, CommandBar/AppBarButton, SplitView, Expander, InfoBar, NumberBox, AutoSuggestBox | Upstream inventory and line counts per plan (§Upstream Source Inventory); 40 missing API-model types (§API-model additions); existing Phase 5-7 seams (§Existing seams); shared text-editing model and UTF-16 bridge (§Gray Area A); peer/pattern map (§Automation pattern map) |
| CTRL-03 | NavigationView and TabView | WinUI `controls/dev/NavigationView` (10,751 lines, 42 files) and `TabView` (4,007 lines, 12 files); Uno 11,330 / 4,498 lines; Fluent templates 1,702 / 921 lines; both families are absent from the API model (§API-model additions) |
| A11Y-02 | High-contrast themes, keyboard-only operability, focus visuals, text scaling | Existing `SystemSettingsProvider`/`notify_system_settings_changed`, `HighContrast` theme dictionaries, `uno_text::set_text_scale_factor`, `FocusRect`; missing runtime HC change wiring, system-color defaults and text-scale invalidation; scope vs v2 A11Y-03 (§Gray Area B); catalog keyboard/theme/text-scale pass (§Catalog golden runner) |
</phase_requirements>

## Summary

Phase 8 is the second and larger control wave: 24 Tier 2 controls plus NavigationView and TabView, the shared text-editing core behind four text controls and TextBlock selection, the A11Y-02 accessibility pass, and the first control catalog on Skia Desktop. Almost none of the Tier 2 control behaviour exists yet. The Phase 5-7 partials that do exist are the seams it builds on: `text_input.rs` (the IME client seam), `flyout_base.rs`/`flyout.rs`/`menu_flyout.rs`/`popup.rs` (the popup layer), `items_control.rs` (a non-virtualizing items host), `focus_manager.rs`/`focus_rect.rs`, and `uno-styling`'s `SystemSettingsProvider` + `HighContrast` theme dictionaries.

**Two facts dominate planning.** First, Phase 6 and Phase 7 are planned but not executed at research time: there is no `crates/uno-xaml`, no `crates/uno-theme-fluent`, no `crates/uno-element/src/automation/`, no `page.rs`/`button.rs`/`frame.rs`/`scroll_viewer/` yet, and no Phase 6 or 7 SUMMARY file. Every Phase 8 plan must name the Phase 6/7 artefact it depends on and the catalog (08-10) cannot execute before Phase 6's loader and Fluent corpus and Phase 7's Frame/Page and NavigationView prerequisites land. Second, 40 public types the plan list names are absent from the API model (`ProgressBar`, `ProgressRing`, `NumberBox`, `Expander`, `InfoBar`, the whole `NavigationView` and `TabView` families and their peers/template settings; `TextCommandBarFlyout`, `CommandBarFlyout`, `HyperlinkAutomationPeer`). As in Phase 7, these must go into one API-model batch and single regeneration before control plans fan out, because `overrides.json`, `ids.lock`, `uno-api.json`, `activation.rs` and `lib.rs` collide between parallel worktrees (Phase 7 RESEARCH Pitfall 9).

**Three gray areas are open and research proposes a position for each.** (A) **Text input core:** WinUI's C++ `TextBox` view builds on Window's windowless RichEdit (`ITextServices`), which is closed and Windows-only; Uno's managed implementation is the only portable source of truth, and it already has a control-agnostic `TextViewEditor` over a `(text, selection)` tuple plus a UTF-16 index convention. Recommend one shared Rust editing model with a UTF-16 index bridge, reusing Phase 5's `text_input.rs` seam and its `utf16_floor`, serving TextBox, PasswordBox, NumberBox, AutoSuggestBox and TextBlock selection. (B) **A11Y-02 scope:** REQUIREMENTS.md places platform accessibility bridges (UIA on Win32, ARIA on WASM, …) in **v2** (A11Y-03), while Phase 7 D-05 says the OS UIA host bridge is Phase 8. Recommend A11Y-02 = peer-tree completeness + keyboard-only catalog + high contrast + text scaling, with the OS UIA bridge deferred to v2 A11Y-03 and recorded — this needs owner confirmation because it revises a carried-forward Phase 7 statement. (C) **Golden images:** extend the existing `tools/oracles/uno-capture` + `tests/golden/*.png` + `cargo xtask image-diff --all` pipeline; reference renders come from Uno headless loading the same catalog XAML pages, the tolerance stays `image-diff-policy.toml` (T=4, F=0.0001 CPU), and the state/theme/text-scale matrix is tiered rather than a full cross-product.

**Primary recommendation:** Put one foundation plan first (API-model batch + text-editing core + catalog settings/high-contrast/text-scale host wiring + tracker re-disposition), then the control plans 08-01..08-09 (splitting 08-03, 08-04 and 08-06 where the sizing table shows they exceed one plan), then the catalog plans 08-10a..08-10c. Every control plan ships its peer, `TemplateSettings`, exact part names, `GoToState` call sites, contract JSON and ported tests in the same pass (CTRL-04 gate), as Phase 7's plans do.

## Architectural Responsibility Map

This is a native UI core with its own layers (ARCHITECTURE.md §2-§7), not a web stack.

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Tier 2 control behaviour, template parts, visual states | Core controls (`crates/uno-element`) | Fluent corpus (`uno-theme-fluent`, Phase 6) | One upstream file per Rust file; templates are data from the embedded Uno Fluent corpus (D-06) |
| Shared text-editing model, caret/selection, UTF-16 bridge | Core controls (`uno-element/src/text_editing/`) | Phase 5 `text_input.rs` IME seam, `uno-text` shaping | One model serves TextBox, PasswordBox, NumberBox, AutoSuggestBox and TextBlock selection; IME stays behind the Phase 5 seam |
| Clipboard read/write | Core `Windows.*` subset (`DataPackage`/`Clipboard`, Phase 6) | Host via `HostServices` slot | Phase 6 D-07: core owns the buffer, host supplies the OS side effect |
| Automation peers, patterns, `AutomationProperties` | Core `automation/` (Phase 7) + per-control peer files (Phase 8) | C ABI (generated) | Phase 7 D-04..D-06; Phase 8 adds each control's peer and pattern |
| OS UIA provider bridge (Win32) | Host crate (`uno-host-win32`) | Core peer tree | **v2 A11Y-03** in REQUIREMENTS.md; see Gray Area B — not A11Y-02 |
| High-contrast theme dictionaries, system colors | Styling (`uno-styling` `framework_theming`) | Host `SystemSettingsProvider` | Core never reads OS state; provider supplies `high_contrast` and palette; `notify_system_settings_changed` re-resolves |
| Text scale factor | Text (`uno-text` global) + layout invalidation in `uno-element` | Host/catalog sets the value | `set_text_scale_factor` exists; a notification walk to invalidate text layout is missing |
| Catalog shell, pages, settings UI | App (`apps/catalog`) | Phase 6 loader + Fluent corpus, Phase 7 Frame/Page | D-01..D-04: pages are XAML, shell is NavigationView + Frame, settings drive host settings |
| Catalog golden references | Tool (`tools/oracles/uno-capture`, C# against Uno) | — | Existing TOOL-06 pipeline; extend with catalog scenes and theme/text-scale flags |
| Catalog golden candidates | Headless host (`uno-host-headless`) | Catalog page tree | Same pages, same settings, synthetic input via `window_input` (D-03) |
| Tracker, template contract, stub/size gates | Tool (`tools/xtask`) + test tier | — | Existing CI gates stay green; `image-diff --all` and `port-status --check` extended if needed |

## Standard Stack

No new crates (D-10; matches Phase 7 D-18). Everything uses the workspace pins already in `Cargo.toml`.

### Core
| Component | Version | Purpose | Why |
|-----------|---------|---------|-----|
| Rust stable | 1.100.1 (`rust-toolchain.toml`) | All code | Workspace pin; unchanged |
| `crates/uno-element` | workspace | Home for all Tier 2 controls, text editing, peers, catalog-independent control code | Every control so far lives here (Phase 6 adds `button.rs`, Phase 7 adds `automation/`, `scroll_viewer/`, `frame.rs`, `page.rs`, `selector.rs`); a new `uno-controls` crate would create dependency cycles |
| `crates/uno-styling` | workspace | `SystemSettingsProvider`, `HighContrast` theme dictionaries, `ThemeResource` re-resolution | Existing Phase 4 seam; catalog settings and HC pass extend it, not replace it |
| `crates/uno-text` | workspace | `text_scale_factor`/`set_text_scale_factor`, shaping/layout | Existing; missing a change-notification hook |
| `crates/uno-host-headless` | workspace | Golden candidates, synthetic input (`Finger`/`Mouse`/`Keyboard`/`Pen`), `render_scene` | Existing golden runner and input helper (D-03) |
| `crates/uno-host-win32` | workspace | Live Skia Desktop catalog, `WM_SETTINGCHANGE` HC/theme updates | Existing host; reads `SPI_GETHIGHCONTRAST` + registry palette today |
| `crates/uno-host` | workspace | Append-only `HostServices` vtable | Add slots only if the catalog needs host-owned settings (see Gray Area B) |
| `apps/catalog` | new workspace member | Catalog app (D-01) | Mirrors `apps/hello`; joins `members` in `Cargo.toml` (D-10 approved as part of the phase plan; no new crate dependency) |
| `tools/oracles/uno-capture` | existing C# tool | Reference renders of the catalog pages | Existing TOOL-06 oracle; extend with catalog scenes, `--theme`, `--text-scale` |

### Supporting
| Tool | Purpose | When to Use |
|------|---------|-------------|
| `cargo xtask port-status --capture` / `--check --test-log` | Tracker capture and CI check | Every plan that ports tests |
| `cargo xtask stub-gate`, `core-purity`, `skia-gate` | CI gates | Every plan |
| `cargo run -p api-gen -- check`, `cargo xtask capi-header-check` | API-model drift and regenerated `uno.h` | After the one API-model batch |
| `cargo xtask image-diff --all` | Golden diff | Catalog and control goldens |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `apps/catalog` as a new workspace member | Add catalog into `apps/hello` | `hello` is the size-budget subject (TOOL-05) and must not grow; a separate app keeps the size budget meaningful and matches ARCHITECTURE.md's `apps/catalog/` note |
| Extending `uno-capture` for catalog references | New C# catalog oracle | Duplicates the Uno headless host, committed-font provider and sidecar writer already in `uno-capture` |
| Uno's managed text-editing model | WinUI's `CTextBoxView` over RichEdit | RichEdit is closed, Windows-only and Win32-bound; not portable (see Gray Area A) |
| Shared editing model in `uno-element` | A separate `uno-text-edit` crate | No cycle today, but every consumer is a control in `uno-element`; thin modules inside `uno-element` match the repo's existing `text_input.rs`/`sample_edit.rs` placement |

**Installation:** none (no new external crate). `apps/catalog` is an internal workspace member.

## Package Legitimacy Audit

No external packages are installed in this phase (D-10).

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| *(none)* | — | — | — | — | — | — |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Existing Seams and State at Research Time

The repo at research time is mid-Phase-5 execution (Phase 5 plans 05-28/05-29 committed; STATE says Phase 5 EXECUTING). Phase 6 and 7 are planned but have no SUMMARY files. Verified absences this session:

- No `crates/uno-xaml`, no `crates/uno-theme-fluent` (`ls` fails). No `crates/uno-element/src/automation/`, `page.rs`, `button.rs`, `frame.rs`, `scroll_viewer/` (not in `crates/uno-element/src` listing).
- `crates/uno-element/src` has the Phase 3-5 partials Phase 8 extends: `text_input.rs` (401 lines), `sample_edit.rs` (343), `flyout_base.rs` (1,464), `flyout_base_placement.rs` (1,075), `flyout.rs` (147), `flyout_presenter.rs` (119), `menu_flyout.rs` (139), `popup.rs` (1,366), `tool_tip.rs` (1,615), `tool_tip_service.rs` (1,125), `focus_manager.rs` (2,075), `focus_rect.rs`, `items_control.rs` (971), `control.rs` (414), `content_control.rs` (285), `text_block.rs`.
- `crates/uno-host/src/services.rs` `HostServices` v1 has `request_frame`, `set_cursor`, `set_pointer_capture`, `set_ime_state`, `get_hover_time_ms`; no clipboard or settings slots yet (Phase 6 appends them). `[VERIFIED: crates/uno-host/src/services.rs:41-71]` fields verbatim: `request_frame`, `set_cursor`, `set_pointer_capture`, `set_ime_state`, `get_hover_time_ms`; header says "Clipboard entries are Phase 6 and append then; `size` is what makes that append safe." `[VERIFIED: crates/uno-host/src/services.rs:22-23]`.
- `crates/uno-styling/src/framework_theming.rs` already defines `SystemSettingsProvider` with `base_theme()`, `high_contrast()`, `accent_color()`, `system_color(&str) -> Option<Color>` `[VERIFIED: crates/uno-styling/src/framework_theming.rs:30-43]` and `notify_system_settings_changed()` `[VERIFIED: crates/uno-styling/src/framework_theming.rs:199-201]`; its module doc says "High-contrast palette fidelity beyond key selection stays with A11Y-02 (Phase 8, D-02)." `[VERIFIED: crates/uno-styling/src/framework_theming.rs:18-19]`.
- `crates/uno-styling/src/resource_dictionary.rs` already selects a `HighContrast` `ThemeDictionaries` entry when `high_contrast` is true (`if high_contrast && let Some(theme_dictionary) = find("HighContrast")`).
- `crates/uno-text/src/text_run_properties.rs` has `text_scale_factor()` and `set_text_scale_factor(scale)` with the verbatim body `if scale.is_finite() && scale > 0.0 { TEXT_SCALE_FACTOR.with(|cell| cell.set(scale)); }` `[VERIFIED: crates/uno-text/src/text_run_properties.rs:38-42]`; no invalidation or notification.
- `crates/uno-host-win32/src/host.rs` reads `AppsUseLightTheme`, `SPI_GETHIGHCONTRAST` + 12 `Control Panel\Colors` entries, and DWM `AccentColor` once at startup (`install_platform_system_settings()`); no `WM_SETTINGCHANGE` handler and no text-scale read.
- `crates/uno-host-headless/src/input.rs` exposes `Finger`/`Mouse`/`Pen`/`Keyboard` with `press`, `move_to`, `release`, `tap`, `drag`, `wheel`, `key_down`, `key_up`, `press_key`, `type_text`, `composition_start/update/commit/cancel`; `HeadlessHost` exposes `input`, `set_content`, `run_until_idle`, `pixels`, `write_png`, `services_log`.
- `Cargo.toml` workspace members are `["tools/xtask", "tools/api-gen", "apps/hello", "crates/*"]` `[VERIFIED: Cargo.toml:3]`; adding `apps/catalog` edits this line.
- `image-diff-policy.toml` is frozen: `channel_threshold = 4`, `max_diff_fraction = 0.0001` `[VERIFIED: image-diff-policy.toml:22-23]`; `image-diff-policy-gl.toml` is `channel_threshold = 6`, `max_diff_fraction = 0.0007`.
- `tools/xtask/src/image_diff.rs` `--all` reads only the top level of `tests/golden/` (`std::fs::read_dir(&dir)` filtering `.png`) and requires each golden's sidecar `candidate` path to exist. Sidecars must carry every provenance key and a `fonts[]` array with `file`+`sha256`; extra keys are allowed.

## Upstream Source Inventory and Plan Sizing

Line counts measured this session: WinUI via `git show 14364e6c:<path> | wc -l` (working tree is on 1.8-stable, so only `git show` at the pin is valid — Pitfall 10 from Phase 7); Uno via `wc -l` at HEAD `2644c82a6f`. Counts are approximate: base classes, helpers and peers overlap between families. Template counts are Uno's `src/Uno.UI.FluentTheme/Resources/Priority{01,02,Default}/` XAML.

| Plan | Controls | WinUI source (approx lines) | Uno source (approx lines) | Fluent template lines | Tracker rows targeting it |
|------|----------|------------------------------|---------------------------|-----------------------|---------------------------|
| 08-01 | Button, HyperlinkButton, ToggleButton, CheckBox, RadioButton, ToggleSwitch | ~3,534 (Button 268 + core Button 85 + HyperLinkButton 320 + ToggleButton 437 + CheckBox 309 + RadioButton 851 + ToggleSwitch 1,264) | ~2,700 (Button 203, CheckBox 220, HyperlinkButton 250, RadioButton 642, ToggleButton 383, ToggleSwitch 998) + peers | 2,406 (Button 379, HyperlinkButton 121, ToggleButton 364, CheckBox 618, RadioButton 387, ToggleSwitch 537) | 14 (Button 9, accelerator placement/tooltips 5) |
| 08-02 | Slider, ProgressBar, ProgressRing | 4,990 (Slider 2,815, ProgressBar 498, ProgressRing 1,677) | 4,825 (Slider 2,409, ProgressBar 639, ProgressRing 1,777) | 711 (Slider 442, ProgressBar 215, ProgressRing 54) | 1 (Slider) |
| 08-03 | TextBox, PasswordBox, NumberBox (+ TextBlock selection, `TextCommandBarFlyout`, Hyperlink inline) | ~8,727 (TextBox 4,981, PasswordBox 2,401, NumberBox 1,345) + selection | ~6,746 (TextBox 3,968 across 42 files, PasswordBox 1,003, NumberBox 1,775) + selection (~3,200: TextSelectionManager 1,528, ParsedText 1,674) | 956 (TextBox 347 in Priority02, PasswordBox 201, NumberBox 408) | 16+ (12 text-selection, 2 TextBox, Hyperlink) |
| 08-04 | ListBox, ListView, GridView, FlipView (+ ListViewBase, Selector, Phase 7 MCBP carry-over per D-23) | ~13,734 (ListViewBase 4,771, Selector 5,327, ListBox 1,055, ListView 133, GridView 182, FlipView 2,266) + ~1,500 MCBP Interaction/StickyHeaders/ICTCP | ~9,569 (ListViewBase 7,530, ListBox 34, ListView 97, GridView 88, FlipView 1,820) | 1,195 (ListViewItem 698, GridViewItem 161, FlipView 336) | 0 direct |
| 08-05 | ComboBox, AutoSuggestBox | 11,134 (ComboBox 7,362, AutoSuggestBox 3,772) | 5,632 (ComboBox 4,693, AutoSuggestBox 939) | 1,113 (ComboBox 815, AutoSuggestBox 298) | 2 (ComboBox) |
| 08-06 | Flyout, MenuFlyout, ContentDialog | ~9,139 (Flyout/FlyoutBase 4,717 partly done in Phase 5, MenuFlyout 744, MenuFlyoutItem 1,122, ContentDialog 2,556) | ~10,943 (Flyout 2,918, MenuFlyout 6,566, ContentDialog 1,459) | 1,368 (FlyoutPresenter 51, MenuFlyout 1,050 in Priority02, ContentDialog 267) | 5 (MenuFlyoutItem 3, ContentDialog 2) |
| 08-07 | CommandBar, AppBarButton, SplitView, Expander, InfoBar | 8,553 (CommandBar 4,666, AppBarButton 979, SplitView 1,707, Expander 487, InfoBar 714) | 11,446 (CommandBar 3,952, AppBar 4,863, SplitView 939, Expander 629, InfoBar 1,063) | 3,239 (CommandBar 1,162, AppBarButton+Separator 437, SplitView 730, Expander 627, InfoBar 283) | 4 (CommandBar/AppBarButton) |
| 08-08 | NavigationView | 10,751 (42 files) | 11,330 (37 files) | 1,702 (NavigationView.xaml 607 + themeresources 1,095) | 2 |
| 08-09 | TabView | 4,007 (12 files) | 4,498 (20 files) | 921 (TabView.xaml 650 + themeresources 271) | 0 |
| 08-10 | Catalog app, pages, settings, golden runner, HC/keyboard/text-scale pass | n/a (app code) | n/a | n/a | 6 (Given_ResourceDictionary high-contrast system resources) |

**Sizing notes.** 08-03, 08-04, 08-06, 08-07, 08-08 and 08-10 each exceed the ~4-6k-line scale where a single plan completed cleanly in Phases 3-4; split them along their natural seams (e.g. 08-03a editing model + TextBox, 08-03b PasswordBox + NumberBox, 08-03c TextBlock selection/TextCommandBarFlyout/Hyperlink; 08-04a ListBox/ListViewBase + ListView/GridView, 08-04b FlipView + grouping/Phase 7 carry-over; 08-06a Flyout/MenuFlyout items, 08-06b ContentDialog; 08-07a CommandBar/AppBarButton, 08-07b SplitView/Expander/InfoBar; 08-10a catalog shell/settings/pages, 08-10b golden runner + references, 08-10c keyboard/theme/text-scale/a11y pass + CI). Phase 7 split its 9 ROADMAP plans into 41; the same pattern is expected here. Plan splitting is discretion unless the owner fixes the numbering.

**Upstream test files to capture** (`port-status --capture`) per plan, all at `X:/src/uno` `2644c82a6f`:
- 08-01: `Controls/Given_Button.cs`, `Given_CheckBox.cs`, `Given_RadioButton.cs`, `Given_RadioButton.Pointer.cs`, `Given_ToggleSwitch.cs`, `HyperlinkButtonTests/Given_HyperlinkButton.cs`, `Automation/Given_AccessibleButton.cs`, `Given_AccessibleCheckBox.cs`
- 08-02: `Controls/Given_Slider.cs`, `Given_Slider.ThumbAtMaximum_12401.cs`, `Given_ProgressBar.cs`, `Given_ProgressBar.uno.cs`, `Given_ProgressRing.cs`, `Automation/Given_AccessibleSlider.cs`
- 08-03: `Controls/Given_TextBox.cs`, `Given_TextBox.skia.cs`, `Given_TextBox.ContextFlyout.cs`, `Given_TextBox_TextCopies.skia.cs`, `Given_PasswordBox.cs`, `Given_PasswordBox.skia.cs`, `Given_NumberBox.cs`, `Given_NumberBox_UITest.cs`, `Automation/Given_AccessibleTextBox.cs`, `Given_TextBlock.cs` (selection rows), `Given_TextBlock_ShapingCache.skia.cs`
- 08-04: `Controls/Given_ListBox.cs`, `Given_ListViewBase.cs`, `Given_ListViewBase_Items.cs`, `Given_ListViewBase.Measure.cs`, `Given_ListViewBaseItem.cs`, `Given_GridView_Items.cs`, `Given_FlipView.cs`, `Automation/Given_AccessibleListView.cs`, `Given_ListViewBaseAutomationPeer.cs`
- 08-05: `Controls/Given_ComboBox.cs`, `Given_AutoSuggestBox.cs`, `Automation/Given_AccessibleComboBox.cs`
- 08-06: `Controls/Given_Flyout.cs`, `Given_Flyout_PropertyPropagation.cs`, `Given_MenuFlyout.cs`, `Given_ContentDialog.cs`, `Given_CommandBarFlyout.cs`
- 08-07: `Controls/Given_CommandBar.cs`, `Given_AppBarButton.cs`, `Given_SplitView.cs`, `Given_Expander.cs`, `Given_InfoBar.cs`
- 08-08: `Controls/Given_NavigationView.cs`, `Given_NavigationView.uno.cs`, `Given_FocusManager.cs` (NavigationView rows)
- 08-09: `Controls/Given_TabView.cs`
- 08-10: `Given_ResourceDictionary.cs` (high-contrast rows), `Given_ElementTheme.cs` (theme-flip rows), `Given_FrameworkElement_FocusVisuals.cs`, `Uno/UI/Xaml/Controls/Given_SystemFocusVisual.cs`

## API-model additions (one batch, one regeneration)

Exact presence was checked against `api/model/uno-api.json` (989 types) this session. Present already: Button, HyperlinkButton, ToggleButton, CheckBox, RadioButton, ToggleSwitch, Slider, TextBox, PasswordBox, AutoSuggestBox, ComboBox, ListBox, ListView, GridView, FlipView, Flyout, MenuFlyout, MenuFlyoutItem, MenuFlyoutSubItem, MenuFlyoutSeparator, ToggleMenuFlyoutItem, ContentDialog, CommandBar, AppBarButton, AppBarToggleButton, AppBarSeparator, SplitView, ListBoxItem, ListViewItem, GridViewItem, FlipViewItem, ComboBoxItem, RangeBase, RepeatButton, Selector, ListViewBase, `Documents.Hyperlink`, `Documents.HyperlinkClickEventArgs`. Missing (40+ types):

| Plan | Missing public types to `add_type` |
|------|-------------------------------------|
| 08-02 | `ProgressBar`, `ProgressRing`, `ProgressBarTemplateSettings`, `ProgressRingTemplateSettings`, `ProgressBarAutomationPeer`, `ProgressRingAutomationPeer` |
| 08-03 | `NumberBox`, `NumberBoxValueChangedEventArgs`, `NumberBoxSpinButtonPlacementMode`, `NumberBoxValidationMode`, `NumberBoxAutomationPeer`, `TextCommandBarFlyout`, `CommandBarFlyout`, `HyperlinkAutomationPeer` |
| 08-06 | `RadioMenuFlyoutItem` |
| 08-07 | `Expander`, `ExpanderTemplateSettings`, `ExpandDirection`, `ExpanderExpandingEventArgs`, `ExpanderCollapsedEventArgs`, `ExpanderAutomationPeer`, `InfoBar`, `InfoBarSeverity`, `InfoBarCloseReason`, `InfoBarClosedEventArgs`, `InfoBarClosingEventArgs`, `InfoBarTemplateSettings`, `InfoBarPanel`, `InfoBarAutomationPeer`, `SplitViewLightDismissAutomationPeer` |
| 08-08 | `NavigationView`, `NavigationViewItem`, `NavigationViewItemBase`, `NavigationViewItemHeader`, `NavigationViewItemSeparator`, `NavigationViewItemPresenter`, `NavigationViewItemPresenterTemplateSettings`, `NavigationViewTemplateSettings`, `NavigationViewDisplayMode`, `NavigationViewBackButtonVisible`, `NavigationViewPaneDisplayMode`, `NavigationViewSelectionFollowsFocus`, `NavigationViewShoulderNavigationEnabled`, `NavigationViewOverflowLabelMode`, `NavigationViewDisplayModeChangedEventArgs`, `NavigationViewSelectionChangedEventArgs`, `NavigationViewItemInvokedEventArgs`, `NavigationViewPaneClosingEventArgs`, `NavigationViewBackRequestedEventArgs`, `NavigationViewItemExpandingEventArgs`, `NavigationViewItemCollapsedEventArgs`, `NavigationViewAutomationPeer`, `NavigationViewItemAutomationPeer` |
| 08-09 | `TabView`, `TabViewItem`, `TabViewListView`, `TabViewItemTemplateSettings`, `TabViewWidthMode`, `TabViewCloseButtonOverlayMode`, `TabViewTabCloseRequestedEventArgs`, `TabViewTabDroppedOutsideEventArgs`, `TabViewTabDragStartingEventArgs`, `TabViewTabDragCompletedEventArgs`, `TabViewTabTearOutWindowRequestedEventArgs`, `TabViewTabTearOutRequestedEventArgs`, `TabViewExternalTornOutTabsDroppingEventArgs`, `TabViewExternalTornOutTabsDroppedEventArgs`, `TabViewAutomationPeer`, `TabViewItemAutomationPeer` |
| Out-of-plan (owner decision) | `Pivot`, `PivotItem`, `MenuBar`, `MenuBarItem` (Tier 3/v2, not in plan list) |

Sources for the `add_type` patches: `src/controls/dev/{ProgressBar,ProgressRing,NumberBox,Expander,InfoBar,NavigationView,TabView}/*.idl` at `14364e6c` (public `runtimeclass`/`enum` declarations listed above), plus `microsoft.ui.xaml.controls.controls.idl` for `TextCommandBarFlyout`/`CommandBarFlyout`/`RadioMenuFlyoutItem` and `dxaml/lib/*_AutomationPeer_Partial.h` for peer members. Same rule as Phase 7: transcribe each patch from the IDL at the pin with a `reason`, and note that XamlOM does not cover `controls/dev`.

## Architecture Patterns

### System Architecture Diagram

```
  apps/catalog (Rust app, winit/Win32 host + headless)
     │  loads pages/*.xaml through uno-xaml (Phase 6)
     │  shell = NavigationView + Frame -> Page (Phase 7/08)
     ▼
  Settings UI ──> SystemSettingsProvider (base theme, high_contrast, palette)
     │            uno_text::set_text_scale_factor(scale)
     │            notify_system_settings_changed() + [new] notify_text_scale_changed()
     ▼
  Application resources (embedded Uno Fluent corpus, Phase 6)
     │  ThemeDictionaries: Default / Light / Dark / HighContrast
     ▼
  Page tree ── Style/ControlTemplate ──> Tier 2 control (uno-element)
     │                                   │
     │  TemplateFactory recipe           ├─ TemplateSettings (read-only DPs)
     │                                   ├─ GetTemplateChild + GoToState (Normal/PointerOver/Pressed/Disabled/Checked/Focused)
     │                                   ├─ keyboard/pointer/focus behaviour (Phase 5 seams)
     │                                   └─ OnCreateAutomationPeer -> peer + pattern (Phase 7 base, Phase 8 per control)
     ▼
  Text controls (TextBox/PasswordBox/NumberBox/AutoSuggestBox) + TextBlock selection
     └─ shared TextEditModel { text, selection(UTF-16), caret, composition }
          ├─ TextInputClient seam (Phase 5 text_input.rs) <- IME composition from window_input
          ├─ Clipboard buffer (Phase 6 APP-05) -> HostServices OS slot
          └─ caret/selection rendering through TextBlock layout (uno-text)

  Golden pipeline
    tools/oracles/uno-capture (C# Uno headless, same XAML pages)
        --theme light|dark|highcontrast --text-scale 1.0|1.5|2.0 --state ...
        -> tests/golden/catalog-<page>-<theme>-ts<pct>-<dpi>.png + .json sidecar
    cargo test -p catalog --test goldens   (Rust headless, same pages, window_input for transient states)
        -> target/golden-candidates/<same stem>.png
    cargo xtask image-diff --all           (policy: T=4, F=0.0001 CPU)
```

### Recommended Module Structure (inside `crates/uno-element/src`)

Existing convention: flat files for single controls, directories for families that span many upstream files (`shapes/`, `access_keys/`, `namescope/`, `xy_focus/`). Phase 7 adds `automation/`, `scroll_viewer/`, `modern_collection_base_panel/`, `repeater/`. Phase 8 follows the same shape, one upstream file per Rust file:

```
buttons/                 # button.rs extends 06-09; hyperlink_button.rs, toggle_button.rs,
                         # check_box.rs, radio_button.rs, toggle_switch.rs (+ peers in automation/peers/)
range/                   # range_base.rs/thumb.rs/repeat_button.rs come from 07-16;
                         # slider.rs, progress_bar.rs, progress_ring.rs
text_editing/            # mod.rs (TextEditModel, selection, UTF-16<->UTF-8 bridge),
                         # text_box.rs, password_box.rs, number_box.rs, auto_suggest_box.rs,
                         # text_selection.rs (TextBlock TextSelectionManager),
                         # text_command_bar_flyout.rs
selectors/               # list_box.rs, list_view.rs, grid_view.rs, flip_view.rs
                         # (+ list_view_base/selector from 06-10/07-07; list items)
flyouts/                 # extend existing flyout_base.rs/flyout.rs/menu_flyout.rs/flyout_presenter.rs
                         # in place; add menu_flyout_item.rs, menu_flyout_presenter.rs,
                         # menu_flyout_sub_item.rs, toggle_menu_flyout_item.rs,
                         # radio_menu_flyout_item.rs, content_dialog.rs
commands/                # command_bar.rs, app_bar_button.rs, app_bar_toggle_button.rs,
                         # app_bar_separator.rs
layout_controls/         # split_view.rs, expander.rs, info_bar.rs
navigation/              # navigation_view.rs, navigation_view_item.rs,
                         # navigation_view_item_presenter.rs, navigation_view_template_settings.rs
tabs/                    # tab_view.rs, tab_view_item.rs, tab_view_list_view.rs
automation/peers/        # one peer per control (Phase 7's automation/ directory holds the base)
```

`apps/catalog/`:
```
apps/catalog/
├── Cargo.toml            # joins workspace members in Cargo.toml
├── build.rs              # embeds pages/*.xaml as a static table (same pattern as uno-theme-fluent)
├── pages/                # one XAML file per control family page (D-01)
├── src/
│   ├── main.rs           # winit/Win32 run + headless mode + CLI flags
│   ├── shell.rs          # NavigationView + Frame + settings area (D-02, D-04)
│   ├── settings.rs       # SystemSettingsProvider + text scale wiring
│   └── pages.rs          # Page subclass registry / loader glue
└── tests/
    ├── catalog_pages.rs  # every page loads, template contract, keyboard-only walk
    ├── catalog_a11y.rs   # high contrast, theme flip, text scale clipping/invisible checks
    └── goldens_catalog.rs# headless candidates via render_scene + window_input
```

### Pattern 1: Catalog shell, pages, settings (D-01..D-04)

**What:** `apps/catalog` is a Rust app on the existing hosts. The shell is a `NavigationView` hosting a `Frame`; each item navigates to a `Page` loaded from an embedded XAML file through the Phase 6 `uno-xaml` loader under the embedded Uno Fluent corpus. The settings area switches Light/Dark/HighContrast and text scale 100/150/200%. Pages show persistent states in XAML; transient states are driven by synthetic input in the golden runner.

**How:** `build.rs` walks `pages/*.xaml`, embeds each with `include_str!`-equivalent generated static strings and a path→content table (the same approach as Phase 6 D-03). A small `AssetLoader` (or the `uno-xaml` loader's source hook) resolves `ms-appx:///catalog/pages/...`. Each page's root is a `Page` (or a subclass) registered in activation/metadata so `Frame.Navigate` can activate it by `TypeName` (Phase 7 D-05/Pattern 5 precedent: `TypeName` kept as `Option<TypeIndex>`, activated through `activation::activate_type`). Settings controls install a catalog-owned `SystemSettingsProvider` (D-04) and call `notify_system_settings_changed()`; text scale calls `uno_text::set_text_scale_factor(scale)` plus a new invalidation walk (see Gray Area B). The headless golden runner mounts the same pages via `HeadlessHost` and sets the same values programmatically.

**When:** 08-10 after NavigationView (08-08), Frame/Page (Phase 7 07-05), loader + Fluent corpus (Phase 6 06-09/06-10), and every control plan's pages exist. The catalog build must not be a source of new control behaviour: if a page needs a workaround, the control is incomplete.

**Risk:** D-01 makes the page XAML files the single input for Phase 9's compiler parity and Phase 10's Desktop-vs-WASM parity. Any catalog-only XAML construct (custom markup extension, code-behind event wiring) must be supported by the Phase 6 loader and later the Phase 9 compiler. Keep pages to plain WinUI XAML + `{Binding}`/`ThemeResource`/`StaticResource` that the loader supports; event handling for interactive demo behaviour uses the same mechanisms the loader supports in Phase 8 (or no code-behind at all — static demo states are the requirement, D-03).

### Pattern 2: Shared text-editing model with a UTF-16 index bridge (Gray Area A)

**What:** One `TextEditModel` in `text_editing/mod.rs` owns `text: String` (UTF-8 storage), `selection: (u32, u32)` and `caret: u32` in UTF-16 code units, `composition: String`, and undo/IME state. `TextBox`, `PasswordBox`, `NumberBox` (which wraps a `TextBox` in Uno), `AutoSuggestBox` (which wraps a `TextBox` + suggestion list) and `TextBlock` selection all use it. Phase 5's `text_input.rs` already fixes the convention: "Text crosses the seam as UTF-8 (`&str`); every caret and clause position is a UTF-16 code-unit offset into that text, matching IMM32 and WinUI text positions... an offset that falls inside a surrogate pair is moved to the pair's start (`utf16_floor`)." `[VERIFIED: crates/uno-element/src/text_input.rs:16-19]`.

**Why Uno is the source of truth:** WinUI's `CTextBoxView` is built on the windowless RichEdit control (`winui@14364e6c src/dxaml/xcp/core/native/text/Controls/TextBoxView.h:62` — "This element builds off of Window's ITextServices, the windowless RichEdit control."). That is closed and Windows-only, so it cannot be ported. Uno's managed implementation has a control-agnostic editor: `TextViewEditor` is "Shared, control-agnostic keyboard navigation and edit logic for the Skia text-editing engine. It operates purely on a working (text, selection) tuple plus the hosting control's `ITextViewEditorHost`, so it can be driven by both `TextBox` and `RichEditBox`" `[VERIFIED: X:/src/uno src/Uno.UI/UI/Xaml/Controls/TextBox/TextViewEditor.cs:12-15]`. Uno's `TextBoxView` renders through an internal `TextBlock`, and `ImeSessionCoordinator` routes IME events to the active control; `PasswordBox` is a separate class on the same `ITextBoxViewHost` pattern. Selection indices in Uno are C# `int` = UTF-16 code units, so the Rust model must keep all public indices in UTF-16 and convert only at the UTF-8 storage boundary.

**When:** 08-03 foundation before any text control. Record a deviation (`tracking/deviations/08-03-text-input-uno-source.md`) noting WinUI delegates to closed RichEdit, so Uno's managed model is the behavioural source (kind: `behaviour`, files: the text_editing modules, upstream: the WinUI RichEdit lines and the Uno TextViewEditor/TextBox files, evidence: the ported Uno text tests).

**Details to preserve:**
- `IsPassword` / `PasswordRevealMode` (PasswordBox uses the same model with masked rendering and reveal toggle).
- UTF-16 offsets: insert/delete must pair surrogates (the sample edit already shows `pending_high` pairing and `delete_previous_code_point`); selection APIs (`SelectionStart`, `SelectionLength`, `Select`, `SelectAll`) are UTF-16.
- IME composition uses `TextInputClient` (`composition_started/updated/committed/cancelled`, `caret_rect`, `input_scope`); `notify_caret_changed` after caret moves; password scope disables IME (`is_password_scope` in `text_input.rs:107-109`).
- Clipboard via Phase 6 `Clipboard`/`DataPackage` core buffer + host slot; paste/copy/cut events and `TextControlPaste`/`TextControlCopyingToClipboard` args.
- Caret and selection rendering through `TextBlock` layout; `TextBlock` selection uses `TextSelectionManager` (Uno 1,236 + 197 + 95 lines) and `ParsedText` (1,674) for hit-testing, plus `TextCommandBarFlyout` (missing type, add_type) for the context menu. `Hyperlink` inline hit-testing also lives in `ParsedText` (`GetIndexAt`/`GetHyperlinkAt`), which is why the `Given_TextBlock_ShapingCache` Hyperlink row shares this work.

**Options for the owner:**
1. (Recommended) One `TextEditModel` + UTF-16 bridge in `uno-element/src/text_editing/`, shared by all four text controls and TextBlock selection, ported from Uno's `TextViewEditor`/`TextBoxView`/`TextSelectionManager` with WinUI `TextBox_Partial`/`TextBoxBase` property/event semantics.
2. Separate editing code per control (simpler per file, duplicates surrogate/selection/IME logic and drifts; rejected).
3. Port WinUI's RichEdit wrapper (impossible off Windows; rejected).

### Pattern 3: Per-control contract and peer (CTRL-04 gate, reusing Phase 7 07-02)

Every control plan adds, in the same pass: (a) `crates/uno-theme-fluent/tests/contract/<Control>.json` listing expected template part and state names extracted from the pinned C++ literals (`STR_LEN_PAIR(L"...")`, `GoToState(..., L"...")`) and curated against the Uno Fluent XAML; (b) its `AutomationPeer` and pattern (Invoke/Toggle/Selection/Value/RangeValue/ExpandCollapse) via Phase 7's `automation/` base and `on_create_automation_peer` slot; (c) `TemplateSettings` where WinUI declares one; (d) ported upstream tests with `//! Tests:` headers. Fail the contract suite when a control's contract JSON is empty (Phase 7 RESEARCH Pitfall 3). The Tier 2 automation pattern map at the pin:

| Pattern | Tier 2 implementers (WinUI 14364e6c) |
|---------|--------------------------------------|
| Invoke | `ButtonAutomationPeer`, `HyperlinkButtonAutomationPeer`, `AppBarButtonAutomationPeer`, `MenuFlyoutItemAutomationPeer`, `ExpanderAutomationPeer` (expand/collapse is ExpandCollapse) |
| Toggle | `ToggleButtonAutomationPeer` (CheckBox, ToggleButton, RadioButton via `IToggleProvider`/`ISelectionItemProvider`), `ToggleSwitchAutomationPeer`, `AppBarToggleButtonAutomationPeer`, `ToggleMenuFlyoutItemAutomationPeer` |
| Selection | `ComboBoxAutomationPeer`, `ListBoxAutomationPeer`, `ListViewAutomationPeer`, `GridViewAutomationPeer`, `FlipViewAutomationPeer`, `TabViewAutomationPeer`, `NavigationViewAutomationPeer` |
| Value | `TextBoxAutomationPeer`, `PasswordBoxAutomationPeer`, `NumberBoxAutomationPeer`, `AutoSuggestBoxAutomationPeer` |
| RangeValue | `SliderAutomationPeer` (via `RangeBaseAutomationPeer`), `ProgressBarAutomationPeer`, `ProgressRingAutomationPeer` |
| ExpandCollapse | `ComboBoxAutomationPeer`, `ExpanderAutomationPeer`, `NavigationViewItemAutomationPeer`, `SplitView` (pane), `MenuFlyoutItem` sub-menu |

### Pattern 4: High-contrast and text-scale supply (Gray Area B)

**What exists:** `SystemSettingsProvider` (`high_contrast()`, `system_color(key)`, `base_theme()`, `accent_color()`) `[VERIFIED: crates/uno-styling/src/framework_theming.rs:30-43]`; `notify_system_settings_changed()` walks theme roots and re-resolves `ThemeResource` `[VERIFIED: crates/uno-styling/src/framework_theming.rs:196-210]`; `ResourceDictionary` already resolves a `HighContrast` theme dictionary; the Win32 host reads HC state and 12 registry colors at startup; `uno_text::set_text_scale_factor` exists `[VERIFIED: crates/uno-text/src/text_run_properties.rs:38-42]`.

**What is missing:**
1. Runtime HC/theme change on Win32 (`WM_SETTINGCHANGE` → rebuild provider → `notify_system_settings_changed`), and a catalog-owned provider for the D-04 settings controls. The catalog is a host app, so it can implement `SystemSettingsProvider` itself and call `notify_system_settings_changed()`; no new `HostServices` slot is strictly required. If D-04's "host-supplied settings" means the Win32 host owns them, append `HostServices` slots (`get_high_contrast`, `get_text_scale_factor` or a settings-changed notification) — append-only per `services.rs` header.
2. Text-scale invalidation: `set_text_scale_factor` only writes a thread-local cell; `TextBlock` reads it at layout time (`text_block.rs:467`). A `notify_text_scale_changed()` (mirroring `notify_theme_changed_roots`) must walk live theme roots and invalidate measure so text re-lays out. Also honour `IsTextScaleFactorEnabled` per control (property family already exists; `TextBlock` already reads it).
3. System-color defaults and in-place HC dictionary updates: `Given_ResourceDictionary`'s 6 `a11y-system-resources` rows expect `SystemAltHighColor` etc. to resolve without a host provider (`When_Accessing_System_Resource`), and `UpdateSystemColorAndBrushResources` to update an existing `HighContrast` dictionary in place, not add missing keys, and update merged dictionaries, restoring defaults lazily. Current `framework_theming::system_resource` returns `None` without a provider and has no built-in system color table. Port `FrameworkTheming::RebuildColorAndBrushResources` + Uno's `ResourceResolver.UpdateSystemColorAndBrushResources` (Uno test names above).
4. Focus visuals in high contrast: `FocusRect` and `SystemFocusVisual` need the HC focus color keys; `Given_SystemFocusVisual` row (ScrollViewer) is Phase 7's.

**Recommendation:** A11Y-02 scope = (i) every Tier 2 control's peer reports its pattern; (ii) catalog pages operable by keyboard alone with visible focus visuals; (iii) Light/Dark/HighContrast flips with no clipped/invisible content; (iv) text scale 100/150/200 with no clipping. The OS UIA/Win32 provider bridge (Uno's `Uno.UI.Runtime.Win32/Accessibility/*` ≈ 5.5k lines: Win32Accessibility 1,599, Win32AccessibilityPatterns 1,503, Win32RawElementProvider 1,790, Win32SyntheticPaneProvider 141, Win32UIAutomationInterop 512) is **v2 A11Y-03** per REQUIREMENTS.md and should be explicitly deferred with a deviation/requirements note, resolving the conflict with Phase 7 D-05. If the owner wants a bridge in Phase 8, scope it as a separate optional plan (Win32 only) and update A11Y-03; it is not needed for any Phase 8 success criterion.

### Pattern 5: Catalog golden runner and references (Gray Area C)

**Existing pipeline (verified):** `tools/oracles/uno-capture` (C#) builds scenes from code against Uno's headless host + Skia software backend, writes `tests/golden/<stem>.png` and `<stem>.json` sidecar with `candidate: target/golden-candidates/<stem>.png`; Rust tests in `crates/uno-host-headless/tests/goldens_*.rs` call `render_scene(name, scale, build, window)` to write candidates; `cargo xtask image-diff --all` diffs every top-level `tests/golden/*.png` against its sidecar candidate using `image-diff-policy.toml` (`channel_threshold = 4`, `max_diff_fraction = 0.0001` `[VERIFIED: image-diff-policy.toml:22-23]`).

**Recommendation:**
- **Reference source:** extend `uno-capture` with catalog scenes that load the same `apps/catalog/pages/*.xaml` files under Uno's headless host and Uno Fluent theme, adding `--theme light|dark|highcontrast` and `--text-scale 1.0|1.5|2.0` flags and writing `theme` (already a sidecar key), `text_scale`, `high_contrast` and `state` into the sidecar. This keeps one XAML source (D-01) and matches the Phase 1 decision that Uno pixels are the reference. Fallback if Uno's runtime `XamlReader` cannot load the pages: code-built C# scenes mirroring each page (more work, drift risk — record why).
- **State capture:** persistent states (checked, disabled, expanded, error, empty, long text) are in the page markup and captured directly. Transient states (PointerOver, Pressed, Focused) are driven in Rust by `window_input` (D-03); the Uno reference must show the same state, so the oracle calls `VisualStateManager.GoToState(control, state, false)` for the state the template defines (the contract suite already proves `GoToState` changes setters/storyboards). This is a reference-rendering device only; the catalog page itself has no state-override mode.
- **Matrix (tiered, not full cross-product):**
  - Every page: Light@100%, Dark@100%, HighContrast@100% (theme coverage).
  - Text scaling: Light@150% and Dark@200% (or all pages at 150% plus a representative set at 200%) — enough to catch clipping and invisible content; the full 3×3×28 matrix would be ~250+ images per state and is unnecessary.
  - State sheets: one sheet page per control family (or per control) showing Normal/PointerOver/Pressed/Disabled/Checked/Focused via synthetic input, captured in Light@100%, Dark@100%, HighContrast@100%.
  - DPI scale stays the existing 100%/150% convention (`-100`/`-150`).
- **File location and naming:** keep `image-diff --all` flat or extend it to recurse. Simplest: flat names `catalog-<page>-<theme>-ts<pct>-<dpi>.png` under `tests/golden/`; alternatively extend `image_diff::all` to read `tests/golden/catalog/*.png` (small xtask change) and keep the existing files untouched. Recommend flat names to avoid touching the frozen gate; note that `--all` requires every candidate to exist before the diff, so the CI job renders all candidates first.
- **Tolerance:** reuse `image-diff-policy.toml` (T=4, F=0.0001) for CPU headless renders; committed fonts only (same font list as existing scenes). If a control's antialiasing or font fallback needs a different tolerance, follow the policy's recorded re-baseline rule (new measurement in the policy comment, reason, approving plan/ADR) rather than loosening silently. GPU (GL) captures stay on `image-diff-policy-gl.toml` (T=6, F=0.0007).
- **Sidecar:** extend the JSON with `text_scale`, `high_contrast`, `state` (extra keys are allowed by `check_sidecar`; required provenance keys and `fonts[]` must remain). If the catalog page uses a package asset, record it like existing scenes.

### Anti-Patterns to Avoid
- **A second text index system** (byte offsets alongside UTF-16): Pitfall 15's warning sign ("TextBox implemented with a plain string and byte offsets"). Every public index is UTF-16.
- **Code-built catalog pages or a state-override mode** (D-01, D-03 forbid both): the page is identical for a human and a golden capture; transient states come from synthetic input.
- **Catalog-only control workarounds**: if a page needs a special style or behaviour, the control's Fluent template/contract is wrong.
- **Each control plan editing `overrides.json`/`ids.lock`/`uno-api.json`/`activation.rs`/`lib.rs` in parallel** (Phase 7 Pitfall 9): batch all `add_type`/`set_member` patches in the foundation plan and regenerate once.
- **Widening scope silently for `Pivot`/`MenuBar`/`Hyperlink`/`RichTextBlock`** (D-11): triage dispositions explicitly (see §Tracker Triage) and get an owner decision for any addition.
- **Resolving high contrast only at startup**: the D-04 settings controls and golden runner flip it at runtime; `notify_system_settings_changed` must run and `ThemeResource` must re-resolve.
- **Using `Instant::now` in core** for text cursor blink or animations: use the pump clock / dispatcher timers (core-purity gate).
- **Porting WinUI's RichEdit text view** (closed, Windows-only): Uno's managed model is the source.
- **Holding a `RefCell` borrow across a callback** (text input client, peer, template factory, layout): ADR 0003.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Text editing / caret / selection / IME | A new per-control string editor | Shared `TextEditModel` over Uno's `TextViewEditor` + Phase 5 `text_input.rs` seam + `utf16_floor` | Surrogate pairs, UTF-16 indices, IME clauses and password scope are already solved conventions |
| Template parts / states / peers | Hand-typed lists | Phase 7's contract-suite generator + C++ literal extraction + Fluent corpus check | CTRL-04 gate; Pitfall 2 |
| Peer tree walk and patterns | Per-control UIA logic | Phase 7 `automation/` base + `on_create_automation_peer` slot + ten pattern providers | D-04..D-06; Phase 8 only adds peers and pattern methods |
| High-contrast palette / system colors | Hard-coded HC colors in controls | `SystemSettingsProvider` + `ResourceDictionary` `HighContrast` theme dictionaries + `ThemeResource` re-resolution | WinUI's `FrameworkTheming` model; existing Phase 4 seam |
| Text scale | Per-control font-size math | `uno_text::text_scale_factor()` + `IsTextScaleFactorEnabled` family | Existing text layout reads it; add one invalidation walk |
| Golden reference renderer | A new C# or Rust reference renderer | Extend `tools/oracles/uno-capture` + existing `image-diff` | TOOL-06 pipeline, committed fonts, sidecars already exist |
| Synthetic input for goldens | Custom event injection | `crates/uno-host-headless/src/input.rs` (`Finger`/`Mouse`/`Keyboard`/`Pen`) and `HeadlessHost::input` | D-03 names the Phase 5 headless input helper |
| Catalog page loading | A catalog-specific XAML parser | Phase 6 `uno-xaml` loader + `AssetLoader` + `Page` activation | D-01; single XAML input for Phases 8/9/10 |
| Navigation / back stack | Custom shell navigation | Phase 7 `Frame`/`Page` (07-05) + `NavigationView` (08-08) | APP-02; D-02 dogfoods them |
| Clipboard | Per-control OS calls | Phase 6 `Clipboard`/`DataPackage` + `HostServices` slot | APP-05; D-07 |

**Key insight:** every Phase 8 control has a pinned upstream C++/C# counterpart and an existing Phase 4-7 seam to plug into. The risk is drift between parallel plans (shared generated files, tracker dispositions) and under-estimating the text-editing and catalog/golden plans, not missing algorithms.

## Tracker Triage (74 `awaiting:phase8:*` entries)

All 74 rows were bucketed by the reason text this session (10 inventory files: `Given_Popup_LightDismiss_UITest`, `Given_TextBlock`, `Given_TextBlock_ShapingCache.skia`, `Given_ElementTheme`, `Given_FocusManager`, `Given_FocusManager_DetachedElements`, `FocusTests`, `KeyboardAcceleratorTests`, `Given_SystemFocusVisual`, `Given_ResourceDictionary`). Buckets are approximate where a test names two controls; each row must still be re-dispositioned with a reason grounded in its body.

| Bucket | Rows | Proposed disposition |
|--------|------|----------------------|
| TextBlock selection / `TextCommandBarFlyout` (`Given_TextBlock` 12) | 12 | `awaiting:08-03:...` (already named 08-03; keep, lands with text-editing/selection plan) |
| Hyperlink inline / focus / inline collection / TabNavigation (`Given_TextBlock` 1, `ShapingCache` 1, `FocusManager_DetachedElements` 2, `FocusTests` 5) | 9 | **Out of plan list.** `Microsoft.UI.Xaml.Documents.Hyperlink` is in the API model; it is not named in 08-01..08-10. Propose: port `Documents.Hyperlink` inline (layout, focus, `ParsedText` hit-testing, `HyperlinkAutomationPeer`) inside 08-03 (shares `ParsedText`/selection) and `HyperlinkButton` in 08-01; re-disposition these rows to the chosen plan with an owner decision (D-11). |
| Hyperlink + RichTextBlock (`FocusTests` 1) | 1 | `RichTextBlock` is CTRL-05 Tier 3 (v2) → re-disposition `awaiting:v2:rich-text-block-tier3`; the Hyperlink part belongs with the row above |
| MenuBar (+ MenuFlyoutItem) (`KeyboardAcceleratorTests` 8) | 8 | `MenuBar` is CTRL-05 Tier 3 (v2), not in plan list → `awaiting:v2:menubar-tier3`; if a row's assertion is separable to `MenuFlyoutItem` accelerator text, split to 08-06. Requires owner confirmation per D-11. |
| Button (+ automation action, `OnProcessKeyboardAccelerators`, `TryFocusAsync`) | 9 | `awaiting:08-01:...` |
| KeyboardAccelerator placement/tooltips | 5 | `awaiting:08-01:...` / `08-07` per the control named (Button/CommandBar/AppBarButton); `KeyboardAcceleratorPlacementMode` is a shared control-template concern |
| Focusable StackPanel/TextBlock `TryMoveFocusAsync` (`FocusTests` 4) | 4 | Phase 7 FocusManager work (re-disposition to the Phase 7 focus plan) or 08-01 if it needs Button; triage per row |
| CommandBar / AppBarButton | 4 | `awaiting:08-07:...` |
| MenuFlyoutItem (`Given_ElementTheme` 2 + accelerator text 1) | 3 | `awaiting:08-06:...` |
| High-contrast system resources (`Given_ResourceDictionary` 6) | 6 | `awaiting:08-10:a11y-system-resources` (A11Y-02; lands with Pattern 4 item 3) |
| ComboBox (`Given_Popup_LightDismiss_UITest` 1, `Given_ElementTheme` 1) | 2 | `awaiting:08-05:...` |
| NavigationView (`Given_FocusManager` 2) | 2 | `awaiting:08-08:...` (one also names TextBox → 08-03 + 08-08) |
| ContentDialog (`KeyboardAcceleratorTests` 2) | 2 | `awaiting:08-06:...` (one also names TextBox → 08-03) |
| TextBox (`KeyboardAcceleratorTests` 2) | 2 | `awaiting:08-03:...` |
| ScrollViewer (`Given_FocusManager` 1, `Given_SystemFocusVisual` 1) | 2 | Re-disposition to Phase 7 (`07-06`/`07-18`/`07-40`) — mis-tagged for Phase 8 |
| Pivot (`KeyboardAcceleratorTests` 2) | 2 | **Out of plan list and not in v1 or v2 requirements.** Propose `awaiting:v2:pivot-not-in-milestone` or add `Pivot` to v2 scope by owner decision; do not widen 08 silently |
| Slider (`Given_ElementTheme` 1) | 1 | `awaiting:08-02:...` |

**Note:** `port-status --check` only fails an awaiting token that names a completed plan (a `<token>-SUMMARY.md` exists), so `awaiting:phase8:*` rows will not fail CI after the phase. Add a phase-gate check (as Phase 7 07-12/07-32 did) that no `awaiting:phase8` remains, and ensure each re-disposition token names a plan (`08-01`, etc.) rather than only the phase. Out-of-list rows must get an explicit owner decision; they are 20 of 74 (Hyperlink 10, MenuBar 8, Pivot 2), plus 2 mis-tagged ScrollViewer rows.

## Common Pitfalls

### Pitfall 1: Phase 6 and Phase 7 are unexecuted
**What goes wrong:** Plans assume `crates/uno-xaml`, `uno-theme-fluent`, `automation/`, `page.rs`, `frame.rs`, `scroll_viewer/`, `button.rs`, `template_contract.rs` exist.
**Evidence:** verified absent this session (`ls` fails; no 06/07 SUMMARY files; `crates/uno-element/src` has no `automation/`/`page.rs`/`button.rs`).
**How to avoid:** every Phase 8 plan's `depends_on` names the Phase 6/7 artefacts it uses; the foundation plan can be written now but execution waits for Phases 6 and 7 (as Phase 7 itself waits on Phase 6). Do not duplicate Phase 6/7 deliverables inside Phase 8 plans.

### Pitfall 2: WinUI text controls delegate to closed RichEdit
**What goes wrong:** A plan tries to port `CTextBoxView`/`TextBoxBase` from WinUI C++ and hits Win32 `ITextServices` / `RichEditPal.h` calls with no portable equivalent.
**Evidence:** `winui@14364e6c src/dxaml/xcp/core/native/text/Controls/TextBoxView.h:62` "This element builds off of Window's ITextServices, the windowless RichEdit control."; `TextControlsPinvokes.cpp` contains `RichEditBox_GetDocument`.
**How to avoid:** use Uno's managed `TextViewEditor`/`TextBoxView`/`TextSelectionManager`/`ImeSessionCoordinator` as the behavioural source; port WinUI `TextBox_Partial.cpp` only for property/event semantics; record the deviation with citations.

### Pitfall 3: UTF-16 vs UTF-8 indices
**What goes wrong:** Selection/caret indices drift for emoji and surrogate pairs; `Select(start, length)`/`SelectionStart` use byte offsets.
**Evidence:** `text_input.rs:16-19` fixes UTF-16 offsets and `utf16_floor`; Pitfall 15 warns "TextBox implemented with a plain string and byte offsets."
**How to avoid:** all public indices and the editing model are UTF-16; convert at the UTF-8 storage boundary only; port the surrogate-pair selection tests (`When_IsTextSelectionEnabled_SurrogatePair_Copy` and friends).

### Pitfall 4: TextBlock selection, Hyperlink and `TextCommandBarFlyout` overlap
**What goes wrong:** The 12 text-selection rows, Hyperlink hit-testing rows and `ParsedText` work get split across incompatible plans, or `TextCommandBarFlyout` is assumed to exist.
**Evidence:** `TextCommandBarFlyout` is absent from `api/model/uno-api.json`; `Given_TextBlock_ShapingCache` Hyperlink row needs `ParsedText.GetIndexAt/GetHyperlinkAt`; Uno's selection is `TextSelectionManager` (1,528 lines) + `ParsedText` (1,674).
**How to avoid:** put text selection, `ParsedText` and `TextCommandBarFlyout` in one plan (inside 08-03) with Hyperlink inline; add the missing types in the API-model batch.

### Pitfall 5: High contrast only at startup; no system-color defaults
**What goes wrong:** The catalog's HighContrast toggle changes nothing, or `SystemAltHighColor` is missing, or HC dictionaries are not updated in place.
**Evidence:** Win32 host reads HC once (`install_platform_system_settings`); `framework_theming::system_resource` returns `None` without a provider; `Given_ResourceDictionary` expects `SystemAltHighColor` and in-place HC dictionary updates.
**How to avoid:** implement runtime provider swap + `notify_system_settings_changed`; port `RebuildColorAndBrushResources`/`UpdateSystemColorAndBrushResources` with built-in defaults and the six tests; add a `WM_SETTINGCHANGE` handler on Win32.

### Pitfall 6: Text scale setter has no invalidation
**What goes wrong:** Calling `set_text_scale_factor(1.5)` changes the cell but existing text does not re-layout until something else invalidates.
**Evidence:** `set_text_scale_factor` only sets `TEXT_SCALE_FACTOR` (`text_run_properties.rs:38-42`); `TextBlock` reads it at layout (`text_block.rs:467`).
**How to avoid:** add a notification walk that invalidates text measure across live roots (and respect `IsTextScaleFactorEnabled`); test with the catalog text-scale toggle and goldens.

### Pitfall 7: A11Y-02 vs A11Y-03 scope conflict
**What goes wrong:** The phase tries to port the ~5.5k-line Win32 UIA bridge under A11Y-02, or defers it without a record while Phase 7 D-05 says it is Phase 8.
**Evidence:** REQUIREMENTS.md v2 A11Y-03 = "Platform accessibility bridges — UIA on Win32, ARIA on WASM, AT-SPI, NSAccessibility, Android/iOS"; Phase 7 D-05 defers the OS UIA host bridge to Phase 8.
**How to avoid:** owner decision first (Open Question B); record the deferral/resolution in `tracking/deviations` and a REQUIREMENTS note; verify the peer tree + patterns in Rust/headless for SC4.

### Pitfall 8: Shared generated files collide across parallel plans
**What goes wrong:** Parallel control plans edit `overrides.json`, `ids.lock`, `uno-api.json`, `activation.rs`, `lib.rs` and conflict.
**Evidence:** Phase 7 RESEARCH Pitfall 9; 40+ missing types this phase.
**How to avoid:** one API-model batch in the foundation plan (or one per wave), regenerate once; control plans only implement.

### Pitfall 9: Golden matrix explosion and flat `--all`
**What goes wrong:** A full theme × text-scale × state × page matrix creates hundreds of PNGs and `image-diff --all` (flat `tests/golden/*.png`) does not see subdirectories; missing candidates error.
**Evidence:** `image_diff::all` reads top-level `tests/golden/*.png` and `decode(&cand)?` requires candidates to exist.
**How to avoid:** tiered matrix (Pattern 5), flat `catalog-*` names (or extend `--all` deliberately), render candidates before diffing in CI.

### Pitfall 10: Tracker rows for out-of-list controls
**What goes wrong:** `Pivot`/`MenuBar`/`RichTextBlock` rows stay `awaiting:phase8` or silently pull Tier 3 work into Phase 8; `awaiting:phase8` rows pass CI after the phase because `port-status` only flags completed-plan tokens.
**Evidence:** bucket table above; `tracking/README.md` disposition rule; Phase 7 Pitfall 8.
**How to avoid:** owner decision on the 20 out-of-list rows; re-tag each row to a plan token or `awaiting:v2`; add the phase-gate check.

### Pitfall 11: Phase 5-7 partials carry D-09 deviations
**What goes wrong:** Plans assume `flyout.rs`/`menu_flyout.rs`/`popup.rs`/`tool_tip.rs` are complete; they are open/close/placement only, with code-built presenters.
**Evidence:** `menu_flyout.rs` header documents the Phase 5 D-09 deviation: menu item types, presenter default style, `TemplateSettings` and peers are 08-06 work.
**How to avoid:** 08-06 retrofits the presenters/templates/items in place; keep the deviation record until complete.

### Pitfall 12: Catalog pages depend on Phase 9/10 parity
**What goes wrong:** Catalog pages use loader-only conveniences that Phase 9's compiler or Phase 10's WASM cannot consume, or a code-behind event handler.
**Evidence:** D-01 states pages are the single XAML input for loader, compiler and browser; Phase 9 SC1/SC3 parity is keyed to them.
**How to avoid:** restrict pages to WinUI XAML supported by the Phase 6 loader (and later the Phase 9 compiler); no catalog-only markup extensions; static states in XAML, synthetic input for transient states.

## Code Examples

### Shared text-edit model skeleton (new, proposal — names are `[ASSUMED]`)

```rust
// crates/uno-element/src/text_editing/mod.rs (proposal)
// Port of: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextViewEditor.cs
//          uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextBoxView.cs
// Implements: Microsoft.UI.Xaml.Controls.TextBox, PasswordBox, NumberBox, AutoSuggestBox
//
// Storage is UTF-8; every public position is a UTF-16 code-unit offset (WinUI/IME convention).
pub struct TextEditModel {
    text: String,
    /// Selection start in UTF-16 code units.
    selection_start: u32,
    /// Selection length in UTF-16 code units.
    selection_length: u32,
    /// Open IME composition text (empty when none).
    composition: String,
}

impl TextEditModel {
    /// Clamp a UTF-16 offset to a code-point boundary, reusing the Phase 5 helper.
    fn floor(&self, offset: u32) -> u32 {
        crate::text_input::utf16_floor(&self.text, offset)
    }
    // insert_utf16, delete_previous_code_point, select, select_all, copy/cut/paste via
    // the Phase 6 Clipboard buffer; UTF-16 <-> UTF-8 conversion only at this boundary.
}
```

### Catalog settings wiring (proposal; uses verified existing APIs)

```rust
// apps/catalog/src/settings.rs (proposal)
use std::sync::Arc;
use uno_props::Theme;
use uno_styling::framework_theming::{
    FixedSystemSettings, SystemSettingsProvider, install_system_settings,
    notify_system_settings_changed,
};

struct CatalogSettings {
    base_theme: Theme,
    high_contrast: bool,
    text_scale: f32,
}

fn apply(settings: &CatalogSettings) {
    // D-04: one mechanism for the settings UI and the golden runner.
    install_system_settings(Arc::new(FixedSystemSettings {
        base_theme: settings.base_theme,
        high_contrast: settings.high_contrast,
        accent_color: FixedSystemSettings::light().accent_color,
        palette: Vec::new(), // HighContrast palette supplied by the host/provider
    }));
    notify_system_settings_changed();
    uno_text::set_text_scale_factor(settings.text_scale);
    // Missing today: notify_text_scale_changed() walk to invalidate text measure (Gray Area B).
}
```

### Golden candidate test shape (mirrors `apps/hello/tests/combined.rs`)

```rust
// apps/catalog/tests/goldens_catalog.rs (proposal)
// The catalog page is the same XAML the Win32 app loads; theme and text scale are the
// same settings the settings UI writes; transient states come from window_input (D-03).
#[test]
fn golden_catalog_button_page_light() {
    let path = uno_host_headless::render_scene(
        "catalog-buttons-light-ts100",
        1.0,
        || catalog::page("Buttons").expect("buttons page"),
        (1024.0, 768.0),
    )
    .expect("render catalog page");
    let bytes = std::fs::read(&path).expect("read candidate");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| WinUI text controls over windowless RichEdit | Uno managed `TextViewEditor` over `(text, selection)` | Uno 5+ Skia | Only portable source; Rust model shares it across four controls + selection |
| WinUI `ScrollViewer`/`ScrollPresenter` | Uno managed `ScrollViewer` (Phase 7 D-01) | Phase 7 | Tier 2 lists/flipviews build on the Phase 7 scroll engine |
| Per-control UIA providers in Win32 | Phase 7 peer tree in Rust; OS bridge v2 A11Y-03 | REQUIREMENTS v1/v2 split | A11Y-02 verifies peers + keyboard + HC + text scale, not UIA COM |
| `tests/golden/*.png` from Uno code-built scenes | Extend `uno-capture` with catalog XAML scenes + theme/text-scale/state flags | This phase | One XAML source across Phases 8/9/10 |

**Deprecated/outdated:** WinUI's `CTextBoxView`/RichEdit path (not portable); `Pivot`/`MenuBar`/`RichTextBlock` (Tier 3/v2, out of the 08 plan list).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Phase 6 and Phase 7 deliver `uno-xaml`, `uno-theme-fluent` + `template_contract`, `automation/`, `page.rs`, `frame.rs`, `button.rs`, `scroll_viewer/`, `items_control` generator host before Phase 8 executes | Pitfalls 1, 2; Existing Seams | Every dependent plan blocks; the foundation plan may need to create missing seams |
| A2 | Uno's runtime `XamlReader`/loader in `uno-capture` can load the catalog XAML pages (pure WinUI XAML) under Uno's headless host | Gray Area C | Reference renders must fall back to code-built C# scenes mirroring pages (drift risk) |
| A3 | Uno's headless host can enable high contrast and text scale for reference renders (via `Application.RequestedTheme` / settings seams) | Gray Area C | HighContrast/text-scale goldens may need oracle-side reflection or be verified in Rust only against a recorded baseline |
| A4 | The Win32 host's `UISettings` text scale can be read from the registry (`Software\Microsoft\Accessibility\TextScaleFactor`) or via WinRT `UISettings` | Gray Area B | Text scale from the OS is not wired; catalog D-04 still sets it directly; verify the key before implementing |
| A5 | `SystemAltHighColor` and the rest of the built-in system color table can be ported from WinUI `FrameworkTheming.cpp` without a host provider | Pitfall 5 | The 6 `Given_ResourceDictionary` rows fail until the table exists |
| A6 | Hyperlink inline should be added inside 08-03 and `HyperlinkButton` in 08-01; `MenuBar`/`Pivot`/`RichTextBlock` deferred to v2 | Tracker Triage | Owner may assign different plans or approve a v2 addition (D-11) |
| A7 | 08-03/08-04/08-06/08-07/08-08/08-10 should be split into sub-plans | Sizing | Owner may prefer fixed 10-plan numbering; plans grow large |
| A8 | OS UIA/Win32 provider bridge is v2 A11Y-03 and deferred out of Phase 8 | Gray Area B | Conflicts with Phase 7 D-05 wording; owner must confirm |
| A9 | `TextCommandBarFlyout` and `CommandBarFlyout` are the right types for the selection context menu and can be `add_type` patched from `controls.idl` | API-model additions | Type/member shape may differ from what Uno's `TextSelectionManager` uses; check the IDL before patching |
| A10 | `apps/catalog` is an internal workspace member (no external crate), added to `Cargo.toml` members | Standard Stack | Owner may object to editing the shared `Cargo.toml` line; a single foundation task should own it |

**If this table is empty:** n/a — the table is not empty; these need confirmation before locking.

## Open Questions (RESOLVED)

All six questions below are resolved and locked by the Phase 8 plan set; each entry records its resolution and locking plan/checkpoint.

1. **Gray Area A — text input core (RESOLVED).**
   - What we know: WinUI `CTextBoxView` uses closed windowless RichEdit (`TextBoxView.h:62`); Uno's `TextViewEditor` is control-agnostic over `(text, selection)` and used by TextBox and RichEditBox; selection indices are UTF-16; Phase 5's `text_input.rs` already fixes UTF-16 offsets and the IME client seam.
   - Recommendation: one shared `TextEditModel` with a UTF-16 index bridge in `uno-element/src/text_editing/`, ported from Uno, serving TextBox, PasswordBox, NumberBox, AutoSuggestBox and TextBlock selection; record the Uno-source deviation.
   - **Resolution:** Uno is the behavioural source; one shared `TextEditModel` with a UTF-16 index bridge in `crates/uno-element/src/text_editing/` serves TextBox, PasswordBox, NumberBox, AutoSuggestBox and TextBlock selection; the deviation is recorded in `tracking/deviations/08-04-text-input-uno-source.md`. **Locked by:** 08-04 checkpoint (`uno-shared-model`) and 08-04/08-05/08-06.

2. **Gray Area B — A11Y-02 scope and host supply (RESOLVED).**
   - What we know: A11Y-02 = high-contrast themes, keyboard-only operability, focus visuals, text scaling; A11Y-03 (v2) = platform bridges including UIA on Win32; Phase 7 D-05 deferred the OS UIA bridge to Phase 8.
   - Options: (1) A11Y-02 = peer tree + keyboard-only catalog + HC + text scale; OS UIA bridge deferred to v2 A11Y-03 with a deviation/requirements note (recommended); (2) add a Win32 UIA bridge plan in Phase 8 (≈5.5k lines ported from Uno `Uno.UI.Runtime.Win32/Accessibility/*`, Win32-only, not needed by any SC).
   - Host supply: recommend the catalog owns a `SystemSettingsProvider` and calls `notify_system_settings_changed()` + `set_text_scale_factor` + a new `notify_text_scale_changed()`; add append-only `HostServices` slots only if the Win32 host must own settings; add `WM_SETTINGCHANGE` handling on Win32.
   - **Resolution:** option 1 — A11Y-02 = peer tree + keyboard-only catalog + high contrast + text scaling; the OS UIA/Win32 bridge is deferred to v2 A11Y-03, recorded in `tracking/deviations/08-18-a11y-scope.md` and `08-21-a11y-scope.md`. Settings ownership is host-supplied per D-04: the Win32 host reads UISettings/registry and installs the `SystemSettingsProvider` (append-only `HostServices` slots), the headless host exposes the same helper, and the catalog settings controls call that host path; `WM_SETTINGCHANGE` and `notify_text_scale_changed()` land in 08-18. **Locked by:** 08-18 checkpoint (`peer-tree-scope`), 08-18 Tasks 1-2, 08-19 Task 2.

3. **Gray Area C — golden references, matrix, location, tolerance (RESOLVED).**
   - Reference source: extend `uno-capture` with catalog scenes loading the same XAML pages (recommended) vs code-built C# scenes.
   - Matrix: every page in Light/Dark/HighContrast @100%, text scale on all pages at 150% + representative 200%, state sheets per family in three themes (recommended) vs full cross-product.
   - Location/naming: flat `tests/golden/catalog-<page>-<theme>-ts<pct>-<dpi>.png` (recommended, no gate change) vs `tests/golden/catalog/` + extend `image-diff --all`.
   - Tolerance: reuse `image-diff-policy.toml` (T=4, F=0.0001) with recorded re-baseline if needed.
   - **Resolution:** extend `uno-capture` with `CatalogScene.cs` loading the same `apps/catalog/pages/*.xaml` pages (code-built C# scenes only as the recorded A2/A3 fallback); tiered matrix (every page Light/Dark/HighContrast @100%, Light@150% on every page plus representative pages at 200%, one state sheet per family in three themes); flat `tests/golden/catalog-<page>-<theme>-ts<pct>-<dpi>.png` names so the frozen `image-diff --all` gate is unchanged; reuse `image-diff-policy.toml` (T=4, F=0.0001). **Locked by:** 08-20 Tasks 1-3.

4. **Tracker dispositions for out-of-plan controls (D-11) (RESOLVED).**
   - `Hyperlink` inline (9+1 rows): propose 08-03 (with `ParsedText`) or 08-01; `MenuBar` (8 rows): v2 Tier 3; `Pivot` (2 rows): not in v1 or v2 — defer to v2 or add; `RichTextBlock` (1 row): v2 Tier 3; `ScrollViewer` (2 rows): re-tag Phase 7.
   - **Resolution:** `Documents.Hyperlink` inline -> 08-06 (with `ParsedText`); `HyperlinkButton` -> 08-02; `MenuBar` -> `awaiting:v2:menubar-tier3`; `Pivot` -> `awaiting:v2:pivot-not-in-milestone`; `RichTextBlock` -> `awaiting:v2:rich-text-block-tier3`; the two mis-tagged ScrollViewer rows -> 08-18. Decisions are recorded in `tracking/deviations/08-01-tracker-out-of-plan.md`; 08-01 Task 3 re-tags the rows, each owning plan flips its `awaiting:08-NN` rows in the task that lands the asserting test and gates with `port-status --check --closed-phase 08-NN`, and 08-21 closes the phase. **Locked by:** 08-01 Task 3 and each owning plan (08-02..08-18).

5. **Plan splitting (RESOLVED).**
   - Recommend splitting 08-03, 08-04, 08-06, 08-07, 08-08 and 08-10 into sub-plans along the seams in §Sizing notes (Phase 7 split 9 plans into 41).
   - **Resolution:** ROADMAP 08-01..08-10 are split into 21 plans 08-01..08-21: foundation 08-01, 08-01->08-02, 08-02->08-03, 08-03->08-04/08-05/08-06, 08-04->08-07/08-08, 08-05->08-09/08-10, 08-06->08-11/08-12, 08-07->08-13/08-14, 08-08->08-15/08-16, 08-09->08-17, A11Y foundation 08-18, 08-10->08-19/08-20/08-21. **Locked by:** the Phase 8 plan set and ROADMAP.md.

6. **Catalog page list and navigation structure (RESOLVED).**
   - The ROADMAP names a page for each Tier 2 control, NavigationView and TabView; D-02 says items per control family. Propose ~10-14 family pages (Buttons, Toggles, Range/Progress, Text input, Lists/Selectors, Drop-downs, Flyouts/Dialogs, Commands/Layout, NavigationView, TabView, Settings) rather than one page per control, with every control represented and the state sheet per family.
   - **Resolution:** eleven family pages — Buttons, Toggles, RangeProgress, TextInput, Lists, Dropdowns, FlyoutsDialogs, CommandsLayout, NavigationView, TabView, Settings — under a NavigationView/Frame shell whose pages are XAML files registered as dynamic `Page` types for `Frame::navigate`. **Locked by:** 08-19 Tasks 1-3.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|-------------|-----------|---------|----------|
| Rust toolchain | all | ✓ (`~/.cargo/bin`, add to PATH in Git Bash) | cargo/rustc 1.100.1 | — |
| WinUI source at pin | ports, extraction | ✓ `X:\src\microsoft-ui-xaml` (checkout on 1.8-stable; pin commit present) | `git show 14364e6c:` only | — |
| Uno source at pin | ports, capture, oracle | ✓ `X:\src\uno` HEAD `2644c82a6f` | 2644c82a6f | — |
| .NET SDK for `uno-capture` | reference renders | ✓ (existing oracle builds net10.0) | net10.0 | — |
| Phase 6 loader + Fluent corpus | catalog, contracts | ✗ (06-01..06-10 unexecuted) | — | Blocks catalog and contract tests |
| Phase 7 automation/Frame/Page/scroll | peers, navigation, lists | ✗ (07-01..07-41 unexecuted) | — | Blocks dependent plans |
| Skia prebuilt | Win32 catalog, goldens | per `tools/fetch-skia.ps1` | — | Headless correctness tests do not need goldens |
| `cbindgen` | header check | ✓ `~/.cargo/bin/cbindgen.exe` | CI pins 0.29.4 | — |

**Missing dependencies with no fallback:** Phase 6 (XAML loader, Fluent corpus, `template_contract`, `page.rs`, `button.rs`, `window.rs`) and Phase 7 (automation base, Frame/Page, ScrollViewer, virtualising panels, ItemsRepeater). Phase 8 execution waits for them; plans can be written now with `depends_on` naming the Phase 6/7 artefacts.

**Missing dependencies with fallback:** none identified beyond the above.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[test]` (integration tests in `crates/*/tests/*.rs`, `apps/catalog/tests/*.rs`) |
| Config file | none. CI: `.github/workflows/ci.yml` |
| Quick run command | `cargo test -p uno-element --test <file>` / `cargo test -p catalog --test <file>` |
| Full suite command | `cargo test --workspace --no-fail-fast 2>&1 \| tee target/test.log && cargo xtask port-status --check --test-log target/test.log` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CTRL-02 (08-01..08-07) | Control behaviour, parts/states, peers, ported Uno tests | integration (per family) | `cargo test -p uno-element --test buttons` / `range` / `text_input` / `selectors` / `dropdowns` / `flyouts` / `commands` | ❌ Wave 0 |
| CTRL-02 (08-03) | Text editing, caret/selection/clipboard/IME, UTF-16 surrogate indices | integration | `cargo test -p uno-element --test text_input` | ❌ Wave 0 |
| CTRL-04 (gate) | Template contract per Tier 2 control on real Fluent XAML | integration (data-driven) | `cargo test -p uno-theme-fluent --test template_contract` | ❌ (06-09/07-02 create base) |
| CTRL-03 (08-08/08-09) | NavigationView/TabView behaviour, parts/states, peers | integration | `cargo test -p uno-element --test navigation_view` / `tab_view` | ❌ Wave 0 |
| A11Y-02 (08-10) | Keyboard-only operation, focus visuals, HC/Light/Dark, text scaling, no clipping | integration + golden | `cargo test -p catalog --test catalog_a11y` / `catalog_pages` | ❌ Wave 0 |
| A11Y-02 (HC resources) | System color defaults, in-place HC dictionary update, lazy restore | integration | `cargo test -p uno-styling --test high_contrast` (6 ported `Given_ResourceDictionary` rows) | ❌ Wave 0 |
| SC1/SC2 goldens | Catalog pages match Uno reference renders within tolerance | tool run + diff | `cargo test -p catalog --test goldens_catalog -- golden && cargo xtask image-diff --all` | ❌ Wave 0 |
| SC4 peers | Every Tier 2 peer reports its Invoke/Toggle/Selection/Value/RangeValue/ExpandCollapse pattern | integration | `cargo test -p uno-element --test automation_tier2` | ❌ Wave 0 |
| Tracker gate | No `awaiting:phase8` rows remain; out-of-list rows dispositioned | tool gate | `cargo xtask port-status --check --test-log target/test.log` + phase-gate check | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** touched test target(s) + `cargo xtask stub-gate` + `cargo clippy -p uno-element --all-targets -- -D warnings`
- **Per wave merge:** full suite + `port-status --check` + `cargo run -p api-gen -- check` + `cargo xtask capi-header-check` + `cargo xtask image-diff --all` (once catalog goldens exist)
- **Phase gate:** full suite green, no `awaiting:phase8` rows left, all catalog pages in the golden matrix rendered and diffed, `tracking/deviations` updated (text-input Uno source, any HC/text-scale deviation, A11Y-02/A11Y-03 scope note)

### Wave 0 Gaps
- [ ] API-model batch (40+ missing types, one regeneration) + `crates/uno-element/src/text_editing/` core + tracker re-disposition + catalog settings/HC/text-scale host wiring
- [ ] `apps/catalog` workspace member, `build.rs` page embedding, shell + settings + first page (after Phase 6/7)
- [ ] Test files per plan above; contract JSON per control
- [ ] Phase-gate check for leftover `awaiting:phase8` rows
- [ ] `uno-capture` catalog scenes + `--theme`/`--text-scale` flags + sidecar fields
- [ ] `image-diff` flat-name or recursion decision

## Security Domain

`security_enforcement: true`, ASVS level 1. UI core with a C ABI; no auth, sessions or crypto.

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | no | — |
| V5 Input Validation | yes | `InputEvent::validate()` before dispatch (existing, T-05-08); `ClassVTable::validate_set` for DP writes; text input bounds and UTF-16 offset clamping (`utf16_floor`, `normalize_caret` in `text_input.rs:227-233`); `NumberBox` parsing rejects non-finite/overflow input with a typed error, never panics; catalog XAML parse errors map to typed errors with file/line/column |
| V6 Cryptography | no | — |

### Known Threat Patterns for this stack
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Malformed text input / huge paste / invalid UTF-16 offsets | Tampering / DoS | Bounded text edits, `utf16_floor` clamping, surrogate pairing, no `unwrap` on user strings; no text logged or persisted (T-05-33) |
| Password text leaking in logs/diagnostics/catalog goldens | Information disclosure | PasswordBox uses masked rendering; never log text; goldens use fixed dummy passwords only |
| NumberBox numeric parsing of NaN/inf/overflow | Tampering | Reject with typed validation state; never panic |
| Clipboard content as untrusted input | Tampering | Treat pasted text as plain text; length caps; no format-string or path interpretation |
| Catalog XAML from untrusted source | Tampering | Catalog XAML is embedded/trusted; loader validates `x:Name`/type/part names and reports typed parse errors |
| Re-entrancy from control callbacks (click, selection changed, text changing, template factory) | Tampering (UB / borrow panic) | ADR 0003: no `RefCell` borrow across callouts; queue re-entrant requests |
| Peer tree cycles or very deep trees | DoS | Phase 7 iterative walk/depth guard; Phase 8 peers derive from the visual tree |
| Unbounded list containers / suggestions in AutoSuggestBox/ComboBox | DoS | Virtualisation/recycling from Phase 7; cap suggestion lists as upstream |

## Project Constraints (from CLAUDE.md)

- Rust only. Source of truth is WinUI 3 C++ (MIT) with Uno C# as guide. One upstream file per Rust file. Upstream tests ported with the code. No `todo!()`/`unimplemented!()`/unwaived `#[ignore]`.
- "Done" means it builds and the relevant tests pass, with results shown. Failures and skips are stated.
- Conventional Commits. No pushes or PRs without asking. No new dependencies without asking (D-10). Match repo conventions. Keep diffs minimal.
- Binary-size rules from the first file: no per-type startup registration (static vtables, sorted `VTABLES`), function pointers over closures, thin generics, optional subsystems behind features.
- `forbid(unsafe_code)` except `uno-base`, `uno-capi`, FFI and host crates. Core never reads a clock or spawns a thread (`core-purity`).
- Generated outputs are checked in and drift-checked (`api-gen check`, `capi-header-check`). `ids.lock` is append-only.
- GSD workflow: implementation runs through `/gsd-execute-phase` executors in worktrees `X:\src\uno-rust-wt\NN-NN`. `gsd_run` lives at `C:\Users\steve\.claude-personal\gsd-core\bin`.
- Skia Desktop first; WASM second (Phase 10); no C# in milestone one.
- `tracking/deviations` for every source-of-truth exception; `tracking/upstream-tests` dispositions must be grounded in the test body.

## Sources

### Primary (HIGH confidence, read this session)
- `X:\src\uno-rust`: `Cargo.toml:1-15`, `image-diff-policy.toml`, `image-diff-policy-gl.toml`, `crates/uno-host/src/services.rs:1-208`, `crates/uno-styling/src/framework_theming.rs`, `crates/uno-text/src/text_run_properties.rs:1-45`, `crates/uno-element/src/text_input.rs`, `crates/uno-element/src/sample_edit.rs`, `crates/uno-element/src/menu_flyout.rs:1-40`, `crates/uno-host-headless/src/{golden.rs,headless_host.rs,lib.rs,input.rs}` (API listing), `crates/uno-host-win32/src/host.rs:640-780`, `crates/uno-styling/src/{resource_dictionary.rs,default_styles.rs,application.rs}`, `crates/uno-element/src/{text_block.rs,control.rs,content_presenter.rs,framework_template.rs}`, `tools/xtask/src/image_diff.rs`, `tools/oracles/uno-capture/{Program.cs,Scenes/ElementSceneBase.cs,UnoCapture.csproj}`, `api/model/uno-api.json` (989 types queried), `api/sources/overrides.json`, `api/sources/SOURCES.md`, `tracking/README.md`, `tracking/upstream-tests/**` (74 rows), `tracking/deviations/README.md`, `.planning/phases/06-*/06-CONTEXT.md` and plan frontmatter, `.planning/phases/07-*/07-CONTEXT.md`, `07-RESEARCH.md`, plan objectives, `.planning/research/{ARCHITECTURE.md,PITFALLS.md,FEATURES.md}`, `.planning/ROADMAP.md`, `.planning/REQUIREMENTS.md`, `.planning/STATE.md`, `.github/workflows/ci.yml`
- `X:\src\microsoft-ui-xaml` via `git show 14364e6c:` / `git ls-tree`: `src/dxaml/xcp/core/native/text/Controls/TextBoxView.h:62`, `TextBoxView.cpp`, `TextBox.cpp`, `PasswordBox.cpp`, `TextBoxBase.h`, `TextControlsPinvokes.cpp`, `src/dxaml/xcp/dxaml/lib/*_Partial.cpp` sizes and `*AutomationPeer_Partial.*`, `src/dxaml/xcp/dxaml/idl/winrt/controls/microsoft.ui.xaml.controls.{controls,controls2}.idl`, `src/controls/dev/{NavigationView,TabView,NumberBox,InfoBar,Expander,ProgressBar,ProgressRing}/*.idl` and source line counts, `src/controls/dev/CommonStyles` template names
- `X:\src\uno` @ `2644c82a6f`: `src/Uno.UI/UI/Xaml/Controls/TextBox/{TextViewEditor.cs:12-15,TextBox.cs,TextBoxView.cs,ImeSessionCoordinator.cs,...}`, `Controls/Button/*`, `Controls/Primitives/*`, `Controls/PasswordBox/*`, `Controls/NumberBox/*`, `Controls/AutoSuggestBox/*`, `Controls/ComboBox/*`, `Controls/FlipView/*`, `Controls/ListViewBase/*`, `Controls/ItemsControl/*`, `Controls/Flyout/*`, `Controls/MenuFlyout/*`, `Controls/ContentDialog/*`, `Controls/CommandBar/*`, `Controls/AppBar/*`, `Controls/SplitView/*`, `Controls/Expander/*`, `Controls/InfoBar/*`, `Controls/NavigationView/*`, `Controls/TabView/*`, `Controls/ProgressBar/*`, `Controls/ProgressRing/*`, `Controls/Slider/*`, `Controls/ToggleSwitch/*`, `Controls/TextBlock/TextSelectionManager*.cs`, `Documents/ParsedText.cs`, `Automation/Peers/*`, `Uno.UI.FluentTheme/Resources/Priority{01,02,Default}/*_themeresources.xaml` and `.xaml` sizes, `Uno.UI.Runtime.Win32/Accessibility/*` sizes, `Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs:55-180`, `Uno.UI.RuntimeTests` test file inventory

### Secondary (MEDIUM confidence)
- `.planning/phases/07-*/07-RESEARCH.md` (seams, pitfalls, API-model patterns carried forward)
- `.planning/phases/05-*/05-CONTEXT.md` (D-05..D-11 text-input/popup decisions), `.planning/phases/06-*/06-CONTEXT.md` (D-01..D-08)

### Tertiary (LOW confidence / `[ASSUMED]`)
- Win32 registry `Software\Microsoft\Accessibility\TextScaleFactor` as the OS text-scale source (assumption A4)
- Uno headless oracle's ability to load catalog pages / enable high contrast and text scale (assumptions A2, A3)
- Plan splitting and page grouping recommendations (assumptions A6, A7, A9, A10)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH. No new external dependencies; existing crates verified.
- Upstream inventory and sizing: HIGH for line counts and file lists (measured this session); MEDIUM for plan-split judgement.
- Existing seams and model gaps: HIGH. Files read and model queried this session.
- Text input core recommendation: HIGH for the RichEdit/Uno-source finding; MEDIUM for the shared-model design (owner confirmation pending).
- A11Y-02 scope: MEDIUM. REQUIREMENTS.md v2 A11Y-03 and Phase 7 D-05 conflict; owner decision needed.
- Golden pipeline: MEDIUM. Existing pipeline verified; reference-source and matrix choices need owner confirmation and an oracle spike.
- Pitfalls: HIGH. Each backed by a file read or command this session.

**Research date:** 2026-12-18
**Valid until:** 2027-01-17 (pins are fixed; revalidate when Phase 6/7 execute and create the loader, Fluent corpus, automation base, Frame/Page and scroll seams)

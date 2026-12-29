---
gsd_state_version: "1.0"
current_phase: 11
current_phase_name: Popup, Event and Lost-Edit Fixes
status: Phase 11 executed (18 plans) and verified 6/6; human checks open
stopped_at: The audit blockers and the six defects after them are fixed; human checks and the milestone close are open
last_updated: "2026-12-27T04:14:31.277Z"
last_activity: 2026-12-28
last_activity_desc: Quick tasks 261228-g44, g46, g48, k81 and k83 fixed undo, the keys of text boxes and lists, the expand arrow and the XAML string forms
state_head: c7d9da02e078fca99ae028cf1647bbd6f5c07715
progress:
  total_phases: 11
  completed_phases: 10
  total_plans: 293
  completed_plans: 293
  percent: 91
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-12-25)

**Core value:** WinUI behavioural fidelity - the port behaves like WinUI/Uno, verified by ported upstream tests and a control catalog.
**Current focus:** Close the milestone audit gaps, then plan the platform hosts

## Current Position

Phase: 11 (Popup, Event and Lost-Edit Fixes) — merged, human checks open
Plan: 18 of 18
Status: Phase 11 executed (18 plans) and verified 6/6; human checks open
Last activity: 2026-12-28 — quick tasks 261228-g44, 261228-g46 and 261228-g48 fixed four defects found while the audit blockers were fixed: undo in the TextBox, selection by arrow key in lists, the expand arrow with the runtime loader, XAML string forms; 261228-k81 and 261228-k83 fixed the Ctrl keys of text boxes (Ctrl+A replaced the text in a real window) and Home, End and the page keys in lists, with the ListBox that drew nothing when scrolled

Progress: 293/293 plans ([█████████░] 91%).

## Performance Metrics

**Velocity:**
- Total plans completed: 293
- Average duration: - min
- Total execution time: 0.0 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01 | 15 | - | - |
| 02 | 21 | - | - |
| 03 | 30 | - | - |
| 04 | 18 | - | - |
| 05 | 30 | - | - |
| 06 | 14 | - | - |
| 07 | 41 | - | - |
| 08 | 64 | - | - |
| 09 | 16 | - | - |
| 10 | 13 | - | - |
| 11 | 18 | - | - |

**Recent Trend:**
- Last 5 plans: -
- Trend: -

*Updated after each plan completion*
**Per-Plan Metrics:**

| Plan | Duration | Tasks | Files |
|------|----------|-------|-------|
| Phase 01 P01 | 13min | 3 tasks | 14 files |
| Phase 01 P12 | 75min | 2 tasks | 3 files |
| Phase 01 P13 | 10 min | 2 tasks | 3 files |
| Phase 01 P14 | 6 min | 2 tasks | 1 files |
| Phase 01 P15 | 2h 54m | 3 tasks | 5 files |
| Phase 02 P17 | 2 min | 2 tasks | 23 files |
| Phase 02 P18 | 1 min | 2 tasks | 2 files |
| Phase 02 P20 | 2 min | 2 tasks | 11 files |
| Phase 02 P19 | 1 min | 2 tasks | 2 files |
| Phase 02 P21 | 2min | 2 tasks | 2 files |
| Phase 03 P01 | 4 min | 3 tasks | 31 files |
| Phase 03 P02 | 15 min | 2 tasks | 15 files |
| Phase 03 P30 | 11 min | 3 tasks | 3 files |
| Phase 10 P06 | 6992s | 3 tasks | 4 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- [Roadmap]: Phase 1 (spikes + baseline + tooling) gates everything; Phase 2 depends on its decision record.
- [Roadmap]: TOOL-01/TOOL-02 (port tracker, stub gate) are Phase 2 plan 01, before the first ported file; they stay as gates in every later phase.
- [Roadmap]: A requirement closes in the phase where it becomes fully true (XAML-06 in Phase 9, TOOL-03 in Phase 10, ABI-05 in Phase 5).
- [Roadmap]: Phases 4 and 5 can run in parallel (both depend only on Phase 3), as can Phases 9 and 10.
- [Phase 01]: Nightly pin nightly-2026-11-07 (rustc 1.101.0-nightly c980177d8), last 1.101 nightly
- [Phase 01]: Size budgets: windows 174080 (measured 108544), linux 347448 (CI measured 281912)
- [Phase 01]: CI actions pinned to checkout v7.0.1 / upload-artifact v7.0.2 SHAs (v4 is deprecated Node 20)
- [Phase 01]: run.ps1 finds ILLink as a descendant of the publish process, since its args travel in a %TEMP% response file
- [Phase 01]: Chefs baseline provenance is d3591606 / Uno.Sdk 6.6.42; PR #1781 re-measure on Uno.Sdk 7.0.22 stopped on ILLink 10.0.16 stall
- [Phase 01]: Trim stall follows Uno 7 + ILLink 10.0.16, not the prerelease SDK; recorded as ADR 0001 addendum
- [Phase 01]: CR-01 fixed in 9f58d36: Icu.Breaks iterator lifetime inside fixed; SPIKE-05 evidence regenerated identical, verdict unchanged
- [Phase 01]: Gallery trimmed publish stalls in ILLink TypeMapInfo default-interface mapping (dotnet/runtime #136766) across ILLink 10.0.11/10.0.16/11.0.1 and Uno.Sdk 7.0-dev/7.1-dev; no mitigation adopted; owner accepted the override (option 1, 2026-12-16): Chefs on Uno 6.6 is the trimmed baseline, Gallery untrimmed ceiling only
- [Phase 02]: New PropertyError variants AlreadyParented and Cycle map to UNO_ERR_INVALID_ARGUMENT with distinct last-error messages, so bindings/c headers stay unchanged
- [Phase 02]: Handles issued from one process-wide OWNERS slotmap keyed by owning ThreadId; per-thread SecondaryMap holds strong entries — Two UI threads must never mint the same handle value and foreign handles must be stale (ABI-01, CR-02)
- [Phase 02]: POST_RELEASE entries carry the owning ThreadId; only that thread's uno_pump drains them — A posted release must free only the object it names on the thread that owns it
- [Phase 02]: Completed-plan awaiting violations are reported per inventory entry against the inventory path (8 entries), not per citing Rust file.
- [Phase 02]: SetValue(UnsetValue) is ClearValue in WinUI DXaml; Rust/C expose clear_value / uno_clear_value, so the upstream test awaits the milestone-two C# projection.
- [Phase 02]: Text formatting family owner lookups use is_assignable_from, and IsTextScaleFactorEnabled is the eighth family member (OBJM-05, WR-09)
- [Phase 02]: 02-21: ObservableVector drops displaced values after the items borrow ends and before VectorChanged dispatch (matches property_system::update)
- [Phase 02]: CR-01 (0b2ab13): re-entrant VectorChanged is delivered in mutation order; no RefCell borrow is held across any callback
- [Phase 02]: apps/hello does not link the object model yet; size budget unchanged at 108544, revisit when hello draws in Phase 3
- [Phase 03]: Plan 03-01: uno-skia-sys joined the workspace; Phase 3 crate graph with final edges and exact pins; f32 PointF/SizeF/RectF in uno-types; skia-gate and core-purity xtask gates wired into CI
- [Phase 03]: Layout oracle drives the CoreWindow ContentRoot/VisualTree/RootScale directly (reflection) instead of creating a Window, because the pinned Uno headless Window ctor raises XamlRoot.Changed before XamlRootMap registration
- [Phase 03]: Layout JSON window is logical size; headless raw pixels = logical * scale so only layout rounding differs across scales
- [Phase 03]: ElementSceneBase pre-seeds DisplayInformation for the next WindowId with a headless extension carrying raw size/scale, then uses the real headless Window and RenderTargetBitmap at device pixels
- [Phase 03]: Both oracles use a committed-only font provider (OpenSans + SPIKE-05 Noto set), never system fonts
- [Phase 03]: Smoke scene root Border has fractional BorderThickness so the child LayoutSlot x is layout-rounded differently per scale
- [Phase 03]: GL tolerance derived by fixed rule from worst of 100%/150% GPU measurements: T=6 F=0.0007; CPU policy unchanged; GPU-machine PASS re-run pending UAT — T=4 and T=5 doubled worst fractions exceeded the 0.001 cap; T=6 doubled = 0.000683
- [Phase 06]: Fluent theme consumed from the vendored 114-file corpus; SC2 scoped to it and every unknown XAML name attributed in `tracking/xaml-unknowns-baseline.txt` (G-06-01 owner override)
- [Phase 06]: `roxmltree =0.21.3` is the only new crate (owner-approved 2026-12-18, `TOOLCHAIN.md`)
- [Phase 06]: Windows size budget raised to the measured size (`max_bytes = 4290048`); 0 bytes toolset, 27,648 Phase 6 code (G-06-03)
- [Phase 06]: WR-08 (`xaml-strict` stays on four unresolved fixtures) and WR-05 (prefix scope) accepted as limitations by owner 2026-12-19; UAT 4/4 pass, security audit threats_open 0
- [Phase 10]: 10-06: idle CPU after interaction measures 2-2.5 frames/s on both backends (F2 quiet-window); raster and WebGL2 cold TTFF within ~40 ms (2.16 s vs 2.20 s medians) - recorded data does not justify switching the default backend off raster
- [Phase 10]: 10-06: both pinned upstream browser publishes blocked at their own pinned WebAssembly.Sdk 10.0.15 (IL-strip token files missing); recorded with logs, no toolchain override applied, owner disposition pending
- [Phase 10]: 10-06 (owner option 2): upstream Chefs/Gallery browser publishes pass with the measurement-only override -p:WasmStripILAfterAOT=false on WebAssembly.Sdk 10.0.15 (workload set 11.0.100 unchanged); recorded in tracking/deviations/10-06-upstream-wasm-il-strip.md; upstream sizes are upper bounds

### Pending Todos

None yet.

### Blockers/Concerns

- [Phase 10]: Known limits are listed in `phases/10-webassembly-host/deferred-items.md`. They include the empty TextBox context menu, the IME caret position and the secret exposure in `baseline/run.ps1`.
- [Phase 2]: API model is generated from XamlOM at `1.6-stable` `14364e6c` (source-of-truth question closed); the WinUI pin vs FerroUI's newer `winui3/main` must still be chosen per control as controls are ported.
- [Phase 3]: `apps/hello` does not link the object model yet; when it starts drawing, re-measure and record any size-budget change per `size-budget.toml`'s rule.
- [Follow-up from Phase 2]: CI has no `pull_request` trigger and no job timeouts (`.github/workflows/ci.yml`, REVIEW WR-14, open).
- [Follow-up from Phase 2]: Other non-blocking review items (IN-01..IN-06, WR-04..WR-15) are still `open` in `02-REVIEW-DISPOSITION.md`; triage them (several dispositions are stale after gap-closure plans 02-17..02-21).
- [Follow-up from Phase 3]: Non-blocking review items are `open` in `03-REVIEW-DISPOSITION.md` (image-diff `--all` ignores `--policy`, result line omits the policy file, GL tolerance rests on one capture per scale; earlier bidi multi-paragraph order, WGL stencil bits, weak animated-GIF test).
- [Phase 5]: The manipulation and inertia engine has no DirectManipulation off Windows and is a hidden dependency of every scrolling control.
- [Phase 6]: The "zero unknowns" corpus gate only holds modulo deferred v2 (Tier 3) controls; the unknowns report is the work queue.
- [Follow-up from Phase 1]: CR-01 in `baseline/run.ps1` (deferred by owner override) — the interrupted-traced-run path can mix two builds in one cell; fix before the next baseline measurement (01-VERIFICATION.md override 2, 01-REVIEW.md).
- [Follow-up from Phase 1]: Uno 7 trimmed publishes stall in ILLink (dotnet/runtime #136766, fix PR #136767 open) — re-measure Gallery trimmed via `-p:BaselineILLinkPackVersion` once a fixed pack ships.

### Quick Tasks Completed

| # | Description | Date | Commit | Directory |
|---|-------------|------|--------|-----------|
| 261217-vot | Fix Phase 4 gap-review warnings WR-01 (check_child side effect) and WR-02 (require Storyboard) | 2026-12-17 | 1a089a8 | [261217-vot-fix-two-warnings-from-the-phase-4-increm](./quick/261217-vot-fix-two-warnings-from-the-phase-4-increm/) |
| 2 | Make the Win32 stress page example visible (white backdrop, continuous redraw, --capture) | 2026-12-19 | 060727b | — |
| 261219-oaa | Add a minimal static AnimatedIcon (v1): API type, fallback rendering, Fluent styles restored, contracts and tracker rows | 2026-12-19 | d9ce055 | [261219-oaa-add-a-minimal-static-animatedicon-v1-api](./quick/261219-oaa-add-a-minimal-static-animatedicon-v1-api/) |
| 261220-m4w | Clear four Clippy diagnostics in controls and rendering tests | 2026-12-20 | a32e384 | [261220-m4w](./quick/261220-m4w-fix-phase-8-clippy-gate-warnings-in-cont/) |
| 261220-nm9 | Index tracker test lookups once per crate | 2026-12-20 | dd848b9 | [261220-nm9](./quick/261220-nm9-index-port-status-test-lookups-once-per-crate/) |
| 261220-nvy | Validate annotated source paths during capture | 2026-12-20 | c42407e | [261220-nvy](./quick/261220-nvy-parse-annotated-tracker-source-paths/) |
| 261220-nye | Correct 32 stale source citations at the upstream pins | 2026-12-20 | 830ec58 | [261220-nye](./quick/261220-nye-correct-stale-pinned-source-citations/) |
| 261220-o7r | Retain annotated MSTest methods during tracker capture | 2026-12-20 | 4d461d6 | [261220-o7r](./quick/261220-o7r-retain-annotated-upstream-test-methods/) |
| 261220-oiv | Isolate the shared Buttons PNG write in catalog tests | 2026-12-20 | 168d304 | [261220-oiv](./quick/261220-oiv-isolate-catalog-png-test-outputs/) |
| 261220-ou5 | Measure Uno startup focus and Find icon bounds | 2026-12-20 | ba67a367 | [261220-ou5](./quick/261220-ou5-measure-activated-uno-combobox-focus-and/) |
| 261220-ovl | Audit coverage of 42 newly discovered upstream methods | 2026-12-20 | 1b9ec5c1 | [261220-ovl](./quick/261220-ovl-audit-the-42-newly-discovered-upstream-t/) |
| 261220-p04 | Trace shared RangeProgress brushes in pinned Uno | 2026-12-20 | e129d6ef | [261220-p04](./quick/261220-p04-trace-shared-rangeprogress-brushes-in-pi/) |
| 261220-p25 | Fix hollow Border hit testing and port seven upstream cases | 2026-12-20 | a1ec7628 | [261220-p25](./quick/261220-p25-port-missing-layout-input-and-image-cove/) |
| 261220-p3n | Measure NavigationView and CommandBar icon layout in pinned Uno | 2026-12-20 | 28fd694e | [261220-p3n](./quick/261220-p3n-measure-navigation-and-command-icon-layo/) |
| 261220-p59 | Restore 17 passing ports and two upstream-disabled tracker rows | 2026-12-20 | a5ad4e6d | [261220-p59](./quick/261220-p59-restore-audited-passing-rows-in-upstream/) |
| 261220-p26 | Port TextBlock mouse selection and clickable menu commands | 2026-12-20 | f72407f2 | [261220-p26](./quick/261220-p26-port-textblock-mouse-selection-and-conte/) |
| 261220-p2b | Review the isolated managed ListView header renderer | 2026-12-20 | 80b7effd | [261220-p2b](./quick/261220-p2b-repair-grouped-headers-in-an-isolated-pi/) |
| 261220-pb1 | Trace Settings radio geometry and rounded clipping | 2026-12-20 | 983a35eb | [261220-pb1](./quick/261220-pb1-measure-settings-radio-geometry-in-pinne/) |
| 261220-pfs | Isolate the NavigationView bound width discrepancy | 2026-12-20 | 1ccc12e7 | [261220-pfs](./quick/261220-pfs-isolate-the-navigationview-width-setter-/) |
| 261220-pjf | Port single-finger TextBlock selection and grippers | 2026-12-20 | 36c420e7 | [261220-pjf](./quick/261220-pjf-port-textblock-touch-selection-and-gripp/) |
| 261220-pn1 | Review the isolated RangeProgress brush ownership fix | 2026-12-20 | c241b770 | [261220-pn1](./quick/261220-pn1-fix-animated-brush-ownership-in-isolated/) |
| 261220-pn2 | Regenerate the five grouped Lists references | 2026-12-20 | 41fec493 | [261220-pn2](./quick/261220-pn2-regenerate-reviewed-lists-references-wit/) |
| 261220-py4 | Retire the resolved NavigationView clipping exception | 2026-12-20 | 9d364aec | [261220-py4](./quick/261220-py4-retire-stale-navigationview-clipping-exc/) |
| 261220-pn6 | Review the isolated NavigationView setter fix | 2026-12-20 | 28a0ff7a | [261220-pn6](./quick/261220-pn6-fix-bound-setter-application-in-isolated/) |
| 261220-q0d | Check pointer focus and sibling identity after TextBlock menu selection | 2026-12-20 | b00cf4b1 | [261220-q0d](./quick/261220-q0d-preserve-focus-moved-by-textblock-select/) |
| 261220-q2d | Regenerate five reviewed RangeProgress Light and Dark captures | 2026-12-20 | f1a74910 | [261220-q2d](./quick/261220-q2d-regenerate-reviewed-rangeprogress-light-/) |
| 261220-q5k | Regenerate four reviewed NavigationView references | 2026-12-20 | 007a59f2 | [261220-q5k](./quick/261220-q5k-regenerate-reviewed-navigationview-refer/) |
| 261220-q7n | Require provenance for the 14 reviewed catalog references | 2026-12-20 | 6d206379 | [261220-q7n](./quick/261220-q7n-validate-isolated-renderer-provenance-fo/) |
| 261220-s6a | Refresh TextBlock selection and gripper colors in High Contrast | 2026-12-20 | d406d1d2 | [261220-s6a](./quick/261220-s6a-resolve-selected-text-and-gripper-contra/) |
| 261220-s5w | Preserve range invariants and bound tick and progress layout | 2026-12-20 | 291c3185 | [261220-s5w](./quick/261220-s5w-repair-range-reentry-tick-density-and-fi/) |
| 261220-s69 | Dismiss nonsticky CommandBar overflow on the first outside press | 2026-12-20 | 4699eec1 | [261220-s69](./quick/261220-s69-dismiss-nonsticky-command-overflow-on-ou/) |
| 261220-s6r | Redact editor diagnostics and reject NumberBox intermediate overflow | 2026-12-20 | 61f1023c | [261220-s6r](./quick/261220-s6r-redact-editor-diagnostics-and-reject-num/) |
| 261220-syz | Resolve prefixed Fluent state targets while preserving attached columns | 2026-12-20 | 991cb118 | [261220-syz](./quick/261220-syz-preserve-fluent-visual-states-for-attach/) |
| 261220-svc | Keep RangeBase bounds and requests consistent across property clears | 2026-12-20 | 278d4553 | [261220-svc](./quick/261220-svc-keep-range-invariants-on-clearvalue-and-/) |
| 261222-epk | Plan gate for pull requests: xtask plan-gate, PR workflow, CODEOWNERS, PR template, AGENTS.md, contributor docs | 2026-12-22 | c18be37d | [261222-epk-enforce-the-gsd-plan-workflow-on-pull-re](./quick/261222-epk-enforce-the-gsd-plan-workflow-on-pull-re/) |
| 261222-fwy | Fix the capi and size CI jobs: clang on Windows, stale C cases, hello on Linux, Windows size limit at measured plus 5% | 2026-12-22 | 1ab2aca4 | [261222-fwy-fix-the-capi-and-size-ci-jobs](./quick/261222-fwy-fix-the-capi-and-size-ci-jobs/) |
| 261222-stg | Cut the per-frame CPU cost: direct metadata lookups and change-driven visual sync | 2026-12-23 | a04f2328 | [261222-stg-cut-per-frame-cpu-cost-direct-metadata-l](./quick/261222-stg-cut-per-frame-cpu-cost-direct-metadata-l/) |
| 261223-iv2 | Stop the WebAssembly host redrawing when nothing moves (endless storyboards pause off the tree; delayed animations wait on a timer) | 2026-12-23 | 50b6b85b | [261223-iv2-stop-the-webassembly-host-redrawing-when](./quick/261223-iv2-stop-the-webassembly-host-redrawing-when/) |
| 261223-l6c | Fix the Lists page overflow and release controls that changed visual state (ComboBox and AutoSuggestBox still kept) | 2026-12-24 | cf99e366 | [261223-l6c-fix-the-lists-page-overflow-and-the-prog](./quick/261223-l6c-fix-the-lists-page-overflow-and-the-prog/) |
| 261224-ltw | Hash the bundled fonts in short calls so the first browser load is not blank (first frame 1888 ms to 465 ms) | 2026-12-24 | 4830cbb4 | [261224-ltw-hash-the-bundled-fonts-in-short-calls-so](./quick/261224-ltw-hash-the-bundled-fonts-in-short-calls-so/) |
| 261224-q86 | Fix the tooling findings of the Phase 10 review | 2026-12-24 | 838616e0 | [261224-q86-fix-the-wasm-tooling-review-findings](./quick/261224-q86-fix-the-wasm-tooling-review-findings/) |
| 261224-q85 | Fix the browser host findings of the Phase 10 review | 2026-12-24 | ffb42bde | [261224-q85-fix-the-browser-host-review-findings](./quick/261224-q85-fix-the-browser-host-review-findings/) |
| 261225-eeu | Build the upstream apps only in CI | 2026-12-25 | 87169613 | [261225-eeu-build-the-upstream-apps-only-in-ci](./quick/261225-eeu-build-the-upstream-apps-only-in-ci/) |
| 261227-f73 | Show the CommandBar overflow menu under Fluent, in the right place and size, also right to left | 2026-12-27 | d4c802d3 | [261227-f73-commandbar-overflow-menu](./quick/261227-f73-commandbar-overflow-menu/) |
| 261227-f74 | Split the items of a top NavigationView in the measure pass, so the overflow menu is right on load | 2026-12-27 | b02894cf | [261227-f74-top-navigation-overflow-on-load](./quick/261227-f74-top-navigation-overflow-on-load/) |
| 261227-f75 | Let storyboards on a loaded page find their targets, and keep animated brush colors in a theme change | 2026-12-27 | ce54632a | [261227-f75-brush-color-animation-in-visual-states](./quick/261227-f75-brush-color-animation-in-visual-states/) |
| 261227-pyl | Let NavigationView entries from data be clicked, selected and templated | 2026-12-27 | 9e74b320 | [261227-pyl-make-navigationview-items-from-menuitems](./quick/261227-pyl-make-navigationview-items-from-menuitems/) |
| 261227-vgd | Draw lists without a height limit, paint the background of a Page, show the value of an editable ComboBox once | 2026-12-28 | 8ed06d14 | [261227-vgd-fix-audit-blockers-in-layout-and-paintin](./quick/261227-vgd-fix-audit-blockers-in-layout-and-paintin/) |
| 261227-vgf | Let XAML fill CommandBar, RadialGradientBrush, geometries and NavigationViewItem.MenuItems | 2026-12-28 | 1b1a8f7d | [261227-vgf-fix-audit-blockers-in-xaml-commandbar-co](./quick/261227-vgf-fix-audit-blockers-in-xaml-commandbar-co/) |
| 261227-vgp | Show the text commands in the context menu of TextBox, PasswordBox and TextBlock (undo left out, waits for the owner) | 2026-12-28 | 51a74c47 | [261227-vgp-show-the-text-commands-in-the-context-me](./quick/261227-vgp-show-the-text-commands-in-the-context-me/) |
| 261228-g44 | Add undo and redo history to the TextBox | 2026-12-28 | fe08fba4 | [261228-g44-add-undo-and-redo-history-to-the-textbox](./quick/261228-g44-add-undo-and-redo-history-to-the-textbox/) |
| 261228-g48 | Keep deferred NavigationViewItem parts in the runtime loader and accept XAML string forms | 2026-12-28 | 24f34c8e | [261228-g48-keep-deferred-navigationviewitem-parts-i](./quick/261228-g48-keep-deferred-navigationviewitem-parts-i/) |
| 261228-g46 | Make selection follow focus in ListBox, ListView and GridView by default | 2026-12-28 | 7d828f5c | [261228-g46-make-selection-follow-focus-in-listbox-b](./quick/261228-g46-make-selection-follow-focus-in-listbox-b/) |
| 261228-k81 | Take the Ctrl keys of text boxes only with Ctrl alone | 2026-12-28 | 05362dbf | [261228-k81-take-the-ctrl-keys-of-text-boxes-only-wi](./quick/261228-k81-take-the-ctrl-keys-of-text-boxes-only-wi/) |
| 261228-k83 | Move focus and selection with Home, End and the page keys in scrolling lists | 2026-12-28 | 25829921 | [261228-k83-move-focus-and-selection-with-home-end-a](./quick/261228-k83-move-focus-and-selection-with-home-end-a/) |

### Roadmap Evolution

- Phase 11 added: Popup, event and lost-edit fixes from the milestone audit

## Deferred Items

Items acknowledged and deferred at milestone close, most recent first:

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| debug_sessions | gif-not-animating-win32 | diagnosed | 2026-12-29 | v1.0 |
| debug_sessions | gl-backend-render-target-null | diagnosed | 2026-12-29 | v1.0 |
| debug_sessions | gl-capture-diff-gpu | diagnosed | 2026-12-29 | v1.0 |
| debug_sessions | observable-vector-borrow-across-drop | diagnosed | 2026-12-29 | v1.0 |
| debug_sessions | win32-frame-pacing-slow | diagnosed | 2026-12-29 | v1.0 |
| quick_tasks | 261220-p2b-repair-grouped-headers-in-an-isolated-pi | unknown | 2026-12-29 | v1.0 |
| quick_tasks | 261224-tmp-clean-api-gen-tests | missing | 2026-12-29 | v1.0 |
| seeds | SEED-261222-h7f | dormant | 2026-12-29 | v1.0 |
| uat_gaps | 02/02-UAT.md | diagnosed | 2026-12-29 | v1.0 |
| verification_gaps | 03/03-VERIFICATION.md | human_needed | 2026-12-29 | v1.0 |
| verification_gaps | 04/04-VERIFICATION.md | gaps_found | 2026-12-29 | v1.0 |
| verification_gaps | 05/05-VERIFICATION.md | gaps_found | 2026-12-29 | v1.0 |
| verification_gaps | 07/07-VERIFICATION.md | gaps_found | 2026-12-29 | v1.0 |
| verification_gaps | 08/08-VERIFICATION.md | gaps_found | 2026-12-29 | v1.0 |
| verification_gaps | 10/10-VERIFICATION.md | human_needed | 2026-12-29 | v1.0 |
| verification_gaps | 11/11-VERIFICATION.md | human_needed | 2026-12-29 | v1.0 |
| deferred_items | 105 entries of phases 3 to 11, each one with its outcome in `.planning/research/v1.0-CARRYOVER.md` (appendix). 29 are marked in their files. 76 are rows of tables, which the audit can only mark as resolved, so it will list them again. | acknowledged | 2026-12-29 | v1.0 |

## Session Continuity

Last session: 2026-12-22T01:04:08.877Z
Stopped at: Phase 10 complete — all phases complete
Resume file: None

---
phase: 25-phone-width-and-long-lists
plan: 03
subsystem: catalog
status: complete
workspace-tests: failed
tags: [adaptive-trigger, xaml, accessibility, focus, phone]
requires: []
provides:
  - State trigger initialization on both new and already live UserControl roots
  - Adaptive catalog samples with headless checks at 360, 390 and 412 px
  - Whole-page text checks and a pixel check at each Tab stop
affects: [25-04, 25-09]
actuals:
  tasks: 3
  commits: 6
  tokens: 38886
  plan_head_before: 898c8473df334f25a93bd525b9496c0eb641fc32
  plan_head_after: eb61f9e6dcd1ee0b2d2fbcbc9e66cf191a5fd79b
key-files:
  created: [apps/catalog/tests/phone_width.rs]
  modified:
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-xaml/tests/loader.rs
    - apps/catalog/tests/catalog_a11y.rs
requirements-completed: []
coverage:
  - id: D1
    description: Live and detached page loads evaluate state triggers against the correct window.
    verification:
      - {kind: integration, ref: "cargo test --locked -p uno-xaml --test loader", status: pass}
    human_judgment: false
  - id: D2
    description: All eleven catalog pages fit three phone widths at default scale.
    requirement: CTRL-06
    verification:
      - {kind: integration, ref: "cargo test --locked -p catalog --test phone_width", status: pass}
      - {kind: integration, ref: "cargo test --locked -p catalog --features compiled --test phone_width", status: pass}
    human_judgment: false
  - id: D3
    description: The catalog checks whole pages and all Tab stops, with explicit known gaps.
    verification:
      - {kind: integration, ref: "cargo test --locked -p catalog --test catalog_a11y", status: pass}
    human_judgment: false
completed: 2027-01-02
---

# Phase 25 plan 03

All eleven catalog pages fit 360, 390 and 412 px at the default text scale in both the loader and compiled builds. All 132 desktop captures matched the starting images byte for byte. The expanded accessibility tests also reproduced the gaps below.

## Changes and red runs

- **0adff386** starts triggers once after successful XAML construction of a UserControl, including Page and its subclasses. With no registered window, initialization waits until tree entry. Forced tree entry and trigger selection are unchanged. This follows WinUI at 14364e6c, parser.cpp lines 288–293 and VisualStateManagerActuator.cpp lines 619–645.
- The loader run before the fix recorded `a_component_loaded_into_a_live_page_starts_its_state_triggers ... FAILED`, `left: F64(300)`, `right: F64(420)`. The event connector path failed the same way. The final tests cover both paths, a detached component with a bad setter, switching windows and no window. See `25-03-red-triggers.log` and `25-03-green-loader2.log`.
- Lists originally placed its second column at 408–828 px. At 360 px it now occupies 24–336 px below the first. A live 899 → 900 → 899 resize restores the original wide column positions of 24–384 and 408–828, then returns to stacked columns. See `25-03-red-phone.log` and `25-03-phone1-final.log`.
- **e9444620** replaces fixed widths on RangeProgress, TextInput and CommandsLayout with capped grid columns. **0d6123f1** stacks the long rows in Buttons and Toggles and wraps the long label. **08bf6ba7** fits the FlyoutsDialogs launcher in a grid beside its title. The test clicks the launcher and the More button and checks the open dialog and Settings command. Back starts disabled, so the hit test enables it. The title can sit below either button.
- **Plan adjustment in ccf96e16**. The first full walk found seven more failing pages. In addition to the six expected pages, TabView placed Add at 351–383 px. Its center failed the hit test. Equal-width tabs use the available strip width before Add is laid out. The sample now sizes tabs to their labels and reduces the side margins below 900 px. Its generated file changed too. No control or shell code changed for this. See `25-03-red-pages.log`, `25-03-red-tab-hit.log` and `25-03-tabprobe.log`.

## Measurements

The rightmost control or text includes the page scrollbar and the custom header action. These values are window coordinates, in pixels. The desktop text columns count nonempty visible TextBlocks at 100% before and after expanding the walks. The Tab columns count stops checked for focus visuals, including shell stops.

| Page | Right at 360 before | After | Texts before | After | Tab before | After |
|---|---:|---:|---:|---:|---:|---:|
| Buttons | 778 | 359 | 10 | 11 | 1 | 8 |
| Toggles | 530 | 359 | 27 | 27 | 1 | 12 |
| RangeProgress | 424 | 359 | 5 | 5 | 1 | 7 |
| TextInput | 424 | 359 | 16 | 26 | 1 | 12 |
| Lists | 828 | 359 | 18 | 27 | 1 | 8 |
| Dropdowns | 359 | 359 | 13 | 13 | 1 | 6 |
| FlyoutsDialogs | 364 | 359 | 5 | 5 | 1 | 6 |
| CommandsLayout | 584 | 359 | 28 | 32 | 1 | 12 |
| NavigationView | 359 | 359 | 13 | 13 | 1 | 7 |
| TabView | 383 | 359 | 7 | 8 | 1 | 5 |
| Settings | 359 | 359 | 8 | 8 | 1 | 9 |

The width walk checks controls and text at the top and end of the page. It checks the bounds of nested horizontal scrollers and leaves their off-screen contents to horizontal scrolling. There are no page exclusions. At 390 and 412 the rightmost edge was 389 and 411 on each page. The old desktop walk was counted before replacing it, after the column edits, with matching 1024 px images. See `25-03-before-a11y.log`, `25-03-phone-header.log`, `25-03-phone-compiled.log` and `25-03-focused-final.log`.

## Accessibility and remaining findings

**eb61f9e6** checks every screen, overlapping a line when necessary. It checks each text by identity once and selects the second FlipView item to bring it into view. No text was taller than a screen. The scale walk checks layout at the requested width, including any overflow. The theme walk records overflow at 1024 and widens the window to check the remaining pixels. Both walks fail if a block remains unexamined. A new or stale known gap fails the corresponding test.

- At 1024 px with the navigation pane open, the long button, the second Lists column and the TabView Add glyph exceed the right edge. At 150% this also affects the grouped list's scrollbar arrows. The original desktop pixels and 900 px breakpoint are required by D-07.
- At 390 px the Add glyph overflows at 150% text scale. The Add glyph and Pinned label overflow at 200%. TabView needs to reserve space for Add as headers grow. The existing NavigationView Home and Mail exceptions for a closed compact pane remain.
- The original focus walk checked 11 stops. The new one checks 92. Four are partially outside the desktop window horizontally, comprising LongTextButton, the FlipView and grouped list items and Add. Fifteen have no system overlay by default, comprising two LottiePlayer stops, nine TextInput fields, two ComboBoxes and an editable field on Dropdowns, and SampleSplitView. The test records the default absence before temporarily requesting system visuals at those stops. Every stop then has two rectangles and pixels that change when the overlay alone is hidden and return when restored. This probe does not establish a visible default overlay at those stops. See `25-03-a11y-probe.log` and `25-03-focus2.log`.

## Verification

Logs and baseline captures are local in the ignored worktree `target/` under the `25-03-` prefix. The baseline hash is in `25-03-base.txt`. The loader and compiled baseline directories each contain 65 fresh catalog candidates plus the FlyoutsDialogs shell capture.

| Check | Result |
|---|---|
| Locked workspace build and strict all-target Clippy for catalog and workspace | Passed. See `25-03-build.log`, `25-03-clippy-catalog-final.log` and `25-03-clippy-final.log`. |
| XAML and visual state tests | 268 uno-xaml and 57 visual state manager tests passed. All 13 exact invocations passed with one test each. See `25-03-xaml1.log`, `25-03-vsm1.log` and `25-03-exact*.log`. |
| Page, touch, popup and compiled behavior suites | 44 loader and 30 compiled passes. The loader overflow binary contains zero tests by feature design. The compiled run exercised it. See `25-03-catalog2.log` and `25-03-compiled2.log`. |
| Accessibility, catalog focus and phone widths | 11 + 9 + 6 passed in each build. See `25-03-focused-final.log` and `25-03-focused-compiled.log`. |
| Fresh image comparisons | The Lists, column, row and header stages each matched the loader and compiled baselines byte for byte. At the last three stages the two builds also matched each other exactly for all 65 catalog images. See `25-03-*-compare.log`, `25-03-diff-*.log` and `25-03-verified.log`. |
| Image comparisons against Uno | 83 rendered images passed, plus existing evidence for `s01-scene.png` without a fresh render. See `25-03-image-diff.log`. |
| Generated pages and scope | `xaml-gen` produced eight page files. Coverage and helpers stayed unchanged. `xaml-check` passed, four pages have adaptive triggers, and no fixed 400 or 560 widths remain. No changes to references, goldens, sidecars, policies, budgets, Cargo.lock, shell, main, pages registry or browser code. |
| Locked workspace tests | **Failed** with exit 101. 6,979 passed, 11 failed, 1 ignored, 1 filtered. See `25-03-workspace.log`. |
| Port status from the unedited workspace log | Passed for closed phases 1 through 9. See `25-03-port-status.log`. |
| Gates | Stub, core purity and Skia passed. Plan gate against main with 25-01, 25-02 and 25-03 found zero issues. See `25-03-*-gate.log` and `25-03-core-purity.log`. |
| Windows dist hello | 7,051,776 bytes before and after. Growth 0 of 512 bytes, with 68,198 bytes left under 7,119,974. See `25-03-size-before.log` and `25-03-size-after.log`. |
| Size report | Passed. Compiled catalog 10,148,864 bytes, whole theme 10,498,048. See `25-03-size-report.log`. |
| WebAssembly Adapter | Passed all five groups, final line `ADAPTER_OK 5`, 12,395,803 Wasm bytes. See `25-03-adapter.log` and `25-03-adapter-node.log`. |

### Windows workspace failures

The Rust harness reported 6,975 passes. The separate `surface_loss_win32` runner passed four scenarios and failed eleven. Each failure reported zero readable points out of 100 on the disconnected desktop. The failures were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. No other target failed.

The existing documentation example in control_template.rs line 13 was ignored. Only `synthetic_touch_and_pen_streams_arrive_as_input_events` was filtered to avoid injecting input on the desktop. The local run covered Windows and the Wasm adapter. No macOS or Linux desktop run was performed.

## Desktop CI at `5fae876a`

[All 14 required checks](https://github.com/kazo0/uno-rust/actions/runs/53334156926) passed for [#32](https://github.com/kazo0/uno-rust/pull/32). The phone layout, header and keyboard focus tests passed on Windows, Linux x64, Linux ARM64 and macOS. [Windows CI](https://github.com/kazo0/uno-rust/actions/runs/53334156926/job/165171383745) passed all 15 surface scenarios and the touch and pen test without a skip.

All 65 compiled images matched the loader with zero pixel differences on both [Windows](https://github.com/kazo0/uno-rust/actions/runs/53334156926/job/165171383710) and [Linux](https://github.com/kazo0/uno-rust/actions/runs/53334156926/job/165171383650). Windows passed 83 fresh comparisons and one stored scene. The informational Linux step failed 71 of 83 comparisons to the reference set. The pixel counts and verdicts for all 83 matched [main at `d7ab2bc8`](https://github.com/kazo0/uno-rust/actions/runs/53327095464/job/165148839215). These results precede 25-04.

## For the orchestrator and owner

- [Browser verification](https://github.com/kazo0/uno-rust/actions/runs/53334156926/job/165176095978) passed at `5fae876a`, including Chromium catalog pairs and live behavior, Firefox and WebKit. [Catalog measurement](https://github.com/kazo0/uno-rust/actions/runs/53334156926/job/165185408855) passed too. The separate [upstream benchmark](https://github.com/kazo0/uno-rust/actions/runs/53334156926/job/165186388693) failed the fourth cold start of Chefs and was submitted for a rerun.
- Add the desktop and enlarged-text findings above to the owner's list. In particular, between 900 and about 1,170 px an open pane can leave less than the 852 px needed by Lists.
- As in WinUI, a page loaded against a wide root and then entered into a different narrow window with no matching trigger can retain the wide state. A narrow state from width 0 avoids that two-window case.
- D-08 leaves new phone references for the owner to decide. Requirement completion and central planning updates belong to the orchestrator.

## Self-Check: PASSED

All six implementation commits are present. The phone suite is tracked, the generated files match the XAML and the protected paths are unchanged. The workspace remains red on the eleven Windows scenarios above.

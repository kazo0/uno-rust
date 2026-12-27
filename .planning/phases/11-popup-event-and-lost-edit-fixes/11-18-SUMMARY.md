---
phase: 11-popup-event-and-lost-edit-fixes
plan: 18
status: complete
subsystem: scrolling
tags: [scrollviewer, scrollbar, mouse, visual-states, theme-resource, measure]
requires: [11-15, 11-16, 11-17]
provides:
  - scroll bars that the mouse can use with the default auto-hiding setting, on a page and in a long menu
  - strings behind ThemeResource that become the type of the property, in the loader and the compiled build
  - replayed pointer moves that carry is_generated
  - an idle measurement that opens TextInput again, with a test for its click point
affects: [every ScrollViewer with the default auto-hiding setting, every ThemeResource that names a string]
actuals:
  tokens: 24535
  tasks: 4
  commits: 15
  plan_head_before: 4acf3c1f0b2b5403c189f947a09691bdb8bb3d10
  plan_head_after: ff47f91cc57d9d3e8f163a6318cb923bccbeba1c
tech-stack:
  added: []
  patterns: ["the hide delay is in the template; the control has no timer", "the XAML string converter reaches uno-styling as an installed function pointer"]
key-files:
  created:
    - crates/uno-theme-fluent/tests/scroll_indicators.rs
    - crates/uno-theme-fluent/tests/theme_resource_strings.rs
    - tracking/deviations/11-18-scroll-indicators.md
    - .planning/phases/11-popup-event-and-lost-edit-fixes/deferred-items.md
  modified:
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_bar.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-styling/src/lib.rs
    - crates/uno-xaml/src/loader.rs
    - crates/uno-theme-fluent/src/lib.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-theme-fluent/tests/template_contract.rs
    - crates/uno-theme-fluent/tests/contract/ScrollViewer.json
    - tools/wasm/scenarios/measure.mjs
key-decisions:
  - A string behind ThemeResource goes through uno_xaml::type_registry::convert_string, the function that StaticResource already uses in both builds, and not through the smaller converter in uno-binding.
  - The converter is installed at three places, because no single one runs before the first resource in every build.
requirements-completed: []
completed: 2026-12-27
---

# Phase 11 Plan 18: Scroll bars that the mouse can use Summary

**With the default setting and the unmodified Fluent theme, the mouse can now drag the thumb and press the arrows of a scroll bar, on a page and in a long menu, with the loader and with the compiled theme.** The bar hides 2 s after the last move, touch shows only the touch indicator, and an app at rest asks for no frames. All tests pass, and no golden candidate changed.

The plan first stopped at a blocker outside its files. The orchestrator then added Task 4, which removes it.

## Commits

| Commit | What |
| --- | --- |
| `28793f3e`, `f09d1d70` | Task 1: test and fix, replayed moves are marked as generated |
| `ec892875`, `7e251bfd` | Task 2: test and fix, the indicator states and the deviation record |
| `69b3e0ad`, `90f3ed72`, `d6a28e8d` | Task 3: test and fix of the click point (y 200 to 224), `deferred-items.md` |
| `36f700ba`, `59b449b9` | docs: the summary of the stop |
| `864b9abf` | docs: Task 4 in the plan |
| `9d494f0d`, `add1b287` | Task 4: test and fix, strings behind ThemeResource |
| `84f19319` | docs: the "Known defect" paragraph is gone |
| `11a1d9fd` | test: the template contract runs the `BeginTime` of the separator states |
| `ff47f91c` | docs: the failed conversion in the deviation record, the files of Task 4 in the plan |

## Task 4: strings behind ThemeResource

**Cause.** The Fluent template gives its delays as `KeyTime="{ThemeResource ScrollViewerSeparatorContractDelay}"`, an `x:String`. The four writes in `theme_resource.rs` handed the string to the property and dropped the `TypeMismatch`. The delay was 0 s, so the bar hid in the call that showed it.

**WinUI.** `SetThemeResourceBinding` hands the resolved value to `SetValue` (`Theming.cpp:389-393`). `SetEffectiveValue` repackages it (`PropertySystem.cpp:1567`): a `CString` becomes its text (`ValueBuffer.cpp:97-100`) and goes through the type converter of the property (`RepackageValue_String`, 1110-1175), `Auto` for lengths included. A string that does not convert fails the call.

**Fix.** One private function, `write`, does all four writes. A string goes through the installed converter, unless the property takes a string or `Object`. If the conversion or the property refuses the value, a `ThemeResourceUnresolved` record says why, and the property keeps its next base value.

**Where the converter is installed.** It is `uno_xaml::type_registry::convert_string`, which `{StaticResource}` uses in both builds.

| Build | Place |
| --- | --- |
| Loader | `install_styling_loader` in `uno-xaml/src/loader.rs`, which every load runs |
| Compiled, Fluent theme | `install_compiled` in `uno-theme-fluent/src/lib.rs`, before the first unit is built |
| Compiled, no Fluent theme | the generated `register_all` (`uno-xamlc/src/emit/mod.rs`; 15 generated `mod.rs` files got one line) |

This is not the place that the task named, uno-element with the converter of uno-binding. That one does not know `Auto`, and in a compiled app it makes no `FontFamily`, `Geometry`, `ImageSource` or `IconElement` from a string. `{StaticResource}` does all of these. By reading, uno-element also has no place that runs before the first resource in every build: its present installs are in `content_root.rs`, when a root is set.

**What remains.** A host that uses neither the loader, nor `install_compiled`, nor a generated `register_all` has no converter, for example one that builds its tree in code only. There a string is refused as before, but strict mode now records it and the property keeps its next base value.

**Object-typed targets** (brush, font, image, geometry, icon, key spline) convert in both builds, exactly as with `{StaticResource}`.

**Diagnostics in the Fluent theme and the catalog: none.** A temporary test, since deleted, opened the 11 catalog pages in Light, Dark and HighContrast in strict mode, in both builds, and found no `ThemeResourceUnresolved` record. It opened no popup, flyout or dialog. For those there is a text search in the corpus: every attribute that names an `x:String` through `{ThemeResource}` is a time (KeyTime, Duration, BeginTime) or a glyph. `cargo xtask xaml-strict` passes.

## Red results

| Test | Before the fix | Now |
| --- | --- | --- |
| Task 1, 2 tests in `uno-element/tests/scroll_viewer.rs` | failed: `is_generated` was false for the replayed move | pass |
| Task 2, `scroll_indicators.rs`, both builds | 17 of 22 failed: `IndicatorMode` 0 instead of 2, "the drag scrolled to 0" | 23 of 23 pass |
| Task 2, 2 new tests in `flyout_mouse.rs`, both builds | failed: "scrolled to 0 of 910" | 12 of 12 pass |
| Task 3, the idle click in `catalog_pages.rs` | failed: opened `catalog.RangeProgressPage` | passes |
| Task 4, `theme_resource_strings.rs`, loader | 6 of 7 failed: `Duration` `Automatic`, `Padding` 0, `Width` NaN, no diagnostic | 7 of 7 pass |
| Task 4, the same, compiled | 7 of 8 failed | 8 of 8 pass |
| Task 4, `uno-xamlc/tests/emit_pages.rs`, no loader and no theme | failed: `Padding` 0 | passes |
| Task 4, `uno-styling/tests/theme_resource.rs`, next base value | failed with the conversion switched off | passes |

A string on a string property (`Glyph`) passed before and after, as intended.

## An existing test that changed

`contracts_loader_backend` and `contracts_compiled_backend` in `template_contract.rs` failed after Task 4: the states `ScrollBarSeparatorExpandedWithoutAnimation` and `ScrollBarSeparatorCollapsedWithoutAnimation` "changed no value". They compare the values in the moment of the state change. The template gives these animations a `BeginTime` of 0.4 s and 2 s, and they passed only because that was 0. In WinUI a timeline has not started before its `BeginTime` (`Timeline.cpp:922`), and the VSM only seeks a new storyboard to time zero (`VisualStateManagerActuator.cpp:596-602`). The test now runs the animations for up to 3 s before it says that a state changes nothing. Both states stay in the contract. This applies to the contracts of all controls: a state may now change its first value up to 3 s after it is entered. The note in `ScrollViewer.json` is corrected.

No other existing test changed its expectation.

## Checks

| Check | Passed | Failed | Ignored |
| --- | --- | --- | --- |
| uno-element, all | 3381 | 0 | 1 |
| uno-host-headless, all | 32 | 0 | 0 |
| uno-theme-fluent, all, loader | 276 | 0 | 0 |
| uno-theme-fluent, all, compiled | 282 | 0 | 0 |
| uno-styling, uno-binding, uno-xaml, uno-xamlc | 796 | 0 | 0 |
| catalog, the 4 targets of Task 3 | 55 | 0 | 0 |
| catalog compiled, the 4 targets of Task 3 | 25 | 0 | 0 |
| all other workspace packages, the whole catalog included | 1072 | 0 | 0 |

- **Goldens:** all render tests pass, `image-diff --all` gives 84 goldens, 0 failed, and the compiled candidates match those of the loader. **No candidate changed:** all 84 of the loader and all 65 of the compiled build are byte-identical to the copies from before Task 1. Nothing under `tests/golden*`, no policy and no budget changed.
- clippy for the workspace, core-purity, stub-gate, xaml-check, xaml-strict and `template-contract --check` pass. Size is 6,899,200 bytes, 220,774 under the budget; the gate builds only `hello`, so the size of the compiled catalog and of the WebAssembly build is not measured. `Cargo.lock` did not change.
- Not run: `port-status` and the browser.

## Fixed coordinates in the catalog shell

- `tools/wasm/scenarios/measure.mjs`, `idleWindow`: the one that 11-16 moved, fixed. The TextInput item is at y 204 to 244 at 1100x800.
- `tools/wasm/scenarios/input-fonts.mjs`: points in its own test scene.
- `playwright.mjs` and `catalog.mjs`: the 1024x720 clip of the screenshots, no click.

Idle figures measured between 11-16 and this plan are of the page RangeProgress and are not valid.

## Upstream tests (D-03)

No upstream test covers this. `Given_ScrollBar.When_Touch_Panned_Then_Thumb_Is_Still_Draggable` needs an option that only Uno has and stays `n/a`. WinUI's `ScrollViewTests` are for ScrollView, which is not in the port. No row in `tracking/` said that the indicator states are missing.

## Deviations from the plan

1. **The converter of Task 4** is `convert_string` from uno-xaml, installed at three places, instead of the converter of uno-binding installed from uno-element. The reasons are above.
2. **Files beyond the list of Task 4:** `uno-xaml/src/loader.rs`, `uno-theme-fluent/src/lib.rs` and `uno-xamlc/src/emit/mod.rs` with its generated files for the installation, and `template_contract.rs` with `contract/ScrollViewer.json` for the changed expectation. All are now in `files_modified`.
3. **One more test and rule:** a second press on the thumb without a move keeps the bar, as `OnScrollBarThumbDragStarted` does (`ScrollViewer_Partial.cpp:5473-5490`). It needs a handler for `PointerPressed`.
4. **The handlers for Moved, Exited and Pressed also get handled events**, because they are virtual methods in WinUI.
5. **The unload test waits longer than first written.** Finite storyboards run for up to 0.93 s after the page is replaced, when the ScrollViewer is already gone. From the times in the ScrollBar template they are its own; the owner was not identified directly. A delay of 2 s that stays behind would still fail the test.
6. **More points in the deviation record:** `m_showingMouseIndicators` is not ported, a panel that scrolls in logical units shows no bar for the wheel without a move, and a string that does not convert is a diagnostic instead of a failed load.
7. **Order of the commits.** Task 3 was committed before the code of Task 2. The branch is green from `11a1d9fd` on: the new tests of Task 2 fail from `ec892875` until `add1b287`, and the template contract tests from there until `11a1d9fd`.

## Open points

- **Browser checks for CI**, before CTRL-01 and CTRL-02 are ticked: `node tools/wasm/test.mjs catalog --case references`, and in the live case `visit.Buttons.idle`, `edit.focus` and `after.focus`.
- `port-status --check` with the log of the full suite after the merge.
- **Found on the way, not examined:** a VisualState setter with `Target="Box.Padding"` does not resolve when the state groups are on the content of a UserControl that is written inline in a Page. It fails with a literal value too, so it is not caused by this plan. It has a row in `deferred-items.md`.
- `deferred-items.md` has the ToolTip and CommandBar/AppBar nesting from 11-17.

## Self-Check: PASSED

All commits above are ancestors of HEAD and all files named above exist.

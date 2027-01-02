---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 06
subsystem: object-model
tags: [property-system, validation, animation, panels, memory]

requires:
  - phase: 28-01
    provides: "diagnostic records and the guard for handlers"
provides:
  - "A number that WinUI refuses is refused at the write, with an error for the line of the app that wrote it"
  - "The same check for animated values, before anything is stored"
  - "A VariableSizedWrapGrid whose memory depends on its items and not on its numbers (MAX_LINE, MAX_CELLS)"
affects: [28-05, 28-08, 28-10, 14]

actuals:
  tokens: 24009
  tasks: 2
  commits: 2
  plan_head_before: 21524315bbfc9fb5d4ecfec81f3392c60cabd4d4
  plan_head_after: a0a5703ae4b53b695e4e4267aaf1601179e137f0

tech-stack:
  added: []
  patterns:
    - "A new property with limits gets its id in validate_float_value or in one of the three functions beside it, in property_system.rs; a property of an app is never checked"
    - "A test file with its own counting allocator asserts the highest memory of one case"

key-files:
  created:
    - crates/uno-props/tests/number_checks.rs
    - tracking/deviations/28-06-animated-values-that-are-refused.md
    - tracking/deviations/28-06-cells-of-a-wrap-grid.md
  modified:
    - crates/uno-props/src/property_system.rs
    - crates/uno-types/src/grid_length.rs
    - crates/uno-element/src/variable_sized_wrap_grid.rs
    - crates/uno-element/src/variable_sized_wrap_grid_occupancy_map.rs
    - crates/uno-element/tests/panels_vswg.rs
    - crates/uno-anim/tests/key_frames.rs
    - crates/uno-binding/tests/binding_expression.rs
    - crates/uno-types/tests/converters.rs

key-decisions:
  - "Numbers are judged as f32, as in WinUI, so 1e300 counts as infinity"
  - "An animated number that is refused leaves the last value and the animation goes on; WinUI ends the tick"
  - "A line of the wrap grid has at most 65,536 places and a map at most 4,194,304 cells; what reaches further is cut, with one diagnostic record"

requirements: [OBJM-10]
requirements-completed: []

completed: 2027-01-01
status: checkpoint
---

# Phase 28 Plan 06: Number Checks and the Memory of the Wrap Grid Summary

**A wrong number is refused at the line of the app that wrote it, for the 63 properties where WinUI refuses it and the port did not. No item size and no span can fill the memory through a VariableSizedWrapGrid any more.**

**One check is red at the end: `surface_loss_win32`, 5 of its 8 tests. The code of this plan does not cause it: the sources of BASE are red too now. But a test run of this plan very likely does. A red run that was not bounded filled the memory of the PC, and the part of Windows that draws the windows crashed. See "The red check".**

OBJM-10 is not ticked; the orchestrator does that.

## Commits

| Commit | What |
|--------|------|
| a75ebcb6 | fix: numbers are refused at the property, where WinUI refuses them (Task 1) |
| a0a5703a | fix: a VariableSizedWrapGrid needs memory for its items, not its numbers (Task 2) |

## Task 1: each property

"Number" below means neither NaN nor infinity. Each value is looked at as f32.

| Properties | Rule | State |
|---|---|---|
| FrameworkElement.Width, Height | 0 or more, or NaN for auto | was there; now as f32 |
| FrameworkElement.MinWidth, MaxWidth, MinHeight, MaxHeight | 0 or more, infinity allowed | was there; now as f32 |
| RowDefinition.Height, ColumnDefinition.Width (GridLength) | `GridLength::is_valid` | was there; now as f32 |
| RowDefinition.MaxHeight, ColumnDefinition.MaxWidth | 0 or more, infinity allowed | added |
| RowDefinition.MinHeight, ColumnDefinition.MinWidth | number | added |
| UIElement.Opacity, Brush.Opacity, GradientStop.Offset | number | added |
| ListViewItemPresenter and GridViewItemPresenter: DisabledOpacity, DragOpacity, ReorderHintOffset | number | added |
| FontSize of TextBlock, RichTextBlock, TextElement, Control, ContentPresenter | number above 0 | added |
| LineHeight of TextBlock, RichTextBlock, ContentPresenter, Block | number | added |
| TextIndent of RichTextBlock, Paragraph | number | added |
| Shape.StrokeThickness, StrokeMiterLimit, StrokeDashOffset; Line.X1, Y1, X2, Y2; Rectangle.RadiusX, RadiusY | number | added |
| StackPanel.Spacing, Grid.RowSpacing, Grid.ColumnSpacing | number | added |
| Popup.HorizontalOffset, VerticalOffset | number | added |
| PlaneProjection: LocalOffset, Rotation, CenterOfRotation, GlobalOffset, each X, Y, Z | number | added |
| Grid.Row, Grid.Column | 0 or more | added |
| Grid.RowSpan, Grid.ColumnSpan | 1 or more | added |
| Padding of TextBlock, RichTextBlock, Border; BorderThickness of Border, Grid, ContentPresenter, StackPanel, RelativePanel | no side below 0 (NaN passes, as in WinUI) | added |
| Border.CornerRadius | each corner a number, 0 or more | added |

63 were added (50 floats, 4 of Grid, 8 thicknesses, 1 corner radius). None was left out. A test walks through every other float property of the model and sees that it still takes every number. Properties that an app registers are never checked.

An animated value is checked before it is stored; the record `28-06-animated-values-that-are-refused.md` says how WinUI differs.

No code of the framework itself writes a number that is now refused. A temporary print at the refusal, over the tests of uno-types, uno-element, uno-xaml, uno-theme-fluent and the catalog (4847 passed), showed only writes that existing tests make on purpose.

## Task 2: memory and cells

- The highest number of cells in the cases with `i32::MAX` is 4,194,304 (16 MiB). While the list grows the test holds at most 26,624 KiB. Each case ends in 0.35 s or less.
- The highest working set of the test process is 28,112 KiB, against 2,556 KiB for an ordinary test. That is 25 MiB more; the plan allows 64.
- A tiny ItemWidth (0.000001 in 1,000 px) needs 1 KiB.
- `ordinary_grids_are_as_before` compares 2,000 made-up grids with a copy of the old map, keys included. All are the same.

## The red runs

**Numbers, old code:** `299 of 728 rows are wrong`; 4 of 7 tests of `number_checks` failed. In `key_frames` 3 failed (`left: NaN right: 3.0`, `left: NaN right: 7.0`, `-8.08 at 150 ms is refused`). In `binding_expression` 1 failed (Width took 1e300).

**Wrap grid, old code, with bounded numbers:**

| Case | Result |
|---|---|
| ItemWidth 0.001 in 1,000 px: 1,000,000 rows | 64,001,808 bytes, 655 ms |
| A span of 100,000 | 2.15 s, `must end in two seconds` |

Not measured, from reading: the old code asks for 1,000,000,000 rows for ItemWidth 0.000001 in 1,000 px, and for up to 4,294,967,295 for spans of `i32::MAX`.

The first red run was not bounded, although the plan asks for it: one test with `i32::MAX` was still in it, against the old code. It ran from 11:49:42 until the session ended, and it very likely filled the memory of the PC (see "The red check"). It was then taken out of the red run.

**Mutation:** with a line one place too short (`.min(tile_count - 1)`) `ordinary_grids_are_as_before` fails (`item 3 ... left: x 10, y 35 ... right: x 0, y 56`), and so does `nan_item_size_uses_first_child_desired_size`. The code was put back.

## Checks on a0a5703a

| Check | BASE | Now |
|---|---|---|
| Workspace tests | 6573 passed, 0 failed, 1 ignored | 6591 passed, 1 ignored, and 5 tests of `surface_loss_win32` failed (that file has its own runner and is not in the sum) |
| uno-theme-fluent, compiled | 552 passed | 552 passed, 0 failed |
| catalog, compiled | 112 passed | 112 passed, and the same 5 failed |
| `panels_vswg` | | 14 passed in 13.40 s; `--release` 14 passed in 0.43 s |
| clippy, port-status, stub-gate, core-purity, skia-gate | exit 0 | exit 0, no line with `warning:` |
| clippy for x86_64-unknown-linux-gnu | | exit 0; one warning of a manifest, an unused dependency `uno-host-headless` in uno-host-win32, which this plan did not touch |
| image-diff | 83 goldens, 0 failed | 83 goldens, 0 failed, 1 more not rendered |
| Candidates, byte for byte with BASE | | the same: 84, and 65 compiled |
| size | 7,027,712 | 7,028,736 (+1,024; the limit is 7,119,974) |
| wasm Adapter | | `ADAPTER_SMOKE_OK groups=5` |

`git diff --stat 21524315` is empty for `tests`, `image-diff-policy.toml`, `size-budget.toml` and `Cargo.lock`, and for the five test files that the plan names. No expectation of an upstream test changed.

## The red check

`surface_loss_win32` opens real windows and reads their pixels back with `GetPixel`. `creation_fails`, `lost_then_software`, `lost_then_again`, `empty_frames` and `close_order` now end with `only 0 of 100 points of the window were readable`. The other three pass. It was so in each of six runs, two of them alone.

**Control:** the same test with the sources of BASE (the four changed source files put back, then restored) fails in the same five tests with the same words.

What happened on 2027-01-01, from the files of the runs and the event log of Windows:

| Time | What |
|---|---|
| until 11:02 | `surface_loss_win32` is green on BASE, in two runs |
| 11:49:42 | The red run that was not bounded starts |
| 11:54:30 | Windows reports that virtual memory is low |
| 11:54:36 | `dwm.exe`, which draws the windows, ends with c00001ad (memory exhausted), and two other programs of Windows end too |
| by 11:54:54 | The session of the agents was started again |
| from 12:00 | `surface_loss_win32` is red, on this code and on BASE |

The desktop session of the tests has no `dwm.exe` since then. That this is why no pixel can be read, and that the red run filled the memory and not another program, is very likely but not proven: nobody measured the memory of the run.

- Every worktree on this PC should see the same red, also 28-05 and 28-07.
- It was not repaired. Signing in to the desktop session again, or a restart, should bring `dwm.exe` back; that is for the owner.
- Until then two commands of the plan (the catalog tests and the workspace tests) do not end with 0 here. CI, or this PC after the repair, has to show `surface_loss_win32` green.

## Deviations from Plan

1. **Files outside the list.** `crates/uno-types/src/grid_length.rs` (`is_valid` looks at the value as f32, so a GridLength of 1e300 is refused) with a test in `converters.rs`; a test in `crates/uno-binding/tests/binding_expression.rs`; two rows in `deferred-items.md`.
2. **The groups of properties came in one step** and not one after the other. The temporary print took the place of the single runs.
3. **An item is cut after its place is found, not before.** The rule of the plan ("does not fit behind the highest line in use") would also cut honest items beside a long first item.
4. **The search for a place reads only its own line.** An item that covers a later line behind the cursor began in an earlier one, so it covers this line too. The comparison with the old map agrees.
5. **Sums of spans stay in u32 and saturate.** Both limits are far below that.
6. **200,000 items are tested at the map** and not with 200,000 elements.
7. **The record comes again after a layout without a cut**, as in 28-05, and not when the numbers change.
8. **The old map is dropped before the new one is made**, so there are never two. WinUI does this too.
9. **Signatures.** `fill_current_item_rect` is private, `BLOCK_SIZE` is gone, and the getters of `OccupancyBlock` take `&self`.
10. **The test with tiny sizes turns `UseLayoutRounding` off on its items**, because rounding makes 0.000001 px to 0.
11. **The first red run of the wrap grid was not bounded**, and very likely filled the memory of the PC (see "The red check").

## How 28-05 and 28-06 meet

28-06 refuses a number when the app writes it. 28-05 replaces NaN and infinity by 0 when a size that code computes reaches Measure or Arrange. A Width of NaN still means auto and goes through both. Both use the kind `NumberReplaced` and both write one record until a layout is clean. They share no source file; only `deferred-items.md` may conflict at the merge. Together they close CO-55: the properties and the wrap grid here, Measure and Arrange there.

## Findings

- The arrow keys of a VariableSizedWrapGrid never find a neighbour, because a copy of the index is moved. Nothing calls the function yet. In `deferred-items.md`.
- A Thickness with NaN is not equal to itself, so writing it again counts as a change. In `deferred-items.md`.
- A theme resource at the level of an animation that is now refused clears the animated value (`write` in `theme_resource.rs`). Not changed.

## Notes for the plans that follow

- **Merge with phase 14:** the comment in `write_current_value` (`crates/uno-anim/src/animation.rs`) says that WinUI drops a refused write and goes on. WinUI ends the tick. The line was left alone on purpose, because phase 14 changes that file; the record has the facts.
- A page or a control that writes a negative Padding, a FontSize of 0 or a Grid.Row below 0 now gets an error.

## Not checked

- The test with injected touch and pen was skipped (the desktop session is disconnected).
- macOS, and Linux at run time.
- A page in the browser; only the wasm Adapter was built and run.
- Very small and very large font sizes with real fonts. A probe ended without a hang, but its fixture had no fonts, so it says little.

## Self-Check: FAILED

- Files named above exist, and both commits are ancestors of HEAD: yes.
- No golden changed: yes.
- Every command of the plan ends with 0: **no**, because of `surface_loss_win32`, which is red on BASE too since the memory of the PC ran out.

---
phase: quick-261222-stg
plan: 01
subsystem: frame-pipeline
tags: [performance, metadata, visual-sync, composition, dirty-flags]
status: complete
requires: []
provides:
  - Direct slot lookups for static types and properties in uno-meta
  - Per-object sync and record flags (uno_props::visual_sync), marked where the change happens
  - Incremental element-to-visual sync and record walk
  - Debug-only check that panics on a stale visual or a missed recording (uno-element sync_check)
affects: [frame cost on every host, anything that adds an input to an element's visual]
tech-stack:
  added: []
  patterns:
    - "A new input of an element's visual must mark (visual_sync) or pin; the debug check says when it does not"
key-files:
  created:
    - crates/uno-props/src/visual_sync.rs
    - crates/uno-props/tests/visual_sync_flags.rs
    - crates/uno-element/src/sync_check.rs
  modified:
    - crates/uno-meta/src/metadata_api.rs
    - crates/uno-meta/src/dynamic_metadata.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/tests/visual_sync.rs
key-decisions:
  - "A child newly shown under an element is synchronised with its whole subtree"
  - "prepare_frame asks for another frame when marks are left after the second sync pass"
requirements: []
completed: 2026-12-22
actuals:
  tokens: 35367
  tasks: 3
  commits: 3
plan_head_before: c86ba668eb40014089263402ad5b5a273bf2c6c4
plan_head_after: a04f2328ccce248fc813525aea5ccd10f1258b53
---

# Quick task 261222-stg: Cut the per-frame CPU cost Summary

An unchanged frame now visits no element in the sync and record walks, and metadata lookups by ID
are direct. On this Mac, `prepare_frame` on an unchanged 821-element tree went from 6.6 ms to
0.2 µs. On an iPhone 14, an unchanged landscape frame went from 10-18 ms to 4-5 ms, and every
catalog page now scrolls at 57.7 fps or more (Lists was 28.6, NavigationView 39.1).

## Commits

| Task | Commit | What |
|---|---|---|
| 1 | `cce319d6` | Static types and properties are looked up by index |
| 2 | `66b036f9` | Marks at every input, and the debug check, with the full sync still running |
| 3 | `a04f2328` | Incremental sync and record walks, with tests |

## Timings (release, this Mac)

Tree: 821 elements (20 canvases of 20 bordered texts in a StackPanel). Time per frame, best of 3
runs of 1000 frames. The program was run twice per build and the runs agreed within 4%. "Before"
is `c86ba668`. The benchmark is not committed.

| Case | Before | After |
|---|---|---|
| `prepare_frame`, nothing changed | 6635 µs | 0.22 µs |
| `prepare_frame`, one `Canvas.Left` changed | 6897 µs | 199 µs |
| `frame`, nothing changed | 6813 µs | 89 µs |
| `frame`, one `Canvas.Left` changed | 7097 µs | 291 µs |

What is left of an unchanged `frame` is the compositor's commit, which this task does not touch.

## Timings (iPhone 14, iOS 26.6.1, release, Metal, landscape)

The spike host of `spike/ios` on the old and the new core, back to back on 2026-12-23. fps is from
display presentation times during a simulated drag. "Unchanged" is CPU plus GPU for a forced redraw.
The second new-core run agrees with the first. Logs are in `evidence/`.

| Page | fps before | fps after | CPU per scrolled frame, before | after | Unchanged, before | after |
|---|---|---|---|---|---|---|
| Buttons (does not scroll) | 58.0 | 60.0 | 8.6 ms | 2.4 | 11.2 ms | 4.6 |
| Toggles | 57.0 | 60.0 | 12.9 | 2.9 | 14.8 | 4.7 |
| RangeProgress | 57.7 | 59.2 | 9.9 | 2.3 | 11.0 | 4.4 |
| TextInput | 52.8 | 59.2 | 17.3 | 3.5 | 17.0 | 4.7 |
| Lists | 28.6 | 59.2 | 29.4 | 4.7 | 16.7 | 4.2 |
| Dropdowns | 57.7 | 60.0 | 10.1 | 1.3 | 11.4 | 4.2 |
| FlyoutsDialogs (does not scroll) | 60.0 | 60.0 | 7.7 | 1.0 | 9.5 | 3.9 |
| CommandsLayout | 54.0 | 60.0 | 17.2 | 3.3 | 17.1 | 4.7 |
| NavigationView | 39.1 | 57.7 | 21.0 | 3.2 | 18.0 | 4.6 |
| TabView (does not scroll) | 60.0 | 59.6 | 10.0 | 1.5 | 12.7 | 5.1 |
| Settings | 57.7 | 60.0 | 9.3 | 1.2 | 10.4 | 4.0 |

NavigationView still has one frame of about 100 ms per run (190 ms before); its cause was not
looked for.

## Table sizes

`PROP_SLOTS` is 21,644 bytes. `PROPS_BY_ID`, which `metadata_api.rs` no longer reads, is 22,296
bytes. No linked binary was measured; `cargo xtask size` has no macOS entry.

## Pinned cases (synchronised on every frame)

- An element whose visual was handed out, through `ElementCompositionPreview` (also its C ABI
  export) or the public `UIElement::visual`. Only `apps/hello` calls that outside tests. App code may write to it, and the sync overwrites that as before.
- An element whose `Clip` holds a geometry.
- An element that shows a child whose `parent()` is another object: the popup root while a popup
  is open, and `ItemsRepeaterScrollHost`. Pinned for the sync and the record walk.

## Found beyond the plan's table

- **A child newly shown under an element.** It was not enumerated while something above it
  changed, so its whole subtree is synchronised, and its pending recordings are reachable from the
  element that shows it. This is what makes a popup reopened after a change correct.

No other missing input was found: the shadow check of Task 2 reported nothing in the suite.

## Verification

| Check | Result |
|---|---|
| Baseline, origin/main workspace | 4732 passed, 2 failed, 1 ignored |
| Task 2 workspace, before the clean-up below | 4751 passed, the same 2 failed, 1 ignored |
| Task 2 workspace, exact commit `66b036f9` | every test that passed in the run above passed, the same 2 failed (run in three parts, because the Mac slept and the first run hit its time limit) |
| Task 3 workspace | 4773 passed, the same 2 failed, 1 ignored |
| uno-element in release, before the last test change below | 2955 passed, 1 baseline failure, 1 ignored |
| Workspace, exact final commit `a04f2328`, run in three parts | 4774 passed, the same 2 failed, 1 ignored |
| Workspace after merging origin/main `22b24bdb` and adding the two right-to-left tests, three parts | 4776 passed, the same 2 failed, 1 ignored |
| 83 rendered catalog images against origin/main, both on this Mac | byte-identical |
| `visual_sync` tests, final commit, debug and release | 27 passed |
| Checker reports in any run | none |
| clippy, workspace, all targets, `-D warnings` | exit 0 |
| Release build of uno-element | no warnings; the checker's strings are not in the library |
| stub-gate, core-purity, api-gen check | exit 0 |
| Diff of bindings, uno-capi, Cargo.toml, Cargo.lock, generated.rs against origin/main | empty |

The two failures, both in the baseline: `ellipse_stroke_edge_does_not_bleed_fill` (uno-element,
`shapes`) and `composition_underline_golden` (uno-host-headless, `text_input`).

After the first Task 2 workspace run, a diagnostic print was removed, the checker's condition was
rewritten and `ui_element.rs` got the return value Task 3 reads (so `a04f2328` does not touch that
file). The exact commit was then run on its own.

After the Task 3 workspace run, a comment in `visual_sync.rs` was corrected and two tests in
`tests/visual_sync.rs` were changed: one added, and the GridView one split over three items. No
other code changed. The orchestrator then ran the whole workspace on the final commit.

Are the tests able to fail?

- With the walks forced to visit everything, the four tests that assert visit counts fail.
- With each mark switched off in a copy, the committed tests catch 11 of the 20 switches. The
  other nine (`set_parent`, theme, frozen Foreground, brush release, live-tree enter, GridView
  selection, the entry marks of `invalidate_measure` and `invalidate_arrange`, layout transform)
  changed nothing visible, there or in the random test below. They overlap with another mark or
  guard a case no test reaches. The same exercise against the older uno-element tests was stopped
  after 10 switches.
- The random-mutation test ran 30,000 frames over 200 random trees (property, transform, clip,
  brush, popup, reparent, scale and snapshot changes) without a checker report. It is not
  committed.

## Right-to-left, checked after the task (2026-12-23)

An element's mirror depends on objects above it, which can change while the element does not:

- **An ancestor's FlowDirection.** The change marks the ancestor's whole subtree, so an element with
  its own direction and a TextBlock under it are synchronised too. Three marks overlap here (the
  inherited-property change, the flipped matrix, and the sync that sees the flip).
- **An ancestor's width.** The mirror is about the element's own width, so a descendant's matrix does
  not change. The ancestor's matrix does, and the descendant moves with it without being visited.

`tests/visual_sync.rs` covered direct children only. Two tests were added (`8d121337`): one widens
a mirrored ancestor and checks that nothing inside it is visited and that it is drawn in the new
place; the other changes the direction and width of two nested layers in six steps and compares
each picture with a newly built tree. With all three marks switched off in a release build, the
second one fails. No product code changed.

## Deviations from the plan

- `prepare_frame` returns "another frame is needed" when marks remain after the second pass.
  Without it, a host that draws on demand would keep a stale visual until something else asks for
  a frame.
- The "newly shown child" rule above.
- Task 3 was drafted in a scratch copy while the first Task 2 workspace run was still going. It
  was applied to the branch after that run was clean and Task 2 was committed.
- `element_composition_preview.rs` did not need a change: it goes through `UIElement::visual`,
  which sets the exposed flag.
- The test for a record hook that invalidates a later element uses a test class. No hook in the
  tree invalidates another element directly.

## Not verified

- Frame times on any device other than the iPhone 14, page-change time, and use by hand on the phone.
- Windows and Linux: tests, size budgets and Windows-only tests. CI covers these.

## Self-Check: PASSED

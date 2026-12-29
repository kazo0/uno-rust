---
phase: 05-input-focus-gestures-and-popups
plan: 28
subsystem: input-focus-popups
tags: [c-abi, live-tree, content-root, window-lifecycle, validation, tdd]
gap_closure: true

# Dependency graph
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: Phase 5 host contract (uno_window_*), ContentRoot/live tree and the 05-27 window destroy fix
provides:
  - LiveTreeError::AlreadyLive; ContentRoot::set_root_visual rejects an already-live root (CR-02) and makes re-setting the current root a no-op (WR-04)
  - impl Drop for ContentRoot leaves the root visual's live tree, with a ROOT_REGISTRY teardown guard
  - uno-capi HANDLES thread-local wrapped in ManuallyDrop (no ContentRoot drop during thread-local teardown)
  - uno_window_create post-cast f32 validation (WR-05); uno_window_destroy propagates the leave error (IN-04)
  - Regenerated bindings/c/uno_generic.h doc comments
affects: [05-verification, phase-05-uat, multi-window-isolation]

actuals:
  tokens: 5453
  tasks: 2
  commits: 3

tech-stack:
  added: []
  patterns:
    - "ManuallyDrop-wrapped thread-local handle table: thread-local teardown drops no handle object (leaks instead)"
    - "ContentRoot Drop leaves its root visual's live tree (WinUI CContentRoot::Close order), guarded by ROOT_REGISTRY.try_with"
    - "Validate f64 host arguments after the f32 cast before constructing core state"

key-files:
  created: []
  modified:
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/tests/loaded_order.rs
    - crates/uno-element/tests/transforms.rs
    - crates/uno-capi/src/host_contract.rs
    - crates/uno-capi/src/handles.rs
    - crates/uno-capi/tests/host_contract.rs
    - bindings/c/uno_generic.h

key-decisions:
  - "LiveTreeError::AlreadyLive is the single guard for CR-02; it runs before root_visual.replace so a rejected call changes nothing on either root"
  - "ContentRoot Drop leaves the live tree only while the dispatcher queue and thread-locals are alive; HANDLES is ManuallyDrop so thread-local teardown leaks windows instead of dropping them"
  - "Four when_rtl transforms tests now render through their existing TestRoot instead of attaching an already-live root to a second root"

requirements-completed: [TREE-08, ABI-05]

coverage:
  - id: D1
    description: "CR-02/WR-04: an already-live root is rejected as a root (UNO_ERR_INVALID_ARGUMENT at the C ABI) without disturbing the owning window; re-setting the current root is a no-op; dropping a ContentRoot leaves its root's live tree; a window left with content at UI-thread exit does not abort"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/host_contract.rs#window_set_content_rejects_root_of_another_window"
        status: pass
      - kind: integration
        ref: "crates/uno-capi/tests/host_contract.rs#window_with_content_left_at_thread_exit_does_not_abort"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/loaded_order.rs#set_root_visual_rejects_root_of_another_content_root"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/loaded_order.rs#setting_the_same_root_visual_again_is_a_no_op"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/loaded_order.rs#dropping_a_content_root_leaves_its_root_visual"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-capi && cargo test -p uno-element"
        status: pass
    human_judgment: false
  - id: D2
    description: "WR-05/IN-04: uno_window_create rejects sizes/scales outside f32 range with UNO_ERR_INVALID_ARGUMENT and writes no handle; uno_window_destroy propagates the leave error and keeps the handle valid; header and harness stay green"
    requirement: ABI-05
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/host_contract.rs#window_create_validates_size_and_scale"
        status: pass
      - kind: automated
        ref: "cargo xtask capi-header-check && cargo xtask capi-harness && cargo clippy -p uno-element -p uno-capi --all-targets -- -D warnings"
        status: pass
    human_judgment: false

# Metrics
duration: 27 min
completed: 2026-12-18
status: complete
---

# Phase 05 Plan 28: Window root isolation and C ABI validation gap closure Summary

**Rejected already-live root visuals end to end (CR-02), made re-setting the current root a no-op (WR-04), validated window size/scale after the f32 cast (WR-05), propagated the destroy error (IN-04), and made ContentRoot drop leave its live tree without aborting on thread-local teardown**

## Performance

- **Duration:** 27 min
- **Started:** 2026-12-18T20:30:00Z
- **Completed:** 2026-12-18T20:57:31Z
- **Tasks:** 2
- **Files modified:** 8

## Accomplishments
- `LiveTreeError::AlreadyLive` plus the `live_tree::is_live(root)` guard in `ContentRoot::set_root_visual` reject an element that is already another window's root before any state changes; `map_live_tree_error` maps it to `UNO_ERR_INVALID_ARGUMENT` so window A keeps its registry entry, live-tree state and layout
- Re-setting the current root visual returns `Ok(())` immediately (no capture/focus release, no leave/enter, no Loaded/Unloaded); `uno_window_set_content(window, 0)` still clears
- `impl Drop for ContentRoot` leaves the root visual's live tree (WinUI `CContentRoot::Close` -> `ResetRoots` -> `Leave`), skipping when `ROOT_REGISTRY` is already destroyed; `HANDLES` is wrapped in `ManuallyDrop` so thread-local teardown never drops a window's `ContentRoot` (a window left with content at UI-thread exit neither panics nor aborts)
- `uno_window_create` validates the cast f32 width/height/scale (finite, scale > 0) before creating the content root; `uno_window_destroy` propagates `set_root_visual(None)` through `map_live_tree_error` and keeps the handle valid on failure
- `bindings/c/uno_generic.h` regenerated; `capi-header-check` and `capi-harness` green

## Task Commits

Each task was committed atomically (Task 2 TDD: RED then GREEN):

1. **Task 1: Reject an already-live root end to end, element guard to C ABI status (CR-02, WR-04)** - `fcd56a2` (fix)
2. **Task 2 RED: add failing cases for out-of-f32-range window size and scale (WR-05)** - `053a407` (test)
3. **Task 2 GREEN: validate window size after the f32 cast and propagate the destroy error (WR-05, IN-04)** - `af99793` (fix)

**Plan metadata:** committed separately with this SUMMARY.

## Files Created/Modified
- `crates/uno-element/src/live_tree.rs` - `LiveTreeError::AlreadyLive` variant and Display text
- `crates/uno-element/src/content_root.rs` - same-root early return, already-live guard, `impl Drop for ContentRoot` with `ROOT_REGISTRY.try_with` guard, updated `set_root_visual` doc
- `crates/uno-element/tests/loaded_order.rs` - three new tests (reject another root, same-root no-op, drop leaves tree)
- `crates/uno-element/tests/transforms.rs` - four `when_rtl*` tests render through their existing TestRoot (`render_test_root`)
- `crates/uno-capi/src/host_contract.rs` - `AlreadyLive` mapping, post-cast f32 validation, propagated destroy error, updated doc comments
- `crates/uno-capi/src/handles.rs` - `HANDLES` wrapped in `ManuallyDrop`, module doc updated
- `crates/uno-capi/tests/host_contract.rs` - two new tests and four new validation rows
- `bindings/c/uno_generic.h` - regenerated doc comments for `uno_window_create`, `uno_window_destroy`, `uno_window_set_content`

## Decisions Made
- `AlreadyLive` is checked after the same-root and parent checks and before `root_visual.replace`, so a rejected call leaves both roots untouched.
- `ContentRoot` drop only leaves the tree while the dispatcher queue and thread-locals are alive; `HANDLES` leaks unreleased handles at thread exit instead of dropping them (documented with a `ponytail:` note).
- `SparseSecondaryMap::new` is not a `const fn`, so the `HANDLES` initializer is a plain `ManuallyDrop::new(RefCell::new(SparseSecondaryMap::new()))` rather than a `const` block.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Four `when_rtl*` tests relied on the CR-02 bug**
- **Found during:** Task 1 (full `uno-element` suite run)
- **Issue:** `when_rtl`, `when_rtl_render_transform_translation`, `when_rtl_render_transform_scaling` and `when_rtl_render_transform_composite` in `crates/uno-element/tests/transforms.rs` attached the same already-live root to a second `TestRoot` via `render_root`; with the new `AlreadyLive` guard `TestRoot::set_content` panicked.
- **Fix:** Added `render_test_root(&root, width, height, scale)` that renders the existing TestRoot's content root, and used it in the four tests (same 200x200 @ 1.0 size as their TestRoot).
- **Files modified:** `crates/uno-element/tests/transforms.rs`
- **Verification:** `cargo test -p uno-element` exits 0 (all suites green, including the 4 RTL tests).
- **Committed in:** `fcd56a2`

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** The tests were written against the buggy attach-twice behavior; rendering through the existing root preserves their intent with no product change.

## TDD Gate Compliance

`workflow.tdd_mode` is not enabled in `.planning/config.json` and Rust has no `tdd-red-evidence` report adapter (#4379), so the machine classifier was not run. Manual RED evidence for Task 2:
- Command: `cargo test -p uno-capi --test host_contract window_create_validates_size_and_scale -- --exact`
- Exit: 101 (failed) — `width beyond f32 must be rejected, got 0`
- Target: `window_create_validates_size_and_scale`; semantic assessment: the target test executed and failed on the planned assertion (a finite f64 above f32::MAX returned `UNO_OK`).
- RED commit `053a407` (`test(05-28)`) precedes GREEN commit `af99793` (`fix(05-28)`). No REFACTOR commit was needed.

## Issues Encountered
- The worktree lacks the gitignored `libSkiaSharp.dll`; `uno-element` tests ran with `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`.
- Plan verification results (all exit 0): `cargo test -p uno-capi`, `cargo test -p uno-element`, `cargo xtask capi-header-check` (`capi-header-check: ok`), `cargo xtask capi-harness` (including `host_loop_window_destroy`), `cargo clippy -p uno-element -p uno-capi --all-targets -- -D warnings`.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- CR-02, WR-04, WR-05 and IN-04 are closed with regression tests; the plan is ready for wave 2 (05-29, 05-30) and re-verification.
- The orchestrator owns STATE.md/ROADMAP.md updates and shared requirement traceability marks.

---

## Self-Check: PASSED

- All 8 modified files and this SUMMARY exist on disk.
- Commits `fcd56a2`, `053a407`, `af99793` are ancestors of HEAD.
- Acceptance criteria re-run after both tasks: all pass; `cargo test -p uno-capi` (22 host_contract), `cargo test -p uno-element`, `cargo xtask capi-header-check`, `cargo xtask capi-harness`, `cargo clippy -p uno-element -p uno-capi --all-targets -- -D warnings` exit 0.

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

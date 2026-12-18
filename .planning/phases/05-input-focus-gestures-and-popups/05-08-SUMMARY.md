---
phase: 05-input-focus-gestures-and-popups
plan: 08
subsystem: capi-host-contract
tags: [c-abi, host-contract, window-input, window-frame, host-services, abi-05, tdd]

requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-02 InputEvent, HostServices, UNO_INPUT_* constants; 05-04 window_input and pointer routing"
  - phase: 03-layout-composition-text-and-first-pixels
    provides: ContentRoot, composition_target::frame, DispatcherQueue pump/next_wake
provides:
  - "uno-capi::host_contract: UnoInputEvent, UnoHostServices, uno_host_services_install, uno_next_wake, uno_post, uno_window_create/destroy/set_content/input/frame"
  - "HandleObject::Window and handles::get_window; process-wide DispatcherQueueHandle for cross-thread uno_post"
  - "uno_element::composition_target::prepare_frame(root, now_ns) -> Result<bool, LayoutError>"
  - "FrameworkElement ActualWidth/ActualHeight written during arrange"
  - "bindings/c/uno_generic.h: structs, UNO_INPUT_* constants and eight new exports"
  - "crates/uno-capi/tests/host_contract.rs (18 tests) + host_contract_preinit.rs; host-loop section in tests/c/capi_harness.c"
affects: [05-09 win32 host services, 05-10 gestures, 06-app-lifecycle, 08-controls]

actuals:
  tokens: 23103
  tasks: 3
  commits: 3
  plan_head_before: d92e62cb469b8d49e970d11983f34329d94134b1
  plan_head_after: 02fa0a08d397ff9efa71d0211527af4518fac6e3

tech-stack:
  added: []
  patterns:
    - "Wire structs cross by pointer with a leading `size`; bounded reads before forming any slice (min(size, sizeof), 65536-byte text cap, 1024-clause cap)"
    - "Process-wide Mutex<Option<DispatcherQueueHandle>> for the single cross-thread uno_post entry"
    - "HandleObject::Window(Rc<ContentRoot>) in the existing generational handle table; host window token equals the handle"
    - "prepare_frame split out of frame() so the C ABI runs tick/layout/composition sync without a DrawingFactory"

key-files:
  created:
    - crates/uno-capi/src/host_contract.rs
    - crates/uno-capi/tests/host_contract.rs
    - crates/uno-capi/tests/host_contract_preinit.rs
  modified:
    - crates/uno-capi/Cargo.toml
    - crates/uno-capi/src/lib.rs
    - crates/uno-capi/src/handles.rs
    - crates/uno-capi/src/exports.rs
    - crates/uno-capi/cbindgen.toml
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/ui_element.rs
    - bindings/c/uno_generic.h
    - tests/c/header_smoke.c
    - tests/c/capi_harness.c

key-decisions:
  - "uno_window_frame calls prepare_frame (tick, layout, composition sync) and reports active timelines or unclean layout; it draws nothing — no render export, per ABI-05 scope boundary"
  - "HostServices.request_frame is called from uno_window_input when the dispatched event leaves the window's layout dirty, with the window handle as the token"
  - "ActualWidth/ActualHeight are written through set_value_internal during arrange (the read-only properties had no writer at HEAD)"
  - "uno_window_destroy checks the handle kind before removing it so a wrong-kind destroy cannot release an element handle"
  - "No new status codes: InputError, ServicesError and LiveTreeError map onto existing codes; status.rs is unchanged"
  - "uno_post takes Option<extern fn> so a C NULL is UNO_ERR_NULL_POINTER rather than UB; pre-init calls return UNO_ERR_NOT_INITIALIZED"
  - "The pre-init behavior is tested in its own binary because uno_init records UI threads process-wide"

requirements-completed: [ABI-05]

coverage:
  - id: D1
    description: "Window handle, uno_window_input/frame, uno_window_create/destroy/set_content, prepare_frame and host_contract module exports"
    requirement: ABI-05
    verification:
      - kind: unit
        ref: "cargo test -p uno-capi --lib host_contract (tracer_resize_and_pointer_press_through_window_exports)"
        status: pass
      - kind: integration
        ref: "cargo xtask capi-harness (host_loop_* checks)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Boundary validation (size, kind, device, pointer/length pairs, UTF-8, caps, numeric rules, stale/foreign handles, wrong thread) and the pump contract (uno_post, uno_next_wake, HostServices)"
    requirement: ABI-05
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/host_contract.rs (18 tests) and host_contract_preinit.rs"
        status: pass
    human_judgment: false
  - id: D3
    description: "Generated header declares UnoInputEvent, UnoHostServices, UNO_INPUT_* constants and the eight new functions; C harness drives the host loop with no Skia linked"
    requirement: ABI-05
    verification:
      - kind: other
        ref: "cargo xtask capi-header-check && cargo xtask capi-harness (58 ok, 0 FAIL)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Scope boundary honored: no draw/render export added; uno_window_frame is tick/layout/sync only"
    requirement: ABI-05
    verification:
      - kind: other
        ref: "grep -c uno_render bindings/c/uno_generic.h == 0; cargo test -p uno-capi --test host_contract"
        status: pass
    human_judgment: false

duration: 6 min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 8: C Host Contract (ABI-05) Summary

**Pump-driven C host contract: per-window input and frame exports, bounded wire-event validation, HostServices table and cross-thread post, declared in the generated header and driven from a pure-C harness**

## Performance

- **Duration:** 6 min
- **Started:** 2026-12-18T03:46:25Z
- **Completed:** 2026-12-18T03:52:45Z
- **Tasks:** 3
- **Files modified:** 15 (3 created)

## Accomplishments

- `uno-capi` gains `host_contract.rs` with the eight ABI-05 exports (`uno_host_services_install`, `uno_next_wake`, `uno_post`, `uno_window_create`, `uno_window_destroy`, `uno_window_set_content`, `uno_window_input`, `uno_window_frame`), all wrapped in `guard` and all but `uno_post` gated by `require_ui_thread`.
- `HandleObject::Window(Rc<ContentRoot>)` and `handles::get_window`; window handles are generational, the root's host-window token equals the handle, and wrong-kind handles are `UNO_ERR_TYPE_MISMATCH` without releasing the handle.
- `composition_target::prepare_frame(root, now_ns)` splits animation tick, `update_layout` and composition-tree sync out of `frame()`; `frame()` calls it before recording/committing, and `uno_window_frame` reports whether another frame is needed without drawing.
- `UnoInputEvent` crosses by pointer with a leading `size`; reads are bounded by `min(size, sizeof)`, a 65536-byte text cap and a 1024-clause cap, with UTF-8, kind/device and `InputEvent::validate` numeric checks before dispatch. Every rejection sets `uno_last_error()` and leaves window size, content and pointer state unchanged.
- `uno_post` enqueues through a process-wide `DispatcherQueueHandle` so a second thread can post; the wake callback fires, the work runs exactly once in a later `uno_pump`, and `uno_next_wake` reports 0 pending / timer deadline / `UINT64_MAX` idle.
- `HostServices.request_frame` fires with the window handle when input leaves layout dirty; a null install clears the table.
- `cbindgen.toml` emits structs; `bindings/c/uno_generic.h` declares both structs, all `UNO_INPUT_*` kinds/flags and the new functions with doc comments; `header_smoke.c` checks `offsetof(UnoInputEvent, size) == 0`; `capi_harness.c` runs the six-call host loop (58 checks, 0 FAIL) with no Skia linked.
- `FrameworkElement.ActualWidth`/`ActualHeight` are now updated from render size during arrange (see Deviations).

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — host contract exports with per-window input and frame** - `a91d805` (feat)
2. **Task 2: Boundary validation and the exports-only contract suite** - `b6bbd2c` (feat)
3. **Task 3: Declare the contract in uno_generic.h and drive it from the C harness** - `02fa0a0` (feat)

**Plan metadata:** SUMMARY commit follows this file.

## TDD (Task 2)

- **RED:** the 18-test suite in `crates/uno-capi/tests/host_contract.rs` was written first and run against the Task 1 implementation. The named target test `host_services_request_frame_fires_for_layout_invalidating_input_and_null_clears` failed on its planned assertion (`left: 0, right: 1`: `request_frame` was never called), plus two test-side defects (a 1-byte buffer paired with a 65536 length, and an over-strict `needs_frame == 1` expectation for a settled frame) were corrected in the test. Evidence: `.gsd/tdd-evidence/05-08/red.json` (gitignored) with the raw cargo output in `red-output.txt` and a faithful TAP translation in `red.tap`; `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 101). Semantic assessment: the target executed and failed on the planned assertion; no load, build or fixture failure.
- **GREEN:** wired `HostServices.request_frame(window)` into `uno_window_input` when `!layout_is_clean(&root)`; all 18 tests and the pre-init binary pass.
- **REFACTOR:** clippy flagged `chunks_exact(3)`; switched to `as_chunks::<3>()`.
- **Commit shape:** one `feat(capi)` commit per the plan; `workflow.tdd_mode` is not enabled in config, so the RED record and this section are the durable evidence.

## Files Created/Modified

- `crates/uno-capi/src/host_contract.rs` - wire structs, `UNO_INPUT_*` constants, eight exports, boundary parsing/validation, tracer unit test
- `crates/uno-capi/src/handles.rs` - `HandleObject::Window`, `get_window`, wrong-kind arms
- `crates/uno-capi/src/exports.rs` - `POST_QUEUE` + `post_to_ui_thread`, `uno_init` stores the queue handle, `current_queue`/`release_entry` crate-visible
- `crates/uno-capi/src/lib.rs` - `host_contract` module
- `crates/uno-capi/Cargo.toml` - `uno-host` dependency
- `crates/uno-capi/cbindgen.toml` - `structs` added to `item_types`
- `crates/uno-element/src/composition_target.rs` - `prepare_frame`, `frame` calls it
- `crates/uno-element/src/lib.rs` - re-export `prepare_frame`
- `crates/uno-element/src/framework_element.rs` - `update_actual_size` for ActualWidth/ActualHeight
- `crates/uno-element/src/ui_element.rs` - calls `update_actual_size` after arrange
- `bindings/c/uno_generic.h` - regenerated header with structs, constants and new exports
- `tests/c/header_smoke.c` - offsetof/constant asserts and compile-time references to every new export
- `tests/c/capi_harness.c` - host-loop section (services, window, resize/frame, pointer, post, next-wake, errors, destroy)
- `crates/uno-capi/tests/host_contract.rs` - 18 exports-only contract tests
- `crates/uno-capi/tests/host_contract_preinit.rs` - not-initialized checks in a fresh process

## Decisions Made

- `uno_window_frame` is tick/layout/composition sync only; no render export (ABI-05 scope boundary).
- `request_frame` is raised by `uno_window_input` whenever the dispatch leaves layout dirty, passing the window handle.
- `ActualWidth`/`ActualHeight` are written via `set_value_internal` in arrange; public set still returns `UNO_ERR_READ_ONLY`.
- `uno_window_destroy` validates kind before removing so wrong-kind handles stay alive.
- `uno_post` accepts a nullable function pointer (`Option<extern fn>`); pre-init returns `UNO_ERR_NOT_INITIALIZED`.
- Existing status codes suffice; `status.rs` is unchanged (`UNO_ERR_NOT_INITIALIZED = -12` untouched).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] ActualWidth/ActualHeight had no writer at HEAD**
- **Found during:** Task 1 tracer test (`ActualWidth` read 0.0 after resize)
- **Issue:** `FrameworkElement.ActualWidth`/`ActualHeight` are read-only properties with default 0; nothing in `arrange_core`/`arrange` wrote them, so the planned `uno_get_f64(..., ActualWidth)` observation could not work.
- **Fix:** added `framework_element::update_actual_size(element, render_size)` using `set_value_internal` for both properties, called from `UIElement::arrange` for framework elements.
- **Files modified:** `crates/uno-element/src/framework_element.rs`, `crates/uno-element/src/ui_element.rs`
- **Verification:** tracer test reads 300.0; layout (9), pointer (20), hit_test (22) and uno-element lib tests pass; clippy clean.
- **Committed in:** `a91d805`

**2. [Rule 2 - Missing Critical] HostServices.request_frame was never invoked by the core**
- **Found during:** Task 2 RED (`host_services_request_frame_fires_for_layout_invalidating_input_and_null_clears` failed)
- **Issue:** no core code called `uno_host::services::request_frame`, so a C host's `request_frame` callback never fired for input that invalidated layout.
- **Fix:** `uno_window_input` calls `uno_host::services::request_frame(window)` when `!layout_is_clean(&root)` after a successful dispatch.
- **Files modified:** `crates/uno-capi/src/host_contract.rs`
- **Verification:** target test passes; pointer-move (clean layout) does not call it; null install stops callbacks.
- **Committed in:** `b6bbd2c`

**3. [Rule 3 - Blocking] Pre-init behavior required a fresh process**
- **Found during:** Task 2 test design
- **Issue:** `uno_init` records UI threads process-wide, so in a binary where any test has initialized, another thread sees `UNO_ERR_WRONG_THREAD` rather than `UNO_ERR_NOT_INITIALIZED`.
- **Fix:** added `crates/uno-capi/tests/host_contract_preinit.rs` as its own integration binary covering every export before `uno_init`.
- **Files modified:** `crates/uno-capi/tests/host_contract_preinit.rs` (new, not in the plan's file list)
- **Verification:** `cargo test -p uno-capi --test host_contract_preinit` passes.
- **Committed in:** `b6bbd2c`

---

**Total deviations:** 3 auto-fixed (2 missing critical, 1 blocking).
**Impact on plan:** None on scope; the two missing behaviors were required by the plan's own tests/behaviors.

## Issues Encountered

- `needs_frame` after a settled frame is 0 (by design of `prepare_frame`: active timelines or layout still unclean after the pass). The test asserts the settled state rather than a dirty-input frame request.
- `UNO_INPUT_EVENT_V1_SIZE` cannot be emitted by cbindgen (const `size_of` expression); it stays a private Rust constant and the header docs refer to `sizeof(UnoInputEvent)`.
- `uno_window_destroy` on a wrong-kind handle checks kind before removing to avoid releasing the element handle.
- Workspace tests needed `UNO_SKIA_LIB` pointing at the main checkout's cached `libSkiaSharp.dll` (same environment note as prior plans).

## Verification Results

- `cargo test -p uno-capi` - all suites pass (lib 1, capi 13, composition 8, host_contract 18, host_contract_preinit 1, threads 4)
- `cargo xtask capi-header-check` - ok
- `cargo xtask capi-harness` - 58 ok, 0 FAIL
- `cargo test -p uno-element --test layout --test pointer --test hit_test` - 9 + 20 + 22 pass
- `cargo test -p uno-element --lib` - 4 pass
- `cargo test -p uno-host-headless --test deterministic` - 1 pass
- `cargo xtask core-purity` - pass
- `cargo clippy --workspace --all-targets -- -D warnings` - clean
- `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-08/red.json --raw` - `RED_EVIDENCE_OK`

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The C host contract is complete for ABI-05: 05-09 can install `HostServices` from the Win32 host and rely on `request_frame` firing for layout-invalidating input; 05-10+ can route more input kinds through `uno_window_input`.
- No render export exists by design; presenting pixels through the C ABI needs its own requirement and plan.
- ABI-05 is shared with other Phase 5 plans; the orchestrator's post-wave requirements pass settles it.

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: host_contract.rs, tests/host_contract.rs, tests/host_contract_preinit.rs, cbindgen.toml, bindings/c/uno_generic.h, tests/c/header_smoke.c, tests/c/capi_harness.c, composition_target.rs, SUMMARY.md
- Commits verified in history: a91d805, b6bbd2c, 02fa0a0
- Gates: `cargo test -p uno-capi`, `cargo xtask capi-header-check`, `cargo xtask capi-harness`, `cargo xtask core-purity`, `cargo clippy --workspace --all-targets -- -D warnings`, `gsd_run check tdd-red-evidence` (RED_EVIDENCE_OK)

---
phase: 05-input-focus-gestures-and-popups
plan: 09
subsystem: win32-host
tags: [win32, wm_pointer, pointer-map, host-services, injection-test, tree-04, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "InputEvent/HostServices/RoutedEventArgs payload (05-02), window_input and pointer state machine (05-04)"
provides:
  - "uno_host_win32::wndproc_hook::{install, remove, is_installed} — HWND subclass with catch_unwind containment and WM_NCDESTROY removal"
  - "uno_host_win32::pointer_map — pure WM_POINTER structure to InputEvent mapping (kind, device, DIP position, flags, update kind, modifiers, pen/touch data, wheel)"
  - "uno_host_win32::host_services — Win32 HostServices table (cursor, capture, frame, hover time); set_ime_state absent until 05-16"
  - "ElementHost::{set_host_window, input}; host::run_with_input + InputCallback; InputEvent re-export"
  - "crates/uno-host-win32/tests/pointer_injection.rs synthetic touch and pen test"
  - "pointer inspector in apps/hello live window"
  - "Given_Win32PointerCoordinateMath.cs inventory (8 rows, all ported)"
affects: [05-16, 06-app-lifecycle, 08-controls]
actuals:
  tokens: 21599
  tasks: 3
  commits: 3
  plan_head_before: d92e62cb469b8d49e970d11983f34329d94134b1
  plan_head_after: 7ed253341f93e96afbf185737527828892599334
tech-stack:
  added: []
  patterns:
    - "HWND subclass in a thread-local map (previous WNDPROC, fn-pointer sink + ctx); catch_unwind around the pointer body, forward unhandled and panicking messages via CallWindowProcW, restore on WM_NCDESTROY"
    - "Pure pointer_map taking copied Win32 structures + client origin + scale; hook does all Win32 reads and the pure mapping is unit-tested without a window"
    - "HostServices table installed at host start; per-window cursor/capture state in thread-locals so cursor and capture decisions are testable without a window"
    - "OS-injection integration test creates a topmost Win32 window and prints SKIPPED: with the Win32 error when the session cannot inject"
key-files:
  created:
    - crates/uno-host-win32/src/pointer_map.rs
    - crates/uno-host-win32/src/wndproc_hook.rs
    - crates/uno-host-win32/src/host_services.rs
    - crates/uno-host-win32/tests/pointer_injection.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_Win32PointerCoordinateMath.cs.json
  modified:
    - crates/uno-host-win32/Cargo.toml
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/element_host.rs
    - apps/hello/src/main.rs
    - apps/hello/src/scene.rs
key-decisions:
  - "Pointer mapping is pure and takes plain copies of POINTER_INFO/POINTER_PEN_INFO/POINTER_TOUCH_INFO plus client origin, scale and precise screen position; the hook owns all Win32 reads"
  - "Pen/touch pressure is normalised by /1024; pen barrel comes from POINTER_FLAG_SECONDBUTTON or PEN_FLAG_BARREL; eraser/inverted from penFlags; touch contact rect is scaled from screen pixels to DIPs"
  - "Host::run gains run_with_input and InputCallback because the app owns ElementHost; the WM_POINTER sink stamps Core::now_ns and calls app.input inside with_core, then requests a redraw"
  - "install/remove are unsafe fns (clippy not_unsafe_ptr_arg_deref); EnableMouseInPointer(TRUE) runs once per process via Once"
  - "Cursor request is applied on WM_SETCURSOR only in HTCLIENT; capture uses transition logic so repeated requests do not re-call SetCapture/ReleaseCapture"
  - "The injection test raises the window topmost and verifies WindowFromPoint before injecting, so an occluded window cannot silently swallow events"
patterns-established:
  - "Win32 host hooks: thread-local previous-procedure map, fn-pointer sink, panic containment, forwarding on failure"
  - "TDD evidence recorded at .gsd/tdd-evidence/05-09/red.json with RED_EVIDENCE_OK before GREEN"
requirements-completed: [TREE-04]
coverage:
  - id: D1
    description: "WM_POINTER hook maps pointer messages to InputEvent and delivers them to uno_element::window_input; unhandled/panicking messages are forwarded and the hook is removed on WM_NCDESTROY"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "crates/uno-host-win32/src/pointer_map.rs#pointer_map::tests::mouse_left_button_down_maps_to_pointer_down_in_dips"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-host-win32"
        status: pass
    human_judgment: false
  - id: D2
    description: "Pen, touch, wheel, leave, capture-lost, right/middle button and modifier mapping plus every ported Given_Win32PointerCoordinateMath.cs case"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "crates/uno-host-win32/src/pointer_map.rs#pointer_map::tests::pen_structure_maps_pressure_tilt_twist_barrel_and_device"
        status: pass
      - kind: integration
        ref: "cargo xtask port-status --check (pointer_map.rs 8/8 ported, 8/8 passing, exit 0)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Win32 HostServices table: cursor shape applied on WM_SETCURSOR in the client area, capture acquire/release transitions, frame request, SPI_GETMOUSEHOVERTIME"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "crates/uno-host-win32/src/host_services.rs#host_services::tests::cursor_request_is_applied_in_client_area_and_forwarded_outside"
        status: pass
      - kind: unit
        ref: "crates/uno-host-win32/src/host_services.rs#host_services::tests::capture_request_one_then_zero_acquires_then_releases_once"
        status: pass
    human_judgment: false
  - id: D4
    description: "OS-level synthetic touch and pen streams on a real HWND arrive as the right InputEvent sequence (device, down/move/up order, in-contact flags, pen pressure); SKIPPED: printed when the session cannot inject"
    requirement: TREE-04
    verification:
      - kind: integration
        ref: "cargo test -p uno-host-win32 --test pointer_injection -- --nocapture (ran on the local interactive desktop, 1 passed, no SKIPPED)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Hardware touch/pen check with the pointer inspector sample in apps/hello"
    requirement: TREE-04
    verification: []
    human_judgment: true
    rationale: "Real digitiser hardware (D-03): synthetic injection cannot prove driver-delivered pressure, tilt and multi-touch; the end-of-phase human check runs cargo run -p hello on a touch/pen device."
metrics:
  duration: 15 min
  completed: 2026-12-18
  status: complete
---

# Phase 5 Plan 9: Win32 Pointer Hook and Host Services Summary

**One `WM_POINTER` hook on the winit HWND mapping mouse/touch/pen/wheel into `window_input`, the Win32 `HostServices` table, OS-injection proof for touch and pen, and a pointer inspector in `apps/hello`**

## Performance

- **Duration:** 15 min
- **Started:** 2026-12-18T03:44:00Z
- **Completed:** 2026-12-18T03:59:00Z
- **Tasks:** 3
- **Files modified:** 11 (1979 insertions, 11 deletions)

## Accomplishments
- `wndproc_hook.rs`: subclasses the winit `HWND` with `SetWindowLongPtrW(GWLP_WNDPROC)`, calls `EnableMouseInPointer(TRUE)` once per process, handles `WM_POINTERDOWN/UP/UPDATE/ENTER/LEAVE/WHEEL/HWHEEL/CAPTURECHANGED`, contains panics with `catch_unwind` (T-05-21), forwards messages whose `GetPointerInfo`/`GetPointerType` fails (T-05-22), forwards everything unhandled to `CallWindowProcW`, and removes the hook on `WM_NCDESTROY` (T-05-23).
- `pointer_map.rs`: pure mapping from copied Win32 structures to `InputEvent` — message kind, device kind from `GetPointerType`, screen→client→DIP position (with Uno's HIMETRIC device-rect precision and 1 px disagreement rule), in-contact/in-range/primary/button/barrel/eraser/inverted flags, `PointerUpdateKind`, modifiers, pressure `/1024`, pen tilt/twist, touch contact rect scaled to DIPs, and wheel deltas. Ported all 8 `Given_Win32PointerCoordinateMath.cs` tests under their mapped names and inventoried the upstream file (8/8 ported, 8/8 passing).
- `host_services.rs`: Win32 `HostServices` table — `set_cursor` stores the shape per window and the hook applies it on `WM_SETCURSOR` only in `HTCLIENT` (Uno's `IDC_*` table), `set_pointer_capture` calls `SetCapture`/`ReleaseCapture` on transitions only, `request_frame` reuses the redraw path, `get_hover_time_ms` reads `SPI_GETMOUSEHOVERTIME`; `set_ime_state` stays absent until plan 05-16. Installed at host start, capture released and table cleared on exit.
- `ElementHost::input` forwards to `uno_element::window_input` and stamps the root's host window token; `host::run_with_input` installs the hook after window creation, stamps `Core::now_ns` in the sink and requests a redraw. No winit `CursorMoved`/`MouseInput`/`MouseWheel`/`Touch` events are matched (D-01).
- `tests/pointer_injection.rs`: plain top-level Win32 window + hook + `CreateSyntheticPointerDevice`/`InjectSyntheticPointerInput` touch and pen streams; asserts device kind, down/move/up order, at least two moves, in-contact flags and pen pressure > 0. **Local run (interactive desktop): ran and passed, no `SKIPPED:`.** On a non-interactive session (e.g. a CI runner with no interactive desktop or lacking the privilege) it prints `SKIPPED:` with the Win32 error and returns; CI's `windows-latest` desktop behaviour is untested here (RESEARCH Open Question 1 / assumption A4), so a CI skip is a stated gap, not a pass.
- `apps/hello` live window: pointer inspector with three Borders that highlight while pressed and a TextBlock showing device, id, position, pressure, tilt and button state, updated from PointerMoved/Pressed/Released via existing public API only.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — WM_POINTER window hook feeding window_input** - `736a07b` (feat)
2. **Task 2: Complete the mapping and the Win32 HostServices table** - `4a47ac7` (feat)
3. **Task 3: OS-injection test, pointer inspector sample, hardware check** - `7ed2533` (test)

**Plan metadata:** (this commit) (docs: complete 05-09 plan)

Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end and passed before Task 2 — `⚡ Tracer verified end-to-end — expanding`.

## TDD (Task 2)

- **RED:** the behaviour tests (pen pressure/tilt/twist/barrel, eraser/inverted, touch contact rect, wheel, modifiers), the ported `Given_Win32PointerCoordinateMath` cases and the `host_services` decision tests were written first against the Task 1 tracer implementation and stub decision functions. `cargo test -p uno-host-win32 --lib` exited 101 with **12 of 20 tests failing on planned assertions** (e.g. `pen_structure_maps_pressure_tilt_twist_barrel_and_device`: `pressure 0`; `when_synthetic_device_then_matches_pixel_location`: himetric mapping returned `None`; `cursor_request_is_applied_in_client_area_and_forwarded_outside`: unhandled), 8 passed, 0 compile/load failures. Evidence recorded at `.gsd/tdd-evidence/05-09/red.json` (gitignored) with the raw cargo output in `red-output.txt`; `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (target_test_failed, exit 101). Cargo's libtest output has no supported report format, so the record carries a faithful TAP translation of the genuine run; no results were fabricated.
- **GREEN:** implemented the remaining mapping (pen/touch/wheel/modifiers, HIMETRIC precise mapping) and the `host_services` table; all 21 lib tests passed.
- **REFACTOR:** none needed; clippy clean.
- **Commit shape:** one `feat(win32)` commit per the plan (same as plans 05-04/05-05); the project config does not enable `workflow.tdd_mode`, so no separate `test(...)` RED commit exists — the RED record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-host-win32/src/pointer_map.rs` - pure WM_POINTER → InputEvent mapping, coordinate math and 16 unit tests (8 ported)
- `crates/uno-host-win32/src/wndproc_hook.rs` - HWND subclass, message dispatch, panic containment, `WM_SETCURSOR` handling
- `crates/uno-host-win32/src/host_services.rs` - Win32 `HostServices` table, cursor shape table, capture transitions, hover time, 4 tests
- `crates/uno-host-win32/src/element_host.rs` - `set_host_window` and `input`
- `crates/uno-host-win32/src/host.rs` - hook install/removal, `on_pointer` sink, `run_with_input`/`InputCallback`, HostServices install/clear
- `crates/uno-host-win32/src/lib.rs` - module exports, `InputEvent` re-export
- `crates/uno-host-win32/Cargo.toml` - `windows-sys` 0.101.0 features (Pointer, KeyboardAndMouse, Gdi, Controls, HiDpi, System_LibraryLoader)
- `crates/uno-host-win32/tests/pointer_injection.rs` - synthetic touch/pen injection test
- `apps/hello/src/scene.rs`, `apps/hello/src/main.rs` - pointer inspector and input wiring
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_Win32PointerCoordinateMath.cs.json` - 8-row inventory, all ported

## Decisions Made
- Pointer mapping stays pure (copied Win32 structures + client origin/scale/precise position) so every rule is unit-testable without a window; the hook does the Win32 reads.
- `host::run_with_input` and `InputCallback` were added because the embedder owns `ElementHost`; `run` keeps its existing signature for `examples/scene.rs`.
- Pen/touch pressure is normalised to 0..1 by dividing the Win32 0..1024 value; touch contact rect is divided by scale; HIMETRIC precision wins only within 1 px of `ptPixelLocation` (Uno rule).
- `install`/`remove` are `unsafe fn` (clippy `not_unsafe_ptr_arg_deref`); callers document the live-HWND precondition.
- The injection test sets the window topmost and checks `WindowFromPoint` before injecting, so an occluded window cannot silently swallow injected events.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added `run_with_input` / `InputCallback` to wire input without breaking existing `run` callers**
- **Found during:** Task 1
- **Issue:** `ElementHost` is owned by the embedder (`App` in `apps/hello`), while the `WM_POINTER` sink lives in `host.rs` inside `with_core`; `run` had no way to hand an event to the app, and changing `run`'s signature would break `examples/scene.rs`.
- **Fix:** added `FrameApp::input`, `AppAdapter` input callback, `run_with_input`, and kept `run` delegating with no input callback. `apps/hello` passes `app_input`, which calls `ElementHost::set_host_window` + `ElementHost::input`.
- **Files modified:** `crates/uno-host-win32/src/host.rs`, `crates/uno-host-win32/src/lib.rs`, `apps/hello/src/main.rs`
- **Verification:** `cargo build -p hello`, `cargo build -p uno-host-win32 --examples`, `cargo clippy --workspace --all-targets -- -D warnings` pass.
- **Committed in:** `736a07b` (Task 1) and `7ed2533` (Task 3)

**2. [Rule 1 - Bug] Injection test missed events when the test window was occluded**
- **Found during:** Task 3 (second local run of `pointer_injection`)
- **Issue:** the window was created at (100,100) and shown, but when another window covered that spot the injected touch events reached the covering window and zero events were recorded (`no Touch events recorded: []`).
- **Fix:** the test raises the window with `SetWindowPos(HWND_TOPMOST, ...)` and verifies `WindowFromPoint` resolves to the test window (retrying briefly); if it cannot become topmost the test prints `SKIPPED:` with the reason and returns.
- **Files modified:** `crates/uno-host-win32/tests/pointer_injection.rs`
- **Verification:** three consecutive `--nocapture` runs passed (no `SKIPPED:`).
- **Committed in:** `7ed2533` (Task 3)

**3. [Rule 3 - Blocking] Added `Win32_System_LibraryLoader` feature for `GetModuleHandleW`**
- **Found during:** Task 3
- **Issue:** the injection test needs `GetModuleHandleW` to register its window class; the feature was not in the crate's `windows-sys` list.
- **Fix:** added the feature to the already-pinned `windows-sys` 0.101.0 (no new crate, `Cargo.lock` unchanged).
- **Files modified:** `crates/uno-host-win32/Cargo.toml`
- **Verification:** `cargo test -p uno-host-win32 --test pointer_injection` passes.
- **Committed in:** `7ed2533` (Task 3)

---

**Total deviations:** 3 auto-fixed (1 bug, 2 blocking)
**Impact on plan:** No scope change; all additions stay inside `uno-host-win32` and the sample.

## Issues Encountered
- `cargo xtask port-status --capture` remains blocked repo-wide by pre-existing bad citations (recorded in `deferred-items.md` by plan 05-03); the `Given_Win32PointerCoordinateMath.cs.json` inventory was generated from the pinned Uno blob (`2f180ee3…`) using the capture schema, as plan 05-04 did. `cargo xtask port-status --check` exits 0 with 0 violations (`pointer_map.rs 8/8 ported, 8/8 passing`).
- `cargo tree -p uno-host-win32 -e normal` shows `windows-sys v0.101.0` and a **pre-existing** `windows v0.62.2` pulled in transitively by `fontique` (via `uno-text`); this plan added no crate and `Cargo.lock` is unchanged.
- Workspace tests need `UNO_SKIA_LIB` pointed at the main checkout's `libSkiaSharp.dll` in a fresh worktree (same environment gap as plans 05-01/05-03/05-04); the pointer/injection tests do not load Skia.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 05-16 can supply `set_ime_state` in `host_services::table` and add `WM_IME_*` handling to the same hook; the hook state map already carries per-HWND previous procedure and sink.
- Hardware check still pending (end-of-phase UAT, D-03): run `cargo run -p hello` on a touch/pen device and verify device type, pressure, tilt, barrel/eraser and per-border highlight, including two fingers on two Borders.
- Shared requirement TREE-04 is declared by several plans; the orchestrator's post-wave requirements pass settles it.

## Verification Results
- `cargo test -p uno-host-win32` - 21 lib + 1 element_host + 1 pointer_injection + 5 render_thread passed
- `cargo test -p uno-host-win32 --test pointer_injection -- --nocapture` - passed locally, no `SKIPPED:` (3 consecutive runs)
- `cargo build -p hello` - pass
- `cargo xtask port-status --check` - exit 0, 0 violations
- `cargo xtask stub-gate` - exit 0
- `cargo xtask core-purity` - exit 0
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

## Self-Check: PASSED

- Files verified on disk: pointer_map.rs, wndproc_hook.rs, host_services.rs, tests/pointer_injection.rs, Given_Win32PointerCoordinateMath.cs.json, SUMMARY.md
- Commits verified in history: 736a07b, 4a47ac7, 7ed2533
- Gates: `cargo test -p uno-host-win32`, `cargo build -p hello`, `cargo xtask port-status --check`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo clippy --workspace --all-targets -- -D warnings` all pass

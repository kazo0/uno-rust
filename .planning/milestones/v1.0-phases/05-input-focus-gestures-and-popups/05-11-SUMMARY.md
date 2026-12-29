---
phase: 05-input-focus-gestures-and-popups
plan: 11
subsystem: win32-host
tags: [win32, winit, keyboard, virtual-key, resize, scale, activation, tree-06, abi-05, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "InputEvent and window_input (05-02, 05-04), WM_POINTER hook and ElementHost::input (05-09)"
provides:
  - "uno_host_win32::key_map — static KeyCode -> VirtualKey table, extended-key table, modifier bits, key_event/key_event_raw, character_event, character_for_key, PressedKeys, resize_event, scale_event, activation_event, release_all"
  - "host::WindowEvent::KeyboardInput / ModifiersChanged send KeyDown/KeyUp then Character through window_input; composition flag false until 05-16"
  - "host::WindowEvent::Resized / ScaleFactorChanged / Focused send Resize, ScaleChanged, Activated and Deactivated through window_input; deactivation releases every pressed key first"
  - "tracking/deviations/05-11-win32-keyboard-through-winit.md (assumption A7)"
affects: [05-13, 05-14, 05-16, 06-app-lifecycle]
actuals:
  tokens: 7848
  tasks: 2
  commits: 2
  plan_head_before: b3e6af978c2d25db0e78f91e7596080cff3fd4b3
  plan_head_after: d79f85d6ca8c3801e4a0d9129c964defa662e24d
tech-stack:
  added: []
  patterns:
    - "Static match table for winit KeyCode -> Windows.System.VirtualKey (no startup registration, no runtime map); host computes scan code with MapVirtualKeyW so key_map stays pure and unit-testable"
    - "Host tracks modifiers (ModifiersState) and pressed keys in Core; focus loss drains PressedKeys into KeyUp events before Deactivated"
    - "Window metric builders return Option and reject zero (minimised) sizes and non-finite/non-positive scales so no invalid InputEvent reaches window_input"
    - "ElementHost::input updates the imaging display scale on Resize/ScaleChanged; frame keeps the equality-guarded metric sync as a fallback"
key-files:
  created:
    - crates/uno-host-win32/src/key_map.rs
    - tracking/deviations/05-11-win32-keyboard-through-winit.md
  modified:
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-host-win32/src/element_host.rs
    - crates/uno-host-win32/tests/element_host.rs
key-decisions:
  - "Keyboard stays on winit per D-01; a static KeyCode -> VirtualKey match covers letters, digits, F1-F24, navigation, editing, numpad, modifiers, OEM punctuation and browser/media keys, with VirtualKey.None (0) for unmapped and unidentified keys"
  - "Scan code is MapVirtualKeyW(virtual_key, MAPVK_VK_TO_VSC) computed in host.rs; key_map takes it as a parameter so every builder is pure"
  - "Character rules follow Uno Win32WindowWrapper.Keyboard.cs: Tab and Unicode control characters other than CR/LF produce no character; characters are suppressed while ime_composing is true (false until 05-16)"
  - "repeat_count is 1 (Uno's CorePhysicalKeyStatus); repeat sets was-down, extended keys set the extended flag, Alt sets the menu flag"
  - "PressedKeys tracks the VirtualKey value (not KeyCode), so unidentified keys are released too; release_all emits KeyUp in press order and clears the set; key 0 is not tracked"
  - "resize_event returns DIP width/height and carries scale; the core sets rasterization scale only on ScaleChanged, and Resize/ScaleChanged return None for zero size or invalid scale"
  - "ElementHost::frame keeps apply_window_metrics because set_size/set_rasterization_scale early-return on equal values (no double-apply) and direct callers without an input callback need the first frame sized; the existing element-host test depended on it"
patterns-established:
  - "Winit keyboard mapping: static KeyCode table + KeyEvent::text, Uno character filters, pressed-key tracking for focus loss"
  - "Window-level events (resize, scale, activation) flow through the same window_input entry as pointer input"
requirements-completed: [TREE-06]
coverage:
  - id: D1
    description: "Winit key events map to KeyDown/KeyUp InputEvents with VirtualKey values, scan code, repeat/extended/menu flags and modifiers; a key press with text emits a following Character event (never on release, never while composing)"
    requirement: TREE-06
    verification:
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::key_code_maps_to_windows_virtual_key"
        status: pass
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::repeat_press_sets_the_was_down_flag"
        status: pass
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::character_for_key_filters_tab_and_control_characters"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-host-win32 --lib (36 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Resize, ScaleChanged, Activated and Deactivated events through window_input; deactivation releases every pressed key first; zero-size resize produces no event"
    requirement: TREE-06
    verification:
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::resize_converts_pixels_to_dips_at_scale"
        status: pass
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::zero_size_or_invalid_scale_resize_produces_no_event"
        status: pass
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::scale_event_carries_scale_and_rejects_invalid"
        status: pass
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::activation_event_maps_to_activated_and_deactivated"
        status: pass
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::release_all_emits_key_up_for_every_pressed_key_and_clears"
        status: pass
      - kind: integration
        ref: "crates/uno-host-win32/tests/element_host.rs#resize_and_scale_events_through_input_update_the_root"
        status: pass
    human_judgment: false
  - id: D3
    description: "Keyboard-source deviation recorded (winit keyboard vs Win32 WM_CHAR; dead keys and Alt+numpad differences, assumption A7)"
    requirement: TREE-06
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0, 0 violations; deviation file accepted)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Live Win32 keyboard typing, window resize, DPI scale change and focus loss in the hello window behave as mapped (no OS keyboard-injection test in this plan)"
    verification: []
    human_judgment: true
    rationale: "Unit tests prove the mapping and builders and the element-host test proves the window_input path, but no automated test injects real OS keyboard/resize/focus events into a live winit window; the end-of-phase human check runs cargo run -p hello."
metrics:
  duration: 7 min
  completed: 2026-12-18
  status: complete
---

# Phase 5 Plan 11: Win32 Keyboard Through winit and Window Events Summary

**Winit keyboard events mapped to `VirtualKey` and character input, plus resize, scale and activation through `window_input` with pressed-key release on focus loss**

## Performance

- **Duration:** 7 min
- **Started:** 2026-12-18T04:02:28Z
- **Completed:** 2026-12-18T04:09:48Z
- **Tasks:** 2
- **Files modified:** 6 (794 insertions, 6 deletions)

## Accomplishments
- `key_map.rs`: a static `KeyCode -> VirtualKey` match (letters, digits, F1-F24, navigation, editing, numpad, left/right modifiers, OEM punctuation, browser/media/launch keys; `VirtualKey.None` = 0 for unmapped/unidentified), `extended_key`, `modifiers_bits` in `VirtualKeyModifiers` layout (Control 1, Menu 2, Shift 4, Windows 8), `key_event` / `key_event_raw`, `character_event`, Uno's `character_for_key` filter (no Tab, no control chars except CR/LF), `PressedKeys`, and the Task 2 builders `resize_event`, `scale_event`, `activation_event`, `release_all`.
- `host.rs`: `WindowEvent::KeyboardInput` sends `KeyDown`/`KeyUp` (key value, scan code from `MapVirtualKeyW(vk, MAPVK_VK_TO_VSC)`, repeat count 1, repeat/extended/menu flags, current modifiers) through `window_input`, then a `Character` event on a press with text when `ime_composing` is false (the flag the 05-16 IMM32 hook will set). `WindowEvent::ModifiersChanged` stores the modifier state. `WindowEvent::Resized` keeps the surface resize and redraw and sends `Resize` (DIPs from physical pixels at the window scale); `WindowEvent::ScaleFactorChanged` sends `ScaleChanged`; `WindowEvent::Focused` sends `Activated`, or releases every pressed key with `release_all` and then sends `Deactivated`. `WindowEvent::Ime` and winit pointer events are not matched (D-01/D-05).
- `element_host.rs`: `ElementHost::input` updates the imaging display scale on valid `Resize`/`ScaleChanged` events; `frame` keeps the equality-guarded `apply_window_metrics` sync as a fallback (see Deviations). `tests/element_host.rs` gains a test driving `Resize`/`ScaleChanged` through `ElementHost::input` and checking root size, rasterization scale, display scale and the committed snapshot.
- `tracking/deviations/05-11-win32-keyboard-through-winit.md`: records the D-01 keyboard-on-winit choice against Uno's `WM_KEYDOWN`/`WM_CHAR` path, with the dead-key and Alt+numpad difference classes and RESEARCH assumption A7; accepted by `cargo xtask port-status --check` (exit 0, 0 violations).
- No keystroke or typed text is logged or persisted anywhere in the host path (T-05-27); the only logging is the existing generic `input: {error}` on a failed delivery.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — winit key events become KeyDown/KeyUp/Character InputEvents with VirtualKey values** - `ccf7043` (feat)
2. **Task 2: Window resize, scale and activation through window_input, with key-state release on deactivation** - `d79f85d` (feat)

**Plan metadata:** (this commit) (docs: complete 05-11 plan)

Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end after the Task 1 commit and passed — `⚡ Tracer verified end-to-end — expanding`.

## TDD (Task 2)

- **RED:** the five new behaviour tests (`resize_converts_pixels_to_dips_at_scale`, `zero_size_or_invalid_scale_resize_produces_no_event`, `scale_event_carries_scale_and_rejects_invalid`, `activation_event_maps_to_activated_and_deactivated`, `release_all_emits_key_up_for_every_pressed_key_and_clears`) were written first against stub builders returning neutral events. `cargo test -p uno-host-win32 --lib key_map` exited 101 with **5 failed, 10 passed** — every failure was an assertion on the planned behaviour (e.g. `resize_converts_pixels_to_dips_at_scale`: `width was 0`; `scale_event_carries_scale_and_rejects_invalid`: `scale was 1`; `release_all`: `left: 0, right: 2`), no compile or load failure. Evidence recorded at `.gsd/tdd-evidence/05-11/red.json` (gitignored) with the raw cargo output in `red-output.txt`; `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (target_test_failed, exit 101). Cargo's libtest output has no supported report format, so the record carries a faithful TAP translation of the genuine run; no results were fabricated.
- **GREEN:** implemented the four builders, host wiring for Resized/ScaleFactorChanged/Focused, and the `ElementHost::input` display-scale update; all 15 `key_map` tests and both `element_host` tests pass.
- **REFACTOR:** none needed; clippy clean.
- **Commit shape:** one `feat(win32)` commit per the plan (same as plans 05-04/05-05/05-09); `workflow.tdd_mode` is not enabled in the project config, so no separate `test(...)` RED commit exists — the RED record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-host-win32/src/key_map.rs` - static key table, modifier bits, key/character/window-event builders, `PressedKeys`, `release_all`, 15 unit tests
- `crates/uno-host-win32/src/host.rs` - keyboard, modifier, resize, scale and focus wiring; `Core::{deliver_input, on_keyboard_input}`, `modifiers`, `pressed_keys`, `ime_composing`
- `crates/uno-host-win32/src/lib.rs` - `pub mod key_map`
- `crates/uno-host-win32/src/element_host.rs` - display scale on `Resize`/`ScaleChanged`; frame metric-sync comment
- `crates/uno-host-win32/tests/element_host.rs` - `resize_and_scale_events_through_input_update_the_root`
- `tracking/deviations/05-11-win32-keyboard-through-winit.md` - recorded keyboard-source deviation

## Decisions Made
- Keyboard stays on winit (D-01); the `KeyCode -> VirtualKey` table is a static match (binary-size rule) and `key_map` stays pure by taking the scan code as a parameter; `host.rs` computes it with `MapVirtualKeyW(MAPVK_VK_TO_VSC)` (no new dependency or feature).
- Unidentified keys are still delivered with `VirtualKey.None` (0) and scan code 0, and `PressedKeys` tracks the virtual-key value so they are released on focus loss too.
- Character filtering mirrors Uno's `Win32WindowWrapper.Keyboard.cs` (Tab and control characters except CR/LF produce no character; composition suppresses characters); characters are sent for repeat presses as winit reports text for them.
- `resize_event` and `scale_event` return `Option` and reject zero (minimised) sizes and non-finite/non-positive scales, so `window_input` never receives an invalid event from the host; `Resize` carries the DIP size and scale while the core's `ScaleChanged` handler owns `rasterization_scale`.
- `release_all` emits `KeyUp` in press order with zero modifiers and clears the set; `Deactivated` follows the releases.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added small pure helpers beyond the listed `key_map` artifacts**
- **Found during:** Task 1
- **Issue:** `key_event(code, ...)` cannot represent winit's `PhysicalKey::Unidentified`, and Uno's character rules (Tab/control-character filtering) need a pure, testable place to live.
- **Fix:** added `key_event_raw(key, ...)` (shared by `key_event` and `release_all`), `extended_key`, `character_for_key` and the `MODIFIER_*` constants. `PressedKeys` stores the virtual-key value rather than `KeyCode`.
- **Files modified:** `crates/uno-host-win32/src/key_map.rs`, `crates/uno-host-win32/src/host.rs`
- **Verification:** `cargo test -p uno-host-win32 --lib key_map` (15 passed), `cargo clippy -p uno-host-win32 --all-targets -- -D warnings`.
- **Committed in:** `ccf7043` (Task 1), extended by `d79f85d` (Task 2)

**2. [Rule 3 - Blocking] Touched `element_host.rs` (not in the Task 2 file list) and kept `apply_window_metrics` in `frame`**
- **Found during:** Task 2
- **Issue:** Removing `apply_window_metrics` from `ElementHost::frame` regressed the existing `scale_factor_change_relayouts_at_the_new_scale` test (the first frame had size 0x0 because no `Resize` event had been sent) and would leave direct `ElementHost` callers without an input callback unsized; the imaging display scale also needed to follow `Resize`/`ScaleChanged`.
- **Fix:** `ElementHost::input` now updates `uno_imaging::set_display_scale` on valid `Resize`/`ScaleChanged` events. `frame` keeps the per-frame metric sync because `set_size` and `set_rasterization_scale` early-return on equal values — the event path and the frame sync do not double-apply (no second `XamlRoot.Changed`, no extra invalidation). Added a test driving `Resize`/`ScaleChanged` through `ElementHost::input`.
- **Files modified:** `crates/uno-host-win32/src/element_host.rs`, `crates/uno-host-win32/tests/element_host.rs`
- **Verification:** `cargo test -p uno-host-win32 --test element_host` (2 passed), full `cargo test -p uno-host-win32` (36 lib + 2 element_host + 1 pointer_injection + 5 render_thread).
- **Committed in:** `d79f85d` (Task 2)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** No scope change; both keep the host pure/testable and preserve the existing element-host contract while the window events flow through `window_input`.

## Issues Encountered
- Workspace tests need `UNO_SKIA_LIB` pointing at the main checkout's cached `libSkiaSharp.dll` in a fresh worktree (same environment gap as plans 05-01..05-09); `key_map` unit tests do not load Skia.
- `cargo build` prints a pre-existing workspace warning for the unused `uno-input` workspace dependency (not introduced by this plan).
- `cargo xtask port-status --check` without `UNO_SKIA_LIB` fails on unrelated Skia-dependent ported tests in a fresh worktree; with the library set it exits 0 with 0 violations.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 05-13/05-14 can route `KeyDown`/`KeyUp`/`Character` in the core; the host already emits them in order with `VirtualKey` values and Uno's character filters.
- Plan 05-16 can set `Core::ime_composing` from the IMM32 hook (`WM_IME_STARTCOMPOSITION`/`WM_IME_ENDCOMPOSITION`) — the character path already checks it.
- End-of-phase human check: run `cargo run -p hello` and verify typing, window resize, DPI change and focus loss (alt-tab away while holding a key) behave as expected.

## Verification Results
- `cargo test -p uno-host-win32` - 36 lib + 2 element_host + 1 pointer_injection + 5 render_thread passed
- `cargo build -p hello` - pass
- `cargo xtask port-status --check` - exit 0, 0 violations
- `cargo xtask stub-gate` - exit 0
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

## Self-Check: PASSED

- Files verified on disk: `crates/uno-host-win32/src/key_map.rs`, `crates/uno-host-win32/src/host.rs`, `crates/uno-host-win32/src/element_host.rs`, `crates/uno-host-win32/tests/element_host.rs`, `tracking/deviations/05-11-win32-keyboard-through-winit.md`, `05-11-SUMMARY.md`
- Commits verified in history: `ccf7043`, `d79f85d`
- Gates: `cargo test -p uno-host-win32`, `cargo build -p hello`, `cargo xtask port-status --check`, `cargo xtask stub-gate`, `cargo clippy --workspace --all-targets -- -D warnings` all pass

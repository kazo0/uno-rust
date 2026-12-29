---
phase: 05-input-focus-gestures-and-popups
plan: 16
subsystem: win32-host
tags: [win32, imm32, ime, composition, korean, japanese, chinese, candidate-window, sample-edit, tree-09, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-09 WM_POINTER hook + HostServices table, 05-11 winit keyboard + composition-open placeholder, 05-14 text-input client seam and SampleEdit"
provides:
  - "uno_host_win32::ime — ImeMessage/ImeMessageKind/ImeOutput/ImeState pure state machine, read_message (two-call IMM32 buffer protocol), output_to_event, run_message/remove_window/composition_open, apply_state, candidate_position, associate_flags, setcontext_lparam, placement_of, resolved_length, MAX_COMPOSITION_BUFFER_BYTES"
  - "WM_IME_STARTCOMPOSITION / WM_IME_COMPOSITION / WM_IME_ENDCOMPOSITION / WM_IME_SETCONTEXT handling in wndproc_hook.rs; consumed result strings are not forwarded"
  - "HostServices set_ime_state entry wired to ime::apply_state (DPI-scaled caret rect, password scope disables)"
  - "key_map::character_for_press gating Character events while a composition is open"
  - "apps/hello live scene SampleEdit with a second focusable control (sample-edit feature enabled)"
affects: [05-15 focus visuals merge (UseSystemFocusVisuals on sample controls), 05-17 XY focus, 08-controls TextBox/PasswordBox]

actuals:
  tokens: 15338
  tasks: 3
  commits: 3
  plan_head_before: 7ccfb64134d08449ee3307aab7749ebf25856951
  plan_head_after: dd146af54c5bc05294586edfee8b7f4c78dc71f0

tech-stack:
  added: []
  patterns:
    - "Pure IMM32 state machine (ImeState::on_message over ImeMessage buffers) split from the OS reader (read_message) so recorded WM_IME_* sequences are unit-testable without a live IME"
    - "Two-call IMM32 buffer protocol with length validation before allocation: negative, zero, odd (UTF-16) or > 65536 bytes rejected; read_buffer's fill closure is never reached on a malformed length (T-05-36)"
    - "Korean late-result ordering: WM_IME_ENDCOMPOSITION with displayed composition text is held until the next message; a result commits once with no cancel, anything else cancels first; an end after an empty composition string cancels immediately"
    - "Per-window ImeState in a thread-local map; run_message updates the thread-local composition-open flag; borrow dropped before delivering events to the sink (ADR 0003)"
    - "Consumed WM_IME_COMPOSITION result strings are returned as handled (0) from the hook so DefWindowProc generates no duplicate WM_CHAR; other IME messages forward"
    - "apply_state records ImePlacement per window (enabled + client-pixel position) for testability, calls ImmAssociateContextEx (0 / IACE_DEFAULT), ImmSetCompositionWindow (CFS_POINT) and ImmSetCandidateWindow (CFS_CANDIDATEPOS | CFS_EXCLUDE)"
    - "WM_IME_SETCONTEXT lParam clears ISC_SHOWUICOMPOSITIONWINDOW and sets ISC_SHOWUICANDIDATEWINDOW before forwarding"

key-files:
  created:
    - crates/uno-host-win32/src/ime.rs
  modified:
    - crates/uno-host-win32/Cargo.toml
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-host-win32/src/wndproc_hook.rs
    - crates/uno-host-win32/src/host_services.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/key_map.rs
    - apps/hello/Cargo.toml
    - apps/hello/src/scene.rs
    - apps/hello/src/main.rs

key-decisions:
  - "IMM32 only through windows-sys (Win32_UI_Input_Ime added, Win32_Globalization not needed); no TSF, no full windows crate, no winit WindowEvent::Ime (D-05, D-08, D-20)"
  - "Korean ordering: end with displayed composition text defers the cancel; a following result commits once with no cancel, any other message flushes the cancel first; an end after an empty composition string (the IME's cancel clear) cancels immediately — satisfies both 'end with no result cancels' and 'late result commits once, no cancel'"
  - "Result while not composing and no start seen commits immediately (no Start); a result while composing is held until End (Uno _pendingResultText); result + new composition in one message commits then updates"
  - "Clauses come from GCS_COMPATTR runs (falling back to GCS_COMPCLAUSE boundaries); resolved_length matches Uno's GetResolvedLength (leading non-ATTR_INPUT units); caret_start is GCS_CURSORPOS clamped to the text length, caret_len 0"
  - "Invalid UTF-16 converted with String::from_utf16_lossy (U+FFFD, UTF-16 length preserved); no composition or committed text is logged (T-05-38)"
  - "Password and NumericPassword input scopes keep the IME disabled in the host too (defense in depth over the core's own disable)"
  - "Sample controls in apps/hello enable UseSystemFocusVisuals (from parallel 05-15) and TabIndex 0/1; click focuses via FocusState::Pointer; live window is 80 DIPs taller (320x320) so the IME panel sits below the pointer inspector while deterministic runs keep the 320x240 golden size"

patterns-established:
  - "Recorded WM_IME_* sequences as pure unit-test fixtures (Japanese, Korean, Chinese) with a Korean late-result case"
  - "Host IME placement testable without a window via a recorded ImePlacement map and a pure candidate_position function"

requirements-completed: [TREE-09]

coverage:
  - id: D1
    description: "IMM32 composition messages handled in the Win32 hook: WM_IME_STARTCOMPOSITION/COMPOSITION/ENDCOMPOSITION read through the two-call buffer protocol and turned into CompositionStart/Update/Commit/Cancel InputEvents by Uno's state machine; Japanese, Korean (late result after end) and Chinese recorded sequences; malformed lengths rejected and invalid UTF-16 converted lossily"
    requirement: TREE-09
    verification:
      - kind: unit
        ref: "crates/uno-host-win32/src/ime.rs#ime::tests (japanese_composition_sequence_produces_start_updates_clause_commit, korean_late_result_after_end_commits_once_without_cancel, korean_result_and_new_composition_in_one_message_commits_then_updates, chinese_composition_sequence_updates_then_commits, end_without_result_cancels_once, result_without_start_commits_without_start, resolved_length_and_clauses_match_attributes, unpaired_surrogate_is_replaced_and_utf16_length_is_unchanged, read_message_rejects_negative_odd_and_oversized_buffer_lengths)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-host-win32 (50 lib + 2 element_host + 1 pointer_injection + 5 render_thread passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "IME enable/disable and caret-anchored candidate placement: HostServices.set_ime_state wired to ime::apply_state (ImmAssociateContextEx 0/IACE_DEFAULT, ImmSetCompositionWindow CFS_POINT, ImmSetCandidateWindow CFS_CANDIDATEPOS|CFS_EXCLUDE at DPI-scaled caret pixels with exclusion height); WM_IME_SETCONTEXT suppresses the system composition window and keeps the candidate window; composition-open flag gates Character events from winit key presses; password scope disables"
    requirement: TREE-09
    verification:
      - kind: unit
        ref: "crates/uno-host-win32/src/ime.rs#ime::tests (candidate_position_scales_caret_dips_to_client_pixels, apply_state_disables_and_re_enables_the_ime_context, setcontext_suppresses_system_composition_window_and_keeps_candidate, composition_open_flag_follows_composition_lifecycle)"
        status: pass
      - kind: unit
        ref: "crates/uno-host-win32/src/key_map.rs#key_map::tests::character_for_press_suppressed_while_composing; crates/uno-host-win32/src/host_services.rs#host_services::tests::table_carries_every_entry_including_ime"
        status: pass
    human_judgment: false
  - id: D3
    description: "apps/hello live scene shows a SampleEdit below the pointer inspector with a label and a second focusable control; the app builds, launches and renders; typing/backspace and the Japanese/Korean IME check (D-07 owner check) are human checks"
    requirement: TREE-09
    verification:
      - kind: other
        ref: "cargo build -p hello; cargo clippy -p hello --all-targets -- -D warnings; cargo xtask stub-gate; 6 s live smoke run (no stderr)"
        status: pass
    human_judgment: true
    rationale: "A live IME and its candidate window cannot be driven by automated input, and this agent session has no interactive desktop to observe the live window (screen capture returned black, PrintWindow white); D-07 names the Japanese IME check for the end-of-phase owner run"
metrics:
  duration: 9 min
  completed: 2026-12-18
  status: complete
---

# Phase 5 Plan 16: Win32 IMM32 IME in the Window Hook and Sample Edit Summary

**IMM32 composition handling in the Win32 hook (recorded Japanese/Korean/Chinese sequences, Korean late-result ordering, buffer hardening, caret-anchored candidate window, IME on/off through HostServices) plus a SampleEdit in apps/hello for the end-of-phase IME check.**

## Performance

- **Duration:** 9 min
- **Started:** 2026-12-18T04:49:00Z (approx.)
- **Completed:** 2026-12-18T04:57:42Z
- **Tasks:** 3
- **Files modified:** 10 (1 created, 9 modified; 1266 insertions, 32 deletions)

## Accomplishments
- `crates/uno-host-win32/src/ime.rs` (Port of Uno `Win32ImeTextBoxExtension.cs` and `Win32ImeCaretManager.cs`):
  - Pure state machine: `ImeMessage { kind, flags, composition, result, attributes, clauses, cursor }`, `ImeOutput { Start, Update { text, caret_start, caret_len, clauses }, Commit, Cancel }`, `ImeState::on_message` implementing Uno's `_isComposing` / `_pendingResultText` / partial-result logic plus the Korean late-result ordering; `resolved_length` matches Uno's `GetResolvedLength`; clauses come from `GCS_COMPATTR` runs (fallback `GCS_COMPCLAUSE` boundaries); text is converted with `String::from_utf16_lossy`.
  - OS part: `read_message` reads `GCS_RESULTSTR`, `GCS_COMPSTR`, `GCS_COMPATTR`, `GCS_COMPCLAUSE` and `GCS_CURSORPOS` via `ImmGetContext`/`ImmGetCompositionStringW`/`ImmReleaseContext` with the two-call length protocol; `validate_buffer_length` rejects negative, zero, odd (UTF-16) and > 65536 byte lengths before any buffer is allocated or filled.
  - `run_message` runs a message through the per-window state, updates the thread-local composition-open flag and drops the borrow before events are delivered; `output_to_event` maps outputs to `InputKind::Composition*` `InputEvent`s.
  - `apply_state` enables/disables the IME (`ImmAssociateContextEx` with `0` / `IACE_DEFAULT`), disables for Password/NumericPassword scopes, and places the composition window (`CFS_POINT`) and candidate window (`CFS_CANDIDATEPOS | CFS_EXCLUDE`) at `candidate_position(rect_dips, scale)` — (100,50,1,20) DIPs at scale 1.5 gives client pixel (150,75) with a 30 px exclusion height; `placement_of` records the applied state.
  - `setcontext_lparam` clears `ISC_SHOWUICOMPOSITIONWINDOW` and sets `ISC_SHOWUICANDIDATEWINDOW`.
- `wndproc_hook.rs`: `WM_IME_STARTCOMPOSITION`, `WM_IME_COMPOSITION` and `WM_IME_ENDCOMPOSITION` are handled inside the existing hook (inside `catch_unwind`, T-05-37); a composition message whose result string was consumed returns handled (0) so no duplicate `WM_CHAR` follows; other IME messages forward; `WM_IME_SETCONTEXT` adjusts `lParam` and forwards; `remove` drops the window's IME state.
- `host_services.rs`: `set_ime_state` entry (`on_set_ime_state`) computes the window DPI scale with `GetDpiForWindow` and calls `ime::apply_state`; the table now carries every entry.
- `host.rs` / `key_map.rs`: winit key presses consult `ime::composition_open()` through `key_map::character_for_press`, so no `Character` event is sent while a composition is open (the placeholder `ime_composing` field is gone).
- `apps/hello`: `sample-edit` feature enabled; `scene::add_ime_sample` adds a labelled `SampleEdit` below the pointer inspector plus a second focusable `ContentControl`, both with `UseSystemFocusVisuals`, `IsTabStop` and `TabIndex` 0/1 and click-to-focus (`FocusState::Pointer`) handlers; the live window is 80 DIPs taller (320x320) to host the panel while deterministic runs keep the 320x240 golden size.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — IMM32 composition state machine in the window hook** - `b3d28e7` (feat)
2. **Task 2: Korean/Chinese ordering, buffer hardening, IME enable/disable and candidate placement** - `17cfe28` (feat)
3. **Task 3: Sample edit element in apps/hello** - `dd146af` (feat)

**Plan metadata:** (this commit) (docs: complete 05-16 plan)

Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end after the Task 1 commit and passed — `⚡ Tracer verified end-to-end — expanding`.

## TDD (Task 2)

- **RED:** Task 2 tests were written first against stubs (`candidate_position` returning `(0,0,0)`, `apply_state` a no-op, `setcontext_lparam` returning `lparam`, `set_ime_state: None`, `character_for_press` ignoring the composing flag). `cargo test -p uno-host-win32 --lib` exited 101 with **5 failed, 45 passed** — every failure on a planned assertion (`left: (0, 0, 0) right: (150, 75, 30)`; `left: None right: Some(...)`; `left: 2147483648 right: 0`; `assertion failed: services.set_ime_state.is_some()`; `character_for_press` returned `Some("a")` while composing). Evidence recorded at `.gsd/tdd-evidence/05-16/red.json` (gitignored; raw output in `red-output.txt`, TAP translation of the genuine libtest lines); `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`). Semantic assessment: the crate compiled and the named target tests ran and failed on their planned assertions, not on build/load/fixture errors; the Korean/Chinese/surrogate sequence tests were characterization tests against the Task 1 state machine and passed.
- **GREEN:** implemented `associate_flags`, `candidate_position`, `setcontext_lparam`, `apply_state`/`placement_of`, `key_map::character_for_press`, the `WM_IME_SETCONTEXT` hook branch, the `host_services` `set_ime_state` entry and the `host.rs` composition gating; all 50 lib tests pass.
- **REFACTOR:** clippy fixes only — `GCS_*` constants are `u32` in windows-sys 0.101 (removed redundant casts), `chunks_exact` replaced with `as_chunks`, `apply_state` marked `unsafe` for its raw `HWND` parameter, and `ImePlacement` made a public struct to satisfy `type_complexity`. No behaviour change.
- **Commit shape:** one `feat(win32)` commit per the plan (same as plans 05-11/05-14); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-host-win32/src/ime.rs` - IMM32 state machine, `read_message`, `output_to_event`, `run_message`, `apply_state`, `candidate_position`, `setcontext_lparam`, 13 unit tests
- `crates/uno-host-win32/Cargo.toml` - `Win32_UI_Input_Ime` feature added
- `crates/uno-host-win32/src/lib.rs` - `pub mod ime`
- `crates/uno-host-win32/src/wndproc_hook.rs` - `WM_IME_*` and `WM_IME_SETCONTEXT` handling; result consumption; state cleanup on remove
- `crates/uno-host-win32/src/host_services.rs` - `set_ime_state` entry (`on_set_ime_state`) and updated table test
- `crates/uno-host-win32/src/host.rs` - `Character` events gated by `ime::composition_open()`; placeholder `ime_composing` field removed
- `crates/uno-host-win32/src/key_map.rs` - `character_for_press` helper and test
- `apps/hello/Cargo.toml` - `sample-edit` feature enabled on `uno-element`
- `apps/hello/src/scene.rs` - `add_ime_sample` (SampleEdit, label, second focusable control, click-to-focus)
- `apps/hello/src/main.rs` - live scene adds the IME sample; live window 320x320

## Decisions Made
- IMM32 through `windows-sys` only (`Win32_UI_Input_Ime`; `Win32_Globalization` not needed); no TSF, no `windows` crate, no winit `WindowEvent::Ime` (D-05, D-08, D-20).
- Korean ordering is implemented as a deferred end: `WM_IME_ENDCOMPOSITION` with displayed composition text holds the cancel until the next message; a following result commits once with no cancel, any other message flushes the cancel first; an end after an empty composition string (what the IME sends when clearing a cancelled composition) cancels immediately. This differs from Uno's literal extension (which cancels on end and drops the late result) and satisfies D-07's must-have.
- Result while not composing and no start seen commits immediately without a Start; a result while composing is held until End (`_pendingResultText`); result + new composition in one message commits then updates; an update with no preceding start opens a composition.
- Clauses are derived from `GCS_COMPATTR` runs (falling back to `GCS_COMPCLAUSE` boundaries); `resolved_length` follows Uno's `GetResolvedLength`; `caret_start` is `GCS_CURSORPOS` clamped to the text's UTF-16 length and `caret_len` is 0.
- No composition or committed text is logged; invalid UTF-16 is converted with `from_utf16_lossy` (U+FFFD, UTF-16 length preserved) (T-05-37, T-05-38).
- Password and NumericPassword input scopes keep the IME disabled in the host as well as the core.
- Sample controls enable `UseSystemFocusVisuals` (from parallel plan 05-15) and `TabIndex` 0/1; clicking focuses with `FocusState::Pointer`. The live window grows to 320x320 DIPs so the IME panel sits below the pointer inspector; deterministic runs keep the golden 320x240.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `key_map::character_for_press` helper added (not in Task 2 file list)**
- **Found during:** Task 2 (composition-open gating test)
- **Issue:** `host.rs` had the gating condition inline, which is not testable without a live window; the behaviour "while composing ... key-press Character events are not sent" needed a pure, unit-testable seam.
- **Fix:** added `character_for_press(pressed, composing, key, text)` to `key_map.rs` and called it from `host.rs`.
- **Files modified:** `crates/uno-host-win32/src/key_map.rs`, `crates/uno-host-win32/src/host.rs`
- **Verification:** `key_map::tests::character_for_press_suppressed_while_composing` passes; full lib suite 50 passed.
- **Committed in:** `17cfe28` (Task 2)

**2. [Rule 3 - Blocking] Clippy/type fixes in `ime.rs`**
- **Found during:** Task 2 verification
- **Issue:** `GCS_*` constants are `u32` in windows-sys 0.101 (redundant casts); `chunks_exact` is denied in favour of `as_chunks`; `apply_state` takes a raw `HWND` so clippy requires `unsafe`; `placement_of`'s nested tuple tripped `type_complexity`.
- **Fix:** removed the casts, switched to `as_chunks`, made `apply_state` `pub unsafe fn` with a `# Safety` section (caller in `host_services` wraps it), and made `ImePlacement` a public struct.
- **Files modified:** `crates/uno-host-win32/src/ime.rs`, `crates/uno-host-win32/src/host_services.rs`
- **Verification:** `cargo clippy --workspace --all-targets -- -D warnings` exits 0.
- **Committed in:** `17cfe28` (Task 2)

**3. [Rule 3 - Blocking] Live window height increased for the IME sample panel**
- **Found during:** Task 3
- **Issue:** the pointer inspector occupies the bottom-right of the 320x240 combined scene; the sample edit cannot sit below it inside 240 DIPs.
- **Fix:** the interactive run (`live`) is 320x320 DIPs; `--frames`/`--capture`/`--recolor-at` runs keep 320x240 so the golden and recolor checks are untouched.
- **Files modified:** `apps/hello/src/main.rs`, `apps/hello/src/scene.rs`
- **Verification:** `cargo build -p hello`, `cargo clippy -p hello --all-targets -- -D warnings`, and a 6 s live smoke run with no stderr.
- **Committed in:** `dd146af` (Task 3)

---

**Total deviations:** 3 auto-fixed (3 blocking)
**Impact on plan:** No scope change; the helper makes the gating testable, the clippy fixes are required for the gate, and the taller live window only affects the interactive sample.

## Prohibitions Check (D-05, D-08, D-20, T-05-36, T-05-38)

- **No TSF / full `windows` crate / winit `WindowEvent::Ime` / new dependency:** only the `Win32_UI_Input_Ime` feature of the pinned `windows-sys` was added.
- **No over-read of an IMM32 buffer:** the length query is validated (negative, zero, odd for UTF-16, > 65536 rejected) before a buffer is allocated; the buffer is sized from the returned length only; `read_buffer`'s fill closure is never called on a malformed length.
- **No logging of composition or committed text:** `ime.rs` has no logging; only the existing generic `input: {error}` path remains.
- **Committed text delivered once:** a `WM_IME_COMPOSITION` whose result string was consumed returns handled so the previous procedure generates no `WM_CHAR`; key-press `Character` events are suppressed while a composition is open.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; implements the planned T-05-36 (buffer length validation), T-05-37 (lossy UTF-16, catch_unwind) and T-05-38 (no logging, password scope disables) mitigations |

## Known Stubs
None - no stub patterns in the created/modified files.

## Issues Encountered
- The live plain-keyboard observation (typing characters appear, backspace deletes) could not be made in this agent session: the app builds, launches and runs for 6 s with no error, but the session has no observable interactive desktop (screen capture returned black and `PrintWindow` returned a blank frame). Character insertion into `SampleEdit` is covered by the existing headless test `crates/uno-host-headless/tests/text_input.rs#composition_underline_golden` (types "ab", asserts text); the `Backspace` handler in `sample_edit.rs` has no automated test and is folded into the end-of-phase human check below.
- Workspace tests/builds need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree (same environment gap as earlier plans).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- **Pending human check (D-07, end of phase):** install the Japanese IME (Microsoft IME), run `cargo run -p hello`, focus the sample edit element (click or Tab), switch to Hiragana and type `kanji`, press Space to convert, pick a candidate, press Enter. Then type more text, and press Escape during a composition. Repeat once with the Korean IME typing a two-syllable word. Expected: the reading appears underlined inside the edit element (no separate system composition box); the candidate window opens directly below the caret and follows it; Enter inserts the chosen text once at the caret and the underline disappears; Escape removes the composition and inserts nothing; Korean syllables commit once each with no doubled characters; moving focus to the other control turns the IME off.
- Tab navigation between the two sample controls depends on parallel plan 05-15 (`focus_tab.rs` / Tab step in `keyboard.rs`), which lands in the same wave.
- Phase 8 `TextBox`/`PasswordBox` implement the same text-input client seam; `ime.rs`'s `apply_state` and the `WM_IME_*` hook path are reusable unchanged.

## Verification Results
- `cargo test -p uno-host-win32 --lib ime` - 13 ime tests pass (plus 2 other matches)
- `cargo test -p uno-host-win32` - 50 lib + 2 element_host + 1 pointer_injection + 5 render_thread passed
- `cargo build -p hello` - pass
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` - exit 0
- `cargo clippy --workspace --all-targets -- -D warnings` - clean
- `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-16/red.json --raw` - `RED_EVIDENCE_OK` (`target_test_failed`)

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-host-win32/src/ime.rs`, `crates/uno-host-win32/src/wndproc_hook.rs`, `crates/uno-host-win32/src/host_services.rs`, `crates/uno-host-win32/src/host.rs`, `crates/uno-host-win32/src/key_map.rs`, `apps/hello/src/scene.rs`, `apps/hello/src/main.rs`, `05-16-SUMMARY.md`
- Commits verified as ancestors of HEAD: `b3d28e7`, `17cfe28`, `dd146af`
- Gates: ime tests (13 passed), uno-host-win32 suite (50 lib + 8 integration passed), hello build, stub-gate, core-purity, port-status --check, workspace clippy (clean), TDD RED evidence (`RED_EVIDENCE_OK`)

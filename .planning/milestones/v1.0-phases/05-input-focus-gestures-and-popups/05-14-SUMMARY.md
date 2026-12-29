---
phase: 05-input-focus-gestures-and-popups
plan: 14
subsystem: input
tags: [text-input, ime, composition, utf-16, sample-edit, tree-09, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-06 window_input + HeadlessHost Keyboard composition helpers, 05-12 focus manager, 05-13 keyboard target/CharacterReceived, HostServices.set_ime_state (05-02)"
provides:
  - "uno_element::text_input: TextInputClient callback table, register_client/unregister_client/client_of, per-root composition state, dispatch_composition, on_focus_changed, notify_caret_changed, utf16_floor, INPUT_SCOPE_* constants"
  - "input_manager routes CompositionStart/Update/Commit/Cancel to the seam; focus_manager calls on_focus_changed after each completed focus change"
  - "Feature-gated uno_element::sample_edit::SampleEdit (feature sample-edit, off by default) with composition rendering as Underline(Run)"
  - "tests/text_input.rs (uno-element, 14 tests), tests/text_input.rs (uno-host-headless, 4 tests: Japanese/Korean/Chinese + underline golden)"
affects: [05-16 IMM32 Win32 host, 08-controls TextBox/PasswordBox/RichEditBox]

actuals:
  tokens: 16388
  tasks: 3
  commits: 3
  plan_head_before: 831e766f217ae68827c34f4ff892d51cae3cb4a6
  plan_head_after: 77df34d36faa821537d9c4ee6335b0fecbd6fd9f

tech-stack:
  added: []
  patterns:
    - "Text-input client table: per-thread Vec of (Weak<DependencyObject>, TextInputClient), copied out before any callback, stale entries pruned and released outside the borrow (ADR 0003)"
    - "Per-root composition state (open + weak owner) in RootInputState; no input-state or client-table borrow held across a client callback so re-entrant register/focus is safe"
    - "Offsets cross the seam as UTF-16 code units; utf16_floor clamps and snaps caret and clause offsets to code-point boundaries before use"
    - "IME state via HostServices.set_ime_state: enabled with caret rect + input scope on focus/caret move, disabled on focus loss, unregister or password input scope"
    - "Committed text delivered exactly once: client when focused, else CharacterReceived per UTF-16 code unit via keyboard::process_character"
    - "Sample edit state kept in a thread-local map keyed by element address (callbacks carry the address as an opaque ctx; uno-element stays forbid(unsafe_code))"

key-files:
  created:
    - crates/uno-element/src/text_input.rs
    - crates/uno-element/src/sample_edit.rs
    - crates/uno-element/tests/text_input.rs
    - crates/uno-host-headless/tests/text_input.rs
  modified:
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/Cargo.toml
    - crates/uno-host-headless/Cargo.toml

key-decisions:
  - "TextInputClient uses plain Rust fn pointers with an opaque ctx (internal Rust seam per D-06) and the existing ReleaseFn for release; no stored closures"
  - "The seam delivers a commit with no open composition (Korean order) once, and an empty commit as committed(\"\") with the composition closed"
  - "An update with no preceding start is a start followed by the update; cancel notifies once and a second cancel is ignored"
  - "utf16_floor clamps to the UTF-16 length and moves offsets inside a surrogate pair to the pair's start; text is never normalised"
  - "Password and NumericPassword input scopes keep the IME disabled (T-05-33); no text is logged or persisted"
  - "SampleEdit renders Run(before caret), Underline(Run(composition)), Run(after caret); caret rect is the arranged TextBlock's right edge in window DIPs (flagged simplification, per-character advance with TextBox in Phase 8)"
  - "sample-edit is an off-by-default Cargo feature on uno-element, enabled only for uno-host-headless dev-dependencies"

patterns-established:
  - "Composition state machine: start/update/commit/cancel with open+owner per root, focus change cancels before IME disabled"
  - "No client focused: commit falls back to CharacterReceived per UTF-16 code unit, never both paths"

requirements-completed: [TREE-09]

coverage:
  - id: D1
    description: "Internal text-input client seam: composition start/update/commit from window_input reach the focused element's client; focus turns the IME on with caret rect and input scope; no CharacterReceived for text the client consumed"
    requirement: TREE-09
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/text_input.rs#tracer_focus_turns_ime_on_and_composition_events_reach_the_focused_client"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test keyboard && cargo test -p uno-element --test focus"
        status: pass
    human_judgment: false
  - id: D2
    description: "Seam edge behaviour: empty updates/commits, Hangul late commit, out-of-order update, cancel once, UTF-16 surrogate floor and no normalisation, focus-loss cancel before IME off, unregister clears state, no-client CharacterReceived fallback, password scope, notify_caret_changed, re-entrant register/focus"
    requirement: TREE-09
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs (13 edge-behaviour tests; 14 total pass)"
        status: pass
      - kind: other
        ref: "cargo xtask core-purity; cargo clippy -p uno-element --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D3
    description: "Feature-gated SampleEdit renders committed text and an underlined composition through TextBlock and passes headless Japanese, Korean and Chinese composition sequences with IME caret growth and a composition-underline golden"
    requirement: TREE-09
    verification:
      - kind: integration
        ref: "crates/uno-host-headless/tests/text_input.rs (japanese_composition_sequence_commits_text_and_moves_caret, korean_composition_sequence_commits_late_result_and_second_syllable, chinese_composition_sequence_commits_text, composition_underline_golden)"
        status: pass
      - kind: other
        ref: "cargo test -p uno-element --features sample-edit; cargo build -p uno-element; cargo tree -p uno-element -e features (sample-edit absent); cargo xtask stub-gate; cargo xtask port-status --check; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

metrics:
  duration: 25 min
  completed: 2026-12-18
  status: complete
---

# Phase 5 Plan 14: Text-Input Client Seam and Sample Edit Element Summary

**Internal text-input client seam (composition dispatch, IME state and caret rectangle through HostServices, UTF-16 positions) plus a feature-gated SampleEdit that renders an underlined composition and passes headless Japanese, Korean and Chinese sequences.**

## Performance

- **Duration:** 25 min
- **Started:** 2026-12-18T04:22:00Z (approx.)
- **Completed:** 2026-12-18T04:47:07Z
- **Tasks:** 3
- **Files modified:** 9 (4 created, 5 modified)

## Accomplishments
- `crates/uno-element/src/text_input.rs` defines the internal seam (D-06): `TextInputClient` callback table with context pointer and optional `ReleaseFn`, per-thread `register_client`/`unregister_client`/`client_of` (stale weak entries pruned and released outside the borrow), per-root `CompositionState` in `RootInputState`, `dispatch_composition`, `on_focus_changed`, `notify_caret_changed`, `utf16_floor`, and the `INPUT_SCOPE_*` constants.
- `input_manager.rs` routes the four composition kinds to the seam; `focus_manager.rs` calls `text_input::on_focus_changed` after each completed focus change, so focus sends `HostServices.set_ime_state` enabled with the client's caret rectangle and input scope (disabled for no client or a password scope). Focus leaving an open composition cancels it once before the IME is disabled.
- Edge behaviour is covered by 13 tests beside the tracer: empty update keeps the composition open, empty commit closes it and inserts nothing, a commit with no open composition (Hangul order) is delivered once, update-without-start starts then updates, cancel notifies once, a caret inside a surrogate pair floors to the pair start, text and clauses are delivered byte-for-byte unnormalised, unregister clears state and disables the IME, a commit with no client raises one `CharacterReceived` per UTF-16 code unit, password scope keeps IME disabled, `notify_caret_changed` only acts for the focused client, and a re-entrant register/focus callback causes no borrow panic.
- `sample_edit.rs` (behind the off-by-default `sample-edit` feature) builds a focusable `ContentControl` over a `Border` + `TextBlock`, registers a text-input client and `CharacterReceived`/`Backspace` handlers, and rebuilds inlines as `Run(before caret)`, `Underline(Run(composition))`, `Run(after caret)`. Headless tests drive Japanese, Korean (late result after composition end, then a second syllable) and Chinese sequences through the `Keyboard` helper, asserting text/composition at each step and a caret rectangle that moves right; the golden test asserts the underline inline covers "cd" only and verifies rendered pixels (underline below the glyph bottoms only under the composition run) plus the PNG candidate.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — text-input client seam with composition dispatch and IME state** - `2358bb0` (feat)
2. **Task 2: Seam edge cases and UTF-16 position handling** - `009311e` (feat)
3. **Task 3: SampleEdit element with Japanese, Korean and Chinese composition tests** - `77df34d` (test)

**Plan metadata:** (this commit) (docs: complete 05-14 plan)

Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end after the Task 1 commit and passed — `⚡ Tracer verified end-to-end — expanding`.

## TDD (Task 2)

- **RED:** 13 edge-behaviour tests were added to `crates/uno-element/tests/text_input.rs` against the Task 1 implementation (plus a no-op `notify_caret_changed` stub so the suite compiled). `cargo test -p uno-element --test text_input` exited 101 with **10 failed, 4 passed** on assertions (e.g. `update_without_start_is_treated_as_start_then_update`: only `Updated` delivered; `focus_loss_during_composition_cancels_before_ime_disabled`: order `["ime:off"]`; `no_client_commit_delivers_character_received_per_code_unit`: char log empty; `password_input_scope_sends_ime_disabled`: IME enabled). Evidence recorded at `.gsd/tdd-evidence/05-14/red.json` (with the raw cargo output in `red-output.txt` and a TAP translation of the genuine cargo test lines); `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`). Semantic assessment: the target compiled and failed on its planned assertion, not a build/load/unrelated failure.
- **GREEN:** completed `text_input.rs` with the composition state machine, `utf16_floor` clamping, no-client CharacterReceived fallback, password-scope handling, focus-loss cancel, unregister cleanup, `notify_caret_changed` and re-entrancy-safe callbacks; all 14 tests pass.
- **REFACTOR:** clippy flagged `collapsible_match` on the cancel arm; collapsed to a guard in place. No behaviour change.
- **Commit shape:** one `feat(element)` commit per plan (same as plans 05-03/05-04/05-11/05-12/05-13); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-element/src/text_input.rs` - TextInputClient table, composition dispatch/state machine, IME state and caret notification, utf16_floor
- `crates/uno-element/src/sample_edit.rs` - feature-gated SampleEdit element with composition rendering
- `crates/uno-element/src/input_manager.rs` - `composition` in RootInputState; composition kinds routed to the seam
- `crates/uno-element/src/focus_manager.rs` - `on_focus_changed` call after completed focus change; `focused_element` crate-visible
- `crates/uno-element/src/lib.rs` - `text_input` module/re-exports; `sample_edit` behind `sample-edit`
- `crates/uno-element/Cargo.toml` - `[features] default = []`, `sample-edit = []`
- `crates/uno-element/tests/text_input.rs` - 14 seam tests (tracer + 13 edge behaviours)
- `crates/uno-host-headless/Cargo.toml` - `uno-element` dev-dependency with `sample-edit`
- `crates/uno-host-headless/tests/text_input.rs` - Japanese, Korean, Chinese sequences and the underline golden

## Decisions Made
- The seam is an internal Rust API (D-06): plain `fn` callbacks with an opaque context pointer and `ReleaseFn` for release; the element address doubles as the sample's state key so `uno-element` stays `forbid(unsafe_code)`.
- Committed text is delivered exactly once: to the focused client when present, otherwise as `CharacterReceived` per UTF-16 code unit; a commit with no open composition (Korean order) is still delivered once.
- Caret and clause offsets are UTF-16 code units snapped by `utf16_floor`; text is never normalised.
- Password and NumericPassword input scopes keep the IME disabled; nothing logs or persists composition or committed text (T-05-33).
- `SampleEdit`'s caret rectangle is the arranged TextBlock's right edge in window DIPs — a flagged simplification (per-character advance needs the shaping layout; lands with `TextBox` in Phase 8).
- `sample-edit` is off by default and only enabled for the headless test target.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `FocusRootState::focused_element` made crate-visible**
- **Found during:** Task 2 (`notify_caret_changed` and `unregister_client` need the root's focused element)
- **Issue:** `focused_element` was private to `focus_manager.rs`.
- **Fix:** made `FocusRootState::focused_element` `pub(crate)`.
- **Files modified:** `crates/uno-element/src/focus_manager.rs`
- **Verification:** `notify_caret_changed_sends_ime_state_only_for_focused_client` and `unregister_during_composition_clears_state_and_disables_ime` pass.
- **Committed in:** `009311e` (Task 2)

**2. [Rule 1 - Bug] Clippy `collapsible_match` in the cancel arm**
- **Found during:** Task 2 verification
- **Issue:** `cargo clippy -p uno-element --all-targets -- -D warnings` flagged the nested `if` inside the `CompositionCancel` match arm.
- **Fix:** collapsed it into a match guard.
- **Files modified:** `crates/uno-element/src/text_input.rs`
- **Verification:** clippy exits 0; all 14 tests pass.
- **Committed in:** `009311e` (Task 2)

**3. [Rule 3 - Blocking] Golden candidate path instead of a committed `tests/golden` entry**
- **Found during:** Task 3 (golden test)
- **Issue:** the plan listed `tests/golden` among the modified files, but this scene has no Uno golden (it is a Rust-only sample element). The headless golden convention writes candidates to `target/golden-candidates/`.
- **Fix:** the golden test asserts the underline structurally and in the rendered pixels (underline below the glyph bottoms, only under "cd") and writes `target/golden-candidates/text-input-underline-100.png` with PNG header/size assertions; no `tests/golden` file was added.
- **Files modified:** `crates/uno-host-headless/tests/text_input.rs`
- **Verification:** `composition_underline_golden` passes; candidate written and checked.
- **Committed in:** `77df34d` (Task 3)

---

**Total deviations:** 3 auto-fixed (2 blocking, 1 bug)
**Impact on plan:** None on scope; the accessor is internal plumbing and the golden check covers the underline requirement without inventing an Uno baseline.

## Prohibitions Check (D-06, D-08, T-05-33)

- **No `TextBox`/`RichEditBox`/TSF/`Windows.UI.Text.Core`:** the seam is internal Rust API and the sample element is a plain `ContentControl`; neither enters the API model.
- **No logging/persistence of text:** neither `text_input.rs` nor `sample_edit.rs` logs, traces or stores text outside the element's own state.
- **Feature gating:** `sample-edit` is off by default; `cargo build -p uno-element` and `cargo tree -p uno-element -e features` show it absent unless enabled.
- **No UTF-16/byte/char confusion:** offsets are UTF-16 units throughout; `utf16_floor` snaps to code-point boundaries; insertion and deletion operate on `Vec<u16>`.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; implements the planned T-05-32 (offset clamping) and T-05-33 (no logging, password scope) mitigations |

## Known Stubs
None - no stub patterns in the created/modified files.

## Issues Encountered
- Headless and Skia-backed tests need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree (same environment gap as earlier plans).
- `SampleEdit`'s caret rectangle lags one layout pass behind the text when the composition changes (it reads the arranged TextBlock box); tests pump `run_until_idle` between steps, and the caret still moves right as text grows. Flagged simplification for Phase 8.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 05-16 (Win32 IMM32) can map `WM_IME_*` messages onto `InputKind::Composition*` and rely on this seam for IME state/caret through `HostServices.set_ime_state`.
- Phase 8 `TextBox`/`PasswordBox`/`RichEditBox` implement the same `TextInputClient` seam; the sample's thread-local state map is replaced by per-object state then.
- Open for verify-work: the edge-probe assumption that delivering committed text to the client without also raising `CharacterReceived` follows Uno's Win32 IME extension (WinUI's TSF path is not comparable, D-08).

## Verification Results
- `cargo test -p uno-element --test text_input` - 14 passed
- `cargo test -p uno-element --features sample-edit` - 1034 passed, 0 failed
- `cargo test -p uno-host-headless --test text_input` - 4 passed
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` - exit 0, 0 violations
- `cargo clippy --workspace --all-targets -- -D warnings` - clean
- `cargo build -p uno-element` and `cargo tree -p uno-element -e features` - `sample-edit` not enabled by default

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/text_input.rs`, `crates/uno-element/src/sample_edit.rs`, `crates/uno-element/tests/text_input.rs`, `crates/uno-host-headless/tests/text_input.rs`, `05-14-SUMMARY.md`
- Commits verified as ancestors of HEAD: `2358bb0`, `009311e`, `77df34d`
- Gates: text_input (14 passed), sample-edit feature suite (1034 passed), headless text_input (4 passed), stub-gate, core-purity, port-status --check (exit 0), clippy workspace (clean)

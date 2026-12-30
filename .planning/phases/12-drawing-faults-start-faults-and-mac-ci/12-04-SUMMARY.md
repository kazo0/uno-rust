---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 04
subsystem: core
tags: [frame-status, frame-pipeline, browser-host, c-abi, APP-15]
requires: []
provides:
  - "`uno_element::frame_status(root, now_ns) -> FrameStatus { again, wake_at_ns }`"
  - "Phase 6 size of the host services table (104 bytes) and first size of the input event (160 bytes), pinned to their last field"
affects: [phase 14, phase 15, C hosts]
actuals:
  tokens: 4671
  tasks: 2
  commits: 3
plan_head_before: dabee60bcaf0934895bef3fbf20abeac1e15ad2b
plan_head_after: 51e9c57b81c49e9218ff2c381c8939cd4666ac9a
tech-stack:
  added: []
  patterns:
    - "A size that a C host sends is `offset_of!` of its last field plus the size of that field, with a const assertion that fails when the structure grows"
key-files:
  created: []
  modified:
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/rendering.rs
    - crates/uno-host-wasm/src/lib.rs
    - crates/uno-host-wasm/src/input.rs
    - crates/uno-host/src/services.rs
    - crates/uno-capi/src/host_contract.rs
    - crates/uno-capi/tests/host_contract.rs
key-decisions:
  - "`wake_at_ns` is set beside `again` too: a frame that is needed now does not hide a later deadline"
  - "`HOST_SERVICES_SIZE` stays the size of the present structure, because hosts fill their table with it. The Phase 6 check has a private constant of its own, `HOST_SERVICES_PHASE6_SIZE`"
requirements-completed: []
coverage:
  - id: D1
    description: "The core says whether it needs a frame now, at a known time, or not"
    requirement: APP-15
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/rendering.rs frame_status_* (6 tests)"
        status: pass
    human_judgment: false
  - id: D2
    description: "The browser host uses that answer and asks for the same frames"
    requirement: APP-15
    verification:
      - kind: integration
        ref: "cargo test -p uno-host-wasm (50 tests, none changed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Two sizes of the C contract stay valid when a structure grows; the values are the same"
    requirement: APP-15
    verification:
      - kind: unit
        ref: "a_table_of_the_phase6_size_keeps_its_entries, an_event_of_the_first_size_is_accepted_and_one_byte_less_is_refused"
        status: pass
    human_judgment: false
duration: 5min
completed: 2026-12-29
status: complete
---

# Phase 12 Plan 04: `FrameStatus` and Two Pinned C Sizes Summary

**`frame_status` of the core says whether a frame is needed now, at a known time or not at all; the browser host uses it, and two sizes that C hosts send no longer grow with their structures.**

APP-15 is not complete: plans 01, 02, 06 and 09 also carry it.

## Task Commits

| Task | Commit | What |
|---|---|---|
| 1 | `b3bac58a` | failing tests; `FrameStatus` and `frame_status` exist and always say "at rest" |
| 1 | `1fcebb0b` | feat: the conditions move into the core; `prepare_frame` and the browser host use them |
| 2 | `51e9c57b` | fix: both sizes, assertions and tests |

## Values of the C contract

| Size | Before | After (64-bit) |
|---|---|---|
| Table that carries the Phase 6 entries (`HOST_SERVICES_PHASE6_SIZE`, before `HOST_SERVICES_SIZE`) | 104 | 104 |
| First input event (`INPUT_EVENT_V1_SIZE`) | 160 | 160 |

The tests compare with these literal numbers, and passed on the old code too.

## How the tests failed first

Task 1, against the function that always says "at rest": 5 of 6 `frame_status_*` tests failed on their assertion (handler, requested frame,
layout, running storyboard, waiting storyboard). `frame_status_of_a_tree_at_rest_is_empty` passed; it guards the empty answer.

Task 2 changes no value, so its tests cannot fail on the present structures. A field was added to each structure for a moment to show the fault:

| Structure with one more field | Old code | New code | New code without the assertion |
|---|---|---|---|
| Host services table | new test fails: the Phase 6 entries read as absent | does not compile: `assertion failed: HOST_SERVICES_PHASE6_SIZE == HOST_SERVICES_SIZE` | all 9 tests pass |
| Input event | new test fails: status -11 for 160 bytes | does not compile: `assertion failed: INPUT_EVENT_V1_SIZE == size_of::<UnoInputEvent>()` | new test passes; see Open Points |

The extra fields are not in any commit.

## Verification

| Command | Result |
|---|---|
| `cargo test -p uno-element --test rendering frame_status` | exit 0, `6 passed; 0 failed` |
| `cargo test -p uno-host-wasm -p uno-capi --no-fail-fast` | exit 0, no FAILED line, after task 1 (uno-capi 1, 28, 8, 26, 1, 4 passed; uno-host-wasm 33, 7, 10 passed). After task 2 both ran again in the full run below |
| `cargo test -p uno-element -p uno-host -p uno-host-wasm -p uno-capi --no-fail-fast`, after both tasks | exit 0; 123 targets, 3633 passed, 0 failed, 1 ignored |
| `cargo test -p uno-element --test rendering --test storyboard_frame --test theme_animations --test visual_sync` | exit 0; 10, 10, 52 and 29 passed, 0 failed |
| `cargo check --locked --target wasm32-unknown-emscripten -p uno-host-wasm --features browser` | exit 0, no warning, after both tasks |
| `cargo test -p uno-capi --test host_contract --test host_contract_preinit` | exit 0; 27 and 1 passed, 0 failed |
| `cargo test -p uno-host --lib services` | exit 0, `9 passed; 0 failed` |
| `cargo clippy -p uno-element -p uno-host -p uno-host-wasm -p uno-capi --all-targets -- -D warnings` | exit 0, no warning |
| `cargo xtask core-purity` | exit 0 |
| `cargo xtask capi-header-check` (cbindgen 0.29.4 is installed) | `capi-header-check: ok` |

Also run: `cargo check --locked --target wasm32-unknown-emscripten -p uno-capi`, exit 0, so the assertions hold on a 32-bit system too.
The picture comparison was not run. `bindings/c/uno_generic.h` and `Cargo.lock` did not change.

## Deviations from Plan

1. **One more constant.** The plan pins "the size that `current_phase6` compares with". That was `HOST_SERVICES_SIZE`, which three hosts also
   send as the size of their own table, and which uno-capi compares with the size of its structure. Pinned, it would be too small for them after
   a field is added. So `current_phase6` compares with a new private constant, and `HOST_SERVICES_SIZE` did not change.
2. **Deadline of `drain`.** It now comes from `wake_at_ns` and not from a second call of `next_tick_ns` with the same filter. The value is the same.

No file outside the plan changed.

## Known Stubs

None.

## Open Points

- Whoever adds a field to `UnoInputEvent` also has to change `malformed_event_size_smaller_than_v1_is_rejected_and_larger_tail_ignored`. It
  takes "one byte below the first size" from the size of the structure. It was left alone, because no existing test was to change here.
- The C header says that the size of an event is "at least `sizeof(UnoInputEvent)`". That is right today; the text has to change with the first new field.
- `uno-anim` is now used only by the tests of uno-host-wasm, but is still a normal dependency in its `Cargo.toml`. The core depends on it anyway,
  so nothing changes in the build.

## Self-Check: PASSED

All eight files exist and the three commits are in the history of the branch.

---
phase: 02-object-model-and-api-model
plan: "14"
subsystem: c-abi
tags: [uno-capi, c-abi, handles, cbindgen, capi-harness, xtask, foreign-property, callbacks, abi-01, abi-03]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-01"
    provides: uno-capi crate scaffold and workspace pins
  - phase: 02-object-model-and-api-model
    plan: "02-09"
    provides: uno-props Value, DependencyObject store, custom DPs, Foreign values, observers
  - phase: 02-object-model-and-api-model
    plan: "02-10"
    provides: precedence stack and PropertyError::InvalidSource
  - phase: 02-object-model-and-api-model
    plan: "02-12"
    provides: activation by type ID/name, element vtables

provides:
  - crates/uno-capi/src/exports.rs — full extern "C" surface (create/release, typed get/set, clear, register_property, subscribe/unsubscribe, pump)
  - crates/uno-capi/src/handles.rs — generational slotmap handle table, UI-thread check, post-release queue
  - crates/uno-capi/src/status.rs — unified status codes (UNO_OK..UNO_ERR_NOT_INITIALIZED), UNO_DYNAMIC_BASE, thread-local last error
  - crates/uno-capi/cbindgen.toml — cbindgen config moved from SPIKE-08
  - bindings/c/uno_generic.h — generated from crates/uno-capi
  - tests/c/capi_harness.c — C11 harness built only against generated headers (20 checks)
  - crates/uno-capi/tests/capi.rs — 11 Rust behaviour tests
  - tools/xtask/src/capi.rs — capi-header-check and capi-harness subcommands
  - .github/workflows/ci.yml — capi job on windows-latest and ubuntu-latest

affects: [02-15, 02-16, phase-3, milestone-2]

actuals:
  tokens: 29904   # chars/4 over the realized diff (119,617 chars)
  tasks: 3
  commits: 3      # measured: git rev-list --count 4d7779d9957393867ccfa4260bec6db9405d037b..2eff9d4877d1d6318ed78f44f609487212b4eb4d
plan_head_before: 4d7779d9957393867ccfa4260bec6db9405d037b
plan_head_after: 2eff9d4877d1d6318ed78f44f609487212b4eb4d

tech-stack:
  added: []
  patterns:
    - "Every export wraps its body in guard(|| ...) with catch_unwind -> UNO_ERR_PANIC; pointer-taking exports are pub unsafe extern \"C\" with # Safety docs and explicit // SAFETY blocks"
    - "Handles are slotmap KeyData::as_ffi() u64s into a thread-local SlotMap<DefaultKey, HandleEntry> holding one Strong<DependencyObject>; stale handles return UNO_ERR_STALE_HANDLE"
    - "UI thread identity is a thread-local id plus a process-wide set of initialized thread ids, so a never-initialized thread distinguishes UNO_ERR_WRONG_THREAD from UNO_ERR_NOT_INITIALIZED"
    - "C callbacks carry a subscription id (not a pointer) as the observer ctx; the trampoline looks the subscription up and copies its data out before calling, so re-entrant unsubscribe is safe"
    - "Foreign values cross as (ud, release) and are wrapped in Rc<ForeignRef>; overwrite and object release each call release once on the UI thread"
    - "Scalar setters instead of a UnoValue struct pointer: Mono WASM P/Invoke needs a fixed scalar signature per call; cbindgen emits functions and constants only"
    - "cargo xtask capi-header-check runs cbindgen and byte-compares with bindings/c/uno_generic.h; capi-harness parses native-static-libs and compiles/links/runs tests/c/capi_harness.c"

key-files:
  created:
    - crates/uno-capi/src/exports.rs
    - crates/uno-capi/src/handles.rs
    - crates/uno-capi/src/status.rs
    - crates/uno-capi/cbindgen.toml
    - crates/uno-capi/tests/capi.rs
    - tests/c/capi_harness.c
    - tools/xtask/src/capi.rs
  modified:
    - crates/uno-capi/src/lib.rs
    - bindings/c/uno_generic.h
    - tests/c/header_smoke.c
    - tools/xtask/src/main.rs
    - crates/uno-dispatch/src/lib.rs
    - crates/uno-dispatch/src/dispatcher_queue.rs
    - crates/uno-meta/src/metadata_api.rs
    - .github/workflows/ci.yml
    - spikes/s06-reentrancy/README.md
  deleted:
    - spikes/s08-api-model/cbindgen.toml (moved to crates/uno-capi/cbindgen.toml)
    - spikes/s06-reentrancy/Cargo.toml
    - spikes/s06-reentrancy/Cargo.lock
    - spikes/s06-reentrancy/src/lib.rs
    - spikes/s06-reentrancy/src/arena.rs
    - spikes/s06-reentrancy/src/rc.rs
    - spikes/s06-reentrancy/src/script.rs
    - spikes/s06-reentrancy/tests/torture.rs

key-decisions:
  - "Typed scalar setters/getters (uno_set_f64, uno_get_string, ...) instead of a UnoValue struct pointer, because Mono WASM P/Invoke needs a fixed scalar signature per call and cbindgen then emits functions and constants only (SPIKE-08 shape)"
  - "Status codes keep SPIKE-08 values 0..-4 and append UNO_ERR_STALE_HANDLE -5 through UNO_ERR_NOT_INITIALIZED -12; UNO_DYNAMIC_BASE is 0x4000_0000"
  - "uno_get_object mints a new owning handle (caller releases it); handle 0 is the null object reference; change-callback handles reuse the subscribed handle"
  - "uno_get_string returns the copied byte length (or negative status) like uno_type_name/uno_last_error, with buf=NULL,len=0 as a length query"
  - "Struct components use the API model's alphabetical field order (Thickness Bottom,Left,Right,Top; GridLength GridUnitType,Value; Duration TimeSpan,Type; Color A,B,G,R)"
  - "spikes/s07-lifetime stays because tools/oracles/gc-host and run.ps1 still reference it (D-03 prunes only unreferenced spike crates)"
  - "Task 2 tests were written first (compile-failed RED because the exports did not exist), then implemented; one commit per task as the plan's explicit commit messages specify (plan frontmatter type is execute, not tdd)"

patterns-established:
  - "C ABI exports: validate (thread, null, UTF-8, handle) -> call existing Rust API -> map error to status + last error; no behaviour in uno-capi"
  - "cbindgen header check is byte-exact against bindings/c/uno_generic.h; harness compiles header_smoke.c separately (compile-only) and links capi_harness.c against the staticlib"

requirements-completed: [ABI-01, ABI-03]

coverage:
  - id: D1
    description: "C program built only against uno.h/uno_generic.h creates Canvas by ID and name, sets/gets Opacity, and gets UNO_ERR_STALE_HANDLE on a released handle (SC-5)"
    requirement: ABI-01
    verification:
      - kind: integration
        ref: "cargo xtask capi-harness (ok create_canvas, create_by_name, set_opacity, get_opacity, stale_handle)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Full typed get/set surface with validation: kind mismatch, unknown property, read-only, null pointers, buffer sizes, invalid UTF-8, not activatable"
    requirement: ABI-01
    verification:
      - kind: unit
        ref: "crates/uno-capi/tests/capi.rs (11 tests: round-trips, type_mismatch, unknown_property, read_only, invalid_utf8, not_activatable, null_pointers)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Host-defined Foreign custom property on Canvas, change callback with handle and prop ID, release-once on overwrite and object release"
    requirement: ABI-03
    verification:
      - kind: integration
        ref: "cargo xtask capi-harness (ok register_foreign_property, change_callback, foreign_released_once, foreign_released_on_destroy)"
        status: pass
      - kind: unit
        ref: "crates/uno-capi/tests/capi.rs#every_setter_getter_pair_round_trips_for_its_kind, #change_callback_receives_handle_and_property"
        status: pass
    human_judgment: false
  - id: D4
    description: "uno_generic.h generated by cbindgen from crates/uno-capi, drift-checked by xtask, and a capi CI job builds/runs the harness on both OSes"
    requirement: ABI-01
    verification:
      - kind: other
        ref: "cargo xtask capi-header-check (exit 0); .github/workflows/ci.yml capi job"
        status: pass
    human_judgment: false
  - id: D5
    description: "Panic boundary, wrong-thread check, cross-thread uno_post_release drained at next uno_pump, stale-handle generational table"
    requirement: ABI-01
    verification:
      - kind: unit
        ref: "crates/uno-capi/tests/capi.rs#wrong_thread_returns_wrong_thread, #post_release_from_other_thread_frees_at_next_pump, #panicking_property_change_callback_returns_panic"
        status: pass
    human_judgment: false
  - id: D6
    description: "SPIKE-06 crate pruned with README/evidence retained; s07 retained for gc-host"
    requirement: ABI-01
    verification:
      - kind: other
        ref: "test ! -e spikes/s06-reentrancy/src/rc.rs && cargo test --workspace (exit 0); README contains Graduated; evidence/torture.log exists"
        status: pass
    human_judgment: false

duration: ~8 min
started: 2026-12-16T05:08:00Z
completed: 2026-12-16T05:16:00Z
status: complete
---

# Phase 2 Plan 14: Generated C ABI slice with Foreign properties and C harness Summary

**`uno-capi` now exposes the full typed C ABI slice: generational `u64` handles, unified status codes, a panic boundary, UI-thread checks, scalar/string/object/foreign/struct/enum get/set, host custom-property registration, and change callbacks — with `uno_generic.h` generated by cbindgen, drift-checked and exercised by a C harness in CI.**

## Performance

- **Duration:** about 8 min
- **Started:** 2026-12-16T05:08:00Z
- **Completed:** 2026-12-16T05:16:00Z
- **Tasks:** 3/3
- **Files modified:** 23 (7 added, 7 modified, 8 deleted, 1 renamed)

## Accomplishments
- `crates/uno-capi` exports the full context surface (`uno_init`, `uno_pump`, `uno_api_fingerprint`, `uno_type_count`, `uno_type_name`, `uno_property_value_kind`, `uno_last_error`, `uno_create`, `uno_create_by_name`, `uno_release`, `uno_post_release`, `uno_set_/uno_get_` for f64/i32/bool/string/object/foreign/struct/enum, `uno_clear_value`, `uno_register_property`, `uno_subscribe_property_changed`, `uno_unsubscribe`). Every export runs in `catch_unwind` and maps failures to status codes plus a thread-local UTF-8 message.
- `handles.rs`: `slotmap` generational handles (`KeyData::as_ffi()`) holding one strong reference each; stale/never-issued handles return `UNO_ERR_STALE_HANDLE`; `uno_post_release` is the only cross-thread entry and queues into a `Mutex<Vec<u64>>` drained by `uno_pump`.
- `bindings/c/uno_generic.h` regenerated by cbindgen (first line `/* @generated by cbindgen from crates/uno-capi. Do not edit. */`), `header_smoke.c` updated with static asserts for every status code and `UNO_DYNAMIC_BASE`.
- `tests/c/capi_harness.c` (20 checks, includes only `uno.h`, `uno_generic.h` and standard C headers): init, create by ID and name, not-activatable Button, set/get Opacity, stale handle, Foreign custom property on Canvas, change callback with handle and prop ID, release-once on overwrite and object release.
- `cargo xtask capi-header-check` (byte-compares cbindgen output, exit 1 on drift, exit 3 with install command if cbindgen is missing) and `cargo xtask capi-harness` (builds staticlib, parses `native-static-libs`, compiles smoke + harness, links and runs). New `capi` CI job on `windows-latest` and `ubuntu-latest`.
- SPIKE-06 crate pruned (README and `evidence/torture.log` kept; README notes graduation to `crates/uno-base/src/refcount.rs` and `crates/uno-props/tests/reentrancy.rs`). `spikes/s07-lifetime` stays because `tools/oracles/gc-host` references it.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — handle table, status codes and C harness (ABI-01)** - `346f62b` (feat)
2. **Task 2: Full typed surface, custom Foreign property, change callbacks, thread and panic edges (ABI-01, ABI-03)** - `357bfa1` (feat)
3. **Task 3: CI job for the ABI and prune SPIKE-06's crate** - `2eff9d4` (ci/chore)

**Plan metadata:** this SUMMARY commit (docs: complete plan)

## Files Created/Modified
- `crates/uno-capi/src/exports.rs` - extern "C" surface, panic guard, string/struct helpers, subscription table
- `crates/uno-capi/src/handles.rs` - slotmap handle table, UI-thread check, post-release queue
- `crates/uno-capi/src/status.rs` - status constants, `UNO_DYNAMIC_BASE`, last error, error mapping
- `crates/uno-capi/src/lib.rs` - module wiring and re-exports
- `crates/uno-capi/cbindgen.toml` - cbindgen config moved from `spikes/s08-api-model/`
- `crates/uno-capi/tests/capi.rs` - 11 Rust behaviour tests
- `bindings/c/uno_generic.h` - regenerated C header
- `tests/c/capi_harness.c` - C harness (20 checks)
- `tests/c/header_smoke.c` - compile-only header smoke updated for new status codes
- `tools/xtask/src/capi.rs`, `tools/xtask/src/main.rs` - `capi-header-check` and `capi-harness`
- `crates/uno-dispatch/src/lib.rs` - re-exports `HostCallbacks`
- `crates/uno-dispatch/src/dispatcher_queue.rs` - TLS-teardown-safe `Inner::drop`
- `crates/uno-meta/src/metadata_api.rs` - `TypeRef::properties` includes dynamic properties on static types
- `.github/workflows/ci.yml` - `capi` job
- `spikes/s06-reentrancy/README.md` - Graduated note; crate files removed

## Decisions Made
- Typed scalar setters instead of a `UnoValue` struct pointer (Mono WASM P/Invoke fixed signatures; cbindgen emits functions and constants only).
- Status codes keep SPIKE-08's values `0..-4` and append `-5..-12`.
- `uno_get_object` mints a new owning handle (caller releases); handle 0 is the null object reference; change-callback sender handle reuses the subscribed handle.
- Struct component order is the API model's alphabetical field order for all 11 struct types (including GridLength and Duration, which `value.rs`'s default parser does not cover).
- `spikes/s07-lifetime` retained for `tools/oracles/gc-host`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] `uno-dispatch` panicked during thread-local destruction**
- **Found during:** Task 1, first harness run
- **Issue:** Dropping the thread-local `DispatcherQueue` handle at thread exit called `Inner::drop`, which used `CURRENT.with(...)` after `CURRENT` had already been destroyed (`AccessError`, abort).
- **Fix:** `Inner::drop` now uses `CURRENT.try_with(...)` and ignores the destroyed-TLS error.
- **Files modified:** crates/uno-dispatch/src/dispatcher_queue.rs
- **Verification:** harness exits 0; workspace tests pass.

**2. [Rule 3 - Blocking] `uno-capi` needed `HostCallbacks` without a new dependency**
- **Found during:** Task 1, wiring `uno_init`
- **Issue:** `DispatcherQueue::create_on_current_thread` takes `uno_host::HostCallbacks`, which `uno-dispatch` did not re-export and `uno-capi` does not depend on `uno-host` directly.
- **Fix:** `uno-dispatch` re-exports `HostCallbacks`.
- **Files modified:** crates/uno-dispatch/src/lib.rs

**3. [Rule 1 - Bug] Dynamic properties on static types were invisible to `property_info`/`property_by_name`**
- **Found during:** Task 2 tests (`uno_register_property` on Canvas returned `UNO_ERR_UNKNOWN_PROPERTY` on set)
- **Issue:** `TypeRef::properties()` for a static type returned only generated properties, so a runtime-registered property owned by a static type (Canvas) could not be resolved by `property_info`; existing 02-09 tests only registered custom DPs on dynamic types.
- **Fix:** `TypeRef::Static` properties now chain `dynamic_metadata::properties_of(TypeId)`.
- **Files modified:** crates/uno-meta/src/metadata_api.rs
- **Verification:** `every_setter_getter_pair_round_trips_for_its_kind`, `panicking_property_change_callback_returns_panic`, `change_callback_receives_handle_and_property`, harness Foreign checks, and all workspace tests pass.

**4. [Rule 1 - Bug] Wrong-thread vs not-initialised distinction across threads**
- **Found during:** Task 2 `wrong_thread_returns_wrong_thread` (got `UNO_ERR_NOT_INITIALIZED`)
- **Issue:** The UI thread id was thread-local only, so a thread that never called `uno_init` could not tell "wrong thread" from "not initialized".
- **Fix:** `handles.rs` keeps a thread-local id plus a process-wide set of initialized thread ids; a never-initialised thread returns `UNO_ERR_WRONG_THREAD` when any thread has initialised. Parallel Rust test threads that each call `uno_init` remain valid UI threads.
- **Files modified:** crates/uno-capi/src/handles.rs

**5. [Rule 1 - Enabling] Pointer-taking exports are `pub unsafe extern "C" fn`**
- **Found during:** clippy `not_unsafe_ptr_arg_deref`
- **Issue:** Clippy denies public safe functions that dereference raw pointer arguments; the plan's shorthand said `pub extern "C"`.
- **Fix:** Exports that read/write caller pointers are `pub unsafe extern "C" fn` with `# Safety` docs and explicit `// SAFETY:` blocks (matching SPIKE-07's `uno_obj_new`). The C ABI is unchanged.
- **Files modified:** crates/uno-capi/src/exports.rs

**6. [Rule 3 - Blocking] Header needed `<stdbool.h>` and the generated line on line 1**
- **Found during:** Task 2 header compile and Task 1 acceptance check
- **Issue:** cbindgen emitted `bool` without including `<stdbool.h>`; `autogen_warning` sits after the include guard, while the acceptance criterion asks for the generated marker on line 1.
- **Fix:** Added `stdbool.h` to `sys_includes` and a `header` line to `cbindgen.toml` (kept `autogen_warning` updated to name `crates/uno-capi`).
- **Files modified:** crates/uno-capi/cbindgen.toml

**7. [Rule 3 - Blocking] Windows clang link flags and compiler discovery**
- **Found during:** Task 1 harness on this Windows box
- **Issue:** `rustc --print native-static-libs` prints `foo.lib` names and `/defaultlib:msvcrt`; clang could not resolve bare `.lib` names and clang is not on this Bash PATH (it lives at `C:\Users\SteveBilogan\LLVM\LLVM\bin`).
- **Fix:** `capi-harness` converts `*.lib` to `-l*`, drops `/`-prefixed link.exe flags, and `find_compiler` tries `$CC`, `cc`, `clang`, then common Windows LLVM paths.
- **Files modified:** tools/xtask/src/capi.rs

### TDD note
Task 2 is `tdd="true"`: `crates/uno-capi/tests/capi.rs` was written first and failed to compile against the missing exports (RED), then the exports were implemented and all 11 tests passed (GREEN). The plan frontmatter type is `execute` (not `tdd`), and the plan specified one commit per task, so there is no separate `test(...)` commit.

## Known Stubs
None.

## Threat Flags
None beyond the plan's threat model. Mitigations implemented: T-02-05 panic guard (`guard` on every export, tested); T-02-30 generational handles (`UNO_ERR_STALE_HANDLE`, harness + tests); T-02-31 UI-thread check (`UNO_ERR_WRONG_THREAD`, post-release queue is the only cross-thread entry, tested); T-02-32 null/length/UTF-8/kind validation (tests per case).

## Issues Encountered
- **UnsetValue sentinel gap (carry-over from 02-10):** `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json` still dispositions `When_Setting_UnsetValue_Then_Property_Reverts_To_Default` as `awaiting:02-14:unset-value-sentinel`. This plan's declared files/surface do not include a `UnoValue`/sentinel or an uno-props set-path change, so the entry was left untouched rather than widening the plan's scope. A future plan should map WinUI's `SetValue(UnsetValue)` to `ClearValue` at the DXaml/ABI boundary and re-disposition the entry.
- No other problems; all verification gates pass.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- The C ABI slice is ready for milestone two's projection and later ABI growth; new exports follow the same `guard`/status/handle pattern.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask capi-header-check`, `cargo xtask capi-harness`, `cargo xtask stub-gate`, `cargo xtask port-status --check`, and `cargo run -p api-gen -- check` all exit 0.
- Note for CI: `windows-latest` needs a C compiler; the job relies on clang being available (GitHub's windows image ships LLVM) and `ubuntu-latest` on `cc`.

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

- Files exist: `crates/uno-capi/src/{lib,status,handles,exports}.rs`, `crates/uno-capi/cbindgen.toml`, `crates/uno-capi/tests/capi.rs`, `bindings/c/uno_generic.h`, `tests/c/{header_smoke,capi_harness}.c`, `tools/xtask/src/capi.rs`.
- Commits exist on this branch: `346f62b`, `357bfa1`, `2eff9d4` (all ancestors of HEAD before the SUMMARY commit).
- Verification: `cargo test --workspace` exit 0; `cargo xtask capi-header-check` exit 0; `cargo xtask capi-harness` exit 0 (20 ok); `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo xtask stub-gate` exit 0; `cargo xtask port-status --check` exit 0.

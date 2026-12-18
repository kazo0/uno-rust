---
phase: 05-input-focus-gestures-and-popups
plan: 27
subsystem: input-focus-popups
tags: [c-abi, input-validation, live-tree, tooltip-service, flyout, size-budget, requirements]

# Dependency graph
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: Phase 5 host contract, input validation, ToolTipService, FlyoutBase and the Phase 5 size measurement
provides:
  - size-budget.toml measured Phase 5 Windows max_bytes (4261888) with dated measurement and reason
  - WR-01 size-first HostServices table read; WR-02 window destroy leaves the live tree
  - WR-03 negative Resize rejection, defensive ContentRoot::set_size, non-panicking ShowAt clamp
  - WR-04 root-scoped ToolTipService state (seen_roots, root-scoped close hooks, live registrations kept)
  - WR-05 root-filtered FlyoutBase::on_pointer_moved
  - TREE-09 IMM32 wording and v2 TREE-12 TSF requirement
  - 05-REVIEW-DISPOSITION.md WR-01..WR-05 fixed
affects: [05-verification, phase-05-uat, size-budget]

actuals:
  tokens: 10209
  tasks: 3
  commits: 4

tech-stack:
  added: []
  patterns:
    - "Root-scoped thread-local service state: seen_roots Vec<Weak<ContentRootState>> pruned on registration; reset only when no previously registered root is alive"
    - "Root-scoped open tooltip/flyout filtering via tool_tip::root_state and popup::registered_root_state"
    - "Size-first FFI table read: read only the leading u32 before comparing against sizeof"

key-files:
  created: []
  modified:
    - size-budget.toml
    - crates/uno-capi/src/host_contract.rs
    - crates/uno-capi/tests/host_contract.rs
    - crates/uno-host/src/input_event.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/tool_tip_service.rs
    - crates/uno-element/tests/flyout.rs
    - crates/uno-element/tests/tool_tip.rs
    - bindings/c/uno_generic.h
    - .planning/REQUIREMENTS.md
    - .planning/phases/05-input-focus-gestures-and-popups/05-REVIEW-DISPOSITION.md

key-decisions:
  - "Size budget raised to the measured Phase 5 value 4261888 bytes (G-01 owner decision: extend, never trim; size-canary stays)"
  - "on_pointer_moved takes root_state (not state) to avoid shadowing the module-level state() helper while still dropping the _state parameter"
  - "Tooltip popup root resolution remains unchanged (parentless popup falls back to most_recent_root_state); WR-04 only fixes the service state and root-scoped hooks"
  - "bindings/c/uno_generic.h regenerated for the updated host-contract doc comments so capi-header-check stays green"

requirements-completed: [TREE-04, TREE-06, TREE-08, TREE-09, ABI-05]

coverage:
  - id: D1
    description: "WR-01..WR-03: HostServices size-first read, window destroy leaves live tree, negative Resize rejected without clamp panic"
    verification:
      - kind: unit
        ref: "cargo test -p uno-capi --test host_contract"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-host --lib input_event"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --test flyout"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --lib content_root"
        status: pass
    human_judgment: false
  - id: D2
    description: "WR-04..WR-05: ToolTipService registrations and open tooltips survive other roots; root hooks and pointer-move dismissal are root-scoped"
    verification:
      - kind: unit
        ref: "cargo test -p uno-element --test tool_tip"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --test flyout"
        status: pass
    human_judgment: false
  - id: D3
    description: "Phase 5 size budget recorded at measured size, TREE-09 IMM32 and v2 TREE-12 TSF wording, WR-01..WR-05 marked fixed"
    verification:
      - kind: automated
        ref: "cargo xtask size (delta=+0) and cargo xtask size --features size-canary (OVER BUDGET, exit 1)"
        status: pass
      - kind: automated
        ref: "cargo xtask port-status --check"
        status: pass
    human_judgment: false

# Metrics
duration: 19 min
completed: 2026-12-18
status: complete
---

# Phase 05 Plan 27: Phase 5 verification gap closure Summary

**Recorded the measured Phase 5 size budget (4261888 bytes, canary still failing), fixed all five code-review warnings WR-01..WR-05 with regression tests, and amended TREE-09 to IMM32 with a v2 TSF requirement**

## Performance

- **Duration:** 19 min
- **Started:** 2026-12-18T15:58:00Z
- **Completed:** 2026-12-18T16:17:04Z
- **Tasks:** 3
- **Files modified:** 12

## Accomplishments
- `uno_host_services_install` reads only the leading `size` before rejecting a small table; `uno_window_destroy` leaves the window's live tree so a surviving element re-enters a later window; negative `Resize` dimensions are rejected and `ContentRoot::set_size` ignores negative/non-finite sizes with a non-panicking `ShowAt` clamp
- `ToolTipService` keeps registrations and open tooltips of other live roots, resets only when no previously registered root is alive (`seen_roots`), and its root hooks close only tooltips owned by that root; `FlyoutBase::on_pointer_moved` skips flyouts whose popup belongs to another root
- `size-budget.toml` Windows `max_bytes` raised to the measured 4261888 bytes with dated measurement and G-01 reason; `size-canary` still fails with OVER BUDGET; `REQUIREMENTS.md` TREE-09 reads IMM32 and v2 TREE-12 records TSF; `05-REVIEW-DISPOSITION.md` marks WR-01..WR-05 `fixed` (`open: 6`)

## Task Commits

Each task was committed atomically:

1. **Task 1: Harden the C ABI and input boundary (WR-01, WR-02, WR-03)** - `4a6ec2e` (fix)
2. **Task 2: Fix multi-root ToolTipService and FlyoutBase state (WR-04, WR-05)** - `6bca5ad` (fix)
3. **Task 3: Record the Phase 5 size budget, amend TREE-09, and settle the review disposition** - `8d74741` (docs)
4. **Deviation fix: regenerate C header** - `4c90ce5` (fix)

**Plan metadata:** committed separately with this SUMMARY.

## Files Created/Modified
- `size-budget.toml` - measured Phase 5 Windows `max_bytes` (4261888) with dated measurement and reason
- `crates/uno-capi/src/host_contract.rs` - size-first `uno_host_services_install`; `uno_window_destroy` calls `set_root_visual(None)`
- `crates/uno-capi/tests/host_contract.rs` - small-size table test and live-tree destroy/re-enter test
- `crates/uno-host/src/input_event.rs` - `InputError::InvalidSize`, negative Resize validation, unit tests
- `crates/uno-element/src/content_root.rs` - `set_size` ignores negative/non-finite sizes with unit test
- `crates/uno-element/src/flyout_base.rs` - non-panicking position clamp; root-filtered `on_pointer_moved`
- `crates/uno-element/src/tool_tip_service.rs` - `seen_roots`, registration retain, root-scoped close hooks
- `crates/uno-element/tests/flyout.rs` - negative-resize show test and other-root pointer-move test
- `crates/uno-element/tests/tool_tip.rs` - four multi-root ToolTipService tests
- `bindings/c/uno_generic.h` - regenerated for updated host-contract doc comments
- `.planning/REQUIREMENTS.md` - TREE-09 IMM32 wording, TREE-12 v2 TSF requirement
- `.planning/phases/05-input-focus-gestures-and-popups/05-REVIEW-DISPOSITION.md` - WR-01..WR-05 fixed with hashes, `open: 6`

## Decisions Made
- Size budget raised to the measured 4261888 bytes (owner G-01 decision: extend, never trim; canary untouched).
- `on_pointer_moved` takes `root_state` rather than `state` to avoid shadowing the module-level `state()` helper; the `_state` parameter is gone and the root filter uses it.
- Tooltip popup root resolution is unchanged: a parentless tooltip popup still falls back to `most_recent_root_state()`, so the first-root test asserts `ToolTip::is_open` rather than popup ownership on root A.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Regenerated `bindings/c/uno_generic.h` after host-contract doc updates**
- **Found during:** Plan-level verification (`cargo xtask capi-header-check`)
- **Issue:** Task 1 updated the doc comments on `uno_host_services_install` and `uno_window_destroy`; cbindgen embeds doc comments, so the checked-in header drifted and `capi-header-check` failed.
- **Fix:** Ran `cbindgen --config crates/uno-capi/cbindgen.toml --crate uno-capi --output bindings/c/uno_generic.h crates/uno-capi`; only comment text changed.
- **Files modified:** `bindings/c/uno_generic.h`
- **Verification:** `cargo xtask capi-header-check` exits 0 (`capi-header-check: ok`).
- **Committed in:** `4c90ce5`

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** Necessary generated-output sync; no behavior change beyond doc comments.

## Issues Encountered
- The worktree lacks the gitignored `.cache/nuget/.../libSkiaSharp.dll`, so Skia-dependent workspace tests fail out of the box. Verification ran with `UNO_SKIA_LIB` pointing at the main checkout's cached `libSkiaSharp.dll`; with it set, `cargo test --workspace --no-fail-fast` and `cargo xtask port-status --check` exit 0.
- Plan verification results (all exit 0): `cargo test --workspace --no-fail-fast`, `cargo xtask size` (delta=+0), `cargo xtask size --features size-canary` (OVER BUDGET, exit 1 as required), `cargo xtask capi-harness`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask skia-gate`, `cargo xtask port-status --check`, `cargo run -p api-gen -- check`, `cargo xtask capi-header-check`, `cargo clippy --workspace --all-targets -- -D warnings`.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Phase 5 verification gaps are closed: size gate green on the measured tree with the canary still failing, WR-01..WR-05 fixed with regression tests and recorded in the disposition, TREE-09/TREE-12 wording amended.
- The orchestrator owns STATE.md/ROADMAP.md updates and the shared requirement traceability marks.

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

---
phase: 02-object-model-and-api-model
plan: "01"
subsystem: testing
tags: [cargo-workspace, clippy-lints, port-tracker, ci-gates, rust]

requires:
  - phase: 01-spikes-baseline-and-tooling
    provides: tools/xtask (size, image-diff), tools/api-gen, crates/uno-host, size budget and CI skeleton
provides:
  - Folded root workspace with the seven Phase 2 core crates and their final dependency edges (D-12)
  - workspace clippy lints denying todo/unimplemented/ignore_without_reason (D-11)
  - cargo xtask stub-gate (todo!/unimplemented!/non-waiver #[ignore] text scan)
  - cargo xtask port-status (--capture, --check, report) with pin enforcement, disposition grammar, members-present counts and PORTING.json
  - tracking/ documentation (header format, disposition vocabulary, deviations register layout)
  - CI steps: clippy -D warnings, stub-gate, one test run feeding port-status --check, api-gen drift check, porting artifact upload
affects: [02-02, 02-03, 02-04, 02-05, 02-06, 02-07, 02-08, 02-09, 02-10, 02-11, 02-12, 02-13, 02-14, 02-15, 02-16]

actuals:
  tokens: 22500   # chars/4 over the realized diff (90145 diff chars)
  tasks: 3
  commits: 4      # measured: git rev-list --count c671dbd6140ee46cb719f08b010cfaadb9f34873..HEAD

tech-stack:
  added:
    - slotmap =1.1.1 (workspace dep, pinned D-06; consumed by uno-capi from 02-14)
    - smallvec =1.16.6 (workspace dep, pinned D-06; consumed by uno-props from 02-09)
    - bitflags =2.13.2 (workspace dep, pinned D-06; consumed by uno-base/uno-props)
    - serde_json 1 in tools/xtask (tools-only, D-06; same requirement as api-gen)
  patterns:
    - Workspace folding: crates/* glob members + narrowed exclude, edition/lints inherited per crate
    - Self-scanning tooling: forbidden tokens assembled with concat! so the scanner never flags its own fixtures
    - Pinned-blob reads: --capture resolves upstream paths only via git cat-file/show at the cited SHA, never the working tree

key-files:
  created:
    - crates/uno-types/Cargo.toml, crates/uno-types/src/lib.rs
    - crates/uno-base/Cargo.toml, crates/uno-base/src/lib.rs
    - crates/uno-meta/Cargo.toml, crates/uno-meta/src/lib.rs
    - crates/uno-props/Cargo.toml, crates/uno-props/src/lib.rs
    - crates/uno-dispatch/Cargo.toml, crates/uno-dispatch/src/lib.rs
    - crates/uno-element/Cargo.toml, crates/uno-element/src/lib.rs
    - crates/uno-capi/Cargo.toml, crates/uno-capi/src/lib.rs
    - tools/xtask/src/stub_gate.rs
    - tools/xtask/src/port_status.rs
    - tracking/README.md
    - tracking/deviations/README.md
    - tracking/upstream-tests/README.md
  modified:
    - Cargo.toml (workspace fold, [workspace.dependencies], [workspace.lints.clippy])
    - Cargo.lock
    - crates/uno-host/Cargo.toml (folded; standalone Cargo.lock removed)
    - tools/api-gen/Cargo.toml (folded; standalone Cargo.lock removed)
    - tools/xtask/Cargo.toml (serde_json, [lints] workspace)
    - apps/hello/Cargo.toml ([lints] workspace)
    - tools/xtask/src/main.rs (stub-gate + port-status arms)
    - tools/xtask/src/stub_gate.rs (pub(crate) scan_files shared with port_status)
    - .github/workflows/ci.yml (gates in the size job, porting artifact)

key-decisions:
  - "Crate graph fixed (D-12): uno-types (no deps) <- uno-base (bitflags), uno-meta (no deps) <- uno-props (uno-base, uno-types, uno-meta, smallvec, bitflags); uno-dispatch (uno-host); uno-element (uno-base, uno-types, uno-meta, uno-props, uno-dispatch); uno-capi (all of the above plus slotmap, crate-type rlib+staticlib+cdylib)"
  - "apps/hello does NOT link the object model in Phase 2 (RESEARCH Open Question 4 / Pitfall 10, option a): cargo xtask size prints actual=108544, byte-identical to the pre-plan baseline, so no budget entry moves; revisit in Phase 3 when hello draws"
  - "forbid(unsafe_code) in every core crate except uno-base and uno-capi per ADR 0003"
  - "rustc-hash deliberately not declared: RESEARCH recommends a sorted const slice for name lookup; add only if a later plan measures a need"
  - "A ported upstream test only counts when its mapped Rust test exists, asserts something, and passes in the same test run (resolves the plan's unresolved prohibition 1 via an fn-body assert check)"

patterns-established:
  - "Port header (TOOL-02): //! Port of: / Implements: / Tests: lines parsed by cargo xtask port-status; every ported file from 02-02 onward carries one"
  - "Deviation register: one tracking/deviations/<plan>-<slug>.md per deviation, files: line is what the pin gate honours"
  - "Workspace crates opt into [workspace.lints.clippy] via [lints] workspace = true; new crates copy the doc-only stub crate shape"

requirements-completed: [TOOL-01, TOOL-02]

coverage:
  - id: D1
    description: "Root workspace folded: seven Phase 2 core crates with final dependency edges, uno-host and api-gen joined, D-06 = pins in [workspace.dependencies]"
    requirement: TOOL-01
    verification:
      - kind: other
        ref: "cargo metadata --no-deps lists uno-{types,base,meta,props,dispatch,element,capi}, uno-host, api-gen, xtask, hello; not uno-skia-sys"
        status: pass
      - kind: other
        ref: "cargo build --manifest-path spikes/s04-winit-pump/Cargo.toml (folded uno-host still resolves)"
        status: pass
      - kind: other
        ref: "cargo xtask size -> actual=108544 max=174080 (unchanged from pre-plan baseline)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Stub gate: cargo xtask stub-gate scans crates/tools/apps/tests for todo!, unimplemented! and non-waiver #[ignore]; workspace clippy lints deny the lint-level forms"
    requirement: TOOL-01
    verification:
      - kind: unit
        ref: "tools/xtask/src/stub_gate.rs#stub_gate::tests (8 tests: clean, todo, unimplemented, bare ignore, ignore-without-waiver, waiver-without-link, waiver-with-link, sorted/skips)"
        status: pass
      - kind: other
        ref: "cargo xtask stub-gate -> exit 0 on this tree"
        status: pass
    human_judgment: false
  - id: D3
    description: "Port tracker: header parser, pin enforcement with deviations allowance, disposition grammar, members-present vs api/model/uno-api.json, ported-test existence/assertion/pass rules, --capture idempotency, PORTING.json"
    requirement: TOOL-02
    verification:
      - kind: unit
        ref: "tools/xtask/src/port_status.rs#port_status::tests (13 tests incl. git-repo capture fixtures)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check -> exit 0, empty table (no ported files yet)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Tracking documentation: header format, disposition vocabulary, deviations register layout, upstream-tests inventory rules"
    requirement: TOOL-02
    verification:
      - kind: other
        ref: "tracking/README.md contains //! Port of:, //! Implements:, //! Tests:, awaiting:, n/a:, undecided; deviations README contains kind:, files:, upstream:, reason:"
        status: pass
    human_judgment: false
  - id: D5
    description: "CI gates on both OSes: clippy -D warnings, stub-gate, one tee'd test run feeding port-status --check --test-log, api-gen drift check, porting-<os> artifact upload"
    requirement: TOOL-01
    verification:
      - kind: other
        ref: "all five new step commands run locally with exit 0 (see Verification Evidence)"
        status: pass
      - kind: other
        ref: "grep checks: four commands present, 0 bare `run: cargo test --workspace$`, every uses: pins a 40-hex SHA"
        status: pass
    human_judgment: false

duration: 11 min
started: 2026-12-16T04:07:19Z
completed: 2026-12-16T04:17:59Z
plan_head_before: c671dbd6140ee46cb719f08b010cfaadb9f34873
plan_head_after: 1a461cbe590ad3f127b37473f8d5872892d2d315
commits: 4
status: complete
---

# Phase 2 Plan 1: Port-tracking gates and workspace fold Summary

**Workspace folded with seven doc-only core crates on final D-12 edges, clippy stub lints denied, `cargo xtask stub-gate` and `cargo xtask port-status` landed as CI gates alongside the api-gen drift check — before any ported file exists.**

## Performance

- **Duration:** 11 min
- **Started:** 2026-12-16T04:07:19Z
- **Completed:** 2026-12-16T04:17:59Z
- **Tasks:** 3/3
- **Files modified:** 29

## Accomplishments
- Root workspace now builds every Phase 2 crate in one `Cargo.lock`; `tools/api-gen` and `crates/uno-host` folded (standalone workspaces and locks removed); `spikes/s04-winit-pump` still builds against the folded `uno-host`; `cargo xtask size` unchanged at `actual=108544`.
- `cargo xtask stub-gate` (8 tests) rejects `todo!`, `unimplemented!` and any `#[ignore]` whose reason is not `waiver: ... <http link>`; the three lint-level forms are also denied via `[workspace.lints.clippy]`.
- `cargo xtask port-status` (13 tests, TDD RED->GREEN) parses `//! Port of:` headers, enforces the pins `winui@14364e6c` / `uno@2644c82a6f` with per-file deviation allowance, validates dispositions, counts members present against `api/model/uno-api.json`, requires `ported` tests to exist/assert/pass, and captures byte-identical upstream-test inventories from pinned blobs.
- CI's `size` job now runs clippy `-D warnings`, the stub gate, one tee'd test run consumed by `port-status --check --test-log`, and `cargo run -p api-gen -- check`, uploading `PORTING.json` per OS.

## Verification Evidence (all exit 0, run locally 2026-12-16)

| Command | Result |
|---|---|
| `cargo test -p xtask stub_gate` | 8 passed |
| `cargo test -p xtask port_status` | 13 passed (full xtask suite: 33 passed) |
| `cargo test --workspace --no-fail-fast` | all crates ok (api-gen 9, uno-host 5, xtask 33) |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask stub-gate` | exit 0, no findings |
| `cargo xtask port-status --check` and `--check --test-log target/test.log` | exit 0, empty table (`PORTING.json` = `{"files":[],"violations":[]}`) |
| `cargo run -p api-gen -- check` | exit 0, no drift |
| `cargo build --manifest-path spikes/s04-winit-pump/Cargo.toml` | exit 0 |
| `cargo xtask size` | `actual=108544 max=174080 delta=-65536` (identical to the pre-plan baseline run) |

Note: cargo 1.100 prints `unused dependency` manifest warnings for the doc-only crates (their D-12 edges are deliberately declared ahead of use). They are cargo warnings, not rustc lints, so `-D warnings` does not fail on them and builds exit 0; they disappear as the filling plans land.

## Task Commits

Each task was committed atomically (Task 2 followed TDD, hence two commits):

1. **Task 1: workspace folded, lints on, stub gate end to end (tracer)** - `a3d7c8f` (build)
2. **Task 2: port tracker** - `dd446c7` (test, RED) + `515bd04` (feat, GREEN)
3. **Task 3: CI gates** - `1a461cb` (ci)

## Files Created/Modified
- `Cargo.toml` - members `crates/*`, narrowed exclude, `[workspace.dependencies]` (D-06 pins + path crates), `[workspace.lints.clippy]` deny stubs
- `crates/uno-{types,base,meta,props,dispatch,element,capi}/` - seven doc-only crates with final dependency edges; `forbid(unsafe_code)` everywhere except `uno-base`/`uno-capi`
- `tools/xtask/src/stub_gate.rs` - stub-gate scan + 8 tests + `pub(crate)` shared file walk
- `tools/xtask/src/port_status.rs` - tracker (capture/check/report) + 13 tests with git-repo capture fixtures
- `tools/xtask/src/main.rs` - `stub-gate` and `port-status` arms, usage string
- `tracking/README.md`, `tracking/deviations/README.md`, `tracking/upstream-tests/README.md` - header format, disposition vocabulary, deviation entry format, inventory rules
- `.github/workflows/ci.yml` - four gate steps, tee'd test run, `porting-${{ matrix.os }}` artifact (pinned upload SHA)
- `crates/uno-host/Cargo.toml`, `tools/api-gen/Cargo.toml` - folded; `Cargo.lock`s deleted; `tools/xtask/Cargo.toml` + `apps/hello/Cargo.toml` opt into workspace lints

## Crate graph (fixed here, D-12)

```text
uno-types (no deps)
uno-base  (bitflags)                                  <- unsafe allowed (ADR 0003)
uno-meta  (no deps)
uno-props (uno-base, uno-types, uno-meta, smallvec, bitflags)
uno-dispatch (uno-host)
uno-element  (uno-base, uno-types, uno-meta, uno-props, uno-dispatch)
uno-capi (uno-base, uno-types, uno-meta, uno-props, uno-dispatch, uno-element, slotmap)
          crate-type = [rlib, staticlib, cdylib]      <- unsafe allowed (extern "C")
```

`apps/hello` links none of these in Phase 2 (Pitfall 10 option a), so the size budget is untouched.

## Decisions Made
- Crate graph as above (Claude's discretion within D-12, per the plan's context block).
- `apps/hello` does not link the object model in Phase 2; `cargo xtask size` verified byte-identical before/after. Revisit in Phase 3 under size-budget.toml's recorded-reason rule.
- `rustc-hash` not declared (RESEARCH lean recommendation); add only on a measured need.
- Resolved the plan's unresolved prohibition "a test must not count as ported when its Rust body is empty or asserts nothing": `port-status --check` brace-counts the mapped `fn` body and requires an `assert` token, plus the `ok` log entry (see Deviation 1).
- `tracking/deviations/README.md` is skipped by the deviation parser so its format example can never exempt a real path from the pin gate.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] Ported tests must assert something**
- **Found during:** Task 2 (behavior block)
- **Issue:** The plan's prohibitions listed "must not let a test count as ported when its Rust body is empty or asserts nothing" as unresolved; the behavior block only required the mapped fn to exist and pass.
- **Fix:** `port_status::run_check` additionally brace-counts the mapped fn body and fails when it contains no `assert` token.
- **Files modified:** tools/xtask/src/port_status.rs
- **Verification:** `ported_requires_existing_passing_rust_test` covers the empty-body case (fails).
- **Committed in:** 515bd04

**2. [Rule 2 - Reuse] Shared file walk exposed from stub_gate**
- **Found during:** Task 2
- **Issue:** port_status needs the same `.rs` walk (scan roots, target/spikes/generated skips) as stub_gate; the plan's Task 2 file list did not include stub_gate.rs.
- **Fix:** Refactored `scan_files`/`collect_rs` in stub_gate.rs to `pub(crate)` and reused them instead of duplicating the walk.
- **Files modified:** tools/xtask/src/stub_gate.rs
- **Verification:** All 8 stub_gate tests still pass; stub-gate exit 0.
- **Committed in:** 515bd04

**3. [Rule 2 - Missing critical] xtask and hello opted into the workspace lints**
- **Found during:** Task 1
- **Issue:** `[workspace.lints.clippy]` only applies to crates with `[lints] workspace = true`; the plan named the folded crates but not the two pre-existing members, leaving xtask/hello uncovered by the deny lints.
- **Fix:** Added `[lints] workspace = true` to `tools/xtask/Cargo.toml` and `apps/hello/Cargo.toml`.
- **Files modified:** tools/xtask/Cargo.toml, apps/hello/Cargo.toml
- **Verification:** `cargo clippy --workspace --all-targets -- -D warnings` exit 0.
- **Committed in:** a3d7c8f

**4. [Rule 1 - Bug] Self-scan and self-header hazards in the tooling**
- **Found during:** Task 1 and Task 2
- **Issue:** The stub gate flagged its own finding labels (`#[ignore]` literals), and port_status's own test fixtures contained column-0 `//! Port of:` lines that would have made port_status.rs look like a ported file with a missing inventory (breaking `--check` exit 0 on the real tree).
- **Fix:** Forbidden tokens assembled with `concat!` (stub_gate) and fixture header text built as `concat!` string-per-line (port_status); finding kind uses a `concat!` constant.
- **Files modified:** tools/xtask/src/stub_gate.rs, tools/xtask/src/port_status.rs
- **Verification:** `cargo xtask stub-gate` and `cargo xtask port-status --check` both exit 0 on the real tree.
- **Committed in:** a3d7c8f, 515bd04

---

**Total deviations:** 4 auto-fixed (3 missing-critical, 1 bug/reuse)
**Impact on plan:** All within the plan's intent; no scope creep, no architectural change. Prohibition 2 (CI reads only checked-in inventories) is satisfied by design: `--check` never touches the upstream clones.

## Issues Encountered
None beyond the deviations above. CI itself has not run (the owner pushes when ready; no push was made, per repo rules).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Every Wave 2+ plan can add code to its crate without touching the root `Cargo.toml` or `Cargo.lock`'s member list (dependency additions still update the lock, which is expected and serialized by the wave merge).
- `UNKNOWN_TYPE_IS_ERROR` in port_status.rs stays `false` until 02-06 lands the full API model (21 types today).
- Ported files from 02-02 onward must carry the `//! Port of:` header; the tracker's README documents the format.
- TDD evidence for Task 2 was observed as a failing-then-passing inline test suite (`cargo test -p xtask port_status`: 12 failed at RED `dd446c7`, 13 passed at GREEN `515bd04`); no `.gsd/tdd-evidence` record was required because this plan is `type: execute` (task-level `tdd="true"`), not a `type: tdd` plan.

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

All created files exist on disk; all four task commits (a3d7c8f, dd446c7, 515bd04, 1a461cb) are ancestors of HEAD.

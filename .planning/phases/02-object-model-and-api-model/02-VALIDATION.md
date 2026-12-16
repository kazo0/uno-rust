---
phase: "2"
slug: "object-model-and-api-model"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: true) (#2117)
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-15"
---

# Phase 2 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in `#[test]` (cargo test), Miri for the refcount module, C harness (clang/cc) |
| **Config file** | root `Cargo.toml` workspace; `.github/workflows/ci.yml` |
| **Quick run command** | `cargo test -p <crate>` |
| **Full suite command** | `cargo test --workspace && cargo xtask stub-gate && cargo xtask port-status --check && cargo run -p api-gen -- check && cargo xtask capi-header-check` |
| **Estimated runtime** | ~60–180 seconds (Rust workspace tests + gates; Miri and C harness in CI) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p <touched crate>` + `cargo xtask stub-gate`
- **After every plan wave:** Run the full suite command above; for wave 2 also `cargo +nightly-2026-11-07 miri test -p uno-base` (Miri stays out of the per-task loop)
- **Before `/gsd-verify-work`:** Full suite green + Miri job + C harness + size budget green
- **Max feedback latency:** 180 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 02-01-01 | 01 | 1 | TOOL-01 | T-02-SC, T-02-06 | Workspace folded, lints deny todo/unimplemented, stub gate scans the tree | tracer | `cargo test -p xtask stub_gate && cargo xtask stub-gate && cargo clippy --workspace --all-targets -- -D warnings` | ✅ | ✅ green |
| 02-01-02 | 01 | 1 | TOOL-02 | T-02-07 | Port tracker parses headers, pins, deviations, inventories | unit | `cargo test -p xtask port_status && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-01-03 | 01 | 1 | TOOL-01, TOOL-02 | T-02-SC | CI gates: clippy, stub gate, port-status, api-gen check | CI | `cargo run -p api-gen -- check && cargo xtask port-status --check && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-02-01 | 02 | 2 | ABI-01 | T-02-08 | Enum, struct, routed event through api-gen with IDs kept | tracer | `cargo test -p api-gen && cargo run -p api-gen -- check && cargo build -p uno-meta` | ✅ | ✅ green |
| 02-02-02 | 02 | 2 | ABI-01 | T-02-09 | Multi-source load, overrides, defaults overlay, DP/attached merge, overload keys | unit | `cargo test -p api-gen && cargo run -p api-gen -- check` | ✅ | ✅ green |
| 02-02-03 | 02 | 2 | ABI-01 | T-02-SC | SPIKE-08 crate code pruned, workspace green | unit | `test ! -e spikes/s08-api-model/src/api_tables.rs && cargo test --workspace && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-03-01 | 03 | 2 | OBJM-06 | T-02-10 | Thickness "1,2" through ported ThicknessFromString | tracer | `cargo test -p uno-types && cargo xtask stub-gate && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-03-02 | 03 | 2 | OBJM-06 | T-02-10 | GridLength, CornerRadius, Duration, KeyTime, Color, Matrix, FontWeight, Point/Size/Rect converters + ported Uno tests | unit | `cargo test -p uno-types && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-03-03 | 03 | 2 | OBJM-06 | T-02-11 | Geometry mini-language, Uri, no-panic corpus | unit | `cargo test -p uno-types && cargo clippy -p uno-types --all-targets -- -D warnings && cargo xtask stub-gate && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-04-01 | 04 | 2 | OBJM-09 | T-02-12 | Strong/Weak over ObjHeader; parent-child freed, live count 0 | tracer | `cargo test -p uno-base` (Miri in 02-04-03 / wave gate) | ✅ | ✅ green |
| 02-04-02 | 04 | 2 | OBJM-09 | T-02-04, T-02-13 | 10k wide + 10k deep drop; self-weak handler; tracker hook; Foreign take-once | unit | `cargo test -p uno-base` (Miri in 02-04-03 / wave gate) | ✅ | ✅ green |
| 02-04-03 | 04 | 2 | OBJM-09 | T-02-12 | Miri job in CI over uno-base | Miri + CI | `cargo +nightly-2026-11-07 miri test -p uno-base` | ✅ | ✅ green |
| 02-05-01 | 05 | 2 | OBJM-08 | T-02-03 | Cross-thread try_enqueue runs inside pump on UI thread | tracer | `cargo test -p uno-host -p uno-dispatch && cargo build --manifest-path spikes/s04-winit-pump/Cargo.toml` | ✅ | ✅ green |
| 02-05-02 | 05 | 2 | OBJM-08 | T-02-03 | Priorities, RunAsync, re-entrancy, DispatcherTimer on fake clock | unit | `cargo test -p uno-dispatch && cargo xtask port-status --check && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-05-03 | 05 | 2 | OBJM-08 | T-02-14 | Wrong-thread and teardown edges | unit | `cargo test -p uno-dispatch && cargo clippy -p uno-dispatch -p uno-host --all-targets -- -D warnings` | ✅ | ✅ green |
| 02-06-01 | 06 | 3 | ABI-01 | T-02-15 | Pinned XamlOM export + ModelFactory.Create emits UIElement | tracer | `pwsh -NoProfile -File tools/xamlom-extract/run.ps1 -Out target/xamlom-tracer.json && grep -q ... target/xamlom-tracer.json` | ✅ | ✅ green |
| 02-06-02 | 06 | 3 | ABI-01 | T-02-16, T-02-SC | Full extraction, D-03 filter, IDL check, deterministic; IDs kept (guard) | integration | `pwsh -NoProfile -File tools/xamlom-extract/run.ps1 && git ls-files --error-unmatch api/sources/xamlom.json && git diff --exit-code HEAD -- api/sources/xamlom.json && cargo run -p api-gen -- check` (after the task commit); ids.lock guard | ✅ | ✅ green |
| 02-06-03 | 06 | 3 | ABI-01, TOOL-02 | T-02-16 | Tracker strict on unknown types; api-gen tests on real model; size unchanged | unit | `cargo test -p api-gen -p xtask && cargo xtask port-status --check && cargo xtask size` | ✅ | ✅ green |
| 02-07-01 | 07 | 4 | OBJM-01 | T-02-17 | Name -> TypeIndex -> TypeInfo -> base chain -> property, no startup registration | tracer | `cargo test -p uno-meta && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-07-02 | 07 | 4 | OBJM-01 | T-02-18 | Dynamic type/property range above DYNAMIC_BASE | unit | `cargo test -p uno-meta && cargo clippy -p uno-meta --all-targets -- -D warnings && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-08-01 | 08 | 4 | OBJM-03, ABI-01 | T-02-19 | UIElement.Opacity default from the pinned switch | tracer | `dotnet run tools/defaults-extract/defaults.cs && cargo run -p api-gen -- check && grep -q ... api/sources/defaults.json` | ✅ | ✅ green |
| 02-08-02 | 08 | 4 | OBJM-03, ABI-01 | T-02-19, T-02-SC | Full default switch, inherited, computed, zero-of-type; no SPIKE-08 hand defaults left | integration | `dotnet run tools/defaults-extract/defaults.cs && git ls-files --error-unmatch api/sources/defaults.json && git diff --exit-code HEAD -- api/sources/defaults.json && cargo run -p api-gen -- check && cargo test -p api-gen` (after the task commit) | ✅ | ✅ green |
| 02-08-03 | 08 | 4 | OBJM-03 | T-02-19 | Uno cross-check report + deviation entry | integration | `dotnet run tools/defaults-extract/defaults.cs && git ls-files --error-unmatch api/sources/defaults.json api/sources/defaults-check.md && git diff --exit-code HEAD -- api/sources/defaults.json api/sources/defaults-check.md && cargo xtask port-status --check` (after the task commit) | ✅ | ✅ green |
| 02-09-01 | 09 | 5 | OBJM-03, OBJM-06 | T-02-01 | SolidColorBrush local/default store, observer, brush-from-string | tracer | `cargo test -p uno-props && cargo xtask port-status --check && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-09-02 | 09 | 5 | OBJM-03 | T-02-01, T-02-02 | Validation errors, callback order, Clear/ReadLocal, SPIKE-06 torture, vtable default hook (DefaultValueProvider) | unit | `cargo test -p uno-props && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-09-03 | 09 | 5 | OBJM-03, ABI-03 | T-02-02, T-02-20 | Custom DPs with PropertyMetadata incl. CreateDefaultValueCallback; Foreign release once | unit | `cargo test -p uno-props && cargo clippy -p uno-props --all-targets -- -D warnings && cargo xtask stub-gate && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-10-01 | 10 | 6 | OBJM-02 | T-02-21 | Default/style/local/animation precedence matrix | tracer | `cargo test -p uno-props --test precedence && cargo test -p uno-props` | ✅ | ✅ green |
| 02-10-02 | 10 | 6 | OBJM-02, OBJM-03 | T-02-22 | ReadLocalValue/template-bound, animation edges, ported Uno precedence tests | unit | `cargo test -p uno-props && cargo xtask port-status --check && cargo xtask stub-gate && cargo clippy -p uno-props --all-targets -- -D warnings` | ✅ | ✅ green |
| 02-11-01 | 11 | 6 | OBJM-07 | T-02-23 | DependencyObjectCollection insert raises VectorChanged | tracer | `cargo test -p uno-element && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-11-02 | 11 | 6 | OBJM-07 | T-02-24 | Full vector semantics, ItemCollection, re-entrancy, ported Uno tests | unit | `cargo test -p uno-element && cargo xtask port-status --check && cargo xtask stub-gate && cargo clippy -p uno-element --all-targets -- -D warnings` | ✅ | ✅ green |
| 02-12-01 | 12 | 7 | OBJM-01, TREE-01 | T-02-25 | Canvas activated by name, child added, Parent set, VisualTreeHelper walk | tracer | `cargo test -p uno-element && cargo test -p uno-props && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-12-02 | 12 | 7 | TREE-01 | T-02-25 | Control/ContentControl/UserControl/TextBlock; Content as logical child; parent errors | unit | `cargo test -p uno-element && cargo xtask port-status --check && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-12-03 | 12 | 7 | TREE-01 | T-02-26 | VisualTreeHelper edge cases, ported Uno test | unit | `cargo test -p uno-element && cargo xtask port-status --check && cargo clippy -p uno-element --all-targets -- -D warnings` | ✅ | ✅ green |
| 02-13-01 | 13 | 8 | TREE-03 | T-02-27 | Routed bubble, OriginalSource, Handled, handledEventsToo | tracer | `cargo test -p uno-element --test routed && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-13-02 | 13 | 8 | TREE-01 | T-02-28 | Enter/Leave sync; Loaded/Unloaded in WinUI order through dispatcher | unit | `cargo test -p uno-element --test loaded_order && cargo test -p uno-element && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-13-03 | 13 | 8 | OBJM-09 | T-02-29 | 10k live trees drop to zero; handler contexts never leak | unit | `cargo test -p uno-element --test lifetime && cargo xtask stub-gate && cargo clippy -p uno-element --all-targets -- -D warnings` | ✅ | ✅ green |
| 02-14-01 | 14 | 8 | ABI-01 | T-02-05, T-02-30 | C harness: create Canvas, set/get Opacity by ID, release, stale-handle status | tracer + C integration | `cargo test -p uno-capi && cargo xtask capi-header-check && cargo xtask capi-harness` | ✅ | ✅ green |
| 02-14-02 | 14 | 8 | ABI-01, ABI-03 | T-02-31, T-02-32 | Full typed surface, Foreign custom property, callbacks, thread/panic edges | unit + C integration | `cargo test -p uno-capi && cargo xtask capi-header-check && cargo xtask capi-harness && cargo clippy -p uno-capi --all-targets -- -D warnings` | ✅ | ✅ green |
| 02-14-03 | 14 | 8 | ABI-01 | T-02-SC | ABI CI job; SPIKE-06 crate pruned | CI | `test ! -e spikes/s06-reentrancy/src/rc.rs && cargo test --workspace && cargo xtask capi-header-check && cargo xtask capi-harness` | ✅ | ✅ green |
| 02-15-01 | 15 | 9 | OBJM-05 | T-02-33 | DataContext inherited to grandchild and change notified | tracer | `cargo test -p uno-element --test inheritance && cargo test -p uno-props && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-15-02 | 15 | 9 | OBJM-04, OBJM-05 | T-02-33 | Attached props, FlowDirection, text formatting, SC-1 matrix, ported Uno tests | unit | `cargo test -p uno-props -p uno-element && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-15-03 | 15 | 9 | OBJM-05 | T-02-34 | RequestedTheme walk and theme on Enter | unit | `cargo test -p uno-props -p uno-element && cargo xtask stub-gate && cargo clippy --workspace --all-targets -- -D warnings && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-16-01 | 16 | 9 | TREE-02 | T-02-35 | Name registered in page scope found from descendant | tracer | `cargo test -p uno-element --test namescope && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-16-02 | 16 | 9 | TREE-02 | T-02-36 | Template/UserControl scopes, duplicates, weak registrations, ported Uno tests | unit | `cargo test -p uno-element && cargo xtask port-status --check && cargo xtask stub-gate && cargo clippy -p uno-element --all-targets -- -D warnings` | ✅ | ✅ green |
| 02-17-01 | 17 | 1 | TREE-01, OBJM-09 | T-02-SC | Content self/ancestor/already-parented rejected before store mutation | tracer | `cargo test -p uno-element -p uno-props && cargo xtask capi-harness` | ✅ | ✅ green |
| 02-17-02 | 17 | 1 | TREE-01, OBJM-09 | T-02-SC | Collection removals clear parent only when owned; clear no-dispatcher guard | unit | `cargo test -p uno-element -p uno-props && cargo xtask capi-harness` | ✅ | ✅ green |
| 02-18-01 | 18 | 1 | ABI-01 | T-02-SC | Handles issued process-wide keyed by owning thread | tracer | `cargo test -p uno-capi --test threads` | ✅ | ✅ green |
| 02-18-02 | 18 | 1 | ABI-01 | T-02-SC | Posted releases routed to owning thread | unit | `cargo test -p uno-capi && cargo xtask capi-header-check && cargo xtask capi-harness` | ✅ | ✅ green |
| 02-19-01 | 19 | 2 | OBJM-05 | T-02-SC | IsTextScaleFactorEnabled cross-DP family inheritance | tracer | `cargo test -p uno-props -p uno-element` | ✅ | ✅ green |
| 02-19-02 | 19 | 2 | OBJM-05 | T-02-SC | Family owner matching by assignability | unit | `cargo test -p uno-props -p uno-element && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-20-01 | 20 | 1 | TOOL-01, TOOL-02 | T-02-SC | Extractor scans past all attributes; awaiting on completed plans rejected | tracer | `cargo test -p xtask port_status && cargo xtask port-status --check` | ✅ | ✅ green |
| 02-20-02 | 20 | 1 | TOOL-01 | T-02-SC | when_set_parent ported; stale dispositions re-grounded | unit | `cargo test -p uno-props && cargo xtask port-status --check && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-21-01 | 21 | 1 | OBJM-07 | T-02-46 | Displaced Foreign dropped after items borrow ends, before VectorChanged (all five mutators) | tracer | `cargo test -p uno-element --test collections && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ✅ | ✅ green |
| 02-21-02 | 21 | 1 | OBJM-07 | T-02-47 | Last-object Foreign release re-enters vector/DOC/ItemCollection without panic | unit | `cargo test --workspace && cargo xtask port-status --check && cargo xtask capi-harness` | ✅ | ✅ green |

Generated from the 16 plans / 9 waves (waves: 1 = 02-01; 2 = 02-02..02-05; 3 = 02-06; 4 = 02-07, 02-08; 5 = 02-09; 6 = 02-10, 02-11; 7 = 02-12; 8 = 02-13, 02-14; 9 = 02-15, 02-16). Every task has an `<automated>` verify; the slow gates (Miri, `pwsh` XamlOM build, C harness, `cargo test --workspace`) sit at the end of their plan or in the wave gate, not in the per-task loop.

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `tools/xtask` stub-gate + port-status (02-01 lands before any ported file)
- [ ] Root `Cargo.toml` `[workspace.lints.clippy]` `todo`/`unimplemented`/`ignore_without_reason` = "deny"; CI step `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] CI jobs: `api-gen check`, capi header diff, Miri (nightly pin + `miri` component), C harness (ubuntu)
- [ ] `tracking/deviations/` (one file per deviation, D-13; format in `tracking/deviations/README.md`) and `tracking/upstream-tests/` captured inventories

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| *(none)* | — | — | All phase behaviors have automated verification |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies (39 automated COVERED)
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 180s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** validated 2026-12-16 — 39 automated COVERED, 0 manual-only

## Validation Audit 2026-12-16

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |

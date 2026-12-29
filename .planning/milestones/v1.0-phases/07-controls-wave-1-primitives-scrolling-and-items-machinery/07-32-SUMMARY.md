---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 32
subsystem: host-headless / stress / ci
status: complete
tags: [stress, virtualization, ItemsStackPanel, ItemsRepeater, baseline, ci, phase-gate]
requires: [07-01..07-31, 07-33..07-41]
provides:
  - uno_host_headless::stress_page (StressLayout, StressPage, build_stress_page, scroll_frame, scripted_scroll)
  - stress binary (counting allocator, hand-written JSON record)
  - baseline/stress-07.json (informational record)
  - Win32 example stress_page
  - CI port-status --closed-phase phase7
affects: [crates/uno-host-headless, crates/uno-host-win32, baseline, .github/workflows/ci.yml, .gitignore]
tech-stack:
  added: []
  patterns: [one shared page builder for test, runner and Win32 mount; counting GlobalAlloc confined to a host-crate bin]
key-files:
  created:
    - crates/uno-host-headless/src/stress_page.rs
    - crates/uno-host-headless/src/bin/stress.rs
    - crates/uno-host-headless/tests/stress_small.rs
    - crates/uno-host-win32/examples/stress_page.rs
    - baseline/stress-07.json
  modified:
    - crates/uno-host-headless/Cargo.toml
    - crates/uno-host-headless/src/lib.rs
    - baseline/BASELINE.md
    - .github/workflows/ci.yml
    - .gitignore
decisions:
  - "The scripted scroll sweeps the whole list in N ChangeView frames (no animation), so each stress frame replaces the realized window; frame times are per run, not medians over runs, and BASELINE.md says so"
  - "uno-binding (workspace crate) joins uno-meta in uno-host-headless [dependencies] so the item template's TextBlock binds Text to the item"
  - ".gitignore re-includes crates/*/src/bin/: the existing bin/ rule (for .NET output) hid Cargo binary targets"
metrics:
  duration: ~75 min
  completed: 2026-12-19
actuals:
  tokens: 9200
  tasks: 3
  commits: 3
plan_head_before: 72cd49e8f77b9174237eafc97860941aec943689
plan_head_after: 100ac54437de071ab00ceb15f98ae7e225938987
---

# Phase 7 Plan 32: Stress pages, record and Phase 7 completion gate Summary

One builder (`build_stress_page`) makes the four 100k-item virtualizing pages (ItemsControl + ItemsStackPanel, ItemsRepeater + Stack/UniformGrid/Flow, each in a vertical ScrollViewer, item template `Border > TextBlock Text="{Binding}"`). A gated test sweeps them at 2,000 items, a release binary records an informational JSON measurement at 100,000 items, a Win32 example mounts the same tree, and CI now fails on any Phase 7 test-queue row that is left.

## Tasks

| # | Task | Commit |
|---|------|--------|
| 1 | Tracer: shared page builder + small-count ItemsStackPanel check | 2b0ed95 |
| 2 | All four layouts in the gated test, stress binary, `baseline/stress-07.json`, BASELINE.md section | e86b4db |
| 3 | Win32 `stress_page` example, CI `--closed-phase phase7` | 100ac54 |

Tracer gate (Task 1): `cargo test -p uno-host-headless --test stress_small` and `cargo xtask stub-gate` re-ran green before expansion.

## Results

**Gated test (`tests/stress_small.rs`, 2,000 items, 400 px host, 40 frames).** Bound = (viewport x (1 + cache) / 30 px + 3 lines) x items per line; distinct containers are held as `Strong` so a freed address cannot pass for a reused one.

| Page | realized at rest | max realized | distinct containers over the sweep | bound |
|------|------|------|------|------|
| items-stack-panel | 67 | 68 | 68 | 70 |
| repeater-stack | 28 | 43 | 43 | 43 |
| repeater-uniform-grid | 109 | 166 | 167 | 172 |
| repeater-flow | 109 | 166 | 166 | 172 |

**Record (`baseline/stress-07.json`, release, 100,000 items, 120 frames, AMD EPYC 4244P, Windows 11 Enterprise 10.0.26300; commit field = 2b0ed95, the HEAD the binary ran on).** Informational only, not a comparison and not a claim:

| Page | p50 ms | p95 ms | max ms | peak alloc bytes | live containers | live objects |
|------|------|------|------|------|------|------|
| items-stack-panel | 84.683 | 86.491 | 96.627 | 59,620,294 | 69 | 727 |
| repeater-stack | 23.536 | 24.861 | 32.984 | 57,140,078 | 43 | 377 |
| repeater-uniform-grid | 94.520 | 97.552 | 106.097 | 67,850,570 | 167 | 1369 |
| repeater-flow | 92.276 | 95.267 | 101.123 | 67,778,530 | 166 | 1361 |

Each frame jumps about 25,000 px (1/120 of the extent), so it re-realizes the whole window and replays a 400 x 400 software raster frame.

**Phase gate.**
- `cargo test --workspace --no-fail-fast` > `target/test.log`: 3,480 passed, 0 failed, 1 ignored.
- `cargo xtask port-status --check --test-log target/test.log --closed-phase phase7`: exit 0. No `awaiting:07-*` row remains, so nothing was re-tagged.
- `cargo xtask template-contract --check`: "contracts valid". The contract files for ContentControl, Frame, ScrollViewer, ScrollBar, Thumb, RepeatButton and ToolTip all exist, along with Button.
- `cargo run -p api-gen -- check`, `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo build -p uno-host-win32 --example stress_page`: green. A smoke run of `--frames 30` (repeater-flow and items-stack-panel, 100k items) opened a window and exited 0. The manual wheel-scroll visual check is still to do: `cargo run -p uno-host-win32 --example stress_page -- --layout repeater-flow`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `crates/*/src/bin/` was gitignored**
- **Found during:** Task 2
- **Issue:** `.gitignore`'s `bin/` rule (for .NET build output) ignored `crates/uno-host-headless/src/bin/stress.rs`.
- **Fix:** Added `!/crates/*/src/bin/` right after it.
- **Files modified:** .gitignore
- **Commit:** e86b4db

**2. [Rule 3 - Blocking] `uno-binding` added to uno-host-headless `[dependencies]`**
- **Found during:** Task 1
- **Issue:** The planned item template (Border + TextBlock showing the item) needs `{Binding}` on `TextBlock.Text`, and `uno_element` does not re-export the binding API. Acceptance asked for only the `uno-meta` line in Cargo.toml.
- **Fix:** Added `uno-binding.workspace = true`. It is an internal workspace crate, with no external package and no Cargo.lock entry beyond the workspace edge. `uno-meta` moved from dev-dependencies to dependencies as planned.
- **Commit:** 2b0ed95

**3. [Rule 1 - Bug, worked around] Exit abort from TLS teardown order**
- **Found during:** Task 2
- **Issue:** When a page was unmounted without pumping, the routed-event queue's thread-local was dropped after the binding engine's at main-thread exit, which aborted (`AccessError`).
- **Fix:** The runner calls `run_until_idle` after each unmount, so the queue drains before the next page is measured. The core teardown order is not fixed here. It is logged in `deferred-items.md` (same class as the 07-30 fix).
- **Commit:** e86b4db

**4. Test bound includes the repeater's scroll-anchor line**
- The repeater-stack page realizes one more element than viewport + cache + 2 edge lines: the scroll anchor. The bound counts 3 extra lines, and a comment says why.

## Known Stubs

None.

## Threat Flags

None. The counting allocator (T-07-38) forwards every call to `System` with relaxed atomics, lives only in the bin target, and has a SAFETY comment. The record carries commit, profile, os and cpu (T-07-39). No external crate was added, and the JSON is written by hand (T-07-SC).

## Self-Check: PASSED

- FOUND: crates/uno-host-headless/src/stress_page.rs, src/bin/stress.rs, tests/stress_small.rs, crates/uno-host-win32/examples/stress_page.rs, baseline/stress-07.json
- FOUND commits: 2b0ed95, e86b4db, 100ac54

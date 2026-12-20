---
phase: "10"
slug: "webassembly-host"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-20"
---

# Phase 10 — WebAssembly host validation

## Test infrastructure

| Property | Value |
|---|---|
| Existing tests | Cargo integration tests, xtask gates and the Phase 1 browser probes |
| Configuration | Workspace `Cargo.toml`, `image-diff-policy.toml` and `image-diff-policy-gl.toml` |
| Quick check | `cargo test --locked -p uno-host -p uno-dispatch` |
| Workspace check | `cargo test --locked --workspace --no-fail-fast` and the existing CI gates |
| Browser checks | Run a release package over ordinary HTTP without cross-origin isolation. Exercise forced raster and WebGL2 separately. Record browser, renderer, build revision, asset hashes and failure diagnostics. |

On 2026-12-20 the quick check passed 36 tests at `f4c6ad7`. The following dependency check exposed the current browser build blocker.

```powershell
cargo +nightly-2026-11-07 tree --offline --locked --target wasm32-unknown-emscripten -p catalog -p uno-capi -e normal,features -i uno-skia-sys
```

The catalog pulls in `uno-skia-sys/dynamic` through `uno-host-headless`. Repeat this check after 10-01 and verify the browser links exactly one static Skia. Check that Desktop still loads its native library.

## Sampling rate

- After each task, run the quick check and the affected scenario. Aim for a five-minute maximum for a warm local probe. Record actual times during execution.
- At each wave, rerun affected scenarios from earlier waves, strict Clippy, core purity, stub, Skia, tracker and template checks. Reuse the same workspace test log for the tracker.
- Before verification, run the full workspace, Windows image checks, browser scenarios and clean Ubuntu Mono relink. Repeat when toolchain, fonts or case inventory change.

## Per-task verification map

These are proposed plan-level probes. The planner will expand the rows using the executable task IDs, waves, threat IDs and commands. All paths under `tools/wasm` are proposed. An unavailable backend, a timeout or a missing assertion must fail its required scenario.

| Plan | Requirement | Proposed probe | Observable result | Status |
|---|---|---|---|---|
| 10-01 | APP-06 | `pwsh -File tools/wasm/build.ps1` and `cargo xtask skia-gate` | Reject a wrong archive. Boot on one thread with unshared memory, draw through the production adapter, decode PNG and JPEG and load a bundled font. | Pending |
| 10-02 | APP-06 | `node tools/wasm/test.mjs surface` | Both renderers update pixels on animation frames at two scale factors. Verify fallback, context loss and restoration while preserving app state. | Pending |
| 10-03 | APP-06 | `node tools/wasm/test.mjs pump` and `cargo xtask core-purity` | Coalesce wakes, deliver nested posts once, replace deadlines, idle without polling and resume a hidden tab without replaying missed ticks. | Pending |
| 10-04 | APP-06 | `node tools/wasm/test.mjs input-fonts` and `cargo test -p uno-text --test shaping_corpus` | Check focus, pointer capture, touch cancellation, keyboard, clipboard denial and IME commit/cancel. Compare glyphs, clusters, advances, wraps, baselines and symbol coverage with Desktop. | Pending |
| 10-05 | TOOL-03 | `node tools/wasm/test.mjs catalog` | Navigate every page and compare both browser backends with same-revision Desktop images for the frozen Phase 8 inventory. Prove rejection of a deliberately altered copy. | Pending |
| 10-06 | APP-06 | `node tools/wasm/test.mjs measure` | Record compressed transfer size, instantiation time and first visible frame from clean launches alongside Phase 1 evidence. Reject blank frames and mixed builds. Mark unavailable baseline data explicitly. | Pending |
| 10-07 | APP-06 | `pwsh -File tools/wasm/check-dotnet.ps1` | Relink the actual Rust core static library into Mono, exercise both directions and wake the dispatcher. Prove removing the archive breaks the clean link. | Pending |

## Wave 0 requirements

- [ ] Verify Phase 8 closure and use its final case list. At planning time 08-47 is integrated and five Lists comparisons remain open.
- [ ] Check host structure and dependency approvals before edits. Preserve the browser coverage commitment in [ADR 0002](../../../docs/adr/0002-wasm-scope.md).
- [ ] Define the runner, negative controls, loopback-only automation, safe input bounds and evidence format. Keep hooks out of public builds and redact entered text.
- [ ] Export Desktop font metrics. Require exact discrete results and record measured repeatability before proposing numeric tolerances.
- [ ] Generate Desktop candidates with the headless, hello and catalog CI commands, then run `cargo xtask image-diff --all`. Transfer matching assets and metadata to the browser job and retain diagnostics on failure.

## Manual-only verifications

| Behavior | Requirement | Steps and evidence |
|---|---|---|
| Native composition and clipboard prompts | APP-06 | Use a real IME to position candidates, commit once, cancel and blur. Allow and deny clipboard access using dummy text. Record the browser, OS and outcome. |
| Physical GPU and tab recovery | APP-06 | When CI uses emulated GL, exercise a physical GPU. Change focus, hide and restore the tab during animation, then check the current selection, frame delivery and input. |

## Validation sign-off

- [ ] Map every planned task to an automated check or an explicit prerequisite.
- [ ] Verify sampling continuity, prerequisite coverage, bounded commands and observed feedback latency.
- [ ] Review the Windows, browser and Mono evidence, including failure controls and manual checks.
- [ ] Update the validation status and compliance fields after review.

**Approval pending**

---
phase: "03"
slug: "layout-composition-text-and-first-pixels"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-16"
---

# Phase 03 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Source: `03-RESEARCH.md` § Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in `cargo test` (workspace), plus `cargo xtask` gates |
| **Config file** | root `Cargo.toml` workspace; `image-diff-policy.toml`; `size-budget.toml` |
| **Quick run command** | `cargo test -p <touched crate> && cargo xtask stub-gate` |
| **Full suite command** | `cargo test --workspace --no-fail-fast && cargo xtask port-status --check && cargo xtask stub-gate && cargo xtask image-diff --all && cargo xtask size` |
| **Estimated runtime** | ~180 seconds (full), ~20 seconds (quick) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p <touched crate> && cargo xtask stub-gate`
- **After every plan wave:** Run `cargo test --workspace --no-fail-fast && cargo xtask port-status --check && cargo xtask image-diff --all`
- **Before `/gsd-verify-work`:** Full suite green, plus `cargo xtask size` re-measured with hello drawing (D-20)
- **Max feedback latency:** 180 seconds

---

## Per-Task Verification Map

Filled in by the planner/executor per task. Requirement-level map from research:

| Requirement | Behavior | Test Type | Automated Command | File Exists | Status |
|-------------|----------|-----------|-------------------|-------------|--------|
| LAYT-01 | Measure/Arrange, margin/alignment/min/max, rounding at 4 scales | unit (ported Uno + oracle JSON) | `cargo test -p uno-element layout::` | ❌ W0 | ⬜ pending |
| LAYT-01 | Cycle guard stops at 250 iterations | unit | `cargo test -p uno-element layout_cycle` | ❌ | ⬜ pending |
| LAYT-02 | Core panels | unit (ported Uno tests) | `cargo test -p uno-element panels::` | ❌ | ⬜ pending |
| LAYT-06/10 | Transforms, clip, opacity, CornerRadius clip, FlowDirection, scale/XamlRoot | unit + golden | `cargo test -p uno-element transforms::` + `cargo xtask image-diff --all` | ❌ | ⬜ pending |
| LAYT-07 | Shapes, stroke styles, path parser | unit + golden | `cargo test -p uno-element shapes::` | ❌ | ⬜ pending |
| LAYT-08 | Brushes + live repaint without rebuild | unit + golden + re-record count | `cargo test -p uno-composition brush_` | ❌ | ⬜ pending |
| LAYT-09 | Image/BitmapImage/Stretch/codecs/ms-appx/DPI qualifier | unit + golden | `cargo test -p uno-imaging` | ❌ | ⬜ pending |
| REND-01 | Visuals, damage | unit | `cargo test -p uno-composition` | ❌ | ⬜ pending |
| REND-02 | One Skia, no Skia types above trait, one shaper | static gate | `cargo xtask skia-gate` | ❌ W0 | ⬜ pending |
| REND-03 | TextBlock metrics vs Uno on SPIKE-05 corpus at 2 DPIs | oracle compare | `cargo test -p uno-text corpus_metrics` | ❌ W0 | ⬜ pending |
| APP-04 | Deterministic headless frames | integration | `cargo test -p uno-host-headless deterministic` + `cargo xtask image-diff --all` | ❌ | ⬜ pending |
| APP-03 | Win32 software path matches headless; snapshot `Send` | compile-time test + local capture | `cargo test -p uno-host-win32 snapshot_is_send` | ❌ | ⬜ pending |
| Core rules | No thread/clock/blocking in core | grep gate | `cargo xtask core-purity` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] Skia fetch step reusable by tests and CI (generalize `spikes/s01-skia-capi/run.ps1`; win-x64 and linux-x64; sets `UNO_SKIA_LIB`)
- [ ] Layout oracle: Uno-side tree builder per ported layout test at scales 1/1.25/1.5/1.75 → committed JSON
- [ ] TextBlock metrics oracle over `spikes/s05-text/corpus` at DPIs 1.0 and 1.5 → committed JSON
- [ ] `uno-capture` scene registry with `--scene` / `--scale`
- [ ] Rust test helper equivalent to Uno's `UITestHelper.Load`/`WaitForIdle`
- [ ] Upstream test inventories captured (`cargo xtask port-status --capture`) with dispositions
- [ ] `skia-gate` and `core-purity` checks in xtask + CI
- [ ] CI image-diff job switched to "build headless candidates, then `image-diff --all`"

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Win32 GL context presents the scene matching headless within tolerance | APP-03 | GitHub Windows runners likely cannot create a GL context Skia accepts | `cargo run -p uno-host-win32 --example scene -- --capture out.png` locally, then `cargo xtask image-diff` against the headless golden |
| Win32 frame pacing from the display | APP-03 | Needs a real display | Run the example, observe frame timestamps log (SPIKE-04 style) |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 180s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending

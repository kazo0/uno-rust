---
phase: "03"
slug: "layout-composition-text-and-first-pixels"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: true
wave_0_complete: true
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

Requirement-level map verified at phase completion (all 30 plans summarized; full suite green 2026-12-17):

| Requirement | Behavior | Plans | Test Type | Automated Command | File Exists | Status |
|-------------|----------|-------|-----------|-------------------|-------------|--------|
| LAYT-01 | Measure/Arrange, margin/alignment/min/max, rounding at 4 scales | 03-02, 03-04, 03-06 | unit + oracle JSON | `cargo test -p uno-element --test layout` + `cargo test -p uno-element --test layout_manager` | ✅ | ✅ green |
| LAYT-01 | Cycle guard stops at 250 iterations | 03-06 | unit | `cargo test -p uno-element --test layout_manager` | ✅ | ✅ green |
| LAYT-02 | Core panels (Border, StackPanel, Canvas, Grid, RelativePanel, VariableSizedWrapGrid, presenters) | 03-09, 03-12, 03-15, 03-17, 03-18, 03-25 | unit + oracle JSON + golden | `cargo test -p uno-element --test panels_border --test panels_stack --test panels_canvas --test panels_grid --test panels_relative --test panels_vswg --test panels_presenters` + `cargo test -p uno-host-headless --test goldens_panels` | ✅ | ✅ green |
| LAYT-06/10 | Transforms, clip, opacity, CornerRadius clip, FlowDirection, scale/XamlRoot | 03-04, 03-06, 03-19 | unit + golden | `cargo test -p uno-element --test transforms` + `cargo test -p uno-element --test xaml_root` + `cargo test -p uno-host-headless --test goldens_transforms` | ✅ | ✅ green |
| LAYT-07 | Shapes, stroke styles, path parser | 03-21 | unit + golden | `cargo test -p uno-element --test shapes` + `cargo test -p uno-host-headless --test goldens_shapes` | ✅ | ✅ green |
| LAYT-08 | Brushes + live repaint without rebuild | 03-20, 03-22 | unit + golden + re-record count | `cargo test -p uno-element --test brushes` + `cargo test -p uno-host-headless --test goldens_brushes` + `cargo test -p hello --test combined recolor_no_rebuild` | ✅ | ✅ green |
| LAYT-09 | Image/BitmapImage/Stretch/codecs/ms-appx/DPI qualifier + live GIF animation | 03-05, 03-10, 03-22, 03-28 | unit + golden | `cargo test -p uno-imaging --test bitmap_image --test ms_appx` + `cargo test -p uno-element --test image` + `cargo test -p uno-host-headless --test goldens_images` + `cargo test -p hello --test combined animated_gif_animates_outside_the_golden_scene` | ✅ | ✅ green |
| REND-01 | Visuals, damage | 03-07, 03-08, 03-12, 03-26 | unit | `cargo test -p uno-composition --test commit --test visuals --test damage` + `cargo test -p uno-capi --test composition` + `cargo test -p uno-element --test visual_sync` | ✅ | ✅ green |
| REND-02 | One Skia, no Skia types above trait, one shaper | 03-01, 03-03, 03-05 | static gate | `cargo xtask skia-gate` | ✅ | ✅ green |
| REND-03 | TextBlock metrics vs Uno on SPIKE-05 corpus at 2 DPIs | 03-02, 03-13, 03-14, 03-16, 03-24 | oracle compare + golden | `cargo test -p uno-text --test corpus_metrics --test layout_rules --test shaping_corpus --test segmentation_corpus --test fonts` + `cargo test -p uno-element --test text_block` + `cargo test -p uno-host-headless --test goldens_text` | ✅ | ✅ green |
| APP-04 | Deterministic headless frames | 03-12, 03-23 | integration + golden | `cargo test -p uno-host-headless --test deterministic` + `cargo xtask image-diff --all` | ✅ | ✅ green |
| APP-03 | Win32 software path matches headless; snapshot `Send`; GL sample clamp + non-MSAA config; frame pacing; GL-vs-CPU tolerance (`--policy image-diff-policy-gl.toml`, T=6 F=0.0007) | 03-11, 03-23, 03-27, 03-28, 03-29, 03-30 | unit + integration + local capture | `cargo test -p uno-host-win32` + `cargo test -p uno-gfx-skia --lib skia_gl_target` + `cargo test -p hello --test combined` + `cargo run -p hello -- --frames 3 --committed-fonts --capture …` + `cargo xtask image-diff` | ✅ | ✅ green (GPU/RDP UAT re-runs manual) |
| TOOL-06 | image-diff harness: per-comparison `--policy <file>`; frozen CPU (T=4 F=0.0001) and GL (T=6 F=0.0007) tolerance files; `--all` unchanged | 03-30 | unit + integration | `cargo test -p xtask image_diff` + `cargo xtask image-diff --all` + `cargo xtask image-diff target/golden-candidates/combined-basic-100.png tests/golden/combined-basic-100.png --policy image-diff-policy-gl.toml` | ✅ | ✅ green |
| Core rules | No thread/clock/blocking in core | 03-01 | grep gate | `cargo xtask core-purity` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] Skia fetch step reusable by tests and CI (`tools/fetch-skia.ps1`; win-x64 and linux-x64; sets `UNO_SKIA_LIB`)
- [x] Layout oracle: Uno-side tree builder per ported layout test at scales 1/1.25/1.5/1.75 → committed JSON (`tools/oracles/layout-oracle`, `tests/oracle/layout/`)
- [x] TextBlock metrics oracle over `spikes/s05-text/corpus` at DPIs 1.0 and 1.5 → committed JSON (`tests/oracle/layout/text-corpus@*.json`, `text-wrap-trim@*.json`)
- [x] `uno-capture` scene registry with `--scene` / `--scale`
- [x] Rust test helper equivalent to Uno's `UITestHelper.Load`/`WaitForIdle` (`crates/uno-element/tests/support/mod.rs`, `uno-host-headless` support)
- [x] Upstream test inventories captured (`tracking/upstream-tests/…`) with dispositions
- [x] `skia-gate` and `core-purity` checks in xtask + CI
- [x] CI image-diff job switched to "build headless candidates, then `image-diff --all`"

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Win32 GL context presents the scene matching headless within tolerance on real GPU hardware | APP-03 | Dev box is RDP/GDI Generic GL 1.1 (software fallback); a real GPU is needed | `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-<pct>.png` then `cargo xtask image-diff target/w32-gl-<pct>.png tests/golden/combined-basic-<pct>.png --policy image-diff-policy-gl.toml` at 100% and 150% (UAT test 4 re-run; measurements taken 2026-12-17, PASS re-run with the frozen GL policy pending) |
| Live hello window shows the animated GIF | APP-03, LAYT-09 | Needs a visible window and human eyes | `cargo run -p hello` (no flags); confirm the bottom-left 56x40 GIF animates, including while dragging/resizing (UAT test 2 — approved 2026-12-17) |
| Win32 frame pacing from a local console display | APP-03 | RDP caps DWM composition at ~32 Hz / 31.25 ms | From a local console session: `cargo run --release -p uno-host-win32 --example scene -- --frames 300`; intervals should track ~16.7 ms at 60 Hz (UAT test 3 re-run) |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 180s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** validated 2026-12-17 — all 12 requirements covered by automated tests; 3 behaviors remain manual-only (GPU capture, live GIF UAT test 2 approved, console pacing)

## Validation Audit 2026-12-17

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 49
status: complete
subsystem: testing
tags: [ci, tracker, popup, focus, accessibility, catalog, skia]
requires:
  - phase: 08-34
    provides: Selected-item focus on NavigationView repeater entry
  - phase: 08-44
    provides: ThemeResource and ResourceDictionary ports
  - phase: 08-48
    provides: Disabled CheckBox rendering tests
  - phase: 08-60
    provides: Reviewed catalog references and closed handoff rows
  - phase: 08-61
    provides: Win32 font and background verification
provides:
  - CI enforcement for all eight closed phases and the popup deactivation regression
  - Full gate results and exact reverse keyboard traversal
  - Reconciled accessibility and deferral records
affects: [phase-08-verification, phase-09]
tech-stack:
  added: []
  patterns: [weak window reference per root, captured workspace test log]
key-files:
  created:
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-49-SUMMARY.md
  modified:
    - .github/workflows/ci.yml
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/window.rs
    - crates/uno-element/tests/popup.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_Popup.cs.json
    - apps/catalog/tests/catalog_a11y.rs
    - tracking/deviations/08-21-a11y-scope.md
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md
key-decisions:
  - Raise deactivation on the owning Window before popup dismissal.
  - Check both entry directions in the main menu when Settings owns the footer selection.
requirements-completed: [CTRL-02, CTRL-03, A11Y-02]
coverage:
  - id: D1
    description: Popup handler ordering and closed-phase tracking
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: crates/uno-element/tests/popup.rs#when_window_deactivated_then_earlier_handler_sees_light_dismiss_popup_open
        status: pass
      - kind: integration
        ref: cargo xtask port-status --check --test-log target/test.log --closed-phase phase1 --closed-phase phase2 --closed-phase phase3 --closed-phase phase4 --closed-phase phase5 --closed-phase phase6 --closed-phase phase7 --closed-phase phase8
        status: pass
    human_judgment: false
  - id: D2
    description: Full catalog comparisons and sidecar limits
    requirement: CTRL-03
    verification:
      - kind: integration
        ref: cargo xtask image-diff --all
        status: pass
      - kind: integration
        ref: cargo test -p catalog --test golden_sidecars --test progress_ring_bounds
        status: pass
    human_judgment: false
  - id: D3
    description: Exact shell entry, focus and accessibility checks
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: cargo test -p catalog --test catalog_a11y --test catalog_focus
        status: pass
    human_judgment: false
duration: 29min
completed: 2026-12-20
actuals:
  tokens: 6566
  tasks: 3
  commits: 3
  plan_head_before: f1523f155c0ff7414de850d46aeba314ca317f76
  plan_head_after: 9a806eace7f115a0b532bca9411dd2f8ee758c0a
---

# Phase 08 plan 49 summary

**CI checks phases 1 through 8 against the workspace test log. All 84 comparisons and all 77 handoff rows passed verification.** The last stale tracker row now exercises the real window input path.

## Task commits

1. `85e26a03` — extended CI and ported Uno's earlier-handler popup test.
2. `762801d2` — recorded the first complete gate in [deferred-items](deferred-items.md#phase-8-gate-at-08-49).
3. `9a806eac` — checked exact shell entry, updated the [accessibility scope](../../../tracking/deviations/08-21-a11y-scope.md) and [mapped the earlier findings](deferred-items.md#resolved-by-gap-closure-08-2208-60).

## Implementation and evidence

- The initial scan at `f1523f15` found only `Given_Popup.When_Window_Deactivated_Then_Earlier_Handler_Sees_LightDismiss_Popup_Open` on `awaiting:phase6:window`. The port follows Uno `2644c82a6f`, `Given_Popup.cs:521` and `ChangeWindowActivationWithLightDismissPopup`. Before the fix the isolated test failed with `None` instead of `Some(true)`. No handler ran.
- The necessary production change uses a weak reference from the root's input state to its window. The host deactivation path releases the input borrow, checks that the window still owns the root and raises `Window.Activated(Deactivated)` before light dismiss. The test observes the open popup in the handler and the closed popup after dispatch. All 59 popup tests passed. The tracker reports 18/18 ported popup tests passing. A fresh inventory scan found zero `awaiting:phase1` through `phase8` or `awaiting:01-NN` through `08-NN` tokens.
- The first whole-cycle identity assertion failed on Settings at reverse stop 7. The trace showed six matching page elements, the same selected Settings footer at 6, Buttons versus TabView at 7 and the same pane toggle at 8. WinUI `14364e6c`, `NavigationView.cpp:2854-2955`, redirects to the selected container only when entering its own root repeater. The main menu has no selection while Settings owns the footer. The final check requires the first main item going forward and the last going backward at that same slot, plus exact footer identity, equal cycle lengths and reverse identity everywhere else. The other four pages compare every stop directly. All 8 accessibility and 2 focus tests passed.
- The only existing accessibility predicates cover Home and Mail in the closed compact NavigationView pane. 08-52 had already cleared the 200% Search placeholder. The original approval and hash inventory, historical measurements, KnownGaps, dependencies, policy, exclusions and guard are unchanged.

## Gate results

The complete [plan gate](08-49-PLAN.md) ran on Windows at `85e26a03` and again at `9a806eac` after the final source change. Both used the worktree's private `target`, SkiaSharp 4.159.0, four jobs, incremental compilation off, dev and test debug info off and test optimization level 1.

| Check | Evidence |
| --- | --- |
| Build and lint | `cargo build --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exited 0. |
| Workspace | Each `cargo test --workspace --no-fail-fast` exited 0 with 4,594 passed, 0 failed and one ignored doctest (`crates/uno-element/src/control_template.rs:13`). Combined stdout and stderr went to `target/test.log`. Both the exit code and absence of `test result: FAILED` were checked. |
| Tracker | The base check, each of phase1 through phase8 separately and all eight together passed with the fresh full log for that revision. The orchestrator requested log reuse to avoid eight redundant workspace runs. The initial no-log loop was stopped and its output was not used as evidence. |
| Handoffs and exclusions | 77/77 stamped rows in eight files, covering 61 distinct images. Every cited commit is reachable. Five sidecar tests and one ring-bounds test passed. The guard blob `03b17e9fc9d51b382e170bf8874c96b9bac63254` matches the [08-59 record](../../../tracking/deviations/08-57-catalog-oracle-alignment.md). Only seven RangeProgress sheets omit two 32×32 ring regions each, within one scaled pixel of Rust layout. |
| Fresh renders | `cargo test -p uno-host-headless --tests -- golden` passed 9, `cargo test -p hello --test combined -- golden` passed 2 and `cargo test -p catalog --test goldens_catalog` passed 11. The fresh files include 65 catalog, 16 headless and two hello candidates used by the gate, plus an extra underline test image. |
| Comparisons | `cargo xtask image-diff --all` passed 84/84 including S01. All per-image counts matched across runs. Of 65 catalog cases, 36 had zero pixels above threshold and the remaining 29 had at most 59. The policy blob `663dfb1856b64574c904801eece7142a701f7989` matches `238bbb3` (T=4, F=0.0001). The reference tree remains `5d62c0a5e8c1ba42621e38f60902aef4bbf31b3f`. |
| Other checks | `stub-gate`, `core-purity`, `cargo run -p api-gen -- check`, `capi-header-check`, `template-contract --check` and `corpus-unknowns --check` passed. The header generator reported skipped internal symbols. All 89 corpus names matched the baseline. |
| Additional verification | `cargo test -p uno-theme-fluent --features compiled` passed 178 on the final source. |

## All 29 remaining Phase 8 close notes

Compared to `e4c62ba`, exactly 10 of 39 notes changed, all to `ported`. [08-44](08-44-SUMMARY.md) covers seven Given_ThemeResource rows and [08-48](08-48-SUMMARY.md) covers three Given_CheckBox rows. All 29 other dispositions matched the earlier inventory. [08-43](08-43-SUMMARY.md) had already ported Given_ToolTip.When_Switch_Theme_Fluent.

The [verifier's accepted deferrals](08-VERIFICATION.md#accepted-deferrals-owner-decision-2026-12-19-not-gaps) account for five rows covering default styles for later controls, ProtectedCursor and multi-contact manipulation. The [out-of-scope findings](08-VERIFICATION.md#judged-out-of-phase-8-scope-verifier-decision-owner-may-overrule) account for 12 viewport, five accelerator presentation, three visual-state binding and four collection or cache rows. This count covers the exact note `not ported at the Phase 8 close`.

| Suite | Count | Upstream test names |
| --- | ---: | --- |
| `EffectiveViewportScrollViewerTests` | 2 | `ValidateBasicScrollViewerScenario`<br>`ValidateOneScrollViewerScenarioAsync` |
| `Given_ContentControl` | 2 | `When_ContentTemplateSelector_And_Default_Style`<br>`When_ContentTemplateSelector_And_Default_Style_And_Uwp` |
| `Given_FrameworkElement_EffectiveViewport` | 10 | `EVP_When_ClippedInSV`<br>`EVP_When_Constrained`<br>`EVP_When_ConstrainedInNonScrollableSV`<br>`EVP_When_ConstrainedInSV`<br>`EVP_When_ItemsInSV`<br>`EVP_When_NestedSV`<br>`EVP_When_Transform`<br>`EVP_When_TransformInSV`<br>`EVP_When_TransformWithScalingInSV`<br>`EVP_When_UnconstrainedClipped` |
| `Given_InputManager` | 2 | `When_ProtectedCursor_Scrolled`<br>`When_ProtectedCursor_Scrolled_PointerCaptured` |
| `Given_ItemsControl` | 2 | `Check_Creation_Count_ItemsSource_After_Load`<br>`Check_Creation_Count_ItemsSource_Before_Load` |
| `Given_ItemsRepeater` | 2 | `When_Item_Removed_Then_Recycled_Element_Raises_DataContextChanged`<br>`When_CachedPage_NavigatedBack_Then_RealizedItemsFillViewport` |
| `Given_ToolTip` | 1 | `When_KeyboardAccelerator_ToolTip_Changes_Then_Wrapper_Reused_And_Public_ToolTip_Untouched` |
| `Given_UIElement.Manipulations` | 1 | `When_PinchOnScaleGrid_InsideScrollViewer_Then_ManipulationDoesNotCompletePrematurely` |
| `Given_VisualStateManager` | 3 | `When_Custom_StateTriggers_Initial_State`<br>`When_GoToState_Current_State_Without_Transitions_Setter_Binding_Is_Reevaluated`<br>`When_GoToState_Current_State_Without_Transitions_Storyboard_Completes_With_New_Values` |
| `KeyboardAcceleratorTests` | 4 | `ValidateKeyboardAcceleratorPlacementModeInheritedByChildren`<br>`ValidateKeyboardAcceleratorPlacementModeInheritedProperty`<br>`ValidateKeyboardAcceleratorToolTips`<br>`ValidateToolTipForAcceleratorDefinedInCode` |

## Limits

The evidence covers Windows and the Skia catalog. S01 uses its checked-in spike image. The two existing ProgressRing exclusions per RangeProgress sheet remain for v2 AnimatedVisualPlayer. All other catalog images have no exclusions. The compact labels follow WinUI clipping. Windows headless comparisons do not verify native WinUI, GPU rendering, WebAssembly or OS accessibility bridges. The popup test establishes the earlier subscriber's view and subsequent dismissal. It does not exercise arbitrary later subscriber ordering.

## Self-Check: PASSED

All three task commits are ancestors of the verified revision. The changed files match the plan plus the two required deactivation-path files. `git diff --check` passed. Shared state, roadmap and requirements remain with the orchestrator.

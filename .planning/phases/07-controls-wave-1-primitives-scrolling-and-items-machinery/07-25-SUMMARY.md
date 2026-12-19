---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 25
subsystem: uno-element scrolling / direct manipulation
tags: [scrolling, scroll-viewer, anchoring, scroll-chaining, offset-intents, direct-manipulation, layt-05]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-06/07-40 managed ScrollViewer and presenter, 07-13 direct-manipulation handoff, 07-18 BringIntoView
provides:
  - IScrollAnchorProvider on ScrollViewer (register/unregister candidates, CurrentAnchor, AnchorRequested, anchor ratios)
  - Element and far-edge anchoring offset correction around ScrollViewer arrange
  - ScrollViewer offset intents (ChangeView arms, wheel/touch/chaining clear, RecomputeOffsetsFromIntent)
  - ChainScrollFromDescendant / CompleteChainedScrollFromDescendant
  - Optional on_inertia_interrupted DM callback; a press on a flinging ScrollViewer is swallowed
affects: [07-30, 07-19]

tech-stack:
  added: []
  patterns:
    - "Anchoring wraps the base arrange: select anchor pre-arrange, sync dimensions, measure the anchor again, correct through ChangeViewInternal (never arms an intent)"
    - "Presenter measure invalidates the anchoring ScrollViewer's arrange (OnScrollContentPresenterMeasured)"

key-files:
  created:
    - crates/uno-element/src/scrolling/scroll_viewer_anchoring.rs
    - crates/uno-element/src/scrolling/scroll_viewer_scroll_chaining.rs
    - crates/uno-element/tests/scroll_viewer_anchoring.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ScrollViewerTests/Given_ScrollViewer_Anchoring.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ScrollViewerTests/Given_ScrollViewer_AnchoringAllocations.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ScrollViewerTests/Given_ScrollViewer_ScrollChaining.cs.json
  modified:
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/src/direct_manipulation.rs
    - crates/uno-element/tests/direct_manipulation.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json

key-decisions:
  - "Anchor candidates are held weakly and pruned (T-07-31); Uno holds them strongly"
  - "Offset intents ported with anchoring (the existing code deferred them to 07-25): PerformPositionAdjustment must not arm one"
  - "BringIntoView scrolls through the public ChangeView path (Uno ScrollContentPresenter.mux.cs:131), so it arms an intent"
  - "ChainScrollFromDescendant walks ScrollViewer ancestors directly, as Uno does; pointer chaining stays on the DM handoff and shares absorb_unchained_remainder"
  - "Tap-during-fling: new optional DirectManipulationHandlerFns.on_inertia_interrupted (CanAddPointerAt/OnInertiaInterrupted folded) swallows the press"

requirements-completed: [LAYT-05]

estimate:
  tokens: 130000
actuals:
  tokens: 52000
  tasks: 3
  commits: 3
plan_head_before: 0ffb5a6398d56588e63e96e14e4b09c525a6735c
plan_head_after: e917d2a

coverage:
  - id: D1
    description: "Inserting content above a registered anchor keeps it at the same viewport position"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_anchoring.rs#tracer_insert_above_anchor_keeps_it_in_place"
        status: pass
    human_judgment: false
  - id: D2
    description: "Touch chaining over the DM handoff; inertia goes outward only when the inner cannot take it"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_anchoring.rs#when_touch_scroll_down_then_chain"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_anchoring.rs#when_touch_scroll_down_with_inertia_on_non_scrollable_then_parent_receive_inertia"
        status: pass
    human_judgment: false
  - id: D3
    description: "Every 07-25 row ported; port-status --closed-phase 07-25 exits 0"
    requirement: LAYT-05
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-25 (exit 0)"
        status: pass
    human_judgment: false

duration: ~1.5h
completed: 2026-12-19
---

# Phase 07 Plan 25: ScrollViewer Anchoring and Scroll Chaining Summary

**ScrollViewer is now an IScrollAnchorProvider. It keeps the anchor element still when the layout changes and follows the far edge when the anchor ratio is 1. Offset intents are ported. Scroll chaining works for touch through the DM handoff and for external deltas through ChainScrollFromDescendant. A press on a flinging ScrollViewer stops it and is not delivered to the content. 40 tests in `tests/scroll_viewer_anchoring.rs`; `port-status --check --closed-phase 07-25` exits 0.**

## Task Commits

1. **Task 1 (tracer): ScrollViewer anchoring** - `79e6262` (feat). Tracer gate: `<verify>` re-run after the commit and passed before expanding.
2. **Task 2: scroll chaining** - `d6d1cbd` (feat)
3. **Task 3: ported anchoring, allocation and chaining tests** - `e917d2a` (test)

## Accomplishments

- `scroll_viewer_anchoring.rs`: port of `ScrollViewer.Anchoring.cs`. It covers IsAnchoring, candidate selection, AnchorRequested (raised only when a handler exists, with no ScrollViewer state borrowed across the raise), GetDescendantBounds, PerformPositionAdjustment, AnchoringArrangeOverride (pre/post distance, far edge, pending viewport shift) and OnScrollContentPresenterMeasured. Public `IScrollAnchorProvider` dispatch and `AnchorRequestedEventArgs` payload.
- `scroll_viewer.rs`: arrange goes through anchoring, and AfterArrange is skipped when anchoring already synced the dimensions. Offset intents are ported: validated at request time, armed by ChangeView, scroll bars and BringIntoView, recomputed before TrimOverscroll and skipped during an animated scroll. Added `change_view_internal` and the public `register_anchor_candidate`, `unregister_anchor_candidate`, `current_anchor`, `ANCHOR_REQUESTED`, `chain_scroll_from_descendant`, `complete_chained_scroll_from_descendant` and `clear_offset_intents`.
- `scroll_viewer_scroll_chaining.rs`: port of `ScrollViewer.ScrollChaining.cs`, plus the shared opt-out rule that DM `on_delta` now uses.
- `direct_manipulation.rs`: new optional `on_inertia_interrupted` callback. When it reports a stopped coast, the down, move, up and cancel events of that contact are not routed.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Offset intents ported**
- **Found during:** Task 1
- **Issue:** Anchoring's PerformPositionAdjustment and ChainScrollFromDescendant both depend on intents (shift an armed intent, clear intents). The existing source comments deferred intents to 07-25.
- **Fix:** Ported `_horizontal/_verticalOffsetIntent`, `ClearOffsetIntents` (wheel, touch press, chaining), `RecomputeOffsetsFromIntent` and `ChangeViewInternal`. Uno's `ChangeViewForLayoutAdjustment` was not ported because nothing calls it yet.
- **Commit:** 79e6262

**2. [Rule 1 - Bug] BringIntoView bypassed ChangeView**
- **Found during:** Task 1 (`start_bring_into_view_honours_alignment_ratio_and_offset` regressed once intents existed)
- **Fix:** BringIntoView now goes through the public ChangeView path, as `ScrollContentPresenter.mux.cs:131` does.
- **Commit:** 79e6262

**3. [Rule 2] Press swallowing during fling (DM seam extension)**
- **Found during:** Task 2. The `When_Tap_During_Fling_Then_It_Stops_And_Is_Not_Delivered` row was waiting on 07-25.
- **Fix:** Added the optional `on_inertia_interrupted` callback to `DirectManipulationHandlerFns`, implemented it in the presenter, and updated deviation `07-13-managed-direct-manipulation-follows-uno.md`. A mutation check confirmed the test fails without the callback.
- **Commit:** d6d1cbd

**4. Prohibition "MUST NOT chain through a path other than the DM handoff" (flagged unverified in the plan)**
- Uno's `ChainScrollFromDescendant` exists for deltas that never reach the pointer pipeline, so they have no contact and no direct manipulation to hand off through. It walks the ScrollViewer ancestry directly, and the port follows upstream. Pointer chaining stays on the DM handoff. Both paths share `absorb_unchained_remainder`.

**5. Test adaptations**
- `When_Anchoring_Shift_During_Touch_Then_Touch_Offset_Holds`: upstream calls internal `Presenter.Set(isTouch)`. The port uses a real touch contact instead: the press clears the intents, content is inserted while the finger is down, then the finger drags. A mutation that arms an intent in the correction makes this test fail.
- `When_TouchScrollDownWithInertiaOnNonScrollable_Then_ParentReceiveInertia`: the move that crosses the start threshold is absorbed (#20473), so the pre-release assertion checks the 50 px of travel after the threshold. Upstream ignores this row; it is deterministic on pump time.
- Allocation row: asserts zero growth in `uno_base::live_objects()` over 20 warm scroll steps in place of a bytes-per-step limit. The test comment states the mapping.

**Total deviations:** 3 auto-fixed, 1 documented prohibition divergence, test adaptations noted.

## Known Stubs

None. Not wired yet: `UIElement.CanBeScrollAnchor` auto-registration with the nearest provider (Uno `UIElement.mux.cs`), and ViewportManager's use of `CurrentAnchor` (07-30).

## Threat Flags

T-07-31 is mitigated. Candidates are held as `Weak` and pruned (`dropped_candidate_is_not_kept_alive`). The correction runs once per arrange inside the layout guard, and no state is borrowed across AnchorRequested. T-07-SC: no packages were installed.

## Verification

- `cargo test -p uno-element --test scroll_viewer_anchoring`: 40 passed (`--list` shows 40).
- `cargo test -p uno-element --no-fail-fast` after Task 1: every binary passed. After Task 2: `scroll_viewer` 57, `direct_manipulation` 7, `scroll_viewer_viewport` 40.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean. `cargo xtask stub-gate` and `core-purity`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-25`: exit 0 (this run includes the workspace tests).

## Self-Check: PASSED

- Created files exist. Commits 79e6262, d6d1cbd and e917d2a are ancestors of HEAD (`git rev-list --count 0ffb5a6..HEAD` = 3).

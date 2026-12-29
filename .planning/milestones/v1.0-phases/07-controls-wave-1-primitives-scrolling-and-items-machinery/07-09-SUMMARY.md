---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 09
subsystem: controls/popups
status: complete
tags: [popup, tooltip, automation, window-pattern, template-contract, a11y-01, ctrl-01, ctrl-04]
requires:
  - 07-01 automation peer tree (window_root_children, peer cache)
  - 07-15 uia_pattern_provider (WindowProviderFns, InvokeProviderFns)
  - 07-02 data-driven template-contract suite
  - Phase 5 popup layer, ToolTip/ToolTipService
provides:
  - PopupAutomationPeer with the UIA Window pattern (SC5)
  - PopupRootAutomationPeer (the "Light Dismiss" button)
  - ToolTipAutomationPeer
  - ToolTip control pass (TemplateSettings, OnApplyTemplate, Opened/Closed states, owner DataContext forwarding)
  - crates/uno-theme-fluent/tests/contract/ToolTip.json
affects:
  - window_root_children (now WinUI's GetAPPopupChildren order)
tech-stack:
  added: []
  patterns:
    - internal peers borrow the FrameworkElementAutomationPeer TypeIndex, child module of the owning control, never registered
    - storyboard Completed hooks keyed by an id registry (no unsafe ctx)
key-files:
  created:
    - crates/uno-element/src/popup/popup_automation_peer.rs
    - crates/uno-element/src/popup_root/popup_root_automation_peer.rs
    - crates/uno-element/src/tool_tip/tool_tip_automation_peer.rs
    - crates/uno-theme-fluent/tests/contract/ToolTip.json
    - tracking/deviations/07-09-tooltip-layout-root-shadow.md
  modified:
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/popup_root.rs
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-element/src/tool_tip.rs
    - crates/uno-element/src/tool_tip_service.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/tests/popup.rs
    - crates/uno-element/tests/tool_tip.rs
    - crates/uno-element/tests/automation.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json
decisions:
  - "window_root_children follows WinUI's CUIElement::GetAPPopupChildren: content peers, then the peers of open popups with no live logical parent, then PopupRootAutomationPeer when the topmost popup is light dismiss; PopupRootAutomationPeer has no children (WinUI GetChildrenCore is empty), and a popup's peer child is its Child"
  - "PopupAutomationPeer IsModal/IsTopmost read IsOpen (WinUI), not IsLightDismissEnabled; the Window pattern is exposed only for a light-dismiss popup (GetShouldUIAPeerExposeWindowPattern)"
  - "ToolTipTemplateSettings is created in PrepareState and left at 0: WinUI stopped filling FromHorizontalOffset/FromVerticalOffset (ToolTip_Partial.cpp:1297-1307)"
  - "ToolTip closing waits for the template's Closed storyboard (ChangeVisualState/ForceFinishClosing); Closed is raised when the popup closes"
  - "An owner's DataContext changes are written to its registered tooltip (FrameworkElement::NotifyOfDataContextChange), over a local value or binding, as WinUI"
metrics:
  duration: 36m
  completed: 2026-12-19
estimate:
  tokens: 130000
  tasks: 3
actuals:
  tokens: 20400
  tasks: 3
  commits: 3
plan_head_before: 4e73e54d016deef15c358bd2a88cd0db75f82959
plan_head_after: e6fa1cd275a737905922b065f597a8091c3c75d3
---

# Phase 7 Plan 09: Popup and ToolTip control pass Summary

**Popup, PopupRoot and ToolTip automation peers (Window pattern on light-dismiss popups, "Light Dismiss" Invoke on the popup root) plus the ToolTip control pass: PrepareState TemplateSettings, OnApplyTemplate's Closed-storyboard close, Opened/Closed transitions, owner DataContext forwarding, and a Fluent template contract.**

## What was built

- **PopupAutomationPeer** (`popup/popup_automation_peer.rs`): class "Popup", name fallback "Popup", control type Window. `GetPattern(Window)` returns the peer for a light-dismiss popup. Window members follow PopupAutomationPeer_Partial.cpp: IsModal/IsTopmost/InteractionState read IsOpen and fail with ElementNotEnabled on a disabled peer, Maximizable/Minimizable are false, VisualState is Normal, and Close is `LightDismiss(FocusState.Pointer)`. Close on a dropped or already-closed popup returns ElementNotAvailable (T-07-13).
- **PopupRootAutomationPeer** (`popup_root/popup_root_automation_peer.rs`): created only while the topmost open popup is in the light-dismiss chain. Name "Close", automation id "Light Dismiss", control type Button, control and content element, no children. Invoke closes the topmost popup (`CloseTopmostPopup(Programmatic, All)`). FlowsFrom/FlowsTo return the light-dismissing popup's peer.
- **window_root_children** now matches `CUIElement::GetAPPopupChildren` (see deviation 1). A popup's `visual_children` for automation is its `Child` (`Popup::GetChildrenCount`).
- **ToolTip**: `PrepareState` TemplateSettings. `on_apply_template` hooks the `Closed` state storyboard's Completed to `ForceFinishClosing`, then goes to `Opened`. The first placement plays Closed then Opened. Closing goes to `Closed` with transitions, and the popup closes either immediately (no Closed state, or already in it) or when the storyboard completes. Reopening finishes a pending close first. `ToolTipAutomationPeer` has class "ToolTip" and control type ToolTip. The tooltip.rs header no longer lists 07-09 deferrals.
- **DataContext**: ToolTipService watches the owner's DataContext and writes changes to the registered tooltip (the WinUI FrameworkElement hook).
- **contract/ToolTip.json**: the LayoutRoot ContentPresenter part and the MaxWidth/FontSize style setters, all cited. `framework_keys` lists `ToolTipBackgroundBrush`, an AcrylicBrush the corpus does not resolve yet. No states are listed (deferred item below).
- **Rows**: the 13 `awaiting:07-09` Given_ToolTip rows and the 1 Given_Flyout row were handled as follows. 7 ported: `when_data_context_set_on_tool_tip_owner`, `when_closed_then_data_context_kept`, `when_placement_target_then_data_context_from_owner`, `when_moved_to_another_owner_while_open_then_former_owner_not_followed`, `when_local_data_context_cleared_after_close_then_not_kept`, `when_content_realizes_on_load_then_measured_on_first_open`, `when_image_source_loads_while_open`. 2 moved to 08-01 (KeyboardAcceleratorToolTip on a Button owner; Flyout via Button automation Invoke). 1 moved to phase 8 (AcrylicBrush TintColor). 4 set to n/a with reasons taken from the test bodies (UWP styles; Uno-only implicit wrapper reuse; Uno-only binding that WinUI overwrites; Uno Skia-only owner-subtree theme). The Popup, LightDismiss and HVAlign inventories were already captured and had no 07-09 rows.

## Tasks

| Task | Name | Commit |
| ---- | ---- | ------ |
| 1 | Tracer: Popup/PopupRoot peers with the Window pattern | e52309e |
| 2 | ToolTip control pass, peer and contract | 73bcc16 |
| 3 | Port the Popup/ToolTip/Flyout rows owned by 07-09 | e6fa1cd |

## Verification

- `cargo test -p uno-element --no-fail-fast`: all green after Task 2 (Task 3 added tests only). Re-ran `--test popup --test tool_tip --test flyout --test automation` after Task 3: 58/53/54/70 passed.
- `cargo test -p uno-theme-fluent --test template_contract`: 3 passed. `cargo xtask template-contract --check`: contracts valid.
- `cargo clippy -p uno-element -p uno-theme-fluent --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: pass.
- `cargo xtask port-status --check --closed-phase 07-09`: exit 0.
- The tracer gate (automated `<verify>` re-run) passed before expansion.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Fidelity] The window-root popup walk follows WinUI, not the plan's description**
- **Found during:** Task 1
- **Issue:** The plan said PopupRootAutomationPeer's children are the open popups' peers and that IsModal comes from IsLightDismissEnabled. In WinUI, `PopupRootAutomationPeer::GetChildrenCore` is empty. The open popups' peers are window-root siblings that come before the light-dismiss peer (`GetAPPopupChildren`, uielement.cpp:5169-5245), and IsModal/IsTopmost read IsOpen.
- **Fix:** Ported WinUI's behaviour. The existing 07-01 automation tracer test now expects the parented popup under the content walk, and the popup's Child under the popup peer.
- **Files:** framework_element_automation_peer.rs, tests/automation.rs
- **Commit:** e52309e

**2. [Rule 1 - Fidelity] TemplateSettings offsets are not filled**
- **Found during:** Task 2
- **Issue:** The plan asked for FromHorizontalOffset/FromVerticalOffset to be filled in OnApplyTemplate. WinUI no longer sets them (ToolTip_Partial.cpp:1297-1307) and only creates the object in PrepareState.
- **Fix:** The object is created at construction through `set_value_internal` and its offsets stay 0.
- **Commit:** 73bcc16

**3. [Rule 2 - Threat mitigation] Close on a closed popup returns ElementNotAvailable**
- T-07-13 requires it. WinUI's Close would be a no-op in that case.

**4. [Rule 3 - Blocking] `find_state` made `pub(crate)`** in visual_state_manager.rs, so ToolTip can find its `Closed` state and that state's storyboard.

### Scope deviations recorded

- `tracking/deviations/07-09-tooltip-layout-root-shadow.md`: LayoutRoot's `ApplyElevationEffect` (ThemeShadow plus the Translation facade) is not applied because neither is ported yet.

## Deferred Issues

- Logged in deferred-items.md: the XAML loader rejects a `*ThemeAnimation` as a Storyboard child (`Children: InvalidArgument`). As a result the Fluent ToolTip `OpenStates` storyboards load empty, and the contract cannot list Opened/Closed (the state-change assertion has no target).

## Known Stubs

None.

## Self-Check: PASSED

- FOUND: crates/uno-element/src/popup/popup_automation_peer.rs, crates/uno-element/src/popup_root/popup_root_automation_peer.rs, crates/uno-element/src/tool_tip/tool_tip_automation_peer.rs, crates/uno-theme-fluent/tests/contract/ToolTip.json, tracking/deviations/07-09-tooltip-layout-root-shadow.md
- FOUND commits: e52309e, 73bcc16, e6fa1cd

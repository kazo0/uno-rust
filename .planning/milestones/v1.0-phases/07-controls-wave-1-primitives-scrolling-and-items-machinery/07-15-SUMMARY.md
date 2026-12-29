---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 15
subsystem: automation
tags: [automation-peer, uia, patterns, automation-events, a11y, uno-element]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-01 AutomationPeer/FrameworkElementAutomationPeer base, AutomationPeerOverrides
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-12 port-status --closed-phase and the Phase 7 test queue
provides:
  - Ten I*Provider fn tables (InvokeProviderFns .. TextProviderFns) + PatternProviders on AutomationPeerOverrides::patterns
  - Per-pattern dispatch modules (uia_pattern_provider::{invoke,toggle,selection,value,range_value,expand_collapse,scroll,grid,window,text})
  - AutomationPeer::get_pattern with the interface check
  - automation_event_sink (register/unregister, ListenerExists) and AutomationPeer::{listener_exists, raise_automation_event, raise_property_changed_event, raise_structure_changed_event, invalidate_peer}
  - ButtonBaseAutomationPeer (class_vtable, get_name_core)
affects: [07-16, 07-18, 07-03, 07-04, 07-06, 07-08, 07-09, 08-02, 08-07]

tech-stack:
  added: []
  patterns:
    - "Pattern providers: a static PatternProviders on the provider class's AutomationPeerOverrides::patterns; dispatch finds the table on the class chain"
    - "Dispatch guards: alive (owner present) for getters, alive + IsEnabled for actions, finite/in-enum argument checks"
    - "Event sink: static AutomationEventSinkFns + usize ctx, never-reused SinkId, delivery from a snapshot"

key-files:
  created:
    - crates/uno-element/src/automation/uia_pattern_provider.rs
    - crates/uno-element/src/automation/automation_event_sink.rs
    - crates/uno-element/src/automation/button_base_automation_peer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer_InvalidatePeer.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_StructureChangedEvent.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Automation/Given_AutomationPeerProviderTargets.cs.json
  modified:
    - crates/uno-element/src/automation/automation_peer.rs
    - crates/uno-element/src/automation/mod.rs
    - crates/uno-element/src/button.rs
    - crates/uno-element/tests/automation.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer_AutomaticProperties.cs.json

key-decisions:
  - "Provider tables live on a new `patterns` field of AutomationPeerOverrides (not a ClassVTable slot): one overrides table per class already exists and is inherited along the chain"
  - "Dispatch is grouped per pattern in submodules so member names stay WinUI's (value::set_value vs range_value::set_value)"
  - "GetPattern drops a GetPatternCore result whose class lacks the pattern's table (UIA's interface query); patterns outside the ten pass through"
  - "Actions on a disabled peer fail with ElementNotEnabled in the dispatch layer, so every control peer gets the check (WinUI peers each check it themselves)"
  - "Raising is gated per sink by its listener_exists; InvalidatePeer reaches every sink synchronously (WinUI posts it async with no listener check)"
  - "ButtonBaseAutomationPeer ports only GetNameCore, as WinUI does; Button's slot stays unset until 08-02"

coverage:
  - id: D1
    description: "Ten pattern tables and dispatch; GetPattern returns implemented providers only; guards on owner, IsEnabled, arguments"
    requirement: "A11Y-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/automation.rs#tracer_get_pattern_finds_invoke_and_dispatch_calls_it"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/automation.rs#pattern_dispatch_checks_owner_enabled_and_arguments"
        status: pass
    human_judgment: false
  - id: D2
    description: "Event sink, ListenerExists gating, delivery of the three raises and InvalidatePeer, re-entrant raise"
    requirement: "A11Y-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/automation.rs#raised_events_reach_a_listening_sink"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/automation.rs#a_sink_may_raise_from_inside_a_delivery"
        status: pass
    human_judgment: false
  - id: D3
    description: "ButtonBaseAutomationPeer; 48 upstream rows ported, the rest owned by a later plan with a reason"
    requirement: "A11Y-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/automation.rs#button_base_peer_names_itself_from_string_content"
        status: pass
      - kind: integration
        ref: "cargo xtask port-status --check --closed-phase 07-15 (automation_peer.rs 48/62 ported, 48/48 passing)"
        status: pass
    human_judgment: false

duration: 75 min
completed: 2026-12-19

actuals:
  tokens: 19500
  tasks: 3
  commits: 4
plan_head_before: 5539108288ea416a731e710dccb312a7002a69cc
plan_head_after: bdce6d49bb9f96145019bf4087842b6065220a27
---

# Phase 7 Plan 15: UIA pattern dispatch, automation events and ButtonBaseAutomationPeer Summary

**All ten UIA pattern interfaces as fn tables with guarded per-pattern dispatch, a fn-pointer event sink that gates and delivers RaiseAutomationEvent / RaisePropertyChangedEvent / RaiseStructureChangedEvent / InvalidatePeer, ButtonBaseAutomationPeer, and 48 ported upstream automation rows.**

## Accomplishments
- `uia_pattern_provider.rs` (Port of `UIAPatternProvider.cpp`): `InvokeProviderFns`, `ToggleProviderFns`, `SelectionProviderFns`, `ValueProviderFns`, `RangeValueProviderFns`, `ExpandCollapseProviderFns`, `ScrollProviderFns`, `GridProviderFns`, `WindowProviderFns`, `TextProviderFns`, carried by `PatternProviders` on `AutomationPeerOverrides::patterns`. 45 wrappers in one submodule per pattern: they fail with `ElementNotAvailable` once the owner is gone, `ElementNotEnabled` for an action on a disabled peer, `InvalidArgument` for non-finite numbers or out-of-enum values, and `NotSupported` when the provider lacks the pattern. port-status reports 45/45 members.
- `AutomationPeer::get_pattern`: the `GetPatternCore` result, minus objects that do not implement one of the ten patterns. No Tier 1 provider is invented: Grid, Toggle, Selection, Value and ExpandCollapse return null unless a class implements them.
- `automation_event_sink.rs`: `register_automation_event_sink(&'static AutomationEventSinkFns, ctx) -> SinkId` and `unregister_automation_event_sink`. Per-sink `listener_exists`, plus `on_event`, `on_property_changed`, `on_structure_changed` and `on_invalidate_peer`. No sink means no listener. Delivery runs from a snapshot with no borrow held.
- `AutomationPeer::{listener_exists, raise_automation_event, raise_property_changed_event, raise_structure_changed_event, invalidate_peer}`. `ChildRemoved` with no child fails with `InvalidArgument` before any listener is checked (WinUI `IFCPTR`). An unknown change type is `Failed` (`E_UNEXPECTED`).
- New `AutomationError` variants: `ElementNotEnabled` and `InvalidArgument`.
- `ButtonBaseAutomationPeer` (Port of `ButtonBaseAutomationPeer_Partial.cpp`): `GetNameCore` returns the FE name, else the string content. It is registered in `automation::vtables()` (sorted 75, 79, 90). The `button.rs` header explains why `ButtonBase`/`Button` leave `on_create_automation_peer` unset.
- 70 tests in `tests/automation.rs`: 53 new, of which 48 are ported upstream rows.

## Task Commits
1. **Task 1: pattern provider dispatch**: `4acba9f` (feat)
2. **Task 2: event sink and raising hooks**: `6813c96` (feat)
3. **Follow-up: `fn` in wrapper entries so port-status counts members**: `a903bb8` (refactor)
4. **Task 3: ButtonBaseAutomationPeer and ported tests**: `bdce6d4` (feat)

## Verification
- `cargo test -p uno-element --test automation`: 70 passed.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate` and `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-15`: the full workspace test run inside it passed. automation_peer.rs is 48/62 ported, 48/48 passing; uia_pattern_provider.rs is 45/45 members. **It exits 1 on two violations outside this plan**: `Given_ItemsControl.Check_Creation_Count_ItemsSource_{After,Before}_Load` are still `awaiting:07-07`, but 07-07-SUMMARY.md already exists. No 07-15 row is undecided or still awaiting 07-15. See Deferred Issues.

## Upstream test dispositions
- `Given_AutomationPeer` (57 rows): 45 ported. These are the 43 `When_AutomationPeer_Default_*` rows on a bare `AutomationPeer`, plus `When_FrameworkElementAutomationPeer_GetClickablePoint` and `When_Popup_Content_InWindow_IsOffscreen`, both on test-defined peer elements.
  - 5 rows go to `awaiting:07-18`. They need clip-aware global bounds (`GetGlobalBoundsWithOptions` with `ignoreClipping=false`): the clipping inside a ScrollViewer, self-clip, scrolled-out and outside-window rows.
  - 5 rows go to `awaiting:08-02`: the ButtonAutomationPeer/PathIcon rows and ToggleSwitch.
  - 2 rows go to `awaiting:v2`: CalendarViewDayItem and ColorSpectrum, both Tier 3 (CTRL-05).
- `Given_AutomationPeer_InvalidatePeer` (1) and `Given_StructureChangedEvent` (2): ported. The upstream `Button` is replaced by a test-defined element, because these rows test the base peer's raise and Button's peer belongs to Phase 8.
- `Given_AutomationPeerProviderTargets` (2): `awaiting:08-07` (ListView, ListViewAutomationPeer, ResolveProviderPeer).
- `Given_AutomationPeer_AutomaticProperties.When_Peer_Created_While_Owner_Disabled_Then_Reenabling_Raises_IsEnabled` moves from `awaiting:07-15` to `awaiting:08-02`. The sink and raise now exist; the row still needs `CreatePeerForElement(Button)` and Control's IsEnabled-changed raise.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - source over plan text] ButtonBaseAutomationPeer ports only GetNameCore**
- **Found during:** Task 3
- **Issue:** The plan lists GetNameCore, GetAcceleratorKeyCore and the control type. WinUI's `ButtonBaseAutomationPeer_Partial.cpp` at 14364e6c overrides only `GetNameCore`, and Uno's only adds a Flyout `GetChildrenCore`.
- **Fix:** Ported `GetNameCore` only. The control type stays at the FE base (Custom). Uno's Flyout child waits for `Button.Flyout` (Phase 8), as the file header says.
- **Commit:** `bdce6d4`

**2. [Rule 3 - Blocking] `port-status --capture` cannot run repo-wide**
- **Found during:** Task 3
- **Issue:** As in 07-01, `--capture` stops on stale citations in files that do not belong to this plan.
- **Fix:** I wrote the inventories with a replica of `run_capture`: the same `extract_csharp_tests` rules, blob id from `git rev-parse`, sorted keys and tests, and a trailing newline. Re-serialising the existing AutomaticProperties inventory changed only its disposition line, so the format is byte-identical.

**3. [Rule 2 - plan threat T-07-21] Argument validation in dispatch**
- The plan asks for finite numeric arguments. The wrappers also reject `ScrollAmount` outside 0..=4, `WindowVisualState` outside 0..=2, negative grid indices and negative `WaitForInputIdle` milliseconds.

### Behaviour differences recorded in code
- `InvalidatePeer` reaches the sinks synchronously; WinUI posts it as an async core event (automation_event_sink.rs doc).
- `RaiseAutomationEvent` ignores `EventsSource`, because no Phase 7 peer sets it (automation_peer.rs doc).

## Deferred Issues
- `tracking/upstream-tests/.../Controls/Given_ItemsControl.cs.json`: two rows still read `awaiting:07-07`, but 07-07 is complete, so every `port-status --check` run fails on them. The fix belongs to 07-07's owner or the orchestrator. I did not touch it.

## Known Stubs
None. Patterns with no Tier 1 implementer have tables and dispatch only; that is the intended D-04 shape, not a stub.

## Threat Flags
None beyond the plan's register: the dispatch layer is the T-07-21 surface, and it is mitigated as planned.

## Next Phase Readiness
- Control peers implement a pattern with a static `*ProviderFns` in a `PatternProviders` on their overrides table, plus a `get_pattern_core` that returns the peer for that pattern.
- 07-16 derives RepeatButtonAutomationPeer from `ButtonBaseAutomationPeer::class_vtable()`.
- 07-18 owns the five clip-aware IsOffscreen/clickable-point rows.
- Phase 8's host bridge registers one `AutomationEventSinkFns`.

## Self-Check: PASSED
- Created files exist: uia_pattern_provider.rs, automation_event_sink.rs, button_base_automation_peer.rs, and the four inventories.
- Commits 4acba9f, 6813c96, a903bb8 and bdce6d4 are ancestors of HEAD.

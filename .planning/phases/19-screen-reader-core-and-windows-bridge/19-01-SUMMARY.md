---
phase: 19-screen-reader-core-and-windows-bridge
plan: "01"
subsystem: accessibility
tags: [automation, cache, notifications, infobar, expander]
requires:
  - phase: 15
    provides: HostDriver peer cleanup
  - phase: 28
    provides: Handler nesting guards
provides:
  - Bounded peer lookup and living peer count
  - Synchronous notification payloads and shared sink IDs
  - Listener checks before creating event peers or formatting InfoBar messages
affects: [19-03, 19-05, 19-10, 19-12]
actuals:
  tokens: 9421
  tasks: 3
  commits: 7
plan_head_before: 86e497acf06441ad6a8ac6d1fe6addfafeb1752e
plan_head_after: 34d81defa8ce943c2ef3120691af675c4029f4dd
tech-stack:
  added: []
  patterns: [weak owner keys, snapshot delivery, guarded framework callbacks]
key-files:
  created: []
  modified:
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-element/src/automation/automation_event_sink.rs
    - crates/uno-element/src/automation/automation_peer.rs
    - crates/uno-element/src/layout_controls/info_bar.rs
    - crates/uno-element/src/layout_controls/expander.rs
    - crates/uno-element/src/layout_controls/info_bar_automation_peer.rs
    - crates/uno-element/tests/automation.rs
    - crates/uno-element/tests/layout_controls.rs
key-decisions:
  - Keep the weak owner beside the peer and release removed entries outside the cache borrow.
  - Check the previous insertion on small trees as well as sweeping at the planned growth threshold.
  - Keep the sink table intact and guard notification receivers as framework callbacks.
requirements: [A11Y-04, A11Y-05]
requirements-completed: []
coverage:
  - id: D1
    description: Bounded lookup, identity, owner lifetime, reentrant release and cleanup
    requirement: A11Y-04
    verification:
      - kind: unit
        ref: cargo test --locked -p uno-element --lib framework_element_automation_peer
        status: pass
      - kind: integration
        ref: cargo test --locked -p uno-theme-fluent --test control_release
        status: pass
    human_judgment: false
  - id: D2
    description: Notification arguments, ordering, registration changes and runaway recovery
    requirement: A11Y-05
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-element --test automation --test layout_controls
        status: pass
    human_judgment: false
  - id: D3
    description: No event peers or notification formatting without a matching listener
    requirement: A11Y-04
    verification:
      - kind: unit
        ref: cargo test --locked -p uno-element --lib infobar_skips_message_formatting
        status: pass
      - kind: integration
        ref: cargo test --locked -p uno-element --test layout_controls
        status: pass
    human_judgment: false
tested_commit: 34d81defa8ce943c2ef3120691af675c4029f4dd
completed_tasks: 3
duration: 33min
completed: 2027-01-02
status: human_needed
---

# Plan 19-01 — Peer lookup and notifications

The peer cache now finds 3,000 existing peers in 3,000 entry checks. InfoBar sends its display text, kind, processing and activity ID to registered receivers. With no matching listener, InfoBar skips message formatting and both controls skip creating peers for events. A11Y-04 and A11Y-05 remain open for the tree and bridge.

## Task commits and failing tests

| Task | Tests | Implementation | Observed before the fix |
|---|---|---|---|
| Peer lookup and lifetime | `78b0cb28` | `a7bd8fcd`, `34d81def` | The old list searched 4,501,500 entries for 3,000 lookups, excluding cleanup. Releasing a collapsed peer that requested another peer failed with `RefCell already mutably borrowed`. |
| Notification payload and delivery | `2924ff88` | `d26ff083` | With registration in place and the original sender, the legacy event count reached two, but the receiver reported `left: []`. The nested receiver also got no calls and the runaway test saw zero stops instead of one. |
| Listener checks | `3c2f5373` | `88f1a1a7` | InfoBar made 1 peer instead of 0 and formatted 1 message instead of 0 even with a cached peer. Expander made 2 peers instead of 1 during template application. Both controls already had those peers before the first toggle. |

The map examined 30 entries for 30 lookups and 3,000 for 3,000. The test counts entry checks, including any sweep during lookup. Dropping 2,900 owners and collecting left 100 live peers with their original identities. Tests also cover collapse and recreation, nested creation, peer requests during release, repeated replacement and host teardown.

The two Error payloads were `(4, 0, "Error icon Error Something went wrong.", "InfoBarOpenedActivityId")` and `(4, 0, "InfoBar dismissed", "InfoBarClosedActivityId")`. Warning uses processing 0 too. Success and Informational use 4. A receiver can add and remove receivers during delivery. A nested raise sees the new list while the current raise finishes its snapshot. Empty text is preserved.

## Decisions and deviations

- WinUI `14364e6c` supplies the cache behavior in UIElement_Partial.cpp lines 1477–1525, the listener check in AutomationPeer.cpp lines 1548–1561, and the arguments in InfoBarAutomationPeer.cpp lines 24–56. The tests exercise those paths in the existing headless fixtures alongside the Uno `2644c82a6f` ports.
- The cache holds a weak owner and a strong peer. A weak reference reserves the owner's allocation. The lookup verifies the live owner. The cache releases dead peers after restoring the live map, and a nested collection returns immediately. Full sweeps run on explicit cleanup and on insertion at twice the last live count with a minimum of 64.
- **Additional bounded cleanup.** The unchanged Fluent release test detected `InfoBar: 781 -> 782` and `Expander: 1150 -> 1152` with the growth threshold alone. After the listener checks, `Expander: 1147 -> 1148` remained because the header peer supplies the name even without listeners. Below the sweep threshold each insertion now checks just the preceding entry and releases it if dead. All six release tests pass. The planned 19-10 record covers skipping WinUI's event-only peer creation.
- The receiver shares the sink ID sequence and removal API. Delivery snapshots the receivers before the legacy sink callbacks. All existing Phase 28 guards remain. The new host callback uses `handler_nesting::enter` with `Listener::Framework`. A bounded `runaway_` test observes one stop and a successful subsequent notification. Its diagnostic names RaiseNotificationEvent and includes no app text.

## Verification

The focused checks passed. **The workspace suite failed** on the disconnected Windows desktop. The screen checks remain open.

| Check | Result |
|---|---|
| Focused tests | 204 passed across 4 cache unit tests, 1 formatting unit test, 77 automation, 10 automation_popups, 16 automation_sets, 4 automation_tier2, 50 host_driver, 33 layout_controls, 3 listener_doors and 6 control_release tests |
| Locked workspace build | Passed |
| Locked workspace Clippy across all targets with warnings denied | Passed without warnings |
| `cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` | Exit 101. Standard harnesses reported 6,950 passed, 0 failed, 1 ignored doctest at control_template.rs line 13 and 1 filtered pointer injection test. The custom surface_loss_win32 harness separately reported 4 passes and 11 failures. No other target failed. |
| Port status against that workspace log for closed phases 1 through 9 | Passed |
| Stub gate, core purity, Skia gate and protected paths | Passed |
| Wasm Adapter with a 1,800-second timeout | Passed draw, glyphs, PNG, JPEG and invalid input. The final Node line was `ADAPTER_OK 5`. Module size was 12,438,935 bytes. |
| Plan gate against local main at `d7ab2bc8` with `Plan: 19-01` and `Plan: 19-02` | Zero findings at `34d81def` |

Each failed desktop scenario reported that 0 of 100 window points were readable. The failures were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. The four passes were `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. The connected desktop rerun recorded in OWNER-RETURN remains outstanding. No device, physical reader or real pointer input check was performed.

## Size and local evidence

On Windows x64, `cargo xtask size` measured **7,052,800 bytes** at `86e497ac` before editing and **7,054,848 bytes** at `34d81def`. Growth was **2,048 bytes** against the 5,000-byte plan allowance. The unchanged 7,119,974-byte maximum leaves 65,126 bytes free.

The ignored target directory contains `base-19-01.txt` and logs prefixed with `target/19-01-`. The failing assertions are in `red1.log`, `red1-drop.log`, `red2.log` and `red3.log`. The release regression and its resolution are in `release.log`, `release-guards.log` and `release-final.log`. Focused evidence is in `unit-cache.log`, `focused.log`, `message.log` and `runaway.log`. Workspace evidence is in `build.log`, `clippy.log`, `test.log`, `tally.log`, `port.log`, `stub.log`, `purity.log`, `skia.log`, `wasm.log`, `adapter.log`, `baseline.log`, `size-after.log`, `gate.log`, `scope.log`, `metrics.log` and `status.log`.

## Self-check

All seven implementation and test commits are present. Only the eight planned source and test files changed before this summary. References, goldens, sidecars, thresholds, policies, budgets and Cargo.lock are unchanged. No publishing or CI operations ran. The workspace failure remains open.

---
phase: 19-screen-reader-core-and-windows-bridge
plan: "10"
subsystem: accessibility
tags: [automation, listeners, tabview, combobox]
requires:
  - phase: 19-01
    provides: Living peer count and listener checks for InfoBar and Expander
provides:
  - Event-specific listener checks for TabViewItem and ComboBox
  - A source inventory of direct peer creation and ScrollViewer helper calls
  - The D-02 behaviour record covering 19-01 and 19-10
affects: [19-12]
actuals:
  tokens: 5167
  tasks: 2
  commits: 3
plan_head_before: 2b7860b6c55d2e25ed5350fcad22ea77d67e83f7
plan_head_after: 169bfa054bdb40c5fee0228c511d961b05a5c10c
tech-stack:
  added: []
  patterns: [event-specific listener checks, source inventory]
key-files:
  created:
    - crates/uno-element/tests/automation_on_demand.rs
    - tracking/deviations/19-10-peers-only-for-a-reader.md
  modified:
    - crates/uno-element/src/tabs/tab_view_item.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
key-decisions:
  - Check at the existing point of delivery, after the ComboBox open or close handler returns.
  - Audit both calls to the ScrollViewer helper and the helper itself.
requirements: [A11Y-04]
requirements-completed: []
coverage:
  - id: D1
    description: No unsolicited event peers and ordered delivery to matching listeners
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-element --test automation_on_demand --test tab_view --test dropdowns
        status: pass
    human_judgment: false
  - id: D2
    description: Source inventory detects missing checks, unknown calls and stale entries
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-element --test automation_on_demand inventory
        status: pass
    human_judgment: false
tested_commit: 169bfa054bdb40c5fee0228c511d961b05a5c10c
completed_tasks: 2
duration: 31min
completed: 2027-01-02
status: human_needed
---

# Plan 19-10 — Create event peers only for matching listeners

Tab selection and ComboBox open and close now leave the live peer count unchanged without a matching listener. **The workspace suite failed on the disconnected Windows desktop.** The screen checks and A11Y-04 remain open.

## Task commits and evidence

| Task | Commit | Evidence |
|---|---|---|
| 1. Reproduce the unwanted peers | `ee0a3477` | Before the fix the tab case went from 0 to 3 peers, the ComboBox from 0 to 1. The unrelated Invoke listener also saw the tab count rise from 0 to 3. Both ordering tests passed. |
| 1. Guard the two calls | `4368fc81` | All five new behavior tests, 27 TabView and 81 dropdown tests passed. The controls still select the requested items and the ComboBox popup opens and closes. |
| 2. Audit the source and record the difference | `169bfa05` | The inventory rejected an omitted row, a removed guard and a removed call. Each failure named `tabs/tab_view_item.rs::on_is_selected_changed`. The guard and call were restored and the source diff checked. A separate failing fixture caught an unrelated type's method with the same name. |

The listener registered immediately before the first selection heard event 8 once for each change, in order. Tab 0 cleared, tab 1 selected, tab 1 cleared, tab 2 selected. A property listener registered inside `DropDownOpened` received both `ExpandCollapseState` changes from the same ComboBox, collapsed to expanded and back. The listener check runs after the open or close callback. Phase 28 callback guards and the common peer lookup are unchanged.

## Source audit and deviation

The search found 16 production sites outside `*_automation_peer.rs`. No extra production path was missing from the plan table. The search also matched the 19-01 cached-peer unit test in InfoBar, documentation in icon_element.rs and class_vtable.rs, and the ScrollViewer helper declaration. Those are excluded from the call count.

| Reason | Calls |
|---|---|
| Asks first (10) | Button, RepeatButton, RangeBase, AutoSuggestBox, ComboBox, TabViewItem, Expander state, InfoBar visibility and both ScrollViewer callers (`update_dimension_properties`, `apply_offsets`) |
| Needs the peer (3) | ScrollViewer's guarded callers need the result of `automation_peer_for`. Expander reads its header's name. Keyboard actions invoke peer patterns. |
| Called by a peer (3) | Access key scope, text range from a child and enclosing element of a text range |

The inventory checks direct calls and the order of tokens in the enclosing function. It cannot prove control flow or follow macro expansion. Peer files are excluded. Their event paths that create peers currently check listeners first. Plan 19-12 covers them at runtime.

The deviation record covers WinUI `14364e6c` InfoBar.cpp line 164 and Expander.cpp line 176 from 19-01 and TabViewItem.cpp line 143 here. D-02 delays the app's `OnCreateAutomationPeer` for event-only use. ComboBox follows WinUI's `RaiseAutomationPeerExpandCollapse` at ComboBox_Partial.cpp lines 6056–6065. The tests apply the no-client check from Uno `2644c82a6f` Given_AccessibilityOnDemand.skia.cs to these controls.

## Verification

| Check | Result |
|---|---|
| Focused tests | 151 passed across 7 automation_on_demand, 27 tab_view, 81 dropdowns, 33 layout_controls and 3 listener_doors tests |
| Locked workspace build and strict locked Clippy for all targets | Passed without warnings |
| `cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` | Exit 101. Standard harnesses reported 6,957 passed, 0 failed, 1 ignored doctest in `control_template.rs` line 13 and 1 filtered pointer injection test. The custom `surface_loss_win32` harness reported 4 passes and 11 failures. No other target failed. |
| Port status using that test log and closed phases 1 through 9 | Passed |
| Stub, core purity, Skia, deviation fields and protected paths | Passed |
| Wasm Adapter, timeout 1,800 seconds | Passed draw, glyphs, PNG, JPEG and invalid input. Node ended with `ADAPTER_OK 5`. The module measured 12,438,297 bytes. |
| Plan gate against local main at `d7ab2bc8` with plans 19-01, 19-02 and 19-10 | Zero findings at `169bfa05` |

Every failed desktop scenario reported 0 of 100 window points readable. The failing names match 19-01 exactly. They were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. The passes were `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. The connected desktop rerun in OWNER-RETURN remains outstanding.

The first Adapter log filter included the script's subsequent `ADAPTER_SMOKE_OK` summary and returned 1. The script itself exited 0. Checking the Node records separately confirmed the final line.

## Size and local evidence

Windows x64 `cargo xtask size` measured **7,054,848 bytes before and after** the two guards. Growth was 0 bytes against the 1,000-byte allowance, leaving 65,126 bytes below the unchanged 7,119,974-byte cap. The PE section sizes were identical.

The base is in `target/base-19-10.txt`. Evidence uses `target/19-10-*.log`. The failing cases are in `red1` and `red2-guard`, `red2-stale`, `red2-unlisted`, `red2-type`. The focused runs are in `green1`, `green2` and `focused`. The searches are in `sites`, `peer-audit` and `upstream`. Workspace and gate logs include `build`, `clippy`, `test`, `tally`, `port`, `stub`, `purity`, `skia`, `wasm`, `node`, `size-before`, `size-after`, `gate-early`, `gate-final`, `scope`, `metrics` and `status`.

## Self-check

Both tasks and all three test and implementation commits are present. Only the four planned files changed before this summary. The lockfile, references, goldens, policies, sidecars, thresholds and budgets are unchanged. No publishing, CI, manual reader or physical input checks ran.

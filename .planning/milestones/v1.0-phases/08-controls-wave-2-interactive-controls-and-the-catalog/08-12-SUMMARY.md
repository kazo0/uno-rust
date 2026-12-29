---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 12
subsystem: uno-element dialogs
tags: [contentdialog, popup, smoke-layer, modal, deferral, keyboard-accelerator, automation, template-contract, upstream-tests, CTRL-02, CTRL-04]
status: complete

requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: in-window Popup layer, popup-subtree Tab cycling, keyboard accelerator processing
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: automation peer base, PopupAutomationPeer, template-contract suite
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-02 Button/ButtonAutomationPeer, 08-03 TextBox, 08-11 flyouts test file
provides:
  - ContentDialog (crates/uno-element/src/dialogs/content_dialog.rs) with the dialogs family registry
  - Popup IsContentDialog flag; PopupAutomationPeer exposes the Window pattern for dialog popups
  - contract/ContentDialog.json, Given_ContentDialog inventory, ported KeyboardAccelerator ContentDialog rows
affects: [08-19, 08-21]

actuals:
  tokens: 34000
  tasks: 2
  commits: 2
plan_head_before: ab32b759e85cdf73b2a8a447db4414979080efea
plan_head_after: 3f583a23077f6606e5975dc2fb9526c251211b3a

tech-stack:
  added: []
  patterns:
    - "Deferrals (ContentDialogClosingDeferral/ButtonClickDeferral) share an Rc<DeferralState> with the event args: Cancel lives in a Cell, the continuation is taken before it runs, and Disconnect makes stale deferrals complete into nothing"
    - "Handlers on template parts and popups carry a per-dialog registry key as ctx (thread-local key -> Weak dialog); no stored closures"
    - "ShowAsync returns ContentDialogShowAsyncOperation (status, results, fn-pointer Completed callback, Cancel)"

key-files:
  created:
    - crates/uno-element/src/dialogs/mod.rs
    - crates/uno-element/src/dialogs/content_dialog.rs
    - crates/uno-theme-fluent/tests/contract/ContentDialog.json
    - tracking/deviations/08-12-content-dialog.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentDialog.cs.json
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/popup/popup_automation_peer.rs
    - crates/uno-element/tests/flyouts.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json

key-decisions:
  - "No content_dialog_automation_peer.rs: WinUI has no ContentDialogAutomationPeer at the pin and the API model has no such type; the dialog is exposed through its IsContentDialog popup's PopupAutomationPeer (Window, IsModal, IsDialog) and its ButtonAutomationPeers (deviation 08-12-content-dialog)"
  - "Close transitions are not played, so OnPopupChildUnloaded keys on the popup's synchronous Closed, and in-place dialogs finish right after GoToState"
  - "All three WinUI placements are ported: EntireControlInPopup (parentless), TransplantedRootInPopup (live dialog: LayoutRoot moves into a popup that replaces Container.Child), InPlace"
  - "Given_ContentDialog inventory written by hand in the captured schema because port-status --capture stops on the pre-existing uno-binding citation (same as 08-10/08-11)"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "ContentDialog properties, events (Opened/Closing/Closed/three button clicks) with cancel and deferrals, ContentDialogResult mapping, ShowAsync/Hide over an in-window IsContentDialog popup plus smoke-layer popup"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#content_dialog_shows_in_window_with_smoke_layer_and_dialog_popup"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#when_button_click"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#when_close_deferred"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#content_dialog_in_live_tree_transplants_its_layout_root_and_shows_in_place"
        status: pass
    human_judgment: false
  - id: D2
    description: "Keyboard (Enter default button, Escape close action), modal accelerator capture, initial focus, Tab trap and focus restoration, no light dismiss"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#content_dialog_escape_clicks_close_and_enter_clicks_the_default_button"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#content_dialog_traps_tab_and_restores_focus_on_close"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#validate_content_dialog_prevents_background_accelerator_invoke"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#validate_text_box_in_content_dialog_receives_input"
        status: pass
    human_judgment: false
  - id: D3
    description: "Automation (popup Window pattern + IsDialog, button Invoke), Fluent contract, ported Given_ContentDialog rows"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#content_dialog_popup_peer_is_a_modal_dialog_window_and_buttons_invoke"
        status: pass
      - kind: other
        ref: "cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 08-12"
        status: pass
    human_judgment: false

metrics:
  duration: ~3h
  completed: 2026-12-19
---

# Phase 8 Plan 12: ContentDialog Summary

In-window modal ContentDialog ported from ContentDialog_Partial.cpp: three placements, smoke-layer popup, cancelable and deferrable button/closing events, Enter/Escape handling, modal accelerator capture, initial focus and focus restoration, with a Fluent contract and 11 ported upstream rows.

## What was built

- **Task 1 (c709817):** `dialogs/content_dialog.rs` and the `dialogs` family registry (chained in `activation.rs`, `pub mod dialogs` in `lib.rs`). `Popup` gets the `IsContentDialog` flag and `PopupAutomationPeer` exposes the Window pattern for it. Fluent `contract/ContentDialog.json` (11 parts, ButtonsVisibility/DialogShowing/DialogSizing states). 16 tests in `tests/flyouts.rs`.
- **Task 2 (3f583a2):** a no-light-dismiss / in-dialog accelerator test, the `Given_ContentDialog.cs.json` inventory (9 ported, 9 n/a with reasons taken from the test bodies), and the two `awaiting:08-12` KeyboardAcceleratorTests rows flipped to `ported`.

## Verification

- `cargo test -p uno-element --test flyouts`: 40 passed.
- `cargo test -p uno-theme-fluent --test template_contract`: 9 passed.
- `cargo xtask template-contract --check`: contracts valid.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: clean.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean.
- `cargo xtask port-status --check --closed-phase 08-12` (runs `cargo test --workspace` with `UNO_SKIA_LIB` set): 0 violations, no failing test result in the workspace run.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Fidelity] No `content_dialog_automation_peer.rs`**
- **Found during:** Task 1
- **Issue:** The plan lists a ContentDialogAutomationPeer; WinUI has no such file at the pin and the API model has no such type. Writing one would invent an API.
- **Fix:** Exposed the dialog through its popup's `PopupAutomationPeer` (Window control type, `IsModal`, `AutomationProperties.IsDialog`) and the buttons' `ButtonAutomationPeer`s, which is what WinUI does. Recorded in `tracking/deviations/08-12-content-dialog.md`.
- **Files modified:** crates/uno-element/src/popup.rs, crates/uno-element/src/popup/popup_automation_peer.rs
- **Commit:** c709817

**2. [Rule 3 - Blocking] `port-status --capture` stops on a pre-existing citation**
- **Issue:** `crates/uno-binding/src/property_path_listener.rs` cites a WinUI path missing at the pin, so capture aborts (same as 08-10/08-11).
- **Fix:** Wrote `Given_ContentDialog.cs.json` by hand in the captured schema (blob `c8c43fe`, rows sorted by name).
- **Commit:** 3f583a2

**3. [Rule 1 - Test fidelity] Contract omits `SmokeLayerBackground` and `DefaultButtonStates`**
- `OnApplyTemplate` removes `SmokeLayerBackground` from `LayoutRoot`, so it is no longer a template child of the live control. The `DefaultButtonStates` setters swap a button `Style`, which the suite's value signature cannot detect. Both are explained in the contract `notes`, and the unit tests assert the smoke layer and the default-button state switch.

Other behaviour differences (no close transitions: synchronous popup `Closed` instead of `Unloaded`, in-place completion right after `GoToState`, no RTL offset for a parentless popup, no `XamlUICommand` bindings, no back-button/sound/shadow/input-pane host seams) are in the module header and the deviation file.

## Known Stubs

None.

## Threat Flags

None. T-08-15 is mitigated: `Closing` cancel is read before teardown, focus is restored to the element focused before the dialog showed, and continuations are taken out of their `RefCell` before app code runs. T-08-SC: no package installed.

## Self-Check: PASSED

- FOUND: crates/uno-element/src/dialogs/content_dialog.rs, crates/uno-element/src/dialogs/mod.rs, crates/uno-theme-fluent/tests/contract/ContentDialog.json, tracking/upstream-tests/.../Given_ContentDialog.cs.json, tracking/deviations/08-12-content-dialog.md
- FOUND commits: c709817, 3f583a2

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 02
subsystem: controls
tags: [buttons, toggle-button, check-box, radio-button, toggle-switch, hyperlink-button, automation-peers, template-contract]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: buttons family registry and the Phase 8 API types (08-01)
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: ButtonBase/RepeatButton/Thumb (07-16), automation base and pattern dispatch (07-01/07-15), template-contract suite (07-02)
provides:
  - ToggleButton, CheckBox, RadioButton, ToggleSwitch, HyperlinkButton controls and the completed Button (keyboard, Command, Flyout)
  - ButtonAutomationPeer, HyperlinkButtonAutomationPeer, ToggleButtonAutomationPeer, CheckBoxAutomationPeer, RadioButtonAutomationPeer, ToggleSwitchAutomationPeer
  - ToggleSwitchTemplateSettings
  - ICommand seam (ICommandFns on the command object's class) and ISelectionItemProvider pattern dispatch
  - flags-enum XAML string conversion (ManipulationModes "System,TranslateX" and the other WinUI flags enums)
  - Fluent contracts for ToggleButton, HyperlinkButton, RadioButton, ToggleSwitch
affects: [08-03, 08-07, 08-11, 08-13, 08-15, 08-17, 08-19, 08-21]

actuals:
  tokens: 79603
  tasks: 3
  commits: 3
plan_head_before: 9612b0a9978748f1b854ffae36ea07f251b027b2
plan_head_after: 666446eea630d7b70946097ac831fbb17d021436

tech-stack:
  added: []
  patterns:
    - "ButtonBase per-instance state lives in ControlData::extra as ButtonBaseData with a `sub` slot for subclass state (RepeatButton timer, HyperlinkButton NavigateUri)"
    - "Toggle-family virtuals (OnToggle, OnChecked) are slots on ButtonBaseOverrides, since a class carries one overrides table"
    - "An object is an ICommand when its class overrides chain carries an ICommandFns table; interface-typed properties accept any object"
    - "Focus/header visual-state requests are skipped when the template does not declare the state (no strict VisualStateMissing for every Fluent button)"

key-files:
  created:
    - crates/uno-element/src/buttons/toggle_button.rs
    - crates/uno-element/src/buttons/toggle_button_automation_peer.rs
    - crates/uno-element/src/buttons/button_automation_peer.rs
    - crates/uno-element/src/buttons/hyperlink_button.rs
    - crates/uno-element/src/buttons/hyperlink_button_automation_peer.rs
    - crates/uno-element/src/buttons/check_box.rs
    - crates/uno-element/src/buttons/check_box_automation_peer.rs
    - crates/uno-element/src/buttons/radio_button.rs
    - crates/uno-element/src/buttons/radio_button_automation_peer.rs
    - crates/uno-element/src/buttons/toggle_switch.rs
    - crates/uno-element/src/buttons/toggle_switch_automation_peer.rs
    - crates/uno-element/src/buttons/toggle_switch_template_settings.rs
    - crates/uno-element/tests/buttons.rs
    - crates/uno-theme-fluent/tests/contract/ToggleButton.json
    - crates/uno-theme-fluent/tests/contract/HyperlinkButton.json
    - crates/uno-theme-fluent/tests/contract/RadioButton.json
    - crates/uno-theme-fluent/tests/contract/ToggleSwitch.json
    - tracking/deviations/08-02-button-is-enabled-coercion.md
    - tracking/deviations/08-02-checkbox-fluent-style-animated-icon.md
  modified:
    - crates/uno-element/src/button.rs
    - crates/uno-element/src/buttons/mod.rs
    - crates/uno-element/src/scrolling/repeat_button.rs
    - crates/uno-element/src/automation/uia_pattern_provider.rs
    - crates/uno-element/src/automation/automation_event_sink.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/control.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-binding/src/default_value_converter.rs
    - crates/uno-theme-fluent/tests/template_contract.rs
    - crates/uno-element/tests/tool_tip.rs
    - tracking/deviations/06-09-minimal-button.md
    - tracking/upstream-tests/** (8 new inventories, 15 re-dispositioned)

key-decisions:
  - "ICommand is a function table (ICommandFns) on the command object's class overrides slot; interface-typed DPs accept any object and the consumer queries the interface, as WinUI's do_query_interface does"
  - "CanExecute suppression folds into ButtonBase's effective enabled state; Control.IsEnabled keeps the app value because CUIElement::CoerceIsEnabled is not ported (deviation 08-02-button-is-enabled-coercion)"
  - "ToggleButton.IsChecked accepts null (IReference<bool>) in the property system's nullable list"
  - "Focus-group and HeaderStates GoToState requests are skipped when the template lacks the state, matching the 06-09 strict-mode decision"
  - "CheckBox.json is not checked in: the Fluent CheckBox style is dropped because its CheckGlyph is an AnimatedIcon (deferred v2); owner decision needed"

patterns-established:
  - "Button-family subclass: create_with_handlers + init_button_data, ButtonBaseOverrides table, button_base_drain_class_data"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "ToggleButton toggles by pointer, keyboard and peer, drives the twelve Fluent CommonStates and reports Toggle"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/buttons.rs#toggle_button_space_and_enter_toggle_through_the_keyboard"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#toggle_button_click_drives_the_fluent_checked_states"
        status: pass
  - id: D2
    description: "Button ClickMode/keyboard/Command/Flyout and ButtonAutomationPeer Invoke; HyperlinkButton NavigateUri, underline and peer"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/buttons.rs#button_command_that_cannot_execute_disables_the_button_until_can_execute_changed"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/buttons.rs#when_hyperlink_underline_visible_is_true_implicit_content_should_be_underlined"
        status: pass
  - id: D3
    description: "CheckBox, RadioButton groups/arrow keys/SelectionItem peer, ToggleSwitch tap/drag/keys/TemplateSettings and Toggle peer"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/buttons.rs#radio_button_arrow_keys_move_focus_within_the_group"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#toggle_switch_tap_and_drag_drive_the_fluent_states"
        status: pass
  - id: D4
    description: "Fluent template contracts for ToggleButton, HyperlinkButton, RadioButton, ToggleSwitch"
    requirement: CTRL-04
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#template_contracts_hold"
        status: pass
  - id: D5
    description: "No awaiting:08-02 row remains; ported rows have asserting tests"
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/p8-08-02/workspace-test.log --closed-phase 08-02"
        status: pass
---

# Phase 8 Plan 02: Buttons family Summary

**ToggleButton, CheckBox, RadioButton, ToggleSwitch and HyperlinkButton ported from the pinned WinUI `*_Partial.cpp` files, the minimal Button completed (keyboard activation, Command/CanExecute, Flyout, ButtonAutomationPeer), with six peers, four Fluent contracts and 79 ported or new tests.**

## Accomplishments

- **ButtonBase/Button (`button.rs`).** Per-button state (`ButtonBaseData`), `KeyPress::ButtonBase` keyboard activation (Space, Enter where accepted, GamepadA), `OnGotFocus`/`OnLostFocus`, the pointer-up bookkeeping, `Command`/`CommandParameter` with `CanExecuteChanged` subscription and suppression, `ExecuteCommand` after `Click`, `Button::OnClick` (InvokePatternOnInvoked, Click, `Flyout.ShowAt`), `ButtonAutomationPeer`.
- **ToggleButton** (tracer): IsChecked cycle with IsThreeState, Checked/Unchecked/Indeterminate events, ToggleState peer events; works end to end on the real Fluent template (click lands in `CheckedPointerOver` with the theme brush).
- **HyperlinkButton**: NavigateUri launched through the host `launcher_launch_uri` service, implicit-text underline from `HyperlinkUnderlineVisible`, Hyperlink peer.
- **CheckBox**: combined states with legacy fallback, `+`/`-`, no Enter, CheckGlyph high-contrast adjustment.
- **RadioButton**: weak group registry (named → visual root, unnamed/empty → visual parent), check-only toggle, arrow-key group focus navigation (new `focus_manager::tab_stop_from`), SelectionItem peer (new `ISelectionItemProvider` dispatch).
- **ToggleSwitch**: Thumb tap/drag, knob/curtain translations and `ToggleSwitchTemplateSettings`, Space/GamepadA key-up toggling, header presenter visibility, Toggle peer with composite name and thumb clickable point. Works on the real Fluent template (tap → On; drag back past half → Off; knob range 0..20).
- **Tracker**: 8 inventories captured (Given_Button, Given_HyperlinkButton, Given_AccessibleButton, Given_CheckBox, Given_RadioButton(.Pointer), Given_ToggleSwitch, Given_AccessibleCheckBox); every `awaiting:08-02` row in 20 files is `ported` or re-dispositioned with the remaining need named.

## Verification

| Gate | Result |
|------|--------|
| `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB set) | 3563 passed, 0 failed (220 binaries) |
| `cargo test -p uno-element --test buttons` | 67 passed |
| `cargo test -p uno-theme-fluent --test template_contract` | 9 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo xtask template-contract --check`, `stub-gate`, `core-purity`, `corpus-unknowns --check` | pass |
| `cargo xtask port-status --check --test-log ... --closed-phase 08-02` | pass |

## Task Commits

1. Task 1: `abff45f` feat(buttons): ToggleButton with template states, peer and contract (CTRL-02)
2. Task 2: `d5e975c` feat(buttons): Button completion and HyperlinkButton (CTRL-02)
3. Task 3: `666446e` feat(buttons): CheckBox, RadioButton and ToggleSwitch (CTRL-02)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] No ICommand representation and interface-typed properties rejected every object**
- **Found during:** Task 2
- **Fix:** `ICommandFns` table on the command class's overrides slot; `property_system::value_matches_kind` lets interface-typed object properties take any object.
- **Commit:** d5e975c

**2. [Rule 3 - Blocking] `ToggleButton.IsChecked` could not be null**
- **Fix:** added to the property system's nullable list (WinUI `IReference<bool>`). Commit abff45f.

**3. [Rule 3 - Blocking] Fluent ToggleSwitch style failed to load**
- **Issue:** `ManipulationMode="System,TranslateX"`: flags-enum strings were not parsed.
- **Fix:** `default_value_converter::enum_from_string` ORs comma-separated members for WinUI's eight flags enumerations (`FlagsEnumerateFromString`), with a unit test. Commit 666446e.

**4. [Rule 2 - Missing] ISelectionItemProvider dispatch**
- RadioButtonAutomationPeer's only pattern; added to `uia_pattern_provider.rs` (08-17 TabViewItem also needs it; a merge conflict there is possible). Commit 666446e.

**5. [Rule 1] Strict-mode noise from focus states**
- WinUI requests `Focused`/`Unfocused` for every button; the Fluent templates define none. The request is skipped when the template lacks the state (06-09 deviation updated).

**6. [Scope] Plan files not listed but touched:** `uno-props/property_system.rs`, `uno-binding/default_value_converter.rs`, `focus_manager.rs` (`tab_stop_from`), `control.rs` (`control_enter_tree` made `pub(crate)`), `automation_event_sink.rs` (`IS_SELECTED`), `scrolling/repeat_button.rs` (state moved into `ButtonBaseData.sub`), `tests/tool_tip.rs` (three ToggleButton tooltip rows), and 6 more tracker files tagged `awaiting:08-02` but absent from the plan list (Given_AutomationPeer*, Given_AutomationPropertiesDefaults, Given_ContentControl, Given_ResourceDictionary).

**7. [Capture] `cargo xtask port-status --capture` aborts** on an unrelated stale citation (`crates/uno-binding/src/property_path_listener.rs` cites `PropertyPathListener.cpp`, absent at 14364e6c). The new inventories were written by an equivalent script (verified byte-identical against an existing inventory). Logged for 08-21 / owner.

### Not delivered as planned

- **CheckBox.json** is not checked in: the Fluent `DefaultCheckBoxStyle` is dropped by the corpus loader because its `CheckGlyph` is an `AnimatedIcon` (deferred to v2). Under the Fluent theme a CheckBox therefore has no template; this also blocks the catalog's CheckBox and every Fluent style with an AnimatedIcon element (DropDownButton, SplitButton). **Owner decision needed:** a minimal static AnimatedIcon in v1, or accept unstyled CheckBox until v2. See `tracking/deviations/08-02-checkbox-fluent-style-animated-icon.md`.
- **IsEnabled coercion**: `CanExecute == false` disables the button's behaviour, visual state and peers, but `Control.IsEnabled` keeps the app value (no `CUIElement::CoerceIsEnabled`); the two Given_Button rows that read it are `awaiting:08-21`.
- Hand cursor on HyperlinkButton (no per-element default cursor seam) and ToggleSwitchTemplateSettings read-only flags (the model at the pin does not mark them read-only).
- Most of the 75 cross-file `awaiting:08-02` rows needed more than the button family (theme-change re-resolution, XAML-loaded pages, Frame navigation focus, accelerator tooltips, ContextFlyout); they are re-tagged to 08-11 or 08-21 with the remaining need, 15 of them ported here.

## Known Stubs

None.

## Threat Flags

None. Click, Command and peer callbacks run with no `RefCell` borrow held (ADR 0003); peers hold owners weakly (tested by `toggle_button_peer_does_not_keep_the_control_alive`).

## Self-Check: PASSED

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 13
subsystem: commands
tags: [commandbar, appbar, appbarbutton, appbartogglebutton, appbarseparator, dynamic-overflow, automation-peers, template-contract, keyboard-accelerators, ctrl-02, ctrl-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: Button/ToggleButton/ButtonBase overrides (08-02), Flyout/MenuFlyout (08-06/08-11), commands registry slot (08-01)
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: automation base and pattern providers, template-contract suite, ItemsControl, Popup
provides:
  - AppBar (inline mode), AppBarTemplateSettings, AppBarAutomationPeer (Toggle, ExpandCollapse, Window)
  - AppBarButton, AppBarToggleButton, AppBarSeparator with shared AppBarButtonHelpers, template settings and Invoke/Toggle peers
  - CommandBar with primary/secondary collections, OverflowPopup + CommandBarOverflowPresenter overflow, More button, ClosedDisplayMode states, dynamic overflow (order sets, separators, restore), DynamicOverflowItemsChanging, CommandBarTemplateSettings
  - Fluent contracts AppBarButton.json, AppBarToggleButton.json, CommandBar.json
  - tests/commands.rs (21 tests) and three real-template rows in template_contract.rs
  - Given_CommandBar / Given_AppBarButton inventories; the five awaiting:08-13 KeyboardAcceleratorTests rows closed
affects: [08-10 catalog pages, 08-19 verification, 08-21 accelerator tooltips]

actuals:
  tokens: 111157
  tasks: 3
  commits: 3
plan_head_before: 4be8d85b738c2bd9027b84d17d406dd9a15db10c
plan_head_after: c2a84436558e5a8e725cbe0fbe6532f0d04e883c

tech-stack:
  added: []
  patterns:
    - "AppBarOverrides table on the class overrides slot for the AppBar virtuals (OnOpening/OnClosing/OnClosed/ChangeVisualState/UpdateTemplateSettings) CommandBar extends"
    - "ICommandBarElement members dispatched in commands/mod.rs over the element kinds, since the model declares them on the interface only"

key-files:
  created:
    - crates/uno-element/src/commands/app_bar.rs
    - crates/uno-element/src/commands/app_bar_automation_peer.rs
    - crates/uno-element/src/commands/app_bar_button.rs
    - crates/uno-element/src/commands/app_bar_button_automation_peer.rs
    - crates/uno-element/src/commands/app_bar_button_helpers.rs
    - crates/uno-element/src/commands/app_bar_button_template_settings.rs
    - crates/uno-element/src/commands/app_bar_separator.rs
    - crates/uno-element/src/commands/app_bar_template_settings.rs
    - crates/uno-element/src/commands/app_bar_toggle_button.rs
    - crates/uno-element/src/commands/app_bar_toggle_button_automation_peer.rs
    - crates/uno-element/src/commands/command_bar.rs
    - crates/uno-element/src/commands/command_bar_overflow_presenter.rs
    - crates/uno-element/tests/commands.rs
    - crates/uno-theme-fluent/tests/contract/AppBarButton.json
    - crates/uno-theme-fluent/tests/contract/AppBarToggleButton.json
    - crates/uno-theme-fluent/tests/contract/CommandBar.json
    - tracking/deviations/08-13-command-bar.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBar.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AppBarButton.cs.json
  modified:
    - crates/uno-element/src/commands/mod.rs
    - crates/uno-element/src/button.rs
    - crates/uno-element/src/buttons/toggle_button.rs
    - crates/uno-element/src/buttons/button_automation_peer.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-theme-fluent/tests/template_contract.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json

key-decisions:
  - "Overflow follows WinUI, not the plan text: the template's OverflowPopup hosts a CommandBarOverflowPresenter whose items are the AppBarButtons in overflow style; MenuFlyout appears only as an overflow button's Button.Flyout (deviation 08-13 item 1)"
  - "No CommandBarAutomationPeer exists at the pin; CommandBar reports the inherited AppBarAutomationPeer (app_bar_automation_peer.rs replaces the planned command_bar_automation_peer.rs)"
  - "AppBar ported in inline mode only (no ApplicationBarService, light-dismiss overlay, back button); the two Given_CommandBar outside-tap rows are awaiting:v2:appbar-light-dismiss-overlay"
  - "The two KeyboardAcceleratorTests secondary-command rows are [Ignore]d upstream and dispositioned n/a"
  - "TextCommandBarFlyout's 08-06 deviation stays recorded: it needs CommandBarFlyoutCommandBar (a CommandBar subclass rendered inside the flyout presenter), which is not part of this plan"

patterns-established:
  - "Real-Fluent-template behaviour rows go in template_contract.rs; storyboard time there advances through uno_anim::time_manager::tick"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "AppBarButton/AppBarToggleButton/AppBarSeparator states, click, tool tip, Invoke/Toggle peers"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/commands.rs#tracer_app_bar_button_end_to_end"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/commands.rs#app_bar_toggle_button_toggles_and_reports_overflow_checked_states"
        status: pass
    human_judgment: false
  - id: D2
    description: "CommandBar overflow popup, More button, close on command, Escape, reopen/unload rows, dynamic overflow with separators and restore, AppBar peer"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/commands.rs#dynamic_overflow_moves_primary_commands_on_resize_and_restores_them"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/commands.rs#when_escape_pressed_in_overflow_then_closes"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/commands.rs#command_bar_reports_the_app_bar_peer"
        status: pass
    human_judgment: false
  - id: D3
    description: "Fluent contracts and real-template rows (MoreButton open/close, KeyboardAcceleratorPlacementMode Hidden)"
    requirement: CTRL-04
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#template_contracts_hold"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#when_expanded_then_collapsed_more_button_vertical_alignment"
        status: pass
    human_judgment: false
  - id: D4
    description: "Tracker rows: no awaiting:08-13 left"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/p8-08-13-workspace-test.log --closed-phase 08-13 (exit 0)"
        status: pass
    human_judgment: false

duration: ~3h
completed: 2026-12-19
---

# Phase 8 Plan 13: CommandBar and the AppBarButton family Summary

WinUI's CommandBar on an inline AppBar: AppBarButton/AppBarToggleButton/AppBarSeparator in compact, label and overflow styles, an OverflowPopup with a CommandBarOverflowPresenter behind the More button, and dynamic overflow that moves primary commands by DynamicOverflowOrder and width and puts them back. Each type has its peer, and the Fluent templates are covered by contracts.

## Verification

- `cargo test -p uno-element --test commands`: 21 passed
- `cargo test -p uno-theme-fluent --test template_contract`: 12 passed (3 new: contracts, MoreButton open/close, placement mode)
- `cargo test --workspace --no-fail-fast`: exit 0, 4058 ok, no failures
- `cargo clippy -p uno-element -p uno-theme-fluent --all-targets -- -D warnings`: clean
- `cargo xtask template-contract --check`, `stub-gate`, `core-purity`: clean
- `cargo xtask port-status --check --test-log … --closed-phase 08-13`: exit 0

## Deviations from Plan

1. **[Rule 4-class, CLAUDE.md fidelity] Overflow host.** The plan asked for the overflow to render as a MenuFlyout. WinUI at the pin uses the template's OverflowPopup and CommandBarOverflowPresenter, and the Uno tests look the popup up by name, so the port follows WinUI. Recorded in `tracking/deviations/08-13-command-bar.md`. The must-have "overflow commands invoked through the real MenuFlyoutItem path" therefore does not apply. Overflow commands are the real AppBarButtons and are invoked through their own click/Invoke path.
2. **[Rule 3] AppBar was missing.** CommandBar derives from AppBar, so `app_bar.rs`, `app_bar_template_settings.rs` and `app_bar_automation_peer.rs` were added. `command_bar_automation_peer.rs` is not created because no such type exists at the pin.
3. **[Rule 3] Commit split.** AppBarButton.OnClick calls CommandBar statics, so the first commit already contains the AppBar/CommandBar sources. The second commit tests the CommandBar behaviour and fixes it.
4. **[Rule 1] Dynamic overflow fidelity.** The first separator-trimming and restorable-count code was an approximation. It was replaced with straight ports of `FindMovableSeparators*`, `TrimPrimaryCommandSeparatorInOverflow` and `GetRestorablePrimaryCommandsMinimumCount`.
5. **[Rule 1] Layout gap.** This port's layout drops an invalidation that reaches an element while it is on the measure stack. After a pass that moved commands, `CommandBar::ArrangeOverride` re-invalidates the bar. The `ponytail:` note and deviation item 8 cover this.
6. **[Rule 3] Infrastructure touches.** These were needed to subclass:
   - `button.rs`: `button_on_click` and `button_change_visual_state` are now `pub(crate)`.
   - `toggle_button.rs`: its change-state and click functions are now `pub(crate)`.
   - `button_automation_peer.rs`: the peer vtable is now `pub(crate)`.
   - `flyout_base.rs`: added `attached_owner`.
   - `template_contract.rs`: `expected_value` now accepts enum setters.
7. **Uno-only assertion skipped.** The Given_AppBarButton.Check_DataContext_Propagation row skips Uno's `ActualWidth > 0` check. That check depends on Uno's Icon→Content presenter fallback (TODO #19649), and Uno excludes the test on WinUI. The test asserts DataContext propagation and the content instead.
8. **Inventory capture done by hand.** `port-status --capture` fails on a pre-existing bad citation (`crates/uno-binding/src/property_path_listener.rs`, PropertyPathListener.cpp missing at the pin), so the two inventories were written by hand in the capture format. That failure is out of scope.

## Known Stubs

None. The unported pieces are listed in the deviation record: application bar service, light-dismiss overlay, cascading sub-menu helper, Tab wrapping, the LabelOnRight width storyboard, accelerator string representation and input-device tracking.

## Threat Flags

None. T-08-16 is handled: no class-data borrow is held across Click, Command, Opening/Closed or DynamicOverflowItemsChanging. The collections are copied out before they are changed.

## Self-Check: PASSED

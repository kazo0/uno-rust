---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 11
subsystem: uno-element flyouts
tags: [menuflyout, menuflyoutpresenter, menuflyoutitem, togglemenuflyoutitem, radiomenuflyoutitem, menuflyoutsubitem, flyout, automation-peer, template-contract, upstream-tests, CTRL-02, CTRL-04]
status: complete

requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: FlyoutBase lifecycle, placement, light dismiss, Popup layer (TREE-08)
  - phase: 06-xaml-loader-fluent-theme-and-readiness-gate
    provides: embedded Fluent corpus with the MenuFlyout styles (06-09)
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: ItemsControl item generation, automation peer base/patterns, contract suite
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-01 RadioMenuFlyoutItem/CommandBarFlyout API types; 08-02 Button.Flyout
provides:
  - MenuFlyoutPresenter (ItemsControl subclass) with the Fluent default style, TemplateSettings, containment flags, focus cycling and sub-menu bookkeeping
  - MenuFlyoutItem, ToggleMenuFlyoutItem, RadioMenuFlyoutItem, MenuFlyoutSubItem and MenuFlyoutSeparator with their automation peers
  - MenuFlyout::create_presenter builds the real presenter; OnOpening/OnClosed push and clear the ItemsSource; D-09 code-built presenter removed
  - FlyoutBase XamlRoot and AllowFocusWhenDisabled propagation
  - Four Fluent template contracts and 20 tests in crates/uno-element/tests/flyouts.rs; all awaiting:08-11 rows dispositioned; Given_CommandBarFlyout inventory captured
affects: [08-13, 08-16, 08-21]

actuals:
  tokens: 65602
  tasks: 3
  commits: 3
plan_head_before: c36a9ff5b0fb965837d92d388ddc482e19808cb1
plan_head_after: 9f5488af30be32307fffa263375a9d1de15b5ab5

tech-stack:
  added: []
  patterns:
    - "MenuFlyoutPresenter is an ItemsControl whose items are their own containers; PrepareContainerForItemOverride records the parent presenter on each MenuFlyoutItemBase and OnItemsChanged recomputes the HasToggle/Icon/Accelerator flags every item's visual state reads"
    - "MenuFlyoutItem family shares one MenuFlyoutItemData in ControlData::extra and a MenuFlyoutItemOverrides table (invoke/change_visual_state/has_toggle), like ButtonBaseOverrides"
    - "MenuFlyout.Items and MenuFlyoutSubItem.Items are ItemCollection objects owned by the flyout/sub-item (the API model has no MenuFlyoutItemBaseCollection type)"
    - "Sub-menus are an in-window Popup hosting a child MenuFlyoutPresenter positioned beside the item, flipping left when it does not fit"

key-files:
  created:
    - crates/uno-element/src/menu_flyout_presenter.rs
    - crates/uno-element/src/menu_flyout_item.rs
    - crates/uno-element/src/menu_flyout_item_automation_peer.rs
    - crates/uno-element/src/toggle_menu_flyout_item.rs
    - crates/uno-element/src/toggle_menu_flyout_item_automation_peer.rs
    - crates/uno-element/src/radio_menu_flyout_item.rs
    - crates/uno-element/src/radio_menu_flyout_item_automation_peer.rs
    - crates/uno-element/src/menu_flyout_sub_item.rs
    - crates/uno-element/src/menu_flyout_sub_item_automation_peer.rs
    - crates/uno-element/src/menu_flyout_separator.rs
    - crates/uno-element/tests/flyouts.rs
    - crates/uno-theme-fluent/tests/contract/MenuFlyoutPresenter.json
    - crates/uno-theme-fluent/tests/contract/MenuFlyoutItem.json
    - crates/uno-theme-fluent/tests/contract/ToggleMenuFlyoutItem.json
    - crates/uno-theme-fluent/tests/contract/RadioMenuFlyoutItem.json
    - tracking/deviations/08-11-menu-flyout.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBarFlyout.cs.json
  modified:
    - crates/uno-element/src/menu_flyout.rs
    - crates/uno-element/src/flyout.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/button.rs
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/flyout.rs
    - tracking/deviations/05-20-menu-flyout-presenter.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout_PropertyPropagation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager_DetachedElements.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_VisualTreeHelper.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json

key-decisions:
  - "MenuFlyout.Items / MenuFlyoutSubItem.Items are ItemCollection objects kept in flyout/sub-item state because MenuFlyoutItemBaseCollection is not in the API model (VALUE_KIND_NAMED); the property store rejects objects for those properties"
  - "RadioMenuFlyoutItem derives from MenuFlyoutItem (Uno's public hierarchy); ValidateTargetType accepts the pinned Fluent template's TargetType=ToggleMenuFlyoutItem for that one pair, matching WinUI's secret inheritance"
  - "FlyoutBase.XamlRoot is stored weakly (Weak<ContentRootState>) so a flyout held in a thread-local does not keep the content root alive across thread teardown; Button.Flyout records its logical owner for XamlRoot before show"
  - "CommandBarFlyout belongs to plan 08-06 and CommandBar/AppBarButton to 08-13; Given_CommandBarFlyout rows are dispositioned n/a with those owners"
  - "Rows needing XamlReader, ThemeResource forwarding, ContextFlyout, the Fluent FlyoutPresenter template or the keyboard-accelerator string table are dispositioned n/a with the reason drawn from the test body"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "MenuFlyoutPresenter (ItemsControl subclass) with the Fluent default style, TemplateSettings and item flags replaces the Phase 5 D-09 code-built presenter; MenuFlyout::create_presenter builds it and OnOpening/OnClosed push and clear the ItemsSource"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#menu_flyout_uses_the_real_presenter_and_renders_its_items"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#when_menu_flyout_added_in_opening"
        status: pass
      - kind: other
        ref: "cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D2
    description: "MenuFlyoutItem implements Text, Icon, Command/CommandParameter, Click, KeyboardAcceleratorTextOverride, pointer/keyboard activation, Invoke and MenuFlyoutItemAutomationPeer Invoke"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#menu_flyout_item_invoke_raises_click_runs_command_and_closes_the_menu"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#menu_flyout_item_automation_peer_reports_invoke"
        status: pass
    human_judgment: false
  - id: D3
    description: "ToggleMenuFlyoutItem, RadioMenuFlyoutItem (group exclusion), MenuFlyoutSubItem (nested presenter, placement flip, ExpandCollapse), MenuFlyoutSeparator with peers and contracts"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#toggle_menu_flyout_item_toggles_checked_and_reports_the_toggle_pattern"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#radio_menu_flyout_item_checks_exclusively_within_a_group"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#menu_flyout_sub_item_opens_a_nested_presenter_and_closes_on_escape"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#when_menu_flyout_sub_item_should_have_correct_placement"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#when_menu_contains_toggle"
        status: pass
    human_judgment: false
  - id: D4
    description: "Keyboard Up/Down wrapping and separator skip, Right/Left sub-menu open/close, Escape; FlyoutBase XamlRoot, AllowFocusWhenDisabled live propagation, RTL flow direction and the ported hit test"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#menu_flyout_presenter_keyboard_up_down_wraps_focus_and_skips_separators"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#menu_flyout_sub_item_keyboard_right_opens_and_left_closes"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#when_focus_properties_set_on_flyout_propagate_to_content"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#when_menu_flyout_opened_from_rtl_target"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/flyouts.rs#open_popups_menu_flyout_hit_test"
        status: pass
    human_judgment: false
  - id: D5
    description: "Ported Given_MenuFlyout, Given_Flyout, Given_Flyout_PropertyPropagation, Given_FlowDirection, Given_FocusManager_DetachedElements and Given_VisualTreeHelper rows; every awaiting:08-11 row dispositioned; Given_CommandBarFlyout inventory captured; D-09 deviation retired"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/p8-08-11-test.log --closed-phase 08-11"
        status: pass
      - kind: other
        ref: "cargo test --workspace --no-fail-fast (UNO_SKIA_LIB set)"
        status: pass
    human_judgment: false
---

# Phase 8 Plan 11: MenuFlyoutPresenter, menu items and Flyout/MenuFlyout retrofit Summary

**The real `MenuFlyoutPresenter` (an `ItemsControl` subclass with the Fluent style), the five `MenuFlyout` item types with their automation peers, four Fluent template contracts, the `FlyoutBase` XamlRoot/focus-propagation retrofit, and the retired D-09 code-built presenter, with 20 tests in `tests/flyouts.rs` and every `awaiting:08-11` tracker row dispositioned.**

## Performance

- **Duration:** ~3h
- **Completed:** 2026-12-19
- **Tasks:** 3
- **Files modified:** 36 (10 new source/contract/tracker files, 26 modified)

## Accomplishments

- **MenuFlyoutPresenter and MenuFlyoutItem (Task 1).** `menu_flyout_presenter.rs` ports `MenuFlyoutPresenter` as an `ItemsControl` subclass: the Fluent `DefaultMenuFlyoutPresenterStyle` applies as the built-in style, `MenuFlyoutPresenterTemplateSettings.FlyoutContentMinWidth` and each item's `KeyboardAcceleratorTextMinWidth` are computed in `UpdateTemplateSettings`, the `HasToggle`/`Icon`/`KeyboardAcceleratorText` flags drive every item's `CheckPlaceholderStates`/`KeyboardAcceleratorTextVisibility`, `CycleFocus` wraps Up/Down and skips separators, Left/Escape closes a sub-menu and Tab is consumed. `menu_flyout_item.rs` ports `MenuFlyoutItemBase`, `MenuFlyoutItem` (Text, Icon, Command/CommandParameter with `CanExecute` suppression and `CanExecuteChanged`, Click, KeyboardAcceleratorTextOverride, TemplateSettings, pointer/keyboard press state machine, `Invoke` raising Click/`InvokePatternOnInvoked`/Command and closing the owning menu, `ChangeVisualState`) and `MenuFlyoutItemTemplateSettings`; `menu_flyout_item_automation_peer.rs` implements the Invoke pattern peer. `menu_flyout.rs::create_presenter` now builds `MenuFlyoutPresenter`, `OnOpening` pushes `Items` into the presenter's `ItemsSource`, and `OnClosed` closes sub-menus and clears it; the D-09 code-built presenter path is removed and `tracking/deviations/05-20-menu-flyout-presenter.md` is marked retired.
- **Item types and contracts (Task 2).** `toggle_menu_flyout_item.rs` (IsChecked, Toggle pattern peer, CheckStates walk), `radio_menu_flyout_item.rs` (GroupName selection map, always-checked Invoke, `AreCheckStatesEnabled` attached property, Toggle peer via `radio_menu_flyout_item_automation_peer.rs`), `menu_flyout_sub_item.rs` (Items collection, nested `MenuFlyoutPresenter` in an in-window `Popup`, placement beside the item flipping left at the root edge, Right/Enter/Space open, Left/Escape close, ExpandCollapse peer with focus hand-off, radio `CheckedStates`) and `menu_flyout_separator.rs`. `ToggleMenuFlyoutItem.json` and `RadioMenuFlyoutItem.json` join `MenuFlyoutPresenter.json`/`MenuFlyoutItem.json`; all four contracts hold against the embedded Fluent corpus.
- **Placement, propagation, tracker and ported rows (Task 3).** `FlyoutBase.XamlRoot` (weak, from the placement target; `Button.Flyout` records its logical owner), `AllowFocusWhenDisabled` and live propagation of `AllowFocusOnInteraction`/`AllowFocusWhenDisabled` to the presenter/content, RTL flow direction forwarding, and 12 ported upstream rows (`When_MenuFlyout_Added_In_Opening`, `When_Menu_Contains_Toggle`, `When_Toggle_Item_HasToggle`, `When_MenuFlyoutSubItem_Should_Have_Correct_Placement`, `When_MenuFlyout_Opened_From_RTL_Target`, `When_MenuFlyout_Item_Is_Closed_Should_Not_Accept_Focus`, `When_Opening_XamlRootIsSet`, `When_Button_Flyout_XamlRoot`, `When_Flyout_Popup_XamlRoot`, `When_AttachedFlyout_Popup_XamlRoot`, `When_Focus_Properties_Set_On_Flyout_Propagate_To_Content`, `OpenPopups_MenuFlyout_HitTest`). All 60 `awaiting:08-11` rows across ten inventory files are dispositioned (ported or n/a with the reason from the body) and the `Given_CommandBarFlyout.cs.json` inventory was captured.

## Verification

| Gate | Result |
|------|--------|
| `cargo test -p uno-element --test flyouts` | 20 passed |
| `cargo test -p uno-element --test flyout` | 54 passed |
| `cargo test -p uno-theme-fluent --test template_contract` | 9 passed |
| `cargo xtask template-contract --check` | contracts valid |
| `cargo clippy -p uno-element --all-targets -- -D warnings` | clean |
| `cargo xtask stub-gate`, `cargo xtask core-purity` | pass |
| `cargo xtask port-status --check --test-log target/p8-08-11-test.log --closed-phase 08-11` | exit 0 |
| `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB set) | 228 suites pass, 0 failed |

## Task Commits

1. Task 1: `6d5035b` feat(flyouts): MenuFlyoutPresenter and MenuFlyoutItem (CTRL-02)
2. Task 2: `6107316` feat(flyouts): menu item types with peers and contracts (CTRL-02)
3. Task 3: `9f5488a` feat(flyouts): placement, property propagation and CommandBarFlyout (CTRL-02)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `MenuFlyoutItemBaseCollection` is not an API-model type**
- **Found during:** Task 1
- **Issue:** `MenuFlyout.Items` (1665) and `MenuFlyoutSubItem.Items` (1679) are `VALUE_KIND_NAMED` properties; the property store rejects `Value::Object` for them with `TypeMismatch`.
- **Fix:** Both collections are `ItemCollection` objects kept in control state (`FlyoutBaseState.menu_items` owned and drained with the flyout; `SubItemData.items`) and exposed through `MenuFlyout::items`/`MenuFlyoutSubItem::items`.
- **Files modified:** `crates/uno-element/src/flyout_base.rs`, `menu_flyout.rs`, `menu_flyout_sub_item.rs`
- **Committed in:** `6d5035b`

**2. [Rule 3 - Blocking] Fluent RadioMenuFlyoutItem template targets `ToggleMenuFlyoutItem`**
- **Found during:** Task 2
- **Issue:** `DefaultRadioMenuFlyoutItemStyle`'s template has `TargetType="ToggleMenuFlyoutItem"` (valid in WinUI where the radio item secretly derives from ToggleMenuFlyoutItem); with the public base `MenuFlyoutItem` `ValidateTargetType` refused the template, so the Fluent style did not apply.
- **Fix:** `control.rs` `apply_control_template` accepts the `RadioMenuFlyoutItem` + `ToggleMenuFlyoutItem` pair (documented in `tracking/deviations/08-11-menu-flyout.md`).
- **Files modified:** `crates/uno-element/src/control.rs`
- **Committed in:** `6107316`

**3. [Rule 1 - Bug] Strong `XamlRoot` in FlyoutBaseState kept the content root alive past thread teardown**
- **Found during:** Task 3 (`cargo test -p uno-element --test flyout` aborted with a TLS destruction panic)
- **Issue:** Holding `XamlRoot` (an `Rc<ContentRootState>`) in the flyout made a test thread-local flyout drop the content root during TLS destruction, which touched metadata TLS and aborted the process.
- **Fix:** `FlyoutBaseState.xaml_root` stores `Weak<ContentRootState>`; `FlyoutBase::xaml_root` upgrades it.
- **Files modified:** `crates/uno-element/src/flyout_base.rs`
- **Committed in:** `9f5488a`

**4. [Rule 3 - Blocking] Pre-existing `tests/flyout.rs` helper styled the presenter as a ContentControl**
- **Found during:** Task 3 (`menu_flyout_show_at_point_places_presenter_corner_at_point` failed)
- **Issue:** `menu_flyout_with_presenter_size` created a style with `TargetType=ContentControl`; the presenter is now `MenuFlyoutPresenter`, so `Style::apply` refused it and the fixed size never applied.
- **Fix:** The helper targets `TYPE_MENUFLYOUTPRESENTER`.
- **Files modified:** `crates/uno-element/tests/flyout.rs`
- **Committed in:** `9f5488a`

**5. [Rule 3 - Blocking] `port-status --capture` aborted on a pre-existing bad citation**
- **Found during:** Task 3
- **Issue:** `crates/uno-binding/src/property_path_listener.rs` cites a WinUI path absent at the pin, so `--capture` stops before writing inventories.
- **Fix:** Wrote `Given_CommandBarFlyout.cs.json` by hand in the exact captured schema (blob from `git rev-parse`, rows sorted by name, all n/a with their 08-06/08-13 owners); the pre-existing citation is out of scope.
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBarFlyout.cs.json`
- **Committed in:** `9f5488a`

**6. [Rule 1 - Bug] Internal peer modules had prose `Implements:` lines**
- **Found during:** Task 3 (`port-status --check` violations: "not in the API model")
- **Issue:** `port-status` parses every `Implements:` line as model type names; the two internal peers (no model type) carried prose.
- **Fix:** Removed the `Implements:` lines; the internal-peer note stays in the module prose.
- **Files modified:** `menu_flyout_sub_item_automation_peer.rs`, `radio_menu_flyout_item_automation_peer.rs`
- **Committed in:** `9f5488a`

### Scope notes

- **`CommandBarFlyout` is plan 08-06's type and `CommandBar`/`AppBarButton` are 08-13's:** all `Given_CommandBarFlyout.cs` rows are n/a with those owners; only the inventory was captured here (listed in `flyout.rs`'s header because it is a `FlyoutBase` subtype).
- **Tracker files beyond the plan's list:** `Given_Button.cs.json` had five `awaiting:08-11` rows (required by `port-status --closed-phase 08-11`); all dispositioned n/a (XAML-loaded page / `ContextFlyout`).
- **Commit grouping:** the shared `FlyoutBase`/`Control`/activation/lib changes and the Task 2 source modules landed in the Task 1 commit so each commit compiles; the Task 2 commit adds the toggle/radio contracts and tests, and the Task 3 commit adds the XamlRoot/weak-owner fixes, tracker flips and remaining tests.
- **Not ported (recorded in `tracking/deviations/08-11-menu-flyout.md`):** `KeyboardAccelerator::GetStringRepresentation`, input-device tracking (`GetShouldBeNarrow` always false), keyboard presence (assumed true), the sub-menu hover delay and pointer-exit delayed close, `MenuFlyoutPresenterAutomationPeer`, and synchronous open-from-GotFocus focus movement (the focus lock refuses the re-entrant request).

---

**Total deviations:** 6 auto-fixed (4 blocking, 2 bug) + scope notes
**Impact on plan:** All fixes were required for the real Fluent menu styles and for a clean workspace test run; no scope creep. The deviation record is `tracking/deviations/08-11-menu-flyout.md`.

## Known Stubs

None. Not-ported items are documented in the deviation record rather than stubbed.

## Self-Check: PASSED

- Key files exist: `crates/uno-element/src/menu_flyout_presenter.rs`, `menu_flyout_item.rs`, `toggle_menu_flyout_item.rs`, `radio_menu_flyout_item.rs`, `menu_flyout_sub_item.rs`, `menu_flyout_separator.rs`, four peer modules, `tests/flyouts.rs`, four contract JSONs, `Given_CommandBarFlyout.cs.json`.
- Commits exist on the worktree branch: `6d5035b`, `6107316`, `9f5488a`.
- Gates re-run green: flyouts 20/20, template contracts 9/9, template-contract --check, clippy, stub-gate, core-purity, port-status --closed-phase 08-11, workspace 228 suites.

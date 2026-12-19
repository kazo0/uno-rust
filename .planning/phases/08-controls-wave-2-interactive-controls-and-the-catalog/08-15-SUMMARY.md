---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 15
subsystem: controls
tags: [navigation-view, navigation-view-item, template-settings, selection, ctrl-03, ctrl-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-01 NavigationView family API-model types (ids 1076-1101) and the navigation family registry
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: ItemsRepeater + ElementFactory (07-10/07-30), Frame/Page (07-05), template-contract suite (07-02)
provides:
  - NavigationView, NavigationViewItemBase, NavigationViewItem, NavigationViewItemHeader, NavigationViewItemSeparator, NavigationViewItemPresenter, NavigationViewTemplateSettings, NavigationViewItemPresenterTemplateSettings (activatable, registered in navigation/mod.rs)
  - Left / LeftCompact / LeftMinimal / Auto display modes, pane toggle, back/close button, DisplayModeChanged, BackRequested
  - selection (SelectedItem <-> IsSelected), ItemInvoked before SelectionChanged, typed SettingsItem sentinel
  - NavigationView.json and NavigationViewItem.json template contracts
affects: [08-16, 08-19, 08-14]

actuals:
  tokens: 59600
  tasks: 3
  commits: 3
plan_head_before: 9612b0a9978748f1b854ffae36ea07f251b027b2
plan_head_after: 501f58ed55d340af35a206d38ecf6285a34243ef

tech-stack:
  added: []
  patterns:
    - "IVector-typed read-only collections (MenuItems, FooterMenuItems, NavigationViewItem.MenuItems) live in class data, as Frame.BackStack does; the value system does not model IVector"
    - "Control event args for model-only args types travel as plain structs in RoutedEventArgs::payload"

key-files:
  created:
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/navigation/navigation_view_item.rs
    - crates/uno-element/src/navigation/navigation_view_item_base.rs
    - crates/uno-element/src/navigation/navigation_view_item_header.rs
    - crates/uno-element/src/navigation/navigation_view_item_separator.rs
    - crates/uno-element/src/navigation/navigation_view_item_presenter.rs
    - crates/uno-element/src/navigation/navigation_view_item_presenter_template_settings.rs
    - crates/uno-element/src/navigation/navigation_view_template_settings.rs
    - crates/uno-element/tests/navigation_view.rs
    - crates/uno-theme-fluent/tests/contract/NavigationView.json
    - crates/uno-theme-fluent/tests/contract/NavigationViewItem.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json
  modified:
    - crates/uno-element/src/navigation/mod.rs
    - crates/uno-xaml/src/object_writer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json

key-decisions:
  - "MenuItems/FooterMenuItems/NavigationViewItem.MenuItems are kept in class data (IVector is not a modelled value kind; Frame.BackStack precedent), exposed through accessors"
  - "The settings item is a typed NavigationViewItem sentinel compared by identity (T-08-18); ItemInvoked only fires for items in MenuItems/FooterMenuItems or the sentinel"
  - "Embedded-theme loads (drop_unresolved_entries) now keep a style's other setters when one setter names a resource dropped with an unported type, so the Fluent NavigationView style applies without PaneToggleButtonStyle (AnimatedIcon, deferred-v2)"
  - "NavigationView.json lists only parts/states outside RootSplitView until SplitView is activatable (08-14)"

patterns-established:
  - "Family item base data reachable from subclass data: NavigationViewItem's ItemData embeds NavigationViewItemBaseData and with_base_data downcasts either"

requirements-completed: [CTRL-03, CTRL-04]

coverage:
  - id: D1
    description: "NavigationView core: MenuItems, SelectedItem, IsPaneOpen, pane toggle, settings item, Header/PaneHeader/PaneFooter hosting, ItemInvoked and SelectionChanged"
    requirement: CTRL-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#invoking_item_raises_item_invoked_before_selection_and_selects"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#settings_item_is_a_typed_sentinel_and_invocation_reports_it"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#header_pane_header_and_footer_content_are_hosted"
        status: pass
    human_judgment: false
  - id: D2
    description: "Left/LeftCompact/LeftMinimal/Auto display modes, DisplayModeChanged, back/close button and BackRequested, NavigationViewTemplateSettings"
    requirement: CTRL-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#auto_pane_display_mode_follows_width_thresholds"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#back_button_visibility_follows_display_mode_and_pane_state"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#when_compact_pane_length_changed_pane_toggle_button_updates"
        status: pass
    human_judgment: false
  - id: D3
    description: "NavigationViewItem presenter states, presenter TemplateSettings and indentation; header and separator states"
    requirement: CTRL-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#navigation_view_item_pointer_states"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#navigation_view_item_header_and_separator_states"
        status: pass
    human_judgment: false
  - id: D4
    description: "NavigationView and NavigationViewItem template contracts hold against the embedded Fluent corpus"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#template_contracts_hold"
        status: pass
      - kind: other
        ref: "cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D5
    description: "Ported Given_NavigationView rows pass; no awaiting:08-15 row remains"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 08-15 --test-log <workspace log>"
        status: pass
    human_judgment: false

duration: 3h
completed: 2026-12-19
---

# Phase 8 Plan 15: NavigationView core Summary

**NavigationView with NavigationViewItem/Header/Separator/Presenter and both TemplateSettings types: left-side display modes, pane toggle, back button, typed settings item, selection and ItemInvoked/SelectionChanged/DisplayModeChanged/BackRequested, with Fluent contracts and 9 ported Given_NavigationView rows.**

## Performance

- **Duration:** about 3h
- **Completed:** 2026-12-19T18:20Z
- **Tasks:** 3
- **Files modified:** 16 (12 created, 4 modified)

## Accomplishments

- **NavigationView** (`navigation_view.rs`): Uno/WinUI metadata defaults, `OnApplyTemplate` part lookup (all optional), the `NavigationViewItemsFactory`-style element factory for the `MenuItemsHost`/`FooterMenuItemsHost` repeaters, `UpdateAdaptiveLayout`/`SetDisplayMode`/`UpdateVisualStateForDisplayModeGroup`, back/close button visibility, `UpdatePaneVisibility`, `UpdatePaneButtonsWidths`, `OnIsPaneOpenChanged` pane events, `ChangeSelection` and `OnNavigationViewItemInvoked`. Negative pane lengths and thresholds coerce to 0.
- **NavigationViewItem** (`navigation_view_item.rs`): presenter pointer handlers, `UpdateVisualState` (pointer, position, icon, info badge, chevron, closed-compact), `IsExpanded` -> `Expanding`/`Collapsed`, the deferred children repeater, `MenuItemsSource` mirroring.
- **Presenter and TemplateSettings**: icon width/smaller width from `CompactPaneLength`, content indentation from depth; `NavigationViewTemplateSettings` with Uno's defaults.
- **Header/Separator**: `PaneStates`/`DisplayModeStates` and `NavigationSeparatorLineStates`, depth indentation.
- **Tests**: 27 in `tests/navigation_view.rs`, 9 of them ported Uno rows.

## Task Commits

1. **Task 1: NavigationView core** - `cbe2111` (feat)
2. **Task 2: presenter, TemplateSettings and display modes** - `9be1c87` (feat)
3. **Task 3: header, separator, settings item, tracker** - `501f58e` (feat)

## Verification

| Gate | Result |
|------|--------|
| `cargo test -p uno-element --test navigation_view` | 27 passed |
| `cargo test -p uno-theme-fluent --test template_contract` | 5 passed |
| `cargo test -p uno-element -p uno-xaml -p uno-theme-fluent` | 103 result lines, all ok |
| `cargo clippy -p uno-element --all-targets -- -D warnings` | clean |
| `cargo xtask template-contract --check` / `stub-gate` / `core-purity` / `corpus-unknowns --check` | pass |
| `cargo xtask port-status --check --closed-phase 08-15 --test-log` | exit 0 |
| `cargo test --workspace --no-fail-fast` | all ok except `template_contracts_hold`, fixed after the run by scoping NavigationView.json (re-run green above) |

Tests ran with `UNO_SKIA_LIB` pointing at the main checkout's `libSkiaSharp.dll`.

## Decisions Made

See frontmatter `key-decisions`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fluent NavigationView style failed to load**
- **Found during:** Task 1 (contract)
- **Issue:** The style's `PaneToggleButtonStyle` setter references `{StaticResource PaneToggleButtonStyle}`, which is dropped from the merged corpus (it names the deferred-v2 `AnimatedIcon`), so the whole style entry materialized as Null and no template applied.
- **Fix:** `uno-xaml` `apply_members` records the member error and keeps the entry's other members when `drop_unresolved_entries` is set (embedded theme data only).
- **Files:** `crates/uno-xaml/src/object_writer.rs`
- **Commit:** cbe2111

**2. [Rule 3 - Blocking] `MenuItems` could not be stored as a dependency property value**
- **Issue:** The model types `MenuItems`/`FooterMenuItems` as `IVector` (value kind 8), which `set_value_internal` rejects.
- **Fix:** Kept in class data and exposed through accessors (Frame.BackStack precedent).
- **Commit:** cbe2111

**3. [Scope] Presenter and TemplateSettings landed in Task 1, not Task 2**
- **Issue:** NavigationViewItem's `OnApplyTemplate` drives the presenter and NavigationView writes TemplateSettings, so the tracer could not compile without them (no stubs allowed). Task 2's commit adds the display-mode, back-button and indentation tests.

**4. [Scope] NavigationView contract excludes SplitView-hosted parts**
- **Issue:** SplitView has no vtable in this base (08-14 ports it), so the Fluent template replay drops the `RootSplitView` subtree.
- **Fix:** NavigationView.json lists the 7 parts and 14 states outside the SplitView; the note says the rest join once SplitView lands. The core code treats every part as optional.

**5. [Tracker] Re-dispositioned rows**
- `Given_FocusManager.When_Focus_Same_Input_Multiple_Times` and `When_Focus_TextBox_Inside_NavigationView` -> `n/a`: both bodies focus an `AutoSuggestBox` in a `NavigationViewPage` sample (no assertion in the first); AutoSuggestBox is not in this port.
- `Given_ScrollViewer.When_Key_Press_*` (3 rows) -> `awaiting:08-16`: they drive keyboard Down through NavigationViewItems, which is 08-16's keyboard/focus traversal.
- `Given_NavigationView` top-mode rows -> `awaiting:08-16`; theme/screenshot/AnimatedIcon/input-injector/Fluent-metric rows -> `n/a` with reasons.

**6. [Environment] `port-status --capture` fails on pre-existing citations**
- `crates/uno-binding/src/property_path_listener.rs` and `crates/uno-element/src/access_keys/mode_container.rs` cite paths that do not exist at 14364e6c, so `--capture` aborts. Not fixed (out of scope); the Given_NavigationView inventory was written by hand with the blob id from `git rev-parse 2644c82a6f:<path>` and the test list from the file.

**Total deviations:** 2 auto-fixed blocking issues, 4 scope/tracker notes. **Impact:** no stubs; contract coverage of SplitView-hosted parts waits for 08-14.

## Known Stubs

None.

## Threat Flags

None. T-08-18 is mitigated: `on_item_clicked` invokes only items in MenuItems/FooterMenuItems or the settings sentinel, the settings item is compared by identity, and every event is raised with no class-data borrow held.

## Next Phase Readiness

- 08-16 adds top mode, overflow, keyboard traversal and the automation peers on top of these files, and owns the moved ScrollViewer/NavigationView rows.
- After 08-14 merges, extend NavigationView.json with the SplitView-hosted parts and HeaderGroup/PaneStateGroup/PaneOverlayGroup/PaneSeparatorStates.
- Pre-existing bad citations break `port-status --capture` (deviation 6).

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-19*

## Self-Check: PASSED

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 16
subsystem: controls
tags: [navigation-view, top-mode, overflow, menu-flyout, automation-peer, keyboard, focus, selection-follows-focus, ctrl-03, ctrl-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-15 NavigationView core (left modes, selection, settings item, presenter, TemplateSettings) and 08-11 MenuFlyout/MenuFlyoutItem/MenuFlyoutPresenter
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: automation peer base + pattern providers (07-01/07-15), ItemsRepeater (07-10/07-30), template-contract suite (07-02)
  - phase: 05-input-focus-gestures-and-popups
    provides: FocusManager, keyboard routing, pointer/window_input
provides:
  - NavigationView PaneDisplayMode Top: horizontal top pane, hidden pane toggle, top footer host, top header/custom/footer content hosts
  - top overflow: trailing MenuItems that do not fit move to an overflow collection rebuilt on size change; overflow menu is a MenuFlyout of 08-11 MenuFlyoutItems; invoking an overflow entry invokes the original item
  - NavigationViewAutomationPeer (Selection) and NavigationViewItemAutomationPeer (SelectionItem, ExpandCollapse when children, Invoke; class name/control type/level/position/size)
  - item keyboard traversal (Enter/Space invoke, Home/End, Up/Down left mode, Left/Right top mode), SelectionFollowsFocus, focus restoration to the pane toggle when the pane closes
  - 46 tests in crates/uno-element/tests/navigation_view.rs; Given_NavigationView.uno.cs inventory; no awaiting:08-16 rows remain
affects: [08-19, 08-21]

actuals:
  tokens: 26031
  tasks: 3
  commits: 3
plan_head_before: ab32b759e85cdf73b2a8a447db4414979080efea
plan_head_after: 9bf3801dd037f0fd1c23cbe57d7b1d877186a5ac

tech-stack:
  added: []
  patterns:
    - "Top-mode overflow keeps primary/overflow ItemCollections in NavigationViewData and recomputes only when the pointer-identity split changes, so it is safe to run from the ActualWidth property-changed callout during arrange"
    - "Overflow menu entries are MenuFlyoutItems carrying the original NavigationViewItem in Tag; the Click handler validates it against MenuItems (T-08-19) and calls on_item_clicked"
    - "Keyboard/focus handlers live on NavigationViewItem (installed in OnApplyTemplate and removed on re-template) and delegate to navigation_view helpers that walk sibling item lists"
    - "Automation peers follow the TabViewItemAutomationPeer shape: create_with_vtable from on_create_automation_peer, not listed in the activation vtable slice (07-10 rule)"

key-files:
  created:
    - crates/uno-element/src/navigation/navigation_view_automation_peer.rs
    - crates/uno-element/src/navigation/navigation_view_item_automation_peer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.uno.cs.json
  modified:
    - crates/uno-element/src/navigation/mod.rs
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/navigation/navigation_view_item.rs
    - crates/uno-element/tests/navigation_view.rs
    - crates/uno-theme-fluent/tests/template_contract.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json

key-decisions:
  - "Overflow menu is a MenuFlyout of MenuFlyoutItems (08-11), never a second menu implementation; the template's plain Flyout is replaced with a MenuFlyout on OnApplyTemplate"
  - "Overflow recompute excludes the selected item from removal (WinUI ShrinkTopNavigationSize) and keeps at least one primary item; it never recomputes on selection change, so selecting an overflow item leaves the overflow button visible (issue #23903)"
  - "NavigationViewItemAutomationPeer reports Invoke alongside SelectionItem and ExpandCollapse (plan CTRL-03 truth, same as TabViewItemAutomationPeer); WinUI's GetPatternCore omits Invoke per microsoft/microsoft-ui-xaml#2702 while still implementing IInvokeProvider"
  - "Peer vtables are not added to the navigation activation slice (07-10 rule: peers need an owner and are not activated by name); modules are declared in sorted order"
  - "Top-mode item widths are measured directly at infinite width rather than relying on a realized top repeater, so the split is deterministic during arrange"
  - "Focus restoration on pane close moves focus from a focused pane item to the pane toggle button (not in top mode)"

patterns-established:
  - "Top-mode split collections (top_primary/top_overflow) mirror WinUI's NavigationViewDataProvider primary/overflow split over the existing ItemCollection"

requirements-completed: [CTRL-03, CTRL-04]

coverage:
  - id: D1
    description: "NavigationView PaneDisplayMode Top lays out MenuItems horizontally, hides the pane toggle, and routes selection/ItemInvoked as in left mode"
    requirement: CTRL-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#top_mode_uses_top_pane_and_hides_the_toggle_button"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#top_mode_lays_out_menu_items_horizontally"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#top_mode_selects_and_invokes_items"
        status: pass
    human_judgment: false
  - id: D2
    description: "Overflow: items that do not fit move to a MenuFlyout built from MenuFlyoutItems, recomputed on size change; overflow entries invoke the original item and keep the button visible"
    requirement: CTRL-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#top_mode_overflow_moves_items_into_a_menu_flyout_and_recomputes_on_resize"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#top_mode_overflow_menu_item_invokes_the_original_item"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#when_top_nav_resize_selected_item_moves_to_overflow_does_not_throw"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#when_top_nav_select_overflow_item_overflow_button_remains"
        status: pass
    human_judgment: false
  - id: D3
    description: "NavigationView and NavigationViewItem automation peers report Selection, SelectionItem, ExpandCollapse and Invoke; item traversal, Enter/Space invoke, SelectionFollowsFocus and pane-close focus restoration work by keyboard"
    requirement: CTRL-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#navigation_view_peer_reports_selection_and_selected_container"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#navigation_view_item_peer_reports_selection_item_expand_collapse_and_invoke"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#navigation_view_item_keyboard_traverses_and_invokes_in_left_mode"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#navigation_view_item_keyboard_traverses_left_right_in_top_mode"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#selection_follows_focus_selects_the_focused_item"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#closing_the_pane_restores_focus_to_the_pane_toggle_button"
        status: pass
    human_judgment: false
  - id: D4
    description: "Ported Given_NavigationView (both files), Given_Button.When_NavigationViewButtonStyles and Given_ScrollViewer.When_Key_Press_Cannot_Scroll pass; Given_NavigationView.uno.cs inventory captured; no awaiting:08-16 rows remain"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#when_navigation_view_item_tapped_multiple_times_event_fires_each_time"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#when_navigation_view_item_menu_source_vector_changed"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#when_navigation_view_menu_items_clear"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#when_navigation_view_button_styles"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 08-16"
        status: pass
    human_judgment: false
  - id: D5
    description: "Fluent template contract and static gates stay green (template_contract, stub-gate, core-purity, clippy)"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#template_contracts_hold"
        status: pass
      - kind: other
        ref: "cargo xtask stub-gate && cargo xtask core-purity && cargo clippy -p uno-element -p uno-theme-fluent --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 1h 45m
completed: 2026-12-19
---

# Phase 8 Plan 16: NavigationView top mode, overflow, keyboard/focus and automation peers Summary

**NavigationView Top pane mode with a horizontal menu and a MenuFlyout-backed overflow split recomputed on resize, item keyboard traversal and SelectionFollowsFocus, pane-close focus restoration, and NavigationView/NavigationViewItem automation peers, with 46 navigation_view tests and no remaining awaiting:08-16 rows.**

## Performance

- **Duration:** about 1h 45m
- **Completed:** 2026-12-19T20:59Z
- **Tasks:** 3
- **Files modified:** 11 (3 created, 8 modified)

## Accomplishments

- **Top mode** (`navigation_view.rs`): `PaneDisplayMode = Top` shows `TopNavMenuItemsHost`/`TopFooterMenuItemsHost`, hides the pane toggle (`UpdatePaneToggleButtonVisibility`), swaps pane header/custom/footer into the `*OnTopPane` hosts, and keeps selection/ItemInvoked identical to left mode.
- **Overflow**: `recompute_top_navigation_overflow` measures each MenuItem at infinite width and moves trailing items that exceed `ActualWidth - overflow button width` into `top_overflow` (selected item and at least one item stay primary). The overflow button's `MenuFlyout` is rebuilt from 08-11 `MenuFlyoutItem`s only when the split changes; a flyout item carries the original item in `Tag`, validates it against `MenuItems` and calls `on_item_clicked`.
- **Peers**: `NavigationViewAutomationPeer` (Selection pattern, selected container peer) and `NavigationViewItemAutomationPeer` (SelectionItem, ExpandCollapse when children, Invoke; name/class name/control type ListItem vs TabItem/level/position/size), wired via `on_create_automation_peer`.
- **Keyboard/focus**: item KeyDown handles Enter/Space invoke, Home/End, Up/Down in left mode, Left/Right in top mode, Down into an expanded item's children; GotFocus implements `SelectionFollowsFocus` (skipping overflow items and `SelectsOnInvoked = false`); closing the pane moves focus to the toggle button.
- **Tests/inventory**: 46 tests in `tests/navigation_view.rs`; `when_navigation_view_button_styles` ported into the Fluent contract suite; `Given_NavigationView.uno.cs.json` captured; `When_TopNav_*`, `When_NavigationViewButtonStyles` and `When_Key_Press_Cannot_Scroll` flipped to `ported`.

## Task Commits

1. **Task 1: Tracer — Top pane mode, horizontal menu and overflow through MenuFlyout** - `8980ba1` (feat)
2. **Task 2: NavigationView/NavigationViewItem automation peers, keyboard and focus** - `cadd7bf` (feat)
3. **Task 3: Remaining ported rows, overflow tests and inventory capture** - `9bf3801` (test)

## Files Created/Modified

- `crates/uno-element/src/navigation/navigation_view.rs` - Top mode, overflow split and flyout rebuild, keyboard/focus helpers, peer wiring
- `crates/uno-element/src/navigation/navigation_view_item.rs` - item KeyDown/GotFocus handlers, peer wiring
- `crates/uno-element/src/navigation/navigation_view_automation_peer.rs` - Selection peer (new)
- `crates/uno-element/src/navigation/navigation_view_item_automation_peer.rs` - SelectionItem/ExpandCollapse/Invoke peer (new)
- `crates/uno-element/src/navigation/mod.rs` - peer modules and exports
- `crates/uno-element/tests/navigation_view.rs` - 19 new tests (top mode, overflow, peers, keyboard/focus, ported rows)
- `crates/uno-theme-fluent/tests/template_contract.rs` - ported `When_NavigationViewButtonStyles`
- `tracking/upstream-tests/.../Given_NavigationView.uno.cs.json` - new inventory (new)
- `tracking/upstream-tests/.../Given_NavigationView.cs.json`, `Given_Button.cs.json`, `Given_ScrollViewer.cs.json` - dispositions

## Verification

| Gate | Result |
|------|--------|
| `cargo test -p uno-element --test navigation_view` | 46 passed |
| `cargo test -p uno-theme-fluent --test template_contract` | 10 passed |
| `cargo clippy -p uno-element -p uno-theme-fluent --all-targets -- -D warnings` | clean |
| `cargo xtask stub-gate` / `core-purity` | pass |
| `cargo xtask port-status --check` and `--check --closed-phase 08-16` | exit 0, no awaiting:08-16 rows |

Tests ran with `UNO_SKIA_LIB` pointing at the main checkout's cached `libSkiaSharp.dll`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `Given_ScrollViewer.When_Key_Press_Can_Scroll` / `Must_Scroll` need the Fluent pane's ScrollViewer**
- **Found during:** Task 3 (tracker)
- **Issue:** Both rows assert the real Fluent NavigationView template's `MenuItemsScrollViewer` scrolls a keyboard-focused item into view; the code-built test template has no ScrollViewer and 08-21 does not list `Given_ScrollViewer.cs.json`.
- **Fix:** Ported `When_Key_Press_Cannot_Scroll` (pure Down traversal); re-dispositioned the two scroll-into-view rows to `awaiting:08-21` with the reason. No awaiting:08-16 rows remain.
- **Files modified:** `tracking/upstream-tests/.../Given_ScrollViewer.cs.json`
- **Commit:** 9bf3801

**2. [Scope] Peer vtables not added to the navigation activation slice**
- **Issue:** The plan action says "register both sorted"; the codebase's 07-10 rule (tabs/buttons/dropdowns) keeps owner-bound peers out of `vtables()` so they are not activated by name.
- **Fix:** Declared both modules sorted in `navigation/mod.rs` and wired `on_create_automation_peer`; peers are created with `FrameworkElementAutomationPeer::create_with_vtable`.
- **Commit:** cadd7bf

**3. [Scope] `NavigationViewItemAutomationPeer` exposes the Invoke pattern**
- **Issue:** WinUI's `GetPatternCore` deliberately omits Invoke (microsoft/microsoft-ui-xaml#2702) while the peer implements `IInvokeProvider`; the plan truth asks for Invoke.
- **Fix:** `GetPatternCore` returns the peer for SelectionItem, Invoke, and ExpandCollapse (only with children), matching `TabViewItemAutomationPeer`'s precedent. Documented in the module header.
- **Commit:** cadd7bf

**4. [Scope] Test template gained top parts and a children repeater**
- **Issue:** The code-built NavigationView/Item templates in `tests/navigation_view.rs` predated top mode and nested children; `NavigationViewItemMenuItemsHost` was absent.
- **Fix:** Added `TopNavGrid`, `TopNavMenuItemsHost` (horizontal StackLayout), `TopNavOverflowButton`, `TopFooterMenuItemsHost`, the `*OnTopPane` ContentControls, and `NavigationViewItemMenuItemsHost` to the test templates.
- **Commit:** 8980ba1 / 9bf3801

**Total deviations:** 1 auto-fixed blocking, 3 scope notes. **Impact:** no stubs; two ScrollViewer scroll-into-view rows move to 08-21.

## Known Stubs

None.

## Threat Flags

None. T-08-19 is mitigated: overflow menu items are rebuilt outside callbacks, the split only updates when item identities change, the overflow click handler validates the tagged item against `MenuItems` and the item-base type before invoking, no class-data borrow is held across `ItemInvoked`/`SelectionChanged`/flyout callbacks, and the peers hold owners weakly through the base peer.

## Next Phase Readiness

- The catalog shell (08-19) can use NavigationView in top or left mode with overflow and keyboard-only operation.
- After 08-14's SplitView template parts are active, `NavigationView.json` can be extended with the SplitView-hosted parts.
- `When_Key_Press_Can_Scroll`/`Must_Scroll` wait on the real Fluent pane template's ScrollViewer (08-21).

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-19*

## Self-Check: PASSED

---
phase: 11-popup-event-and-lost-edit-fixes
plan: 12
status: complete
subsystem: ui
tags: [automation, accessibility, flyout, menu-flyout, context-flyout, xamlroot, namescope]
requires: [11-02, 11-04, 11-08, 11-09]
provides:
  - FlyoutPresenterAutomationPeer and MenuFlyoutPresenterAutomationPeer, created by their presenters
  - the Scroll pattern of every ItemsControl peer
  - namescope::name_of, the x:Name of an object that has no Name property
  - FlyoutBase.XamlRoot of a ContextFlyout before it opens
affects: [11-14]
actuals:
  tokens: 13665
  tasks: 3
  commits: 6
  plan_head_before: 4ae208fcd60f59ba2377fb27a20239dfc9eabe61
  plan_head_after: d8aa32173cdb63936dce74cbbd07e5ee4a593d19
tech-stack:
  added: []
  patterns: [a public peer whose constructor refuses an owner of another type]
key-files:
  created:
    - crates/uno-element/src/flyout_presenter_automation_peer.rs
    - crates/uno-element/src/menu_flyout_presenter_automation_peer.rs
    - crates/uno-element/tests/automation_popups.rs
  modified:
    - crates/uno-element/src/flyout_presenter.rs
    - crates/uno-element/src/menu_flyout_presenter.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/selectors/selector_automation_peer.rs
    - crates/uno-props/src/namescope/ (5 files)
    - crates/uno-theme-fluent/tests/flyout_pages.rs
    - tracking/deviations/08-11-menu-flyout.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json
key-decisions:
  - Invoke on the peer of a Flyout hides the flyout, as in Uno. WinUI offers the pattern but has no provider behind it.
  - The two peers are not registered for activation by name, like every other public peer that needs an owner.
  - The x:Name of a flyout is looked up in the namescope, because the port stores no name on a FlyoutBase.
requirements-completed: [CTRL-04, A11Y-02]
completed: 2026-12-27
---

# Phase 11 Plan 12: Peers of the flyout presenters Summary

**Assistive technology now finds an open `Flyout` as a pane and an open `MenuFlyout`, or a sub-menu, as a menu with its items. Both have the class name and the automation id of WinUI. A `ContextFlyout` knows its `XamlRoot` before it opens.**

## Commits

| Commit | What |
| --- | --- |
| `2331be58` | test: the peers of an open flyout and menu (red) |
| `7a57f2aa` | feat: `namescope::name_of` |
| `4be03355` | feat: Task 1, `FlyoutPresenterAutomationPeer` |
| `0b691e39` | feat: Task 2, `MenuFlyoutPresenterAutomationPeer` and the Scroll pattern |
| `0a1e8c75` | test: the XamlRoot of a ContextFlyout (red) |
| `d8aa3217` | fix: Task 3, the owner of a ContextFlyout |

## Which tests failed on the old code (D-04)

| Test | How it failed |
| --- | --- |
| an_open_flyout_is_a_pane_around_its_content | the popup's child was the peer of the content, type 78 and not 89 |
| invoke_hides_the_flyout | the flyout stayed open, because Invoke went to the button in it |
| the_automation_id_of_a_flyout_falls_back_to_its_name | the id was empty |
| an_open_menu_flyout_is_a_menu_with_its_items | the popup had 3 children and not 1 |
| a_menu_finds_its_items_by_name | the popup had 2 children and not 1 |
| a_sub_menu_is_a_menu_too_and_both_have_the_name_of_the_menu_flyout | the class was `MenuFlyoutSubItem` |
| after_a_light_dismiss_close_the_peer_is_out_of_the_tree_and_dies_with_the_flyout | the class was `Button` |
| a_fluent_menu_has_its_items_as_children_and_the_scroll_pattern | run with the new menu peer but without the Scroll change: no Scroll pattern |
| when_button_context_flyout_xaml_root (upstream row) | the XamlRoot was null |
| a_context_flyout_has_the_xaml_root_of_its_last_owner_only | the XamlRoot was null |

`a_peer_needs_an_owner` passed before too; it guards the registration decision. The two tests of `create` (`a_flyout_peer_is_for_a_flyout_presenter_only`, `a_menu_peer_is_for_a_menu_flyout_presenter_only`) came with the code, because the function did not exist. The ListView part of the Fluent test was added after the Scroll change and was not seen failing.

No existing test was changed.

## For the owner to know

**Invoke.** `FlyoutPresenterAutomationPeer::GetPatternCore` in WinUI returns the peer for the Invoke pattern, but the class has no `IInvokeProvider`, so a client cannot invoke it. Uno hides the flyout. The port does what Uno does, and reports `ElementNotAvailable` when the flyout is closed or gone.

**T-11-25, a peer after its popup closed.** The flyout keeps its presenter for the next open, as in WinUI. So the peer still answers while the flyout lives, but it is out of the tree and offscreen, and a menu's peer has no children. After the flyout is dropped every call returns `ElementNotAvailable`.

## Deviations from the plan

1. **No registration (plan premise wrong).** The plan wants the types registered as the other public peers are. Those are not registered: only the three base peers can be created by name (07-10). `activation.rs` and `automation/mod.rs` are unchanged. So the plan's behaviour "can be created by name with an owner" is not met as written: the types have `create(owner)`, which refuses an owner of another type with `InvalidArgument`, and activation by name reports `NotActivatable`, as for `ButtonAutomationPeer`.
2. **Five files in `uno-props/src/namescope/` (not in the plan).** WinUI stores a name on every object. A flyout here has no Name property, so the id fallback needs a lookup from the object to its name. It searches all live tables; this only runs when a client asks for the id of a presenter without one.
3. **`selectors/selector_automation_peer.rs` (not in the plan).** The items are now the menu's own children, so the `ScrollViewer` of the Fluent template is no longer in the tree. WinUI gives its scrolling as the Scroll pattern of the ItemsControl peer (`ItemsControlAutomationPeer_Partial.cpp:122-181`). This changes every ItemsControl peer; ListView and GridView had lost their ScrollViewer in the same way.

## What still differs from WinUI

- The children of a menu are the containers' own peers. `ItemAutomationPeer` and `EventsSource` are not ported for any items control. This is now item (6) of `08-11-menu-flyout.md`.
- An `ItemsControl` or `ListBox` still gives the peer of its ScrollViewer as a child, because the base peer has no `GetChildrenCore` of its own. Not changed here.
- `AutomationProperties.Name` set on the flyout itself is not used as the name of its peer (`FlyoutPresenter::GetPlainText`, `MenuFlyoutPresenter::GetPlainText`).
- When one flyout is the ContextFlyout of two elements, clearing the first one drops the owner. `Button.Flyout` does the same, as the plan asks.
- `namescope::name_of` finds nothing once the namescope that holds the flyout is gone. WinUI keeps the name on the object.
- The owner link has one more reader: `app_bar_button.rs`. A flyout that is both a `Button.Flyout` and a `ContextFlyout` has the owner that was set last.
- The default menu of a text control still has no XamlRoot before it opens; it is created on demand and no property change is raised. Read in the code, not tested.

## Commands

| Command | Result |
| --- | --- |
| `cargo test -p uno-props -p uno-element -p uno-theme-fluent` | 3604 passed, 0 failed, 1 ignored (122, 3265 and 217 passed) |
| of these: automation_popups, flyout_pages | 10 and 12 passed |
| `cargo test -p catalog --test catalog_a11y`, `--test popup_lifecycle` | 11 and 9 passed |
| `cargo test -p uno-xamlc --test created_controls` | 4 passed |
| `cargo clippy --all-targets -- -D warnings` for uno-props, uno-element, uno-theme-fluent | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 |

Not run: the workspace suite, clippy for the whole workspace (the plan asks for it; the executor's instructions limit it to the touched crates), the golden tests of the catalog, `port-status`, and a real screen reader. `Cargo.lock` is unchanged.

## Self-Check: PASSED

The three created files and the six commits exist, and the worktree is clean.

---
phase: 11-popup-event-and-lost-edit-fixes
plan: 09
status: complete
subsystem: testing
tags: [flyout, menu-flyout, tooltip, combobox, theming, visual-states, focus, find-name, upstream-tests]
requires: [11-01, 11-02, 11-04, 11-05]
provides:
  - 29 upstream rows of popups, flyouts, themes and FindName run with the Fluent templates
  - a visual state setter resolves its ThemeResource in the theme of the element that holds the groups
  - a closing light-dismiss popup gives the focus back to the element that had it
  - a flyout hides the flyouts opened from it before it closes itself
affects: [11-10, 11-11]
actuals:
  tokens: 22082
  tasks: 2
  commits: 8
  plan_head_before: a3a057aac2cd6f4a041fb6e6d34d0f61b0280833
  plan_head_after: fcaf0273c3efee02a794049b269077cbf307be6a
tech-stack:
  added: []
  patterns: [upstream pages loaded with XamlReader, view models as BindableObject]
key-files:
  created:
    - crates/uno-theme-fluent/tests/popup_theme_pages.rs
    - crates/uno-theme-fluent/tests/flyout_pages.rs
  modified:
    - crates/uno-xaml/tests/loader.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/flyout_base.rs
    - the six inventories of the plan
key-decisions:
  - A visual state setter is themed with the element that holds the visual state groups, as WinUI's setter is, and not with the element it writes to.
  - While a light-dismiss popup closes, a focused control that leaves with it does not hand the focus on; the popup gives it back.
  - The two Uno-only flyout rows stay excluded, and own tests cover the part of them that also holds here.
requirements-completed: [RES-05, TREE-08, CTRL-02]
completed: 2026-12-27
---

# Phase 11 Plan 09: Upstream popup rows Summary

**29 upstream rows that were excluded now run with the Fluent templates. They found four defects. Three are fixed. The fourth, `FlyoutBase.XamlRoot` of a closed `ContextFlyout`, needs `ui_element.rs`, which this plan may not edit, so its row stays excluded.**

## Commits

| Commit | What |
| --- | --- |
| `e89a78f3` | fix: a visual state setter resolves in the theme of its owner |
| `1c7bf263` | test: Task 1, the theme rows |
| `f35ddcae` | fix: a closing popup gives the focus back |
| `b3c7b4a9` | fix: a flyout hides its child flyouts first |
| `afd3bab4` | test: Task 2, the rows that need a page or a binding |
| `e14bbd30` | docs: the first version of this summary |
| `27252a54` | fix: the child loop skips the flyout itself and closed flyouts |
| `fcaf0273` | chore: `Given_FrameworkElement_ThemeResources.cs.json` in the order that `--capture` writes |

## Defects found

**1. Black text in a focused editable ComboBox in a dark app (fixed, `e89a78f3`).** The Focused state of `ComboBoxTextBoxStyle` sets `ContentElement.Foreground` and `ContentElement.RequestedTheme=Light`. The port resolved the Foreground setter in the theme of ContentElement, so it became the Light brush. In WinUI the setter holds the ThemeResource itself and is themed with the groups (`Setter.cpp:202-209`, `VisualStateSetterHelper.cpp:57-60`).

**2. Closing a flyout moved the focus to the first focusable element of the page (fixed, `f35ddcae`).** This happened when a control in the flyout had the focus, so with most flyouts. The control left the tree first and handed the focus on; the popup then saw the focus outside itself and did not restore it (`CPopup::Close`, `Popup.cpp:782-870`). Older tests did not show it, because their saved element was the first one on the page.

**3. `Closing` of a nested flyout came after its parent had closed (fixed, `b3c7b4a9`).** `HideImpl` hides the child flyout first (`FlyoutBase_partial.cpp:1207-1223`).

**4. `FlyoutBase.XamlRoot` is null for a `ContextFlyout` that never opened (NOT fixed).** Only `Button.Flyout` gives its flyout an owner (`button.rs`, `set_attached_owner`), and the flyout has no parent to follow either. The fix is the same call for `PROP_UIELEMENT_CONTEXTFLYOUT` in the property-changed function of `ui_element.rs`. The row can then be ported with this test:

```rust
#[test]
fn when_button_context_flyout_xaml_root() {
    let flyout = Flyout::create();
    let button = button("Asd");
    set(&button, PROP_UIELEMENT_CONTEXTFLYOUT, Value::Object(flyout.clone()));
    let _host = window(&button);
    let expected = UIElement::xaml_root(&button);
    assert!(expected.is_some(), "the button is in the window");
    assert!(FlyoutBase::xaml_root(&flyout) == expected);
}
```

It fits `flyout_pages.rs` as it is. It was run and fails on the last line.

Two differences from WinUI were seen and left alone:

- `FindName` does not find a resource by its `x:Name` until something else has looked the resource up, because dictionary entries are built lazily. WinUI does not defer resources with an `x:Name` (`ResourceDictionaryCustomRuntimeData.cpp:67-69`). Only the first half was run: `FindName` on the page returned nothing. `when_placement_target_binding` therefore takes the menu from `Page.Resources`.
- `Closed` is raised while the flyout closes. In WinUI it comes from the Unloaded event of the presenter, when all nested flyouts are closed already.

## Rows

| Upstream file | Newly ported | Still excluded |
| --- | --- | --- |
| Given_ElementTheme.cs | 12 | 3 |
| Given_FrameworkElement_ThemeResources.cs | 2 | 0 |
| Given_Flyout.cs | 7 | 9 |
| Given_MenuFlyout.cs | 5 | 3 |
| Given_ToolTip.cs | 1 | 16 |
| Given_FindName.cs | 2 | 0 |

Three of the ported rows are not in the plan. Their reasons were stale: `When_ComboBox_Theme_Changed_After_First_Open`, `When_Page_Theme_Changes_TextBox_Focused_BorderBrush_Updates` and `When_Shared_ContextFlyout_Opened_In_Second_Window`.

Rows with a new reason:

| Row | Reason |
| --- | --- |
| When_Button_ContextFlyout_XamlRoot | defect 4 |
| When_Open_In_GotFocus | Uno-only. Its last step needs `IsOpen` to stay true until `Closed`. WinUI and this port read it from the popup (`FlyoutBase_partial.cpp:3989-3999`). The rest is in `a_flyout_opened_in_got_focus_takes_the_focus_and_gives_it_back` |
| When_Opening_And_Closing_Nested_Flyouts | Uno-only. It expects repeated `Closing` events that differ between Uno's own platforms. The shared part is in `hiding_a_flyout_first_hides_the_flyouts_opened_from_it` |
| When_SplitButton_Flyout_XamlRoot | still waits for SplitButton only |

The other 27 rows were read again and keep their reasons. They need MenuBar, RichTextBlock, the keyboard accelerator tooltip, a mobile or back-button host or the UWP styles, use APIs that only Uno has, or are ignored upstream. They were read, not run: what they test does not exist here.

## Do the tests fail on the old code (D-04)

| Code taken out | Failed | Passed |
| --- | --- | --- |
| only `popup::forward_requested_theme`, made to do nothing | 10 of the 12 planned rows | `When_Flyout_Opened_From_Dark_Region_Has_Dark_Theme`, `When_Nested_Theme_Boundary_Flyout_Gets_Nearest_Theme` |
| all of 11-04 (`73649c37..b918cec8` in the three `src` folders) | 4 of the 12: the MenuFlyout item under a dark app, the first-open flash, items after a theme change, and PointerOver during a theme change | the other 8 |
| `e89a78f3` | the 4 editable ComboBox rows | the other 16 tests of the file |
| the two fixes in `f35ddcae` and `b3c7b4a9` | the focus went to the other button; `closing2` to `closing5` came with fewer open popups | the rest of `flyout_pages.rs` |

Without all of 11-04, six more rows pass than without the forwarding alone. They read the theme of the flyout's content, as upstream does, and before 11-04 the page wrote its own theme over open flyout content (see 11-04-SUMMARY.md, Accomplishments). The two rows in the first line pass both times, so they do not guard the forwarding; `popup_theme.rs` of 11-04 does.

Defects 2 and 3 are guarded only by the two own tests of `flyout_pages.rs`, because the upstream rows that show them stay excluded.

## Deviations from the plan

1. **Product code changed (Rule 1).** Five source files for defects 1 to 3, none of them on the forbidden list. `set_theme_resource_animated` has one more parameter, the owner; its only caller is the visual state manager.
2. **`Flyout_ToggleMenu_IsEnabled.xaml` uses `{Binding}` for `{x:Bind ViewModel.…}`.** The runtime loader refuses the original with `<string>:8:25: unknown markup extension 'x:Bind'`.
3. **The FindName rows load markup.** Upstream builds the tree in code, where Uno's `FindName` looks into flyouts. Here, as in WinUI, a name belongs to the page that declares it. The code-built form was run once for the ContextFlyout: `FindName` returns nothing.
4. **The "without theme walk" row does not clear the themes of the elements.** Upstream does that with an internal call. Here the system settings are dark before the page exists.

5. **The second-window row runs the windows one after the other.** The first headless window cannot run any more once the second exists, because the dispatcher is then that of the second.

No existing test changed its assertions. `loader.rs` got a header for port-status and a small helper.

## Commands

| Command | Result |
| --- | --- |
| `cargo test -p uno-theme-fluent` | 214 passed, 0 failed (popup_theme_pages 20, flyout_pages 9) |
| `cargo test -p uno-xaml` | 234 passed, 0 failed (loader 26) |
| `cargo test -p uno-element` | 3214 passed, 0 failed, 1 ignored as before |
| `cargo test -p uno-styling`, `-p uno-xamlc`, `-p uno-host-headless` | 113, 320 and 32 passed, 0 failed |
| `cargo test -p catalog` with goldens_catalog, catalog_pages, catalog_focus, catalog_a11y, popup_lifecycle, progress_ring_bounds | 14, 26, 7, 11, 9 and 2 passed; no golden changed |
| the same with `--features compiled`: compiled_popups, popup_lifecycle, compiled_theme_flip | 4, 9 and 2 passed |
| `cargo clippy --all-targets -- -D warnings` for uno-element, uno-styling, uno-theme-fluent, uno-xaml | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | no findings |
| the two `grep` checks of the plan | 0 and 0 |
| `cargo xtask port-status --check --test-log <log of five crates>` | exit 1, 544 violations, none in a test file of this plan. All are "is not passing" for tests that the log does not contain |
| `cargo xtask port-status --capture` | the headers parse. It changed 53 inventories. The one of this plan, `Given_FrameworkElement_ThemeResources.cs.json`, only got its names sorted and was kept; the other 52 were restored |
| `cargo build -p hello` | builds |

**Not run:** the whole workspace suite, the catalog tests that use a real window or browser, and `compiled_reachability`, `golden_sidecars` and the compiled configuration of the other catalog tests.

## For later plans

- Defect 4 needs one change in `ui_element.rs`.
- Focus after closing a flyout has changed. A test that expected the first element of the page after a close was checking the defect.
- `ContentDialog` restores the focus with code of its own. It was not checked for defect 2.
- The brace counter of port-status also counts braces inside strings. A test body with an unbalanced `{` in a string is reported as "asserts nothing".

## Self-Check: PASSED

The two new test files exist, the commits are ancestors of HEAD, `Cargo.lock` is unchanged, and the worktree is clean after the commit of this file.

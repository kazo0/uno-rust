---
phase: quick-261227-vgd
plan: 01
subsystem: uno-element
tags: [virtualizing-stack-panel, list-box, page-background, combo-box, LAYT-03, CTRL-01, CTRL-02]
requires: [quick-261227-pyl]
provides:
  - "A list without a height limit is as large as its items and is drawn"
  - "A Page paints its Background"
  - "A closed editable ComboBox shows its value once"
affects: [uno-theme-fluent, catalog]
tech-stack:
  added: []
  patterns:
    - "Panel and Page fill their box through one function, paint_background in panel.rs"
key-files:
  created:
    - apps/catalog/tests/page_layout.rs
    - tracking/deviations/261227-vgd-page-background.md
    - tracking/deviations/261227-vgd-editable-combo-box.md
  modified:
    - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
    - crates/uno-element/src/page.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/brush_paint.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/tests/virtualizing_stack_panel.rs
    - crates/uno-element/tests/brushes.rs
    - crates/uno-theme-fluent/tests/lists_fluent.rs
    - crates/uno-theme-fluent/tests/text_input_fluent.rs
key-decisions:
  - "The offset of a virtualizing panel is limited in WinUI's order; the infinite viewport stays, as in WinUI"
  - "Only Page paints its Background, from the first record, and it is not hit there"
  - "The ComboBox sets MinWidth and MinHeight of its text box to 0, because the built-in TextBox style of the port is the Fluent one"
requirements-completed: []
actuals:
  tokens: 8153
  tasks: 3
  commits: 6
plan_head_before: a8f550be3e0d2106d1e02eb8320f060ad17e917a
plan_head_after: 95d51d8790394d621dd07318116a056b78977d4d
completed: 2026-12-27
status: complete
---

# Quick 261227-vgd: Audit blockers in layout and painting Summary

N1, N2 and N7 of the second milestone audit no longer reproduce: a ListBox in a StackPanel or an Auto
row has the size of its items, a Page paints its Background, and a closed editable ComboBox shows its
value once.

All checks ran on `95d51d8790394d621dd07318116a056b78977d4d`. The commit of this file is the only
later one. STATE.md, ROADMAP.md and REQUIREMENTS.md are not changed.

## What changed

- **N1.** `oriented_virtualizing_panel.rs`: two lines and their comment. The offset is first limited to
  the extent minus the viewport, and last to 0.
- **N2.** `panel.rs` has `paint_background`, which Panel and Page call. `page.rs` has a `record` hook,
  and `brush_paint.rs` knows Control.Background of a Page, so a new or changed brush repaints it.
- **N7.** `combo_box.rs` sets the minimum size of its text box to 0 when it takes the part.
  `update_editable_text_box` has the parameter `select_text`, as in WinUI, and the setup passes false.

## Commits

| Commit | Content |
|---|---|
| f1ceeccc | failing tests for lists without a height limit |
| a3dd78e8 | fix N1 |
| 703fdb50 | failing tests for the background of a Page |
| 1d35245f | fix N2, with its deviation record |
| d2c2483a | failing test for the closed editable ComboBox |
| 95d51d87 | fix N7, with its deviation record |

## The failing tests before the fixes

| Test | Message |
|---|---|
| `unlimited_space_gives_the_size_of_the_items` | left `[(inf, 0.0, 0.0), (inf, 0.0, 0.0)]`, right `[(90.0, 0.0, 0.0), (120.0, 0.0, 0.0)]` |
| `a_list_box_in_a_stack_panel_is_drawn` | the list is as high as its items: left `(NaN, inf)`, right `(0.0, 123.0)` |
| `a_list_box_in_an_auto_row_leaves_the_rest_to_the_star_row` | the list is as high as its items: left `inf`, right `123.0` |
| `a_page_paints_its_background` | the first frame: expected `[255, 0, 0, 255]`, got `[0, 0, 0, 0]` |
| `the_lists_page_with_a_free_list_and_a_background`, loader and compiled | left `(inf, 123.0, [0, 0, 0, 0])`, right `(123.0, 123.0, [255, 0, 0, 255])` |
| `a_closed_editable_combo_box_shows_its_value_once` | the text box of the closed ComboBox: left `(64.0, 32.0)`, right `(0.0, 0.0)` |
| the same, with only the size fixed | the setup selects nothing: left `"Two"`, right `""` |

`only_a_page_paints_its_background` is a guard and passed before too. So is the hit test assertion, but
the Page test stopped before it, so it was not seen to pass with the old code. The offsets in the first test were 0 before the fix as well; the size is what failed there. The heights of
the ComboBox (32 closed, 33 with the text box shown) were measured with the old code and are the same.

## Checks

| Check | Result |
|---|---|
| `uno-element`, all tests | 3396 passed, 0 failed, 1 ignored (an older doc example in `control_template.rs`) |
| `uno-theme-fluent`, loader / compiled | 400 / 406 passed, 0 failed |
| `catalog`, 8 suites, loader | 81 passed, 0 failed |
| `catalog`, 7 suites, compiled | 44 passed, 0 failed |
| goldens of `uno-host-headless` / `hello` | 9 / 2 passed |
| `uno-xamlc` `created_controls` | 4 passed |
| clippy, workspace / compiled features | no warning |
| `stub-gate`, `skia-gate`, `core-purity`, `xaml-check` | passed |
| `cargo xtask size` | 6902272 bytes, budget 7119974, 217702 below it |
| files of other tasks, goldens, budgets (range from a8f550be) | none touched |

No golden moved. The browser goldens were not run.

## Deviations from Plan

None in the code. The range check started at a8f550be instead of 3619d042, as the orchestrator said.

## Open points for the owner

- `SingleSelectionFollowsFocus` of ListBox and ListViewBase is false by default in the port and true in
  WinUI (`DefaultValues.cpp` 54-62). The arrow keys move the focus and not the selection. The default
  belongs in the API model.
- The TextBox of the port draws its selection also without focus. Uno draws it only with focus. The text
  box of a closed ComboBox is hidden now, so it does not show there. A TextBox on its own still does it.
- The built-in TextBox style of the port is the Fluent one, because `generic.xaml` is not vendored. A
  TextBox with an explicit style that sets no minimum keeps 64 by 32; in WinUI it has no minimum.
  Changing that touches every such TextBox and may move goldens.
- CI runs `page_layout` only with the loader, not with `--features compiled` (audit N11).
- That WinUI starts the background of a Page at its layout offset is from reading the code. It was not
  seen in a running WinUI.

## Self-Check: PASSED

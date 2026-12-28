---
phase: quick-261227-vgd
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
  - crates/uno-element/src/page.rs
  - crates/uno-element/src/panel.rs
  - crates/uno-element/src/brush_paint.rs
  - crates/uno-element/src/dropdowns/combo_box.rs
  - crates/uno-element/tests/virtualizing_stack_panel.rs
  - crates/uno-element/tests/brushes.rs
  - crates/uno-theme-fluent/tests/lists_fluent.rs
  - crates/uno-theme-fluent/tests/text_input_fluent.rs
  - apps/catalog/tests/page_layout.rs
  - tracking/deviations/261227-vgd-page-background.md
  - tracking/deviations/261227-vgd-editable-combo-box.md
autonomous: true
requirements: [LAYT-03, CTRL-01, CTRL-02]

estimate:
  tokens: 90000
  raw_tokens: 90000
  tasks: 3
  confidence: low

must_haves:
  truths:
    - "A ListBox in a StackPanel or in an Auto row is as large as its items, is drawn, and the element after it is placed directly behind it"
    - "The same holds for a horizontal VirtualizingStackPanel in a horizontal StackPanel, and a ListBox with a height limit behaves as before"
    - "A Page paints its Background over its own box, without its margin, and repaints when the brush is replaced, removed or changes its colour"
    - "A UserControl and a ContentControl with a Background still paint nothing themselves, and a Page with a Background is still not hit by the pointer"
    - "A closed editable ComboBox shows its value once and without a selection; after a click it shows the text box, and after the focus leaves it looks as before"
    - "Loader and compiled pages give the same result for the ListBox and the Page"
    - "No golden, reference, sidecar, policy, threshold or size budget changed"
  artifacts:
    - path: "crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs"
      provides: "the offset is limited in WinUI's order on both axes"
    - path: "crates/uno-element/src/panel.rs"
      provides: "one function that fills an element's box with a background brush, used by Panel and Page"
      contains: "fn paint_background"
    - path: "crates/uno-element/src/page.rs"
      provides: "the record hook of Page"
      contains: "record: Some(page_record)"
    - path: "crates/uno-element/src/dropdowns/combo_box.rs"
      provides: "an EditableText part that can really be 0 by 0, and a setup that selects nothing"
      contains: "select_text"
    - path: "apps/catalog/tests/page_layout.rs"
      provides: "the ListBox and Page check on a loader page and on a compiled page"
    - path: "tracking/deviations/261227-vgd-page-background.md"
      provides: "what differs from WinUI for the background of a Page"
    - path: "tracking/deviations/261227-vgd-editable-combo-box.md"
      provides: "what differs from WinUI for the size of the EditableText part"
  key_links:
    - from: "crates/uno-element/src/page.rs"
      to: "crates/uno-element/src/panel.rs"
      via: "page_record calls paint_background with Control.Background"
      pattern: "paint_background"
    - from: "crates/uno-element/src/brush_paint.rs"
      to: "crates/uno-element/src/page.rs"
      via: "brush_properties names Control.Background for a Page, so a new or changed brush repaints it"
      pattern: "TYPE_PAGE"
    - from: "crates/uno-element/src/dropdowns/combo_box.rs"
      to: "crates/uno-theme-fluent/corpus/Resources/Priority02/TextBox_themeresources.xaml"
      via: "the local minimum of 0 wins over the built-in Fluent minimum of 64 by 32"
      pattern: "PROP_FRAMEWORKELEMENT_MINWIDTH"
---

<objective>
Fix the defects N1, N2 and N7 of the second milestone audit, as WinUI does it.

- N1: a ListBox, or any VirtualizingStackPanel, that gets unlimited space has infinite size and is not drawn.
- N2: the Background of a Page is never painted.
- N7: a closed editable ComboBox shows its value twice, the second time as selected text.

Purpose: these are common app layouts. N1 and N2 block the milestone.
Output: five small source changes, tests that failed before them, two deviation records.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/v1.0-MILESTONE-AUDIT.md
@.claude/CLAUDE.md
@tracking/deviations/README.md

Line numbers of the port are those at 3619d042.

## Reproduced at 3619d042

Fluent theme, headless host. "After" was measured in a copy of the repository with the changes of this plan.

| Case | Before | After |
|---|---|---|
| ListBox with 1, 3, 60 items in a vertical StackPanel, window 300 wide | height inf; the next Button at NaN, inf | height 41, 123, 2460; the Button at that y |
| ListBox with a horizontal VirtualizingStackPanel, 1, 3, 60 items, in a horizontal StackPanel | width inf | width 36, 108, 2560 |
| The same horizontal ListBox in a vertical StackPanel | size right, but VerticalOffset is -inf | VerticalOffset 0 |
| ListBox in an Auto row | height inf | as large as its items |
| ListBox with MaxHeight 200, or in a star row | right | the same |
| Page, Background Red, Margin 20 | nothing painted | red in its box from the first frame, margin clear |
| ComboBox, IsEditable, SelectedIndex 1, Width 200, closed | EditableText 64 by 32 at x 88, over the ContentPresenter; "Two" is selected in it | EditableText 0 by 0, nothing selected |
| The same after a click, then after the focus left | the picture differs from the first one | equal to the first one, pixel by pixel |

## Root cause

| | Port | Upstream |
|---|---|---|
| N1 | `virtualization/oriented_virtualizing_panel.rs` 922-923 limits the offset with `max(0)` first and `min(extent - viewport)` second. With unlimited space the viewport is infinite, so the offset becomes -inf. The next measure takes the fraction of it (818 ff.), which is NaN, and the desired size becomes infinite. | `OrientedVirtualizingPanel_Partial.cpp` 1235-1237: `MAX(0, MIN(offset, extent - viewport))`. WinUI also publishes an infinite viewport, but its offset is 0. |
| N2 | `page.rs` 85 `PAGE_VTABLE` has no `record` hook, and `brush_paint.rs` 234 `brush_properties` does not know Page. | `Page_Partial.cpp` 532-533 allows it for Page only. `core/hw/BaseContentRenderer.cpp` 1232-1270 fills the actual size, without border or corners. Uno: `Page.cs` makes a BorderVisual. |
| N7, second copy | WinUI hides the TextBox `EditableText` by Width = 0 and Height = 0, not by Visibility, and so does the port (`combo_box.rs` 476-478, 1586-1611). But a minimum size wins over Width and Height. The Fluent TextBox style sets MinWidth 64 and MinHeight 32 (`corpus/Resources/Priority02/TextBox_themeresources.xaml` 193-194), and the port uses that style as the built-in style. | `ComboBox_Partial.cpp` 329-335, 2239-2243, 2392-2398. `ComboBoxTextBoxStyle` sets only a Template. The built-in TextBox style of WinUI (`dxaml/themes/generic.xaml` 21358-21376) sets no minimum on the control. So the minimum is 0. |
| N7, selected | `update_editable_mode` 475 selects all of the text that it puts in the box. | `ComboBox_Partial.cpp` 327: `UpdateEditableTextBox(item, false /*selectText*/, false /*selectAll*/)`. |

Read upstream with `git -C X:/src/microsoft-ui-xaml show 14364e6c:<path>` (ComboBox, Page and the panel are in `src/dxaml/xcp/dxaml/lib/`) and `git -C X:/src/uno show 2644c82a6f:<path>`.

## Decisions

1. **N1: swap the order on both lines, nothing else.** A search for the same pattern found no other panel with it. `flyout_base.rs` 921-922 is safe, because its upper limit is never negative. `scroll_viewer.rs` 908 has the right order already. Do not touch them. The infinite viewport stays, as in WinUI.
2. **N2: one shared function.** The part of `panel_record` (131-170) that fills the box moves into `pub(crate) fn paint_background(element, property, session, factory)` in `panel.rs`. Panel and Page both call it. No trait, no new module.
3. **N2: Page only.** Not UserControl, not ContentControl. No `hit_test_local` for Page: WinUI does not hit a Page through its Background (`core/core/elements/uielement.cpp` 14326-14350), and Uno returns false.
4. **N2: from the first record.** WinUI sets its flag in OnLoaded. The port paints without waiting. The first frame shows the background either way. Recorded as a deviation.
5. **N7: the ComboBox sets MinWidth and MinHeight of its part to 0**, once, when it takes the part. This gives the part the value it has in WinUI. The real difference is in the style registry: the built-in TextBox style of the port is the Fluent one, because `generic.xaml` is not vendored. Changing that would touch every TextBox with a style of its own, and the goldens. It is recorded, and it is a question for the owner.
6. **N7: port both parameters of `UpdateEditableTextBox`.** `update_editable_text_box` gets `select_text` before `select_all`, as in WinUI (1512-1555). The setup passes false, false. All other callers pass true and keep their second value. Do not add a call that clears the selection: it could remove one that the user made.

## Facts

- When SelectedItem changes while the mode is on, WinUI selects all of the text in the hidden box (1345). The port does too. This stays.
- The TextBox of the port draws its selection also without focus (`text_editing/text_box.rs`, `sync_ui`). Uno draws it only with focus. That file belongs to quick task 261227-vgp. After this plan the box is hidden, so it does not show here. Leave it and name it in the SUMMARY.
- A search of Uno's runtime tests found none for N1 or N2 to port. The tests that name a page background check the value of the brush, not what is painted. Uno's IsEditable tests (`Given_ComboBox.cs` 85-126) check only the Visibility of EditableText, which stays as it is.
- `SingleSelectionFollowsFocus` of ListBox and ListViewBase is false by default in the port, but true in WinUI (`core/core/elements/DefaultValues.cpp` 54-62). So the arrow keys move the focus and not the selection, also in a list with a height limit. This is a separate defect. Its default belongs in the API model, a file of 261227-vgf. Do not fix it here, do not test the selection with keys, and name it in the SUMMARY.
- `cargo test --workspace` in CI runs the new catalog test with the loader. CI does not run it with `--features compiled` (audit N11). The CI file is not in this plan.

## Goldens

No catalog page has an editable ComboBox or a Page with a Background, and the ListBox on the Lists page has Height 140. So no golden should move. With these fixes in the copy, `goldens_catalog` passed in the loader and the compiled build, and so did the goldens of `uno-host-headless` and `hello`, all tests of `uno-element` and `uno-theme-fluent` (loader and compiled), the catalog suites `catalog_pages`, `catalog_a11y`, `catalog_focus` and `catalog_live_win32`, and both clippy runs. `hello.exe` (dist) had 6902784 bytes; the budget is 7119974. The browser goldens were not run; they use the same code.

If one moves, these are the likely ones: `catalog-lists-*`, `catalog-dropdowns-*`, `catalog-flyoutsdialogs-*`. Then stop that part, leave the golden as it is, and report the picture difference for the owner's approval.

## Rules for this work

Set `export PATH="$HOME/.cargo/bin:$PATH" UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`.

- Write the test first, see it fail for the reason in the table, keep the message for the SUMMARY, then fix.
- No golden, reference, sidecar, policy, threshold or size budget may change to make a check pass. If one fails, stop and report.
- Present tests keep their expectations. If one contradicts WinUI's code, stop and report.
- Two quick tasks run at the same time. Stay out of their files: 261227-vgf has `api/model/uno-api.json`, `crates/uno-xaml`, `crates/uno-xamlc` and the menu items of NavigationViewItem; 261227-vgp has `crates/uno-element/src/text_editing/` and CommandBarFlyout.
- Do not edit `.planning/STATE.md`, `.planning/ROADMAP.md` or `.planning/REQUIREMENTS.md`. The orchestrator does that.
- Never run `cargo fmt`, `git stash`, `baseline/run.ps1`, `tools/wasm/publish-baseline.ps1`, or `cargo xtask port-status` without `--test-log`. Never print the whole environment.
- Cargo locks its target directory. To run slow commands side by side, build once with `--no-run` and then start the test programs in parallel, or give each command its own CARGO_TARGET_DIR. `cargo xtask size` looks only in `target/`, so run it without CARGO_TARGET_DIR.
- No new dependency. Follow the binary-size rules in `.claude/CLAUDE.md`.
- Commit each task with a message like `fix(261227-vgd): ...` or `test(261227-vgd): ...` that ends with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`. The last check of Task 3 finds the commits by `(261227-vgd)`. Do not push.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: A list without a height limit is as large as its items (N1)</name>
  <files>crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs, crates/uno-element/tests/virtualizing_stack_panel.rs, crates/uno-theme-fluent/tests/lists_fluent.rs</files>
  <read_first>
    - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs, 815-930
    - crates/uno-element/tests/virtualizing_stack_panel.rs, 80-160 and 436-470 (helpers and the horizontal test)
    - crates/uno-theme-fluent/tests/lists_fluent.rs, 1-60 (`window`, `pixel`)
    - upstream OrientedVirtualizingPanel_Partial.cpp, 1138-1266
  </read_first>
  <behavior>
    - virtualizing_stack_panel.rs, `unlimited_space_gives_the_size_of_the_items`: a scroll viewer with an ItemsControl of 3 items sits in a StackPanel, once vertical and once horizontal along the same axis as the VirtualizingStackPanel. The scroll viewer has no size along that axis (pass NaN to the `scroll_viewer` helper); else the panel gets a limit and the test proves nothing. The horizontal case uses `sized_item_template` and the scroll modes of `horizontal_orientation_scrolls_logically_along_x`. The size of the panel along the axis is finite and is the sum of its items: 90 high, 120 wide. At 3619d042 both are infinite. The offset of the panel is 0 on both axes.
    - lists_fluent.rs, `a_list_box_in_a_stack_panel_is_drawn`: a ListBox with 3 items and a Button after it in a StackPanel. The height of the ListBox is finite and is the sum of its item heights; the Button starts where the ListBox ends; with SelectedIndex 0 the first item has painted pixels.
    - lists_fluent.rs, the same ListBox in a Grid with an Auto row above a star row: finite height, and the star row gets the rest.
    - The present tests with a limited height give the same numbers as before.
  </behavior>
  <action>Write the tests and see them fail with an infinite size. Then change the two lines under "Coerce the viewport offset" in `update_logical_scroll_data`, per decision 1: take the smaller of offset and extent minus viewport first, and the larger of that and 0 last. Do it for x and for y. Name the upstream lines 1235-1237 in the comment, and say that extent minus an infinite viewport is negative. Change nothing else in the panel: no check for an infinite viewport, no check for NaN. Commit test and fix.</action>
  <verify>
    <automated>cargo test -p uno-element --test virtualizing_stack_panel --test virtualizing_panels --test selectors --test scroll_viewer</automated>
    <automated>cargo test -p uno-theme-fluent --test lists_fluent</automated>
  </verify>
  <done>The new tests failed before the change with an infinite size and pass after it. Both orientations are covered. The diff of the source file is the two lines and their comment.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: A Page paints its Background, in loader and compiled pages (N2)</name>
  <files>crates/uno-element/src/page.rs, crates/uno-element/src/panel.rs, crates/uno-element/src/brush_paint.rs, crates/uno-element/tests/brushes.rs, apps/catalog/tests/page_layout.rs, tracking/deviations/261227-vgd-page-background.md</files>
  <read_first>
    - crates/uno-element/src/page.rs, 1-100
    - crates/uno-element/src/panel.rs, 128-172
    - crates/uno-element/src/brush_paint.rs, 230-256
    - crates/uno-element/tests/brushes.rs, 1-200 (`render`, `render_root`, `pixel`, `solid`, `set_color`)
    - apps/catalog/tests/top_navigation.rs, 1-60 (how a test loads a catalog page in both builds)
    - upstream core/hw/BaseContentRenderer.cpp, 1232-1270
  </read_first>
  <behavior>
    - brushes.rs, `a_page_paints_its_background`: a Page with a red Background and Margin 20 in a window. The first frame is red in the corners of its box and clear in the margin.
    - The same test goes on: a new colour of the same brush, no brush, and another brush each show in the next frame.
    - brushes.rs, `only_a_page_paints_its_background`: a UserControl and a ContentControl without a template, with a red Background, stay clear.
    - brushes.rs, in the first test: `hit_test_point` at a point of the empty red area does not return the Page. This is a guard; it passes before the change too.
    - page_layout.rs, `the_lists_page_with_a_free_list_and_a_background`: load the catalog page Lists as `top_navigation.rs` does, window 900 by 700. Set Height of `SampleListBox` to NaN and Background of the page to red. The ListBox has the height of its three items (123 in the copy), and a point of the page outside its content is red. Assert that `Page::component` is there exactly when the feature `compiled` is on. The file gets a header with `Port of:` like `top_navigation.rs`.
  </behavior>
  <action>Write the tests and see the Page tests fail with a clear pixel. Then, per decisions 2 to 4: in `panel.rs` move the end of `panel_record`, from the rectangle to the fill, into `paint_background`, which takes the element, the property index, the session and the factory, and does nothing for an empty size. `panel_record` calls it with its own Background after the check for panels with a border. In `page.rs` add a `page_record` function that calls it with Control.Background, and name it as the `record` hook in `PAGE_VTABLE`. Cite Page_Partial.cpp 532-533 there. In `brush_properties` add a branch for TYPE_PAGE with Control.Background. Do not add a hit test hook, and do not change `USER_CONTROL_VTABLE`. Write the deviation record with two entries of kind behaviour: the port paints from the first record and does not wait for Loaded; and WinUI takes the start of the rectangle from the layout offset of the page (framework.cpp 2485), while the port, like Uno, fills the page's own box, which is by reading and was not seen in a running WinUI. Commit test and fix.</action>
  <verify>
    <automated>cargo test -p uno-element --test brushes --test panels_border --test panels_composition --test hit_test --test frame_navigation --test render_parity</automated>
    <automated>cargo test -p catalog --test page_layout && cargo test -p catalog --features compiled --test page_layout</automated>
  </verify>
  <done>The Page tests failed before the change with a clear pixel and pass after it, in the loader build and in the compiled build. Panels paint as before. The deviation record exists in the format of the README.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 3: A closed editable ComboBox shows its value once (N7), and all checks</name>
  <files>crates/uno-element/src/dropdowns/combo_box.rs, crates/uno-theme-fluent/tests/text_input_fluent.rs, tracking/deviations/261227-vgd-editable-combo-box.md</files>
  <read_first>
    - crates/uno-element/src/dropdowns/combo_box.rs, 456-500, 586-611, 1580-1615
    - crates/uno-theme-fluent/tests/text_input_fluent.rs, 80-115 and 400-520 (`render`, the two tests of the editable ComboBox)
    - upstream ComboBox_Partial.cpp, 315-335 and 1495-1555
    - tracking/deviations/08-09-combo-box-deviations.md
  </read_first>
  <behavior>
    - text_input_fluent.rs, `a_closed_editable_combo_box_shows_its_value_once`: a page with a Button and a ComboBox from XAML with IsEditable, SelectedIndex 1 and Width 200. After the load EditableText is Visible, 0 by 0, holds the text of the item and has an empty SelectedText. The ContentPresenter is visible.
    - The same test goes on: a click in the middle of the ComboBox does not open the list; EditableText is then as wide as the ComboBox. After the focus and the pointer left, EditableText is 0 by 0 again and the pixels equal those of the first frame.
    - The height of the ComboBox does not change through the fix: 32 closed without IsEditable, 33 with the text box shown.
    - A change of SelectedIndex after the load still selects all of the text in the hidden box, as in WinUI (1345).
  </behavior>
  <action>Write the test and see it fail with a size of 64 by 32 and with "Two" as SelectedText. Check both halves on their own: fix the size first and see that the assertion on SelectedText still fails. Then, per decision 5, set FrameworkElement.MinWidth and FrameworkElement.MinHeight of the part to 0 in `update_editable_mode`, where the part is taken for the first time (463), with a comment that names the built-in style of WinUI and why the port needs this. Per decision 6, give `update_editable_text_box` the parameter `select_text` before `select_all`; without it the function returns after it set the text; pass false and false in the setup and true in the five other calls. Write the deviation record with two entries of kind behaviour: a TextBoxStyle of the app that sets MinWidth or MinHeight has no effect on the part, while WinUI would honour it and show the box; and every TextBox with an explicit style that sets no minimum keeps 64 by 32, because the built-in style of the port is the Fluent one. Commit test and fix. Then run all commands below. Independent slow commands run side by side, as described in the rules. When a golden or the size check fails, stop, change no golden and no budget, and report.</action>
  <verify>
    <automated>cargo test -p uno-element --no-fail-fast</automated>
    <automated>cargo test -p uno-theme-fluent --no-fail-fast && cargo test -p uno-theme-fluent --features compiled --no-fail-fast</automated>
    <automated>cargo test -p catalog --test goldens_catalog --test catalog_pages --test catalog_a11y --test catalog_focus --test catalog_live_win32 --test popup_lifecycle --test top_navigation --test page_layout && cargo test -p catalog --features compiled --test goldens_catalog --test compiled_popups --test compiled_theme_flip --test compiled_reachability --test popup_lifecycle --test top_navigation --test page_layout</automated>
    <automated>cargo test -p uno-host-headless --tests -- golden && cargo test -p hello --test combined -- golden && cargo test -p uno-xamlc --test created_controls</automated>
    <automated>cargo clippy --workspace --all-targets -- -D warnings && cargo clippy -p uno-theme-fluent -p catalog --features uno-theme-fluent/compiled,catalog/compiled --all-targets -- -D warnings</automated>
    <automated>cargo xtask stub-gate && cargo xtask skia-gate && cargo xtask core-purity && cargo xtask xaml-check && cargo xtask size</automated>
    <automated>test -n "$(git log --grep='(261227-vgd)' --format=%h 3619d042..HEAD)" && test -z "$(git log --grep='(261227-vgd)' --format= --name-only 3619d042..HEAD -- '*.png' '*.toml' Cargo.lock api tests baseline tools .github crates/uno-xaml crates/uno-xamlc crates/uno-element/src/text_editing .planning/STATE.md .planning/ROADMAP.md .planning/REQUIREMENTS.md)"</automated>
  </verify>
  <done>The new test failed before the change, on the size and on the selection, and passes after it. All commands pass. No commit of this task touches a golden, a budget or a file of the parallel tasks. The deviation record exists.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| app XAML and code to the core | sizes, brushes, styles and items come from the app |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-vgd-01 | Denial of service | `update_logical_scroll_data`: an infinite or NaN offset spreads into the size of every parent | medium | mitigate | The offset is never below 0. Tests in Task 1 for both axes |
| T-vgd-02 | Denial of service | a list without a limit makes a container for every item | low | accept | WinUI does the same; an app limits the height to virtualize |
| T-vgd-03 | Spoofing | a painted Page takes the pointer from what lies behind it | low | mitigate | No hit test hook; an assertion in Task 2 |
| T-vgd-04 | Tampering | text typed or selected by the user is lost when the ComboBox sets up its part again | low | mitigate | The setup returns before the selection and does not clear it; `combo_box_editable` and `lost_edits` run |
| T-vgd-SC | Tampering | npm/pip/cargo installs | high | mitigate | No package is added; the last check of Task 3 fails when `Cargo.lock` or a `.toml` file changes |
</threat_model>

<verification>
- The new tests failed before each change with the results in the table. The SUMMARY holds the messages.
- All commands in the `<verify>` blocks pass.
- The commits of this task touch only the files in `files_modified` and the files of this quick task.
</verification>

<success_criteria>
- N1, N2 and N7 of the audit no longer reproduce.
- A loader page and a compiled page give the same result for N1 and N2.
- No golden, reference, sidecar, policy, threshold or size budget changed.
</success_criteria>

<output>
Create `.planning/quick/261227-vgd-fix-audit-blockers-in-layout-and-paintin/261227-vgd-SUMMARY.md` when done. It holds: the messages of the failing tests, the result of the golden and size checks, the open points for the owner (the default of SingleSelectionFollowsFocus; the TextBox draws its selection without focus; the built-in TextBox style is the Fluent one; CI does not run the compiled `page_layout` test), and "## Self-Check: PASSED" only when every check passed.
</output>

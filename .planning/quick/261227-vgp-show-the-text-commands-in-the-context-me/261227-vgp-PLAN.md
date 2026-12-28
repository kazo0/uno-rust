---
phase: quick-261227-vgp
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/uno-element/src/text_editing/text_command_bar_flyout.rs
  - crates/uno-element/src/text_editing/command_bar_flyout.rs
  - crates/uno-element/src/text_editing/mod.rs
  - crates/uno-element/src/text_editing/text_selection.rs
  - crates/uno-element/src/text_editing/text_box.rs
  - crates/uno-element/src/text_editing/password_box.rs
  - crates/uno-element/src/context_menu_processor.rs
  - crates/uno-element/src/flyout_show_options.rs
  - crates/uno-element/src/flyout_base.rs
  - crates/uno-element/tests/flyout.rs
  - crates/uno-element/tests/text_input.rs
  - crates/uno-element/tests/context_requested.rs
  - crates/uno-theme-fluent/tests/text_context_menu.rs
  - tracking/deviations/05-26-flyout-flow-direction-mirror.md
  - tracking/deviations/08-04-text-input-uno-source.md
  - tracking/deviations/08-06-text-command-bar-flyout.md
  - tracking/deviations/261227-vgp-text-context-menu.md
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AutoSuggestBox.cs.json
autonomous: true
requirements: [CTRL-02]

estimate:
  tokens: 150000
  raw_tokens: 150000
  tasks: 3
  confidence: low

must_haves:
  truths:
    - "A right-click on a TextBox shows the commands WinUI shows for its state, in WinUI's order: Cut, Copy, Paste, Undo, Redo, Select All; on a PasswordBox only Paste and Select All; on a selectable TextBlock only Copy and Select All"
    - "Every label and shortcut text is drawn in full, in light, dark and high contrast, left to right and right to left"
    - "The menu opens at the pointer; opened from the keyboard on a TextBox or PasswordBox it opens at the caret"
    - "A click, Enter or Space on a command in the list runs it, closes the menu and gives the focus back to the text control"
    - "With touch or pen, Cut, Copy and Paste are icon buttons in a row above the list; they run and leave the menu open. A hold or a pen barrel press keeps the selection"
    - "With no command to show, no menu stays open; a command that an app adds in Opening is shown"
    - "Undo and Redo work in a TextBox from the menu, from Ctrl+Z and Ctrl+Y, and from code, and CanUndo and CanRedo report them"
    - "A screen reader finds a menu with menu items, each with its name and help text"
    - "No golden, reference, policy, threshold or size budget changed"
  artifacts:
    - path: "crates/uno-element/src/text_editing/text_command_bar_flyout.rs"
      provides: "the command buttons, their two collections, the menu content, its keyboard and the execution"
      contains: "create_button"
    - path: "crates/uno-element/src/context_menu_processor.rs"
      provides: "the position of the menu: the pointer, or the caret for a keyboard request"
      contains: "context_menu_show_position"
    - path: "crates/uno-element/src/flyout_show_options.rs"
      provides: "Placement Auto on new options, as in WinUI's constructor"
    - path: "crates/uno-element/src/text_editing/text_box.rs"
      provides: "the undo history of the TextBox"
      contains: "clear_undo_redo_history"
    - path: "crates/uno-theme-fluent/tests/text_context_menu.rs"
      provides: "the behaviour tests with real input and the ported WinUI interaction tests, with the shipped theme"
    - path: "tracking/deviations/261227-vgp-text-context-menu.md"
      provides: "what still differs from WinUI"
  key_links:
    - from: "crates/uno-element/src/context_menu_processor.rs"
      to: "crates/uno-element/src/flyout_base.rs"
      via: "show_at_point passes the pointer or caret point to show_at_with_options"
      pattern: "show_at_with_options"
    - from: "crates/uno-element/src/text_editing/text_command_bar_flyout.rs"
      to: "crates/uno-element/src/text_editing/command_bar_flyout.rs"
      via: "update_buttons fills PrimaryCommands and SecondaryCommands, and the content shows exactly these collections"
      pattern: "secondary_commands"
    - from: "crates/uno-element/src/text_editing/text_command_bar_flyout.rs"
      to: "crates/uno-element/src/text_editing/text_box.rs"
      via: "execute runs Undo and Redo through TextCommand"
      pattern: "TextCommand::Undo"
---

<objective>
Make the context menu of TextBox, PasswordBox and TextBlock show and run the commands WinUI shows, at a proper size and position (finding N8 of `.planning/v1.0-MILESTONE-AUDIT.md`).

Purpose: today the menu of an input control is an empty box and that of a TextBlock is cut off. Users cannot cut, copy, paste or undo from it.
Output: real command buttons in the menu, four corrected placement faults, an undo history for the TextBox, tests with the shipped theme, updated records.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@.claude/CLAUDE.md
@tracking/deviations/README.md
@tracking/deviations/08-06-text-command-bar-flyout.md
@crates/uno-element/src/text_editing/text_command_bar_flyout.rs

Line numbers of the port are those at 3619d042.

Read upstream with `git -C X:/src/microsoft-ui-xaml show 14364e6c:<path>` and `git -C X:/src/uno show 2644c82a6f:<path>`. Short names used below:
- TCBF = `src/controls/dev/CommandBarFlyout/TextCommandBarFlyout.cpp`
- CBFCB = `src/controls/dev/CommandBarFlyout/CommandBarFlyoutCommandBar.cpp`
- FB = `src/dxaml/xcp/dxaml/lib/FlyoutBase_partial.cpp`
- Uno Input = `src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.Input.cs`

## Reproduced at 3619d042 (audit, Fluent theme, headless host, right click)

| Target | What is drawn |
|---|---|
| TextBox | an empty box, 96 x 34 |
| PasswordBox | an empty box, 96 x 34 |
| TextBlock | a box 104 x 77 with "Select a..." cut off |

## Root causes

| Port | What it does | Upstream |
|---|---|---|
| `text_command_bar_flyout.rs` 192-213 `update_buttons` | builds buttons only for a TextBlock (198); for every other target it sets the content to Null (200-201) | TCBF 148-320 |
| `text_command_bar_flyout.rs` 148-184 `buttons_for_target` | never offers Undo or Redo; 428 maps them to nothing | TCBF 322-510 |
| `text_command_bar_flyout.rs` 249-281 with `AppBarButton_themeresources.xaml` 134 | the buttons get the bar style with `Width` 68, so the text is cut off | `CommandBarFlyout_themeresources.xaml` 122, `Width` NaN |
| `context_menu_processor.rs` 291-297 | `is_text_edit` drops the pointer position of TextBox and PasswordBox | uielement.cpp 12527-12605 |
| `text_selection.rs` 547-565 | shows the menu of a TextBlock without the pointer position | uielement.cpp 12527-12605 |
| `flyout_show_options.rs` 33-35, 124-130 | a new options object reports the type default Top, never Auto, so every flyout shown at a point is forced to Top | FlyoutShowOptions_partial.cpp 16 |
| `text_command_bar_flyout.rs` 324-360 `default_flyout` | sets no Placement on the default flyouts | DependencyProperty.cpp 253 and 268, Common_themeresources.xaml 50-51 |
| `flyout_base.rs` 673-688 `perform_placement` | at a point, right to left, it gives the popup the right edge. The popup of the port is always left to right (deviation 05-26), so the flyout lands on the wrong side of the pointer | FB 3036, 3139-3153, 3616 |
| `text_editing/mod.rs` 95-101 and 150-171 | a touch press and a pen barrel press place the caret at once, so a hold loses the selection and Cut and Copy are never offered | TextBoxCore.pointers.cs 259-329: touch acts on release, a right-button press does nothing |
| `text_box.rs`, no code | has no undo history | Uno Input 60-77, 381-408, 1655-1830 |

A prototype outside the repository, with the menu content and the placement corrections, gave in all three themes:
- pointer at (512,77): the TextBox menu at x 512..696, y 77..221 with Cut, Copy, Paste and Select All, nothing cut off; the PasswordBox menu 184 x 78. Before the options correction the menu was above the pointer and centred on it.
- right to left: x 328..512. Before the correction it was 512..696.
- With it, all tests of `uno-element` and `uno-theme-fluent` passed, and of the catalog `goldens_catalog` (both feature sets), `catalog_a11y`, `catalog_focus`, `popup_lifecycle`, `top_navigation` and `compiled_popups`. No golden moved. **So the present tests do not cover the placement faults.**
- `created_controls` failed with an `ItemsControl` for the row and passed with the `StackPanel` of decision 5.
- Copy by click in the row ran and closed the menu. With the presses of touch and the barrel button ignored, a hold and a pen barrel press showed three icon buttons of 40 x 48 in one row with Select All below; without that they showed only Paste. `text_input`, `context_requested`, `focus`, `lost_edits` and `text_input_fluent` still passed.

Not tried: a primary command that leaves the menu open, the keyboard, the peers, the caret position, the empty case. There is no undo history in the prototype. Not run against it: `catalog_pages`, `catalog_live_win32` and the goldens of `uno-host-headless` and `hello`.

## Approach: the smaller step, not a port of CommandBarFlyoutCommandBar

The FlyoutPresenter stays the surface. Its content is a row for the primary commands and the existing `CommandBarOverflowPresenter` for the secondary ones. The buttons are ordinary `AppBarButton`s in the overflow style that CommandBar already uses. Reasons:
- WinUI's class needs a new type in `api/model/uno-api.json` (files of task 261227-vgf). Its keyed styles need their theme unit in the by-use list, so `baseline/theme-size-09.json` would have to change. That needs the owner's approval.
- The commands, their order, their rules and their keyboard are the same in both ways. What stays different is listed in Task 2.

## Decisions

1. **The two command collections are the only source of what is shown.** `update_buttons` clears both and appends, as in WinUI. Buttons that an app adds in its own `Opening` handler are shown too.
2. **Order and place:** Cut, Copy, Paste go to the primary commands when touch or pen opened the menu, else to the secondary ones. Undo, Redo, Select All always go to the secondary ones (TCBF 296-319).
3. **The input device is read once per opening** (`combo_box::last_input_device`) and kept for that opening, because WinUI uses the device that opened the flyout also when a primary command updates the buttons.
4. **Closing:** a secondary command closes the menu. A primary command runs `update_buttons` again and leaves it open. `Opened` hides the menu when both collections are empty. The check belongs in `Opened`, after the handlers of the app.
5. **Exactly one creation of `AppBarButton` and one of `CommandBarOverflowPresenter`** in `text_command_bar_flyout.rs`: `crates/uno-xamlc/src/theme/created.rs` 62-76 counts them, and that file is not in this plan. For the same reason the row for the primary commands is a horizontal `StackPanel`, not an `ItemsControl`. A handler of `DependencyObjectCollection::add_vector_changed` fills it, as CommandBar does. Use CommandBar's way of passing the owner to the callback (`command_bar.rs` 201-257), not a strong reference.
6. **Texts are WinUI's en-us strings:** Cut, Copy, Paste, Undo, Redo, **Select All** (the port has "Select all"). Help texts: "Remove the selected content and put it on the clipboard", "Copy the selected content to the clipboard", "Insert the contents of the clipboard at the current location", "Reverse the most recent action", "Repeat the most recently undone action", "Select all content". Shortcut texts Ctrl+X, C, V, Z, Y, A. Icons: the symbols of the same names; Select All has none.
7. **The FlyoutPresenter itself reports the control type Menu.** It has a peer and honours `AutomationProperties.AutomationControlType` (`automation_peer.rs` 444-453). `CommandBarOverflowPresenter` has no peer, and giving it one would change the tree of every CommandBar. So the tree is Menu > MenuItem, where WinUI has Pane > Menu > MenuItem.
8. **The keyboard position is Uno's `GetContextMenuShowPosition`** (Uno Input 932-954): left and bottom edge of the caret at the end of the selection, or at its start when right to left with a selection. The pinned WinUI source has only a declaration.
9. **Placement is corrected in the shared code**, not for this menu only. The corrections apply to every flyout shown at a point. MenuFlyout ignores Placement there, so it is affected only right to left.
10. **Undo is the last task**, so that the owner can cut it. Tasks 1 and 2 are complete without it, see "If the owner cuts Task 3". No model change is needed: the properties CanUndo and CanRedo and the methods are in the model already.

## Facts about the port

- `last_input_device` is set by every pointer and key message (`input_manager.rs` 443-468), and a replayed move does not change it. A hold reports Touch and a barrel press Pen (run in the prototype).
- TextBlock already leaves the touch press alone and acts on Tapped (`text_selection.rs` 340-346, 430-446). TextBox and PasswordBox share `install_pointer_input` in `text_editing/mod.rs`.
- `Opening` is raised before the popup opens, so the content is ready for the first measure (`flyout_base.rs` 1014-1076).
- `on_popup_opened` focuses the first focusable element of the flyout already.
- `commands::set_use_overflow_style`, `app_bar_button::set_overflow_style_params` and `app_bar_button_helpers::set_input_mode` give a button the list look. The local `Width` must be NaN.
- `FlyoutPresenter` has a padding of 16 and minimum sizes. Set `Padding`, `MinWidth` and `MinHeight` to 0 on this presenter. `CommandBarOverflowPresenter` draws its own background and border: set both to Null here.
- The flyout of a TextBox and PasswordBox under Fluent comes from the theme and is shared. `is_open_flyout_of` sees only the default flyouts made in Rust. TextBlock uses those.
- The tests of `crates/uno-element` run without a theme. The fallback templates at 217-244 must keep working.

## Size

The limit is 7,119,974 bytes, the last measurement 6,902,272. The prototype measured 6,915,072, so 12,800 bytes more, for the menu content, the arrow keys and the placement corrections. It is a lower bound: the undo history, the keyboard position and the set sizes come on top. The expected total is below 30,000 bytes (an estimate); 217,702 are free, shared with the two parallel tasks. If `cargo xtask size` fails, stop and report.

## If the owner cuts Task 3

Then Undo and Redo are not offered, which stays a difference from WinUI. Add it to `261227-vgp-text-context-menu.md`. Run the whole verify block of Task 3 at the end of Task 2; it is needed in every case. Drop from this plan: the truth about Undo and Redo, both words in the first truth, the `text_box.rs` artifact, the `TextCommand::Undo` link, T-vgp-02, the change of `08-04-text-input-uno-source.md` and the two inventory files.

## Collisions with the parallel tasks

None: the `files_modified` lists of the three plans do not overlap. 261227-vgf owns the API model, `crates/uno-xamlc`, the XAML loader, CommandBar's content property and NavigationViewItem. 261227-vgd owns `virtualization/`, the Page background and ComboBox. This plan only calls `combo_box::last_input_device`. The last verify command compares with 3619d042. If the branch starts from a later commit that has the other tasks, use that commit there and say so in the summary. **If the work seems to need a change in one of these files, stop and report.**

## Rules for this work

Set `export PATH="$HOME/.cargo/bin:$PATH" UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`.

- Failing test first, then the correction. Fix the shared path. Before you change a function, look at every caller. No new layer, trait or module.
- **No golden, reference, policy, threshold or size budget may change.** If one must change, stop that part and report it for the owner's approval. No golden is known to show an open text menu. The likely ones, if any: catalog goldens with a flyout shown at a point, `baseline/theme-size-09.json`, `size-budget.toml`.
- Present tests keep their expectations. If one contradicts WinUI's code, stop and report.
- No new dependency. `Cargo.lock` must not change. NEVER run `cargo fmt`; match the lines around you.
- Nothing stubbed, no `todo!()`, no ignored test.
- Every difference from upstream goes into `tracking/deviations`.
- NEVER run `cargo xtask port-status` without `--test-log`, `baseline/run.ps1` or `tools/wasm/publish-baseline.ps1`.
- Never print environment variables wholesale. No push. No `git stash`. Do not touch `.planning/ui-reviews/`. `.planning/STATE.md`, ROADMAP and REQUIREMENTS belong to the orchestrator.
- Give temporary files your own unique names, and delete only files that you created.
- Run independent slow commands side by side, each with its own `CARGO_TARGET_DIR` when both build. Run `cargo xtask size` without `CARGO_TARGET_DIR`: it looks for the binary only in `target/`.
- Conventional Commits, each ending with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: Right-click with the mouse: the menu is drawn in full at the pointer, and a click runs the command</name>
  <files>crates/uno-theme-fluent/tests/text_context_menu.rs, crates/uno-element/tests/flyout.rs, crates/uno-element/tests/context_requested.rs, crates/uno-element/src/text_editing/text_command_bar_flyout.rs, crates/uno-element/src/text_editing/command_bar_flyout.rs, crates/uno-element/src/text_editing/text_selection.rs, crates/uno-element/src/context_menu_processor.rs, crates/uno-element/src/flyout_show_options.rs, crates/uno-element/src/flyout_base.rs, tracking/deviations/05-26-flyout-flow-direction-mirror.md</files>
  <read_first>
    - crates/uno-theme-fluent/tests/flyout_mouse.rs (host, `click`, `right_click`, `open_popups`)
    - crates/uno-element/src/flyout_base.rs 643-735, 831-1076, 1237-1290
    - crates/uno-element/src/commands/command_bar.rs around 250 and 1296 (collections, overflow style, input mode)
    - crates/uno-element/tests/flyout.rs 420-530 (flyouts shown at a point), tests/text_input.rs 4195-4640
    - TCBF 1-320 and 521-812; FlyoutShowOptions_partial.cpp; FB 3225-3345 and 3616
  </read_first>
  <behavior>
    Shared placement, in `uno-element` tests, each on a plain flyout and failing first:
    - A Flyout with Placement BottomEdgeAlignedLeft, shown with options that only have a Position, has its top-left corner at the point. New options report Placement Auto, made by `create` and by type activation.
    - The same Flyout on a right-to-left target has its top-right corner at the point. Also a MenuFlyout. Near the left window edge it stays inside the window.
    Menu, in `text_context_menu.rs`, Fluent, real right-button input:
    - TextBox with a selection and text on the clipboard: Cut, Copy, Paste, Select All in this order. Without a selection: Paste, Select All. Read-only with a selection: Copy, Select All.
    - PasswordBox: Paste, Select All. Never Cut or Copy, also when all is selected.
    - TextBlock with selection enabled: Copy only with a selection, and Select All. With selection disabled: no menu.
    - Every label and shortcut TextBlock is at least as wide as its unlimited desired width and lies inside its button, and every button lies inside the presenter and the window.
    - The pixels of each row differ from the plain menu background, so the text is really drawn.
    - The top-left corner of the presenter is at the pointer, for all three controls. Near the right and bottom window edge the menu stays inside the window.
    - A click on each command does its work once (text, selection and clipboard checked), closes the menu, and the text control has the focus again.
  </behavior>
  <action>
    Write the tests first and see them fail for the reasons in the root cause table.

    Placement. In `create_flyout_show_options` set Placement to Auto, as WinUI's constructor does. In `perform_placement` give the popup the left edge of the returned rectangle in the branch for a point; say in the comment that the popup is never right to left here. Extend deviation 05-26, which now says that placement needs nothing for this. In `default_flyout` set BottomEdgeAlignedLeft for ContextFlyout and TopEdgeAlignedLeft for SelectionFlyout. In `show_context_flyout` remove the `is_text_edit` filter and its comment. In `text_selection::on_context_requested` use the position of the request through the same function that shows at a point; without a position keep `show_at`.

    Menu. Replace `show_text_block_commands` and the Null branch of `update_buttons` with one path for all targets: clear both collections, build each button with one `create_button`, append it (decisions 1, 2, 5 and 6). Build the content once per presenter and bind it to the two collections. Remove the separate click handlers for Copy and Select All; one handler carries the command. Keep `buttons`, `has_command` and `execute` working for the present tests. `execute` checks again whether the target still offers the command. Return the focus to the target for all three control types before the menu closes, with the present code of the TextBlock.

    In this task all commands go to the list. Leave Undo and Redo out until Task 3. Correct the header comments of `text_command_bar_flyout.rs` and `command_bar_flyout.rs` that say the commands are not shown.

    If a golden or a present test changes because of the shared placement, stop and report which one, with the position before and after.
  </action>
  <verify>
    <automated>for f in "" "--features compiled"; do cargo test -p uno-theme-fluent $f --test text_context_menu --test flyout_mouse --test popups_right_to_left --test text_input_fluent || exit 1; done</automated>
    <automated>cargo test -p uno-element --test flyout --test context_requested --test text_input --test lost_edits</automated>
    <automated>cargo test -p uno-xamlc --test created_controls --test size_report</automated>
  </verify>
  <done>
    With the mouse, all three controls show WinUI's commands in full at the pointer, and each command works by click and closes the menu. The three shared placement faults have their own tests. Committed.
  </done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: Keyboard, touch and pen, empty menus, commands of the app, peers and themes</name>
  <files>crates/uno-theme-fluent/tests/text_context_menu.rs, crates/uno-element/tests/context_requested.rs, crates/uno-element/src/text_editing/text_command_bar_flyout.rs, crates/uno-element/src/context_menu_processor.rs, crates/uno-element/src/text_editing/text_box.rs, crates/uno-element/src/text_editing/password_box.rs, crates/uno-element/src/text_editing/mod.rs, tracking/deviations/08-06-text-command-bar-flyout.md, tracking/deviations/261227-vgp-text-context-menu.md</files>
  <read_first>
    - CBFCB 930-1235 (peers and keyboard)
    - Uno Input 927-954; `src/Uno.UI/UI/Xaml/UIElement.ContextRequested.cs` 85-175
    - `src/controls/dev/CommandBarFlyout/InteractionTests/TextCommandBarFlyoutTests.cs` lines 51, 65, 72, 123, 137, 366, 373, 394, 433, 525, 564, 597
    - crates/uno-element/tests/context_requested.rs 733-960 (hold and Shift+F10 helpers)
    - crates/uno-element/src/text_editing/text_box.rs 1942-1970 (`on_caret_rect`)
    - crates/uno-element/src/commands/command_bar_overflow_presenter.rs, commands/app_bar_button_automation_peer.rs
  </read_first>
  <behavior>
    Keyboard:
    - Shift+F10 on a TextBox and a PasswordBox opens the menu with its top-left corner at the bottom of the caret at the end of the selection; right to left with a selection, at the start of the selection with the top-right corner. On a TextBlock it opens at the control, as now.
    - The first command has the focus. Down and Up go through the row and the list and wrap around. Left and Right go through the row only, swapped right to left, without wrapping. All four are handled, also at the end. Focus moves with FocusState Keyboard.
    - Enter and Space run the focused command once and close the menu. Escape closes it and runs nothing. In both cases the text control has the focus again.
    - A key without a meaning in the menu does not close it.
    Touch and pen:
    - A hold on a TextBox with a selection, and a request from a pen, show Cut, Copy and Paste as icon buttons in one row, with Select All below. On a PasswordBox: Paste in the row.
    - The press of a hold and of the barrel button keeps the selection and the caret. A tap still places the caret and gives the focus, on TextBox and PasswordBox, and a touch drag does not select.
    - A tap on Copy runs it and the menu stays open. After Cut the row has only Paste. A tap on Select All closes the menu.
    Other cases:
    - An empty TextBox with an empty clipboard: no menu is open after the right-click, and the next click reaches the page.
    - The same, but a handler of Opening adds a button to SecondaryCommands: the menu stays open and shows it. Also for PrimaryCommands.
    - A second opening shows the commands for the new state, also when another TextBox opened the shared menu in between.
    Screen reader:
    - The peer tree of the open menu has a Menu with the localized type "menu". Its commands are MenuItems with the localized type "menu item", the name, the help text and the Invoke pattern. Invoke runs the command and closes the menu.
    - Row buttons report their position and the size of the row; list buttons report none. Icons and shortcut texts are not peers of their own.
    Look:
    - Light, dark and high contrast, each left to right and right to left: labels and shortcuts are complete, text and background differ, the mirrored menu has the shortcut on the left.
  </behavior>
  <action>
    Write the tests first. Port the WinUI interaction tests named in read_first by name, with source file and line in the doc comment; leave out the parts for RichEditBox and RichTextBlock, which the port does not have.

    Keyboard position: add a crate function `context_menu_show_position` to TextBox and PasswordBox that gives the point of decision 8 in the coordinates of the control. Share the caret computation with `on_caret_rect` in place of copying it. The PasswordBox uses its masked text. `show_context_flyout` uses it when the request has no position.

    Keyboard in the menu: one KeyDown handler on the content, ported from CBFCB 1098-1235, that works on the focusable buttons of the two collections.

    Touch and pen: put Cut, Copy and Paste into the primary commands (decisions 2 and 3). A row button has a collapsed label and a fixed width of 40, the `MinWidth` of the content in WinUI's flyout style (`CommandBarFlyout_themeresources.xaml` 287). A primary command calls `update_buttons` again; if its button is gone, the focus goes to the first command that is left. The rebuild removes the focused button while the menu is open, so move the focus first; the comment in `execute` about `Control::LeaveImpl` says why. If that cannot be done without closing the menu, stop and report.

    Press: in `text_editing/mod.rs` the press handler ignores the barrel button and touch. For touch, Tapped gives the focus and places the caret, as Uno does on release and as TextBlock does here. Both editors get it through `install_pointer_input`.

    Empty: a handler of `Opened` hides the menu when both collections are empty (decision 4). Closing at that moment must raise Closed once and leave the light dismiss layer closed.

    Peers: set the control types, localized types, help texts and set sizes with `automation_properties` (decision 7, CBFCB 930-1045).

    Records. In `08-06-text-command-bar-flyout.md` replace point (1), which this plan ends; keep points (2) and (3). Write `261227-vgp-text-context-menu.md` in the format of the README, with what stays different:
    - no CommandBarFlyoutCommandBar and no template of it: no More button (the list is always open), no opening and closing animation, no shadow, the FlyoutPresenter's background in place of the system backdrop
    - the metrics of AppBarButton in place of those of the flyout style (paddings, inner margin, 48 in place of 40 for the height of the row)
    - no tooltips on the row buttons, no proofing menu, no MenuOpened and MenuClosed automation events
    - the peer tree without the outer Pane (decision 7)
    - the keyboard position after Uno (decision 8)
    - a plain CommandBarFlyout of an app still shows nothing
    - Left and Right placement is not swapped right to left when a flyout is shown at its target (`flyout_base.rs` 689-713 against FB 1804-1809). This was found by reading the code; confirm it with a small check before you record it. Do not correct it here.
    Check each entry against the result before you write it.
  </action>
  <verify>
    <automated>for f in "" "--features compiled"; do cargo test -p uno-theme-fluent $f --test text_context_menu --test flyout_mouse --test command_bar_overflow --test commands_fluent || exit 1; done</automated>
    <automated>cargo test -p uno-element --test context_requested --test text_input --test flyout</automated>
    <automated>cargo test -p catalog --test catalog_a11y --test catalog_focus && cargo test -p catalog --features compiled --test compiled_popups</automated>
  </verify>
  <done>
    The menu works with keyboard, touch, pen and a screen reader, in all themes and both directions. An empty menu does not stay open. The menu is complete apart from Undo and Redo, and the records say what is still different. Committed.
  </done>
</task>

<task type="auto" tdd="true">
  <name>Task 3: Undo and Redo in the TextBox, records and regression checks</name>
  <files>crates/uno-element/src/text_editing/text_box.rs, crates/uno-element/src/text_editing/text_command_bar_flyout.rs, crates/uno-element/tests/text_input.rs, crates/uno-theme-fluent/tests/text_context_menu.rs, tracking/deviations/08-04-text-input-uno-source.md, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AutoSuggestBox.cs.json</files>
  <read_first>
    - Uno Input 60-77, 264-268, 381-408, 1225-1300, 1437-1446, 1560-1612, 1655-1830; `TextViewEditor.cs` 28-390 in the same directory (what Back and Delete commit)
    - Uno `Given_TextBox.skia.cs` 4437-4900, 4989, 5127, 5185, 5379, 5433
    - crates/uno-element/src/text_editing/text_box.rs 332-341, 473-493, 601, 829-928, 1298, 1611-1840, 1915, 2114-2173
    - tracking/upstream-tests README or a neighbouring row marked `ported`, for the format
  </read_first>
  <behavior>
    - Typing "abc", then Ctrl+Z empties the box, and Ctrl+Y brings it back with the caret at the end. A run of typing with Back in it is one step. A caret move by key or pointer ends the run.
    - Cut, paste, Delete, Ctrl+Delete, typing over a selection and the delete button are steps of their own, with the selection that Uno restores.
    - A new edit after Undo removes the steps that could be redone.
    - Text set from code clears the history, also from a TextChanged handler. ClearUndoRedoHistory clears it.
    - CanUndo and CanRedo are right after each of these.
    - Undo and Redo do nothing while the pointer is captured, and on a read-only box as in Uno.
    - After an edit the menu shows Undo between Paste and Select All; after Undo it shows Redo. A click on each works and closes the menu.
    - PasswordBox: no history, no Undo or Redo in the menu.
    - Ported by name: When_Undo_Redo_Basic, When_Undo_Redo_Keyboard_Basic, When_Typing_with_Backspace_Undo_Redo, When_Typing_Over_Selection_Undo_Redo, When_Undo_Redo_ContextMenu_Basic, When_ClearUndoRedoHistory, When_Redo_Copy_DoesNot_Break_Typing, When_CanRedo_CanUndo, When_Pointer_Pressed_Undo, When_Pointer_Pressed_Redo, When_Repeated_Delete_Undo_Redo, When_Ctrl_Delete_Undo_Redo, When_Cut_Paste_Breaks_Typing, When_Paste_History_Remains_Intact, When_Paste_The_Same_Text, When_Paste_Does_Not_Change_Text, When_Text_Changed_Events, When_Text_Changed_History_Cleared; of `Given_AutoSuggestBox.cs` When_UserInput_Undo_Redo; of WinUI's TextCommandBarFlyoutTests.cs CanUndoAndRedoInTextBox (303).
  </behavior>
  <action>
    Port the tests first, then the history of Uno into the state of the TextBox: the list of records with the old text, the new text, the selection before and the caret after, the index, and the state of the typing run. Commit at `apply_model_op` and its callers, so that every edit path is covered in one place. Ctrl+Z and Ctrl+Y go into `on_key_down`. CanUndo and CanRedo are computed in `text_box_default_value`, as CanPasteClipboardContent is. Undo and Redo apply their text through the same path as an edit, so BeforeTextChanging, TextChanging, TextChanged and SelectionChanged come as Uno's tests expect. Add Undo and Redo to `TextCommand`, `buttons_for_target` and `execute`. An IME composition is one step. If one of the listed tests needs something else that the port does not have, keep its row n/a with that reason; do not weaken the test.

    Records. In `08-04-text-input-uno-source.md` and the header of `text_box.rs` remove undo from what is missing. Set the rows of the ported tests to `ported`; the two CanPasteClipboardContent peer rows and the browser IME row stay as they are.

    Then run all checks below, slow ones side by side. Write the measured size and its difference from 6,902,272 into the summary.
  </action>
  <verify>
    <automated>cargo test -p uno-element --no-fail-fast</automated>
    <automated>cargo test -p uno-theme-fluent --no-fail-fast && cargo test -p uno-theme-fluent --features compiled --no-fail-fast</automated>
    <automated>cargo test -p catalog --test goldens_catalog --test catalog_pages --test catalog_a11y --test catalog_focus --test catalog_live_win32 --test popup_lifecycle --test top_navigation && cargo test -p catalog --features compiled --test goldens_catalog --test compiled_popups --test compiled_theme_flip --test compiled_reachability --test popup_lifecycle --test top_navigation</automated>
    <automated>cargo test -p uno-host-headless --tests -- golden && cargo test -p hello --test combined -- golden && cargo test -p uno-xamlc --test created_controls --test size_report</automated>
    <automated>cargo clippy --workspace --all-targets -- -D warnings && cargo clippy -p uno-theme-fluent -p catalog --features uno-theme-fluent/compiled,catalog/compiled --all-targets -- -D warnings</automated>
    <automated>cargo xtask stub-gate && cargo xtask skia-gate && cargo xtask core-purity && cargo xtask xaml-check && cargo xtask template-contract --check && cargo xtask size-report --check && cargo xtask size</automated>
    <automated>test -z "$(git diff --name-only 3619d042 -- '*.png' '*.toml' Cargo.lock api tests/ baseline/ tools/ crates/uno-xamlc crates/uno-element/src/virtualization crates/uno-element/src/dropdowns)"</automated>
  </verify>
  <done>
    Undo and Redo work from the menu, the keyboard and code. The records no longer list undo as missing. All checks pass without a changed golden, reference, policy, threshold or budget, and the size is in the summary. Committed.
  </done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|---|---|
| clipboard to control | text of any other program comes in through Paste |
| control to clipboard | text leaves the app through Cut and Copy |
| app handlers to menu | Opening, Opened, Closing, TextChanged and SelectionChanged handlers run while the menu works |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|---|---|---|---|---|---|
| T-vgp-01 | Information disclosure | `buttons_for_target`, `execute` | high | mitigate | A PasswordBox never offers or runs Cut, Copy, Undo or Redo. Tests with the whole password selected, by mouse, touch and `execute`. |
| T-vgp-02 | Information disclosure | undo history | medium | mitigate | Only the TextBox has a history. Text from code clears it, so a box that an app empties does not give the old text back. The text is never logged. |
| T-vgp-03 | Tampering | `execute` | medium | mitigate | The command is checked again against the target at execution, so a command of an old menu cannot edit a box that became read-only. |
| T-vgp-04 | Denial of service | handlers that change or close the menu | medium | mitigate | No borrow is held while a handler runs (ADR 0003). Tests: Opening adds a button, TextChanged sets Text during Undo. |
| T-vgp-05 | Denial of service | paste | low | accept | Paste uses the present path with its MaxLength and line rules. |
| T-vgp-06 | Denial of service | size of the history | low | accept | Each step keeps the text, without a limit, as in Uno. It ends with the control or with ClearUndoRedoHistory. |
| T-vgp-SC | Tampering | package installs | high | mitigate | The plan installs nothing. `Cargo.lock` and all toml files must not change (last verify command). |
</threat_model>

<verification>
- All commands in the `<verify>` blocks pass.
- Write one PNG of each of the three menus, light left to right and high contrast right to left, to a temporary directory, and look at them. They are not goldens and are not committed.
</verification>

<success_criteria>
- N8 is closed: no empty and no cut-off context menu on TextBox, PasswordBox and TextBlock.
- The commands, their order and their rules are those of WinUI, by mouse, touch, pen, keyboard and screen reader.
- The upstream tests listed in Tasks 2 and 3 are ported, or have a reason in the inventory.
- The size stays within the present limit, and no golden, reference, policy or threshold changed.
</success_criteria>

<output>
Create `.planning/quick/261227-vgp-show-the-text-commands-in-the-context-me/261227-vgp-SUMMARY.md` when done
</output>

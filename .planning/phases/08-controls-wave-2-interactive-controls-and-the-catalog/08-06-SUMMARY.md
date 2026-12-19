---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 06
subsystem: text-editing
tags: [text-block, text-selection, parsed-text, hyperlink, focus, command-bar-flyout, text-command-bar-flyout, utf16, ctrl-02, ctrl-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: TextEditModel, TextBox (08-04), PasswordBox (08-05), MenuFlyout/FlyoutBase retrofit (08-11)
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: TextBlock inlines and highlighters (07-24), TextBlock automation peer (07-22), template-contract suite
  - phase: 05-input-focus-gestures-and-popups
    provides: pointer input, gestures (Tapped/DoubleTapped/RightTapped), focus manager and tab navigation, popup layer
provides:
  - TextBlock selection (IsTextSelectionEnabled, SelectedText, Select/SelectAll, SelectionChanged, copy) on UTF-16 offsets with pointer-drag, double-tap word, Ctrl+A/C and Shift+arrow/Home/End selection and a focus-gated highlight
  - ParsedText hit-testing (GetIndexAt plain/extended, GetHyperlinkAt, GetWordAt)
  - Documents.Hyperlink inline (NavigateUri, Click, Enter/pointer activation, IsTabStop/TabIndex/FocusState) as an IFocusable with HyperlinkAutomationPeer (Invoke)
  - CommandBarFlyout (PrimaryCommands/SecondaryCommands) and TextCommandBarFlyout (WinUI GetButtonsToAdd rules, execution, default ContextFlyout/SelectionFlyout for TextBlock, TextBox, PasswordBox)
affects: [08-13, 08-19, 08-21]

actuals:
  tokens: 38982
  tasks: 3
  commits: 3
plan_head_before: ab32b759e85cdf73b2a8a447db4414979080efea
plan_head_after: e5769e6b145f7372e170c4c11059110f4216e1d1

tech-stack:
  added: []
  patterns:
    - "TextBlock selection state lives in TextBlockData (SelectionState) and is reached through text_block::with_selection_state; input handlers are installed lazily on the first IsTextSelectionEnabled=true or hyperlink (Uno SubscribeToPointerEvents)"
    - "A non-UIElement IFocusable (Hyperlink): focus_properties/focus_manager branch on is_hyperlink for focusability, TabIndex/IsTabStop, the FocusState property and the Hyperlink Got/LostFocus events; a TextElement is live while its owning TextBlock is (live_tree::is_live_object)"
    - "TextBlock reports its hyperlinks as tab-focus children through the children_in_tab_focus_order vtable slot"
    - "Default ContextFlyout/SelectionFlyout via the default_value hook with a weak-owner cache (GetDefaultValue2), so plain text controls allocate no flyout until read"
    - "CommandBarFlyout command vectors kept in FlyoutBaseState (like MenuFlyout.Items) because the model has no type for IObservableVector<ICommandBarElement>"

key-files:
  created:
    - crates/uno-element/src/text_editing/text_selection.rs
    - crates/uno-element/src/text_editing/parsed_text.rs
    - crates/uno-element/src/text_editing/hyperlink.rs
    - crates/uno-element/src/text_editing/hyperlink_automation_peer.rs
    - crates/uno-element/src/text_editing/command_bar_flyout.rs
    - crates/uno-element/src/text_editing/text_command_bar_flyout.rs
    - tracking/deviations/08-06-text-command-bar-flyout.md
  modified:
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_editing/password_box.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/focus_properties.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/inline_collection.rs
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/span.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/tests/text_input.rs
    - crates/uno-element/tests/render_parity.rs
    - crates/uno-theme-fluent/tests/contract/TextBox.json
    - crates/uno-theme-fluent/tests/contract/PasswordBox.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager_DetachedElements.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.ContextFlyout.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json

key-decisions:
  - "TextCommandBarFlyout lays out a typed TextControlButton list (with the WinUI Ctrl+X/C/V/Z/Y/A accelerator keys) instead of AppBarButtons until the CommandBar family lands (08-13); recorded in tracking/deviations/08-06-text-command-bar-flyout.md"
  - "TextCommandBarFlyout follows WinUI GetButtonsToAdd (Select All whenever the text is non-empty), not TextBox::command_bar_state (which hides Select All on a full selection), because the ported Full_Text_Selected rows expect it"
  - "No tests/contract/TextCommandBarFlyout.json: the pinned Fluent corpus has no ControlTemplate for it (flagged assumption resolved: class behaviour only)"
  - "Hyperlink liveness is derived from its owning TextBlock rather than entering inlines into the live tree, keeping the visual tree (for_each_child) free of inlines"

patterns-established:
  - "IFocusable branch: non-UIElement focus targets go through hyperlink::is_hyperlink checks at the focus_properties/focus_manager seams"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "TextBlock selection with UTF-16 offsets, pointer/keyboard selection, highlight and copy"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_is_text_selection_enabled_surrogate_pair_copy, when_is_text_selection_enabled_crlf, when_is_text_selection_enabled_keyboard_select_all_copy, when_focus_changes_selection_is_not_shown, when_pointer_selection_lines_trimmed, text_block_selection_offsets_are_utf16_and_clamped, text_block_empty_selection_is_empty"
        status: pass
  - id: D2
    description: "ParsedText hit-testing and inline Hyperlink with focus, click, navigation and automation peer"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_arrange_reuses_layout_hit_testing_matches_a_fresh_layout, when_focus_detached_hyperlink_should_fail, when_focused_hyperlink_is_removed_from_inline_collection_should_not_remain_focused, verify_hyperlink_focus_state, verify_hyperlink_focus_state_changes_even_after_focusing_same_hyperlink, focus_should_be_moved_when_parent_of_focused_hyperlink_collapsed, verify_hyperlink_tab_index, hyperlink_click_keyboard_and_automation_peer"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/render_parity.rs#when_flow_direction_right_to_left_then_hyperlink_is_at_start"
        status: pass
  - id: D3
    description: "CommandBarFlyout and TextCommandBarFlyout driving the TextBlock/TextBox/PasswordBox context menus"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_text_block_*_commands_available, when_text_block_context_flyout_is_text_command_bar_flyout, when_is_text_selection_enabled_context_menu_copy, when_text_box_*, when_password_box_context_flyout_commands_available, text_command_bar_flyout_layout_and_execution"
        status: pass

duration: ~2h
completed: 2026-12-19
---

# Phase 8 Plan 06: TextBlock Selection, ParsedText, Hyperlink and Text Flyouts Summary

**TextBlock text selection on UTF-16 offsets (drag, double-tap word, Ctrl+A/C, Shift+arrows, focus-gated highlight), ParsedText hit-testing shared with an inline Documents.Hyperlink that is a real focus target, and TextCommandBarFlyout/CommandBarFlyout as the default context and selection menus of TextBlock, TextBox and PasswordBox.**

## Performance

- **Duration:** about 2 hours
- **Completed:** 2026-12-19
- **Tasks:** 3/3
- **Files:** 28 changed (6 source files created, 1 deviation record)

## Accomplishments

- `text_selection.rs`: the TextSelectionManager surface on a TextBlock. Every offset is clamped and floored off a low surrogate, `SelectedText` follows the selection, and `SelectionChanged` is raised with no borrow held. Mouse press/drag selects through the layout's `index_at`. A double tap selects the word with its trailing spaces, using a port of `UnicodeText.GetWords`/`GetWordAt` over the ICU4X word breaks. Ctrl+A/C, Shift+Left/Right/Home/End, and the highlight (drawn while focused or while a text flyout holds focus) are wired, and selectable TextBlocks can take focus without being tab stops.
- `parsed_text.rs`: `GetIndexAt` (extended caret snap and plain glyph-under-point), `GetHyperlinkAt` over the inline tree's hyperlink ranges, and `GetWordAt`. Non-finite points and empty text return nothing.
- `hyperlink.rs` + `hyperlink_automation_peer.rs`: Hyperlink is a Span (it lays out, wraps and follows RTL with the text) with an underline default, NavigateUri, Click, and Enter/pointer activation. It is an IFocusable: focusable while its TextBlock is live and visible, with its own FocusState/IsTabStop/TabIndex and Hyperlink.GotFocus/LostFocus before the routed events. It is a tab-focus child of its TextBlock, and focus moves on when it is removed or its TextBlock leaves or collapses. The peer reports class name "Hyperlink", control type Hyperlink and the content text as its name, and Invoke clicks the link.
- `command_bar_flyout.rs` + `text_command_bar_flyout.rs`: CommandBarFlyout owns its command vectors. TextCommandBarFlyout runs WinUI's `UpdateButtons`/`GetButtonsToAdd` on Opening for each target type, runs commands on the target, and closes when a command runs. It is the default ContextFlyout/SelectionFlyout of TextBlock, TextBox and PasswordBox. A selectable TextBlock opens its context menu on right tap.
- Every `awaiting:08-06` row across the six inventories is ported (29 rows). The RichTextBlock tab row (`VerifyHyperlinkTabIndexWithTabNavigationOnce`) is `awaiting:v2:rich-text-block-tier3`.

## Task Commits

1. **Task 1: TextBlock selection (tracer)** - `df16fed` (feat)
2. **Task 2: ParsedText hit-testing and inline Hyperlink** - `05e9ed6` (feat)
3. **Task 3: TextCommandBarFlyout and CommandBarFlyout** - `e5769e6` (feat)

## Verification

- `cargo test -p uno-element --test text_input`: 153 passed
- `cargo test -p uno-element` (all targets): green after Task 2
- `cargo test -p uno-theme-fluent --test template_contract`: 9 passed; `cargo xtask template-contract --check`: contracts valid
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- `cargo xtask port-status --check --closed-phase 08-06`: exit 0. This runs `cargo test --workspace --no-fail-fast` with `UNO_SKIA_LIB` set, so the whole workspace is green.
- `cargo test -p uno-element --test text_input -- --list` lists the selection rows (7 selection tests plus the context-menu row)

## Decisions Made

See `key-decisions` above. In particular, TextCommandBarFlyout uses WinUI's rule for Select All (offered whenever the text is non-empty), not the older `TextBox::command_bar_state`. The ported `Full_Text_Selected` rows depend on it.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Hyperlink focus needed seams outside the plan's file list**
- **Found during:** Task 2
- **Issue:** A focusable non-UIElement needs the focus manager, focus properties, live-tree liveness, inline-collection removal and the keyboard target to recognize it.
- **Fix:** Branched on `is_hyperlink` in `focus_properties` (focusable, potential tab stop, TabIndex) and `focus_manager` (FocusState property, Hyperlink Got/LostFocus, leave/detach handling). TextElements are live with their TextBlock (`live_tree`). `inline_collection` detach hands focus on. The `keyboard` target accepts a live hyperlink. `span::create_span_object` became `pub(crate)`.
- **Files modified:** focus_manager.rs, focus_properties.rs, live_tree.rs, inline_collection.rs, keyboard.rs, span.rs
- **Commit:** 05e9ed6

**2. [Rule 3 - Blocking] CommandBarFlyout command vectors cannot be property values**
- **Found during:** Task 3
- **Issue:** `PrimaryCommands`/`SecondaryCommands` have no model type, so `set_value_internal` returned `TypeMismatch`.
- **Fix:** Kept them in `FlyoutBaseState` (released in `flyout_base_drain_class_data`), following `MenuFlyout.Items`. Also registered the CommandBarFlyout presenter creators in `flyout_base`.
- **Commit:** e5769e6

**3. [Rule 1 - Bug] TextBox/PasswordBox Fluent contracts listed the flyout keys as unresolved**
- **Found during:** Task 3
- **Issue:** The Fluent styles set `ContextFlyout`/`SelectionFlyout` from `TextControlCommandBar*Flyout` resources. Those now resolve because TextCommandBarFlyout is activatable, so `template_contracts_hold` failed on the stale expectation.
- **Fix:** Removed `property 4226`, `property 2634` and `property 1702` from the unresolved keys in TextBox.json and PasswordBox.json.
- **Commit:** e5769e6

**4. [Rule 1 - Bug] Two TextBox ContextFlyout rows asserted only inside a helper**
- **Found during:** Task 3 (port-status gate)
- **Fix:** Added a direct assert in both rows.
- **Commit:** e5769e6

### Plan-file corrections

- The plan names WinUI files that do not exist at the pin (`TextCommandBarFlyout_Partial.cpp`, `CommandBarFlyout_Partial.cpp`, `Documents/Hyperlink_Partial.cpp`). The headers cite the real paths: `src/controls/dev/CommandBarFlyout/{TextCommandBarFlyout,CommandBarFlyout}.cpp` and `src/dxaml/xcp/dxaml/lib/HyperLink_Partial.cpp`.
- `tests/contract/TextCommandBarFlyout.json` was not created. The Fluent corpus defines no template for it (the plan's flagged assumption), and `template-contract --extract` has no template to read.

### Recorded behaviour deviations (`tracking/deviations/08-06-text-command-bar-flyout.md`)

- The buttons are a typed `TextControlButton` list until AppBarButton exists (08-13). The ported rows check the same Ctrl+X/C/V/A accelerators the upstream helpers use.
- `VerifyHyperlinkTabIndex`: the third Tab wraps straight to hyperlink1. This port's tab navigation wraps inside the content root, whereas WinUI's hosted island first tabs out through no focus. The first two steps match upstream exactly.
- `When_Arrange_Reuses_Layout_Hit_Testing_Matches_A_Fresh_Layout` checks the hit-testing equality. It does not check the upstream `SharesLinesWith` reuse assertion: this port relayouts a wrapped block at arrange, and there is no line-sharing API.

## Known Stubs

None. The CommandBarFlyout presenter is an empty FlyoutPresenter until the CommandBar family (08-13). This is recorded above as a deviation, not a stub, because the flyout's behaviour (buttons, execution, open/close) does not depend on it.

## Threat Flags

None. T-08-09 is mitigated: hit-testing and selection offsets are clamped to the UTF-16 text, searches are bounded, and non-finite points and empty text never panic (`text_block_selection_offsets_are_utf16_and_clamped`, `text_block_empty_selection_is_empty`, NaN case in `hyperlink_click_keyboard_and_automation_peer`). T-08-SC: no packages added.

## Observations (out of scope)

- Four `KeyboardAcceleratorTests.cs.json` rows are dispositioned `n/a:` and say they need "Button.Flyout accelerator invocation (plan 08-06)". This plan never owned that work, so those rows need a real owner token.

## Self-Check: PASSED

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 10
subsystem: uno-element dropdowns
tags: [autosuggestbox, dropdown, popup, textbox, suggestion-list, automation-peer, template-contract, upstream-tests, CTRL-02, CTRL-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-04 TextBox and the shared TextEditModel
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-07 ListView and the virtualising ItemsStackPanel
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: 08-09 dropdowns registry and in-window popup conventions
  - phase: 05-input-focus-gestures-and-popups
    provides: the in-window Popup layer with light dismiss and focus restore
provides:
  - AutoSuggestBox over ItemsControl wrapping an embedded TextBox
  - In-window suggestion list (Popup -> Border -> ListView) with click/Enter selection, Up/Down navigation, Escape and focus-loss dismissal
  - TextChanged (UserInput/ProgrammaticChange/SuggestionChosen), QuerySubmitted and SuggestionChosen event-argument payloads
  - AutoSuggestBoxAutomationPeer (Invoke + Value), Fluent template contract
  - 33 tests in crates/uno-element/tests/dropdowns.rs; Given_AutoSuggestBox inventory (22 ported, 6 n/a)
affects: [08-19, 08-21]

actuals:
  tokens: 27114
  tasks: 2
  commits: 2
plan_head_before: c36a9ff5b0fb965837d92d388ddc482e19808cb1
plan_head_after: 593483d6a3496d4806b703bb324642bc0ef3b08a

tech-stack:
  added: []
  patterns:
    - "AutoSuggestBox state lives in a thread-local registry keyed by control identity (ItemsControl base owns ControlData::extra)"
    - "Suggestion list mirrors the control's Items only when they differ, so selection survives text changes; ListView virtualises through its ItemsStackPanel and ItemsPresenter"
    - "Suggestion list visibility follows WinUI's UpdateSuggestionListVisibility: opened by UserInput typing, an items change while the TextBox is focused, or GotFocus with text; a popup-close focus restore sets m_suppressSuggestionListVisibility so GotFocus does not reopen"
    - "Event-argument payloads (AutoSuggestBoxTextChangedEventArgs/QuerySubmittedEventArgs/SuggestionChosenEventArgs) ride in RoutedEventArgs::payload from auto_suggest_box_event_args.rs and are re-exported from auto_suggest_box"
    - "TextBox TextChangedEventArgs carries WinUI's IsUserModifyingText so AutoSuggestBox can distinguish UserInput from ProgrammaticChange"

key-files:
  created:
    - crates/uno-element/src/dropdowns/auto_suggest_box.rs
    - crates/uno-element/src/dropdowns/auto_suggest_box_automation_peer.rs
    - crates/uno-element/src/dropdowns/auto_suggest_box_event_args.rs
    - crates/uno-theme-fluent/tests/contract/AutoSuggestBox.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AutoSuggestBox.cs.json
  modified:
    - crates/uno-element/src/dropdowns/mod.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/automation/automation_event_sink.rs
    - crates/uno-element/tests/dropdowns.rs

key-decisions:
  - "The suggestion list's Items mirror the AutoSuggestBox Items and only replace the ListView Items when the values differ, preserving selection across choose_item text changes"
  - "Suggestion list visibility is WinUI's (UserInput / items-while-focused / GotFocus-with-text), satisfying the flagged assumption that a programmatic Text change does not reopen the list; the ported When_Text_Changed_And_Focused row drives a user edit instead of a programmatic Text write"
  - "AutoSuggestBoxAutomationPeer keeps WinUI's Invoke pattern and Group control type and adds the Value pattern required by CTRL-04 (Text, read-only when disabled, SetValue writes Text)"
  - "Event-argument payload structs live in auto_suggest_box_event_args.rs so the control file has exactly one `pub struct AutoSuggestBox` while the WinUI type names stay intact"
  - "TextBox.TextChangedEventArgs gains WinUI's IsUserModifyingText so the embedded TextBox's TextChanged can be classified as UserInput or ProgrammaticChange"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "AutoSuggestBox over ItemsControl with an embedded TextBox, Text/ItemsSource/MaxSuggestionListHeight/UpdateTextOnSelect/TextMemberPath/PlaceholderText/IsSuggestionListOpen, and TextChanged (UserInput/ProgrammaticChange/SuggestionChosen), QuerySubmitted and SuggestionChosen"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::auto_suggest_box_edits_through_its_text_box_shows_and_selects_suggestions_and_raises_events"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::when_text_changed_sequence"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::when_text_changed_user_input"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::when_text_changed_programmatic"
        status: pass
    human_judgment: false
  - id: D2
    description: "In-window suggestion popup through the Phase 5 popup layer: click and Enter select and submit, Up/Down move with wrap, Escape reverts and closes, focus loss and light dismiss close, placement below and flip above"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::auto_suggest_box_click_selects_and_submits_suggestion"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::when_selecting_suggest_with_up_down_key"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::when_enter_escape_handled"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::auto_suggest_box_suggestion_list_light_dismisses_on_focus_loss"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::when_popup_above"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::when_popup_below"
        status: pass
    human_judgment: false
  - id: D3
    description: "Suggestion display details: TextMemberPath extraction, UpdateTextOnSelect, MaxSuggestionListHeight clamping and virtualised realisation of large ItemsSource"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::auto_suggest_box_text_member_path_extracts_object_member"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::auto_suggest_box_update_text_on_select_false_leaves_text"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::auto_suggest_box_max_suggestion_list_height_clamps_popup"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::auto_suggest_box_virtualises_large_items_source"
        status: pass
    human_judgment: false
  - id: D4
    description: "AutoSuggestBoxAutomationPeer (Invoke + Value), Fluent template contract, and the ported Given_AutoSuggestBox rows with the checked-in inventory"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/dropdowns.rs#auto_suggest_box::auto_suggest_box_automation_peer_reports_value_and_invoke"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#template_contracts_hold"
        status: pass
      - kind: command
        ref: "cargo xtask port-status --check"
        status: pass
    human_judgment: false

duration: ~1h 10m
completed: 2026-12-19T20:16:01Z
---

# Phase 08 Plan 10: AutoSuggestBox Summary

AutoSuggestBox over an embedded TextBox with an in-window ListView suggestion popup, three events, Invoke+Value peer and Fluent contract.

**Tasks:** 2/2 complete. **Commits:** 2 (`c7be9ec`, `593483d`).

## Accomplishments

- `crates/uno-element/src/dropdowns/auto_suggest_box.rs` ports WinUI `AutoSuggestBox_Partial.cpp` and Uno's `AutoSuggestBox.cs`/`AutoSuggestBox.Properties.cs`: an `ItemsControl` subclass wrapping the template `TextBox`, `SuggestionsPopup`, `SuggestionsContainer` and `SuggestionsList` parts, exposing `Text`, `ItemsSource` (from `ItemsControl`), `MaxSuggestionListHeight`, `UpdateTextOnSelect`, `TextMemberPath`, `PlaceholderText`, `Header` and `IsSuggestionListOpen`.
- Events: `TextChanged` with `AutoSuggestBoxTextChangedEventArgs` (`UserInput`/`ProgrammaticChange`/`SuggestionChosen` + `CheckCurrent`), `QuerySubmitted` with `ChosenSuggestion`/`QueryText`, `SuggestionChosen` with `SelectedItem`; payloads live in `auto_suggest_box_event_args.rs` and are re-exported.
- The suggestion list opens in-window through the Phase 5 `Popup` (placement target, flip above, light dismiss); click/Enter select and submit, Up/Down navigate with wrap to the typed text, Escape reverts and closes, focus loss and popup close close the list. `MaxSuggestionListHeight` bounds the suggestions container and the ListView virtualises through its `ItemsStackPanel` (500-item source realises a viewport, never all containers, T-08-13).
- `AutoSuggestBoxAutomationPeer` keeps WinUI's Invoke pattern and Group control type and adds the CTRL-04 Value pattern (`Text`, read-only when disabled, `SetValue` writes `Text`).
- `crates/uno-theme-fluent/tests/contract/AutoSuggestBox.json` covers LayoutRoot, TextBox, SuggestionsPopup, SuggestionsContainer and SuggestionsList with Uno XAML citations; `template_contracts_hold` and `template-contract --check` pass.
- 33 AutoSuggestBox tests in `crates/uno-element/tests/dropdowns.rs` (11 in Task 1, 22 in Task 2), including 22 ported `Given_AutoSuggestBox` rows and the flagged-assumption checks (empty ItemsSource stays closed; programmatic Text does not reopen the list). The inventory `tracking/upstream-tests/.../Given_AutoSuggestBox.cs.json` dispositions 22 rows `ported` and 6 `n/a` with reasons.

## Verification

- `cargo test -p uno-element --test dropdowns`: 71 passed (38 ComboBox + 33 AutoSuggestBox).
- `cargo test -p uno-theme-fluent --test template_contract`: 9 passed.
- `cargo xtask template-contract --check`: contracts valid.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: clean.
- `cargo xtask port-status --check`: exit 0, 0 violations; `auto_suggest_box.rs | 10/16 | 22/28 | 22/22` ported passing.
- `cargo clippy -p uno-element -p uno-theme-fluent --all-targets -- -D warnings`: clean.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical functionality] TextBox `TextChangedEventArgs.IsUserModifyingText`**
- **Found during:** Task 1
- **Issue:** The ported TextBox raised a unit `TextChangedEventArgs`, so AutoSuggestBox could not distinguish a user edit from a programmatic `TextBox.Text` write (WinUI's `TextChangedEventArgs.IsUserModifyingText`, used by Uno's AutoSuggestBox).
- **Fix:** Added `is_user_modifying_text` to `TextChangedEventArgs`; `apply_model_op` (user edits) passes true, programmatic `Text` writes pass false.
- **Files modified:** `crates/uno-element/src/text_editing/text_box.rs`
- **Commit:** `c7be9ec`

**2. [Rule 2 - Missing critical functionality] `AutomationEvents.LayoutInvalidated` constant**
- **Found during:** Task 1
- **Issue:** `automation_event_sink` lacked the `LayoutInvalidated` event id (29) needed to raise/observe the suggestions-list layout invalidation (`When_ItemsSource_Changes_Then_SuggestionsList_Raises_LayoutInvalidated`).
- **Fix:** Added `EVENT_LAYOUT_INVALIDATED = 29`.
- **Files modified:** `crates/uno-element/src/automation/automation_event_sink.rs`
- **Commit:** `c7be9ec`

**3. [Rule 1 - Bug] Popup-close focus restore reopened the suggestion list**
- **Found during:** Task 2 (click test, layout cycle)
- **Issue:** Closing the light-dismiss popup restored focus to the embedded TextBox, whose `GotFocus` reopened the list re-entrantly, leaving a stale closed popup in `open_popups` and a layout cycle. WinUI guards this with `m_suppressSuggestionListVisibility`.
- **Fix:** Added the suppress flag set on close and consumed by `GotFocus`.
- **Files modified:** `crates/uno-element/src/dropdowns/auto_suggest_box.rs`
- **Commit:** `593483d`

**4. [Rule 1 - Bug] Mirroring items reset the suggestion list selection**
- **Found during:** Task 2 (`When_SuggestionChosen_TextBox_Moves_To_The_End`)
- **Issue:** Replacing the ListView's Items on every text change reset `SelectedIndex` to -1, so Up after two Downs wrapped to the last item.
- **Fix:** `mirror_suggestions` replaces the Items only when the values differ.
- **Files modified:** `crates/uno-element/src/dropdowns/auto_suggest_box.rs`
- **Commit:** `593483d`

**5. [Rule 2 - Missing critical functionality] WinUI suggestion-list visibility rule**
- **Found during:** Task 2
- **Issue:** The first cut opened the list on any text change while focused, contradicting the plan's flagged assumption that programmatic `Text` changes do not reopen the list (and WinUI's `UpdateSuggestionListVisibility` call sites).
- **Fix:** Open only on UserInput typing, an items change while the TextBox is focused, or GotFocus with text; the ported `When_Text_Changed_And_Focused` row drives a user edit.
- **Files modified:** `crates/uno-element/src/dropdowns/auto_suggest_box.rs`, `crates/uno-element/tests/dropdowns.rs`
- **Commit:** `593483d`

**6. [Plan acceptance criterion] Event-argument structs moved to `auto_suggest_box_event_args.rs`**
- **Found during:** Task 2 acceptance check
- **Issue:** The plan's criterion expects `grep -c 'pub struct AutoSuggestBox' auto_suggest_box.rs == 1`; the three WinUI-named event-argument structs in the same file made it 4.
- **Fix:** Moved the payload structs to `auto_suggest_box_event_args.rs` (registered in `dropdowns/mod.rs`) and re-exported them from `auto_suggest_box`.
- **Files modified:** `crates/uno-element/src/dropdowns/auto_suggest_box.rs`, `auto_suggest_box_event_args.rs`, `dropdowns/mod.rs`
- **Commit:** `593483d`

**Total deviations:** 6 auto-fixed (2 bugs, 3 missing critical functionality, 1 plan-acceptance restructure). **Impact:** none on the plan's behaviour; all are WinUI-parity or plan-criterion corrections.

## Issues Encountered

- `cargo xtask port-status --capture` aborts on a pre-existing unrelated citation: `crates/uno-binding/src/property_path_listener.rs` cites `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp`, which does not exist at that pin. The `Given_AutoSuggestBox.cs.json` inventory was therefore written in the same schema (repo/sha/path/blob/tests) from `git show 2644c82a6f:...`, and `port-status --check` (which reads only checked-in files) passes with 0 violations.
- 6 upstream `Given_AutoSuggestBox` rows are `n/a` with reasons: SymbolIcon glyph size, keyboard-navigation scroll-into-view, undo/redo, header-height overlap on flip above, headless unload/reload, and popup repositioning on item-count change.

## Known Stubs

None.

## Self-Check: PASSED

- Files exist: `crates/uno-element/src/dropdowns/auto_suggest_box.rs`, `auto_suggest_box_automation_peer.rs`, `auto_suggest_box_event_args.rs`, `crates/uno-theme-fluent/tests/contract/AutoSuggestBox.json`, `tracking/upstream-tests/.../Given_AutoSuggestBox.cs.json`.
- Commits exist: `c7be9ec` (Task 1), `593483d` (Task 2).
- Acceptance criteria: `pub struct AutoSuggestBox` count = 1; `QuerySubmitted|SuggestionChosen` = 16; `SuggestionListMaxHeight|TextMemberPath` = 5; `AutoSuggestBox` in tests = 84.

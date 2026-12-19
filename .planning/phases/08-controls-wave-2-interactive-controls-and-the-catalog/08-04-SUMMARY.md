---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 04
subsystem: text-editing
tags: [text-box, text-edit-model, utf16, ime, clipboard, automation-peer, template-contract, ctrl-02, ctrl-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: text_editing family registry and the Phase 8 API-model TextBox types (08-01)
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: automation base and pattern dispatch (07-01/07-15), template-contract suite (07-02), ScrollViewer/Button
  - phase: 06-xaml-loader-fluent-theme-and-readiness-gate
    provides: Clipboard/DataPackage buffer, embedded Fluent TextBox style, HostServices clipboard slots
  - phase: 05-input-focus-gestures-and-popups
    provides: TextInputClient IME seam and utf16_floor
provides:
  - TextEditModel (UTF-8 text, UTF-16 caret/selection, IME composition, clipboard, word/line navigation)
  - TextBox control with caret, selection highlight, clipboard events, context flyout path and IME
  - TextBoxAutomationPeer with the Value pattern and Edit control type
  - TextBox Fluent template contract and the Uno-as-source deviation record
affects: [08-05, 08-06, 08-21]

actuals:
  tokens: 65051
  tasks: 3
  commits: 2
plan_head_before: 4f5f956218c321ef454fdf6f549a0743fa4605be
plan_head_after: d42a151dd3c8d4636488a25da828a892892807b8

tech-stack:
  added: ["uno-appmodel (workspace crate) as a uno-element dependency for Clipboard/DataPackage"]
  patterns:
    - "TextEditModel: UTF-8 storage, UTF-16 public offsets clamped through utf16_floor; insert/delete operate on UTF-16 units with pair-safe truncation"
    - "TextBox state lives in ControlData::extra (TextBoxData); TextInputClient callbacks reach the control through a weak address-keyed thread_local map"
    - "Display TextBlock + 1px caret Border inside a Grid hosted by ContentElement; selection drawn as a TextHighlighter range; caret positioned from TextBlock layout geometry"
    - "Programmatic Text writes go through validate_set (BeforeTextChanging cancel -> typed error) and coerce_value (line-ending normalization + MaxLength)"
    - "Text input priority for accelerators through the ProcessKeyboardAccelerators event's HandledShouldNotImpedeTextInput; a matching custom accelerator suppresses the control's Ctrl+A"

key-files:
  created:
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_editing/text_box_automation_peer.rs
    - crates/uno-theme-fluent/tests/contract/TextBox.json
    - tracking/deviations/08-04-text-input-uno-source.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.ContextFlyout.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox_TextCopies.skia.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleTextBox.cs.json
  modified:
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/Cargo.toml
    - Cargo.lock
    - crates/uno-element/tests/text_input.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json

key-decisions:
  - "Text input source of truth: the checkpoint:decision auto-selected uno-shared-model (auto mode) — one shared TextEditModel ported from Uno's TextViewEditor with a UTF-16 index bridge; WinUI's closed windowless RichEdit is not portable (D-05/D-07)"
  - "TextBox is a Control (not ContentControl); its display TextBlock and caret Border live in a Grid set as ContentElement's content, with selection rendered through TextHighlighter and caret geometry from TextBlock layout"
  - "Line-ending normalization and MaxLength apply to the whole resulting text (Uno CoerceText), matching the upstream TextCopies expectations"
  - "BeforeTextChanging cancel refuses the write with PropertyError::InvalidValue; Select negative values return PropertyError::InvalidValue instead of panicking"
  - "The Fluent Disabled state storyboard is not listed in TextBox.json because its first timeline targets the lazy ElementStub HeaderContentPresenter whose Foreground does not resolve (engine limitation, recorded in the contract notes)"

patterns-established:
  - "A TextInputClient context pointer maps back to its control through a weak thread_local registry removed in drain_class_data"
  - "TextBox accelerator priority uses ProcessKeyboardAccelerators HandledShouldNotImpedeTextInput; custom Ctrl+A accelerators override the control accelerator"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "One shared TextEditModel owns UTF-8 text, UTF-16 caret/selection, IME composition and clipboard; offsets clamp through utf16_floor and surrogate pairs are never split"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#text_edit_model_emoji_surrogate_pairs"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#text_edit_model_paste_at_max_length_truncates_without_splitting_pairs"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#text_box_emoji_surrogate_selection_and_copy"
        status: pass
    human_judgment: false
  - id: D2
    description: "TextBox edits with caret, selection, keyboard navigation, clipboard copy/cut/paste, IME composition and the TextBox events"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_basic_input"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_selection_with_keyboard_no_mod_and_shift"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_copy_paste"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#text_box_ime_composition_over_selection_and_cancel"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_text_with_line_endings_enters_then_it_is_normalized_as_before"
        status: pass
    human_judgment: false
  - id: D3
    description: "TextBoxAutomationPeer exposes the Value pattern and Edit control type; header/placeholder name fallbacks"
    requirement: CTRL-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_text_box_focused_then_value_exposed"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_text_box_is_read_only_then_value_provider_is_read_only"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_header_is_text_block_then_name_is_header_text"
        status: pass
    human_judgment: false
  - id: D4
    description: "Fluent TextBox template contract holds; no awaiting:08-04 tracker row remains; 48 ported rows have passing asserting tests"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/p8-08-04/workspace-test.log --closed-phase 08-04"
        status: pass
    human_judgment: false
  - id: D5
    description: "Caret blink on the dispatcher clock, context flyout open path and command availability"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#text_box_caret_blinks_on_the_dispatcher_clock"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#text_box_context_commands_follow_selection_and_clipboard"
        status: pass
    human_judgment: true
    rationale: "The context flyout opens against the flyout base, but the TextCommandBarFlyout items themselves land in 08-06 and were not exercised here."
---

# Phase 8 Plan 04: Shared TextEditModel and TextBox Summary

**One shared UTF-8/UTF-16 `TextEditModel` (selection, IME composition, clipboard, word/line navigation) behind a Control-based TextBox with caret/selection rendering through TextBlock layout, Value-pattern automation peer, Fluent contract and 48 ported Given_TextBox/Given_AccessibleTextBox rows.**

## Performance

- **Duration:** about 2h
- **Completed:** 2026-12-19
- **Tasks:** 3 (checkpoint decision + tracer + expansion)
- **Files modified:** 22 (11 created, 11 modified)

## Accomplishments

- **Checkpoint decision:** auto-selected `uno-shared-model` (auto mode): Uno's managed TextViewEditor/TextBoxView with a UTF-16 index bridge is the behavioural source; deviation recorded in `tracking/deviations/08-04-text-input-uno-source.md`.
- **TextEditModel** (`text_editing/mod.rs`): UTF-8 storage with UTF-16 public positions; `utf16_floor` clamping, pair-safe truncation and surrogate sanitization; `select`/`select_all`/`set_selection`; line-ending normalization + `MaxLength` on the whole resulting text; code-point/word deletes; caret and word navigation; `Clipboard`/`DataPackage` copy/cut/paste with a 1,000,000-unit paste cap; composition start/update/commit/cancel.
- **TextBox** (`text_editing/text_box.rs`): Control subclass registered in the `text_editing` family slice; `OnApplyTemplate` hosts a display TextBlock, a selection `TextHighlighter` and a 1px caret Border inside `ContentElement`; `PlaceholderTextContentPresenter`/`DeleteButton` wiring; CommonStates/ButtonStates; keyboard editing (arrows, Home/End, Up/Down, Backspace/Delete, Ctrl+word/line, Ctrl+A/C/X/V, Shift-selection, Enter with AcceptsReturn); CharacterReceived typing with surrogate pairing; `BeforeTextChanging` (cancel returns a typed error), `TextChanging`, `TextChanged`, `SelectionChanging`, `SelectionChanged`, `TextControlPaste`/`CopyingToClipboard`/`CuttingToClipboard`; caret blink via `DispatcherTimer`; IME through the Phase 5 `TextInputClient` seam with `notify_caret_changed`; context flyout opens on RightTapped and `command_bar_state`/`execute_command` expose the TextCommandBarFlyout side for 08-06; accelerator priority via `HandledShouldNotImpedeTextInput`.
- **TextBoxAutomationPeer**: `IValueProvider` (Value/IsReadOnly/SetValue), `Edit` control type, empty children, header/placeholder name and help-text fallbacks, Value property-changed event.
- **Contract & tests**: `contract/TextBox.json` against the pinned Fluent `DefaultTextBoxStyle`; 65 new tests in `tests/text_input.rs` (48 ported upstream rows + model/surrogate/IME/caret-blink/clipboard edge tests).
- **Tracker**: five new inventories (Given_TextBox.cs, Given_TextBox.skia.cs, Given_TextBox.ContextFlyout.cs, Given_TextBox_TextCopies.skia.cs, Given_AccessibleTextBox.cs); all `awaiting:08-04` rows across the tracker flipped to ported or re-dispositioned; `Given_ContentControl.cs.json` and `Given_ScrollViewer.cs.json` (not in the plan file list) also cleared.

## Verification

| Gate | Result |
|------|--------|
| `cargo test -p uno-element --test text_input` | 79 passed (77 at tracer + when_paste + style test) |
| `cargo test -p uno-theme-fluent --test template_contract` | 9 passed |
| `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB set) | exit 0, 226 binaries, no failures |
| `cargo clippy -p uno-element --all-targets -- -D warnings` | clean |
| `cargo xtask template-contract --check`, `stub-gate`, `core-purity` | pass |
| `cargo xtask port-status --check --test-log ... --closed-phase 08-04` | exit 0 (48/48 ported passing) |

Tests ran with `UNO_SKIA_LIB` pointing at the main checkout's `libSkiaSharp.dll`.

## Task Commits

1. Task 1: `1a8b4cf` feat(text): shared TextEditModel and TextBox (CTRL-02)
2. Task 2: `d42a151` feat(text): TextBox context flyout and clipboard events (CTRL-02)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing] uno-element had no access to the Phase 6 Clipboard buffer**
- **Found during:** Task 1
- **Issue:** `Clipboard`/`DataPackage` live in `uno-appmodel`, which `uno-element` did not depend on.
- **Fix:** added the workspace crate `uno-appmodel` to `crates/uno-element/Cargo.toml` (acyclic; no external dependency) and used its buffer for copy/cut/paste.
- **Files:** `crates/uno-element/Cargo.toml`, `Cargo.lock`
- **Commit:** `1a8b4cf`

**2. [Rule 1 - Bug] Line-ending normalization had to apply to the whole resulting text**
- **Found during:** Task 1 tests (`when_text_with_line_endings_enters_then_it_is_normalized_as_before`)
- **Issue:** normalizing only the inserted string left trailing text after a line break in a single-line box, contradicting Uno's `CoerceText` (and the upstream expectations).
- **Fix:** `replace_selection` normalizes/truncates the whole resulting text and clamps the caret through `utf16_floor`.
- **Commit:** `1a8b4cf`

**3. [Rule 1 - Bug] Buffered high surrogate was dropped when the text did not change**
- **Found during:** emoji test
- **Issue:** `apply_model_op` discarded the mutated `pending_high` when the op returned false; emoji typing produced U+FFFD.
- **Fix:** commit `pending_high` when the op returns false (and restore it on a cancelled write).
- **Commit:** `1a8b4cf`

**4. [Rule 3 - Blocking] Fluent Disabled state cannot apply through the lazy ElementStub**
- **Found during:** template contract
- **Issue:** the Disabled storyboard's first timeline targets `HeaderContentPresenter` (an `ElementStub`), whose `Foreground` does not resolve; `Storyboard::begin` aborts the whole storyboard. HeaderContentPresenter/DescriptionPresenter are ElementStubs at apply time and `UseSystemFocusVisuals`' ThemeResource resolves unset.
- **Fix:** contract lists the real parts (BorderElement, ContentElement, PlaceholderTextContentPresenter, DeleteButton), the applicable states and the unresolved keys; limitation recorded in the contract notes and the deviation. No engine change (out of plan scope).
- **Commit:** `1a8b4cf`

**5. [Scope] Task 2 code landed in the Task 1 commit**
- **Found during:** implementation
- **Issue:** clipboard events, the context flyout path, accelerator priority and the extra tracker tests live in the same files as the tracer and could not be split cleanly without rewriting history.
- **Fix:** Task 2's commit carries the three remaining inventories and all tracker dispositions; the Task 2 production code and tests are in `1a8b4cf`. Noted here.
- **Commit:** `d42a151`

**6. [Scope] Extra tracker rows cleared**
- `Given_ContentControl.cs.json` (2 rows) and `Given_ScrollViewer.cs.json` (1 row) still carried `awaiting:08-04` although the plan's Task 2 file list omitted them; `port-status --closed-phase 08-04` requires none remain. Dispositioned `n/a` with reasons (ContentControl.FindName does not search a content element's template namescope; ScrollViewer pointer focus-on-empty-space is not ported).
- `Given_TextBox.cs.json` / `Given_TextBox.skia.cs.json` were created by an equivalent inventory script because `port-status --capture` aborts on pre-existing stale citations (as in 08-02/08-15); blob ids taken from `git rev-parse 2644c82a6f:<path>`.

## Not delivered as planned

- **Pointer-driven caret placement/selection** (tap, drag, double/triple-tap, touch flyouts) is not ported; those upstream rows are `n/a`.
- **Undo/redo, spell-check, template recycling, MaxLines** are not ported; those rows are `n/a`.
- **TextCommandBarFlyout** items land in 08-06; the ContextFlyout command rows are `awaiting:08-06` and `TextBox::command_bar_state`/`execute_command` wire the TextBox side.
- **Disabled visual state** is not in TextBox.json until ElementStub forwards deferred properties (see deviation 4).

## Known Stubs

None.

## Threat Flags

None. T-08-05/T-08-06 are mitigated: offsets clamp through `utf16_floor`, unpaired surrogates become U+FFFD, truncation never splits pairs, paste is plain text capped at 1,000,000 units and `MaxLength`, `Select` negative values return `PropertyError::InvalidValue`, and no text is logged or persisted. No `RefCell` borrow is held across client/event callbacks; the peer holds its owner weakly.

## Self-Check: PASSED

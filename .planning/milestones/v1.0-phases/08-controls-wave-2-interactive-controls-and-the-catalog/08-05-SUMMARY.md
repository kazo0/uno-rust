---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 05
subsystem: text-editing
tags: [password-box, number-box, text-edit-model, masking, ime, validation, expression-parser, automation-peer, template-contract, ctrl-02, ctrl-04]
status: complete

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: TextEditModel and TextBox (08-04), Phase 8 API-model NumberBox types (08-01)
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: automation base and pattern dispatch, template-contract suite, RepeatButton, ItemsRepeater
  - phase: 05-input-focus-gestures-and-popups
    provides: TextInputClient seam and the password input scope (IME disabled)
provides:
  - PasswordBox on the shared TextEditModel with masked display, reveal button, password input scope
  - PasswordBoxAutomationPeer (Edit, IsPassword, masked Value pattern)
  - NumberBox wrapping the InputBox TextBox with coercion, validation, expressions, spin buttons
  - NumberBoxParser (expression evaluation, invariant decimal parse/format) with typed rejection
  - NumberBoxAutomationPeer (Spinner, RangeValue)
  - PasswordBox and NumberBox Fluent template contracts
affects: [08-06, 08-09, 08-21]

actuals:
  tokens: 46368
  tasks: 3
  commits: 3
plan_head_before: c36a9ff5b0fb965837d92d388ddc482e19808cb1
plan_head_after: 0167711ef3150e7750b4ab03cd54a1496ce5fc2c

tech-stack:
  added: []
  patterns:
    - "PasswordBox mirrors TextBox's ControlData::extra + weak thread_local client registry, with the display TextBlock showing one PasswordChar per UTF-16 unit so model offsets map 1:1 onto the display"
    - "NumberBox drives its template parts (InputBox TextBox, spin RepeatButtons, UpDownPopup) by name and listens on the TextBox KeyDown with handled-events-too in place of WinUI's PreviewKeyDown"
    - "NumberFormatter modelled as a NumberBoxFormatter of fn pointers (format_double/parse_double) instead of WinRT INumberFormatter2/INumberParser objects"
    - "Parsed values pass an is_finite gate; failures are kept as NumberBoxInputState::Invalid(NumberParseError) and never panic"

key-files:
  created:
    - crates/uno-element/src/text_editing/password_box.rs
    - crates/uno-element/src/text_editing/password_box_automation_peer.rs
    - crates/uno-element/src/text_editing/number_box.rs
    - crates/uno-element/src/text_editing/number_box_automation_peer.rs
    - crates/uno-element/src/text_editing/number_box_parser.rs
    - crates/uno-theme-fluent/tests/contract/PasswordBox.json
    - crates/uno-theme-fluent/tests/contract/NumberBox.json
    - crates/uno-theme-fluent/tests/text_fluent.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_PasswordBox.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_PasswordBox.skia.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NumberBox.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NumberBox_UITest.cs.json
  modified:
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/tests/text_input.rs
    - crates/uno-element/tests/items_repeater_scroll.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleTextBox.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater.cs.json

key-decisions:
  - "PasswordBox masks one PasswordChar per UTF-16 code unit (Uno TextBoxView.UpdateDisplayBlockText, text.Length), resolving the plan's flagged code-point assumption in favour of the upstream source; the peer's masked Value is also per UTF-16 unit"
  - "PasswordChar must be exactly one UTF-16 unit; anything else is PropertyError::InvalidValue (Uno throws ArgumentException)"
  - "PasswordBox Ctrl+C/Ctrl+X/Ctrl+Insert never touch the clipboard; Paste is allowed through the Paste event (Uno TextBoxCore IsPassword early returns)"
  - "NumberBoxAutomationPeer exposes RangeValue only, as WinUI and Uno do; the plan's 'Value' is RangeValue.Value, and the textual value stays on the inner TextBox's own Value pattern"
  - "Division by zero and overflowing results are rejected as NumberParseError::NonFinite instead of WinUI's Value=NaN (T-08-08 requires no non-finite Value from parsing)"
  - "NumberBoxParser lives in its own number_box_parser.rs (one upstream file to one Rust file, CLAUDE.md) although the plan listed only number_box.rs"
  - "The two Dark-theme Fluent NumberBox rows are awaiting:08-21 (theme walk), not ported or n/a: a Fluent TextBox template part does not re-resolve ThemeResources under a Dark RequestedTheme ancestor"

patterns-established:
  - "A template-part handler finds its owning control by walking parent() to the control's TypeIndex (reveal button, spin buttons, InputBox key handlers)"

requirements-completed: [CTRL-02, CTRL-04]

coverage:
  - id: D1
    description: "PasswordBox edits through the shared TextEditModel with masked rendering, PasswordChar/PasswordRevealMode/IsPasswordRevealButtonEnabled reveal behaviour, MaxLength coercion and PasswordChanged"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_password_box_text_revealed"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#password_box_reveal_modes_and_prefilled_password"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_max_length_matches_text_box"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#password_box_masks_surrogate_pairs_per_utf16_unit"
        status: pass
    human_judgment: false
  - id: D2
    description: "PasswordBox never exposes the password: no clipboard copy/cut, no string property leaks it, IME stays off via the password scope, peer Value is masked and IsPassword is true (T-08-07)"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_copy_cut_does_not_leak_password"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_password_is_not_reachable_as_text"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#password_box_focus_turns_the_ime_off_with_the_password_scope"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_automation_does_not_expose_password"
        status: pass
    human_judgment: false
  - id: D3
    description: "NumberBox wraps the InputBox TextBox: Value/Minimum/Maximum coercion, ValueChanged args, spin buttons and wrap, keyboard stepping, AcceptsExpression grammar, custom formatter"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_minimum_maximum_value_are_coerced"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_spin_buttons_is_enabled_reflects_value_state"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#when_accepts_expression_evaluates"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#number_box_keyboard_steps_and_commits"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#number_box_should_apply_custom_formatter"
        status: pass
    human_judgment: false
  - id: D4
    description: "NumberBox rejects NaN/inf spellings, overflow and division by zero with a typed NumberBoxInputState and never panics; ValueChanged re-entrancy holds no borrow"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#number_box_rejects_non_finite_and_unparseable_text"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#number_box_value_changed_reentrancy"
        status: pass
      - kind: unit
        ref: "crates/uno-element/src/text_editing/number_box_parser.rs#division_by_zero_and_overflow_are_non_finite"
        status: pass
    human_judgment: false
  - id: D5
    description: "Fluent contracts hold for PasswordBox and NumberBox; peers report Value+IsPassword (PasswordBox) and RangeValue (NumberBox); no awaiting:08-05 row remains"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_input.rs#number_box_peer_reports_range_value"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 08-05"
        status: pass
    human_judgment: false
---

# Phase 8 Plan 05: PasswordBox and NumberBox Summary

**PasswordBox on the shared TextEditModel (masked display, Peek/Hidden/Visible reveal, password IME scope, no clipboard leak, masked IsPassword peer) and NumberBox wrapping its InputBox TextBox (range coercion, ValueChanged, spin buttons, keyboard stepping, expression parser with typed rejection of non-finite input, RangeValue Spinner peer), with Fluent contracts and 35 ported upstream rows.**

## Performance

- **Duration:** about 1h50m
- **Completed:** 2026-12-19
- **Tasks:** 3 (tracer + 2 auto)
- **Files modified:** 19 (12 created, 7 modified)

## Accomplishments

- **PasswordBox** (`password_box.rs`): Control subclass registered in the text-editing slice (TypeIndex 351). Password (coerced single-line + MaxLength), PasswordChar (one UTF-16 unit, typed error otherwise), PasswordRevealMode, IsPasswordRevealButtonEnabled, PlaceholderText, CanPasteClipboardContent; PasswordChanged and Paste events; keyboard editing/navigation, CharacterReceived typing, paste; `RevealButton` reveals while pressed (handled events too); ButtonStates follow Uno's `_isButtonEnabled` rules (a pre-filled password in Peek cannot be revealed); input scope `Password` keeps the IME off; caret blink and selection highlight as TextBox. `command_bar_state` gives 08-06 the PasswordBox command availability (never Cut/Copy).
- **PasswordBoxAutomationPeer**: Edit leaf, `IsPassword` true, Value pattern masked to `•` per UTF-16 unit, SetValue writes Password, header/placeholder name fallback.
- **NumberBox** (`number_box.rs`): Control (TypeIndex 1095) with IDL defaults; Value/Minimum/Maximum coercion under the `m_valueUpdating` guard; ValueChanged with `NumberBoxValueChangedEventArgs`; ValidateInput/UpdateTextToValue/UpdateValueToText; ValidationMode; IsWrapEnabled; spin buttons (inline and popup) step by SmallChange; Up/Down/PageUp/PageDown on the TextBox; Enter validates and Escape restores on KeyUp; SpinButtonStates (NumberBox and TextBox), Up/DownSpinButtonEnabledStates, CommonStates; GotFocus selects all and opens the Compact popup; LostFocus validates.
- **NumberBoxParser** (`number_box_parser.rs`): tokenizer, infix-to-postfix and postfix evaluation ported from NumberBoxParser.cpp; invariant decimal parse/format standing in for the default DecimalFormatter; 10-significant-digit display rounding; `NumberParseError::{Unparseable, NonFinite}`.
- **NumberBoxAutomationPeer**: Spinner, RangeValue (Value/Minimum/Maximum/SmallChange/LargeChange, writable), RangeValue.Value property-changed event.
- **Contracts and tests**: `contract/PasswordBox.json`, `contract/NumberBox.json`; 43 new tests in `tests/text_input.rs`, one in `items_repeater_scroll.rs`, one Fluent integration test in `uno-theme-fluent/tests/text_fluent.rs`, and 7 module unit tests.
- **Tracker**: four new inventories (Given_PasswordBox.cs 12 ported + 1 n/a; Given_PasswordBox.skia.cs 1 ported + 2 n/a; Given_NumberBox.cs 1 ported + 1 awaiting:08-21; Given_NumberBox_UITest.cs 6 ported); all 11 pre-existing `awaiting:08-05` rows dispositioned (Given_TextBox.skia 3 ported, 3 n/a touch, 1 re-tagged awaiting:08-06; Given_AccessibleTextBox 1 ported, 1 n/a WASM DOM; Given_ItemsRepeater 1 ported; Given_ElementTheme 1 awaiting:08-21).

## Verification

| Gate | Result |
|------|--------|
| `cargo test -p uno-element --test text_input` | 122 passed (79 before this plan) |
| `cargo test -p uno-element --lib text_editing` | 7 passed |
| `cargo test -p uno-element --test items_repeater_scroll` (new row) | pass |
| `cargo test -p uno-theme-fluent --test template_contract` | 9 passed (PasswordBox and NumberBox contracts included) |
| `cargo test -p uno-theme-fluent --test text_fluent` | 1 passed |
| `cargo clippy -p uno-element -p uno-theme-fluent --all-targets -- -D warnings` | clean |
| `cargo xtask template-contract --check`, `stub-gate`, `core-purity` | pass |
| `cargo xtask port-status --check --closed-phase 08-05` (runs the workspace tests itself) | exit 0, no violations |

Tests ran with `UNO_SKIA_LIB` pointing at the main checkout's `.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`. An earlier `port-status --check` run without `UNO_SKIA_LIB` reported 433 "not passing" rows in Skia-backed crates; those were the missing Skia binary, not this plan, and disappeared once it was set.

## Task Commits

1. Task 1 (tracer): `98ad3df` feat(text): PasswordBox on shared model (CTRL-02)
2. Task 2: `336e8a6` feat(text): NumberBox with validation and spin buttons (CTRL-02)
3. Task 3: `0167711` test(text): PasswordBox and NumberBox ported rows and peers (CTRL-04)

Tracer gate: Task 1's automated verify re-ran green before expansion.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `template-contract --extract` cannot read either control's template**
- **Found during:** Task 1 / Task 2
- **Issue:** `--extract` reads `PriorityDefault/<Type>_themeresources.xaml` and `dxaml/lib/<Type>_Partial.cpp`; PasswordBox's style is in `Priority02/` and NumberBox's is `PriorityDefault/NumberBox.xaml` with its code in `controls/dev/NumberBox/NumberBox.cpp`.
- **Fix:** both contracts were curated by hand from the pinned blobs (as 08-04 did for TextBox). Template limits are recorded in each contract's notes: Disabled/CommonStates not listed (lazy `HeaderContentPresenter` ElementStub), NumberBox `SpinButtonsPopup` not listed (re-applies the InputBox's existing style), PasswordBox's TextCommandBarFlyout properties 4226/1702 unresolved until 08-06.
- **Commits:** `98ad3df`, `336e8a6`

**2. [CLAUDE.md] `number_box_parser.rs` added**
- **Issue:** the plan put everything NumberBox in `number_box.rs`; the project rule is one upstream file to one Rust file, and NumberBoxParser.cpp is a separate upstream file.
- **Fix:** `crates/uno-element/src/text_editing/number_box_parser.rs` (with its own unit tests).
- **Commit:** `336e8a6`

**3. [Scope] Inventories created in Tasks 1 and 2, not Task 3**
- `password_box.rs` and `number_box.rs` cite their test files in `Tests:` headers, so `port-status --check` needs the inventories as soon as those files exist. All four were written with a capture-equivalent script (sorted, deduplicated `[TestMethod]` names, blob ids from `git rev-parse 2644c82a6f:<path>`), as in 08-02/08-04/08-15.

**4. [Scope] Extra files outside the plan list**
- `crates/uno-element/tests/items_repeater_scroll.rs`: the `awaiting:08-05` row `When_NumberBox_In_Repeater_Then_CanFocus_And_Edit` lives in Given_ItemsRepeater.cs, which that file cites; ported there with a code-built item factory standing in for the XAML DataTemplate.
- `crates/uno-theme-fluent/tests/text_fluent.rs`: a Fluent integration test (InputBox under `NumberBoxTextBoxStyle`, Light placeholder colour, value on the display block). It does not claim either upstream Dark-theme row.

**5. [Tracking] Dark-theme rows are `awaiting:08-21`, not ported or n/a**
- The plan said to flip `When_NumberBox_Focused_In_Dark_Theme_Text_Is_Light` to `ported` or `n/a`. Porting it against the real Fluent template showed an engine gap: a plain Fluent TextBox's placeholder stays `#9E000000` under a `RequestedTheme=Dark` ancestor, so the InputBox text and placeholder never go light. That is a theme-walk limitation rather than a non-applicable test, so both it and `When_NB_Fluent_And_Theme_Changed` are `awaiting:08-21` (08-21 reconciles Given_ElementTheme and the theme passes). 08-11 edits other rows of Given_ElementTheme.cs.json in parallel, so a merge conflict there is expected.

**6. [Tracking] `When_PasswordBox_ContextFlyout_Commands_Available` is `awaiting:08-06`**
- It asserts the TextCommandBarFlyout items, which 08-06 adds. The PasswordBox side (`PasswordBox::command_bar_state`, no Cut/Copy) is wired and tested here.

**7. [Plan wording] NumberBoxAutomationPeer exposes RangeValue only**
- WinUI's NumberBoxAutomationPeer.cpp and Uno's port return a pattern only for RangeValue. The plan's "reports Value and RangeValue" is met as RangeValue.Value; the text value is on the inner TextBox's own peer. No Value pattern was added, to stay faithful to WinUI.

**8. [Flagged assumption resolved] Masking unit**
- The plan flagged "masks by code point count". Uno masks per UTF-16 unit (`new string(passwordChar, text.Length)`), which also keeps model offsets aligned with the display; the port follows Uno and tests a surrogate-pair password (`password_box_masks_surrogate_pairs_per_utf16_unit`).

**9. [T-08-08] Division by zero is rejected**
- WinUI's parser returns `NaN` for `x / 0` and stores it as `Value`. Here a non-finite result is `NumberParseError::NonFinite` and Value is left alone, as the threat model requires.

## Not delivered as planned

- **Pointer-driven reveal through real input injection, touch selection and the touch flyout** are not ported (the reveal test raises PointerPressed/Released on `RevealButton` directly); the touch rows are `n/a` as for TextBox in 08-04.
- **NumberBox:** PointerWheelChanged stepping, the `InputScope` default (`Number`), the popup's ThemeShadow, localized spin-button names and the UIA name forwarding to the TextBox (`ReevaluateForwardedUIAProperties`) are not ported; culture-aware DecimalFormatter is replaced by an invariant parse/format.
- **Fluent Dark-theme NumberBox rows** wait on 08-21 (deviation 5).

## Known Stubs

None.

## Threat Flags

None. T-08-07: the password is never logged or persisted, never placed on the clipboard, never readable through another string property or the peer (masked Value), and the IME stays disabled via the password scope; tests use fixed dummy passwords only. T-08-08: parsing rejects NaN/Infinity spellings, exponents, overflow and division by zero with `NumberBoxInputState::Invalid(..)` and never panics; programmatic infinities clamp into range under InvalidInputOverwritten.

## Self-Check: PASSED

All created files exist; commits 98ad3df, 336e8a6 and 0167711 are ancestors of HEAD.

---
phase: quick-261220-s6r
plan: 01
subsystem: text-editing
tags: [debug, number-box, validation]
plan_head_before: 82a8314916f570410c4dee96cbedc68d322d696c
completed: 2026-12-20
status: complete
---

# Redact editor diagnostics and reject non-finite expression values

Plan `5cc07c99` covers Phase 8 review findings WR-02 and WR-03.

## WR-02

Before the fix, the model and event tests failed on the committed and proposed dummy markers. Commit `7244a589` limits Debug to the selection bounds on TextEditModel and the cancellation flag on TextBoxBeforeTextChangingEventArgs. Tests check ordinary and pretty formatting for all three dummy markers, including active IME composition. The handler can still read NewText and cancel the write.

The read-only references were Uno `2644c82a6f` in `src/Uno.UI/UI/Xaml/Controls/TextBox/` (TextViewEditor.cs lines 11–30 and TextBoxBeforeTextChangingEventArgs.cs lines 9–17) and WinUI `14364e6c` in `src/dxaml/xcp/` (core/native/text/Controls/TextBoxView.h line 62 and dxaml/lib/winrtgeneratedclasses/TextBoxBeforeTextChangingEventArgs.g.cpp lines 48–80). The Rust formatting change preserves the editing and event contracts.

## WR-03

Before the fix, the two new standalone parser tests returned `Ok(0.0)` for overflow in a denominator. The integration test observed `Valid(0.0)` for `1 / (10 ^ 400)`. Commit `4b81398d` checks each operand and operation result before pushing it onto the evaluation stack. A missing trailing operand fails tokenization with Unparseable. Parser tests also exercise a custom parser returning NaN, an invalid fractional power hidden by a zero exponent, and a finite expression.

Uno `2644c82a6f` in `src/Uno.UI/UI/Xaml/Controls/NumberBox/` (NumberBoxParser.cs lines 201–285 and NumberBox.mux.cs lines 506–550) and WinUI `14364e6c` in `src/controls/dev/NumberBox/` (NumberBoxParser.cpp lines 182–266 and NumberBox.cpp lines 479–523) use postfix evaluation and restore invalid input only in InvalidInputOverwritten mode. Typed non-finite rejection follows this port's T-08-08 requirement. The existing control error path needed no change. With either an overflowing decimal literal or a nested power, both modes retain Value 4 and report Invalid(NonFinite). Disabled keeps the expression and InvalidInputOverwritten restores the text to 4.

## Verification

Used the private `quick-s6r` Cargo target on Windows, one job, incremental compilation and debug info disabled, test optimization level 1 and the supplied SkiaSharp 4.159.0 DLL.

- Standalone parser tests via `rustc --edition=2024 --test` went from 3 passed and 2 failed to 5 passed.
- The three focused integration cases failed before the changes and passed in the full text input suite afterward.
- `cargo test --locked -p uno-element --test text_input --lib --quiet` passed 118 library and 173 text input tests, with none ignored.
- `cargo build --locked -p uno-element` passed.
- `cargo clippy --locked -p uno-element --all-targets -- -D warnings` passed.

Verification covered the Windows crate build and automated tests. The parent owns the workspace gate. No WebAssembly or manual desktop run was performed.

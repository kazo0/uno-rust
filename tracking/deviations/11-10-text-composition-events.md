kind: behaviour
files: crates/uno-element/src/text_editing/text_box.rs, crates/uno-element/src/text_editing/password_box.rs, crates/uno-element/src/text_editing/text_event_args.rs, crates/uno-element/src/text_input.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.IME.cs; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.Input.cs:1588; winui@14364e6c src/dxaml/xcp/core/native/text/Controls/PasswordBox.cpp:368-440
reason: the port shows an open composition in the box but writes it to `Text` only at the commit (08-04), and it raises `TextChanged` synchronously. Uno writes every update to `Text` and queues `TextChanged`. The parser of the port does not mark an element as owned while it sets its attributes.
evidence: crates/uno-element/tests/text_events.rs; crates/uno-element/tests/text_input.rs (text_box_set_text_during_a_composition_restarts_the_ime)

`TextCompositionStarted`, `TextCompositionChanged` and `TextCompositionEnded` follow Uno: the start index is the selection start when the composition begins, it stays there when the selection moves, all values are UTF-16 code units, and a read-only box raises nothing. A commit without a composition raises Started and Ended around the text, as Uno's hosts do (X11ImeTextBoxExtension.cs:127-138). Any other change of the text ends the composition; then the core turns the host's IME state off and on again (Uno `RestartSession`), and the next update starts a new composition.

The port differs from Uno in these points:

1. During a composition `Text` has the old text, so a handler of `TextCompositionChanged` does not find the composed text at `StartIndex`. The caret and `SelectionStart` do not move with the composition.
2. When the composition ends without a commit, `TextCompositionEnded` has length 0, because nothing of it is in `Text`. Uno gives the composed length when the focus leaves the box (it keeps the text) and when other code sets `Text`. A commit always reports the length of the committed text, also when `BeforeTextChanging` refuses it or `MaxLength` shortens it, so the length can be more than what is in `Text`. This is not a difference: Uno passes `committedText.Length` too (`OnImeCompositionCompleted`, TextBoxCore.IME.cs:269-292).
3. After a commit `TextChanged` comes before `TextCompositionEnded`. In Uno the queued `TextChanged` comes after it.
4. A cancelled composition leaves the text it would have replaced. Uno has deleted that selection.
5. A partial result, where the IME commits a prefix and goes on, raises Changed again with a new start index in Uno. The port raises Ended for the prefix, then Started and Changed for the rest.
6. A box that becomes read-only during a composition drops the committed text and raises Ended with length 0.
7. Key presses that reach the box during a composition are handled. Uno's TextBox swallows them; in the port the hosts keep the keys of the IME away.
8. The hosts do not force the IME to drop a composition that the core has ended. Win32 disassociates the input context and associates it again; Uno also calls `ImmNotifyIME(CPS_COMPLETE)`. The browser host sees only the last IME state of a call, so its composition goes on. The next update or commit then starts a new composition at the caret. None of this has run against a real IME.

`PasswordBox.PasswordChanging` follows WinUI: it comes right before every `PasswordChanged`, and its arguments do not carry the password. WinUI raises neither event while the parser sets `Password` from markup (PasswordBox.cpp:403). The port raises both.

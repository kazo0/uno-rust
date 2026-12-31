# Deferred items of phase 14

| Found in | Item | Where |
| --- | --- | --- |
| 14-04 | `TextCompositionEnded` gives the length of the text that the input method sent, not of the text that is in the box. A commit of `x\r\ny` says 4; the box got 3 characters, or 1 without `AcceptsReturn`. It was so before the plan. Uno has an open issue about CR LF in a composition: [unoplatform/uno#26797](https://github.com/unoplatform/uno/issues/26797). | crates/uno-element/src/text_editing/text_box.rs, `on_composition_committed` |
| 14-07 | `KeyRoutedEventArgs.KeyStatus.WasKeyDown` of a `KeyUp` is false. WinUI sets it for every key up (`KeyboardInputProcessor.cpp:245-253`). Plan 14-07 corrected it only for the access keys, where it made one Alt+letter count twice; the value that an app reads is as before. | crates/uno-element/src/keyboard.rs, `key_status_from_input` |
| 14-07 | The access key of a `Hyperlink` in a `TextBlock` does nothing: the key is not handled and nothing is clicked. It was so before the plan. WinUI clicks the link through its peer. The peer exists here, but the scope of the access keys does not find the link, and `invoke_automation_action` takes only a `UIElement`. | crates/uno-element/src/access_keys, crates/uno-element/src/keyboard_automation_invoker.rs |

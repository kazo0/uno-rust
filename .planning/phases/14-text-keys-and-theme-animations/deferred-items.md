# Deferred items of phase 14

| Found in | Item | Where |
| --- | --- | --- |
| 14-04 | `TextCompositionEnded` gives the length of the text that the input method sent, not of the text that is in the box. A commit of `x\r\ny` says 4; the box got 3 characters, or 1 without `AcceptsReturn`. It was so before the plan. Uno has an open issue about CR LF in a composition: [unoplatform/uno#26797](https://github.com/unoplatform/uno/issues/26797). | crates/uno-element/src/text_editing/text_box.rs, `on_composition_committed` |

# Deferred items of phase 13

| Found in | What | State |
| --- | --- | --- |
| 13-03 | A ListBox whose ScrollViewer gets a new template after it was loaded does not scroll any more: its offset and its `ScrollableHeight` stay 0. A test that only sets the template again and calls ChangeView shows it, also with the source of `4432dfb7`, before plan 13-03. | open, cause not looked for |
| 13-04 | After two fingers, the coast of the last one has a wrong speed. The speed tracker of the presenter gets `position`, which is the centre with two fingers and the finger with one, so the change looks like a fast movement. Measured: one finger coasts 85 px; after a second finger 60 px below lifted 32 ms before, 644 px; 60 px above, 44 px the other way. Clearing the tracker in `dm_on_delta` when `pointer_count` changes should end it (not tried). The presenter was closed for 13-04. | open, for 13-06 |

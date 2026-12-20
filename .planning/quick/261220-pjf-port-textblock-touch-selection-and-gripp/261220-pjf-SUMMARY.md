---
phase: quick-261220-pjf
plan: 01
subsystem: textblock
tags: [touch, selection, grippers, skia, port-status]
plan_head_before: b80fd57e90165395eb83d45da0865bb8707e3b70
completed: 2026-12-20
status: complete
---

# Quick 261220-pjf — TextBlock touch selection and grippers

The seven single-finger cases identified in quick 261220-ovl pass through headless window input. The test helpers send one contact at a time, release between gestures and check the actual popup children's pointer capture during thumb input.

| Given_TextBlock.cs line | Case | Evidence in target/affected.log |
|---|---|---|
| 1584 | TappedFinger_Then_SelectsWord | L664. Quarter-width tap selects `hello ` at UTF-16 offsets [0, 6), opens both handles and paints the first word. |
| 1614 | Finger_DragGripper_ExtendsSelection | L656. Drag the end handle's centre one block width in 20 ms steps. The full [0, 9) range and all ten highlight slices are selected. |
| 1657 | Tap_Gripper_Keeps_Selection | L663. Tap two DIPs above the thumb bottom. Both handles stay open and the same text and range remain selected. |
| 1698 | Disabled_Hides_Grippers | L666. Disable selection after a tap. Both popups close, the open list empties and the highlight disappears. |
| 1734 | Scrolled_Out_Of_View_Then_Hides_Grippers | L671. In a 320×150 ScrollViewer with an 800 DIP spacer, both popup states and both painted thumb rings follow the 0 → 400 → 0 offsets. |
| 2263 | TouchScroll_Then_DoesNotSelectText | L693. Pan up 300 DIPs in a 150×300 ScrollViewer with 4,096 wrapped phrases and inertia off. The offset advances over 250 DIPs and the range stays empty. |
| 2295 | TouchScroll_Then_DoesNotAlterSelection | L680. Mouse drag from x=5 to x=145, release, then perform the same pan. The original nonempty text and exact range survive. |

## Implementation

WinUI `14364e6c` TextSelectionManager.cpp (1034, 2451, 2825) supplies the tap, crossover and popup model. Uno `2644c82a6f` TextBlock.cs (1096, 2164, 2304), TextSelectionGripperPresenter.cs and CaretWithStemAndThumb.cs supply word selection, drag offset, the one-DIP anchor probe and thumb geometry. The first run selected text but opened no handles. Reading the current FocusState handles taps arriving before the queued GotFocus refreshes the highlight flag. L573 verifies mouse dismissal after touch and L575 verifies crossing the other endpoint without losing capture.

The Rust port uses the routed tap recognizer and updates popup transforms on selection and LayoutUpdated. The managed presenter invalidates arrange on scroll. Transform-only animation between layouts and the touch selection toolbar are outside these tests. This work covers TextBlock's pair of handles. Multi-contact input and ProtectedCursor remain out of scope.

## Tracking and verification

The nine names and inventory metadata match the disposable capture-2bcf3bf inventory and pinned Uno blob `b982c5423508922edc3bc8a66386023204985f51`. Removing the additions reproduces the prior inventory byte for byte. Seven rows are ported. Only the two hyperlink hover cases at lines 1442 and 1478 await v2 per the owner's ProtectedCursor decision.

- `cargo test --locked -p uno-element --no-fail-fast --lib --test text_input --test text_block --test text_block_automation --test commands --test flyout --test flyouts --test popup --test scroll_viewer --test pointer_capture --test gestures --test pointer` passed 661 tests with zero failed or ignored. Local log SHA-256 `fca7cf2915f3b494a67da6351a22553371044e617706158ab123eedb69e8d2dd`.
- `cargo build --locked -p uno-element`, `cargo clippy --locked -p uno-element --all-targets -- -D warnings`, `cargo xtask stub-gate` and `git diff --check` passed.
- `cargo xtask port-status --check --test-log target/pjf-combined.log` passed with 73/90 ported and 73/73 passing for text_selection.rs. The parent merged-p26-combined.log precedes the fresh affected run. No full workspace build or test run was requested.

Local commits before this summary were `d43d0c82` (plan), `cc7dd0b6` (scroll tests), `37dd42c1` (selection and grippers) and `f333d1cb` (inventory).

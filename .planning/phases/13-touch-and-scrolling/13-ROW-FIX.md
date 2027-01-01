# Two faults of a finger, fixed after plan 13-10

Upstream commits: WinUI `14364e6c`, Uno `2644c82a6f`.

| Part | Commit |
| --- | --- |
| 1. The row where a drag began stays grey | `55ae60a8` |
| 2. A finger whose release got lost (T-13-31) | `fb690239` |

# Part 1: the row where a drag began stays grey

## Cause

When a pan starts, the input manager takes the finger from the elements (`steal_pointer`). It raised PointerCanceled, and then
PointerCaptureLost only when an element had captured the pointer. A Button captures, a list row does not. The row ends its pressed look at
PointerExited and at PointerCaptureLost, and it heard neither. `process_cancel`, for a finger that the system takes away, had the same gap.

## What WinUI and Uno do

- **WinUI** raises PointerCanceled (PointerInputProcessor.cpp:395-420). Then it releases the capture, and when nothing was captured it
  raises PointerCaptureLost all the same, on the element under the finger (:423-470, the condition is at :442). No handler can capture the
  pointer at that time. No PointerExited follows (:675-677).
- **Uno** raises PointerCaptureLost in the same case (`forceCaptureLostEvent`, UIElement.Pointers.cs:1343-1345 and :1701-1711, called from
  DirectManipulation.cs:439 and InputManager.Pointers.Managed.cs:746-790). It raises no PointerCanceled there.
- The items end their look at that event: ListBoxItem_Partial.cpp:232-267, ListViewBaseItem_Partial.cpp:1100.

## Fix

- `pointer_capture::end_taken_pointer` drops the state of the pointer, releases its capture, and raises PointerCaptureLost once: on the
  owner of the capture, or else on the innermost element that the finger was over. `steal_pointer` and `process_cancel` both use it.
- That alone repairs ListBoxItem, ListViewItem, GridViewItem, ComboBoxItem, ListViewHeaderItem, ComboBox and MenuFlyoutItem.
- TabViewItem, TextBox and PasswordBox had no handler for it. They now end their look at PointerCanceled. How that differs from upstream is in
  `tracking/deviations/13-10-a-taken-pointer.md`.
- Button, RepeatButton, CheckBox, RadioButton, ToggleSwitch and NavigationViewItem were right before.
- `ListViewBaseItem::OnPointerCanceled` of WinUI was not ported: it only stops a pending tap, and the CaptureLost that always follows does
  the rest here.

## What stays as it is

- **MenuFlyoutSubItem, and the thumb of a Slider after a cancel,** keep PointerOver. WinUI has the same: both wait for PointerExited
  (CascadingMenuHelper.cpp:194-201, Thumb_Partial.cpp:232-250). A Slider keeps its finger, so a pan never takes it.
- **ListView and GridView draw no Pressed and no PointerOver** in the port at all. That is older, and not part of this. For them the fault
  was another one: an item that stayed pressed was selected by any release over it, also of a mouse that was pressed elsewhere.

Both are new rows in `deferred-items.md`.

## Red run, with the source before the fix

```
a_row_hears_that_its_finger_was_taken
  by a pan: true: ["Pressed"]                       PointerCaptureLost: 0 instead of 1
an_item_from_which_the_finger_is_taken_is_not_pressed
  ListView, by a pan: true                          SelectedIndex 0 instead of -1
a_control_from_which_the_finger_is_taken_looks_at_rest
  by a pan: true: these stay pressed
  left:  ["ListBox", "ComboBoxItem", "ListViewHeaderItem", "ComboBox", "TabViewItem", "MenuFlyoutItem",
          "MenuFlyoutSubItem", "TextBox", "PasswordBox"]
  right: ["MenuFlyoutSubItem"]
every_check_of_the_owner_works_headless, in both windows
  row 2 goes back to rest                           [236, 236, 236, 255] instead of [242, 242, 242, 255]
```

The last one is the light grey of the page "Touch".

# Part 2: a finger whose release got lost (T-13-31)

## Cause

A second finger over a ScrollViewer joins the pan of the first one. The core believed that a finger was down until its release came, and a
host can lose the release: the Windows host drops an event while the core is busy, or when Windows has no data for the pointer, and every host
refuses an event with a number that is not finite. Each later finger then joined one that was gone.

Measured before the fix, finger 1 goes down and its release never comes:

| Finger 1 | Next finger | Its tap clicks | 30 px of the finger move |
| --- | --- | --- | --- |
| does not pan | a new id | its button | 15 px |
| pans | a new id | nothing | 20 px |
| does not pan | the same id | **the button under finger 1** | 30 px |
| pans | the same id | its button | 30 px |

So the audit was right, and the third line is one more fault. In the first line the button under finger 1 also stayed pressed.

## What WinUI and Uno do

Neither looks for a finger that is left over, and neither reads the primary flag for it.

- **WinUI** keeps an entry for each id (PointerInputProcessor.cpp:212). A stale one waits until its id comes again. The system component that
  pans knows the contacts from Windows itself (`SetContact`, InputServices.cpp:5214), so a lost message does not matter to it.
- **Uno** has one manipulation for each pointer, but it feeds a press to all that are open (InputManager.Pointers.ManagedDirectManip.cs:306),
  until any finger lifts.

## Fix

`end_lost_contacts` in `input_manager.rs` runs before each press of a finger or a pen. It cancels, on the way that every cancel goes:

- every older contact of that kind, when the press has the primary flag;
- the contact with the same id, in any case.

So the ScrollViewer is free again, and a button or a row under the lost finger goes back to rest. Should the lost finger be seen again, it
reaches nothing until it lifts.

**The flag can be relied on.** Windows: "Once a primary pointer is identified, all contacts must be lifted before a new contact can be
identified as a primary pointer" (learn.microsoft.com, Pointer Flags). Headless Chrome 159, tried with three fingers: the first one leaves,
the second one stays, and the new one has `isPrimary` false. The Windows host and the browser pass it on (`pointer_map.rs`, `input.js`). The
meaning is now written at `UNO_INPUT_FLAG_PRIMARY`, also in `bindings/c/uno_generic.h`, because other hosts must keep to it.

**The headless host and ten test files were wrong there:** each finger had the flag. The synthetic `Finger` and the tests with two fingers
now give it only to the first one (`context_requested`, `context_requested_input`, `context_requested_rows`, `direct_manipulation`,
`manipulations`, `pinch_zoom`, `pointer`, `pointer_capture`, `scroll_viewer`, `scroll_viewer_snap_zoom`). No expected value changed. A probe in
the new function, which is taken out again, showed that it runs in no other test than the three that press an id twice or lose a finger.

**The hosts still drop such events.** To queue them in the Windows host was not done: it would not cover the other two ways, and the next
press repairs all three. Until that press a lost finger still counts as down: what it pressed looks pressed, and the gesture of its
ScrollViewer has not ended.

The difference from upstream is in `tracking/deviations/13-10-a-lost-end.md`.

## Red run

```
a_finger_whose_end_got_lost_does_not_stay
  the first one pans: false, the next one is 2: the first button lets go
  left: []   right: ["Canceled", "CaptureLost"]
```

# Checks

All on `fb690239`; the commit of this report changes only this file.

| Check | Result |
| --- | --- |
| `cargo test --workspace` | 6279 passed, 0 failed, 1 ignored (as before); the injection test of the Windows host was skipped |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed |
| port-status with the test log, stub-gate, core-purity, skia-gate | passed |
| `cargo xtask capi-header-check` | passed |
| `cargo xtask image-diff --all` | 83 pictures, 0 failed, and 1 that is not drawn in this run |
| Pictures before and after | all equal byte for byte: the 65 of the catalog drawn again with the source of `c84cb653`, the other 19 against files of an older build |
| `cargo xtask size` | 6,991,360 of 7,119,974 bytes |
| fluent tests, `compiled` | 508 passed, 0 failed |
| catalog tests, `compiled` | 112 passed, 0 failed |
| `touch_page`, feature `touch-page` | 3 passed, 0 failed |
| Browser build `-Mode Adapter`, then `input-fonts --case routing` | built; 215 checks passed, also those with two fingers on raster and WebGL |

# Not checked

- No real finger, neither on Windows nor on a phone. The injection test of the Windows host needs rights that were not there.
- On Windows the flag looks at the whole system. While a finger is on another app, the first one on ours can come without it. Then nothing is
  cancelled, as before the fix.
- When one of two fingers gets lost and the other one stays down, a new finger has no flag. It counts as the third one and does nothing until
  all have lifted.
- The id of a lost finger that never comes back stays in a list, 4 bytes each.
- Firefox and WebKit, and the other scenarios of the browser.

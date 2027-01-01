---
phase: 13-touch-and-scrolling
fixed_at: 2027-01-01
review_path: .planning/phases/13-touch-and-scrolling/13-REVIEW.md
iteration: 1
findings_in_scope: 7
fixed: 7
skipped: 0
status: all_fixed
---

# Phase 13: Code Review Fix Report

**Source review:** 13-REVIEW.md
**Summary:** 7 findings in scope, 7 fixed, 0 skipped.
**Where it was checked:** in the isolated worktree of the fix, on Windows, on `5e3875cc`, the last commit that changes the program or a test. After it `476c405c` corrected only a comment in `host_services.rs` and the record of WR-03. BASE is `00a29f38`.

| Finding | Commit | Status |
|---|---|---|
| WR-01 | `fb04a879` | fixed: requires human verification (two fingers, and the speed of a coast) |
| WR-02 | `85c290b6` | fixed: requires human verification (the state of a manipulation) |
| WR-03 | `458215e0` | fixed: requires human verification (a real finger that Windows takes away) |
| WR-04 | `7bc084ec` | fixed |
| IN-01 | `eec74c26` | fixed |
| IN-02 | `9974282a` | fixed; it does happen |
| IN-03 | `5e3875cc` | fixed |

No older test has another expectation; `a_slow_pinch_does_not_drift` got more cases. There is no new public function. `PointerMessage` of the Windows host has one new public field,
`is_own_capture_change`, and the three public `Dm*Args` structs have crate-private fields, so code outside cannot build them with a literal. All red runs below are the final tests on the sources of the commit before.

## Fixed issues

### WR-01: A second finger on an inner list ends the gesture of the outer ScrollViewer

**The fault was worse than the review says.** With inertia the page also started to coast under the finger that was still down: 1400 px in the test.

**What changed:** when a manipulation ends, it asks the other ones of the window whether they still hold a handler. Only the last one ends the gesture,
starts the snap or the coast. A manipulation holds a handler from the first movement that it offers it, as long as it runs and the host has not lost all
its fingers. A cancelled or coasting one holds nothing.

**Why not the list of holders that the review proposes:** such a list in the presenter has to be cleaned on every way out. Here nobody keeps one, so a
presenter cannot stay held by a manipulation that is gone. It is asked when it matters.

**The speed:** the two trackers moved from the presenter to the manipulation, one pair for each handler. Before, a press on the list cleared the speed of
the other finger, and the places of both came into one speed.

**`chain_release_from_descendant`** holds and lifts the outer ScrollViewer only when nobody held it before.

**Which paths let go of a page** that two fingers hold, all in `a_page_never_stays_held` and `a_page_that_outlives_its_window_is_not_held`; after each
one, `ChangeView` has to be final again (`gF`) and the next finger has to pan:

| Path | How it lets go | Had a test before |
|---|---|---|
| release, cancel | the last one ends the gesture | with one finger |
| lost by the host, the other one lifts | the lost one does not hold | no |
| lost, and comes back | a new gesture | no |
| the same id pressed twice | the press ends the old one like a cancel | no |
| `CancelDirectManipulations` | the cancelled one does not hold | with one finger |
| unload, also with fingers that pan on afterwards | `on_unloaded` | with one finger |
| a new template | `on_unloaded` | with one finger |
| new content | the release | no |
| the window goes, no end comes | `on_unloaded`; the manipulations go with their window | no |

**Red before the change,** six tests. `a_finger_that_leaves_the_list_does_not_end_the_gesture_of_the_page` was wrong in 36 of 36 cases (`S` Started,
`g` ViewChanging, `i` intermediate and `F` final ViewChanged, `C` Completed):

```
the list follows, snap points 0, fast: SgigigiFC
the list follows, snap points 2, after a rest: Sgigigigi gigigigigigiFC       (the snap runs under the finger)
the list is at its end, snap points 0, fast: it moves without a finger
  left: (1521.9076352172879, "gigigigi...")   right: (139.98109435160103, "")
```

`the_page_coasts_with_the_speed_of_the_last_finger`: `Some(6.0), 8: SgigigiFCSgigigi...FC`, left `(2, 2, 2)`, right `(1, 1, 1)`. The others:
`the_last_movement_of_the_list_does_not_end_the_gesture_of_the_page` (that is the chained release), `a_cancelled_finger_does_not_end_the_gesture_of_a_new_one`,
`the_page_waits_for_the_finger_that_came_over_from_the_list`, `a_page_never_stays_held` (`one is pressed twice`). With the rule about lost fingers taken
out, `a_page_never_stays_held` is red too; with the rule about cancelled ones taken out, `a_cancelled_finger_...`.

**Record:** `07-13-managed-direct-manipulation-follows-uno.md`, `update-13-review-wr-01`.

### WR-02: `CancelDirectManipulations` from inside an event of the gesture

The state of a manipulation is now in a record that the call always finds, also while the handlers run. So the call changes the state itself. The review
proposed a list of requests that are applied when the manipulation comes back; then everything in between would have to ask two places.

- After the call no handler gets a movement. What an inner list leaves of a movement does not go on to the page either; Uno does not ask there.
- The movement whose event it was is still made, as in Uno.
- In the release nothing coasts or glides, whether the call comes with the last movement or from a Started that only the coast raises.
- **Not changed, now written down:** the call does not stop a coast that runs already, as in Uno.

**Red before the change:** `a_cancel_in_an_event_of_the_pan_stops_it`: `Started ... the movement after it`, left `30.0`, right `10.0`.
`nothing_coasts_after_a_cancel_in_the_release`, `a_cancel_in_an_event_of_the_list_stops_the_page_too`, `a_cancel_in_an_event_of_the_pinch_stops_it`: the
call gives left `Some(false)`, right `Some(true)`. Each test stops at its first wrong case, so all cases but those of the list were also run one by one on
the sources before the change:

| Cancel from | One finger | In the release | Pinch |
|---|---|---|---|
| Started | red | red, 2 of 2 | red |
| ViewChanging | red, 2 of 2 | red | red, 3 of 3 (one in the release) |
| ViewChanged | **green before too**, 2 of 2 | not tested | red, 2 of 2 |
| PointerCanceled | red | not tested | not tested |

So the review is not right about ViewChanged of a pan with one finger: the call worked there already. Only the pinch had the fault.

**Records:** 07-13, 13-08 (point 8) and 05-10, which said that the member always returns false.

### WR-03: A finger that the host loses for good

`pointer_map.rs`, for touch and pen: a lost capture is a `PointerCancel`, unless the host changed the capture itself and no other pointer message came
since. A release with `POINTER_FLAG_CANCELED` is a `PointerCancel` too. A mouse is as before.

- **Our own change is `SetCapture` too,** not only `ReleaseCapture`. Should Windows answer it with the same message, a finger that presses a button would be
  cancelled otherwise.
- **The mark lasts until the next pointer message,** not only during the call. During the call the host drops the message anyway, because the core is at
  work.
- **This can be wrong in two directions.** If Windows takes a finger in just that time, it is a `PointerCaptureLost` as before. If the message about our own
  change comes only after another pointer message, a finger that is still down is cancelled: a tap on a Button would not click, and a drag of a Thumb would
  stop. No test here can see that.
- **An option that does not need the order, not built:** `lParam` of the message has the window that captures the pointer; it can be NULL, and for internal
  processing it can be the window itself (Microsoft's page of `WM_POINTERCAPTURECHANGED`). Which value our own calls give has to be seen first.
- `wndproc_hook.rs` has one new line, `host.rs` none.

**Red before the change,** with the new rule switched off: `a real loss, pointer type 2`, left `(PointerCaptureLost, 7)`, right `(PointerCancel, 7)`.
`a_lost_capture_is_our_own_until_the_next_pointer_message` tests the mark. `a_finger_that_was_taken_away_does_nothing_more` was green before and after: a
finger that still sends after its cancel scrolls nothing, clicks nothing and begins no gesture, and the next one with its id taps and pans.

**The browser host** (`apps/catalog/web/input.js`), by reading: `pointercancel` is a cancel, and `lostpointercapture` is told only while the core still
holds the capture. So it does not have this fault, and it was not changed.

**Record:** `13-04-a-lost-finger-is-a-cancel.md`, new.

### WR-04: A slow pinch near the smallest zoom factor

One comparison for all four places. Below 1 the limit is 0.0001 of the factor; from 1 on it is the old 0.0001.

**Why not `1e-6` of the factor,** as proposed: that would also change what `ChangeView` and `ZoomToFactor` take at ordinary factors.
`a_small_change_of_the_zoom_factor_by_the_app` holds that.

**Red before the change:** `a_slow_pinch_does_not_drift`, now also from 0.5 and 0.1: `from 110 px to 180 at 0.1: 1.0909`, expected 1.636.

**Record:** `13-06-pinch-zoom.md`, point 9.

### IN-01: No final ViewChanged when an animated `ChangeView` is cut short

As proposed. `an_animated_change_view_that_is_cut_short_has_a_final_view` was red: `unload: None, it stood at 3058`.

With a new template the app now gets two final views, where the animation stood and then the target, because the new presenter takes the rest of the way in
one step. Before it was only the second. **Record:** `13-07-view-events.md`, point 9.

### IN-02: A new template in a DirectManipulationStarted handler

**It does happen,** with one finger and with two, with no template, a new one, and a new one with a layout in the handler. The old presenter still has its
content and its ScrollViewer then. Fixed as proposed: after Started the movement goes on only while the presenter is still held.

**Red before the change,** `a_new_template_in_a_handler_ends_the_gesture`: `a new one in Started, 1 fingers: SCgi`, expected `SC`, in all six cases. The
handlers of ViewChanging and ViewChanged were right before.

### IN-03: One failing catalog suite hides the touch page

A step of its own, `Catalog touch page`, with the same `if:`. There is no red test for it; the file was parsed, and the conditions were compared.

## Checks

| Check | Result |
|---|---|
| `cargo test --workspace --no-fail-fast` | 6275 passed, 0 failed, 1 ignored (BASE 6257, 0, 1) |
| `cargo test -p uno-theme-fluent --features compiled` | 506 passed, 0 failed |
| `cargo test -p catalog --features compiled` | 112 passed, 0 failed |
| `cargo test -p catalog --features touch-page --test touch_page` | 3 passed, 0 failed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `port-status --check` with the log, phase1 to phase9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 each |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed`; the one is `s01-scene.png`, which BASE does not render either |
| `image-diff --compare-dirs`, compiled against interpreted, `catalog-` | exit 0 |
| Pictures byte by byte against BASE | equal: 84, and 65 of the compiled catalog; all written in this run |
| `cargo xtask size` | 6,982,144 on BASE, 6,986,752 now: 4,608 more, 133,222 below the limit of 7,119,974 |
| `tools/wasm/build.ps1 -Mode Adapter` | exit 0, `ADAPTER_SMOKE_OK groups=5` |
| `uno-host-win32` after the correction of the comment | clippy exit 0, 78 unit tests passed |

**The injection test did not run.** Its `ok` in the log is a skip: run alone with its output, it printed
`SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied. (os error 5)`. It sets no capture either, so it would say nothing about WR-03.

## What is left

- **First: tap a Button and drag a Slider by touch on Windows.** That shows whether our own `SetCapture` cancels a live finger (WR-03, second direction).
- **WR-03 with a real finger that Windows takes away.** The order of its messages was not seen. Without a touch screen only the mapping can be tested.
- **Two fingers on a real screen,** one on a list and one on the page around it, belong to the checks of the owner.
- **`Given_InputManager`:** its rows still say "n/a: no system direct manipulation". Since 07-13 some of them could be ported. Not touched.
- Not run here: macOS, Linux, a browser page.

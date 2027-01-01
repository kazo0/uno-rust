---
phase: 13-touch-and-scrolling
reviewed: 2027-01-01T04:20:09Z
depth: standard
files_reviewed: 47
files_reviewed_list:
  - .github/workflows/ci.yml
  - apps/catalog/Cargo.toml
  - apps/catalog/src/browser.rs
  - apps/catalog/src/pages.rs
  - apps/catalog/src/touch_page.rs
  - apps/catalog/tests/touch_page.rs
  - apps/catalog/touch/Touch.xaml
  - crates/uno-element/src/button.rs
  - crates/uno-element/src/direct_manipulation.rs
  - crates/uno-element/src/direct_manipulation/direct_manipulation_collection.rs
  - crates/uno-element/src/hit_test.rs
  - crates/uno-element/src/pointer.rs
  - crates/uno-element/src/scroll_content_presenter.rs
  - crates/uno-element/src/scrolling/mod.rs
  - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
  - crates/uno-element/src/scrolling/scroll_velocity_tracker.rs
  - crates/uno-element/src/scrolling/scroll_viewer.rs
  - crates/uno-element/src/scrolling/scroll_viewer_scroll_chaining.rs
  - crates/uno-element/src/scrolling/scroll_viewer_snap_points.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
  - crates/uno-element/tests/button.rs
  - crates/uno-element/tests/buttons.rs
  - crates/uno-element/tests/direct_manipulation.rs
  - crates/uno-element/tests/hit_test.rs
  - crates/uno-element/tests/items_repeater_scroll.rs
  - crates/uno-element/tests/manipulations.rs
  - crates/uno-element/tests/pinch_zoom.rs
  - crates/uno-element/tests/scroll_primitives.rs
  - crates/uno-element/tests/scroll_viewer.rs
  - crates/uno-element/tests/scroll_viewer_anchoring.rs
  - crates/uno-element/tests/scroll_viewer_snap_zoom.rs
  - crates/uno-element/tests/support/view_events.rs
  - crates/uno-element/tests/transforms.rs
  - crates/uno-element/tests/virtualizing_stack_panel.rs
  - crates/uno-host-headless/src/input.rs
  - crates/uno-host-headless/tests/input_pointer.rs
  - crates/uno-host-wasm/tests/input.rs
  - crates/uno-host-win32/tests/pointer_injection.rs
  - crates/uno-input/src/gesture_recognizer.rs
  - crates/uno-input/src/inertia_processor.rs
  - crates/uno-input/src/manipulation.rs
  - crates/uno-input/tests/manipulation.rs
  - crates/uno-theme-fluent/tests/lists_fluent.rs
  - crates/uno-xaml/tests/loader.rs
  - crates/uno-xamlc/tests/parity.rs
  - tools/wasm/scenarios/input-fonts.mjs
findings:
  critical: 0
  warning: 4
  info: 3
  total: 7
  necessity: 0
status: issues_found
---

# Phase 13: Code Review Report

**Reviewed:** 2027-01-01T04:20:09Z
**Depth:** standard, with the path from the pointer event to the events of the ScrollViewer traced across the files
**Files Reviewed:** 47, and the deviation records of the phase
**Status:** issues_found

## Summary

One gesture on one ScrollViewer holds: no panic that input or an app can reach was found, no state is borrowed while app code runs, and each
end that was traced comes once. No Critical finding.

The four warnings are about what lies beside that: two gestures that share an outer ScrollViewer (WR-01), an app that cancels from inside an
event (WR-02), a pointer that Windows takes away (WR-03), and a slow pinch at a small zoom factor (WR-04). WR-01 is the one to repair first.
It breaks the rule of 13-07 that a gesture ends once, and it needs only two fingers on a page with a list.

**How it was checked.** By reading the range `6f9894a0..bad79130`, the functions it calls, and the sources of WinUI (`14364e6c`) and Uno
(`2644c82a6f`) where a finding rests on them. Nothing was built and no test was run. "Proved" means that the path was followed line by line to
the wrong result, and read a second time. "Suspected" means that one step of it was not confirmed.

**Traced without a finding:**
- App handlers that scroll, zoom, or take the ScrollViewer or its content away in the middle of a pan, a coast, a zoom glide or a snap; a press
  on a coast.
- A finger that joins, leaves first, comes third, is cancelled, or is pressed twice. The finger that is left always starts again, so its lift
  ends the gesture.
- Infinite and NaN input, two fingers on one point, equal and going-back time stamps, limits with the minimum above the maximum, tiny snap
  intervals.
- Item panels: no endless loop for items without size, for a huge delta, or for an offset beyond the end.
- Wheel, keys and scroll bar, compared with 13-03-PLAN: each ends a coast, and each case that the plan names has a test with its distance.
- Button: leave and come back, lost capture, disabled while held, held key, RepeatButton.
- Tests: no expectation of an older or ported test became weaker. The changed ones in `items_repeater_scroll.rs` and
  `uno-host-wasm/tests/input.rs` ask for more than before. The normal build without the page "Touch" is checked by the workspace run of CI.
- No changed line of Rust depends on the operating system (`cfg`), so nothing was found that only Windows would build.

**Not reviewed or not concluded:**
- Rotated ancestors, and ancestors that a RenderTransform scales: the path of a finger through them was not traced. Only zoomed ancestors were.
- `ends_in_measure` (`scroll_content_presenter_managed.rs:761-803`): a motion of an item panel that ends inside a layout waits for a measure
  that brings the panel to the requested offset. Whether a measure can end at another offset and leave the gesture open until the next press
  was not concluded.
- The behaviour in a browser, on macOS, on Linux and on a real touch screen. WinUI's system component for touch is closed.

Known and not repeated here: the entries of `deferred-items.md`, and the endless nesting of a ViewChanging handler that always scrolls (T-13-21).

## Warnings

### WR-01: A second finger on an inner list ends the gesture of the outer ScrollViewer

**File:** `crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs:742-755`, `:1651`, `:1792`;
`crates/uno-element/src/direct_manipulation.rs:1151-1206`
**Issue:** A presenter has one `is_held` and one `is_started`, but two manipulations can have it as a handler at the same time. Each of them
calls `lift` on every one of its handlers, and `lift` does not ask whether another finger still holds the presenter.

The failure, with a list in a page that both scroll vertically:
1. Finger B pans the page beside the list. The page raised DirectManipulationStarted.
2. Finger A presses on the list. The list claims it (`handle_down`, `below`), so A does not join B. It gets a manipulation of its own, with the
   handlers [list, page].
3. A pans the list and lifts. `dm_on_completed` runs for both handlers, or `dm_on_inertia_starting` with `is_handled` true for the page. Both
   reach `lift(page)`.
4. The page raises the final ViewChanged and DirectManipulationCompleted while B is still down. With mandatory snap points its snap starts
   under B.
5. The next move of B raises DirectManipulationStarted again, and a second end follows. `IsInManipulation` is false in between.

The same press also clears the velocity tracker and the `pointer_count` of the page for B (`dm_on_starting`, `:1528-1537`). When A reaches the
end of the list, the places of both fingers go into one tracker, so the coast of the page gets a wrong speed.

The same cause has other ways in: a cancelled manipulation whose finger lifts while a new one pans, and `chain_release_from_descendant`
(`scroll_viewer_scroll_chaining.rs:141-151`), which holds and lifts an outer ScrollViewer that another finger may hold.

The early final ViewChanged is older than the phase. The pair of Started and Completed, and the promise that each comes once, are new.
`a_finger_outside_does_not_zoom_the_inner_area` sets up these two fingers, but looks only at zoom and offsets. The record 07-13 says that these
are two manipulations; it does not name the early end.
**Certainty:** proved from the code.
**Fix:** Count who holds the presenter, and let only the last one end the gesture. The key of the manipulation has to reach the handler for that:
```rust
// `holders` takes the place of `is_held`. `ManagedScrollState` is copied in some places, so a Vec belongs
// beside it, not in it.
pub(crate) fn lift(presenter: &DependencyObject, holder: usize) {
    let is_open = scroll_state_mut(presenter, |state| {
        let was_held = state.holders.contains(&holder);
        state.holders.retain(|key| *key != holder);
        was_held && state.holders.is_empty() && state.managed.is_started /* and nothing moves it, as now */
    });
    // ...
}
```
`dm_on_starting` must then reset the trackers only when nobody holds the presenter. A test: B pans the page, A pans the list and lifts, B goes on
and lifts; the page raises one Started and one Completed.

### WR-02: `CancelDirectManipulations` from inside an event of the gesture has no effect

**File:** `crates/uno-element/src/direct_manipulation.rs:1324-1345`, `:841-858`, `:1224-1258`
**Issue:** The function marks the manipulations that are in the collection. `handle_move` and the others take the manipulation out of it
(`take_dm`) and put it back after the callbacks. A handler of ViewChanging, ViewChanged, DirectManipulationStarted, or PointerCanceled
(`steal_pointer`) that cancels does not find it. The call returns false, and the next move of the finger pans on.

In Uno the manipulation stays in the list during its callbacks (`InputManager.Pointers.ManagedDirectManip.cs:154-187`), so its `Cancel` returns
true there and the next moves do nothing. The record 07-13 says that the cancel follows Uno, so it does not cover this. An app that wants to stop
a pan at a certain offset does it in exactly such a handler.

Taking the manipulation out is older than the phase, and so is the case of ViewChanged. ViewChanging and DirectManipulationStarted are new, and
with them the places where an app would call it. `a_pinch_without_speed_stands` tests the call only between two events.
**Certainty:** proved from the code.
**Fix:** Remember the request for a manipulation that is out, and apply it when it comes back:
```rust
// `take` notes (key, handlers, settings) in `direct_manipulations.checked_out`;
// `cancel_direct_manipulations` applies `conflicts_with` to those too and notes the key in `cancelled`.
fn put_dm(root_state: &ContentRootState, mut manipulation: DirectManipulation) {
    let input = root_state.input_state();
    if input.borrow_mut().direct_manipulations.take_cancelled(manipulation.key()) {
        manipulation.cancel();
    }
    // ... as now
}
```
`process_events` should ask the same before it delivers the next event.

**Beside it, no finding:** the call does not stop a coast either, although it returns true, and after the coast of a zoom began it returns false.
WinUI ends a viewport in inertia (`InputServices.cpp:9619-9705`, `IsViewportActive` in `InputServices.h:1079`). Uno's own fling runs on like
ours (`OnFlingFrame` does not look at the cancelled state), and 07-13 follows Uno. One sentence in the records 07-13 and 13-08 would make that
clear. The record `05-10-no-system-direct-manipulation.md` is out of date: it says that the member returns false.

### WR-03: A finger that the host loses for good keeps the gesture open

**File:** `crates/uno-element/src/direct_manipulation.rs:1289-1299`, `:1312-1317`
**Issue:** `PointerCaptureLost` only sets `is_lost`, and `PointerLeave` is not looked at. Nothing in `crates/uno-host-win32/src` makes a
`PointerCancel`: a lost pointer comes as `WM_POINTERCAPTURECHANGED` and is mapped to `PointerCaptureLost` (`pointer_map.rs:230`). Microsoft's page
about that message says: "Typically, if a window receives the WM_POINTERCAPTURECHANGED notification, no subsequent notifications related to the
input pointer are received." It names `WM_POINTERLEAVE` as one that may be missing.

The failure: a finger pans a ScrollViewer and the system takes it away. `is_held` and `is_started` stay true. From then on:
- every view counts as an intermediate one (`updated_view`, `:862-865`), also that of a `ChangeView`;
- mandatory snap points do not act, and the final ViewChanged and Completed do not come;
- FlipView ignores intermediate views (`flip_view.rs:532`), so its selection no longer follows.

A tap does not repair it. Only a later pan on the same ScrollViewer does, or a press with the same pointer id.

13-04-SUMMARY (deviation 4) keeps the manipulation alive on purpose, because the host's own release might give the same message. Neither it nor
the record 07-13 says that the gesture then has no end. Before the phase a lost pointer already left `IsInManipulation` true and its manipulation
in the collection, and no final view came for that pan. New is that all later views are held back too.
**Certainty:** proved from the code for a pointer that sends nothing more. That Windows does this in a real case was not tried.
**Fix:** Let the host tell the two cases apart, because after the message nothing else may come. It notes its own `ReleaseCapture` while that call
runs, and maps any other `WM_POINTERCAPTURECHANGED` of a touch contact to `PointerCancel`:
```rust
// crates/uno-host-win32/src/pointer_map.rs; `is_own_release` comes from the hook, which sets it around ReleaseCapture.
WM_POINTERCAPTURECHANGED if is_touch && !is_own_release => InputKind::PointerCancel,
WM_POINTERCAPTURECHANGED => InputKind::PointerCaptureLost,
```
This leaves `no_finger_joins_one_that_the_host_lost` as it is, which sends `PointerCaptureLost` itself. In the same place, a `WM_POINTERUP` with
`POINTER_FLAG_CANCELED` should become a `PointerCancel` too; the host does not read that flag, so such a finger ends like a normal release.

### WR-04: A slow pinch near the smallest zoom factor does nothing

**File:** `crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs:639`, `:667-668`, `:501`
**Issue:** `pinch` multiplies the current zoom factor by the scale of one event, and `zoomed_view` and `set` drop a change of 0.0001 or less. The
dropped part is not kept, and the next event starts from the same factor again. The limit is absolute, so it grows in relation to a small factor:
at 0.1, the default minimum, each event has to change the distance by more than 0.1 percent.

The failure: content at zoom 0.1, two fingers 600 px apart, each event moves one finger by 0.5 px (one pixel of a screen at 200 percent). The
change is 0.1 * 0.5 / 600 = 0.000083, so every event is dropped. The fingers can go 200 px further apart in this way, and the zoom is still 0.1.

The limit in `set` is older than the phase, where no pinch by touch came to it. `zoomed_view` and the two fingers are new. At zoom 1 the limit is
0.06 px at that distance, which nobody notices. `a_slow_pinch_does_not_drift` runs there, and `a_pinch_at_the_smallest_zoom_keeps_its_point` uses
large steps.
**Certainty:** proved from the code.
**Fix:** Compare in relation to the factor, in both places and in `zoom_frame`:
```rust
fn is_same_zoom(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs())
}
```
Or keep the wanted factor of the gesture in `Pinch` and multiply that one. A test: the 600 small steps of `a_slow_pinch_does_not_drift`, from
zoom 0.1.

## Info

### IN-01: A ScrollViewer that leaves the tree during an animated `ChangeView` raises no final ViewChanged

**File:** `crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs:1799-1814`
**Issue:** `on_unloaded` publishes the last view for a gesture, a wheel motion and a fling, but not for a running animation. The app has got
ViewChanged with `IsIntermediate` true and waits for the final one, which does not come. `awaits_final_view` also stays true. Uno drops the
animation in the same way, and so did the port before the phase. But the other three motions now end properly, and "unload in an animated
ChangeView in the coast" passes only because that animation belongs to a gesture.
**Certainty:** proved from the code.
**Fix:** Add `|| managed.animation.is_some()` to `publishes`, or write the difference into the record 13-07.

### IN-02: A new template in a DirectManipulationStarted handler may be followed by a view of the old presenter

**File:** `crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs:590-593`, `:642-646`
**Issue:** A change of `Template` calls `on_unloaded` at once (`scroll_viewer.rs:562-567`), which ends the gesture. When the handler returns,
`scroll_by_pixels` and `pinch` repeat their work on the old presenter and call `set` with an intermediate view. If that presenter still has its
content and its ScrollViewer, an intermediate ViewChanged comes after Completed, and no final one after it. The tests change the template only
outside of a handler, and the one that removes the ScrollViewer in a handler goes another way.
**Certainty:** suspected. Whether the old presenter still has its content at that moment was not confirmed.
**Fix:** After `start_gesture` returned true, go on only while `is_held` is still true; otherwise return that nothing was used.

### IN-03: One failing catalog suite hides the result of the touch page

**File:** `.github/workflows/ci.yml:137`
**Issue:** The step joins two runs of `cargo test` with `&&`. When the first one fails, the tests of the touch page do not run. The comment above
these steps says that one failing test must not hide the results of the others. The job is red in both cases, so nothing passes wrongly.
**Certainty:** proved from the file.
**Fix:** Give `cargo test -p catalog --features touch-page --test touch_page` a step of its own with the same `if:`.

---

_Reviewed: 2027-01-01T04:20:09Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

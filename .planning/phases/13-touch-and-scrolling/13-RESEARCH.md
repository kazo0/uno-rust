# Phase 13: Touch and Scrolling - Research

**Researched:** 2026-12-30, code at `7e0c6c08`, WinUI at `14364e6c`, Uno at `2644c82a6f`
**Domain:** direct manipulation by finger, item-scrolling panels, snap points, `ButtonBase`, zoom with two fingers
**Confidence:** HIGH for the causes of CO-15, CO-62 and CO-110 and for what WinUI does; MEDIUM for the FlipView findings and the design (by
reading only). No build and no test was run for this research.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### From the roadmap
- **D-01:** All scrolling by finger, fling, scroll bar arrow and track goes through one path that counts in pixels, also for panels that scroll by items.
- **D-02:** FlipView is part of that path: one swipe moves one page.
- **D-03:** A pointer that is let go outside a button does not click, for finger, pen and mouse, and for every control built on the same base.
- **D-04:** Zoom with two fingers keeps the point between the fingers in place.
- **D-05:** The check by the owner uses a Windows touch screen or, if there is none, a phone in the browser build.

#### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture says so
  before the work starts and stops for the owner.
- **D-91:** No new crate. A plan that needs one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is written
  down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.

### the agent's Discretion
- How the work is cut into plans, and the inner shape of the code.

### Deferred Ideas (OUT OF SCOPE)
- `13-CONTEXT.md` has no such section.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (REQUIREMENTS.md) | Research support |
|----|-------------------------------|------------------|
| LAYT-05 | A user can scroll any list by finger, by scroll bar arrow and by track, and it moves by the right distance in pixels, also when the list scrolls by items; FlipView swipes one page. (CO-15, CO-155) | Sections 1 and 2; plans 13-01, 13-03, 13-05 |
| CTRL-01 | The scroll primitives of Tier 1 (ScrollViewer, ScrollBar, the managed presenter) share that one path by pixels, with the upstream tests ported. (CO-15) | Sections 1 and 5; plans 13-01, 13-03, 13-07 |
| TREE-13 | A Button does not click when the finger or mouse is let go outside it. (CO-62) | Section 3; plan 13-02 |
| TREE-14 | A user can zoom a ScrollViewer with two fingers around the point between them. (CO-110) | Section 4; plans 13-04, 13-06, 13-07 |
</phase_requirements>

## How to read the labels

- `[VERIFIED: path:lines]`: the file was opened for this research. Line numbers are of the revisions above.
- `[CITED: url]`: official documentation.
- `[ASSUMED]`: a conclusion, a design, or something that only a run can settle. See the Assumptions Log.
- Short names: *presenter* = `crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs`. *OVP* =
  `crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs`. *Item panel* = a panel built on OVP; today that is `VirtualizingStackPanel`
  (VSP). *DM layer* = `crates/uno-element/src/direct_manipulation.rs`. `winui@` and `uno@` name files of the two upstream repositories; WinUI control
  files are in `src/dxaml/xcp/dxaml/lib/`.

## Summary

The four items are all still open. The text of CO-155 is wrong, those of CO-15 and CO-110 are too narrow, that of CO-62 is right.

**CO-15 is right, and wider than it says.** An item panel counts its offset in items. The finger, the fling, the scroll bar arrows and the track add
pixels to that number. A third caller is not named in the item: the scroll chaining from inner elements. The wheel, the thumb and the keyboard are
right today, because they convert pixels to items with functions that are already ported. So the fix is one shared function around code that exists.

**CO-155 names the wrong cause.** The Fluent style of FlipView has no item panel in this port. An overlay file of the theme replaces it with a plain
`StackPanel`, which counts in pixels. So the described fault (one page per pixel) appears only when an app sets a `VirtualizingStackPanel` itself. But
the default FlipView has a different fault: a fast swipe that has already passed half of the page goes on by **two** pages. The existing tests do not
cover that case.

**CO-62 is right.** One handler is missing, `OnPointerMoved` of `ButtonBase`. `RepeatButton` must not get it.

**CO-110 is right, but "one finger only" is only the first of several gaps.** The gesture code already handles two fingers and both hosts already
deliver the second one. The DM layer in between never joins them. Behind it wait wrong coordinates, a wrong scroll range, and one gap that nobody has
written down: hit testing and `TransformToVisual` do not know the zoom at all. After a zoom, a tap hits the wrong element.

The owner cannot check this phase in the catalog as it is: its ListBox has three items and no page has a ScrollViewer with zoom. See open question 1. Criterion 5 also names "check 2", which is something else: a long press that opens a
context menu. The owner's list below has both.

**Primary recommendation:** First build one function "scroll by this many pixels, return the pixels used" in the presenter, and route finger, fling,
arrows, track and chaining through it. Then join the second finger in the DM layer, then correct the zoom maths. Test all of it with injected pointers.

## Architectural Responsibility Map

The usual web tiers do not fit a native UI core. The layers of this port are used instead.

| Capability | Primary layer | Secondary | Rationale |
|------------|---------------|-----------|-----------|
| Deliver each finger with its own id | hosts (`uno-host-win32`, `uno-host-wasm`) | `uno-host` checks the numbers | Works today; only tests are missing |
| Join fingers into one manipulation | DM layer (`direct_manipulation.rs`) | `uno-input` recogniser | The recogniser can do it, the layer above must feed it |
| Turn a pixel distance into an offset | managed presenter | OVP translates pixels to items | One place, as WinUI's `ScrollByPixelDelta` |
| Decide where a swipe ends | snap point code of the ScrollViewer | FlipView sets the index | WinUI leaves this to the system component |
| Arrow, page, track distances | `scroll_viewer.rs` | OVP (its own line and page) | The panel owns its unit |
| Zoom in hit tests and transforms | `ui_element.rs` (`element_local_matrix`) | presenter stores the factor | All callers pass there |
| Pressed state of a held button | `button.rs` (shared base) | none | One handler for all controls of the base |
| `ViewChanging`, `ViewChanged` order | `scroll_viewer.rs` | presenter says when a gesture starts and ends | As WinUI |

## Project Constraints (from CLAUDE.md)

- Rust only. WinUI 3's C++ is the source of truth, Uno's C# the guide. One upstream file to one Rust file.
- Upstream tests are ported with the code. No `todo!()` stubs; `cargo xtask stub-gate` checks it.
- Conventional Commits. No push and no pull request without asking. No new dependency without asking.
- "Done" means that it builds and the relevant tests pass.
- Binary size counts from the first file: thin generics, function pointers instead of stored closures, no start-up registration per type.
- The core reads no clock and has no async runtime. The host drives it by ticks.
- No panic may cross the C interface.
- FerroUI is reference only, not a source of code.
- Work goes through a GSD command; one executor per plan in its own worktree.

## 1. Where items and pixels meet (CO-15)

### The path of one finger today

1. The host makes an `InputEvent` per finger. The DM layer takes it before the normal routing: `handle_down` offers it to the handlers on the hit
   element and its ancestors [VERIFIED: crates/uno-element/src/direct_manipulation.rs:812-898].
2. `handle_move` feeds the recogniser. `process_events` gives the delta to each handler, innermost first; what one leaves goes to the next
   [VERIFIED: direct_manipulation.rs:546-600, 911-927].
3. The presenter's `dm_on_delta` does the fault [VERIFIED: scroll_content_presenter_managed.rs:991-993, 1023-1031]:

```rust
let mut delta_x = (-remainder.translation.x).clamp(scrollable.left, scrollable.right);
// ...
let (h, v) = offsets(&presenter);
set(&presenter, Some(h + delta_x), Some(v + delta_y), /* ... */);
```

For an item panel `h`, `v` and `scrollable` are **items** and the delta is **pixels**. 30 px of finger become 30 items.

An item panel arranges in pixels: the presenter places it with `ovp::compute_pixel_offset`
[VERIFIED: crates/uno-element/src/scroll_content_presenter.rs:397-425]. So the drawing is right and only the input is wrong.

### Which lists are affected

| List | Panel | Unit |
|------|-------|------|
| ListBox, default style | `<VirtualizingStackPanel />` (`ListBox_themeresources.xaml:218`); no overlay changes it [VERIFIED: grep over the whole theme corpus] | items: **affected** |
| FlipView, default style | `StackPanel` from the overlay, see section 2 | pixels |
| ListView, GridView, TabView | the modern panels | pixels |
| ComboBox | `CarouselPanel` is not ported; falls back to StackPanel (`tracking/deviations/08-09-combo-box-deviations.md`) | pixels |
| Any ItemsControl where the app sets a VSP | VSP | items: **affected** |

### Every caller, and what WinUI does

| Caller | Today, for an item panel | WinUI | Work |
|--------|--------------------------|-------|------|
| Finger pan, `dm_on_delta` :980-1035 | wrong: pixels added to items | `HandleManipulationDelta` :13432 calls `ScrollByPixelDelta` :6126 per axis, which calls `ComputeLogicalOffset` of the panel, then clamps to 0..Scrollable | 13-01 |
| Delta of the release, `dm_on_inertia_starting` :1115-1126 | wrong, same addition | same path | 13-01 |
| Fling, `start_fling` :762, `on_fling_frame` :798 | wrong: starts at an item offset, runs in pixels, clamps to items, writes absolute offsets | same path; the system component sends deltas during inertia | 13-03 |
| Scroll bar arrow, `scroll_viewer.rs:1058-1105` | wrong: `offset + 16.0` is 16 items | `HandleVerticalScroll` :3104 calls `LineUp`/`LineDown` of the panel: 16 px turned into items | 13-03 |
| Scroll bar track, same function | wrong: `offset + page`, page = height in pixels | `PageUp`/`PageDown` of the panel: offset plus viewport, both in items | 13-03 |
| Scroll bar thumb, same function | right: the bar's value is already in items | same | keep, test |
| Chaining from inner elements, `scroll_viewer_scroll_chaining.rs:89-156` | wrong: adds pixels to `target_offsets` and reads the used distance back in items. **Not named in CO-15** | the system component chains | 13-03 |
| End of a swipe with single snap points, presenter :1075-1105 | wrong: projects pixels from an item offset | the system component; for a panel WinUI cuts to whole items (`AdjustLogicalOffsetWithMandatorySnapPoints` :12301) | 13-03 |
| Snap after rest, `resting_snap_offsets` (`scroll_viewer_snap_points.rs:469`) | does nothing: a VSP is no snap point provider here (`items_presenter.rs:340-343`) | whole items | 13-05 decides |
| Wheel, `pointer_wheel_scroll` :575-645 | right: uses the panel's `mouse_wheel_*` | OVP `MouseWheel*` :225-360 | keep, test |
| Keyboard, `scroll_in_direction` (`scroll_viewer.rs:1275-1321`) | right: line, page, Home and End in items | `LineDown`, `PageDown` | keep, reuse |
| BringIntoView, `scroll_viewer.rs:1134-1254` | keeps the panel's offsets; the list itself scrolls | the panel handles it | keep |
| `ChangeView`, `ScrollToVerticalOffset` | items, as the API means it | items | keep |

The ScrollBar itself has no unit. The template binds `Maximum` to `ScrollableHeight`, `Value` to `VerticalOffset` and `ViewportSize` to
`ViewportHeight` [VERIFIED: ScrollViewer_themeresources.xaml:211-214], so for an item panel all three are items. That is why the thumb is right. The
handler ignores the bar's `SmallChange` and `LargeChange` and uses its own pixel numbers. That is the fault.

The scroll bar needs almost nothing new. `scroll_in_direction` already has the panel's line and page
[VERIFIED: crates/uno-element/src/scrolling/scroll_viewer.rs:1293-1318]. Let the arrow and track events of an item panel call it.

WinUI's line is 16 px: `#define ScrollViewerLineDelta (16.0f)` [VERIFIED: winui@14364e6c ScrollViewer_Partial.h:27].

### Traps inside the ported translation

`translate_vertical_pixel_delta_to_offset` and its horizontal twin are faithful ports [VERIFIED: OVP:1159-1282]. Four things matter for the new
function around them:

1. **The leftover delta does not tell the used pixels at an edge.** At the top the loop walks to negative item numbers, uses up the whole delta and
   then returns `offset.max(0.0)`. At the bottom it stops at the item *count*, not at the last scroll position. So: clamp the item offset to
   0..Scrollable first (WinUI does), then work out the used pixels from the clamped offset.
2. **It can hang.** The upward loop is `while *delta < 0.0` with no test for item 0 [VERIFIED: OVP:1180]; the twin is at :1243. The horizontal twin has the test. With
   minus infinity it never ends; with a huge number it runs one round per average item. WinUI has the same loop. The new function must limit the delta
   before the call (section 8).
3. **A VSP that does not virtualise is probably wrong too** `[ASSUMED]`, by reading. `if !is_virtualizing(panel) || … { current_offset + *delta }`
   [VERIFIED: OVP:1172-1173] gives pixels, but the extent is still a number of lines (`compute_logical_extent`, called without that test at
   `virtualizing_stack_panel.rs:358`). WinUI has the same code [VERIFIED: winui@14364e6c OrientedVirtualizingPanel_Partial.cpp:3144]. So in WinUI a
   wheel notch on such a list would be wrong as well. Test first: a list with `IsVirtualizing` false, wheel and finger. If the test shows it, change the
   shared translation, not the new function: the wheel and the keyboard line go through it and need the same (D-94). The walk then runs for the stacking
   axis whether the panel virtualises or not, with a deviation record. `get_realized_children` returns all children in that case
   [VERIFIED: OVP:1287-1303]. If the test is green, drop this point. For a normal, virtualising list wheel and keyboard do not change.
4. **`set_vertical_offset` does not clamp the stacking axis.** Its limit there is `f64::MAX`; the real clamp comes in the next measure
   [VERIFIED: OVP:770-800, 921-924]. If the clamp of trap 1 is left out, the offset jumps back a frame later.

## 2. FlipView (CO-155)

### The default style does not use an item panel

`FlipView_themeresources.xaml:94` has a VSP. But the overlay of the theme replaces the implicit style
[VERIFIED: crates/uno-theme-fluent/corpus/Resources/PriorityOverlay/UnoFluentOverlay.xaml:1-29]:

```xml
<!-- VirtualizingStackPanel is not implemented on Skia, so FlipView keeps a StackPanel. -->
<Style TargetType="FlipView" BasedOn="{StaticResource DefaultFlipViewStyle}">
  ...  <StackPanel AreScrollSnapPointsRegular="True" Orientation="Horizontal" />
```

The file says of itself: "The folder sorts after PriorityDefault, so these keys win the merge." The compiled theme builds the overlay as its last unit
(`crates/uno-theme-fluent/src/compiled/mod.rs:229`), and a later key replaces an earlier one, because the dictionary stores
`data.entries.borrow_mut().insert(key, entry)` in a `BTreeMap` [VERIFIED: crates/uno-styling/src/resource_dictionary.rs:152, 408].

So by reading, the text of CO-155 ("with the Fluent style … as many pages as the finger moves pixels") is not true for the default style. It is true for
a FlipView with a VSP: set by the app as `ItemsPanel`, or through `Style="{StaticResource DefaultFlipViewStyle}"`. The first step of the plan is the
test that settles this. D-02 wants both right in any case.

### The default FlipView can flip two pages

The style asks for `MandatorySingle` snap points. At the end of a swipe with speed the port computes [VERIFIED: scroll_viewer_snap_points.rs:345-368]:

```rust
*target_offset = current_offset + sign_factor * regular_interval;
// ...
closest_snap_point = ((*target_offset - regular_offset) / regular_interval).round_ties_even() * regular_interval + regular_offset;
```

`current_offset` is where the finger let go. Released with speed at 0.7 of a page: 0.7 + 1 = 1.7, rounded 2. That is the second next page. At 0.2 it
is 1.2, rounded 1, which is right. The three ported touch tests cover a slow short, a slow long and a fast **short** swipe, not a fast long one
[VERIFIED: crates/uno-element/tests/selectors.rs:1532-1565]. The fault itself is `[ASSUMED]` until a test shows it.

WinUI's C++ has the same formula, but there it does not decide the end of a swipe. The system component does. Its rule is: "Content always stops at the
snap point closest to the release point along the direction of inertia." [CITED: https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.snappointstype]
From 0.7 forwards that is page 1; from 0.7 backwards it is page 0. The branch for irregular snap points, a few lines below, already works like that.

No ported test pins the old formula: the only `MandatorySingle` tests are the FlipView ones above; the snap test of `scroll_viewer_snap_zoom.rs:149` uses
`Mandatory` and does not reach this line. Calls through `ChangeView` do not reach it either (they pass the target as the current offset).

**Do:** for regular points, take the next point in the direction of the speed (round up or down from the release point; one step further only if the
finger let go exactly on a point). Write the deviation: the port has no system component, so this function must do its job.

### A FlipView with an item panel

- A VSP is not a snap point provider in the port: `is_scroll_snap_points_provider` knows only `StackPanel` and the modern panels
  [VERIFIED: crates/uno-element/src/items_presenter.rs:340-343]. So the single-snap branch runs, finds no points and sets the raw projected offset.
- Do for an item panel: the next whole item in the direction of the speed, from the item offset at the release. Then no snap point code is needed.
- After the last `ViewChanged`, FlipView rounds the offset to an index: `raw = offset` for an item panel, `offset / viewport` otherwise
  [VERIFIED: crates/uno-element/src/selectors/flip_view.rs:529-573]. That part is right.
- An item panel is always set at once, never animated [VERIFIED: presenter:475-486]. So the end of a swipe jumps to the page there. Leave it and write
  it down; the default style is animated.

**Tests to write first:** the three upstream touch tests plus "fast and past half", each (a) with the implicit Fluent style and (b) with a VSP. Expect
(a) green except the new one, (b) red.

## 3. Buttons (CO-62)

### What WinUI does

`ButtonBase::OnPointerMoved` stores the position and, while the left button or finger is down and captured, sets `IsPressed` to "is the pointer still
over me" [VERIFIED: winui@14364e6c ButtonBase_Partial.cpp:613-645]:

```cpp
if (m_bIsPointerLeftButtonDown && bIsEnabled && nClickMode != xaml_controls::ClickMode_Hover &&
    m_bIsPointerCaptured && !m_bIsSpaceOrEnterKeyDown && !m_bIsNavigationAcceptOrGamepadAKeyDown)
{
    IFC(IsValidPointerPosition(&bIsValid));
    IFC(put_IsPressed(bIsValid));
}
```

"Over me" is a plain rectangle test against `ActualWidth` and `ActualHeight` with `static const double tolerance = 0.05;` on every side
[VERIFIED: :584-610]. The rules that follow:

| Case | Result |
|------|--------|
| Finger, pen or mouse leaves while held | `IsPressed` false. The capture stays. |
| Let go outside | No click. The release tests `IsPressed` only. |
| Comes back while still held | `IsPressed` true again; a release now clicks |
| Capture lost (a pan starts, the window loses it) | `IsPressed` false, no click |
| `ClickMode.Press` | Clicked at the press already; not changed |
| Space or Enter held at the same time | The pointer does not change `IsPressed` |

It is the same code for finger, pen and mouse. The release does not test the position itself. So a test must send a move before the release, as a real
device does.

### What is missing here

`create_with_handlers` registers Entered, Exited, Pressed, Released, CaptureLost, GotFocus, LostFocus, KeyDown and KeyUp, and no PointerMoved
[VERIFIED: crates/uno-element/src/button.rs:222-239]. The record `tracking/deviations/06-09-minimal-button.md` says so: "Still not ported:
`OnPointerMoved`/`IsValidPointerPosition`". All flags the handler needs are there already. While captured, moves go to the owner of the capture. The
position comes from `get_current_point(Some(&button))` [VERIFIED: crates/uno-element/src/pointer.rs:198-204].

### Who inherits it

| Control | Base | Work |
|---------|------|------|
| Button, ToggleButton, CheckBox, RadioButton, HyperlinkButton, AppBarButton, AppBarToggleButton, custom button classes | `create_with_handlers` | fixed by the one handler |
| **RepeatButton** (also the arrows and the track of a ScrollBar) | registers its own list [VERIFIED: scrolling/repeat_button.rs:113-126] | **must stay out** |
| Items of ListBox, ListView, GridView, ComboBox; MenuFlyoutItem | own code; the leave event ends the press | none, one test each |
| MenuFlyoutSubItem, TabViewItem | open or select at the press or release by their own rules | none |
| ToggleSwitch | works through a Thumb and Tapped | none |

WinUI overrides `RepeatButton::OnPointerMoved` on purpose without calling the base: "This interferes with the RepeatButton functionality"
[VERIFIED: winui@14364e6c RepeatButton_Partial.cpp:339-353].

**Pictures:** the pressed look now ends when the pointer leaves. No golden shows a held button outside its bounds `[ASSUMED]`.

## 4. Zoom with two fingers (CO-110)

### What is there and what is missing

| Part | State today |
|------|-------------|
| Hosts deliver a second finger | **Yes.** Windows: each `WM_POINTER*` message has its own id (`crates/uno-host-win32/src/wndproc_hook.rs`, `pointer_map.rs`). Browser: each pointer event has `pointerId`; the page sets `touchAction = 'none'`, so the browser itself does not zoom the canvas (`apps/catalog/web/input.js`) |
| Recogniser counts two fingers, scale, centre | **Yes** (`crates/uno-input/src/manipulation.rs`), tested by `two_finger_pinch_scale_delta_reports_scale_greater_than_one` |
| DM layer joins them | **No.** `DirectManipulation` has one `pointer_id: u32`, and `handle_down` always makes a new one [VERIFIED: direct_manipulation.rs:373-388, 877-887]. Two fingers are two separate pans that add up; no scale ever arises |
| Uno as a guide | **No help.** Its `DirectManipulation.cs` says multi-touch is "NOT SUPPORTED". The port designs this itself and writes a deviation |
| Zoom around the centre | There, but wrong, see below |
| Limits | There: `zoom_bounds` clamps, minimum 0.1 [VERIFIED: presenter:265-319] |
| Content smaller than the viewport | Cannot be pinched: `accepted_manipulation_modes` returns none when nothing can be panned [VERIFIED: presenter:907-919]. WinUI allows zoom whenever `ZoomMode` is not Disabled |
| Scroll range after a zoom | Wrong: `scrollable_offsets` uses `extent - viewport` without the factor [VERIFIED: presenter:870-884]. After zooming in, a finger cannot reach the end. Uno multiplies |
| **Hit test and transforms after a zoom** | **Missing, not in any list.** See below |
| Zoom snap points, zoom inertia | Not there. The properties exist, nothing reads them |
| Events | Wrong order and two kinds missing, see below |
| Scroll bars | They follow the zoomed range (ported tests cover it) |

### The zoom is invisible to hit tests

The presenter sets the scale on the picture only: `visual.set_scale(zoom, zoom, 1.0)`
[VERIFIED: crates/uno-element/src/scroll_content_presenter.rs:451-452]. The hit test and `transform_to_visual` use `element_local_matrix`: render
transform, flow direction, layout transform and offset, no zoom [VERIFIED: crates/uno-element/src/ui_element.rs:1520-1535, 1679-1684;
hit_test.rs:305]. So at zoom 2 a tap lands on the element that would be there at zoom 1, and every position inside zoomed content is wrong. Popups
that open at such an element stand wrong too. Uno has the scale in its transform: `matrix *= Matrix3x2.CreateScale(zoom);`
[VERIFIED: uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.cs:702-714].

**Do:** multiply the scale in `element_local_matrix` for the direct child of a zoomed presenter: transform, then scale, then offset. Keep
`element_transform_matrix` as it is, because the picture is made from it and already has the scale. At zoom 1 nothing changes. Without this the owner
will find in the first minute that a button in the zoomed area does not react.

The two rows of `EffectiveViewportScrollViewerTests` that wait for "EffectiveViewport divided by the visual zoom scale" may become possible with this.
Try them; if they need more, give them a new reason `[ASSUMED]`.

### Faults in the pinch maths of `dm_on_delta` (:996-1021)

1. `args.position` is in window coordinates ("The contact position in window coordinates", DM layer :109) but used as a point in the presenter.
2. It is the new centre of the fingers. The scale must happen around the old one, and the movement of the centre is the pan.
3. The shift that comes from the zoom is added to the remainder. An outer ScrollViewer then pans by a distance no finger moved.
4. The pan is limited with the range before the zoom.
5. The centring of small content is not taken into account.
6. Only `scale` is marked as used, not `expansion`.

Uno has faults 1 and 3 as well (`ScrollContentPresenter.Managed.cs:990-1066`), so it is no guide here. WinUI zooms first and then scrolls each axis by
the rest [VERIFIED: winui@14364e6c ScrollViewer_Partial.cpp:13432-13700]. The formula is in "Code Examples".

One more trap: content is centred only when the zoom is not 1 [VERIFIED: scroll_content_presenter.rs:444-450]. Small content that stands left or top at
zoom 1 jumps to the centre at zoom 1.01. The point between the fingers cannot stay in place on an axis where the content is smaller than the viewport,
in WinUI neither. But the jump should be tested. Keep the picture at zoom 1 as it is (goldens).

### Joining the fingers

- A new finger joins the running manipulation when it hits an element whose handler chain shares a claimed handler, and the manipulation is preparing
  or interacting (not coasting). Otherwise it gets its own, as today.
- `DirectManipulation` holds a small list of ids. `is_tracking` tests membership. At most two are fed; a third is swallowed. The recogniser ignores it.
- `steal_pointer` must run for **every** joined finger when the manipulation starts, and at once for a finger that joins later. Otherwise a button under
  the second finger clicks.
- **One finger lifts:** the recogniser then ends the manipulation or starts the inertia [VERIFIED: manipulation.rs:590-632]. WinUI goes on panning with
  the finger that is left `[ASSUMED]`. Do: start a new manipulation for that finger with the same handlers, without inertia for the old one, and
  without a completed event to the handlers in between. Else the owner sees the content stick after a pinch.
- Give the handlers the number of fingers. Uno clears its speed tracker when it changes, so that a lifted finger does not cause a fling.
  The fields added to `DmDeltaArgs` are additive; the presenter needs no change in that plan.
- **Who wins:** an element with its own `ManipulationMode=Scale` inside the ScrollViewer must keep both fingers. The upstream test
  `When_PinchOnScaleGrid_InsideScrollViewer_Then_ManipulationDoesNotCompletePrematurely` is about that; today it waits
  (`awaiting:v2:needs multi-contact direct manipulation …`).

### Zoom and item panels

WinUI hands the factor to the panel. Here the presenter returns early for an item panel and never scales it
[VERIFIED: scroll_content_presenter.rs:398-425]. ListBox has `ZoomMode` Disabled by default. Do: offer no pinch when the content is an item panel, and
write the deviation.

### Order of the events

WinUI [VERIFIED: winui@14364e6c ScrollViewer_Partial.cpp:12887-13045, 13983, 14684-15030]:

1. `DirectManipulationStarted`; the mode "intermediate" begins.
2. For each movement: `ViewChanging` once (with the next and the final view), then `ViewChanged` once with `IsIntermediate` true. Zoom and both offsets
   change before the events.
3. At the end, after the inertia: one `ViewChanged` with `IsIntermediate` false, only if one was raised during the gesture.
4. `DirectManipulationCompleted`.

Here `ViewChanging` and the two `DirectManipulation` events are declared but never raised (`tracking/events-not-raised.txt`; Uno does not raise them
either). And a pinch raises a **final** `ViewChanged` in its middle: `set` calls `on_presenter_zoomed`, which calls `update(…, false)`
[VERIFIED: presenter:434-438; scroll_viewer.rs:631-635].

Zoom snap points: WinUI takes the nearest point inside the limits for both mandatory kinds [VERIFIED: winui@14364e6c ScrollViewer_Partial.cpp:12550-12620].
That is a few lines. Zoom inertia: the recogniser can compute scale inertia already (`manipulation.rs:679-733`), nothing uses it.

## 5. Upstream tests

The files under `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/` say what is ported. `cargo xtask port-status --check` compares them with the
tests that exist. Counts are from the tracker files.

| Upstream file | Tests | State |
|---------------|------:|-------|
| `Given_ScrollViewer` | 71 | 67 ported, 4 not applicable |
| `Given_ScrollViewer_Zoom` | 15 | 15 ported, all by code (`ChangeView`), none with fingers |
| `Given_ScrollViewer_ScrollChaining` | 13 | ported |
| `Given_ScrollViewer_Anchoring`, `…_AnchoringAllocations` | 21 | in the tracker, not touched here |
| `Given_FlipView` | 12 | 8 ported, 4 not applicable |
| `Given_ScrollBar` | 9 | 4 ported, 5 not applicable |
| `Given_ListBox`, `Given_Button`, `Given_RadioButton` | 2, 18, 13 | done except 2 waiting rows of RadioButton |
| `Given_GestureRecognizer` (unit tests) | 71 | ported |
| `Given_UIElement.Manipulations` | 2 | 1 ported, **1 to port: `When_PinchOnScaleGrid_InsideScrollViewer_Then_ManipulationDoesNotCompletePrematurely`** |
| `EffectiveViewportScrollViewerTests` | 5 | 3 ported, **2 wait for the zoom in transforms** |
| `Given_AccessibleScrollViewer` | 22 | 2 ported, 20 wait for the accessibility bridge; not this phase |

So criterion 4 ("the ported upstream tests for scrolling and zoom pass") means: keep these green, port one, try two. Two upstream files are not in the
tracker: `Given_FlipView.StackPanelItemsPanel_13944.cs` (1 test, it is about this overlay) and `Given_ScrollVelocityTracker.cs`. Add both and port what
applies.

Uno also has UI tests that need a running sample app: `FlipView_Tests.FlipView.cs`, `UnoSamples_Tests.ScrolViewer.cs`, `Manipulation_Tests.cs` and
`ScrollViewer_Pointer_Tests.cs`. They are not in the tracker and were not read in detail. 13-05 and 13-06 should look through them for cases.

In Uno's runtime tests no test was found for a button released outside, for a ListBox moved by a finger, or for a real pinch on a ScrollViewer. WinUI's
own tests for them are not in its public repository at this revision `[ASSUMED]`. The port writes its own.

## 6. Existing tests and goldens

| File | What to expect |
|------|----------------|
| `crates/uno-element/tests/scroll_viewer.rs`, `scroll_viewer_snap_zoom.rs`, `scroll_viewer_anchoring.rs` | must stay green unchanged; they cover pixel content |
| `tests/direct_manipulation.rs` | `second_press_cancels_running_inertia`, `inner_handler_remainder_passes_to_outer_handler` stay; new cases for two fingers |
| `tests/selectors.rs` (list box, flip view), `virtualizing_stack_panel.rs`, `scroll_bar.rs` | new cases; no existing number should change |
| `tests/button.rs`, `buttons.rs` | a test that releases outside after a move and expects a click would be wrong now; none was seen |
| `crates/uno-theme-fluent/tests/lists_fluent.rs`, `scroll_indicators.rs`, `control_release.rs` | FlipView with the Fluent style goes here |
| `tests/scroll_viewer_snap_zoom.rs: when_zoom_visual_scale_applied` | checks the scale of the picture; so the scale must stay on the visual |

**Goldens:** all are pictures at rest, with zoom 1 and no finger down. No golden should change `[ASSUMED]`. If one does, the plan stops for the owner
(D-90). Two things would change goldens and are therefore not proposed: new content on `apps/catalog/pages/Lists.xaml`, and a new entry in the page
menu.

## 7. Files shared with phases 14 and 28

Both phases have only their CONTEXT file so far. This table is a prediction from their items `[ASSUMED]`.

| File | Phase 13 | Other phase | Risk and rule |
|------|----------|-------------|---------------|
| `crates/uno-element/src/button.rs` | 13-02, one handler | 14: an access key clicks a Button (CO-158) | Small. The cause of CO-158 is in `access_keys/owner.rs`, which should ask the automation peer. 13-02 merges first |
| `crates/uno-element/src/ui_element.rs` | 13-06, `element_local_matrix` | 28: sizes that are NaN (CO-55), if fixed in the shared measure | Different functions. Merge main before 13-06 |
| `crates/uno-element/src/scrolling/scroll_viewer.rs` | 13-03, 13-07 | 28: only if its limit for nested handlers is put into the raising function | Section 8. Agree on one limiter, in phase 28 |
| `crates/uno-element/src/items_presenter.rs`, `items_control.rs` | probably not | 28: ItemsRepeater and templates (CO-16, CO-84) | none expected |
| `text_editing/*`, `parallel_timeline.rs`, `uno-xaml`, `uno-xamlc`, compiled theme files | none | 14 | none, unless open question 4 is answered with "back to WinUI's panel" |
| `tracking/deviations/*`, `tracking/events-not-raised.txt`, tracker files | new files, few lines | both | One file per deviation avoids conflicts |
| `.planning/ROADMAP.md`, `STATE.md` | status | both | Only the orchestrator writes them |

Phase 15 can run beside this phase and moves the hosts onto one driver. 13-08 adds only tests and a page there. Tell phase 15 about them.

## 8. Security and stability

| Risk | Where | State | Do |
|------|-------|-------|-----|
| Endless loop with a huge or infinite delta | OVP upward loop | possible in principle; hosts already refuse numbers that are not finite (`crates/uno-host/src/input_event.rs` `validate`), but chaining and app code reach the presenter too | In the new function: not finite gives 0; limit the delta to the pixel length of the content |
| Division by zero in the scale | `let scale = … { to.distance / from.distance }` and `to.scale / from.scale` [VERIFIED: crates/uno-input/src/manipulation.rs:858, 908] | two fingers on one point give infinity or NaN; `NaN.clamp` stays NaN | In the recogniser, where all callers pass: distance below a small minimum, or a result that is not finite, or 0, gives scale 1 |
| Bad zoom factor from the app | `ChangeView`, Min/Max | `ChangeView` refuses it; limits are at least 0.1. `set` itself clamps NaN to NaN | Refuse a factor that is not finite in `set` |
| Endless loop with tiny snap intervals | `while offset < 0.0 { offset += interval * static_zoom_factor; }` for centred points [VERIFIED: scroll_viewer_snap_points.rs:249-251] | when the interval is too small to change the number, it never ends; at low zoom sooner | Replace by one division |
| `ViewChanged` handler that scrolls again | `set` → `on_presenter_scrolled` → `update` → raise, all in one call; only an equal event is dropped [VERIFIED: presenter:489-506; scroll_viewer.rs:1364-1460] | two offsets that alternate nest until the app ends, by reading. Not named in CO-30 or CO-85 | Do not build a second limiter here. Report it to phase 28, which owns that. `ViewChanging` must not add a new way: raise it after the state is stored |
| Finger lost without an up | cancel, window loses the pointer | the DM layer handles cancel for one finger | Cancel of one finger ends its part; test that no id stays behind |
| Handler removes the ScrollViewer during the gesture | callbacks | handlers are copied out first and no borrow is held [VERIFIED: direct_manipulation.rs:544-546] | Keep that rule in the new code; one test |

## Standard Stack

No new crate and no new version. Everything is in the workspace.

| Part | Where | Use |
|------|-------|-----|
| Recogniser with two pointers, inertia | `crates/uno-input` | feed it, do not write another |
| Pixel to item translation | OVP `translate_*_pixel_delta_to_offset` | wrap it |
| Fling and speed | `scroll_fling_simulation.rs`, `scroll_velocity_tracker.rs` | keep; hand over steps instead of positions |
| Line and page of a panel | `scroll_viewer.rs` `scroll_in_direction` | reuse for the scroll bar |
| Window to element | `pointer.rs` `window_to_element`, `window_vector_to_element` | finger centre and pan inside the presenter |
| Injected input | `crates/uno-host-headless/src/input.rs` | add a finger with an own id |

**Installation:** none.

## Package Legitimacy Audit

No package is installed in this phase. Removed: none. Flagged: none.

## Architecture Patterns

### System Architecture Diagram

```
 finger 1, finger 2        wheel         scroll bar arrow / track     inner element (chaining)
        |                    |                      |                          |
   host: InputEvent          |                      |                          |
        |                    |                      |                          |
   DM layer: same claimed    |                      |                          |
   handler? join : new one   |                      |                          |
        |                    |                      |                          |
   recogniser: pan, scale,   |                      |                          |
   centre, speed             |                      |                          |
        |                    |                      |                          |
   presenter: dm_on_delta    |                      |                          |
        |-- scale? zoom first, around the old centre, inside the limits        |
        |-- pan ----------+  |                      |                          |
        |-- fling steps --+--|----------------------|--------------------------+
        |                 v  |                      |                          |
        |        scroll_by_pixels(dx, dy) <---------|--------------------------+
        |                 |  |                      |
        |     item panel? |  |                      |
        |       yes: pixels -> items, clamp, items -> used pixels
        |       no : offset + delta, clamp          |
        |                 |  v                      v
        |                 | panel's wheel     panel's line and page  (already right in items)
        |                 +---------+---------------+
        |                           v
        |                  set(offset, zoom)  --> layout --> picture and hit test, both with the zoom
        |                           v
        |                  ViewChanging, ViewChanged
        v
   pixels not used --> next handler outwards
```

### Pattern 1: One function that returns what it used
**What:** `scroll_by_pixels(presenter, dx, dy, options) -> (used_x, used_y)`, all in pixels of the presenter.
**When:** finger, release delta, fling frame, chaining. Not for the wheel, the thumb or the keyboard, which are right and animate by their own rules.
**Why:** the callers need the used distance for the remainder and for the end of a fling. Today each works it out from offsets, which breaks with items.

### Pattern 2: A fling is a list of steps
Keep the simulation as it is. Start it at 0 and pass `position(now) - position(previous)` to `scroll_by_pixels`. An axis ends when its time is over or
when less than half a pixel of a wanted step was used. The present test (`h > 0.0 && h < max_h`) compares pixels with items.
For pixel content the result must stay the same: keep the sum of the steps instead of rounding each one, and leave the existing fling tests unchanged.

### Pattern 3: Zoom first, then pan
As WinUI. Zoom moves the offset; the pan is a normal pan with the range after the zoom. Only the pan can leave a remainder.

### Files

| File | Plan |
|------|------|
| `scrolling/scroll_content_presenter_managed.rs` | 01, 03, 06, 07 (therefore different waves) |
| `virtualization/oriented_virtualizing_panel.rs` | 01 |
| `scrolling/scroll_viewer.rs` | 03, 07 |
| `scrolling/scroll_viewer_scroll_chaining.rs` | 03 |
| `scrolling/scroll_viewer_snap_points.rs` | 05, 07 |
| `selectors/flip_view.rs` | 05, only if a test asks for it |
| `direct_manipulation.rs`, `direct_manipulation/*`, `uno-input/src/manipulation.rs`, `uno-host-headless/src/input.rs` | 04 |
| `scroll_content_presenter.rs`, `ui_element.rs` | 06 |
| `button.rs` | 02 |
| `apps/catalog`, `uno-host-win32/tests`, `tools/wasm` | 08 |

### Anti-Patterns to Avoid
- **A test for "is this an item panel" in every caller.** That is how three callers stayed wrong. One function decides.
- **Reading the used distance back from offsets.** It is in items.
- **`ChangeView` for touch.** It arms an intent that the next layout applies again against the finger (`scroll_viewer_scroll_chaining.rs:124-126`).
- **Adding PointerMoved to the shared list of RepeatButton.**
- **Setting the zoom as a layout transform as well as a visual scale.** The picture would be scaled twice.
- **Changing `Lists.xaml` for the owner's check.** It changes goldens.

## Don't Hand-Roll

| Problem | Don't build | Use instead | Why |
|---------|-------------|-------------|-----|
| Scale and centre of two fingers | own distance maths in the DM layer | the recogniser | Rotation, thresholds and inertia are ported with 71 tests |
| Pixels to items | a table of item heights | OVP translation | Mixed heights and items that are not realised are solved there |
| Arrow and page for item lists | new cases in the scroll bar handler | `scroll_in_direction` | Right and tested since 261228-k83 |
| Window to presenter coordinates | subtracting offsets by hand | `window_to_element` | Outer zoom, RTL and render transforms |
| A limit for handlers that nest | a counter in the ScrollViewer | phase 28 | One rule for all events |
| Synthetic touch on Windows | a new tool | `crates/uno-host-win32/tests/pointer_injection.rs` | Already injects touch and pen through the system |

## Common Pitfalls

### Pitfall 1: The used distance at an edge
**What goes wrong:** At the end of the list an outer ScrollViewer does not take over, or takes over too early.
**Why:** traps 1 and 4 of section 1. **Avoid:** clamp in items, then convert back. **Warning sign:** a test with items of different height passes in the
middle of the list and fails at the ends.

### Pitfall 2: Offsets between two layouts
**What goes wrong:** Several moves arrive before the next measure; the first visible item is old.
**Why:** the translation uses the last measured first item plus the difference to the current offset, and an average size for items it does not have.
**Avoid:** nothing to build, but test three moves without a layout in between.

### Pitfall 3: The two-page flip hides behind green tests
**Avoid:** test the fast long swipe with at least three pages. With two pages the last-page rule hides it.

### Pitfall 4: A click after a pinch
**What goes wrong:** The button under the second finger clicks. **Avoid:** cancel each joined finger in the tree. Test with a button under both fingers.

### Pitfall 5: A fling after a pinch
**What goes wrong:** One finger lifts, the centre jumps, the speed tracker sees a very fast move. **Avoid:** 13-04 gives the number of fingers to
the handlers; 13-06 clears the tracker in the presenter when it changes.

### Pitfall 6: Between wave 2 and wave 3
After 13-04 the old pinch maths becomes reachable. **Avoid:** do not ship or show the state in between; 13-06 follows at once.

### Pitfall 7: Mouse tests that prove nothing for touch
Only touch and pen go through the DM layer. A held mouse does not pan. **Avoid:** test buttons with both, scrolling with touch.

### Pitfall 8: Compiled and loaded theme
The catalog runs with the loader and with the compiled theme. **Avoid:** run FlipView tests of `uno-theme-fluent` also with `--features compiled`.

## Code Examples

Sketches in the style of the present code. Function names that do not exist yet are proposals; the design is `[ASSUMED]` until the first test is green.

### The one path

```rust
/// `ScrollViewer::ScrollByPixelDelta` (ScrollViewer_Partial.cpp:6126-6290) for one axis.
/// Scrolls by `delta` pixels and returns the pixels used.
fn scroll_axis_by_pixels(presenter: &DependencyObject, horizontal: bool, delta: f64) -> (f64 /* new offset */, f64 /* used */) {
    if !delta.is_finite() || delta == 0.0 { return (current, 0.0); }
    match scroll_info_provider(presenter).filter(|panel| ovp::is_horizontal(panel) == horizontal) {
        Some(panel) => {
            let mut rest = delta.clamp(-content_length, content_length); // the walk is one step per item
            let wanted = translate(&panel, &mut rest);                   // items
            let target = wanted.clamp(0.0, scrollable_items);
            // Not clamped: everything was used. Clamped: walk the items between the two offsets.
            let used = if target == wanted && target > 0.0 { delta } else { pixels_between(&panel, current, target) };
            (target, used)
        }
        None => { let target = (current + delta).clamp(0.0, max); (target, target - current) }
    }
}
```

`compute_physical_from_logical_offset` (OVP:1057, unused) is not the inverse that is needed: it starts from the first realised child. Write
`pixels_between` as a short walk with `realized_item_dimension`, and share that with the translation.

### ButtonBase

```rust
/// `ButtonBase::OnPointerMoved` (ButtonBase_Partial.cpp:613-645). RepeatButton does not register it.
extern "C" fn on_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    // pointer down, captured, enabled, not ClickMode.Hover, no key held:
    let point = pointer_args.get_current_point(Some(&button)).position;
    const TOLERANCE: f64 = 0.05;
    let inside = (-TOLERANCE..=width + TOLERANCE).contains(&point.x) && (-TOLERANCE..=height + TOLERANCE).contains(&point.y);
    set_flag(&button, PROP_BUTTONBASE_ISPRESSED, inside);
}
```

The upstream handler does not mark the event as handled. Neither should this one.

### Zoom around the point between the fingers, for one axis

```
c0 = old centre in the presenter, pan = new centre - old centre
k(z) = the space before the content when it is smaller than the viewport, else 0
q  = (offset + c0 - k(z0)) / z0                      the content point under the fingers
z1 = clamp(z0 * scale, min, max)
a  = clamp(q * z1 - c0 + k(z1), 0, max(0, extent * z1 - viewport))     zoom
b  = clamp(a - pan,              0, max(0, extent * z1 - viewport))     pan
remainder of the pan = pan - (a - b);  remainder of the scale = 1, of the expansion = 0
```

Check in a test: the content point under the new centre is `q`, within half a pixel, as long as nothing was clamped.

## State of the Art

| Before | After this phase |
|--------|------------------|
| Finger, fling, arrows, track and chaining each add to the offset | one function in pixels |
| A swipe end uses WinUI's formula for `ChangeView` | the rule of the system component |
| One finger per manipulation | up to two |
| Zoom only in the picture | also in hit tests and positions |

Uno has the same faults in the item panel case, the pinch coordinates and the remainder. They may be worth a report upstream; that is the owner's decision.

## Suggested plans

| Plan | Wave | Content | Requirement |
|------|:---:|---------|-------------|
| **13-01** Thin slice: the finger moves a long ListBox | 1 | Red test first: 1000 items, 30 px of finger, content moves 30 px. The one function, with the guards and the used pixels. Pan and release delta use it. Items of different height, both ends, remainder to an outer ScrollViewer, a test for a list that does not virtualise (trap 3). The rest of the fling is switched off for item panels until 13-03 if needed | LAYT-05, CTRL-01 |
| **13-02** A click can be taken back | 1 | The handler, finger, pen and mouse, leave, return, `ClickMode`, keys, RepeatButton unchanged, one test per inheriting control and for list and menu items. Update record 06-09 | TREE-13 |
| **13-03** Fling, arrows, track, chaining | 2 | Fling by steps; scroll bar through `scroll_in_direction`; chaining; single snap for item panels = next whole item | LAYT-05, CTRL-01 |
| **13-04** The second finger joins | 2 | DM layer, number of fingers, one finger lifts, cancel, safe scale values, a finger with an own id in the headless host, the upstream Scale grid test. Additive for the presenter | TREE-14 |
| **13-05** One swipe, one page | 3 | The eight tests of section 2 first, then the snap rule, then what is still red. The upstream test 13944. Correct the text of CO-155 | LAYT-05 |
| **13-06** Zoom around the fingers | 3 | Zoom in `element_local_matrix`; the formula; range after zoom; small content; remainder; speed tracker cleared when a finger comes or goes; no pinch on item panels; the two EffectiveViewport rows | TREE-14 |
| **13-07** Events, zoom snap points, zoom inertia | 4 | One final `ViewChanged`; `ViewChanging`; `DirectManipulation*` events; snap points; inertia | CTRL-01, TREE-14 |
| **13-08** Real hosts and the owner's check | 4 | Page for the check (question 1), with a long ListBox, a FlipView with five pages, a zoomable picture with buttons and two elements with a `ContextFlyout`; two-finger tests on Windows and in the browser; tracker, deviations, list for the owner. The check itself comes after 13-07 | all |

13-01 and 13-02 share no file. 13-03 and 13-04 share none if 13-04 stays additive. 13-05 touches the snap file, 13-06 the presenter. 13-07 and 13-08
share none.

If time gets short: 13-07 can go last or to a later phase, except the final `ViewChanged` in the middle of a pinch, which belongs to criterion 4.

## Assumptions Log

| # | Claim | How sure | Risk if wrong |
|---|-------|----------|---------------|
| A1 | The default FlipView has a StackPanel, so CO-155 as written does not happen there | 90 % | 13-05 becomes larger; its first test shows it |
| A2 | A fast swipe past half a page flips two pages | 85 % | One test less to turn green |
| A3 | No golden changes in this phase | 90 % | The plan stops for the owner |
| A4 | After a pinch WinUI goes on panning with the finger that is left | 75 % (the system component is closed) | Different feel; the owner's check shows it |
| A5 | The zoom can go into `element_local_matrix` without changing pictures | 85 %; its callers are the hit test and `transform_to_visual` only | A second place needs the factor |
| A6 | A nested ScrollViewer keeps the scale also at its limit; the outer one does not zoom on | 60 % | Rare; one line |
| A7 | At the zoom limits the content stops hard. WinUI's system component gives a little and springs back | 90 % that it differs | A deviation record; no bounce is planned |
| A8 | A drag of more than one full page moves more than one page, as in WinUI. D-02 is read as "one normal swipe" | 60 % | If the owner wants a hard limit: one clamp in FlipView |
| A9 | The two EffectiveViewport rows pass once transforms know the zoom | 50 % | They keep waiting, with a new reason |
| A10 | Phases 14 and 28 touch the files of section 7 | 60 % | More merging |
| A11 | A phone can open the browser build over the local network without HTTPS. The build uses no threads | 75 % | The owner's check needs a tunnel or a certificate |
| A12 | WinUI has no public tests for a pinch on a ScrollViewer at this revision | 80 % | A few more tests to port |
| A13 | The page of question 1 can stay out of the normal build with a cargo feature | 80 % | A separate small app or example for the check |
| A14 | A VSP that does not virtualise moves by the wrong distance, here and in WinUI | 75 % | One task less |

## Open Questions (RESOLVED)

The owner accepted every default on 2026-12-30: D-06 to D-09 in 13-CONTEXT.md, in the same order.

1. **Where does the owner check the long list and the zoom?** The catalog has a ListBox with three items, a FlipView with two pages and no ScrollViewer
   with zoom. More content on a catalog page, or a new page in the menu, changes goldens.
   **Default:** a page "Touch" that is only built with a cargo feature and opened by name on Windows and in the browser. The normal build, its menu,
   its goldens and its size should then stay as they are `[ASSUMED]`. What the plan must respect: `apps/catalog/build.rs` embeds every file in
   `pages/`, so the file goes into another folder and is added only with the feature. `all_pages()` drives `--page` and many catalog tests, so the page
   stays out of it in the normal build. The browser start accepts only `--scale` in the normal package, and `index.html` passes nothing else
   [VERIFIED: apps/catalog/src/browser.rs:46-100; web/index.html:103]; so the package with the feature must open the page by itself.
   **Otherwise:** a normal catalog page; then the owner approves new pictures for each page that shows the menu, and the size.
2. **Raise `ViewChanging`, `DirectManipulationStarted` and `DirectManipulationCompleted` now?** WinUI does, Uno does not.
   **Default:** yes, in 13-07. **Otherwise:** they stay in the list of events that are never raised, and only the final `ViewChanged` is corrected.
3. **Zoom snap points and zoom inertia in this phase?** No success criterion asks for them; the properties exist and do nothing.
   **Default:** yes, both in 13-07. **Otherwise:** a new carry-over item, and 13-07 shrinks to the events.
4. **Does FlipView keep Uno's `StackPanel` in the default style?** Its reason ("not implemented") no longer holds here.
   **Default:** keep it. It is animated, and nothing in the pictures moves. **Otherwise:** WinUI's virtualising panel comes back: less memory with
   many pages, but the end of a swipe jumps, and goldens need a check.

The device for the check is settled by D-05. `research/SUMMARY.md` still says "on the Pixel in phase 29" for the case without a touch screen; the newer
decision wins: a phone in the browser build.

## Environment Availability

| Dependency | Needed for | Available | Version | Fallback |
|------------|-----------|-----------|---------|----------|
| Rust | all | yes | 1.100.1 (pinned) | none |
| Skia library | element and golden tests | not checked | | `tools/fetch-skia.ps1` |
| Node | browser tests | yes | 24.8.0 | none |
| PowerShell | `tools/wasm/build.ps1` | yes | 7.6.11 | none |
| Emscripten, browsers for the driver | browser tests | not checked | | the CI job |
| Windows desktop session for injected touch | `pointer_injection.rs` | the test prints `SKIPPED:` without one | | headless tests |
| Touch screen or phone | the owner's check | the owner knows | | D-05 |

Nothing here blocks the start.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test`, Rust 1.100.1 |
| Config file | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| Quick run command | `cargo test -p uno-element --test <file> <name>` |
| Full suite command | `cargo test --workspace --no-fail-fast` |

### How to test without a touch screen

1. **Headless, in `uno-element`:** build an `InputEvent` with an id, `PointerDeviceKind::Touch`, position and time, and send it through
   `window_input`. The helpers exist: `touch(id, …)` in `tests/direct_manipulation.rs`, `finger_drag` in `tests/selectors.rs`, `pointer_event` in
   `tests/support/mod.rs`. Time is a number in the event, so slow and fast swipes are exact and repeatable. This covers almost everything.
2. **Headless host:** `host.finger()` always has id 42 [VERIFIED: crates/uno-host-headless/src/input.rs:375-377]. Add a second function that takes the id,
   as Uno's `GetFinger(id: 101)`.
3. **Windows, through the system:** `crates/uno-host-win32/tests/pointer_injection.rs` uses `CreateSyntheticPointerDevice`. Extend it to two contacts;
   it proves the ids and positions of real messages.
4. **Browser:** `tools/wasm/scenarios/input-fonts.mjs` sends `Input.dispatchTouchEvent` through the browser's debug interface. `touchPoints` takes two
   points. One scenario: pinch on the check page, read the zoom factor.

The owner then checks only what a machine cannot: whether it feels right.

### Phase Requirements to Test Map

| Requirement | Behaviour | Type | Command | Exists? |
|-------------|-----------|------|---------|---------|
| LAYT-05 | 30 px of finger move a long ListBox by 30 px; also with mixed heights, at both ends, without virtualising | element | `cargo test -p uno-element --test virtualizing_stack_panel touch` | file yes, cases new |
| LAYT-05 | Arrow moves 16 px, track one viewport, thumb as before | element | `cargo test -p uno-element --test scroll_bar item_panel` | file yes, cases new |
| LAYT-05 | A fling on a ListBox travels as far as on the same content in pixels, within one item | element | `cargo test -p uno-element --test virtualizing_stack_panel fling` | new |
| LAYT-05 | One page per swipe: slow short, slow long, fast short, fast long; StackPanel and VSP | element | `cargo test -p uno-element --test selectors flip_view` | file yes, cases new |
| LAYT-05 | The same with the Fluent style, loaded and compiled | theme | `cargo test -p uno-theme-fluent --test lists_fluent flip_view`, also with `--features compiled` | file yes, cases new |
| CTRL-01 | Pixels not used go outwards; chaining from an inner element | element | `cargo test -p uno-element --test scroll_viewer --test direct_manipulation` | files yes, cases new |
| CTRL-01 | Ported scroll tests stay green; tracker is true | gate | `cargo xtask port-status --check` with the test log, as in `ci.yml` | yes |
| TREE-13 | Let go outside: no click; return: click; finger, pen, mouse; RepeatButton unchanged | element | `cargo test -p uno-element --test button --test buttons` | files yes, cases new |
| TREE-14 | Two fingers give one manipulation; one lifts, the other pans; no click under a finger | element | `cargo test -p uno-element --test direct_manipulation two_fingers` | file yes, cases new |
| TREE-14 | The content point under the centre stays, within half a pixel; limits; small and large content; nested | element | `cargo test -p uno-element --test scroll_viewer_snap_zoom pinch` | file yes, cases new |
| TREE-14 | A tap in zoomed content hits the element the user sees | element | `cargo test -p uno-element --test hit_test zoom` | file yes, cases new |
| TREE-14 | Order of events in a pinch, exactly one final `ViewChanged` | element | `cargo test -p uno-element --test scroll_viewer_snap_zoom events` | new |
| TREE-14 | Bad numbers: fingers on one point, infinite and huge deltas, tiny snap interval; each ends quickly | unit | `cargo test -p uno-input`; `cargo test -p uno-element --test scroll_viewer bad_numbers` | new |
| LAYT-05, TREE-14 | Two contacts through real hosts | window, browser | `cargo test -p uno-host-win32 --test pointer_injection`; the scenario in `tools/wasm` | files yes, cases new |
| all | Points 1 to 4 by hand | person | the owner, on the check page | the page is new |

### Sampling Rate

- **Per task commit:** the quick command, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **Per wave merge:** the full suite, then `cargo test -p catalog --test goldens_catalog`
- **Phase gate:** full suite and CI green, then the owner's check

### Wave 0 Gaps

- [ ] A helper that builds a long ListBox with the default panel and reads the position of an item in the window (13-01)
- [ ] A helper for two fingers with ids and times (13-04)
- [ ] A finger with an own id in the headless host (13-04)
- [ ] The page for the check (13-08, question 1)

No framework has to be installed.

### The owner's list (short)

**Check 2** of the carry-over file, as it is written there: "On a touch screen, hold a finger for about a second on an element with a ContextFlyout, once
on a plain page and once inside a ScrollViewer. Lift the finger, then tap an item. Expected: the menu opens during the hold, stays open, and the item
runs." [VERIFIED: .planning/research/v1.0-CARRYOVER.md:403] No catalog page sets a
`ContextFlyout` either, so the check page needs two such elements, one of them inside a ScrollViewer. No item of this phase changes the long press; if the
check fails, it is a new item.

**Points 1 to 4:**

1. Drag a list of 1000 rows: the row stays under the finger. Flick it: it glides and stops. Click the arrow and the track of its scroll bar.
2. Swipe the FlipView slowly and fast, five times each: always one page.
3. Press a button, slide off, let go: nothing. Slide back on: it clicks.
4. Pinch a picture with buttons on it: the point between the fingers stays. Lift one finger: it goes on moving. Tap a button in the zoomed picture.

## Security Domain

### Applicable ASVS Categories (level 1)

| Category | Applies | Control |
|----------|---------|---------|
| V2 Authentication, V3 Session, V4 Access Control | no | none in this phase |
| V5 Input Validation | yes | `InputEvent::validate` at the border; finite and limited numbers in the scroll function and the recogniser |
| V6 Cryptography | no | none |

### Known Threat Patterns

| Pattern | STRIDE | Mitigation | Plan |
|---------|--------|------------|------|
| Endless or very long loop from a pixel distance | Denial of service | refuse numbers that are not finite, limit to the content length | 13-01 |
| Infinite or NaN scale from two fingers on one point | Denial of service | scale 1 for a distance near zero | 13-04 |
| NaN in a stored zoom factor makes the page useless for good | Denial of service | refuse in `set` | 13-06 |
| Endless loop from a tiny snap interval | Denial of service | one division | 13-05 |
| An unintended click after a slide or a pinch | Tampering | `IsPressed` follows the pointer; every joined finger is cancelled in the tree | 13-02, 13-04 |
| A tap in zoomed content triggers a different button than the one seen | Spoofing | zoom in hit tests | 13-06 |
| Finger ids that stay after a cancel | Denial of service | list emptied on up, cancel and completion; test | 13-04 |
| `ViewChanged` handlers that nest without end | Denial of service | phase 28; this phase adds no new nesting | report |

No new unsafe code, no network, no files.

## Sources

### Primary (HIGH confidence)
- The port at `7e0c6c08`: the files named above, read with their lines.
- `winui@14364e6c src/dxaml/xcp/dxaml/lib/`: `ScrollViewer_Partial.cpp/.h`, `OrientedVirtualizingPanel_Partial.cpp`, `ButtonBase_Partial.cpp`,
  `RepeatButton_Partial.cpp`, `FlipView_Partial.cpp`.
- `uno@2644c82a6f src/Uno.UI/UI/Xaml/`: `ScrollContentPresenter.Managed.cs`, `ScrollViewer.SnapPoints.cs`, `Internal/DirectManipulation.cs`,
  `UIElement.cs`.
- `.planning/`: ROADMAP, REQUIREMENTS, `research/SUMMARY.md`, `research/v1.0-CARRYOVER.md`; `tracking/`.

### Secondary (MEDIUM confidence)
- https://learn.microsoft.com/en-us/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls.snappointstype (snap point rules)
- https://learn.microsoft.com/en-us/windows/win32/api/directmanipulation/ne-directmanipulation-directmanipulation_snappoint_type (same rule: for the
  single kinds the point "depends on where inertia started")

### Tertiary (LOW confidence)
- None used.

## Metadata

**Confidence breakdown:**
- Causes: HIGH for CO-15, CO-62 and CO-110; MEDIUM for FlipView, because no test was run
- Design: MEDIUM; the used pixels at the edges and the joining of fingers are new, without an upstream model
- Pitfalls: HIGH where a line is named, MEDIUM otherwise

**Research date:** 2026-12-30
**Valid until:** the merge of phase 14 or 28 into the same files, else 30 days

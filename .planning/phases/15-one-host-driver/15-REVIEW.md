---
phase: 15-one-host-driver
reviewed: 2027-01-01T15:43:04Z
depth: standard
files_reviewed: 105
files_reviewed_list:
  - apps/catalog/Cargo.toml
  - apps/catalog/src/browser.rs
  - apps/catalog/src/main.rs
  - apps/catalog/src/shell.rs
  - apps/catalog/tests/missed_frames.rs
  - apps/catalog/tests/restart.rs
  - apps/catalog/tests/surface_loss_win32.rs
  - apps/catalog/web/index.html
  - apps/catalog/web/input.js
  - apps/catalog/web/pump.js
  - apps/catalog/web/surface.js
  - apps/hello/src/main.rs
  - crates/uno-anim/src/time_manager.rs
  - crates/uno-anim/src/timeline.rs
  - crates/uno-appmodel/src/clipboard.rs
  - crates/uno-appmodel/src/display_information.rs
  - crates/uno-binding/src/binding_expression.rs
  - crates/uno-binding/src/property_path_step.rs
  - crates/uno-binding/tests/binding_expression.rs
  - crates/uno-dispatch/src/dispatcher_queue.rs
  - crates/uno-dispatch/src/dispatcher_timer.rs
  - crates/uno-dispatch/tests/dispatch.rs
  - crates/uno-dispatch/tests/upstream_timers.rs
  - crates/uno-element/Cargo.toml
  - crates/uno-element/src/access_key_manager.rs
  - crates/uno-element/src/automation/framework_element_automation_peer.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/data_template.rs
  - crates/uno-element/src/dropdowns/auto_suggest_box.rs
  - crates/uno-element/src/dropdowns/combo_box.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/focus_manager.rs
  - crates/uno-element/src/host_driver.rs
  - crates/uno-element/src/image.rs
  - crates/uno-element/src/input_manager.rs
  - crates/uno-element/src/key_tip_manager.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/page.rs
  - crates/uno-element/src/popup.rs
  - crates/uno-element/src/repeater/build_tree_scheduler.rs
  - crates/uno-element/src/repeater/recycle_pool_factory.rs
  - crates/uno-element/src/sample_edit.rs
  - crates/uno-element/src/selectors/collection_view_source.rs
  - crates/uno-element/src/selectors/selector.rs
  - crates/uno-element/src/simple_transitions.rs
  - crates/uno-element/src/text_editing/text_command_bar_flyout.rs
  - crates/uno-element/src/tool_tip_service.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
  - crates/uno-element/src/window.rs
  - crates/uno-element/tests/combo_box_editable.rs
  - crates/uno-element/tests/display_scale.rs
  - crates/uno-element/tests/ends.rs
  - crates/uno-element/tests/ends_main.rs
  - crates/uno-element/tests/frame_navigation.rs
  - crates/uno-element/tests/host_driver.rs
  - crates/uno-element/tests/state_change.rs
  - crates/uno-element/tests/strict_diagnostics.rs
  - crates/uno-element/tests/support/mod.rs
  - crates/uno-element/tests/templates.rs
  - crates/uno-element/tests/theme_flip.rs
  - crates/uno-host-headless/src/headless_host.rs
  - crates/uno-host-headless/src/lib.rs
  - crates/uno-host-headless/tests/display_scale.rs
  - crates/uno-host-headless/tests/idle.rs
  - crates/uno-host-headless/tests/text_input.rs
  - crates/uno-host-wasm/src/assets.rs
  - crates/uno-host-wasm/src/input.rs
  - crates/uno-host-wasm/src/lib.rs
  - crates/uno-host-wasm/tests/driver.rs
  - crates/uno-host-win32/README.md
  - crates/uno-host-win32/src/element_host.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/host_services.rs
  - crates/uno-host-win32/src/ime.rs
  - crates/uno-host-win32/src/key_map.rs
  - crates/uno-host-win32/src/lib.rs
  - crates/uno-host-win32/src/render_thread.rs
  - crates/uno-host-win32/src/surfaces.rs
  - crates/uno-host-win32/src/wndproc_hook.rs
  - crates/uno-host-win32/tests/render_thread.rs
  - crates/uno-host/src/lib.rs
  - crates/uno-imaging/src/asset_loader.rs
  - crates/uno-imaging/src/bitmap_image.rs
  - crates/uno-imaging/src/pending_image_releases.rs
  - crates/uno-meta/src/dynamic_metadata.rs
  - crates/uno-props/src/inherited_properties.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-styling/src/application.rs
  - crates/uno-styling/src/framework_theming.rs
  - crates/uno-styling/src/scoped_resources.rs
  - crates/uno-theme-fluent/tests/control_release.rs
  - crates/uno-theme-fluent/tests/display_scale.rs
  - crates/uno-xaml/tests/markup_extensions.rs
  - crates/uno-xamlc/tests/fixtures/xbind/FramePage.xaml
  - crates/uno-xamlc/tests/generated/xbind/frame_page.rs
  - crates/uno-xamlc/tests/generated/xbind/helpers.rs
  - crates/uno-xamlc/tests/generated/xbind/mod.rs
  - crates/uno-xamlc/tests/generated/xbind/xamlc-coverage.json
  - crates/uno-xamlc/tests/xbind.rs
  - tools/wasm/build.ps1
  - tools/wasm/scenarios/pump.mjs
  - tools/wasm/test.mjs
findings:
  critical: 0
  warning: 3
  info: 3
  total: 6
  necessity: 0
status: issues_found
---

# Phase 15: Code Review Report

**Reviewed:** 2027-01-01T15:43:04Z
**Depth:** standard; deep for the driver, the content root, the window, the four hosts, `uno-capi` and `uno-imaging`
**Files Reviewed:** 105; the generated files under `tests/generated` only for a glance. WR-01 and IN-03 are in two files that the phase did not change,
`crates/uno-element/src/shapes/shape.rs` and `crates/uno-capi/src/host_contract.rs`
**Status:** issues_found

## Summary

No blocker was found: no lost wake, no busy loop, no borrow that is open while code of the app or a Win32 call comes back into the host, and nothing of
an old run that the next one meets in normal use. Three warnings remain. After a change of the display scale, the line of a shape on a page that was out
of the tree keeps its old width. The browser page watches the wrong scale after the first change. And a browser start that works after one that failed
stays invisible; the test for this path cannot see it.

**How it was checked.** The diff from `main` to `dbe4e1d3` was read, and the calls around it in the whole files. Later commits change only `.planning`.
Decisions (D-06 to D-10), deviation records, `deferred-items.md` and the limits named in the summaries are not repeated here. Each finding was checked a
second time in the code. Nothing was built and no test was run, so each finding says what is proved from the code and what is only suspected.

Traced without a finding:

- **Driver:** a request during a frame is kept, a pause is a wake time, and the time never goes back. Hidden means no frame but still timers. `end` marks
  itself first, takes each list out before the drop, and its rounds are limited.
- **Windows, loop:** a redraw during a job or a pause, the rounding and the clamp of the timer, a `Resized` that is dropped in a nested loop (the next
  `draw` heals it), a render event while the core is borrowed, and minimise with a job in flight.
- **Windows, end and start:** events of an old window are dropped by their id, the order of render thread, surface, hook and window in `end_run`, late
  wake messages, and the error paths of a run. The recursion of `change_surface` ends.
- **Reset status of OpenGL:** the addresses 0 to 3 and -1 are left out, the type of the function is right, it is asked only on a robust context that is
  current, and a lost context is abandoned before the drop.
- **Input method:** `remove_window` closes an open composition, and no borrow is held over `ImmNotifyIME`.
- **Dispatcher:** timers and queues have ids of their own, an old queue does not take the new one away, and no handler runs under the borrow.
- **Scale:** nested changes in `ContentRoot::set_metrics`, open popups, `set_root_visual(None)`, and the order "display service, images, root" in the hosts.
- **Browser:** `page::retain` and `page::end`, the generation of wake messages and timers, listeners that are removed by name, and a start while hidden.
- **Weak values:** `Page.Frame`, `ScrollOwner`, resource scopes and the steps of a binding path. Dead entries are dropped outside of the borrow.
- **Headless host and C interface:** an error gives a pause, and `u64::MAX` as "none" fits both sides.
- **Tests:** `live_objects` counts per thread, so tests of one program do not disturb each other. Besides the tests that the summaries name, only the
  one in WR-03 passes with a defect in the path that it runs.

**Not reviewed.** Nothing was run: no test, no browser, no real driver reset, no second monitor, no macOS and no Linux. The generated files and the
JSON file under `crates/uno-xamlc/tests/generated` were only looked at. Speed and size were not looked at. No necessity finding was found.

## Warnings

### WR-01: A shape that was out of the tree keeps the line width of the old display scale

**File:** `crates/uno-element/src/shapes/shape.rs:270-281`, `crates/uno-element/src/live_tree.rs:215-217`
**Issue:** The width of the line is rounded for the scale of now when the shape is drawn (`actual_stroke_thickness`, called in `shape_record`). But
`set_render` asks for a new drawing only when `ShapeRender` has changed, and the width is not a part of it. In the live tree this does no harm, because
`recursive_invalidate_measure` draws every element again. An element that is out of the tree is not reached. `enter` makes it dirty for measure and
arrange only. Plan 15-05 (line 110) says that this is enough. Its summary found that layout alone is not enough for shapes, but only the walk was changed.

Failure: a page has `<Path Width="16" Height="16" Stroke="Black" StrokeThickness="1" Data="..." />`.

1. The page is drawn at 100 %. Then a Frame with a cache shows another page, or the path is in a flyout that closes.
2. The window goes to a screen with 150 %.
3. The page comes back. Arrange gives the same outline, scale and offset, and the size is the same, so nothing is drawn again.
4. The line stays 1 DIP, which is 1.5 pixels and blurred. A fresh page draws 2 pixels. It stays so until something else changes the shape.

All shapes can have this, also Rectangle and Ellipse: their outline is made with the width that is not rounded (`layout_stroke_thickness`), so it stays
the same when the size does. This is not the deviation of Border: there the width is taken on purpose when the property is set.

Proved from the code: nothing on the way out or in marks the shape for drawing. The visual is kept, and linking the brush again marks nothing. Not run.
No test covers it: `a_page_out_of_the_tree_comes_back_right` (`crates/uno-element/tests/display_scale.rs`) has only borders and compares only the layout.

**Fix:** Let the comparison see the width. `set_render` is the one place where all shapes come through:

```rust
pub(crate) struct ShapeData {
    pub(crate) self_weak: Weak<DependencyObject>,
    pub(crate) render: Option<ShapeRender>,
    /// The line width that was rounded for `render`; another display scale can change it alone.
    pub(crate) stroke: f32, // 0.0 in create_shape
}

pub(crate) fn set_render(shape: &DependencyObject, render: Option<ShapeRender>) {
    let stroke = actual_stroke_thickness(shape);
    let changed = shape
        .class_data_mut::<ShapeData, _>(|data| {
            let changed = data.render != render || data.stroke != stroke;
            data.render = render;
            data.stroke = stroke;
            changed
        })
        .unwrap_or(false);
```

Add a test with such a path that goes out at 1.0, comes back at 1.5, and has the same pixels as a fresh one.

### WR-02: The browser page watches the scale of before, so a later change can be missed

**File:** `apps/catalog/web/surface.js:114-132`
**Issue:** `requery` calls `watchDpr()` before it writes `s.dpr = dpr`. So the new media query asks for the old scale. It does not match when it is made,
and it gives a `change` event only when the scale goes back to that old value.

Failure: the page is idle. The scale goes from 1 to 2, and the page now watches `1dppx`. Then it goes from 2 to 1.5. The query did not match before and
does not match now, so there is no event. If the size of the page in CSS pixels stays the same, the `ResizeObserver` is silent too. The canvas keeps the
pixels of scale 2, and the app hears no change, until the next frame (lines 86-89 check the scale there), the next resize, or hide and show.

Older than this phase: the phase changed only the call of the resize in this function. It is listed because the change of the scale is a goal here.

Proved from the code: the order, and that the query for the old value gives no event. Suspected: how often it is seen. Zoom changes the CSS size, so
the observer hears it; a window that moves to another screen can keep its CSS size. No scenario changes the scale twice on a page that runs.

**Fix:** Ask for the scale of now. This is right on the early return too:

```js
dprQuery = matchMedia('(resolution: ' + (window.devicePixelRatio || 1) + 'dppx)');
```

### WR-03: A browser start that works after one that failed stays invisible

**File:** `apps/catalog/web/index.html:95-104`, `tools/wasm/scenarios/pump.mjs:365-380`
**Issue:** `showFailure` writes the message with `region.textContent` into `#uno-host`. That removes all children of this element: the canvas, the WebGL
canvas and the hidden text field. Since this phase `start` can be called again after a failure, and `uno_start` can then work. The host runs, but it
draws into canvases that are no longer on the page, and "The app could not start." stays on the screen.

Failure: a page calls `unoHost.teardown()` and later `unoHost.start()`, while the scale is above 8 (for example a zoom of 500 % on a screen with 200 %).
The first size is 1024 x 720, so the width is over the limit of 8192 pixels and `BrowserHost::new` refuses it. The user zooms out, the page calls
`start()` again, the answer is 0, and nothing can be seen. Only a reload helps.

This is rare. The catalog page itself never calls `teardown`; a page that embeds the app does. When the very first start fails, no later one can work
(`MODE` is empty), so the message is right there.

Proved from the code, with the limit above as one way to fail. The test `unitStartAgain` runs exactly this path, fail and then start, and passes with the
defect: its page gives the same object for every id, and it does not look at the message or the canvas after the good start.

**Fix:** Give the message an element of its own, and take it away when a start works:

```html
<p id="uno-failure" role="alert" hidden>The app could not start.</p>
```

```js
showFailure: function (failed) {
  document.getElementById('uno-failure').hidden = !failed;
  document.getElementById('uno-host').hidden = failed;
},
```

Call it with `true` in the two places of today and with `false` in `hasHost` before it returns `true`: the outermost `start` asks there first, so the
element has its size again when `surface.js` measures it. Let the test look at both after the good start, with one object for each id.

## Info

### IN-01: Empty frames that the app asks for itself do not count as faults in a row

**File:** `crates/uno-element/src/host_driver.rs:329-335`, `crates/uno-host-win32/src/host.rs:650-665`
**Issue:** An app asks for a frame through the host service in each frame callback and gives no picture. The run is not `continuous` and a picture was
shown before. `Empty` looks only at `frame_status`, which does not know this request, and sets the count to 0. The owed frame then makes `empty_frame`
call `Later`, which makes it 1. So the count goes 0, 1, 0, 1. The pause stays at 16 ms and does not double, and a run with `max_frames` never ends with
the error after 20 empty frames. The README promises the doubled pause for "a frame was asked for in that same callback". The loop is not busy, but it
goes on for good.

Proved from the code. The tests of the 20 frames use only `continuous` runs.
**Fix:** `begin_frame` clears `owed`, so an owed frame here was asked for during this one. Count it in the driver; `empty_frame` needs no change:

```rust
if self.shown.get() && !self.owed.get() && !frame_status(&self.root, self.time(now_ns)).again {
```

### IN-02: Without the pointer hook, the display information is the one of the system

**File:** `crates/uno-host-win32/src/host.rs:474-480`, `crates/uno-host-win32/src/host_services.rs:403-410`
**Issue:** `set_host_window` is called only when `wndproc_hook::install` worked. If it fails, the host prints a line and goes on. Then
`DisplayInformation` without a window answers with the DPI of the system, and not with the one of the screen where the window is.

Proved from the code. Suspected: that the hook can fail at all on a window that was just made.
**Fix:** Call `host_services::set_host_window(hwnd as usize as u64)` before the `match`, and leave the `Ok` arm empty.

### IN-03: The C interface still lets a timer of an input handler count from the last pump

**File:** `crates/uno-capi/src/host_contract.rs:743-769`
**Issue:** `HostDriver::input` moves the clock of the queue on before the handlers run, because the last pump can be long ago. `uno_window_input` does
not. After ten idle minutes, a click handler starts a timer of five seconds. It counts from the last pump, so it is due at the next `uno_pump`, at once.

Proved from the code. It is older than this phase, the file was not changed, and the plans do not name it.
**Fix:** Write it down beside D-10 for the C# milestone. The repair is `queue.advance(event.timestamp_ns)` before `window_input`. It needs one more
rule first: the contract says only "Host timestamp in nanoseconds", and it must be the same clock as `now_ns` of `uno_pump`, because the queue never
goes back.

---

_Reviewed: 2027-01-01T15:43:04Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

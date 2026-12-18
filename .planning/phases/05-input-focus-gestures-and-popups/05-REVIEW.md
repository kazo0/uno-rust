---
phase: 05-input-focus-gestures-and-popups
reviewed: 2026-12-18T12:00:00Z
depth: standard
files_reviewed: 127
files_reviewed_list:
  - apps/hello/src/main.rs
  - apps/hello/src/scene.rs
  - crates/uno-capi/src/exports.rs
  - crates/uno-capi/src/handles.rs
  - crates/uno-capi/src/host_contract.rs
  - crates/uno-capi/src/lib.rs
  - crates/uno-capi/tests/host_contract.rs
  - crates/uno-capi/tests/host_contract_preinit.rs
  - crates/uno-dispatch/src/dispatcher_queue.rs
  - crates/uno-dispatch/src/dispatcher_timer.rs
  - crates/uno-element/src/access_key_manager.rs
  - crates/uno-element/src/access_keys/access_key.rs
  - crates/uno-element/src/access_keys/input_interceptor.rs
  - crates/uno-element/src/access_keys/mod.rs
  - crates/uno-element/src/access_keys/mode_container.rs
  - crates/uno-element/src/access_keys/owner.rs
  - crates/uno-element/src/access_keys/parser.rs
  - crates/uno-element/src/access_keys/scope.rs
  - crates/uno-element/src/access_keys/scope_builder.rs
  - crates/uno-element/src/access_keys/scope_tree.rs
  - crates/uno-element/src/access_keys/tree_analyzer.rs
  - crates/uno-element/src/activation.rs
  - crates/uno-element/src/border.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/content_control.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/flyout.rs
  - crates/uno-element/src/flyout_base.rs
  - crates/uno-element/src/flyout_base_placement.rs
  - crates/uno-element/src/flyout_presenter.rs
  - crates/uno-element/src/flyout_show_options.rs
  - crates/uno-element/src/focus_events.rs
  - crates/uno-element/src/focus_manager.rs
  - crates/uno-element/src/focus_properties.rs
  - crates/uno-element/src/focus_rect.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/gesture_events.rs
  - crates/uno-element/src/gesture_input.rs
  - crates/uno-element/src/hit_test.rs
  - crates/uno-element/src/image.rs
  - crates/uno-element/src/input_cursor.rs
  - crates/uno-element/src/input_manager.rs
  - crates/uno-element/src/key_state.rs
  - crates/uno-element/src/key_tip_automatic_placement_algorithm.rs
  - crates/uno-element/src/key_tip_manager.rs
  - crates/uno-element/src/keyboard.rs
  - crates/uno-element/src/keyboard_accelerator.rs
  - crates/uno-element/src/keyboard_accelerator_utility.rs
  - crates/uno-element/src/layout_manager.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/menu_flyout.rs
  - crates/uno-element/src/panel.rs
  - crates/uno-element/src/pointer.rs
  - crates/uno-element/src/pointer_capture.rs
  - crates/uno-element/src/pointer_input.rs
  - crates/uno-element/src/popup.rs
  - crates/uno-element/src/popup_root.rs
  - crates/uno-element/src/sample_edit.rs
  - crates/uno-element/src/shapes/shape.rs
  - crates/uno-element/src/text_block.rs
  - crates/uno-element/src/text_input.rs
  - crates/uno-element/src/tool_tip.rs
  - crates/uno-element/src/tool_tip_service.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/visual_tree_helper.rs
  - crates/uno-element/src/xaml_root.rs
  - crates/uno-element/src/xy_focus/algorithm_helper.rs
  - crates/uno-element/src/xy_focus/algorithms.rs
  - crates/uno-element/src/xy_focus/bubbling.rs
  - crates/uno-element/src/xy_focus/mod.rs
  - crates/uno-element/src/xy_focus/proximity_strategy.rs
  - crates/uno-element/src/xy_focus/tree_walker.rs
  - crates/uno-element/tests/access_keys.rs
  - crates/uno-element/tests/flyout.rs
  - crates/uno-element/tests/focus.rs
  - crates/uno-element/tests/focus_tab.rs
  - crates/uno-element/tests/focus_visuals.rs
  - crates/uno-element/tests/focus_xy.rs
  - crates/uno-element/tests/gestures.rs
  - crates/uno-element/tests/hit_test.rs
  - crates/uno-element/tests/input_rows.rs
  - crates/uno-element/tests/key_tips.rs
  - crates/uno-element/tests/keyboard.rs
  - crates/uno-element/tests/keyboard_accelerators.rs
  - crates/uno-element/tests/manipulations.rs
  - crates/uno-element/tests/pointer.rs
  - crates/uno-element/tests/pointer_capture.rs
  - crates/uno-element/tests/popup.rs
  - crates/uno-element/tests/support/mod.rs
  - crates/uno-element/tests/text_input.rs
  - crates/uno-element/tests/tool_tip.rs
  - crates/uno-gfx/src/path_data.rs
  - crates/uno-host-headless/src/headless_host.rs
  - crates/uno-host-headless/src/input.rs
  - crates/uno-host-headless/src/lib.rs
  - crates/uno-host-headless/tests/input_pointer.rs
  - crates/uno-host-headless/tests/text_input.rs
  - crates/uno-host-win32/src/element_host.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/host_services.rs
  - crates/uno-host-win32/src/ime.rs
  - crates/uno-host-win32/src/key_map.rs
  - crates/uno-host-win32/src/lib.rs
  - crates/uno-host-win32/src/pointer_map.rs
  - crates/uno-host-win32/src/wndproc_hook.rs
  - crates/uno-host-win32/tests/element_host.rs
  - crates/uno-host-win32/tests/pointer_injection.rs
  - crates/uno-host/src/input_event.rs
  - crates/uno-host/src/lib.rs
  - crates/uno-host/src/services.rs
  - crates/uno-input/src/gesture.rs
  - crates/uno-input/src/gesture_recognizer.rs
  - crates/uno-input/src/gesture_settings.rs
  - crates/uno-input/src/inertia_processor.rs
  - crates/uno-input/src/lib.rs
  - crates/uno-input/src/manipulation.rs
  - crates/uno-input/src/manipulation_types.rs
  - crates/uno-input/src/pointer_sample.rs
  - crates/uno-input/tests/gesture_oracle.rs
  - crates/uno-input/tests/gesture_recognizer.rs
  - crates/uno-input/tests/manipulation.rs
  - crates/uno-meta/src/generated.rs
  - crates/uno-props/src/class_vtable.rs
  - crates/uno-props/src/events.rs
  - tools/xtask/src/port_status.rs
findings:
  critical: 0
  warning: 5
  info: 6
  total: 11
  necessity: 0
status: issues_found
---

# Phase 5: Code Review Report

**Reviewed:** 2026-12-18T12:00:00Z
**Depth:** standard
**Files Reviewed:** 127 (all changed Rust source files in the phase evaluation scope; 213 scoped paths minus `.planning/`, lockfiles, JSON/C/header artifacts)
**Status:** issues_found

## Structural Findings (fallow)

No structural pre-pass was provided with this review request.

## Narrative Findings (AI reviewer)

### Scope and coverage

The 213-path evaluation scope was filtered to the 127 existing `.rs` files (102k lines, of
which `uno-meta/src/generated.rs` is 30k generated and the test files ~16k). Review was
prioritised as the phase brief directs: full reads of the highest-risk paths — the whole
`uno-input` engine (gesture recogniser, per-pointer gesture state machine, manipulation state
machine, inertia processor), pointer/gesture routing and capture (`pointer_input.rs`,
`gesture_input.rs`, `pointer_capture.rs`), hit testing, the focus manager (per-root focus,
focus lock, tab navigation, XY focus, activation), keyboard routing and accelerators, the
access-key engine (`access_keys/*`), popups and the popup root, `FlyoutBase` and its placement
math, `ToolTip`/`ToolTipService`, the KeyTip manager, the text-input/IME seam, the Win32 host
(`host.rs`, `wndproc_hook.rs`, `ime.rs`, `pointer_map.rs`, `key_map.rs`, `host_services.rs`),
the host services table, `uno-host/src/input_event.rs`, the C ABI (`exports.rs`,
`host_contract.rs`, `handles.rs`), and the dispatcher queue/timer. The remaining source files
(`ui_element.rs`, `border.rs`, `image.rs`, `text_block.rs`, `shapes/shape.rs`,
`content_control.rs`, `panel.rs`, `layout_manager.rs`, `composition_target.rs`, `activation.rs`,
`apps/hello`, `uno-gfx/path_data.rs`, the small `uno-input` types) were reviewed at scan depth
(panic/`unwrap`/`expect`/borrow-pattern scan plus targeted reads of the new hooks). All 16
test files were scanned for `#[ignore]`/`todo!`/trivial assertions (none found; 597 `#[test]`
functions in scope). No `unsafe` outside the allowed crates (`uno-capi`, `uno-host-win32`,
`uno-base/refcount`, `uno-skia-sys`/`uno-gfx-skia`); every `unsafe` block in the scoped Win32
and C-ABI files carries a SAFETY comment and the hook bodies are wrapped in `catch_unwind`.

The overall quality is high and the borrow discipline is consistently applied (snapshot-then-
raise everywhere: `raise_static_handlers`, `raise_pending`, `raise_events`, `raise_size_changed_events`,
`drain_pending_for_root`, `with_recognizer`, `to_close` lists). The gesture recogniser, the
inertia processor and the access-key scope tree are careful ports with sound termination bounds
and re-entrancy guards. The findings below are the defects that survived tracing; none is
critical, but two cross-window/multi-root state defects (WR-04, WR-05) and the C-ABI boundary
gaps (WR-01..WR-03) are real.

## Critical Issues

None found.

## Warnings

### WR-01: `uno_host_services_install` reads the whole table before checking its `size`

**File:** `crates/uno-capi/src/host_contract.rs:413-438`
**Issue:** `parse_event` follows the append-only wire protocol correctly: it reads the leading
`size` first, rejects a struct smaller than the core's before reading the rest, and only then
reads the full struct. `uno_host_services_install` does not: it calls
`std::ptr::read_unaligned(services)` into `UnoHostServices` (line 423) and only afterwards
hands `raw.size` to `uno_host::services::install`, which rejects a table smaller than
`HOST_SERVICES_V1_SIZE`. A host built against an older/smaller `UnoHostServices` that passes
its own `size` therefore causes Rust to read past the end of the caller's struct (UB at an FFI
boundary) before the rejection can happen. The `# Safety` doc requires the caller to pass at
least `sizeof(UnoHostServices)`, so a conforming caller is fine, but the check the code
advertises ("A table smaller than the core's ... is rejected") cannot actually protect the read.
**Fix:** Mirror `parse_event`: read `size` at offset 0 with `read_unaligned::<u32>()`, reject
`(size as usize) < std::mem::size_of::<UnoHostServices>()` with `UNO_ERR_INVALID_ARGUMENT`,
and only then read the full struct.

### WR-02: `uno_window_destroy` never leaves the window's live tree

**File:** `crates/uno-capi/src/host_contract.rs:549-561`
**Issue:** `uno_window_destroy` removes the handle and drops the `Rc<ContentRoot>`. Dropping
`ContentRootState` only closes open popups (`content_root.rs:66-74`); it does not call
`set_root_visual(None)`. Every element of the destroyed window's tree therefore keeps
`ObjFlags::IN_LIVE_TREE` set, keeps its pending Loaded/Unloaded/access-key/theme-root state,
and stays "live" according to `is_live_object`/`is_live`. If the host keeps an element handle
from that window and inserts it into a new window's tree (`uno_window_set_content` on a new
window, or appending it as a child), `live_tree::enter` sees `is_live` already true and skips
the element and its subtree (`live_tree.rs:117-119`): Loaded is never re-raised, children are
not re-walked, theme/expression enter hooks and access-key scope registration do not run, and
`add_requests_in_order` is skipped for the whole subtree. The Win32 host has the same gap at
shutdown (`host.rs:804-806` takes `Core` without leaving the root), though that is less
observable.
**Fix:** In `uno_window_destroy` (and before the host tears down `CORE`), call
`let _ = root.set_root_visual(None);` before `release_entry(entry)` so the tree leaves
normally (Unloaded queued, captures/focus released, flags cleared).

### WR-03: Negative `Resize` dimensions are accepted, then panic `f32::clamp` in `ShowAt`

**File:** `crates/uno-host/src/input_event.rs:453-509`, `crates/uno-element/src/content_root.rs:282-293`, `crates/uno-element/src/flyout_base.rs:724-731`
**Issue:** `InputEvent::validate` rejects non-finite numeric fields and a non-positive
`ScaleChanged` scale, but for `Resize` it only checks that `width`/`height` are finite. A
negative `width` or `height` (accepted by `uno_window_input` and `window_input`) is stored by
`ContentRoot::set_size` verbatim. `flyout_base::show_at_impl` then computes
`transformed.x.clamp(0.0, root_size.width)`: `f32::clamp` panics when `min > max`, so a
`FlyoutBase.ShowAt(target, options)` with `Position` on a window whose size was set to a
negative width panics inside a `Result`-returning library function (it is caught only by the
`uno-capi` `guard`, not by the Win32 host or a Rust caller). `uno_window_create` already
rejects negative sizes, so the two entry points disagree.
**Fix:** Reject negative `width`/`height` for `Resize` in `InputEvent::validate` (add an
`InvalidSize`/reuse `NonFinite`-style error), and make `ContentRoot::set_size` ignore
non-finite or negative sizes defensively; additionally avoid `clamp` in `show_at_impl`
(`transformed.x.max(0.0).min(root_size.width.max(0.0))`).

### WR-04: ToolTipService wipes every root's registrations when a second content root registers

**File:** `crates/uno-element/src/tool_tip_service.rs:701-731` (called from `register_tool_tip`, :764-767; root-level notifications :1015-1028)
**Issue:** `reset_if_new_root` exists so tests that reuse a thread-local service get a clean
state, but it runs in production on any second `ContentRoot` on the same thread (the C ABI
supports multiple windows per UI thread). When a tooltip is set on an element of window B,
`reset_if_new_root` detects `SERVICE.root != B`, clears `open_tooltips`, `current_tooltip`,
timers and — critically — `REGISTRATIONS.clear()`. Every registration belonging to window A is
dropped: the `Strong` reference to its implicit wrapper is released, its property-changed
callbacks (`ctx` = registration id) and event handlers stay attached to A's owners but
`actual_tool_tip`/`registration_by_id` can no longer find them, so tooltips on window A stop
showing and `SetToolTip`/clear on those owners never unregisters cleanly. The root-level hooks
`on_root_pointer_pressed`/`on_root_key_down`/`on_root_deactivated` also ignore their `_state`
parameter and close tooltips on every root, so input in one window dismisses a tooltip in
another. (WinUI's ToolTipService metadata is process-global too, so a single "current owner"
is faithful; discarding *registrations* for other roots is not.)
**Fix:** Remove the `REGISTRATIONS.clear()` from `reset_if_new_root` (or make registrations and
the open/owner state per-root, keyed by `Rc<ContentRootState>`/host window) and have the
root-level close hooks check `state.host_window()` against the tooltip's root before closing.

### WR-05: `FlyoutBase::on_pointer_moved` dismisses flyouts in other windows

**File:** `crates/uno-element/src/flyout_base.rs:974-1011` (call site `crates/uno-element/src/pointer_input.rs:568-577`)
**Issue:** `OPEN_FLYOUTS` is a thread-local list of every open flyout on the thread, and
`on_pointer_moved(_state, point)` ignores the content root it is given. In a multi-window host
(C ABI, several `ContentRoot`s on one UI thread) a pointer move in window A evaluates the 80px
`TransientWithDismissOnPointerMoveAway` distance against flyouts open in window B using A's
pointer coordinates, and hides B's flyout. `on_element_leaving` is safe because it checks the
ancestor relation against the flyout's target; this path has no root check.
**Fix:** Filter the snapshot to flyouts whose popup's `popup::registered_root_state` (or target's
`root_state_for_element`) is pointer-equal to `state`, and use the `state` parameter instead of
`_state`.

## Info

### IN-01: Access-key input truncates the host key code to `u16`

**File:** `crates/uno-element/src/access_keys/input_interceptor.rs:88`
**Issue:** `scope_tree::process_character(root_state, message.key_code as u16)` truncates the
`u32` virtual key / character code. `InputEvent::validate` does not bound `key` (or
`modifiers`), so a malformed host event with e.g. `key = 0x10012` reaches the access-key layer
as `0x12` (`VK_MENU`/`ALT`) and `0x1001B` as `ESC`. Only a buggy or hostile host can produce
this, but the boundary validation elsewhere is strict about numeric fields.
**Fix:** Reject `key > 0xFFFF` (or outside the known `VirtualKey` range) in
`InputEvent::validate`, or use `u16::try_from(message.key_code)` and treat overflow as
"not an access-key message".

### IN-02: Surrogate pair straddling the 6-unit access-key limit becomes U+FFFD

**File:** `crates/uno-element/src/access_keys/access_key.rs:34-45`
**Issue:** `AccessKey::from_units` slices to `MAX_ACCESS_KEY_LENGTH` (6) UTF-16 units *before*
decoding, then runs `String::from_utf16_lossy`. A key whose 6th unit is a high surrogate and
7th a low surrogate (e.g. `"abcde😀"`, which the parser rejects because it is 7 units, but
also an input accumulator built one code unit at a time) is decoded with a lone surrogate and
replaced by `U+FFFD`, whereas upstream copies the raw `wchar_t` buffer and uppercases unit by
unit. Only reachable through `Scope::invoke`'s accumulator on malformed input; valid keys
(max 6 units, complete pairs) are unaffected.
**Fix:** Uppercase per code point only after pairing, or preserve the raw `[u16; 6]` and map
only the `char`s that fit (skipping a split pair instead of replacing it).

### IN-03: `ime::apply_state` can overflow `i32` on extreme (finite) scales

**File:** `crates/uno-host-win32/src/ime.rs:538-552, 613-644`
**Issue:** `candidate_position` saturates `(dip * scale).round() as i32` at `i32::MAX` for a
huge but finite `scale`, and `apply_state` then computes `x + width_px` and `y + exclusion_height`
with plain `i32` addition for the candidate `RECT`, which overflows (debug panic, wrapping in
release). The Win32 host derives `scale` from `GetDpiForWindow` so it is bounded today, but
`apply_state`/`candidate_position` are `pub` and a custom host passing a large scale through
`set_ime_state` can hit it.
**Fix:** Use `saturating_add` for the `RECT` edges (or clamp `scale` to a sane range).

### IN-04: ToolTipService ignores `DispatcherTimer` start/interval errors

**File:** `crates/uno-element/src/tool_tip_service.rs:163-179`
**Issue:** `start_timer` discards the `Result` of `set_interval` and `start`, then stores the
timer in `SERVICE` regardless. If the thread has no `DispatcherQueue` (e.g. `SetToolTip` on an
element before `uno_init`, or in a thread that never created a queue), the timer is stored but
never runs: the pending show is silently lost and `open_timer` stays occupied until replaced.
**Fix:** Return the `Result` from `start_timer` (or only store the timer when `start()` is
`Ok`), and let the caller treat a failed start as "no automatic tooltip".

### IN-05: `with_recognizer` loses the recognizer if the closure unwinds

**File:** `crates/uno-element/src/gesture_input.rs:267-285`
**Issue:** `with_recognizer` takes the `GestureRecognizer` out of the registry entry and puts it
back only after `f` returns. If `f` panics, the recognizer is dropped (timers stop, registry
entry keeps `recognizer: None` forever) and the element silently stops recognizing gestures.
Nothing in the closure calls out to app code today, so this is latent, but the pattern is
fragile for future recogniser code.
**Fix:** Restore the recognizer in a small drop guard, or keep the recognizer in the entry and
use `RefCell`/`try_borrow` only around the non-reentrant sections.

### IN-06: `element_root_bounds` duplicated in four element modules

**File:** `crates/uno-element/src/popup.rs:927-964`, `crates/uno-element/src/popup_root.rs:350-387`, `crates/uno-element/src/flyout_base.rs:325-362`, `crates/uno-element/src/tool_tip.rs:356-393`
**Issue:** The same `GetGlobalBoundsLogical(ignoreClipping = TRUE)` transform-to-root helper is
copied four times (plus `focus_rect::global_bounds` for the zero-origin variant), and
`popup.rs` also defines `placement_target` twice (free function :910 and `Popup::placement_target`
:811). Harmless at runtime, but any future fix to the bounds logic has to land in five places.
**Fix:** Export one `pub(crate) fn element_root_bounds(&Strong<DependencyObject>) -> RectF`
(and one `placement_target`) from a shared module (e.g. `ui_element.rs` or `hit_test.rs`) and
call it from all sites.

## Summary

Deep-read coverage: the full input pipeline (`uno-input`, `pointer_input`, `gesture_input`,
`pointer_capture`, `hit_test`), focus (`focus_manager`, `focus_properties`, `focus_events`,
`focus_rect`, `xy_focus/*`), keyboard (`keyboard`, `key_state`, `keyboard_accelerator*`),
access keys and KeyTips, popups (`popup`, `popup_root`), flyouts (`flyout_base`,
`flyout_base_placement`, `flyout*`, `menu_flyout`), tooltips, text input/IME, the Win32 host
and hook, the host services table, the C ABI and the dispatcher. Everything else in scope was
pattern-scanned (panics, `unwrap/expect`, `unsafe`, borrow-across-callback); no secrets, no
stubs, no ignored tests, and the `unsafe` surface is confined to the allowed crates with
documented SAFETY invariants and `catch_unwind` around the window-procedure bodies.

No critical defect was found. The two warnings that matter most are multi-root state defects
that only appear with more than one `ContentRoot`/window on a thread (WR-04 tooltip
registrations wiped, WR-05 cross-window flyout dismissal); both are cheap to fix. WR-01..WR-03
are C-ABI boundary robustness gaps (an over-read before size validation, a window destroy that
leaves the element tree flagged live, and a missing negative-size check that leads to a
`clamp` panic).

Necessity (#4100): no necessity findings — the few deliberate simplifications (`ponytail:`
comments in `handles.rs`, `event_manager.rs`, `sample_edit.rs`, `focus_rect.rs`) carry named
ceilings and upgrade paths, and the phase's recorded deviations cover the rest.

---

_Reviewed: 2026-12-18T12:00:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

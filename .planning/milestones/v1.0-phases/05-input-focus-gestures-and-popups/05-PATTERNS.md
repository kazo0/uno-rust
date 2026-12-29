# Phase 5: Input, Focus, Gestures and Popups - Pattern Map

**Mapped:** 2026-12-17
**Files analyzed:** 26 plans, grouped by module above (plus generated outputs and tracker edits)
**Analogs found:** 12 / 12 module groups

## File Classification

Refreshed from the 26 phase plans (05-01 .. 05-26): every row below corresponds to files the plans actually create or modify.

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/uno-input/Cargo.toml` | config | n/a | `crates/uno-gfx/Cargo.toml` | exact |
| `crates/uno-input/src/{lib,gesture,gesture_recognizer,gesture_settings,pointer_sample,manipulation,manipulation_types,inertia_processor}.rs` | service (pure engine) | event-driven | `crates/uno-dispatch/src/dispatcher_timer.rs` | role-match |
| `crates/uno-element/src/hit_test.rs` | service | request-response | `crates/uno-element/src/layout_manager.rs` (tree walk) + `geometry.rs` | role-match |
| `crates/uno-element/src/visual_tree_helper.rs` | service (tree query) | request-response | `crates/uno-element/src/layout_manager.rs` | role-match |
| `crates/uno-element/src/pointer.rs`, `gesture_events.rs` | model (event args) | event-driven | `crates/uno-props/src/events.rs` (`RoutedEventArgs`, `SizeChangedEventArgs`) | role-match |
| `crates/uno-element/src/{input_manager,pointer_input,gesture_input,pointer_capture,input_cursor}.rs` | service (InputManager) | event-driven | `crates/uno-element/src/event_manager.rs` | exact |
| `crates/uno-element/src/{keyboard,key_state,event_manager,keyboard_accelerator,keyboard_accelerator_utility,activation}.rs` | service | event-driven | `crates/uno-element/src/event_manager.rs` | role-match |
| `crates/uno-element/src/{focus_manager,focus_properties,focus_events,focus_rect}.rs`, `xy_focus/` | service | event-driven | `crates/uno-element/src/event_manager.rs` | role-match |
| `crates/uno-element/src/{popup,popup_root}.rs` | model + service | event-driven | `crates/uno-element/src/content_control.rs` | partial |
| `crates/uno-element/src/{flyout_base,flyout_base_placement,flyout_show_options,flyout,flyout_presenter,menu_flyout}.rs` | model + service | event-driven | `crates/uno-element/src/content_control.rs` | partial |
| `crates/uno-element/src/{tool_tip,tool_tip_service}.rs` | model + service | event-driven, timer | `crates/uno-element/src/event_manager.rs` + `dispatcher_timer.rs` | partial |
| `crates/uno-element/src/{access_keys/,access_key_manager,key_tip_manager,key_tip_automatic_placement_algorithm}.rs` | service | event-driven | `crates/uno-element/src/event_manager.rs` | role-match |
| `crates/uno-element/src/{text_input,sample_edit}.rs` | service (internal seam) | event-driven | `crates/uno-element/src/event_manager.rs` | role-match |
| `crates/uno-element/src/{ui_element,lib,content_root,composition_target,border,panel,text_block,image,shapes/shape}.rs` (mod) | model | — | itself | exact |
| `crates/uno-props/src/{class_vtable,events}.rs` (mod) | config / model | — | itself | exact |
| `crates/uno-gfx/src/path_data.rs` (mod) | model (geometry) | transform | itself | exact |
| `crates/uno-host/src/{services,input_event}.rs`, `lib.rs` (mod) | config (FFI vtable) + model (wire type) | request-response / event-driven | `crates/uno-host/src/lib.rs` (`HostCallbacks`) | exact |
| `crates/uno-capi/src/{host_contract,exports,handles,status}.rs`, `lib.rs`, `cbindgen.toml` (mod) | controller (C ABI) | request-response | `crates/uno-capi/src/exports.rs` | exact |
| `crates/uno-host-win32/src/{wndproc_hook,pointer_map,host_services,ime,key_map,element_host,host}.rs` | middleware (Win32 hook) + utility | event-driven / transform | `crates/uno-host-win32/src/host.rs` | role-match |
| `crates/uno-host-headless/src/{input,headless_host}.rs` | test support + controller | request-response | `crates/uno-element/tests/support/mod.rs` (`TestRoot`) | role-match |
| `crates/uno-element/tests/{hit_test,pointer,pointer_capture,input_rows,gestures,manipulations,focus,keyboard,text_input,focus_tab,focus_visuals,focus_xy,keyboard_accelerators,popup,flyout,tool_tip,access_keys,key_tips}.rs` + `support/mod.rs` | test | integration | `crates/uno-element/tests/routed.rs` + `tests/support/mod.rs` | exact |
| `crates/uno-input/tests/{gesture_recognizer,manipulation,gesture_oracle}.rs` | test | integration | `crates/uno-element/tests/routed.rs` | role-match |
| `crates/uno-host-headless/tests/{input_pointer,text_input}.rs` | test | integration | `crates/uno-host-headless/tests/` existing suites | role-match |
| `crates/uno-capi/tests/host_contract.rs`, `tests/c/{header_smoke,capi_harness}.c` | test | integration / C harness | `crates/uno-capi/tests/capi.rs` | exact |
| `crates/uno-host-win32/tests/pointer_injection.rs` | test | integration | `crates/uno-host-win32/tests/element_host.rs` | role-match |
| `tools/oracles/gesture-oracle/` (`GestureOracle.csproj`, `Program.cs`, `run.ps1`) | tool | batch | `tools/oracles/layout-oracle/` | exact |
| `tests/oracle/gesture/*.json` + README, `tests/golden/` | data | — | `tests/oracle/layout/*.json` + `tests/support/mod.rs` (`OracleScene`) | exact |
| `api/sources/overrides.json`, `api/model/*`, `crates/uno-meta/src/generated.rs`, `bindings/c/*` (mod) | config / generated | — | itself (`add_type` patches) | exact |
| `tracking/deviations/05-*.md` and `tracking/upstream-tests/**` (mod) | doc / config | — | `tracking/deviations/03-04-layout-rounding.md` | exact |

## Pattern Assignments

### `crates/uno-input/src/gesture.rs`, `manipulation.rs` (pure engine, event-driven)

**Analog:** `crates/uno-dispatch/src/dispatcher_timer.rs` (pure state machine with `extern "C"` fn-pointer callbacks, thread-local registry, borrows dropped before calling out)

**Module header pattern** (`crates/uno-element/src/event_manager.rs:1-11`):
```rust
//! The event manager: routed-event raising (TREE-03), ...
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/eventmgr.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.RoutedEvents.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/.../Given_TappedRoutedEvent.cs
```
Every ported file starts with this `Port of:` / `Implements:` / `Tests:` header citing upstream SHA (CI port-tracker gate).

**Callback + state pattern** (`crates/uno-dispatch/src/dispatcher_timer.rs:57-80`):
```rust
struct Handler {
    token: EventToken,
    f: TickFn,
    ctx: usize, // *mut c_void as usize; never dereferenced by the engine
}
// ...
let handlers: Vec<(TickFn, usize)> = {
    let s = state.borrow();
    s.handlers.iter().map(|h| (h.f, h.ctx)).collect()
};
// Borrow released before calling out: a handler may stop/start the timer.
for (f, ctx) in handlers { f(ctx as *mut c_void); }
```
Same rule for the gesture recogniser: copy the callback list out, drop the `RefCell` borrow, then call (ADR 0003). No closures stored; `extern "C"` fn pointer + ctx.

**Constants** (carry over exactly, D-12 — verified values in 05-RESEARCH.md "Gesture constants to carry over"). Use plain `const` items at module top; `InertiaProcessor`'s `DefaultFramePerSeconds = 30` schedules through `uno-dispatch` `DispatcherTimer` (`crates/uno-dispatch/src/dispatcher_timer.rs:147`, `add_tick(f, ctx)`).

**Manifest** (`crates/uno-gfx/Cargo.toml`):
```toml
[package]
name = "uno-gfx"
version = "0.0.0"
edition.workspace = true
publish = false

[lints]
workspace = true

[dependencies]
uno-types.workspace = true
```
`uno-input` mirrors this with deps `uno-types`, `uno-gfx`, `uno-dispatch` only (no `uno-element`); add `uno-input = { path = "crates/uno-input" }` to `[workspace.dependencies]` in root `Cargo.toml` (line ~42, after `uno-binding`) and to `uno-element`'s `[dependencies]`. Workspace `members = ["crates/*"]` globs the new crate — no member edit.

**Lib skeleton** (`crates/uno-gfx/src/lib.rs` / `crates/uno-element/src/lib.rs:15`): `#![forbid(unsafe_code)]` at crate root, `pub mod gesture;` etc. `core-purity` gate rejects `thread::*`, `Instant::now`, `SystemTime` in this crate — time arrives as a parameter or via `uno-dispatch` timers.

---

### `crates/uno-element/src/pointer_input.rs` (InputManager, event-driven)

**Analog:** `crates/uno-element/src/event_manager.rs` (thread-local state, dispatcher-scheduled work, borrow dropped before callbacks)

**Routed raise** (`crates/uno-element/src/event_manager.rs:258-272`):
```rust
pub fn raise_routed_event(
    source: &Strong<DependencyObject>,
    event: EventIndex,
    args: &mut RoutedEventArgs,
) -> bool {
    if args.original_source().is_none() {
        args.set_original_source(Some(source.clone()));
    }
    let mut current = Some(source.clone());
    while let Some(element) = current {
        invoke_handlers(&element, event, args);
        current = element.parent();
    }
    args.handled()
}
```
Call this with `EventIndex(EVENT_UIELEMENT_POINTERPRESSED)` etc. from `uno_meta::tables` — no new event IDs (verified: 176/177/179/173/4317/4324 exist). `Handled` and `handled_events_too` are already handled by `invoke_handlers`.

**Dispatcher work pattern** (`crates/uno-element/src/event_manager.rs:196-214`):
```rust
fn schedule() -> Result<(), LiveTreeError> {
    if PENDING.with(|p| p.borrow().work_queued) { return Ok(()); }
    let queue = DispatcherQueue::get_for_current_thread().ok_or(LiveTreeError::NoDispatcherQueue)?;
    if !queue.try_enqueue(DispatcherQueuePriority::Normal, raise_pending_events, std::ptr::null_mut()) {
        return Err(LiveTreeError::NoDispatcherQueue);
    }
    PENDING.with(|p| p.borrow_mut().work_queued = true);
    Ok(())
}
```
`thread_local! { static PENDING: RefCell<...> }` is the pattern for per-thread manager state; snapshot state out of the borrow before invoking handlers (the `take()` + `drop(cleared)` idiom at :245-250).

**Per-element event args:** add a `pointer` payload slot to `RoutedEventArgs` in `crates/uno-props/src/events.rs:73-118` the same way `size_changed: Option<SizeChangedEventArgs>` is done there (`size_changed()` getter, `set_size_changed` setter) — or a `PointerRoutedEventArgs` type in `pointer.rs` that carries the shared `RoutedEventArgs` plus point/device fields, mirroring `SizeChangedEventArgs`.

---

### `crates/uno-element/src/hit_test.rs` + `uno-props/src/class_vtable.rs` (TREE-07)

**Analog:** `crates/uno-element/src/layout_manager.rs` (tree walk) + `crates/uno-element/src/geometry.rs`

**Class vtable slot** (`crates/uno-props/src/class_vtable.rs:57-135`): add one function-pointer type and slot to `ClassVTable`, then add it to `ClassVTable::EMPTY`:
```rust
/// Class override for local hit testing (WinUI `HitTestLocalInternal`).
pub type HitTestLocalFn = fn(&DependencyObject, PointF) -> bool;
// in struct ClassVTable:
pub hit_test_local: Option<HitTestLocalFn>,
// in ClassVTable::EMPTY:
hit_test_local: None,
```
Every static literal ends with `..ClassVTable::EMPTY` (see `crates/uno-element/src/shapes/shape.rs:55-62`), so adding the slot is a one-file change. Add `find_hit_test_local()` following `find_measure_override` (`class_vtable.rs:145-155`).

**Transform to window space** (`crates/uno-element/src/ui_element.rs:649`):
```rust
pub fn transform_to_visual(
    element: &Strong<DependencyObject>,
    other: Option<&Strong<DependencyObject>>,
) -> Matrix;
```
Use its inverse to map a window point into element-local space; `layout_offset` (:559), `render_size` (:552), `layout_slot` (:567), `needs_clip` (:575) are the local bounds inputs. Root scale via `UIElement::xaml_root(element)` (:590) → `XamlRoot::rasterization_scale()` (`xaml_root.rs:96`).

**Shape override:** `SHAPE_VTABLE` (`shapes/shape.rs:55-62`) gains `hit_test_local: Some(shape_hit_test_local)`. Fill test uses `Geometry::path`/`filled_path` (`geometry.rs:105-129`); path containment is `uno_gfx::Geometry::fill_contains` (`crates/uno-gfx/src/geometry.rs:25-28`) — add a pure `PathData::fill_contains` to `uno-gfx` per RESEARCH Pattern 1 so headless tests need no Skia.

---

### `crates/uno-element/src/pointer.rs` (event args model)

**Analog:** `crates/uno-props/src/events.rs:73-118`

**Event args pattern** (same file, lines 52-70):
```rust
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SizeChangedEventArgs {
    pub previous_size: Size,
    pub new_size: Size,
}
```
`PointerPoint` / `PointerPointProperties` / `PointerRoutedEventArgs` follow the same plain-struct + `Default` style; properties are `f64` at the public boundary (D-01), internal math `f32`. Public members come from the API model tables (`uno_meta::tables`) once the `add_type` patches land — bind by `PropertyIndex` like other model classes, not by hand-rolled getters alone.

---

### `crates/uno-host/src/services.rs`, `input_event.rs`, `lib.rs` (ABI-05)

**Analog:** `crates/uno-host/src/lib.rs` (`HostCallbacks`, `Dispatcher`)

**Callback struct pattern** (`crates/uno-host/src/lib.rs:14-24`):
```rust
/// Callbacks the host registers once at [`Dispatcher::init`].
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostCallbacks {
    pub ctx: *mut c_void,
    pub wake: extern "C" fn(*mut c_void),
    pub request_frame: extern "C" fn(*mut c_void),
}
```
`HostServices` is the same shape: `#[repr(C)]`, `ctx` + `extern "C"` fn pointers (`request_wake`, `request_frame(win)`, `set_cursor(kind)`, `set_ime_state(enabled, caret_rect*, input_scope)`, `get_hover_time_ms`), plus `abi_version: u32` and `size: usize` for append-only growth. **Never reorder existing fields** (Pitfall 7 — Phase 4 may touch this file in parallel).

`InputEvent`: `#[repr(C)]` tagged struct (`kind: u32` + scalar fields + pointer/len pairs for UTF-8 text), passed by pointer across the ABI; no structs by value (`crates/uno-capi/cbindgen.toml` exports `functions` and `constants` only).

`uno-host` is std-only (`crates/uno-host/Cargo.toml`: "std only: no dependencies") — keep it that way; `InputEvent` uses only `std`.

**Pump/time pattern** (`crates/uno-host/src/lib.rs:262-275`): core never reads a clock; `Dispatcher::now_ns()` (:230-232) is the "elapsed host time without a clock" hook (D-18). Inertia/holding/tooltip timers use `Dispatcher::add_timer` (:211) or `DispatcherQueue` + `DispatcherTimer`.

---

### `crates/uno-capi/src/host_contract.rs` (ABI-05 exports)

**Analog:** `crates/uno-capi/src/exports.rs`

**Guard + validate + finish pattern** (`crates/uno-capi/src/exports.rs:97-125`):
```rust
pub(crate) fn guard(f: impl FnOnce() -> i32) -> i32 {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(code) => code,
        Err(_) => fail(UNO_ERR_PANIC, "panic in uno-capi export"),
    }
}
pub(crate) fn finish(result: Result<(), i32>) -> i32 { ... }
pub(crate) fn require_ui_thread() -> Result<(), i32> { ... }
```

**Export pattern** (`crates/uno-capi/src/exports.rs:363-410`):
```rust
#[unsafe(no_mangle)]
pub extern "C" fn uno_init(
    wake: Option<extern "C" fn(*mut c_void)>,
    request_frame: Option<extern "C" fn(*mut c_void)>,
    ctx: *mut c_void,
) -> i32 { guard(|| { ... UNO_OK }) }

#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_pump(now_ns: u64, out_next_wake_ns: *mut u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            // ...
            Ok(())
        };
        finish(run())
    })
}
```
New exports (`uno_window_input`, `uno_window_frame`, `uno_next_wake`, `uno_post`, `uno_host_services_install`) copy this exactly: `#[unsafe(no_mangle)]`, `guard(|| ...)`, `require_ui_thread()?` on mutating calls (off-thread allowed only for `uno_post`/queries), validate pointers/enum ranges/finite f64 and return `UNO_ERR_INVALID_ARGUMENT`/`UNO_ERR_NULL_POINTER` via `fail(...)` (`status.rs:63-67`). Use `read_utf8` (`exports.rs:127`) for text payloads. Add `pub mod host_contract; pub use host_contract::*;` to `lib.rs:17-23`. New status codes append in negative order to `status.rs:33-50`.

Regenerate header after adding exports: `cargo xtask capi-header-check` / cbindgen (`crates/uno-capi/cbindgen.toml`); add checks to `tests/c/capi_harness.c` following its `check("name", ok)` helper (`tests/c/capi_harness.c:15-24`).

---

### `crates/uno-host-win32/src/{wndproc_hook,pointer_map,ime,key_map}.rs` + `host.rs` (Win32 host)

**Analog:** `crates/uno-host-win32/src/host.rs`

**Win32 callback pattern** (`crates/uno-host-win32/src/host.rs:331-347`):
```rust
fn arm_timer(now: u64, next_wake: Option<u64>) {
    // SAFETY: null hwnd is a thread timer; the proc is a valid extern "system" fn.
    let new = unsafe { SetTimer(std::ptr::null_mut(), id.get(), ms, Some(timer_proc)) };
    id.set(new);
}
unsafe extern "system" fn timer_proc(_: HWND, _: u32, _: usize, _: u32) { ... }
```
`unsafe` lives only in this crate (`#![cfg(windows)]`, `lib.rs:6`); every `unsafe` block carries a `// SAFETY:` comment. The WndProc subclass uses `SetWindowLongPtrW`/`CallWindowProcW` and forwards everything unhandled (Pitfall 5).

**Window event hook point** (`crates/uno-host-win32/src/host.rs:397-415`): `window_event` today matches only `CloseRequested`/`Resized`/`RedrawRequested`; add keyboard (`WindowEvent::KeyboardInput`) and `Resized` forwarding to the core here. Do **not** handle `CursorMoved`/`MouseInput`/`Touch` (D-01).

**Manifest feature additions** (`crates/uno-host-win32/Cargo.toml`): append to the existing `windows-sys` features list (`Win32_Foundation`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Dwm`):
```toml
    "Win32_Graphics_Gdi",
    "Win32_UI_Controls",
    "Win32_UI_Input_Pointer",
    "Win32_UI_Input_Ime",
    "Win32_UI_Input_KeyboardAndMouse",
```
No new crate.

**Host registration pattern** (`crates/uno-host-win32/src/host.rs:425-441`): `DispatcherQueue::create_on_current_thread(HostCallbacks { ctx: proxy_ctx as *mut c_void, wake: on_wake, request_frame: on_request_frame })`; `HostServices` install follows the same `ctx` + fn-pointer shape. Frame hand-off: `ElementHost::frame(FrameInfo)` (`element_host.rs:106`) and the render thread (`render_thread.rs`) stay the path; `window_frame` wraps it (Open Question 6).

---

### `crates/uno-host-headless/src/input.rs` + `headless_host.rs` (D-02 test input)

**Analog:** `crates/uno-element/tests/support/mod.rs` (`TestRoot`) and `crates/uno-host-headless/src/headless_host.rs`

**Headless host shape** (`crates/uno-host-headless/src/headless_host.rs:203-280`):
```rust
pub struct HeadlessHost { dispatcher: DispatcherQueue, root: ContentRoot, ... clock_ns: u64 }
pub fn new(width_dip: f32, height_dip: f32, scale: f32) -> Result<HeadlessHost, HostError>
pub fn set_content(&mut self, content: Strong<DependencyObject>) -> Result<(), HostError>
pub fn run_until_idle(&mut self) -> Result<(), HostError> // 16_666_667 ns steps, MAX_FRAMES 600
```
The `Finger`/`Mouse`/`Pen`/`Keyboard` helper produces the same `InputEvent` values and calls the same `uno-host` entry as the Win32 hook (D-02). Helper names mirror Uno's `InputInjectorExtensions` (`Finger(id=42)`, `Mouse()`, `Pen(id=1)`, `down/move/up`). Export the module from `lib.rs:10-14` (`pub mod input;`). `uno-host-headless` is `#![forbid(unsafe_code)]`.

**Test harness** (`crates/uno-element/tests/support/mod.rs:107-168`):
```rust
pub struct TestRoot { _queue: DispatcherQueue, root: Rc<ContentRoot> }
impl TestRoot {
    pub fn new(window: SizeF, scale: f32) -> TestRoot { ... DispatcherQueue::create_on_current_thread(HostCallbacks { ... }) ... }
    pub fn pump(&self) { self._queue.pump(0).expect("pump on the UI thread"); }
    pub fn pump_at(&self, now_ns: u64) { self._queue.pump(now_ns).expect(...); }
    pub fn layout(&self) -> Result<(), uno_element::LayoutError> { uno_element::update_layout(&self.root) }
}
```
Phase 5 integration tests extend this support module (add an `InputManager`-driving helper) rather than reinventing it. `pump_at(now_ns)` is how 800 ms Holding, 400 ms tooltip delay and 30 Hz inertia ticks are driven deterministically.

---

### `crates/uno-element/tests/{hit_test,pointer,keyboard,focus,popup,text_input}.rs` (tests)

**Analog:** `crates/uno-element/tests/routed.rs`

**Test file pattern** (`crates/uno-element/tests/routed.rs:1-80`):
```rust
//! Routed-event engine tests (TREE-03): ...
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use uno_element::{Canvas, EventIndex, ..., raise_routed_event};
use uno_meta::tables::{EVENT_FRAMEWORKELEMENT_LOADED, EVENT_UIELEMENT_TAPPED};

thread_local! {
    static LOG: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
}
extern "C" fn log_handler(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record(ctx, sender, args);
}
```
Tests build trees in code (D-17, no XAML), register `extern "C"` handlers with `UIElement::add_handler(&el, EVENT, fn, ctx, None, false)`, and assert via thread-local logs. Name ported tests after the Uno source (`Given_*.cs`) in doc comments for the port tracker.

---

### `crates/uno-capi/tests/host_contract.rs` (test)

**Analog:** `crates/uno-capi/tests/capi.rs:1-60` — calls the exports directly, `init()` helper calls `uno_init`, reads `uno_last_error` into a stack buffer, and asserts `UNO_OK`/error codes.

---

### `tools/oracles/gesture-oracle/` + `tests/oracle/gesture/` (D-13)

**Analog:** `tools/oracles/layout-oracle/`

- `GestureOracle.csproj`: copy the structure (`OutputType Exe`, `TargetFramework net10.0`, `RootNamespace`, `UnoSrc` property defaulting to `X:\src\uno\src`, `ProjectReference` to Uno projects, `RuntimeIdentifier win-x64`).
- `Program.cs`: argument loop over `--script/--out/--repo/--uno` (layout-oracle `Program.cs:47-70`), `[STAThread] Main`, JSON output via `System.Text.Json`.
- `run.ps1`: copy the parameter block (`-Scene`, `-Repo`, `-Uno`; `dotnet run --project ... -c Release -- ...`).
- Rust replay test reads committed JSON like `crates/uno-element/tests/support/mod.rs:84-103` (`std::fs::read_to_string` → `serde_json::from_str` → assert). Tolerance is recorded in the oracle README (RESEARCH: start at `1e-6` relative).

---

### `api/sources/overrides.json` (mod) + generated outputs

**Analog:** existing `add_type` patches in `api/sources/overrides.json:1-100`.

Pattern for each missing type (`PointerPoint`, `PointerPointProperties`, `PointerUpdateKind`, `KeyboardAcceleratorCollection`, `PointerCollection`, `InputScopeNameCollection`):
```json
{
  "type": "Microsoft.UI.Input.PointerPoint",
  "op": "add_type",
  "value": { "name": "Microsoft.UI.Input.PointerPoint", "kind": "class", "flags": ["sealed"], "properties": [ ... ] },
  "reason": "Microsoft.UI.Input.* is outside the XamlOM extraction scope (only Microsoft.UI.Xaml*/Microsoft.UI.Dispatching are extracted). Uno src/Uno.WinRT/Generated/3.0.0.0/Microsoft.UI.Input/PointerPoint.cs declares it; crates/uno-element/src/pointer.rs Implements it."
}
```
Every patch requires a non-empty `reason` (`api/sources/SOURCES.md`). After editing: `cargo run -p api-gen -- ...` regenerates `api/model/uno-api.json`, `ids.lock` (append-only IDs), `bindings/c/uno.h`, `crates/uno-meta/src/generated.rs`; verify with `api-gen check` and `capi-header-check`.

---

### `tracking/deviations/05-*.md` and `tracking/upstream-tests/**` (mod)

**Analog:** `tracking/deviations/03-04-layout-rounding.md` and the JSON files under `tracking/upstream-tests/`.

Deviation file format (`tracking/deviations/README.md`):
```markdown
kind: behaviour
files: crates/uno-element/src/popup.rs, crates/uno-element/tests/popup.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/popup.cpp:...
reason: ...
evidence: ...
```
Two required Phase 5 deviations: D-10 (in-window popups) and D-12 (Uno gesture/inertia source). Tracker entries flip `"disposition": "awaiting:phase5:..."` to the ported test name or re-tag per D-15; run `cargo xtask port-status --check --test-log target/test.log`.

---

## Shared Patterns

### ADR 0003 — no borrow held across a callback
**Source:** `crates/uno-element/src/event_manager.rs:213-251`, `crates/uno-dispatch/src/dispatcher_timer.rs:62-80`
**Apply to:** every pointer, focus, keyboard, gesture, popup and IME handler.
```rust
// snapshot out of the RefCell borrow, drop the borrow, then invoke
let handlers: Vec<(TickFn, usize)> = { let s = state.borrow(); s.handlers.iter().map(...).collect() };
for (f, ctx) in handlers { f(ctx as *mut c_void); }
```
Test the re-entrancy case: removing the element / opening a popup inside `PointerPressed` and inside `GettingFocus`.

### `forbid(unsafe_code)` + FFI boundary
**Source:** `crates/uno-element/src/lib.rs:15`, `crates/uno-capi/src/exports.rs:97-125`
**Apply to:** all core crates (`uno-input`, `uno-element`, `uno-props`, `uno-host`, `uno-host-headless`). `unsafe` is confined to `uno-capi`, `uno-base`, `uno-skia-sys`, `uno-host-win32`. `extern "C"` fn pointers + ctx everywhere; never boxed closures.

### Time comes from the pump (D-18, core-purity)
**Source:** `crates/uno-host/src/lib.rs:230-232` (`Dispatcher::now_ns`), `crates/uno-dispatch/src/dispatcher_timer.rs:147` (`add_tick`)
**Apply to:** Holding (800 ms), drag-with-touch (300 ms), tooltip show/duration, inertia 30 Hz ticks. Never `Instant::now`, `thread::sleep`, or `thread::spawn` in core crates.

### Win32 FFI via `windows-sys` 0.101 with `// SAFETY:` comments
**Source:** `crates/uno-host-win32/src/host.rs:331-347`
**Apply to:** `wndproc_hook.rs`, `pointer_map.rs`, `ime.rs`, `key_map.rs`, `tests/pointer_injection.rs`. New features go in `crates/uno-host-win32/Cargo.toml`; no `windows` crate.

### Module header with upstream provenance
**Source:** `crates/uno-element/src/event_manager.rs:1-11`, `crates/uno-element/src/shapes/shape.rs:1-12`
**Apply to:** every ported file (`Port of:` winui@14364e6c / uno@2644c82a6f paths, `Implements:`, `Tests:`). Non-ported ABI files say so explicitly (`crates/uno-capi/src/lib.rs:4-6`).

### Errors: typed enum + Display/Error for hosts; status code + last_error for C ABI
**Source:** `crates/uno-host-headless/src/headless_host.rs:137-199`, `crates/uno-capi/src/status.rs:63-110`
**Apply to:** new host errors (`HostError` variants) and new C ABI failures (`UNO_ERR_*` appended negative).

## No Analog Found

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `crates/uno-element/src/xy_focus/` (05-17) | utility | transform | No pure-geometry navigation code exists yet; use WinUI `components/focus/XYFocus/AlgorithmHelper.cpp` via RESEARCH Pattern 7; `uno-element/src/geometry.rs` shows the pure-f32 style. Kept in `uno-element` beside the tree walker. |
| `crates/uno-element/src/keyboard_accelerator.rs`, `keyboard_accelerator_utility.rs` (05-18) | utility | request-response | No key-matching code exists; port WinUI `CKeyboardAccelerator.cpp` (RESEARCH Pattern 6). Kept in `uno-element` beside its caller. |
| `crates/uno-element/src/flyout_base_placement.rs` (05-20) | utility | transform | No placement math exists; port Uno `FlyoutBase.Placement.mux.cs` / `PopupPanel.Placement.cs` (RESEARCH Pattern 8). Kept in `uno-element` beside the flyout code. |
| `crates/uno-element/src/popup.rs`, `popup_root.rs`, `flyout*.rs`, `tooltip*.rs` | model + service | event-driven | No popup/flyout types exist in `uno-element` yet; closest structural analog is `content_control.rs` (FrameworkElement subclass with a single child) and `content_root.rs` (root attachment); port WinUI `popup.cpp` / `FlyoutBase.cpp` / Uno `Popup.cs` per RESEARCH Pattern 8. |
| `crates/uno-host-win32/src/wndproc_hook.rs`, `ime.rs` | middleware/service | event-driven | No Win32 message hook or IMM32 code exists; only `SetTimer` in `host.rs:331-347` shows the `unsafe extern "system"` + `windows_sys` style. Follow Uno `Win32WindowWrapper.Pointers.cs` and `Win32ImeTextBoxExtension.cs` (D-01/D-05). |

## Metadata

**Analog search scope:** `crates/uno-element/src`, `crates/uno-element/tests`, `crates/uno-props/src`, `crates/uno-host/src`, `crates/uno-capi/src`, `crates/uno-capi/tests`, `crates/uno-host-win32/src`, `crates/uno-host-headless/src`, `crates/uno-dispatch/src`, `crates/uno-gfx/src`, `tools/oracles/layout-oracle`, `api/sources`, `tracking/deviations`
**Files scanned:** ~25 tracked source files (all git-tracked, verified with `git ls-files`)
**Pattern extraction date:** 2026-12-17

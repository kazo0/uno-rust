# Phase 3: Layout, Composition, Text and First Pixels - Pattern Map

**Mapped:** 2026-12-16
**Files analyzed:** 48 (new + modified, grouped by plan area)
**Analogs found:** 44 / 48

All analog paths below are git-tracked (`git ls-files` verified).

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `Cargo.toml` (root, modified) | config | build | itself (members/exclude) | exact |
| `crates/uno-skia-sys/Cargo.toml` (modified) | config | build | root `Cargo.toml` member crates | exact |
| `crates/uno-skia-sys/src/lib.rs` (modified) | config | FFI | itself | exact |
| `crates/uno-types/src/types.rs` (modified) | model | transform | itself | exact |
| `crates/uno-props/src/class_vtable.rs` (modified) | model | transform | itself (`canvas.rs`, `panel.rs` vtables) | exact |
| `crates/uno-element/src/layout.rs` (or `uno-layout` crate) | service | request-response | `crates/uno-host/src/lib.rs` (stateful manager) + `uno-dispatch` | role-match |
| `crates/uno-element/src/ui_element.rs` (modified) | model | request-response | itself | exact |
| `crates/uno-element/src/framework_element.rs` (modified) | model | request-response | itself | exact |
| `crates/uno-element/src/panel.rs` (modified) | model | CRUD | itself | exact |
| `crates/uno-element/src/grid.rs` | model | transform | `crates/uno-element/src/panel.rs` | role-match |
| `crates/uno-element/src/stack_panel.rs` | model | transform | `crates/uno-element/src/panel.rs` | role-match |
| `crates/uno-element/src/border.rs` | model | transform | `crates/uno-element/src/panel.rs` | role-match |
| `crates/uno-element/src/relative_panel.rs` | model | transform | `crates/uno-element/src/panel.rs` | role-match |
| `crates/uno-element/src/variable_sized_wrap_grid.rs` | model | transform | `crates/uno-element/src/panel.rs` | role-match |
| `crates/uno-element/src/viewbox.rs` | model | transform | `crates/uno-element/src/panel.rs` | role-match |
| `crates/uno-element/src/content_presenter.rs` | model | transform | `crates/uno-element/src/content_control.rs` | role-match |
| `crates/uno-element/src/items_presenter.rs` / `scroll_content_presenter.rs` | model | transform | `crates/uno-element/src/panel.rs` | role-match |
| `crates/uno-element/src/shapes/*.rs` | model | transform | `crates/uno-element/src/canvas.rs` + `uno-types/src/geometry.rs` | role-match |
| `crates/uno-element/src/image.rs` | model | file-I/O | `crates/uno-element/src/text_block.rs` | role-match |
| `crates/uno-element/src/text_block.rs` (modified) | model | request-response | itself | exact |
| `crates/uno-element/src/activation.rs` (modified) | config | transform | itself (`VTABLES`) | exact |
| `crates/uno-composition/src/{compositor,visual,container_visual,sprite_visual,shape_visual,composition_*_brush,damage_region,frame_snapshot}.rs` | model | event-driven | `crates/uno-props/src/dependency_object.rs` (object header) + `crates/uno-host/src/lib.rs` (`Shared`/`Poster`) | role-match |
| `crates/uno-gfx/src/*.rs` | service | streaming | `crates/uno-host/src/lib.rs` (traits + fn pointers) | role-match |
| `crates/uno-gfx-skia/src/*.rs` | service | streaming | `spikes/s01-skia-capi/src/main.rs` `mod capi` + `crates/uno-skia-sys/src/lib.rs` | exact |
| `crates/uno-text/src/unicode_text*.rs`, `font_source.rs` | service | transform | `spikes/s05-text/src/lib.rs` | exact |
| `crates/uno-imaging/src/*.rs` | service | file-I/O | `crates/uno-types/src/uri.rs` (parsing) + `spikes/s01-skia-capi/src/main.rs` (`sk_codec`) | role-match |
| `crates/uno-host-headless/src/lib.rs` | host | batch | `crates/uno-host/src/lib.rs` tests + `spikes/s04-winit-pump/src/main.rs` | role-match |
| `crates/uno-host-win32/src/{lib,render_thread,render_pacer}.rs` | host | event-driven | `spikes/s04-winit-pump/src/main.rs` | exact |
| `crates/uno-capi/src/handles.rs` (modified) | middleware | CRUD | itself | exact |
| `crates/uno-capi/src/exports.rs` (modified) | controller | request-response | itself | exact |
| `crates/uno-capi/src/status.rs` (modified) | utility | transform | itself | exact |
| `api/sources/overrides.json` (modified) | config | transform | itself (`add_type` patches) | exact |
| `api/model/ids.lock` (modified) | config | transform | itself | exact |
| `apps/hello/src/main.rs` (modified) | controller | event-driven | itself | exact |
| `tools/oracles/uno-capture/Program.cs` (modified) | tool | batch | itself | exact |
| `tools/oracles/layout-oracle/` (new C#) | tool | batch | `tools/oracles/uno-capture/Program.cs` | exact |
| `tools/xtask/src/{main,skia_gate,core_purity}.rs` | tool | batch | `tools/xtask/src/main.rs` + `stub_gate.rs` | exact |
| `tests/golden/*.png` + `*.json` | test | batch | `tests/golden/s01-scene.png/.json` | exact |
| `tracking/upstream-tests/**/*.json` | test | batch | existing captured JSONs | exact |
| `.github/workflows/ci.yml` (modified) | config | batch | itself (`image-diff` job) | exact |
| `crates/*/tests/*.rs` | test | unit | `crates/uno-element/tests/loaded_order.rs` | exact |

## Pattern Assignments

### New core crates (skeleton: `uno-composition`, `uno-gfx`, `uno-gfx-skia`, `uno-text`, `uno-imaging`, `uno-host-headless`, `uno-host-win32`)

**Analog:** `crates/uno-element/Cargo.toml` + `crates/uno-element/src/lib.rs`, `crates/uno-dispatch/src/lib.rs`

Manifest shape (all workspace members):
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
`crates/uno-element/Cargo.toml:1-18`; `uno-capi/Cargo.toml` shows how path deps use `.workspace = true`.

Crate root:
```rust
#![forbid(unsafe_code)]   // every crate except uno-base, uno-capi, uno-gfx-skia, uno-skia-sys
pub mod ...;
pub use ...::{...};
```
`crates/uno-element/src/lib.rs:13-59`; `crates/uno-props/src/lib.rs:11-37`; `crates/uno-dispatch/src/lib.rs:4-14`.

Root `Cargo.toml` edits: remove `"crates/uno-skia-sys"` from `exclude` (line 9) and delete `crates/uno-skia-sys/Cargo.toml`'s `[workspace]` table + its `Cargo.lock` (RESEARCH Runtime State Inventory). Add D-15 deps to `[workspace.dependencies]` with exact `=` pins (`Cargo.toml:11-20`).

---

### Every ported upstream file (module header convention)

**Analog:** `crates/uno-element/src/canvas.rs:1-12`

```rust
//! `Microsoft.UI.Xaml.Controls.Canvas`: a Panel that positions children by attached
//! `Left`/`Top`/`ZIndex` properties (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/canvas.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Canvas/Canvas.cs
//! Implements: Microsoft.UI.Xaml.Controls.Canvas
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/.../Given_X.cs
```
One upstream file -> one Rust file. Port tracker resolves the `Implements:`/`Tests:` lines — required for `cargo xtask port-status --check`.

---

### `crates/uno-props/src/class_vtable.rs` (modified — measure/arrange/record slots)

**Analog:** itself (`class_vtable.rs:22-68`)

Add fn-pointer slots next to the existing ones, f32 core types per D-01:
```rust
pub type MeasureOverrideFn = fn(&DependencyObject, &SizeF) -> SizeF;
pub type ArrangeOverrideFn = fn(&DependencyObject, &RectF) -> SizeF;
```
Add `pub measure_override: Option<MeasureOverrideFn>, pub arrange_override: Option<ArrangeOverrideFn>` to `ClassVTable`. Every static vtable literal must add the fields — 40 `ClassVTable {` hits (RESEARCH Pattern 1): update `crates/uno-props/src/solid_color_brush.rs:26-57`, `crates/uno-element/src/{ui_element,framework_element,panel,canvas,control,content_control,user_control,text_block,dependency_object_collection,item_collection}.rs` vtables in the same plan (03-01). Panels chain `base` explicitly like `panel_default_value` (`panel.rs:66-69`).

---

### Panel / layout classes (`grid.rs`, `stack_panel.rs`, `border.rs`, `relative_panel.rs`, `variable_sized_wrap_grid.rs`, `viewbox.rs`, `content_presenter.rs`)

**Analog:** `crates/uno-element/src/panel.rs:27-116` + `canvas.rs:24-54`

Vtable with class data and explicit base chaining:
```rust
pub(crate) static PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_panel),
    // ... hooks
};
```
Class data in `class_data` and release hook (`panel.rs:22-25, 74-83`):
```rust
pub(crate) struct PanelData { pub(crate) children: Option<Strong<DependencyObject>> }
```
Public entry-point struct, `create()` + `class_vtable()` (`canvas.rs:40-54`):
```rust
pub struct Canvas;
impl Canvas {
    pub const fn class_vtable() -> &'static ClassVTable { &CANVAS_VTABLE }
    pub fn create() -> Strong<DependencyObject> { create_canvas(TypeIndex(TYPE_CANVAS)) }
}
```
Child enumeration for layout and live tree via `for_each_child` (`panel.rs:87-99`), iterating `UIElementCollection::size/get_at`. Property read/write via `object.get_value(PropertyIndex(PROP_...))` / `set_value` (`text_block.rs:52-59`, `solid_color_brush.rs:92-106`).

Register every new activatable class in `crates/uno-element/src/activation.rs:55-68` `VTABLES`, sorted by `TypeIndex`:
```rust
pub static VTABLES: &[&ClassVTable] = &[
    UIElement::class_vtable(), // 1
    ...
    Canvas::class_vtable(),    // 227
];
```

---

### Layout manager + rounding (`uno-layout` module/crate)

**Analog:** `crates/uno-host/src/lib.rs:187-277` (owned single-thread manager), `crates/uno-element/src/content_root.rs:22-65` (RefCell-owned state), `crates/uno-element/src/live_tree.rs:60-78` (thread-local hooks)

Error enum style (`crates/uno-element/src/activation.rs:33-51`):
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError { Cycle }
impl fmt::Display for LayoutError { ... }
impl std::error::Error for LayoutError {}
```
Rounding is verbatim WinUI (RESEARCH Pattern 2, `uielement.cpp:4759-4821`):
```rust
fn layout_round_helper(value: f32, scale: f32, op: fn(f64) -> f64) -> f32 {
    if !value.is_finite() { return value; }
    let v = value as f64; let s = scale as f64;
    let r = if s != 1.0 { op(v * s) / s } else { op(v) };
    r as f32
}
fn xcp_round(x: f64) -> f64 { (x + 0.5).floor() } // not f64::round
```
Cycle guard: `MaxLayoutIterations = 250`, return `LayoutError::Cycle` (no panic). `RasterizationScale` source: `ContentRoot`/`XamlRoot` extension (id 924 in `api/model/ids.lock:927`); `ContentRoot` currently holds only `root_visual` (`content_root.rs:24-26`).

---

### `crates/uno-composition/src/*` (visual tree, damage, frame snapshot)

**Analog:** `crates/uno-props/src/dependency_object.rs:66-99` (refcounted object with `class_data`), `crates/uno-host/src/lib.rs:76-143` (`Send` shared state)

D-22: composition objects are **not** DependencyObjects — share `uno_base`'s `Strong`/`ObjHeader` (`crates/uno-base/src/lib.rs:10-12`, `refcount.rs:72,157-224`) with a lean object type, no property store/observers/theme/event list. Mirror `DependencyObject`'s `class_data: RefCell<Option<Box<dyn Any>>>` idiom (`dependency_object.rs:71`) for per-visual state.

Frame snapshot must be plain data and `Send` (RESEARCH Pattern 5):
```rust
pub struct FrameSnapshot { pub items: Vec<SnapshotItem>, pub damage: Vec<RectF>, pub size_px: (u32,u32), pub scale: f32 }
```
Follow the `Work { f, ctx: usize }` trick (`uno-host/src/lib.rs:76-79`) and the compile-time/static assertion pattern; add `fn _assert<T: Send>() {}` test in `tests/` (like `crates/uno-capi/tests/threads.rs`). `RenderRecord: Send + Sync` from `uno-gfx` makes it sound; never `unsafe impl Send` on a UI type.

Live brush invalidation: use the existing observer list (`dependency_object.rs:199-220` `register_property_changed_callback`) and `ClassVTable::on_property_changed` (`class_vtable.rs:50-54`) — no per-brush closure vectors (RESEARCH Pitfall 10).

---

### `crates/uno-gfx/src/*` (drawing seam traits)

**Analog:** `crates/uno-host/src/lib.rs:18-30, 76-185` (object-safe, fn pointers over closures)

```rust
pub trait DrawingSession { fn save(&mut self) -> i32; fn clip_round_rect(&mut self, r: &RoundRect, op: ClipOp); fn draw_glyph_run(&mut self, font: &dyn Font, /*...*/); }
pub trait CommandRecorder: DrawingSession { fn finish(self: Box<Self>) -> Arc<dyn RenderRecord>; }
pub trait RenderRecord: Send + Sync { fn replay(&self, into: &mut dyn DrawingSession); }
```
Port of `Uno.UI.Composition.Drawing` member names (RESEARCH Pattern 4, verbatim list from `IDrawingSession.cs`). No Skia types above this crate. `forbid(unsafe_code)`.

---

### `crates/uno-gfx-skia/src/*` (Skia implementation, all `unsafe` here)

**Analog:** `spikes/s01-skia-capi/src/main.rs:82-150` (`mod capi`) and `crates/uno-skia-sys/src/lib.rs:30-36`

```rust
use uno_skia_sys as sys;
let lib = uno_skia_sys::load(&path)?; // SkiaSharp fn table
fn nn<T>(p: *mut T, what: &str) -> Result<*mut T, String> { ... }
```
Crate-level `#![allow(unsafe_op_in_unsafe_fn)]` inside `capi` module; keep `unsafe` confined (`main.rs:82`). Shape scale constant `512` (`main.rs:10`, `s05-text/src/lib.rs:19`). Image decode via `sk_codec` (`run.ps1 --check` path). `sk_font_get_metrics` through `uno-gfx` `Font` trait (RESEARCH Pattern 6). Only this crate + hosts depend on `uno-skia-sys` (REND-02 gate).

---

### `crates/uno-text/src/*`

**Analog:** `spikes/s05-text/src/lib.rs:18-137`

```rust
pub const SCALE: i32 = 512;
let shaper_font = ShaperFont::new(&font).with_scale(SCALE);
buffer.push_utf16(units, 0);           // UTF-16 clusters match HarfBuzz/C# (finding A5)
buffer.guess_segment_properties();
buffer.set_direction(direction);
```
Reuse the exact shaping sequence and `ShapeScale = 512`; line break/grapheme via `icu_segmenter`, bidi via `unicode-bidi` + `icu_properties` (`s05-text/src/lib.rs:9-16`). Metrics from backend `Font`, not skrifa. `fontique` `system` feature behind a desktop feature flag (RESEARCH Pitfall 5). Font loading in tests uses committed fonts (`spikes/s05-text/fonts/`, `spikes/s01-skia-capi/assets/OpenSans-Regular.ttf`).

---

### `crates/uno-imaging/src/*` (`ms-appx:///` resolver, image source)

**Analog:** `crates/uno-types/src/uri.rs` (scheme parsing, `ConvertError`/`ConvertErrorKind` in `types.rs:104-129`); `spikes/s01-skia-capi/src/main.rs:26-36` (`UNO_SKIA_LIB` env, `sk_codec` size check)

Resolver rules (RESEARCH Security Domain): root-confined, normalize, reject `..`, `%2e%2e`, absolute paths and other schemes; error type mirrors `ConvertError`. Size caps before `sk_codec` allocation. Decode goes through `uno-gfx`'s `ImageEncoderDecoder` trait, implemented in `uno-gfx-skia`.

---

### `crates/uno-host-headless/src/lib.rs`

**Analog:** `crates/uno-host/src/lib.rs:279-365` (pump with explicit `now_ns`), `crates/uno-element/tests/loaded_order.rs:27-37` (`DispatcherQueue::create_on_current_thread` + pump helper)

```rust
fn queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(), wake: noop, request_frame: noop,
    })
}
fn pump(queue: &DispatcherQueue) { queue.pump(0).expect("pump on the UI thread"); }
```
Single-threaded (D-07), fake clock (`clock_ns += 16_666_667`, never `Instant::now()`), replay raster on same thread, write PNG to `target/golden-candidates/...`. Determinism test renders twice and compares bytes.

---

### `crates/uno-host-win32/src/*` (winit host, render thread, pacer)

**Analog:** `spikes/s04-winit-pump/src/main.rs:55-185`

Thread-local core + re-entrancy-safe accessor (`main.rs:87-95`):
```rust
thread_local! { static CORE: RefCell<Option<Core>> = const { RefCell::new(None) }; }
fn with_core<R>(f: impl FnOnce(&mut Core) -> R) -> Option<R> {
    CORE.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}
```
Callbacks are `extern "C" fn(*mut c_void, ...)` (`main.rs:57-71`); control flow from `next_wake` (`main.rs:136-143`); `ApplicationHandler` (`main.rs:158-180`); softbuffer surface setup (`main.rs:168-170`); Windows `SetTimer` workaround (`main.rs:109-112`). Render thread: `Mutex<Option<FrameSnapshot>>` + `EventLoopProxy` signal, one frame in flight; `DwmFlushFailureThreshold = 3` (RESEARCH Code Examples); catch panics per frame, never unwind across FFI. Add `cargo test -p uno-host-win32 snapshot_is_send`.

---

### `crates/uno-capi/src/handles.rs` + `exports.rs` (modified)

**Analog:** `crates/uno-capi/src/handles.rs:26-29, 108-156` and `exports.rs:96-120`

D-22 two-variant handle entry:
```rust
pub enum HandleObject { DependencyObject(Strong<DependencyObject>), Composition(Strong<CompositionObject>) }
pub struct HandleEntry { pub object: HandleObject, pub tokens: Vec<u64> }
```
A DP call on a composition handle returns `UNO_ERR_TYPE_MISMATCH` (add new codes append-only in `status.rs:13-29`, negative order). Exports: `guard(...)` wrapper + `require_ui_thread()` + `finish(...)` (`exports.rs:96-120`), scalars/pointers/f64 only, `extern "C"`.

---

### `api/sources/overrides.json` + `api/model/ids.lock`

**Analog:** `api/sources/overrides.json` existing `add_type` patches (e.g. `DispatcherQueueTimer`)

```json
{
  "type": "Microsoft.UI.Composition.Visual",
  "op": "add_type",
  "value": { "name": "Microsoft.UI.Composition.Visual", "kind": "class", "flags": [] },
  "reason": "... cites Uno src/Uno.UI.Composition/Generated/3.0.0.0/Microsoft.UI.Composition/Visual.cs"
}
```
Then regenerate via `tools/api-gen`; new IDs append to `api/model/ids.lock` (format `uno-api/2`, `"Type.Name": N`). Generated outputs checked in and drift-checked.

---

### Wave 0 tooling

**Layout oracle** (`tools/oracles/layout-oracle/`): copy `tools/oracles/uno-capture/Program.cs:30-70` structure — arg parsing loop, headless `UnoPlatformHostBuilder`, `SkiaBackend.CreateGraphicsProvider(Software)`, `CaptureApp` with `ExitCode`. Add `--scene`/`--scale` registry to `uno-capture`.

**xtask gates** (`tools/xtask/src/skia_gate.rs`, `core_purity.rs`): add arms in `tools/xtask/src/main.rs:17-28`; each subcommand exposes `pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String>` (see `image_diff::run` signature at `image_diff.rs:84`). Gates: only `uno-gfx-skia` and hosts depend on `uno-skia-sys`; no `skia-bindings`/`skia-safe`/`harfbuzz-sys`/`rustybuzz`/`swash` in `Cargo.lock`; core crates contain no `thread::spawn|Instant::now|SystemTime|sleep`.

**CI**: extend the existing `image-diff` job (`.github/workflows/ci.yml:139-182`) from SPIKE-01 script to "build headless candidates, then `cargo xtask image-diff --all`"; add gate steps beside `cargo xtask stub-gate` (`ci.yml:35`).

**Tests**: integration tests follow `crates/uno-element/tests/loaded_order.rs:1-70` — module doc citing WinUI/Uno source lines, `noop` `extern "C"` callbacks, helper `queue()`/`pump()`, plain `#[test]` asserts. Golden sidecars follow `tests/golden/s01-scene.json` provenance fields checked by `image_diff::check_sidecar` (`image_diff.rs:24, 325`).

**Deviations**: write `tracking/deviations/03-xx-*.md` following `tracking/deviations/README.md` and existing files (WinUI file:line, Uno file:line, reason).

---

## Shared Patterns

### Port header + upstream citations
**Source:** `crates/uno-element/src/canvas.rs:1-12`
**Apply to:** Every new ported Rust file. Required for `cargo xtask port-status --check`.

### Error enum (Display + std::error::Error)
**Source:** `crates/uno-element/src/activation.rs:33-51`
**Apply to:** `LayoutError`, `ImageError`, text/resolver errors.

### Callbacks are `extern "C" fn` + ctx pointer
**Source:** `crates/uno-host/src/lib.rs:18-30`
**Apply to:** All trait boundaries, observers, host callbacks, render thread signals (binary-size rule: no boxed closures).

### No borrow held across a callback
**Source:** `crates/uno-props/src/dependency_object.rs:13-18`
**Apply to:** Layout manager, visual sync, brush invalidation, damage propagation (ADR 0003).

### ClassVTable static literal + explicit base chaining
**Source:** `crates/uno-element/src/panel.rs:27-36`, `panel.rs:66-69`
**Apply to:** Every class vtable; all 40 existing literals gain the new slots in 03-01.

### `forbid(unsafe_code)` crate roots
**Source:** `crates/uno-element/src/lib.rs:13`, `crates/uno-props/src/lib.rs:11`
**Apply to:** all new crates except `uno-gfx-skia`, `uno-skia-sys`, `uno-base`, `uno-capi`.

### C ABI export boundary
**Source:** `crates/uno-capi/src/exports.rs:96-120`, `status.rs:13-29`
**Apply to:** New composition exports; append status codes only, never renumber.

### Cargo workspace conventions
**Source:** `Cargo.toml:1-29`, `crates/uno-element/Cargo.toml`
**Apply to:** New crates: `edition.workspace = true`, `[lints] workspace = true`, exact `=` pins, path deps via `.workspace = true`.

## No Analog Found

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `crates/uno-composition/src/visual.rs` (+ subclasses) | model | event-driven | No composition objects exist yet; use RESEARCH Patterns 4/5 + D-22 (lean refcounted object, not DO). |
| `crates/uno-composition/src/frame_snapshot.rs` | model | batch | First `Send` cross-thread hand-off; use `uno-host` `Shared`/`Poster` as the only local `Send` reference. |
| `crates/uno-gfx/src/*.rs` | service | streaming | First backend-neutral trait seam; port `Uno.UI.Composition.Drawing` per RESEARCH Pattern 4. |
| `crates/uno-text/src/unicode_text*.rs` | service | transform | No text engine yet; port `UnicodeText*.cs` using `spikes/s05-text/src/lib.rs` shaping primitives. |
| `crates/uno-host-headless/src/lib.rs` | host | batch | No headless host; follow RESEARCH "Headless host frame with a fake clock" + `uno-host` tests. |
| `crates/uno-host-win32/src/render_thread.rs` | host | event-driven | First host-owned thread; follow RESEARCH Pitfall 8 and SPIKE-04 `EventLoopProxy` pattern. |

## Metadata

**Analog search scope:** `crates/`, `spikes/`, `tools/`, `api/`, `tests/`, `.github/`
**Files scanned:** ~60 tracked sources read or grepped
**Pattern extraction date:** 2026-12-16

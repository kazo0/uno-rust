---
phase: 03-layout-composition-text-and-first-pixels
source: 03-REVIEW.md
findings:
  - id: A-CR-01
    severity: critical
    disposition: open
  - id: A-CR-02
    severity: critical
    disposition: open
  - id: A-WR-01
    severity: warning
    disposition: open
  - id: A-WR-02
    severity: warning
    disposition: open
  - id: A-WR-03
    severity: warning
    disposition: open
  - id: A-WR-04
    severity: warning
    disposition: open
  - id: A-WR-05
    severity: warning
    disposition: open
  - id: A-WR-06
    severity: warning
    disposition: open
  - id: A-WR-07
    severity: warning
    disposition: open
  - id: A-WR-08
    severity: warning
    disposition: open
  - id: A-WR-09
    severity: warning
    disposition: open
  - id: A-IN-01
    severity: info
    disposition: open
  - id: A-IN-02
    severity: info
    disposition: open
  - id: A-IN-03
    severity: info
    disposition: open
  - id: A-IN-04
    severity: info
    disposition: open
  - id: A-IN-05
    severity: info
    disposition: open
  - id: A-IN-06
    severity: info
    disposition: open
  - id: A-IN-07
    severity: info
    disposition: open
  - id: A-IN-08
    severity: info
    disposition: open
  - id: A-IN-09
    severity: info
    disposition: open
  - id: B-CR-01
    severity: critical
    disposition: open
  - id: B-WR-01
    severity: warning
    disposition: open
  - id: B-WR-02
    severity: warning
    disposition: open
  - id: B-WR-03
    severity: warning
    disposition: open
  - id: B-WR-04
    severity: warning
    disposition: open
  - id: B-WR-05
    severity: warning
    disposition: open
  - id: B-WR-06
    severity: warning
    disposition: open
  - id: B-WR-07
    severity: warning
    disposition: open
  - id: B-WR-08
    severity: warning
    disposition: open
  - id: B-WR-09
    severity: warning
    disposition: open
  - id: B-WR-10
    severity: warning
    disposition: open
  - id: B-WR-11
    severity: warning
    disposition: open
  - id: B-WR-12
    severity: warning
    disposition: open
  - id: B-IN-01
    severity: info
    disposition: open
  - id: B-IN-02
    severity: info
    disposition: open
  - id: B-IN-03
    severity: info
    disposition: open
  - id: B-IN-04
    severity: info
    disposition: open
  - id: C-CR-01
    severity: critical
    disposition: open
  - id: C-CR-02
    severity: critical
    disposition: open
  - id: C-WR-01
    severity: warning
    disposition: open
  - id: C-WR-02
    severity: warning
    disposition: open
  - id: C-WR-03
    severity: warning
    disposition: open
  - id: C-WR-04
    severity: warning
    disposition: open
  - id: C-WR-05
    severity: warning
    disposition: open
  - id: C-WR-06
    severity: warning
    disposition: open
  - id: C-IN-01
    severity: info
    disposition: open
  - id: C-IN-02
    severity: info
    disposition: open
  - id: C-IN-03
    severity: info
    disposition: open
  - id: C-IN-04
    severity: info
    disposition: open
  - id: C-IN-05
    severity: info
    disposition: open
  - id: D-CR-01
    severity: critical
    disposition: open
  - id: D-CR-02
    severity: critical
    disposition: open
  - id: D-CR-03
    severity: critical
    disposition: open
  - id: D-WR-01
    severity: warning
    disposition: open
  - id: D-WR-02
    severity: warning
    disposition: open
  - id: D-WR-03
    severity: warning
    disposition: open
  - id: D-WR-04
    severity: warning
    disposition: open
  - id: D-WR-05
    severity: warning
    disposition: open
  - id: D-WR-06
    severity: warning
    disposition: open
  - id: D-WR-07
    severity: warning
    disposition: open
  - id: D-WR-08
    severity: warning
    disposition: open
  - id: D-WR-09
    severity: warning
    disposition: open
  - id: D-WR-10
    severity: warning
    disposition: open
  - id: D-WR-11
    severity: warning
    disposition: open
  - id: D-IN-01
    severity: info
    disposition: open
  - id: D-IN-02
    severity: info
    disposition: open
  - id: D-IN-03
    severity: info
    disposition: open
  - id: D-IN-04
    severity: info
    disposition: open
  - id: D-IN-05
    severity: info
    disposition: open
  - id: D-IN-06
    severity: info
    disposition: open
  - id: D-IN-07
    severity: info
    disposition: open
  - id: D-IN-08
    severity: info
    disposition: open
  - id: D-IN-09
    severity: info
    disposition: open
  - id: D-IN-10
    severity: info
    disposition: open
open: 74
total: 74
---

# Phase 03 Review Disposition

One row per finding in 03-REVIEW.md. IDs carry the review partition prefix (A-D).

| ID | Severity | Disposition | Source | Title |
|----|----------|-------------|--------|-------|
| A-CR-01 | critical | open | - | Gradient shaders read `colors.len()` positions from a possibly shorter `color_positions` slice (OOB heap read from safe code) |
| A-CR-02 | critical | open | - | Decompression-bomb caps never bound the total memory of animated images |
| A-WR-01 | warning | open | - | Runtime-effect uniforms are packed as 16-bit halves, but Skia's uniform block stores `half` as 32-bit float |
| A-WR-02 | warning | open | - | `compile_runtime_effect` only reads the compiler error when compilation succeeded |
| A-WR-03 | warning | open | - | Library load checks neither the version nor the required symbols; a missing symbol panics mid-draw, a wrong version is ABI UB |
| A-WR-04 | warning | open | - | Each public entry point loads its own `SkiaLibrary`; handles from different loads are mixed through `downcast_ref` |
| A-WR-05 | warning | open | - | `create_gl_target` is a safe fn, but Skia calls whatever addresses the loader returns |
| A-WR-06 | warning | open | - | `pub(crate)` safe helpers trust their slice arguments; soundness depends on every caller |
| A-WR-07 | warning | open | - | `endpoint_dash_state` can spin forever when a dash is below the f32 ulp of the running position |
| A-WR-08 | warning | open | - | `SkiaGlTarget::encode_png` sizes its buffer with unchecked `usize` arithmetic and `as i32` casts |
| A-WR-09 | warning | open | - | Duplicate null checks on handles that are already checked (necessity) |
| A-IN-01 | info | open | - | Offset-origin radial gradients reverse the colours but not the order of the positions (Uno-as-written) |
| A-IN-02 | info | open | - | CrossFade's `is_source` flag leaks from `source_b` into the `source_a` check (Uno-as-written) |
| A-IN-03 | info | open | - | `create_effect_filter` discards the fuser's failure reason |
| A-IN-04 | info | open | - | Dead parameters and bindings in the effect and font code |
| A-IN-05 | info | open | - | Three copies of the PNG-encode sequence |
| A-IN-06 | info | open | - | `draw_shadow` does not null-check `sk_path_new()` |
| A-IN-07 | info | open | - | `read_pixels` turns a readback failure into an empty `Vec` |
| A-IN-08 | info | open | - | `locate_library` hard-codes a version and has no macOS branch |
| A-IN-09 | info | open | - | The SAFETY comment on `SkiaRenderRecord`'s `Send`/`Sync` points to a test this crate does not contain |
| B-CR-01 | critical | open | - | Grid `DefinitionsChanged` flag can stay set, so the Grid stops re-measuring and arranges nothing |
| B-WR-01 | warning | open | - | A panic in a measure or arrange override permanently disables layout |
| B-WR-02 | warning | open | - | A NaN available size is accepted and re-measures on every call (WinUI and Uno reject it) |
| B-WR-03 | warning | open | - | `ContentRoot::set_size` accepts NaN, negative and infinite window sizes |
| B-WR-04 | warning | open | - | `set_rasterization_scale` invalidates only the root, so descendants keep old-scale rounding |
| B-WR-05 | warning | open | - | Viewbox leaves its scale transform on a child it no longer hosts |
| B-WR-06 | warning | open | - | An Image leaks handler records and link entries on a shared BitmapImage |
| B-WR-07 | warning | open | - | `arrange_absolute` keeps drawing a stale outline for infinite bounds, and NaN bounds get through |
| B-WR-08 | warning | open | - | The StrokeDashArray guard (T-03-47) lets NaN and infinite intervals through |
| B-WR-09 | warning | open | - | The generated TextBlock copies presenter properties once and never updates them; TextAlignment is not copied despite the doc |
| B-WR-10 | warning | open | - | `ItemsPresenter::set_items_panel` skips the already-parented and cycle checks |
| B-WR-11 | warning | open | - | VariableSizedWrapGrid allocation is bounded only by `available / ItemWidth` |
| B-WR-12 | warning | open | - | ScrollContentPresenter and `UIElement.Clip` overwrite each other on one visual clip |
| B-IN-01 | info | open | - | A failed recording drops the render-dirty flag |
| B-IN-02 | info | open | - | Re-subscribing to LayoutUpdated moves the element to the end of the raise order |
| B-IN-03 | info | open | - | Dead binding in ItemsPresenter measure |
| B-IN-04 | info | open | - | The ContentPresenter module doc claims properties the code does not copy |
| C-CR-01 | critical | open | - | Multi-paragraph bidi drops every run after the first paragraph, and the shaping walker then indexes past `bidi_breaks` (panic) |
| C-CR-02 | critical | open | - | `ShapeCollection::add` registers the dependency backwards, so ShapeVisual never re-records on shape, geometry or brush changes |
| C-WR-01 | warning | open | - | Shaping cache keyed on a raw `Arc` pointer address (ABA): a reused address returns another font's glyphs |
| C-WR-02 | warning | open | - | TTC face index is dropped, so system fonts inside a collection always resolve to face 0 |
| C-WR-03 | warning | open | - | Per-script fallback keeps only the first coverage range's family list, so Common-script CJK punctuation and fullwidth forms get no fallback |
| C-WR-04 | warning | open | - | `DecodePixelWidth`/`DecodePixelHeight` are unbounded, so the scale buffer can abort with OOM or wrap to a wrong size |
| C-WR-05 | warning | open | - | Missing `ms-appx` font is requested again on every lookup, and raw-byte results can leak |
| C-WR-06 | warning | open | - | Composition dependents list is never pruned: dead and replaced entries accumulate |
| C-IN-01 | info | open | - | Bidi rule L1 is approximated with Unicode White_Space rather than bidi class WS/isolates |
| C-IN-02 | info | open | - | Damage misses content under a non-invertible or perspective clip transform |
| C-IN-03 | info | open | - | `candidate_families` deduplicates only adjacent entries; it and `families_for_codepoint` have no production caller |
| C-IN-04 | info | open | - | `ms_appx::resolve` accepts Windows reserved device names |
| C-IN-05 | info | open | - | `create_transform_matrix` takes `bounds` and discards it |
| D-CR-01 | critical | open | - | GL/raster target failure on the render thread wedges the host forever (no fallback, one frame stuck in flight) |
| D-CR-02 | critical | open | - | image-diff passes when every pixel is excluded; exclusion rects are unbounded and saturate silently |
| D-CR-03 | critical | open | - | C ABI lets a host build a visual-tree cycle or double-parent a visual, so `commit` never terminates |
| D-WR-01 | warning | open | - | Continuous mode stops for good when the frame callback returns `None` or a frame fails, so bounded `--frames` runs hang |
| D-WR-02 | warning | open | - | `request_frame` callback is dropped whenever the core is borrowed, which is always the case when it can legally be called |
| D-WR-03 | warning | open | - | Core drop order destroys the window before the render thread is joined |
| D-WR-04 | warning | open | - | The GL config picker panics inside a winit callback instead of falling back to software |
| D-WR-05 | warning | open | - | Releasing a handle leaks its property-change observers on live objects |
| D-WR-06 | warning | open | - | The `hello --recolor-at N` criterion check passes silently if the run ends before frame N |
| D-WR-07 | warning | open | - | core-purity stops scanning at the first `#[cfg(test)]` line, so one gated item blinds the rest of the file |
| D-WR-08 | warning | open | - | skia-gate checks the on-disk Cargo.lock and `--no-deps` metadata, so a manifest-only dependency addition passes |
| D-WR-09 | warning | open | - | `image-diff --all` accepts whatever PNG sits at the candidate path, including stale or self-referencing ones |
| D-WR-10 | warning | open | - | `cargo xtask size` measures a hard-coded `target/` path, ignoring CARGO_TARGET_DIR and `build.target-dir` |
| D-WR-11 | warning | open | - | The C ABI creates an abstract `CompositionBrush` and never checks compositor ownership (WinUI fidelity) |
| D-IN-01 | info | open | - | `FRAME_REQUESTED` is written but never read |
| D-IN-02 | info | open | - | Struct components from C are cast with silent saturation or truncation |
| D-IN-03 | info | open | - | String length is returned as `i32` without an overflow check |
| D-IN-04 | info | open | - | Repository paths are baked into binaries at compile time |
| D-IN-05 | info | open | - | The Win32 thread timer is never killed and keeps firing every second when idle |
| D-IN-06 | info | open | - | Software present drops alpha after unpremultiplying |
| D-IN-07 | info | open | - | `image-diff --all` aborts on the first missing candidate and hides the other results |
| D-IN-08 | info | open | - | `--capture` encodes and writes a PNG on every frame in continuous mode |
| D-IN-09 | info | open | - | `hello`'s frame counter and the host's `next_frame_id` can drift |
| D-IN-10 | info | open | - | Already-defended-elsewhere: `RenderThread`'s "Held" submit path never runs from the host |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`. Set `deferred` by hand and put the reason in the Source cell.

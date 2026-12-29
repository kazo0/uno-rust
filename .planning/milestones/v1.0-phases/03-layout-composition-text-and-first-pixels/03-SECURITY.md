---
phase: "03"
slug: "layout-composition-text-and-first-pixels"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-17"
---

# Phase 03 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| nuget.org -> build/test machines | a native library downloaded at build time runs inside every test process | libSkiaSharp 4.159.0 archive |
| crates.io -> workspace | new pinned crates (D-15 set) enter the build | crate versions in Cargo.lock |
| local Uno checkout -> committed expected values | oracle output becomes the test contract | layout oracle JSON with uno_sha and font sha256 |
| safe Rust -> libSkiaSharp C API | every FFI call; a wrong lifetime or null is memory corruption | sk_* pointers, handles, buffers |
| class override callouts -> layout state | app/derived-class code runs inside Measure/Arrange | element sizes and desired sizes |
| image/font bytes -> native decoders | file contents parsed by Skia codecs and font parsers | image/font byte streams |
| app event handlers -> layout loop | handlers may re-dirty layout arbitrarily | invalidation requests |
| UI thread -> render thread | snapshot crosses threads; any shared mutable state is a data race | FrameSnapshot (Send) |
| foreign caller (C/C#) -> C ABI | untrusted handles, IDs and values cross here | raw pointers, handles, UTF-8 strings, values |
| URI strings (app/XAML data) -> package file access | a crafted URI could address files outside the app package | ms-appx URI strings |
| winit/glutin/softbuffer/Win32 callbacks -> Rust | FFI callbacks into host code | OS event data |
| golden PNG/JSON (committed) -> CI pass/fail | the comparison is the fidelity contract | golden PNGs and provenance sidecars |
| text strings (app data) -> segmentation and layout | arbitrary UTF-16, very long strings, pathological break opportunities | UTF-16 text, path markup, geometry data |
| element tree (app data) -> layout arithmetic | arbitrary definitions, spans, thickness, attached values and transforms | f32 values, GridLength, Thickness, transforms |
| app-authored constraints -> graph solver | cycles and dangling references are app data | RelativePanel constraint graph |
| app subclass callbacks -> render path | foreign code runs during tree entry | brush observer callbacks |
| package-relative paths -> host file reads | host joins paths to its root (headless and Win32 loaders) | PackagePath values |
| app/C ABI -> Grid definition collections and composition objects | callers mutate definitions, shapes, brushes and geometries in any order | C ABI calls |
| GL driver -> host | GL_SAMPLES and the pixel-format list come from the driver and are passed to Skia over the C ABI | GL config attributes, sample counts |
| package asset -> decoder | animated.gif is a committed repository fixture decoded by sk_codec (existing caps from 03-05) | committed fixture bytes |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-03-01 | Tampering | `tools/fetch-skia.ps1` download of libSkiaSharp | high | mitigate | `dotnet nuget verify --all` must pass before extraction; script throws otherwise; CI uses the same script | closed |
| T-03-02 | Tampering | `locate_library()` picking up a foreign libSkiaSharp | medium | mitigate | only `UNO_SKIA_LIB` or the verified cache path; the resolved path is printed by the fetch script | closed |
| T-03-SC (03-01) | Tampering | crates.io installs (fontique, winit, glutin, glutin-winit, softbuffer, raw-window-handle, harfrust, ICU4X, unicode-bidi) | high | mitigate | all OK in RESEARCH "Package Legitimacy Audit", approved as a set (D-15); exact `=` pins; Cargo.lock committed; skia-gate forbids a second Skia/shaper | closed |
| T-03-03 | Tampering | oracle JSON / golden PNG edited by hand to make a Rust test pass | medium | mitigate | byte-stable regeneration (`git diff --exit-code` after re-run), provenance fields (uno sha, fonts sha256) in every file, README rule | closed |
| T-03-04 | Repudiation | oracle run against a Uno checkout not at the pin | low | mitigate | oracle writes `uno_sha` from the checkout's HEAD; README requires `2644c82a6f` | closed |
| T-03-05 | Elevation of privilege | use-after-free / double unref of sk handles in `uno-gfx-skia` | high | mitigate | RAII wrapper per handle type with one `Drop`; unsafe only in `uno-gfx-skia` with `// SAFETY:` comments; null results checked (`nn` pattern from SPIKE-01) and turned into `GfxError` | closed |
| T-03-06 | Denial of service | huge recording bounds / target sizes from callers | low | mitigate | `create_software_target` rejects width/height of 0 or above 16384 with `GfxError` before calling Skia | closed |
| T-03-07 | Denial of service | re-entrant RefCell borrow panic when an override touches layout state | medium | mitigate | inputs copied out and borrows released before each `measure_override`/`arrange_override` call (ADR 0003); a test override that reads `desired_size()` of its own element inside the call | closed |
| T-03-08 | Tampering | NaN/inf sizes from overrides propagating into rounding and Skia | low | mitigate | non-finite passthrough tested; FrameworkElement clamps desired size to finite available per WinUI; Measure with NaN available is rejected like WinUI (debug assertion replaced by an error path) | open — below high threshold (non-blocking) |
| T-03-09 | Denial of service | decompression bomb (huge dimensions, many GIF frames) | high | mitigate | header-first size and frame-count caps (`MAX_IMAGE_PIXELS`, `MAX_GIF_FRAMES`) before allocation; `too_large` test | closed |
| T-03-10 | Tampering | malformed image/font triggering a native decoder bug | medium | mitigate | this phase decodes only app-package assets (`ms-appx:///`, plan 03-10) and committed fixtures; null/err returns from sk_codec/sk_typeface become `GfxError`; `invalid` test | closed |
| T-03-11 | Elevation of privilege | lifetime bugs in sk_image / sk_textblob wrappers | high | mitigate | RAII wrappers with single Drop, unsafe confined to uno-gfx-skia with SAFETY comments | closed |
| T-03-12 | Denial of service | infinite layout cycle from handlers | high | mitigate | 250-iteration budget returning `LayoutError::Cycle`; tracer tests for SizeChanged and LayoutUpdated | closed |
| T-03-13 | Denial of service | re-entrant update_layout recursion / borrow panic | medium | mitigate | in-update and on-stack guards; no borrow held across handler calls; `reentrant` test | closed |
| T-03-14 | Tampering | host-provided scale NaN/0 corrupting rounding | low | mitigate | non-finite or <= 0 scale rejected in `set_rasterization_scale` | closed |
| T-03-15 | Tampering | data race via a non-thread-safe object inside FrameSnapshot | high | mitigate | snapshot is plain data plus `Arc<dyn RenderRecord>` (Send + Sync, immutable); `snapshot_is_send` compile test; gate forbidding manual Send/Sync impls in this plan's acceptance | closed |
| T-03-16 | Denial of service | stack overflow on deep visual trees in commit/release | medium | mitigate | iterative traversal with an explicit stack in commit; `Owner::drain_owned` iterative release; 10,000-deep test in `tests/commit.rs` | closed |
| T-03-17 | Elevation of privilege | handle confusion: composition handle used as a DependencyObject (or the reverse) | high | mitigate | `HandleObject` match at every entry point, `UNO_ERR_TYPE_MISMATCH` on the wrong variant; cross-call tests | closed |
| T-03-18 | Denial of service | panic unwinding across `extern "C"` from a composition setter | high | mitigate | every export wrapped in the existing `guard` (catch_unwind -> `UNO_ERR_PANIC` + last error) | closed |
| T-03-19 | Tampering | ids.lock renumbering breaking the published contract | medium | mitigate | api-gen append-only allocation; acceptance check on removed lines in ids.lock | closed |
| T-03-20 | Denial of service | negative/NaN thickness, padding or Canvas.Left producing NaN rects | low | mitigate | Thickness/size validation already in `validate_set` (Phase 2); deflate clamps to >= 0 per WinUI; NaN Left/Top treated as 0 per WinUI; tests with NaN Left | open — below high threshold (non-blocking) |
| T-03-21 | Information disclosure | path traversal via `ms-appx:///` (`..`, `%2e%2e`, backslash, drive, UNC) | high | mitigate | percent-decode then reject any `..`/backslash/drive/UNC/other scheme; 10+ rejection tests; core hands only normalized relative paths to the host loader | closed |
| T-03-22 | Denial of service | decompression bomb through BitmapImage | high | mitigate | header-first caps from 03-05 surface as ImageFailed; `too_large` test | closed |
| T-03-23 | Denial of service | core blocking on file I/O | medium | mitigate | host loader contract; gate in acceptance forbidding fs calls in `uno-imaging/src` | closed |
| T-03-24 | Denial of service | panic unwinding across a Win32/winit FFI callback | high | mitigate | catch_unwind per frame on the render thread; winit callbacks only touch the thread-local core through `try_borrow_mut`; `replay_panic_is_reported` test | closed |
| T-03-25 | Tampering | GL/Skia GPU objects used from two threads | high | mitigate | GPU state is `!Send` and created on the render thread; only `FrameSnapshot` crosses (compile-time `snapshot_is_send`) | closed |
| T-03-26 | Denial of service | resize race between UI and render thread | medium | mitigate | size travels in the snapshot; only the render thread resizes; `resize_applies_on_render_thread` test | closed |
| T-03-27 | Tampering | goldens regenerated from the Rust candidate instead of Uno | medium | mitigate | goldens come only from `uno-capture` (sidecar `host: uno-headless`, `uno_sha`); `image-diff-policy.toml` frozen; reviewer checks sidecar provenance | closed |
| T-03-28 | Denial of service | headless `run_until_idle` never settling (perpetual timers / invalidation) | low | mitigate | loop bounded by a frame budget (e.g. 600 frames) returning `HostError::NotIdle`; layout cycles already end in `LayoutError::Cycle` | closed |
| T-03-29 | Denial of service | malformed font crashing the shaper/Skia | medium | mitigate | harfrust/read-fonts are safe Rust returning errors; Skia face creation null-checked in 03-05; ms-appx fonts only from the package | closed |
| T-03-30 | Tampering | unpaired surrogates producing out-of-range indices | low | mitigate | UTF-16 index contract with grapheme-boundary tests including an unpaired surrogate | closed |
| T-03-31 | Information disclosure | ms-appx font path traversal | high | mitigate | same resolver and rejection tests as images (03-10); `ms_appx_font` traversal test | closed |
| T-03-32 | Denial of service | unbounded shaped-run cache growth | medium | mitigate | bounded cache with eviction; `cache_bounded` test | closed |
| T-03-33 | Denial of service | quadratic re-shaping during trimming on long lines | low | accept | Uno's algorithm is ported as-is for fidelity; performance is measured in a later phase (Core Value: fidelity first, PROJECT.md) | closed — accepted risk |
| T-03-34 | Denial of service | huge Row/ColumnSpan or definition counts causing large allocations | low | mitigate | spans clamped to definition count (WinUI behaviour); per-cell arrays sized by children x definitions as in Grid.cpp | closed |
| T-03-35 | Denial of service | star weights NaN/inf / negative definitions | low | mitigate | GridLength validation from Phase 2 `validate_set`; WinUI's star normalization ported verbatim | closed |
| T-03-36 | Denial of service | deep Span nesting recursion when flattening inlines | low | mitigate | iterative flattening with an explicit stack; 10,000-deep Span test | closed |
| T-03-37 | Information disclosure | golden output depending on machine-installed fonts | low | mitigate | headless host installs committed fonts only; sidecar records font sha256; test asserts the source is committed | closed |
| T-03-38 | Denial of service | RelativePanel circular constraints hanging layout | medium | mitigate | RPGraph cycle detection ported; `circular` test completes | closed |
| T-03-39 | Denial of service | VSWG occupancy map growth with huge spans | low | mitigate | spans clamped per WinUI (MaximumRowsOrColumns / map bounds) | closed |
| T-03-40 | Denial of service | Viewbox scale of a zero-size child (division by zero -> inf transform) | low | mitigate | WinUI zero-size guard ported; test with a 0x0 child | closed |
| T-03-41 | Tampering | ScrollContentPresenter offsets NaN/negative | low | mitigate | clamp to [0, extent - viewport], NaN treated as 0 | closed |
| T-03-42 | Denial of service | singular / NaN matrices reaching Skia or TransformToVisual inversion | low | mitigate | non-invertible matrices handled as WinUI does (identity or failure result); NaN components rejected at property validation; test with ScaleX 0 | open — below high threshold (non-blocking) |
| T-03-43 | Denial of service | brush observer firing during its own owner's record (re-entrant borrow) | medium | mitigate | owner invalidation only sets a dirty flag; no borrow held across the observer call (ADR 0003); re-entrancy test changing a brush inside OnConnected | closed |
| T-03-44 | Denial of service | leaked observer keeping removed owners alive | low | mitigate | weak owner context; unregister on brush replace and on tree leave; live-object counter test | closed |
| T-03-45 | Tampering | ids.lock renumbering when adding RadialGradientBrush | medium | mitigate | api-gen append-only allocation; acceptance check on the new entry; `api-gen check` drift gate | closed |
| T-03-46 | Denial of service | huge or malformed path markup | low | mitigate | existing checked parser (Phase 2) returns errors; NaN/inf coordinates rejected before building Skia paths | closed |
| T-03-47 | Denial of service | dash arrays of zeros causing infinite dash loops | low | mitigate | all-zero or negative dash arrays treated as solid per WinUI; test | closed |
| T-03-48 | Information disclosure | headless loader joining an unnormalized path | high | mitigate | loader accepts only `PackagePath` values produced by the 03-10 resolver (no `..`), and additionally checks the joined path stays under the canonical root | closed |
| T-03-49 | Denial of service | GIF with thousands of tiny-duration frames forcing a timer storm | low | mitigate | frame cap (03-05) and minimum frame duration from Uno's GIF handling (03-10) | closed |
| T-03-50 | Information disclosure | Win32 loader reading outside the app directory | high | mitigate | only `PackagePath` from the 03-10 resolver; canonical-root containment check after join (same as headless 03-22) | closed |
| T-03-51 | Tampering | size budget raised silently to pass CI | medium | mitigate | recorded measurement + reason in commit body and toml comment; canary build must still fail | closed |
| T-03-52 | Denial of service | OS scale factor 0/NaN | low | mitigate | `set_rasterization_scale` rejects non-finite/<=0 (03-06) | closed |
| T-03-53 | Denial of service | itemize_and_shape bidi walker (unicode_text.rs) | high | mitigate | Root fix covers every BidiInfo paragraph; walker uses bidi_breaks.get with a terminal fallback so no input string can index out of bounds; regression tests with LF, non-ASCII and RTL | closed |
| T-03-54 | Tampering | oracle JSON generation | low | accept | Oracle produced by the committed layout-oracle tool against the pinned Uno checkout; JSON reviewed in the diff | closed — accepted risk |
| T-03-55 | Denial of service | grid.rs invalidate_definitions / grid_arrange | medium | mitigate | Unconditional measure invalidation removes the stuck-flag state in which the Grid silently arranges nothing; covered by the two regression tests | closed |
| T-03-56 | Tampering (stale pixels) | shape_visual.rs ShapeCollection dependency wiring | medium | mitigate | Dependency registered shape -> visual and removed on remove/clear; three damage.rs regression tests assert re-record and damage | closed |
| T-03-57 | Denial of service | composition_object.rs dependents list growth | low | mitigate | remove_dependent drops the entry and sweeps dead weak entries, so add/remove cycles do not grow the list | closed |
| T-03-58 | D | SkiaGlTarget::begin | medium | mitigate | Driver sample count clamped to Skia's reported max (and floored at 0) before gr_backendrendertarget_new_gl; a null surface stays a returned GfxError, never a panic across FFI | closed |
| T-03-SC (03-27) | Tampering | npm/pip/cargo installs | high | mitigate | No package installs in this plan; no new dependency (binding already present) | closed |
| T-03-59 | D | hello live scene GIF decode | low | accept | Committed fixture already decoded in uno-element/uno-gfx-skia tests; decoder caps from 03-05 unchanged | closed — accepted risk |
| T-03-SC (03-28) | Tampering | npm/pip/cargo installs | high | mitigate | No package installs; no new dependency | closed |
| T-03-60 | D | dev-profile override | low | accept | Affects only debug codegen of one crate; release/dist and the size budget are unchanged | closed — accepted risk |
| T-03-SC (03-29) | Tampering | npm/pip/cargo installs | high | mitigate | No package installs; Cargo.lock unchanged | closed |
| T-03-61 | Tampering | image-diff-policy-gl.toml | low | mitigate | Values derived by the fixed rule from the recorded 100%/150% GPU measurement; F capped at 0.001 (T=4/T=5 doubled fractions exceeded the cap, T=6 chosen: 0.000342 x 2 = 0.000683 -> F=0.0007); CPU policy and `--all` CI gate unchanged | closed |
| T-03-62 | D | load_policy via --policy | low | accept | Developer tool; malformed file is a reported error (exit 3) naming the file read; flat key=value reader only | closed — accepted risk |
| T-03-SC (03-30) | Tampering | npm/pip/cargo installs | high | mitigate | No package installs; Cargo.lock unchanged | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-01 | T-03-33 | Quadratic re-shaping during trimming on long lines: Uno algorithm ported as-is for fidelity; performance measured in a later phase (Core Value: fidelity first) | plan 03-14 disposition: accept | 2026-12-16 |
| AR-02 | T-03-54 | Oracle JSON produced by the committed layout-oracle tool against the pinned Uno checkout; JSON reviewed in the diff | plan 03-24 disposition: accept | 2026-12-16 |
| AR-03 | T-03-59 | Committed animated.gif fixture already decoded in uno-element/uno-gfx-skia tests; decoder caps from 03-05 unchanged | plan 03-28 disposition: accept | 2026-12-16 |
| AR-04 | T-03-60 | Dev-profile opt-level override affects only debug codegen of one crate; release/dist and the size budget are unchanged | plan 03-29 disposition: accept | 2026-12-16 |

*Accepted risks do not resurface in future audit runs.*

---

## Open Threats (below high threshold, non-blocking)

| Threat ID | Plan | Severity | Finding |
|-----------|------|----------|---------|
| T-03-08 | 03-04 | low | Mitigation expected but not found: a Measure with NaN available size is not rejected through an error path — `UIElement::measure` accepts any size and `measure_core` turns a non-finite size into infinity. Present: NaN pass-through test (`layout_round_non_finite_values_pass_through`) and NaN-to-min-size handling. |
| T-03-20 | 03-09 | low | Mitigation expected but not found: Thickness/Padding values are not checked for finiteness in `validate_set` (`validate_float_value` covers only Width/Height/Min/Max; `border_validate_set` checks only the child). Present: `deflate_rect` clamps to >= 0, NaN Canvas.Left/Top become 0, test `panels_canvas.rs`. |
| T-03-42 | 03-19 | low | Mitigation expected but not found: no test sets ScaleX 0 or a NaN transform value. Present: `transform_validate_set` rejects non-finite components and `invert_or_identity` returns identity for a singular matrix. |

*Only blocking open threats count toward threats_open; these three are below the high threshold (workflow.security_block_on = high).*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-17 | 64 | 61 | 3 | gsd-security-auditor (execute-phase verify:post, ASVS L1) |
| 2026-12-17 | 67 | 64 | 3 | execute-phase gap-closure 03-30 (verify:post, ASVS L1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-17

## Security Audit 2026-12-17

| Metric | Count |
|---|---|
| Threats found | 64 |
| Closed | 61 |
| Open | 3 |

## Security Audit 2026-12-17

| Metric | Count |
|---|---|
| Threats found | 67 |
| Closed | 64 |
| Open | 3 |

---
phase: 02-object-model-and-api-model
plan: "03"
subsystem: core-types
tags: [rust, winui-port, value-types, string-converters, geometry-path, uri, objm-06]

requires:
  - phase: 02-object-model-and-api-model
    plan: "01"
    provides: workspace fold, port-status tracker, stub-gate, tracking/ header format and dispositions
provides:
  - uno-types crate with WinUI value structs (Point, Size, Rect, Thickness, CornerRadius, Color, Matrix, FontWeight, GridLength, GridUnitType, Duration, KeyTime, ConvertError)
  - string converters thickness/grid_length/corner_radius/duration/key_time/color/matrix/font_weight/point/size/rect
  - KnownColors const sorted table (141 names, binary search, no startup init)
  - geometry path mini-language parser (parse_geometry -> PathData/PathFigure/PathSegment, FillRule)
  - Uri parse/combine (WinURI contract, RFC 3986 resolution, no dependency)
  - ported Uno tests + inventories for Given_GridLength, Given_Color, Given_Duration, Given_Matrix
  - deviation register entry tracking/deviations/02-03-converter-winui-differs.md
affects: [02-09, 02-12, 02-13, 02-15, 02-16, phase3-layout, phase6-xaml]

actuals:
  tokens: 28432   # chars/4 over the realized diff (113730 diff chars)
  tasks: 3
  commits: 3      # measured: git rev-list --count 806a35dea74858d9fc72602fcf8d4c9042fea24f..HEAD

tech-stack:
  added: []
  patterns:
    - "One upstream file -> one Rust module; shared WinUI StringConversions helpers stay pub(crate) in string_conversions.rs"
    - "Converters are pure Result<_, ConvertError> with byte-offset failures; no panics on any input"
    - "WinUI quirks replicated literally (FloatFromString prefix consumption, Power10 clamp, XGRIDLENGTH::Default()=1.0, ArrayFromString comma rules)"

key-files:
  created:
    - crates/uno-types/src/types.rs
    - crates/uno-types/src/string_conversions.rs
    - crates/uno-types/src/grid_length.rs
    - crates/uno-types/src/corner_radius.rs
    - crates/uno-types/src/duration.rs
    - crates/uno-types/src/key_time.rs
    - crates/uno-types/src/color_conversions.rs
    - crates/uno-types/src/known_colors.rs
    - crates/uno-types/src/matrix.rs
    - crates/uno-types/src/geometry.rs
    - crates/uno-types/src/uri.rs
    - crates/uno-types/tests/converters.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_Duration.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_Matrix.cs.json
    - tracking/deviations/02-03-converter-winui-differs.md
  modified:
    - crates/uno-types/src/lib.rs

key-decisions:
  - "uno-types stays dependency-free: Cargo.toml has no [dependencies]; Uri uses a hand-written RFC 3986 parse/combine instead of the url crate"
  - "types.rs carries no //! Port of: header (per plan: plain structs with no upstream file of their own); every other src file has one"
  - "GridLengthFromString/MatrixFromString/ColorFromString follow WinUI exactly, including prefix-only float consumption; GridLength::is_valid / CornerRadius::is_valid expose CGridLength::Validate / CCornerRadius::Validate separately"
  - "Duration and KeyTime display uses WinUI TimeSpanToString ([-]d.hh:mm:ss.fffffff); Uno's '00:00:24' differs and is recorded as n/a:winui-differs"
  - "Empty/whitespace input is ConvertError::Empty for Duration and KeyTime (WinUI's C++ leaves its out parameters untouched); parse_geometry('') is an empty path because WinUI accepts it"
  - "color_from_string covers KnownColors names and #RGB/#ARGB/#RRGGBB/#AARRGGBB; sc#/ContextColor/straight-integer forms are outside OBJM-06 and rejected (documented in color_conversions.rs)"
  - "parse_geometry is iterative, byte-indexed, and reports the byte offset of every failure; T-02-10 mitigated"
  - "Invariant ASCII parsing only: comma decimal separators are never accepted as decimal points (T-02-11)"

patterns-established:
  - "Converter modules: shared FloatFromString/ArrayFromString/TimeSpanFromString helpers in string_conversions.rs; per-type modules cite every upstream file they port"
  - "Ported Uno tests keep the snake_case name of the upstream method and are dispositioned in the captured inventory; disagreements go to tracking/deviations/<plan>-<slug>.md"

requirements-completed: [OBJM-06]

coverage:
  - id: D1
    description: "ThicknessFromString port with 1/2/4-value rule, FloatFromString/ArrayFromString helpers, tracer end to end"
    requirement: OBJM-06
    verification:
      - kind: unit
        ref: "crates/uno-types/tests/converters.rs#thickness_* (11 tests)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check exit 0; cargo xtask stub-gate exit 0"
        status: pass
    human_judgment: false
  - id: D2
    description: "GridLength, CornerRadius, Duration, KeyTime, Color (+KnownColors), Matrix, FontWeight, Point/Size/Rect converters; Given_GridLength/Given_Color/Given_Duration/Given_Matrix inventories dispositioned; WinUI-vs-Uno deviations recorded"
    requirement: OBJM-06
    verification:
      - kind: unit
        ref: "crates/uno-types/tests/converters.rs (port-status: color 3/4, duration 2/3, grid_length 2/2, matrix 2/4 ported and passing)"
        status: pass
      - kind: other
        ref: "tracking/upstream-tests/uno/.../*.json contain no undecided; tracking/deviations/02-03-converter-winui-differs.md records both disagreements"
        status: pass
    human_judgment: false
  - id: D3
    description: "parse_geometry path mini-language, Uri parse/combine, and no-panic corpus across every public converter"
    requirement: OBJM-06
    verification:
      - kind: unit
        ref: "crates/uno-types/tests/converters.rs#geometry_* (14 tests), uri_* (4 tests), no_panic_corpus_over_all_converters"
        status: pass
      - kind: other
        ref: "cargo clippy -p uno-types --all-targets -- -D warnings exit 0"
        status: pass
    human_judgment: false
  - id: D4
    description: "Every ported src file carries a //! Port of: header citing pinned WinUI/Uno files; tracker green"
    requirement: OBJM-06
    verification:
      - kind: other
        ref: "cargo xtask port-status --check exit 0 (rows for color_conversions, corner_radius, duration, geometry, grid_length, key_time, known_colors, matrix, string_conversions, uri)"
        status: pass
    human_judgment: false

duration: 16 min
started: 2026-12-16T04:12:00Z
completed: 2026-12-16T04:28:02Z
plan_head_before: 806a35dea74858d9fc72602fcf8d4c9042fea24f
plan_head_after: f67975f
commits: 3
status: complete
---

# Phase 2 Plan 3: WinUI value types and string converters Summary

**`uno-types` ports WinUI's OBJM-06 value structs and invariant string converters — Thickness, GridLength, CornerRadius, Duration, KeyTime, Color/KnownColors, Matrix, FontWeight, Point/Size/Rect, the path mini-language and WinURI — with ported Uno tests and a no-panic corpus, dependency-free.**

## Performance

- **Duration:** 16 min
- **Started:** 2026-12-16T04:12:00Z (approximate; first upstream read)
- **Completed:** 2026-12-16T04:28:02Z
- **Tasks:** 3/3
- **Files modified:** 18 (17 created, 1 modified)

## Accomplishments
- `types.rs` defines the OBJM-06 value structs and `ConvertError { offset, kind }`; every converter returns `Result<_, ConvertError>` and reports a byte offset on failure.
- `string_conversions.rs` ports `FloatFromString` (fast integer path, `Power10` clamp, `wcstod`-style fallback, opt-in `Infinity`/`NaN`), `NonSignedFromString`, `ArrayFromString`, `TimeSpanFromString`, `TimeSpanToString`, plus `ThicknessFromString`, Point/Size/Rect and FontWeight (named table + numeric).
- `grid_length.rs`, `corner_radius.rs`, `duration.rs`, `key_time.rs`, `color_conversions.rs`, `known_colors.rs` (141-name const sorted table, binary search), `matrix.rs` port the remaining converters; `Duration` carries WinUI/Uno add/subtract/compare/operator semantics.
- `geometry.rs` ports `CPathGeometry::ParseGeometry` iteratively (absolute segments, implicit lineto after M, relative commands, S/T reflection, arcs with non-signed radii and boolean flags, F fill rule, byte-offset errors); `uri.rs` ports the WinURI parse/combine contract (scheme/host/path/query/fragment, RFC 3986 resolution).
- Uno tests ported and dispositioned: `Given_GridLength` 2/2, `Given_Color` 3/4, `Given_Duration` 2/3, `Given_Matrix` 2/4 ported; the DataRow-heavy Uno methods (`When_String`, `When_ParsingHexColors`, `When_Adding/Subtracting/Comparing_Durations`) are also ported as Rust tests even though the tracker's 6-line capture window omits them from the inventories.
- Two WinUI-vs-Uno disagreements recorded in `tracking/deviations/02-03-converter-winui-differs.md` (GridLength `"42,5"`, Duration/KeyTime ToString format).

## Task Commits

1. **Task 1: Tracer — ThicknessFromString** - `81c9484` (feat)
2. **Task 2: Value-type converters with Uno tests** - `8c10cda` (feat)
3. **Task 3: Path geometry parser and WinURI** - `f67975f` (feat)

**Plan metadata:** SUMMARY.md committed separately as `docs(02-03): complete plan` (see git log).

## Files Created/Modified
- `crates/uno-types/src/types.rs` - value structs + `ConvertError`/`ConvertErrorKind`
- `crates/uno-types/src/string_conversions.rs` - FloatFromString, NonSignedFromString, ArrayFromString, TimeSpanFromString/ToString, Thickness/Point/Size/Rect/FontWeight
- `crates/uno-types/src/grid_length.rs` - GridLengthFromString, `GridLength::{AUTO, from_pixels, from_value_and_type, is_valid}`
- `crates/uno-types/src/corner_radius.rs` - CornerRadiusFromString, `is_valid`
- `crates/uno-types/src/duration.rs` - DurationFromString, add/subtract/compare/PartialOrd/Display
- `crates/uno-types/src/key_time.rs` - KeyTimeFromString, Display
- `crates/uno-types/src/color_conversions.rs` - color_from_string, Color Display/`to_hex_string`
- `crates/uno-types/src/known_colors.rs` - 141-entry const table + `lookup_known_color`
- `crates/uno-types/src/matrix.rs` - matrix_from_string, `Matrix::IDENTITY`, Display
- `crates/uno-types/src/geometry.rs` - `parse_geometry`, PathData/PathFigure/PathSegment/FillRule
- `crates/uno-types/src/uri.rs` - `Uri::{parse, combine}` + accessors + Display
- `crates/uno-types/src/lib.rs` - modules and public re-exports
- `crates/uno-types/tests/converters.rs` - 51 integration tests (tracer, ported Uno tests, behaviour, geometry, uri, no-panic corpus)
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/{Animations/Given_Duration,Windows_UI/Given_Color,Windows_UI_XAML_Controls/GridTests/Given_GridLength,Windows_UI_Xaml_Media/Given_Matrix}.cs.json` - captured inventories, no `undecided`
- `tracking/deviations/02-03-converter-winui-differs.md` - two behaviour deviations

## Decisions Made
- No dependencies: `uno-types/Cargo.toml` has no `[dependencies]`; `Uri` is hand-written.
- `types.rs` has no `//! Port of:` header (plan's context note: plain structs with no upstream file of their own); all other `src` files carry one and appear in the tracker.
- WinUI's converter quirks kept literally (prefix-only float consumption in GridLength/Matrix, `XGRIDLENGTH::Default() = 1.0`, ArrayFromString comma rules, `Identity` exact-token check). Validation is separate (`GridLength::is_valid`, `CornerRadius::is_valid`), matching `CGridLength::Validate` / `CCornerRadius::Validate`.
- `color_from_string` implements the must-have forms (KnownColors names, `#RGB`, `#ARGB`, `#RRGGBB`, `#AARRGGBB`); `sc#`, `ContextColor` and straight-integer forms are out of OBJM-06 scope and return `ConvertError` (documented in the module doc). Unlike WinUI's hex branch (which ignores trailing characters), trailing non-hex text is rejected so bad hex is an error.
- `Duration`/`KeyTime` reject empty input with `ConvertErrorKind::Empty`; `parse_geometry("")` returns an empty path because WinUI's parser accepts it.

## Deviations from Plan

### Plan-specified behaviour
- Both WinUI-vs-Uno converter disagreements were resolved in WinUI's favour and recorded in `tracking/deviations/02-03-converter-winui-differs.md`, as the plan directs; `When_Duration_Is_TimeSpan` is `n/a:winui-differs`, and the `When_String` `"42,5"` DataRow is covered by a WinUI-behaviour Rust test.

### Notes / process
- **Task-level TDD:** tests were written and observed failing before each implementation (Tasks 2 and 3), but committed together with the implementation in the single `feat(uno-types)` commit the plan specifies rather than as a separate non-compiling RED commit. This plan is `type: execute` (not `type: tdd`), so no TDD gate record applies (same precedent as 02-01).
- **Inventory capture window:** `tools/xtask` `extract_csharp_tests` looks only 6 lines past `[TestMethod]` for the method name, so Uno methods with many `[DataRow]` attributes are absent from the captured inventories (13 of the 18 plan-listed methods are captured; all 13 are dispositioned). `tools/xtask` was not in this plan's `files_modified` and was not modified; the uncaptured methods were still ported as Rust tests with their snake_case names.
- **sc#/ContextColor color forms** not ported (outside the plan's must-have list); no stubs or `todo!()` left.

## Issues Encountered
- Initial `parse_geometry` repeat-command path did not set up `c_numeric` for a repeated command, causing a loop on adjacent numeric tokens; fixed during Task 3 and covered by the no-panic corpus and `geometry_implicit_lineto_after_move` / `geometry_adjacent_commands_without_whitespace`.
- Clippy `inherent_to_string_shadow_display` on `Uri::to_string`: resolved by implementing only `Display` (`.to_string()` still works via `ToString`).

## User Setup Required
None.

## Next Phase Readiness
- `uno-types` is ready for `uno-props` (SolidColorBrush from `color_from_string`, value structs in `Value`), layout (Phase 3) and the XAML loader (Phase 6).
- Ported-file headers are present for every upstream port; `port-status --check`, `stub-gate`, clippy `-D warnings` and all 55 `uno-types` tests pass locally.

---

## Self-Check: PASSED

- Created files verified on disk: `crates/uno-types/src/{types,string_conversions,grid_length,corner_radius,duration,key_time,color_conversions,known_colors,matrix,geometry,uri}.rs`, `crates/uno-types/tests/converters.rs`, four inventory JSONs, `tracking/deviations/02-03-converter-winui-differs.md`.
- Commits verified as ancestors of HEAD: `81c9484`, `8c10cda`, `f67975f`.
- Verification: `cargo test -p uno-types` (4 unit + 51 integration passed), `cargo clippy -p uno-types --all-targets -- -D warnings` exit 0, `cargo xtask stub-gate` exit 0, `cargo xtask port-status --check` exit 0.

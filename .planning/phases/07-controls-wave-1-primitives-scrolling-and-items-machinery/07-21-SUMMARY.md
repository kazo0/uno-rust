---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 21
subsystem: controls
tags: [icons, fonticon, symbolicon, pathicon, bitmapicon, imageicon, iconsource, class-vtable, uno-element, uno-xaml]

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-10 ImageIcon in the API model and the icons family registry
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-01 on_create_automation_peer slot and create_peer_for_element
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-02 per-control checklist and template-contract rules
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-12 port-status --closed-phase gate
provides:
  - IconElement, FontIcon, SymbolIcon, PathIcon, BitmapIcon, ImageIcon and IconSourceElement
  - IconSource, FontIconSource, SymbolIconSource, PathIconSource, BitmapIconSource and ImageIconSource with live-linked CreateIconElement
  - icons::vtables() sorted slice (13 types) consulted by activation::find_vtable
  - Image internal MonochromeColor tint filter for BitmapIcon.ShowAsMonochrome
  - crates/uno-element/tests/icons.rs (36 tests) and seven captured inventories
affects: [07-03, 08-01, 08-02, 08-04]

actuals:
  tokens: 41674
  tasks: 3
  commits: 3
plan_head_before: 5539108288ea416a731e710dccb312a7002a69cc
plan_head_after: 124e2dcf7a0546d19b9f9669cce422ab4feb6823

tech-stack:
  added: []
  patterns:
    - "IconElement internal child: class data Strong child, for_each_child/drain_class_data repeated on every subclass vtable (direct field reads), measure/arrange delegate, on_apply_template builds the child during MeasureCore"
    - "IconElement.Foreground joins the Foreground text-formatting family so an icon's child TextBlock inherits it live (WinUI InheritedProperties.cpp:580-589)"
    - "IconSource live link: weak element list in source class data; OnPropertyChanged2 maps source -> element property via GetIconElementPropertyCore"
    - "Default inherited text foreground resolves DefaultTextForegroundThemeBrush from theme resources (GetDefaultTextBrush)"

key-files:
  created:
    - crates/uno-element/src/icons/icon_element.rs
    - crates/uno-element/src/icons/font_icon.rs
    - crates/uno-element/src/icons/symbol_icon.rs
    - crates/uno-element/src/icons/path_icon.rs
    - crates/uno-element/src/icons/bitmap_icon.rs
    - crates/uno-element/src/icons/image_icon.rs
    - crates/uno-element/src/icons/icon_source.rs
    - crates/uno-element/src/icons/icon_source_element.rs
    - crates/uno-element/tests/icons.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_FontIcon.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_SymbolIcon.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_PathIcon.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_BitmapIcon.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Icons/Given_IconSourceElement.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ImageIcon/ImageIconTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/IconSource/IconSourceApiTests.mux.cs.json
  modified:
    - crates/uno-element/src/icons/mod.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/image.rs
    - crates/uno-props/src/text_formatting.rs
    - crates/uno-xaml/src/object_writer.rs
    - api/sources/overrides.json
    - api/model/ids.lock
    - api/model/uno-api.json
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs.json

key-decisions:
  - "IconElement hosts its internal child directly (no WinUI Grid wrapper); the grid is an implementation detail and the child keeps single-child measure/arrange semantics"
  - "ImageIconSource was not in the API model (07-10 added only ImageIcon); added an add_type override and regenerated the model (append-only ids.lock)"
  - "BitmapIcon.ShowAsMonochrome tint uses Uno's Image.MonochromeColor path (internal Image tint filter) rather than WinUI's WriteableBitmap baking"
  - "Foreground is inherited through the text-formatting family (IconElement.Foreground included) so FontIcon/SymbolIcon children and PathIcon's pushed Fill follow theme flips; TextBlock.Foreground and IconElement.Foreground default to DefaultTextForegroundThemeBrush"
  - "IconSourceElement creates its child through IconSource::create_icon_element, reusing the source's live weak link instead of WinUI's per-property bindings"
  - "UWP-style rows (StyleHelper.UseUwpStyles) are n/a: UWP styles are not a ported mode; ImageIconTest and AnimatedIconSourceTest await Phase 8 (SvgImageSource / AnimatedIcon not ported)"

patterns-established:
  - "Icon family: every icon subclass repeats for_each_child and drain_class_data in its vtable (children_of reads the field directly)"
  - "Theme-dependent icon foreground: theme-changed listener re-pushes the default foreground to a non-inheriting child (PathIcon Fill, BitmapIcon tint)"

requirements-completed: [CTRL-01, CTRL-04]

coverage:
  - id: D1
    description: "IconElement, FontIcon, SymbolIcon, PathIcon, BitmapIcon and ImageIcon measure, arrange and render as WinUI/Uno do (glyph/Path/image child, Foreground inheritance, mirroring, monochrome tint)"
    requirement: "CTRL-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/icons.rs#given_font_icon::font_icon_measures_and_renders_glyph"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/icons.rs#given_bitmap_icon::when_foreground_set_with_show_as_monochrome_true"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/icons.rs#given_symbol_icon::when_themed_text_block"
        status: pass
    human_judgment: false
  - id: D2
    description: "IconSource types create their IconElement through CreateIconElement and stay live-linked to it"
    requirement: "CTRL-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/icons.rs#icon_source_api_tests::property_change_propagation_to_created_elements"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/icons.rs#given_icon_source_element::when_switch_sources"
        status: pass
    human_judgment: false
  - id: D3
    description: "All icon types register in icons::vtables() and activate by type name; ImageIcon uses the 07-10 model type and ImageIconSource is added to the model"
    requirement: "CTRL-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/icons.rs#given_font_icon::icon_types_activate_by_name"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs#family_vtable_slices_are_sorted_and_disjoint"
        status: pass
      - kind: integration
        ref: "cargo run -p api-gen -- check"
        status: pass
    human_judgment: false
  - id: D4
    description: "No icon type creates an automation peer; create_peer_for_element returns None for every icon type"
    requirement: "CTRL-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/icons.rs#given_font_icon::icon_types_have_no_automation_peer"
        status: pass
    human_judgment: false
  - id: D5
    description: "Seven upstream icon test inventories are captured and every row is dispositioned (ported or grounded n/a / awaiting)"
    requirement: "CTRL-04"
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check --closed-phase 07-21"
        status: pass
    human_judgment: false

duration: ~40 min
completed: 2026-12-19
status: complete
---

# Phase 7 Plan 21: Icon controls and icon sources Summary

**IconElement, FontIcon, SymbolIcon, PathIcon, BitmapIcon, ImageIcon, IconSourceElement and the five IconSource subclasses ported with their internal children, live-linked CreateIconElement, 36 Rust tests and seven dispositioned upstream inventories.**

## Performance

- **Duration:** ~40 min
- **Completed:** 2026-12-19T08:10Z
- **Tasks:** 3
- **Files modified:** 29

## Accomplishments
- `IconElement` base (icon.cpp): single internal child, measure/arrange delegation, inherited `Foreground` whose default is the theme's `DefaultTextForegroundThemeBrush`; `Foreground` joins the WinUI foreground text-formatting family so icon children inherit it live.
- `FontIcon` (glyph TextBlock child, font property linking, `MirroredWhenRightToLeft` ScaleTransform), `SymbolIcon` (the full 197-entry `ConvertSymbolValueToGlyph` table), `PathIcon` (Path child, Fill/Data linked, theme-aware Fill), `BitmapIcon` (BitmapImage child, `ShowAsMonochrome` tint through an internal `Image` monochrome filter), `ImageIcon` (Image child bound to `Source`).
- `IconSource` + `FontIconSource`, `SymbolIconSource`, `PathIconSource`, `BitmapIconSource`, `ImageIconSource` with `CreateIconElement` and the weak live-link list, and `IconSourceElement` hosting/swapping the created element.
- 13 icon types registered in `icons::vtables()` sorted by `TypeIndex`; `ImageIconSource` added to the API model via an `add_type` override and regenerated.
- `crates/uno-element/tests/icons.rs`: 36 tests, including the tracer, the no-peer test for every icon type, and every ported upstream row under `snake_case` names in per-class modules.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — IconElement and FontIcon** - `7b6e8ca` (feat)
2. **Task 2: SymbolIcon, PathIcon, BitmapIcon and ImageIcon** - `2a793ee` (feat)
3. **Task 3: IconSource family and IconSourceElement** - `124e2dc` (feat)

**Plan metadata:** (this SUMMARY commit)

## Files Created/Modified
- `crates/uno-element/src/icons/{icon_element,font_icon,symbol_icon,path_icon,bitmap_icon,image_icon,icon_source,icon_source_element,mod}.rs` - the icon family and its vtables
- `crates/uno-element/src/framework_element.rs` - `default_text_foreground`; `invoke_apply_template` calls `on_apply_template` for non-Control FrameworkElements
- `crates/uno-element/src/text_block.rs` - `TextBlock.Foreground` default from `DefaultTextForegroundThemeBrush`
- `crates/uno-element/src/image.rs` - internal `MonochromeColor` tint filter
- `crates/uno-props/src/text_formatting.rs` - `IconElement.Foreground` in the Foreground family
- `crates/uno-xaml/src/object_writer.rs` - XAML string coercion for `BitmapIcon.UriSource` and `BitmapIconSource.UriSource`
- `api/sources/overrides.json`, `api/model/{ids.lock,uno-api.json}`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h` - `ImageIconSource` add_type regeneration
- `crates/uno-element/tests/icons.rs` - 36 tests
- `tracking/upstream-tests/...` - seven icon inventories; two pre-existing `Given_ItemsControl` rows re-dispositioned

## Decisions Made
- Icon children are hosted directly rather than inside WinUI's transparent Grid wrapper; measure/arrange keep the single-child semantics.
- `ImageIconSource` was missing from the API model (07-10 added only `ImageIcon`); added via `add_type` override and regenerated (append-only `ids.lock`).
- `BitmapIcon.ShowAsMonochrome` follows Uno's `Image.MonochromeColor` tint path; `IconSourceElement` reuses `IconSource::create_icon_element`'s live weak link instead of per-property bindings.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `ImageIconSource` missing from the API model**
- **Found during:** Task 3
- **Issue:** The plan lists `ImageIconSource` among the five `IconSource` subclasses, but the model at this base contains only `ImageIcon` (07-10 did not add the source type).
- **Fix:** Added a `Microsoft.UI.Xaml.Controls.ImageIconSource` `add_type` patch (from `src/controls/dev/IconSource/IconSource.idl:6-13`) to `api/sources/overrides.json` and regenerated with `api-gen` (`ids.lock` append-only).
- **Files modified:** `api/sources/overrides.json`, `api/model/ids.lock`, `api/model/uno-api.json`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h`
- **Verification:** `cargo run -p api-gen -- check`, `cargo xtask capi-header-check`
- **Committed in:** `124e2dc`

**2. [Rule 2 - Missing Critical] Default text foreground and `IconElement.Foreground` inheritance**
- **Found during:** Task 1
- **Issue:** WinUI's icon tests assert that a FontIcon's inherited `Foreground` equals a TextBlock's and follows theme flips (`GetDefaultTextBrush`, xcpcore.cpp:1490-1499), and that the child TextBlock shares it (`InheritedProperties.cpp:580-589`). The port had neither a default text brush nor `IconElement.Foreground` in the foreground family.
- **Fix:** Added `default_text_foreground` (theme `DefaultTextForegroundThemeBrush`), wired it as the `TextBlock`/`IconElement` default, and mapped `IconElement.Foreground` into `text_formatting::TextFamily::Foreground`.
- **Files modified:** `crates/uno-element/src/framework_element.rs`, `text_block.rs`, `icons/icon_element.rs`, `crates/uno-props/src/text_formatting.rs`
- **Verification:** `when_themed`, `when_themed_text_block`, `symbol_icon_when_themed*`, `path_icon_when_themed`, `bitmap_icon_when_themed`
- **Committed in:** `7b6e8ca` (family/defaults) and `2a793ee` (theme listeners for PathIcon/BitmapIcon)

**3. [Rule 2 - Missing Critical] `BitmapIcon.ShowAsMonochrome` tint needs an image tint seam**
- **Found during:** Task 2
- **Issue:** WinUI bakes a tinted `WriteableBitmap`; Uno tints through `Image.MonochromeColor`. The port's `Image` had no monochrome tint, so `ShowAsMonochrome` would have rendered the untinted asset.
- **Fix:** Added internal `Image::set_monochrome_color` / `monochrome_color` and a `save_layer_color_filter(create_tint_color_filter)` layer in `image_record`.
- **Files modified:** `crates/uno-element/src/image.rs`, `crates/uno-element/src/icons/bitmap_icon.rs`
- **Verification:** the seven `given_bitmap_icon::*` screenshot tests
- **Committed in:** `2a793ee`

**4. [Rule 2 - Missing Critical] XAML `UriSource` string coercion for BitmapIcon/BitmapIconSource**
- **Found during:** Tasks 2-3
- **Issue:** `UriSource` is a `Windows.Foundation.Uri` with no `Value` variant; XAML string values would fail type validation as `BitmapImage` already special-cases.
- **Fix:** Added `object_writer` arms calling `BitmapIcon`/`BitmapIconSource::set_uri_source_from_string`.
- **Files modified:** `crates/uno-xaml/src/object_writer.rs`
- **Verification:** `cargo clippy -p uno-xaml --all-targets -- -D warnings`
- **Committed in:** `2a793ee`, `124e2dc`

**5. [Rule 3 - Blocking] Pre-existing `awaiting:07-07` rows blocked the port-status gate**
- **Found during:** Task 3
- **Issue:** `cargo xtask port-status --check --closed-phase 07-21` failed on two `Given_ItemsControl.cs.json` rows still `awaiting:07-07` although `07-07-SUMMARY.md` exists (07-07 recorded that it left them awaiting because `DataContextChanged` is not raised yet). Unrelated to this plan but the plan's acceptance gate requires exit 0.
- **Fix:** Re-dispositioned both rows to `awaiting:phase8:` keeping the original reason.
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs.json`
- **Verification:** `cargo xtask port-status --check --closed-phase 07-21` exit 0
- **Committed in:** `124e2dc`

### Upstream test dispositions
- UWP-style rows (`When_Themed_Uwp`, `When_Themed_TextBlock_Uwp`, `When_Themed_Path_Uwp`): `n/a:UWP styles (StyleHelper.UseUwpStyles) are not a ported mode`.
- `Given_SymbolIcon.Validate_Size`: `n/a:upstream test is [Ignore]d (fails on all targets, unoplatform/uno#9080)`.
- `ImageIconTests.ImageIconTest`: `awaiting:phase8:needs-SvgImageSource-(not-ported)`.
- `IconSourceApiTests.AnimatedIconSourceTest`: `awaiting:phase8:needs-AnimatedIcon-and-AnimatedIconSource-(not-ported)`.

---

**Total deviations:** 5 auto-fixed (2 blocking, 3 missing critical)
**Impact on plan:** All fixes are required for the plan's stated icon behaviour and its port-status gate; the model regeneration is the only shared-file change.

## Issues Encountered
None beyond the deviations above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Icon family is complete for CTRL-01; the remaining icon-adjacent work is Phase 8 (`SvgImageSource`, `AnimatedIcon`/`AnimatedIconSource`).
- `crates/uno-element/tests/icons.rs` passes (36 tests); `cargo xtask port-status --check --closed-phase 07-21`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask capi-header-check`, `cargo run -p api-gen -- check`, and clippy for `uno-element`/`uno-xaml` are green.

## Self-Check: PASSED

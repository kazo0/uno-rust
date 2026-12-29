---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 52
subsystem: property-system
tags: [value-buffer, grid-length, brush, key-spline, xaml, animation, fluent]

requires:
  - phase: 08-38
    provides: "golden hand-off A2/A3/A4 (Slider rows, ProgressBar track, KeySpline)"
  - phase: 08-39
    provides: "golden hand-off H6 (AutoSuggestBox query column)"
  - phase: 08-42
    provides: "golden hand-off T3 (ToggleSwitch rows)"
provides:
  - "uno-props value_buffer.rs: port of ValueBuffer::RepackageValue (Double -> GridLength, Color -> SolidColorBrush) on every set path"
  - "KeySpline::from_string and Converter::KeySpline (CKeySpline::Create from a string)"
  - "Visual-state key frames take the templated parent at template apply (RelativeSource TemplatedParent bindings in key frames resolve)"
  - "RenderTransform objects are parented to their element (independent transform animations run)"
affects: [08-49, 08-58, catalog goldens rangeprogress/toggles/dropdowns]

actuals:
  tokens: 9478
  tasks: 3
  commits: 3
plan_head_before: ea0a738289dd88879f5102690aebe6e649292c80
plan_head_after: bbc7d00ba3c2fec5a763937849f7c829a2c539ec

tech-stack:
  added: []
  patterns:
    - "Value repackaging happens once in the property system before validate_for_set; callers never convert kinds themselves"

key-files:
  created:
    - crates/uno-props/src/value_buffer.rs
    - crates/uno-props/tests/value_buffer.rs
  modified:
    - crates/uno-props/src/lib.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-anim/src/key_spline.rs
    - crates/uno-anim/src/key_frame_collection.rs
    - crates/uno-types/src/string_conversions.rs
    - crates/uno-types/src/lib.rs
    - crates/uno-xaml/src/type_registry.rs
    - crates/uno-xaml/tests/loader.rs
    - crates/uno-xaml/tests/markup_extensions.rs
    - crates/uno-element/src/framework_template.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-theme-fluent/tests/range_fluent.rs
    - crates/uno-theme-fluent/tests/text_input_fluent.rs
    - apps/catalog/tests/catalog_a11y.rs

key-decisions:
  - "Color -> Brush repackaging applies only to properties typed Brush or SolidColorBrush: WinUI calls the property type's core constructor, and only CBrush/CSolidColorBrush accept a Color (a gradient brush constructor fails, so the mismatch stays TypeMismatch)"
  - "NaN -> Auto stores GridLength::AUTO (value 1) rather than WinUI's NaN value, so the stored GridLength stays comparable and change detection does not fire on every write"
  - "Visual-state key frames are marked as template members at template apply (only the key frames; storyboards and timelines keep taking their templated parent in start_storyboard, because marking them early stalled the CommandBar close transition)"
  - "A RenderTransform takes its element as parent at the first visual sync (WinUI AddParent on SetValue); one parent per object, so a shared transform keeps its first element"

requirements-completed: [CTRL-02]

coverage:
  - id: D1
    description: "Double into a GridLength property is a Pixel length (NaN -> Auto) and Color into a Brush property is a SolidColorBrush on every set path; other mismatches still fail"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-props/tests/value_buffer.rs#double_into_grid_length_is_pixel"
        status: pass
      - kind: unit
        ref: "crates/uno-props/tests/value_buffer.rs#nan_double_into_grid_length_is_auto"
        status: pass
      - kind: unit
        ref: "crates/uno-props/tests/value_buffer.rs#color_into_brush_property_is_solid_color_brush"
        status: pass
      - kind: unit
        ref: "crates/uno-props/tests/value_buffer.rs#string_into_grid_length_is_still_rejected"
        status: pass
    human_judgment: false
  - id: D2
    description: "Fluent Slider HorizontalTemplate rows 14/4/14 with a 4 px value fill; Fluent ProgressBar draws its 1 px track"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/range_fluent.rs#fluent_slider_template_rows_are_14_4_14"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/range_fluent.rs#fluent_progress_bar_draws_track_line"
        status: pass
    human_judgment: false
  - id: D3
    description: "KeySpline loads from XAML strings; the indeterminate ProgressBar storyboard keeps its key frames and starts at ContainerAnimationStartPosition"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/loader.rs#key_spline_parses_control_points"
        status: pass
      - kind: unit
        ref: "crates/uno-xaml/tests/loader.rs#key_spline_space_separated_pairs"
        status: pass
      - kind: unit
        ref: "crates/uno-xaml/tests/loader.rs#key_spline_malformed_is_load_error"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/range_fluent.rs#fluent_indeterminate_progress_bar_storyboard_has_children"
        status: pass
    human_judgment: false
  - id: D4
    description: "ThemeResource/StaticResource x:Double fills a ColumnDefinition Width; the AutoSuggestBox QueryButton sits against the 4 px right column; one Color->Brush path outside theme_resource.rs"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/markup_extensions.rs#theme_resource_double_sets_column_width_pixels"
        status: pass
      - kind: unit
        ref: "crates/uno-xaml/tests/markup_extensions.rs#static_resource_double_sets_column_width_pixels"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/text_input_fluent.rs#auto_suggest_box_query_button_at_right_edge"
        status: pass
      - kind: integration
        ref: "cargo test -p catalog --test goldens_catalog"
        status: pass
    human_judgment: false

duration: 2h 10m
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 52: ValueBuffer repackaging and KeySpline converter Summary

**WinUI `ValueBuffer::RepackageValue` ported into the property system (a number fills a GridLength, a Color fills a Brush, on every set path), plus a KeySpline string converter, so the Fluent Slider rows, ProgressBar track and indeterminate bar, ToggleSwitch rows and AutoSuggestBox query column lay out as in WinUI.**

## Performance

- **Duration:** about 2h 10m
- **Started:** 2026-12-20T16:50Z
- **Completed:** 2026-12-20T19:00Z
- **Tasks:** 3
- **Files modified:** 16 (2 created)

## Accomplishments

- `crates/uno-props/src/value_buffer.rs` ports the two `RepackageValue` branches that markup reaches: `RepackageValue_Double` (double into GridLength is Pixel, NaN is Auto) and `RepackageValue_DynamicToObject` for `valueColor` (Color into a Brush/SolidColorBrush property is a new SolidColorBrush). `property_system.rs` runs it before `validate_for_set` in `check_writable` (local and style levels), `set_value_internal`, `set_animated_value` and `set_coerced_value`, so Style setters, ThemeResource, StaticResource and storyboards share one path. Int, string and bool into GridLength still fail with TypeMismatch, as WinUI's `RepackageValue_Int`/`_String` do.
- `KeySpline::from_string` ports `CKeySpline::Create` / `InitFromString` (core/animation/KeySpline.cpp:9-88): four numbers separated by whitespace and/or a comma, nothing left over, control points in [0, 1]. `type_registry.rs` has a `Converter::KeySpline`.
- The Fluent indeterminate ProgressBar now animates from `ContainerAnimationStartPosition` (-160 for a 400 px bar). This needed two further fixes beyond the converter (see Deviations).
- The key-frame copy of the Color->Brush conversion is gone. `key_frame_collection.rs` keeps only the rule that reuses the brush already in effect when its colour matches. The `theme_resource.rs` copy is left for 08-58 as planned.

## Task Commits

1. **Task 1: ValueBuffer repackaging (tracer)** - `b11ee60` (fix)
2. **Task 2: KeySpline string converter; indeterminate ProgressBar storyboard** - `40268ba` (fix)
3. **Task 3: numeric resources fill GridLength columns; one Color->Brush path** - `bbc7d00` (fix)

## Hand-off lines closed

08-49 uses this table to stamp the hand-off files. This plan did not edit them.

| Hand-off file | Line id | Commit |
|---|---|---|
| 08-38-golden-handoff.md | A2 (Double into GridLength: Slider rows 14/4/14, 4 px value fill) | b11ee60 |
| 08-38-golden-handoff.md | A3 (Color into Brush: ProgressBar track line, HighContrast indicators) | b11ee60 |
| 08-38-golden-handoff.md | A4 (KeySpline converter; indeterminate indicator at ContainerAnimationStartPosition) | 40268ba |
| 08-42-golden-handoff.md | T3 (ToggleSwitch Pre/PostContentMargin rows) | b11ee60 |
| 08-39-golden-handoff.md | H6, column part (AutoSuggestBoxRightButtonMargin column is 4 px; QueryButton at the right) | b11ee60 (verified by bbc7d00) |

Not closed: the A4 note about `RepositionThemeAnimation`/`FadeInThemeAnimation` transitions still failing with "Children: InvalidArgument" (themeresources.xaml:22498, :22503, :22518). That is not a converter problem (the KeySpline converter did not change it). Per the hand-off it has no effect on a settled capture. It is recorded here and left open. The H6 half about `HelperButtonThemePadding` belongs to 08-58.

## Per-pair golden figures

`cargo xtask image-diff target/golden-candidates/<pair>.png tests/golden/<pair>.png` after `cargo test -p catalog --test goldens_catalog`. The hand-off figure is the value in the hand-off file.

| Pair | Hand-off | Now | Result |
|---|---|---|---|
| catalog-rangeprogress-dark-ts100-100 | 1.3826% | 0.6578% | lower |
| catalog-rangeprogress-dark-ts100-pointerover-100 | 1.3836% | 0.7166% | lower |
| catalog-rangeprogress-highcontrast-ts100-100 | 1.7186% | 0.2394% | lower |
| catalog-rangeprogress-highcontrast-ts100-pointerover-100 | 1.7267% | 0.3045% | lower |
| catalog-rangeprogress-light-ts100-100 | 1.3560% | 0.6312% | lower |
| catalog-rangeprogress-light-ts100-pointerover-100 | 1.3564% | 0.6886% | lower |
| catalog-rangeprogress-light-ts150-100 | 1.4327% | 0.7079% | lower |
| catalog-toggles-light-ts100-100 | 1.0890% | 0.8995% | lower |
| catalog-toggles-light-ts100-checked-100 | 1.0906% | 0.9026% | lower |
| catalog-toggles-light-ts150-100 | 1.0956% | 0.9878% | lower |
| catalog-toggles-dark-ts100-100 | 1.1564% | 0.9755% | lower |
| catalog-toggles-dark-ts100-checked-100 | 1.1590% | 0.9806% | lower |
| catalog-toggles-highcontrast-ts100-100 | 0.6166% | 0.3064% | lower |
| catalog-toggles-highcontrast-ts100-checked-100 | 0.6590% | 0.3493% | lower |
| catalog-dropdowns-dark-ts100-100 | 0.1409% | 0.1397% | lower |
| catalog-dropdowns-dark-ts100-pointerover-100 | 1.7011% | 1.7011% | equal |
| catalog-dropdowns-highcontrast-ts100-100 | 0.0209% | 0.0197% | lower |
| catalog-dropdowns-highcontrast-ts100-pointerover-100 | 0.8430% | 0.8445% | **+0.0015 (11 px)**, see Issues |
| catalog-dropdowns-light-ts100-100 | 0.1124% | 0.1111% | lower |
| catalog-dropdowns-light-ts100-pointerover-100 | 1.7362% | 1.7362% | equal |
| catalog-dropdowns-light-ts150-100 | 0.1794% | 0.1781% | lower |

## Decisions Made

- Color -> Brush repackaging applies to `Brush`- and `SolidColorBrush`-typed properties only. WinUI calls the property type's core constructor with the Color, and only `CBrush::Create`/`CSolidColorBrush::Create` accept one.
- NaN -> Auto stores `GridLength::AUTO` (value 1, `XGRIDLENGTH::Default()`), not WinUI's NaN value, so `PartialEq` on the stored GridLength stays meaningful.
- `array_from_string` in uno-types is now `pub` (and re-exported). KeySpline's string form is WinUI `ArrayFromString` over four numbers, and keeping the parse in `key_spline.rs` (the KeySpline port) honours one upstream file to one Rust file.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Key-frame `{Binding RelativeSource TemplatedParent}` values never resolved**
- **Found during:** Task 2 (`fluent_indeterminate_progress_bar_storyboard_has_children`)
- **Issue:** After the KeySpline fix the Indeterminate storyboard had all its key frames, but every bound `Value` read 0. `mark_template_members` never reached a visual state's key frames, so their TemplatedParent bindings stayed unresolved. WinUI sets the templated parent on every object a template creates.
- **Fix:** `framework_template.rs` now walks each visual state's (and each group's states') key frames during template apply, sets their templated parent and resolves their bindings. Only key frames are marked. Marking the storyboards and timelines too stalled the CommandBar `CompactOpenDown -> CompactClosed` transition (`when_expanded_then_collapsed_more_button_vertical_alignment`), so those still take their templated parent in `start_storyboard`.
- **Files modified:** crates/uno-element/src/framework_template.rs (not in the plan's file list; no wave-6 sibling owns it)
- **Verification:** range_fluent, template_contract and all uno-element / uno-theme-fluent suites pass
- **Committed in:** 40268ba

**2. [Rule 1 - Bug] RenderTransform animations never ran (transform had no parent)**
- **Found during:** Task 2
- **Issue:** With the right key-frame values the indicator still read TranslateX 0. `CheckElementUsingAnimatedTarget` walks the transform's parent to its UIElement, but the port never parented a `RenderTransform`, so the animation was classed as dependent and dropped. WinUI parents a property-held transform to its element (`AddParent` on `SetValue`).
- **Fix:** `sync_render_transform_owner` (ui_element.rs) also sets the transform's parent to the element, if it has none yet. It does this where it already registers the element as the transform's owner.
- **Files modified:** crates/uno-element/src/ui_element.rs (not in the plan's file list; owned by no wave-6 plan)
- **Verification:** the indicator reads -160 at storyboard time 0. uno-element, uno-anim and catalog goldens pass. The toggles and rangeprogress figures dropped.
- **Committed in:** 40268ba

**3. [Rule 1 - Ratchet] catalog_a11y clipped-text gap no longer reproduces**
- **Found during:** Task 3
- **Issue:** The Dropdowns 200% gap "AutoSuggestBox placeholder outgrows the page's fixed Width=200 box" (08-21) stopped reproducing. The 4 px right column leaves the placeholder its full width. The ratchet then failed with "no longer reproduce".
- **Fix:** Removed that entry. The `"\u{E721}"` QueryIcon entry still reproduces because `HelperButtonThemePadding` (08-58) still clips the glyph, so it stays. Its reason now says the ColumnDefinition half is fixed.
- **Files modified:** apps/catalog/tests/catalog_a11y.rs
- **Verification:** `text_scales_leave_no_clipped_text_on_any_page` passes
- **Committed in:** bbc7d00

**4. [Plan wording] Task 3 needed no markup_extensions.rs change**
- Both `_double_sets_column_width_pixels` tests passed on the Task 1 path. ThemeResource/StaticResource already set through the property system, so `value_buffer` repackages the value. No second conversion was added.

---

**Total deviations:** 3 auto-fixed (2 bugs outside the plan's file list, 1 ratchet update), 1 plan-wording note
**Impact on plan:** Fixes 1 and 2 were needed for the plan's truth "the indeterminate bar starts at its start position". Fix 2 also lets other templates' RenderTransform animations run independently, as WinUI does, which is part of why the toggles figures dropped.

## Issues Encountered

- **catalog-dropdowns-highcontrast-ts100-pointerover is 11 px above its hand-off figure (0.8445% vs 0.8430%).** The acceptance criterion asks for every pair at or below its hand-off figure, so this one misses. That pair is dominated by H2: the hover lands on the AutoSuggestBox, so the whole box differs. Moving the QueryButton to its WinUI position puts the still-clipped Find glyph (no `HelperButtonThemePadding`, 08-58) at a new spot inside that hovered box. The non-hover HC sheet improved (0.0209% to 0.0197%). The expected owners are 08-58 (padding) and the H2 hover-target fix. The pair is not re-baselined.
- `cargo clippy -p uno-props -p uno-anim -p uno-xaml --all-targets -- -D warnings` fails on two pre-existing `clippy::type_complexity` errors in `crates/uno-styling/src/framework_theming.rs`, a path dependency this plan does not touch. With `--no-deps` the three plan crates are clean (exit 0). Logged in deferred-items.md.
- `RepositionThemeAnimation`/`FadeInThemeAnimation` "Children: InvalidArgument" is still open (see Hand-off lines closed).

## Verification results

- `cargo test -p uno-props` (incl. `--test value_buffer`: 4 passed): all ok
- `cargo test -p uno-theme-fluent --test range_fluent`: 14 passed
- `cargo test -p uno-xaml --test loader`: 23 passed (3 `key_spline_` tests)
- `cargo test -p uno-xaml --test markup_extensions`: 24 passed
- `cargo test -p uno-theme-fluent --test text_input_fluent`: 6 passed
- `cargo test -p uno-anim`, `-p uno-element`, `-p uno-xaml`, `-p uno-styling`, `-p uno-theme-fluent`: all ok
- `cargo test -p catalog --test goldens_catalog`: 5 passed. `cargo test -p catalog --test catalog_a11y`: ok after the ratchet update.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0. `cargo xtask corpus-unknowns --check`: "92 names, all in tracking/xaml-unknowns-baseline.txt".
- Acceptance greps: value_buffer.rs GridLength = 4, `ValueBuffer.cpp` = 1, `value_buffer::` in property_system.rs = 4, `KeySpline` in type_registry.rs = 3, key_spline_ loader tests = 3, `SolidColorBrush::create` in key_frame_collection.rs = 0, `_double_sets_column_width_pixels` = 2, range_fluent named tests = 2 (+1 for Task 2).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 08-58 removes the `theme_resource.rs` Color->Brush copy, which `value_buffer` now makes redundant, and adds `HelperButtonThemePadding`. Once the glyph no longer clips, it removes the E721 catalog_a11y entry.
- 08-49 can stamp A2, A3, A4, T3 and the column half of H6 from the table above.

## Self-Check: PASSED

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

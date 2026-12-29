---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 22
subsystem: text, xaml-loader, theme
tags: [text-formatting, font-size, static-resource, templates, fluent, given-element-theme]

requires:
  - phase: 06
    provides: XAML loader and template replay (TemplateContext, ResourceScope)
provides:
  - Root default text formatting at 14px (TextFormatting::CreateDefault) for every text-family FontSize DP
  - Template-scope {StaticResource}/{ThemeResource} lookup through the object writer's in-scope Resources
  - 6 Given_ElementTheme Fluent default-text rows ported
affects: [08-23..08-49 catalog golden measurements, G2 chrome plans, 08-43 theme rows, 08-48 deferred-items cleanup]

actuals:
  tokens: 7600
  tasks: 3
  commits: 4

plan_head_before: c03ae0183ba51f4d0979d7ff668d6b7d82a220e6
plan_head_after: 5b747160859ed6f7ddaa8d17d308e7d7a5b971f4

tech-stack:
  added: []
  patterns:
    - "text_formatting::root_default(property): the root TextFormatting value consulted after the inheritance walk and before the metadata default"
    - "MarkupContext lookup in template mode prefers the writer's resource_scope (superset of the template definition scope)"

key-files:
  created: []
  modified:
    - crates/uno-props/src/text_formatting.rs
    - crates/uno-props/src/inherited_properties.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-xaml/src/markup_extensions.rs
    - crates/uno-element/tests/text_block.rs
    - crates/uno-theme-fluent/tests/text_fluent.rs
    - crates/uno-theme-fluent/tests/range_fluent.rs
    - crates/uno-xaml/tests/templates.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json

key-decisions:
  - "FontSize metadata default stays 11 (GetDefaultInheritedPropertyValue, xcpcore.cpp:1518); only the text-formatting inheritance fallback reads 14 (TextFormatting.cpp:124). No implicit TextBlock style was added to the theme."
  - "Template StaticResource fix lives in markup_extensions.rs (MarkupContext::lookup/scope), not object_writer.rs: object_writer already pushes the template root's Resources onto env.scope; the lookup ignored that scope in template mode."
  - "All 6 stale rows ported as passing tests; none needed re-tagging to awaiting:08-43."

patterns-established:
  - "Root text-formatting defaults belong in text_formatting.rs, cited to TextFormatting::CreateDefault"

requirements-completed: [CTRL-02, A11Y-02]

coverage:
  - id: D1
    description: "Default text is 14px for a bare TextBlock and for Fluent Button content (root TextFormatting)"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block.rs#bare_text_block_font_size_is_14_by_default"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/text_fluent.rs#fluent_button_and_bare_text_block_text_is_14px"
        status: pass
    human_judgment: false
  - id: D2
    description: "StaticResource inside a template resolves the template root's Resources; Fluent Slider thumbs use SliderThumbStyle"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/templates.rs#template_static_resource_sees_template_root_resources"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/range_fluent.rs#fluent_slider_thumb_uses_slider_thumb_style"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test template_contract"
        status: pass
    human_judgment: false
  - id: D3
    description: "6 Given_ElementTheme awaiting:phase6:fluent-theme-resources rows ported"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/text_fluent.rs (6 when_* tests)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/test.log"
        status: pass
    human_judgment: false
  - id: D4
    description: "catalog-buttons-light-ts100-100 golden diff shrinks (still above policy; G2 plans close the rest)"
    verification:
      - kind: other
        ref: "cargo xtask image-diff target/golden-candidates/catalog-buttons-light-ts100-100.png tests/golden/catalog-buttons-light-ts100-100.png --measure"
        status: pass
    human_judgment: false

duration: 75min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 22: Fluent text and template defaults (G1, first half) Summary

**Text now defaults to 14px through the root TextFormatting (TextFormatting::CreateDefault), a template's `{StaticResource}` resolves its template root's `Resources` (the Fluent Slider thumb gets SliderThumbStyle), and the 6 stale Given_ElementTheme rows are ported.**

## Performance

- **Duration:** about 75 min
- **Completed:** 2026-12-20T06:49Z
- **Tasks:** 3 of 3
- **Files modified:** 9

## Accomplishments

- `text_formatting::root_default` returns 14.0 for the FontSize family. `get_value_inherited` and `try_get_value` check it after the ancestor walk and before the 11px metadata default. TextBlock, Run, Control and ContentPresenter now all read 14 when nothing sets a value.
- `catalog-buttons-light-ts100-100` dropped from **4.3233%** (verifier, 238bbb3) to **4.0529%** differing (29881/737280, T=4). It still fails the frozen policy, as the plan expected; the G2 plans close the rest.
- `MarkupContext::lookup` and `MarkupContext::scope` now use the object writer's in-scope dictionaries in template mode. That scope already holds the template root's `Resources` and ends with the template's definition scope. This matches how `ResourceResolver::ResolveStaticResource` reads the writer stack's ambient `Resources`. The Fluent Slider no longer reports "cannot find a resource with the key 'SliderThumbStyle'". This fixes the 08-03 entry in deferred-items.md; 08-48 updates that file.
- 6 Given_ElementTheme rows are ported in `text_fluent.rs`, including the full BasicThemeResources_Test page repro, built with XamlReader.

## Task Commits

1. **Task 1 (tracer): root default text formatting is 14px.** `a65ce04` (fix)
2. **Task 2: template-scope StaticResource lookup.** `deb3b84` (test, RED), then `c978ddb` (fix, GREEN)
3. **Task 3: port the 6 Given_ElementTheme rows.** `5b74716` (test)

## Verification (exact results)

- `cargo test -p uno-element --test text_block`: 69 passed
- `cargo test -p uno-theme-fluent --test text_fluent`: 8 passed
- `cargo test -p uno-xaml --test templates`: 8 passed
- `cargo test -p uno-theme-fluent --test range_fluent`: 8 passed
- `cargo test -p uno-theme-fluent --test template_contract`: 12 passed
- `cargo test -p catalog --test goldens_catalog`: 5 passed. Image-diff on buttons-light: `differing=29881/737280 (4.0529%) RESULT=FAIL`. The plan allows that FAIL as long as the percentage drops below 4.3233.
- `cargo test --workspace --no-fail-fast`: exit 0 (237 `test result: ok`, 0 FAILED)
- `cargo xtask port-status --check --test-log target/test.log`: exit 0
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
- Acceptance greps all match: each of the 3 named tests is listed once, the stale `awaiting:phase6:fluent-theme-resources` count is 0, and a non-comment `14.0` appears once in text_formatting.rs.

## Decisions Made

- Fidelity choice: WinUI keeps 11 as the metadata/`GetDefaultInheritedPropertyValue` value and puts 14 in the root `TextFormatting`. The port does the same, and no implicit theme style was added.
- The template fix only widens the scope used in template mode. That scope is a superset of the template's definition scope, so nothing that resolved before can stop resolving. The lookup ends at the application dictionary. The nested-template test shows the lookup terminates and that a nested template also captures the outer template root's Resources (T-08-27).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fix landed in markup_extensions.rs and property_system.rs, not object_writer.rs/loader.rs**
- **Found during:** Tasks 1 and 2
- **Issue:** `object_writer.rs` already pushes the template root's `Grid.Resources` onto `env.scope` and passes it as `ctx.resource_scope`. `MarkupContext::lookup` ignored it whenever a template was active. Separately, `try_get_value` in `property_system.rs` has its own inherited fallback that also needed the root default.
- **Fix:** made the lookup and scope selection use the writer scope in `markup_extensions.rs` (cites ResourceResolver.cpp), and added the root-default fallback in `property_system.rs::try_get_value`. `loader.rs`, `object_writer.rs` and `text_block.rs` did not need changes.
- **Commits:** a65ce04, c978ddb

**2. [Rule 3 - Blocking] Test environment: libSkiaSharp not in the worktree**
- **Issue:** the worktree has no `.cache/nuget`, so the Skia tests could not load the library.
- **Fix:** ran them with `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`. Environment only; no repo change.

**Total deviations:** 2 auto-fixed (both Rule 3). **Impact:** none on scope.

## Issues Encountered

- One `port-status --check` run reported 24 violations. It ran while Task 2 and Task 3 edits were still in progress, so it was not reliable. A clean rerun at HEAD, using a captured workspace test log, exits 0.

## User Setup Required

None.

## Next Phase Readiness

- Catalog goldens now render text at WinUI metrics. The G2 plans should measure against this baseline.
- deferred-items.md still lists the 08-03 SliderThumbStyle entry; 08-48 removes it.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

## Self-Check: PASSED

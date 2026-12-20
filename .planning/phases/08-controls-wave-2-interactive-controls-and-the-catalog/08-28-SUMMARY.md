---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 28
subsystem: xaml-loader
tags: [xaml, type-converter, icon-element, uri, content-property, api-model, catalog, gap-closure, G8]
status: complete

requires:
  - phase: 08-22
    provides: uno-xaml object_writer.rs member dispatch
  - phase: 08-25
    provides: api/sources/overrides.json and regenerated model this plan extends
provides:
  - "Converter::IconElement: Symbol name -> SymbolIcon (winui icon.cpp CIconElement::Create / CSymbolIcon::Create)"
  - "Converter::Uri + type_registry::convert_uri: absolute URI text -> Windows.Foundation.Uri; HyperlinkButton/Hyperlink NavigateUri stored through set_navigate_uri"
  - "[ContentProperty] for MenuFlyout (Items), MenuFlyoutSubItem (Items), SplitView (Content) in the API model"
  - "Catalog pages in plain WinUI XAML; HyperlinkButton sets NavigateUri"
affects: [G4 (XAML-page theme rows), G9 (MenuFlyout accelerators), Phase 9/10 reuse of catalog XAML (D-01)]

actuals:
  tokens: 6750
  tasks: 3
  commits: 3
plan_head_before: 58706e4eef62c657ad2bacd8c6c004a457e71efb
plan_head_after: 957c2a51e1d6ab63beb536bd904aa3d2cd1d7442

tech-stack:
  added: []
  patterns:
    - "A non-DependencyObject value type (Uri) converts in type_registry, and the object writer stores it in the owner's class data, as UriSource already did"

key-files:
  created: []
  modified:
    - crates/uno-xaml/src/type_registry.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/Cargo.toml
    - crates/uno-xaml/tests/loader.rs
    - api/sources/overrides.json
    - api/model/uno-api.json
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - apps/catalog/pages/CommandsLayout.xaml
    - apps/catalog/pages/Buttons.xaml
    - apps/catalog/pages/FlyoutsDialogs.xaml
    - apps/catalog/pages/Dropdowns.xaml
    - apps/catalog/pages/NavigationView.xaml
    - apps/catalog/tests/catalog_pages.rs

key-decisions:
  - "IconElement string conversion follows WinUI CIconElement::Create (icon.cpp:21-36): any string makes a SymbolIcon; an unknown Symbol name is a positioned load error"
  - "Uri text must be absolute (have a scheme): the loader has no base URI for NavigateUri, so a relative reference is a load error rather than a guessed ms-appx:/// path (T-08-36)"
  - "ContentProperty citations point at XamlOM Modules/Controls/MenuFlyout.cs:178,248 and SplitView/SplitView.cs:44 (these types are not in Model/Microsoft.UI.Xaml.Controls.cs), cross-checked against controls2.idl [contentproperty]"

requirements-completed: [CTRL-02]

duration: ~45min
completed: 2026-12-20
---

# Phase 8 Plan 28: XAML loader IconElement/Uri conversions and ContentProperty (G8) Summary

**The loader now turns `Icon="Add"` into a SymbolIcon and `NavigateUri="https://..."` into a Uri, MenuFlyout, MenuFlyoutSubItem and SplitView take bare children, and every catalog page is plain WinUI XAML.**

## Performance

- **Duration:** about 45 min, most of it the full catalog test run (a11y 372 s, goldens 344 s)
- **Completed:** 2026-12-20
- **Tasks:** 3 of 3
- **Files modified:** 14

## Accomplishments

- `type_registry.rs`: `Converter::IconElement` (`convert_icon_element`: parses the `Symbol` enum through `DefaultValueConverter`, builds a `SymbolIcon`) and `Converter::Uri` (`convert_uri`: `Uri::parse`, scheme required). `convert_string_to_object` also handles IconElement, so bindings can use the string form.
- `object_writer.rs`: `HyperlinkButton.NavigateUri` and `Hyperlink.NavigateUri` text goes through `convert_uri` and is stored with `set_navigate_uri` (class data, the same pattern as `BitmapImage.UriSource`). Markup-extension values still take the generic path.
- Three `set_content_property` patches in `overrides.json` (45 -> 48). The model, the `uno-meta` tables and the C header were regenerated; only the fingerprint changed in `uno.h`.
- The catalog pages use `Icon="..."` and `QueryIcon="Find"` attributes and bare MenuFlyout, MenuFlyoutSubItem and SplitView children, and the Buttons page sets `NavigateUri="https://platform.uno/"`. Nothing else changed, so the rendered pixels should not change. `catalog_a11y` and `goldens_catalog` still pass.

## Task Commits

1. **Task 1 (tracer): string to IconElement and Uri conversions**: `5a960f7` (feat)
2. **Task 2: ContentProperty for MenuFlyout, MenuFlyoutSubItem, SplitView**: `d077883` (feat)
3. **Task 3: plain WinUI XAML in catalog pages**: `957c2a5` (refactor)

## Verification (exact results)

- `cargo test -p uno-xaml --test loader`: 20 passed. These include the new tests `icon_attribute_builds_symbol_icon`, `uri_attribute_converts`, `invalid_symbol_name_is_a_load_error` and `menu_flyout_and_split_view_take_bare_children`.
- `cargo test -p catalog --test catalog_pages`: 16 passed, including the new `pages_use_plain_winui_syntax`.
- `cargo xtask xaml-strict`: exit 0. `cargo xtask stub-gate`: exit 0.
- `cargo run -p api-gen -- check`: exit 0. `cargo xtask capi-header-check`: `capi-header-check: ok`.
- The workaround grep over `apps/catalog/pages/*.xaml` found 0 matches (HEAD had 10). `grep -c NavigateUri Buttons.xaml` returns 1.
- Regression run `cargo test -p uno-xaml -p catalog -p uno-meta`: all suites pass (catalog_a11y 8, catalog_pages 16, goldens_catalog 5, meta 13, and every uno-xaml suite).
- Tracer gate: Task 1's verify was re-run end to end, it passed, and Tasks 2 and 3 followed.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Moved `uno-types` from dev-dependencies to dependencies of `uno-xaml`**
- **Found during:** Task 1
- **Issue:** `convert_uri` returns `uno_types::Uri`, but `uno-xaml` only had the crate as a dev-dependency.
- **Fix:** Moved the existing internal workspace crate to `[dependencies]`. No new crate and no `Cargo.lock` change (D-10 holds).
- **Files modified:** crates/uno-xaml/Cargo.toml
- **Commit:** 5a960f7

**2. [Rule 3 - Blocking] NavigateUri dispatch in the object writer**
- **Found during:** Task 1
- **Issue:** `Windows.Foundation.Uri` has no `Value` variant, and the controls keep `NavigateUri` as class data. A converter alone could not assign it, because `set_value` returns TypeMismatch.
- **Fix:** `Converter::Uri` validates the text and returns its canonical form. The object writer handles the two `NavigateUri` properties with `set_navigate_uri`, as it already does for `UriSource`. Other Uri-typed properties (FontUri, BaseUri and others) have no setter yet and still report the type mismatch.
- **Commit:** 5a960f7

**3. [Rule 3] `bindings/c/uno.h` regenerated**
- Not listed in the plan's files. Regeneration changes the API fingerprint, which `capi-header-check` gates, so the header changed with the model. Commit d077883.

**4. XamlOM citation location**
- The plan pointed at `XamlOM/Model/Microsoft.UI.Xaml.Controls.cs`, but these three types are declared in `XamlOM/Modules/Controls/MenuFlyout.cs` and `SplitView/SplitView.cs`. The patch reasons cite those files, plus `controls2.idl`.

## Known Stubs

None.

## Next Phase Readiness

- The last G8 item is still open: a test location that depends on both uno-element and uno-xaml, plus the 2 SplitView/ResourceDictionary rows. No plan step here covered it.
- G9 can write MenuFlyout items as bare children.

## Self-Check: PASSED

- FOUND: 5a960f7, d077883, 957c2a5 (ancestors of HEAD)
- FOUND: every modified file listed above

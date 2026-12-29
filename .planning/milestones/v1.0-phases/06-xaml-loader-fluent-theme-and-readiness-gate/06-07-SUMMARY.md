---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 07
subsystem: appmodel
tags: [resources, resw, x-uid, ms-resource, ms-appx, fonts, image-source, localization]

requires:
  - phase: 06-04
    provides: XAML loader/object writer, uno_imaging::package_provider (text), ms_appx::resolve
  - phase: 06-06
    provides: object_writer/lib.rs state this plan edits on top of
  - phase: 03
    provides: ms_appx::scale_candidates, FontDetailsCache ms-appx fonts, BitmapImage
provides:
  - "crates/uno-appmodel: ReswTable, ResourceLoader (GetForCurrentView/GetForViewIndependentUse, GetString, GetStringForUri, lookup, suffixes_for, DefaultLanguage), ApplicationLanguages"
  - "resolve_resource_uri / ResourceUri / ResourceUriError (ms-resource:Key, ///Map/Key, //pkg/Map/Key, ///Files/Path)"
  - "uno_imaging::package_provider byte seam (install_package_bytes_provider, lookup_bytes) and ms_appx::resolve_package_asset/AssetError"
  - "uno-xaml: x:Uid expansion, ms-resource: attribute values, ImageSource string converter, BitmapImage.UriSource string form, <ImageSource> element form, element-form <Binding>"
  - "uno-binding: install_string_object_converter seam (string source to object-typed target)"
  - "uno_props DiagnosticKind::ResourceUnresolved"
  - "API model: Windows.ApplicationModel.Resources.ResourceLoader, Windows.Globalization.ApplicationLanguages"
affects: [06-08, 06-09, 06-10, phase-07, phase-09-compiler]

actuals:
  tokens: 20900
  tasks: 3
  commits: 4
plan_head_before: 56855994bc8b45123d72eed44c287e532936298a
plan_head_after: db79997bd876d8d28c2209e35a8628f3adaaa674

tech-stack:
  added: []
  patterns:
    - "Resource files are read only as PackagePath values through the package provider. Culture and loader names go through ms_appx::resolve first."
    - "x:Uid applies after the element's own members. The keys come from the .resw tables (subtree `Uid.`), not from a fixed list of suffixes."
    - "Cross-crate conversions use function-pointer seams installed by the loader (install_string_object_converter), like install_xaml_loader."

key-files:
  created:
    - crates/uno-appmodel/Cargo.toml
    - crates/uno-appmodel/src/lib.rs
    - crates/uno-appmodel/src/resw.rs
    - crates/uno-appmodel/src/resource_loader.rs
    - crates/uno-appmodel/src/application_languages.rs
    - crates/uno-appmodel/tests/resource_loader.rs
    - crates/uno-xaml/src/xuid.rs
    - crates/uno-xaml/tests/resources.rs
  modified:
    - Cargo.toml
    - crates/uno-xaml/Cargo.toml
    - crates/uno-xaml/src/lib.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/src/type_registry.rs
    - crates/uno-xaml/src/loader.rs
    - crates/uno-imaging/src/package_provider.rs
    - crates/uno-imaging/src/ms_appx.rs
    - crates/uno-imaging/src/lib.rs
    - crates/uno-text/src/font_details_cache.rs
    - crates/uno-text/tests/fonts.rs
    - crates/uno-binding/src/dynamic_value_converter.rs
    - crates/uno-props/src/diagnostics.rs
    - api/sources/overrides.json
    - api/model/uno-api.json
    - api/model/ids.lock
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image.cs.json

key-decisions:
  - "x:Uid expands every `<Uid>.<Member>` entry in the reachable .resw tables. The member can be plain, attached (`AutomationProperties.Name`) or `[using:Ns]Owner.Member`. A member the target lacks is ignored, as in Uno and WinUI. The values apply after markup, so the localized value wins."
  - "The culture chain is each language preference (Uno GetLanguagePreferences: override, Languages, DefaultLanguage, same-base first), followed by its parent tags, capped at 32. The neutral Strings/<Name>.resw comes last."
  - "ms-resource follows WinUI's MRT forms: `ms-resource:Key`, `ms-resource:///Map/Key` (the map is the loader name) and `ms-resource:///Files/Path` (an asset, validated by ms_appx::resolve). A missing string key gives \"\" plus a strict diagnostic."
  - "Package content gets a separate byte provider list. lookup_bytes asks it first and then falls back to the text providers, so the 06-04 text API is unchanged for siblings such as 06-09."
  - "An ms-appx font family that resolve() refuses is a load error. A font missing from the package records a strict diagnostic, not an error, because the async host loader may still serve it. The font cache reads packaged fonts synchronously before it falls back to the host loader."
  - "BitmapImage keeps loading through the async AssetLoader (D-18). The image tests serve that loader from the package provider instead of making image delivery synchronous."
  - "A binding with a string source and an object-typed target uses the XAML string converters (ImageSource, Brush, FontFamily, Geometry) through an installed seam. This is Uno's TypeConverter behaviour. WinUI does not do it, which is why the upstream test excludes NativeWinUI."

patterns-established:
  - "Load-time resource strings: xuid::resolve_ms_resource is used for attributes and UriSource. Unknown keys go to strict diagnostics, malformed URIs are positioned XamlErrors."

requirements-completed: [RES-07]

coverage:
  - id: D1
    description: "x:Uid sets TextBlock.Text from a .resw loaded through the package provider and overrides the markup value (tracer)"
    requirement: RES-07
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/resources.rs#tracer_xuid_sets_text_block_text_from_resw, tracer_xuid_overrides_the_markup_value"
        status: pass
    human_judgment: false
  - id: D2
    description: "ResourceLoader: GetString, missing key is the empty string, Uid/Property addressing, culture fallback exact -> parent -> neutral following PrimaryLanguageOverride; resw rejects DOCTYPE, oversize and non-resw input"
    requirement: RES-07
    verification:
      - kind: integration
        ref: "crates/uno-appmodel/tests/resource_loader.rs (9 tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "ms-resource: GetStringForUri short/path/authority forms, typed errors, file URIs to package assets; XAML attribute values resolve, traversal is a load error, missing keys/uids record strict diagnostics"
    requirement: RES-07
    verification:
      - kind: integration
        ref: "crates/uno-appmodel/tests/resource_loader.rs#ms_resource_*; crates/uno-xaml/tests/resources.rs#ms_resource_*, missing_ms_resource_and_xuid_record_diagnostics_in_strict_mode"
        status: pass
    human_judgment: false
  - id: D4
    description: "Asset qualifiers: resolve_package_asset walks scale_candidates and the first package hit wins; fonts resolve through the package provider (typed NotFound/Resolve errors) and the font cache builds the face synchronously without a loader request"
    requirement: RES-07
    verification:
      - kind: integration
        ref: "crates/uno-appmodel/tests/resource_loader.rs#qualifier_scale_candidates_pick_the_first_package_hit, font_uri_resolves_through_the_package_provider_and_missing_font_is_typed"
        status: pass
      - kind: integration
        ref: "crates/uno-text/tests/fonts.rs#ms_appx_font_in_the_package_provider_resolves_synchronously_without_a_loader_request"
        status: pass
      - kind: integration
        ref: "crates/uno-xaml/tests/resources.rs#font_family_ms_appx_uri_is_checked_against_the_package"
        status: pass
    human_judgment: false
  - id: D5
    description: "Given_Image URI rows ported: When_Relative_NonRooted, When_Relative_Rooted, When_AbsoluteMain, When_AbsoluteLocal, When_Explicit_BitmapImage_Relative_NonRooted (rendered height > 0 after load and layout), TargetNullValue_Is_Correctly_Applied; ms-appdata row awaits 06-08"
    requirement: RES-07
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/resources.rs (6 Given_Image tests)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --test-log <workspace log>: only the 2 known pre-existing flyout violations"
        status: pass
    human_judgment: false

duration: 19min
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 07: Resource Loading Summary

**RES-07 resource loading is in, and everything goes through the package provider:**
- `x:Uid` reads its strings from `.resw` files through a new `uno-appmodel` `ResourceLoader`, with culture fallback driven by `ApplicationLanguages`.
- `ms-resource:` URIs resolve to strings or to package files.
- Scale-qualified assets come from `scale_candidates` over a new byte seam on the package provider.
- `ms-appx:///` fonts load synchronously from the package into the existing font cache.
- Uno's Image URI pages load through the runtime loader.

## Performance

- **Duration:** about 19 min (2026-12-18T23:03Z to 23:22Z)
- **Tasks:** 3 (tracer, TDD, port)
- **Files:** 28 changed, of which about 950 lines are generated API-model and binding output

## Accomplishments

- **`uno-appmodel` crate** (`#![forbid(unsafe_code)]`, depends on `roxmltree` and `uno-imaging`):
  - `ReswTable` enforces the scanner's limits: at most 1 MiB, and no DOCTYPE.
  - `ResourceLoader` reads `Strings/<culture>/<Name>.resw` and then the neutral `Strings/<Name>.resw`. It supports `/File/Key`, `Uid/Property`, `DefaultLanguage` and `GetStringForUri`.
  - `ApplicationLanguages` holds `PrimaryLanguageOverride`, `Languages` and `ManifestLanguages`, with a host seam for the manifest list.
- **XAML loader:**
  - `x:Uid` expansion.
  - `ms-resource:` attribute values.
  - Converters for the `ImageSource` string, the `<ImageSource>` element and the `BitmapImage.UriSource` string.
  - An element-form `<Binding>` is attached as a binding. Before, it was assigned as an object and failed.
  - An `ms-appx` FontFamily is checked against the package.
- **uno-imaging:**
  - `install_package_bytes_provider` / `lookup_bytes`.
  - `resolve_package_asset(uri, scale)`: walks `scale_candidates` and the first package hit wins. Loader and font code share it, so there is no second resolver.
- **uno-text:** a packaged font becomes a face synchronously. A font that no provider has still goes to the async host loader.
- **API model:** `ResourceLoader` and `ApplicationLanguages` are added through `add_type` (D-14), and the model is regenerated.
- **Upstream tests:** six `Given_Image` URI rows are ported, and `When_Loaded_From_AppData_LocalFolder` is now `awaiting:06-08:ms-appdata-application-data`.

## Task Commits

1. **Task 1 (tracer):** `6b3fd7f` feat(appmodel): resw parser, ResourceLoader and x:Uid expansion tracer (RES-07).
   - Tracer gate: end-of-phase mode with automated-only verify, so verify was re-run. It passed (`cargo test -p uno-appmodel`, `--test resources`, `api-gen check`, stub-gate, core-purity), and expansion followed.
2. **Task 2 (TDD):**
   - RED `7dd24a6` test(06-07): add failing tests for ms-resource, culture fallback, qualifiers and packaged fonts.
   - GREEN `13dda08` feat(appmodel): ms-resource URIs, culture fallback, asset qualifiers and embedded fonts (RES-07).
3. **Task 3:** `db79997` test(xaml): port Image URI resource tests (RES-07).

## TDD Gate Compliance

- **RED (`7dd24a6`):** the tests compile against the seams they need (byte provider, `resolve_package_asset`, `resolve_resource_uri`, `get_string_for_uri`), which had placeholder bodies at that commit.
  - `uno-appmodel`: 6 of 9 failed on their assertions. Culture fallback failed because `fr` was never probed. The ms-resource tests got `NotMsResource`, and the qualifier and font tests got `NotFound`.
  - `uno-xaml --test resources`: 5 of 9 failed. ms-resource text was set literally, `Source` had no ImageSource converter, there was no diagnostic, and the font URI was not checked.
  - `uno-text`: the packaged-font test failed because the face came from the default chain.
  - Already passing at RED:
    - the 3 Task 1 tracers;
    - `xuid_key_for_a_member_the_target_lacks_is_ignored_and_others_convert` and `xuid_sets_attached_and_using_qualified_members`, because Task 1's generic expansion already covered them;
    - the `ms_appx` end-of-path escape regression test, because the deferred note was wrong (see Deviations).
  - Evidence format: cargo's libtest output has no adapter in `gsd_run check tdd-red-evidence`, so the RED evidence was checked by reading it, not by the classifier. Every failure was an assertion panic or a `.expect` on the planned result. None were build, load or fixture errors.
- **GREEN (`13dda08`):** all three suites pass, and clippy is clean.
- **REFACTOR:** none.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The loader had no `ImageSource` string converter and ignored the `UriSource` string**
- **Found during:** Task 2 (the RED run showed "Source: no string converter for ImageSource").
- **Fix:**
  - Added `Converter::ImageSource` (`TryCreateUriFromString`, then `BitmapImage`).
  - `UriSource="..."` now goes through `BitmapImage::set_uri_source_from_string`.
  - `<ImageSource>text</ImageSource>` builds the image from its text.
- **Commits:** `13dda08`, `db79997`.

**2. [Rule 3 - Blocking] An element-form `<Binding>` was assigned as an object**
- **Found during:** Task 3 (TargetNullValue page): `Image.Source: TypeMismatch`.
- **Fix:** attach it through `BindingOperations::set_binding`, as the attribute form does.
- **Commit:** `db79997`.

**3. [Rule 3 - Blocking] The binding could not turn a string into an `ImageSource`**
- **Found during:** Task 3: `BindingConvertFailed 'mypanel' -> ImageSource`.
- **Fix:** added the `uno_binding::dynamic_value_converter::install_string_object_converter` seam. The loader installs `type_registry::convert_string_to_object`. This is Uno-only behaviour, which is why the upstream test excludes NativeWinUI.
- **Commit:** `db79997`.

**4. [Rule 2 - Missing] Added `DiagnosticKind::ResourceUnresolved` to uno-props**
- **Issue:** the strict-mode diagnostics the plan asks for had no kind to use. `uno-props` is not in `files_modified`. No exhaustive match over the enum exists.
- **Commit:** `6b3fd7f`.

**5. [Plan fix] The `ms_appx` percent-decode "off-by-one" from 06-04 is not a bug**
- **Finding:** `ms-appx:///a%41` already decodes. The proposed change to `>` would index out of bounds.
- **Fix:** kept the code and added a regression test. The note is corrected in `deferred-items.md`.
- **Commit:** `7dd24a6`.

**6. [Scope] Diagnostics are recorded in uno-xaml, not in `resource_loader.rs`**
- **Issue:** `record_positioned` needs a target object, and `GetString` has none.
- **Fix:** `lookup()` returns `Ok(None)` for a missing key, and the loader records the diagnostic at the attribute position.

**7. [Plan fix] `ms-resource:///Strings/Title` reads the loader named `Strings`**
- **Issue:** the plan's example does not match MRT. In MRT the first segment is the resource map, which is the `.resw` name.
- **Fix:** the tests use `ms-resource:///Resources/Title` and `ms-resource:///Other/Title`.

**8. [Scope] Other files outside `files_modified`**
- Root `Cargo.toml` gained one `uno-appmodel` workspace line.
- `crates/uno-text/src/font_details_cache.rs`: packaged fonts are read first.
- `crates/uno-xaml/src/{type_registry,loader}.rs`.
- uno-xaml gained dev-dependencies on the workspace crates `uno-dispatch`, `uno-host`, `uno-gfx` and `uno-gfx-skia`.
- No external dependency was added (`roxmltree` was already approved in 06-01).

**9. [Adaptation] The upstream pages were adjusted to run here**
- Dropped from the pages:
  - `x:Class` and `x:FieldModifier`;
  - the `{ThemeResource ApplicationPageBackgroundThemeBrush}` background (Fluent resources come in 06-09).
- The TargetNullValue page root is a `Grid`, because `Page` is not activatable until phase 7.
- Committed images (`square100.png`, `rect.png`) are served under Uno's asset names.

---

**Total deviations:** 9: 3 blocking, 1 missing, 2 plan fixes, 2 scope, 1 adaptation. **Impact:** every prohibition holds:
- `.resw` files and fonts are read only as `PackagePath` values from the package provider;
- URIs go only through `ms_appx::resolve`;
- fonts go through the existing font cache and provider, with no new font path.

## Issues Encountered

- `cargo xtask port-status --check` reports the 2 known violations that were already there (`Given_Flyout` / `Given_MenuFlyout` `awaiting:06-04`, from Phase 5 `44e2e13`). Neither inventory belongs to this plan. `--capture` was not run because of the bad citation logged in 06-04. The `Given_Image` inventory already existed, so only its dispositions changed.

## Known Limits

- The culture fallback follows only parent tags. Uno also puts same-script and same-region siblings first (zh-Hant-TW for zh-TW), but that needs a package listing, which the provider does not have. A `ponytail:` comment marks this in `culture_chain`.
- An image embedded in the package shows only if the host `AssetLoader` answers from `package_provider::lookup_bytes` (logged in `deferred-items.md`).
- `PrimaryLanguageOverride` is not persisted to `LocalSettings`. That is part of 06-08's ApplicationData work.

## Known Stubs

None. The placeholder seam bodies in the RED commit were replaced in GREEN.

## User Setup Required

None.

## Next Phase Readiness

- 06-08 can add the other APP-05 types to `uno-appmodel` and back `ms-appdata` / `LocalSettings`. The `When_Loaded_From_AppData_LocalFolder` row points at 06-08.
- 06-09's embedded corpus provider can register text through `install_package_provider` and binary assets and fonts through `install_package_bytes_provider`.

## Self-Check: PASSED

- Created files exist: `crates/uno-appmodel/{Cargo.toml,src/lib.rs,src/resw.rs,src/resource_loader.rs,src/application_languages.rs,tests/resource_loader.rs}`, `crates/uno-xaml/src/xuid.rs`, `crates/uno-xaml/tests/resources.rs`.
- Commits `6b3fd7f`, `7dd24a6`, `13dda08` and `db79997` are on this branch: 4 commits measured from `plan_head_before`.
- Verification:
  - `cargo test --workspace` (with `UNO_SKIA_LIB` set): 2568 passed, 0 failed.
  - `cargo test -p uno-appmodel`: 9 pass.
  - `cargo test -p uno-xaml --test resources`: 15 pass.
  - `cargo test -p uno-imaging`: pass.
  - `cargo test -p uno-text --test fonts`: 13 pass.
  - `cargo clippy -p uno-appmodel -p uno-xaml -p uno-imaging -p uno-text -p uno-binding --all-targets -- -D warnings`: clean.
  - `cargo run -p api-gen -- check`, `cargo xtask stub-gate` and `cargo xtask core-purity`: exit 0.
  - `cargo xtask port-status --check --test-log <log>`: only the 2 known flyout violations. The Given_Image rows report no violation.
- Acceptance:
  - `ResourceLoader` appears in `overrides.json` (count ≥ 1).
  - `ms-resource` appears in `resource_loader.rs`, and `scale_candidates` in `ms_appx.rs` (count ≥ 1 each).
  - `resource_loader --list` shows tests whose names contain `fallback`, `ms_resource`, `qualifier` and `font`.
  - `resources --list` shows 15 tests, including the 6 Image URI names.

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-18*

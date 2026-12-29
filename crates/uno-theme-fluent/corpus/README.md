# Vendored Fluent theme corpus

This directory is data, not code. `build.rs` embeds every `.xaml` file here as a
`&'static str` table and generates the merged `themeresources.xaml` from it (RES-06,
D-01..D-03 in `.planning/milestones/v1.0-phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-CONTEXT.md`).

## Uno FluentTheme (`DensityStyles/`, `Resources/`)

- Source: `X:\src\uno` (`unoplatform/uno`), commit `2644c82a6f`, directory `src/Uno.UI.FluentTheme`.
- License: Apache-2.0, Uno's `License.md` at the same commit, copied to `LICENSE`.
  Most files derive from WinUI's `src/controls/dev/CommonStyles` (MIT).
- Contents: exactly the 114 `.xaml` files tracked at the pin
  (`git -C X:/src/uno ls-tree -r --name-only 2644c82a6f -- src/Uno.UI.FluentTheme | grep -c '\.xaml$'`
  prints `114`):
  - `DensityStyles/`: 2 files (`Compact.xaml`, `CompactDatePickerTimePickerFlyout.xaml`);
  - `Resources/Priority01/`: 6, `Resources/Priority02/`: 6, `Resources/PriorityDefault/`: 99,
    `Resources/PriorityOverlay/`: 1 (112 under `Resources/`).
- Not vendored: `AssemblyInfo.cs`, `FluentMerge.targets`, `Resources/.editorconfig`,
  `Uno.UI.FluentTheme.csproj` and `XamlControlsResources.cs` (build and C# glue; the Rust
  equivalent of `XamlControlsResources` is `uno_theme_fluent::install`).
- Files are byte-for-byte the pinned blobs; the repository's `.gitattributes` stores them with LF
  line endings.

### `themeresources.xaml` is generated, not vendored

`themeresources.xaml` is not part of the pinned tree. Uno's `.gitignore` excludes
`/src/Uno.UI.FluentTheme/themeresources.xaml`, and `FluentMerge.targets` describes it as a
"Build artifact, not committed (#23399)". `Uno.XamlMerge.Task` (WinUI's `BatchMergeXaml`) folds
`Resources/**/*.xaml` into it at build time; `DensityStyles/` stays separate so
`Compact.xaml` remains opt-in. A local Uno build produced a 2,553,022-byte file, which was used
only to check the shape of the merge.

`build.rs` reproduces that merge from the vendored files (the rules are those of WinUI's
`src/controls/tools/CustomTasks/MergedDictionary.cs` at `14364e6c`) and embeds the result at
`Microsoft.UI.Xaml/Themes/themeresources.xaml`. The generated file has the same 764 top-level
keys and the same Default/Light/HighContrast key sets (2212/2213/2193 entries) as the local
artifact, with the same winning entry for every key; it differs only in whitespace and in
namespace prefixes, because each file keeps its own prefix instead of being renamed to the
standard one (the URIs are the same).

## Material `AppBarButton.xaml` (`material/`)

- Source: `X:\src\uno.themes` (`unoplatform/Uno.Themes`), commit
  `f4012e9c8f51b1c70c6e55d7e24e39a6f45e7e34`, file
  `src/library/Uno.Material/Styles/Controls/v2/AppBarButton.xaml` (6,521 bytes, the pinned blob).
- License: Apache-2.0 (uno.themes `LICENSE` at the same commit).
- Embedded at `Uno.Material/AppBarButton.xaml`. It parses on its own; no dependency dictionary
  is vendored. Its template uses `um:Ripple`, a Material library control: the tests register
  `Uno.Material.Ripple` as a host type before loading it. The `AppBarButton` control itself is
  Phase 8, so the tests check the parsed parts and states, not a running AppBarButton.

## Table entries

`uno_theme_fluent::corpus_table()` holds 114 `Uno.UI.FluentTheme/...` entries, the generated
`Microsoft.UI.Xaml/Themes/themeresources.xaml` (115) and `Uno.Material/AppBarButton.xaml`:
116 entries.

## Count reconciliation with ROADMAP SC2

ROADMAP success criterion 2 names 127 Themes files and 49 Toolkit files. Phase 6 vendors the 114
tracked Uno `Uno.UI.FluentTheme` XAML files, plus the build-generated merged dictionary (the
115th file of the pin's build output), plus the single Material `AppBarButton.xaml`. The Toolkit
corpus is deferred (CONTEXT "Deferred Ideas"), and `Uno.Themes` has 134 library files, not 127.
See `tracking/deviations/06-09-fluent-corpus-provenance.md`.

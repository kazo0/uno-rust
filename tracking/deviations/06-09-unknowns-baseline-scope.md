kind: test
files: tools/xtask/src/corpus_unknowns.rs, crates/uno-xaml/src/parser.rs, crates/uno-xaml/src/type_registry.rs
upstream: uno@2644c82a6f src/Uno.UI.FluentTheme/Resources
reason: Plan 06-09 expected `tracking/xaml-unknowns-baseline.txt` to hold only deferred-v2 (Tier 3) names, and any other unknown to be fixed in the loader or type registry. The API model (XamlOM) does not declare the WinUI controls library types the corpus uses for Tier 1/2 and CTRL-03 controls (`ItemsRepeater`, `InfoBarPanel`, `NavigationViewItemPresenter`, `TabViewListView`, `NumberBox`, `ProgressBar`, the `CornerRadius*Converter` primitives) or for controls in no tier (`Pivot`, WinUI `ScrollView`). Adding them means adding those controls to the API model, which is the Phase 7-8 control wave, not a loader fix. The baseline therefore lists each name with its class: `deferred-v2` (CTRL-05, REND-04, REND-05, TREE-10), `phase-7`/`phase-8` (goes stale, and must be deleted, when the control wave adds the type) or `unscheduled`.
evidence: The first report had 163 names. 21 were parser false positives that the object writer already builds: XAML intrinsics (`x:Double`, `x:String`, `x:Boolean`, `x:Int32`) and the content of structs, enums, `FontFamily` and templates (`Thickness._UnknownContent`, `ControlTemplate._UnknownContent`, ...). Those were fixed in the parser (`crates/uno-xaml/tests/parse.rs` `initialization_text_intrinsics_and_template_roots_are_not_unknowns`), leaving 142 names. Every remaining Property name is a member or attached property of an unknown type in the same corpus. Counts by class: deferred-v2 74, phase-7 6, phase-8 38, unscheduled 24 (some lines are members of several owners; the comment names the first). `cargo xtask corpus-unknowns --check` passes; `tools/xtask/src/corpus_unknowns.rs` `check_fails_on_a_baseline_that_does_not_match_the_corpus` and `compare_reports_new_and_stale_names` prove the gate fails on new or stale names.

## Notes

- The report covers element and member names the parser resolves. `Style.TargetType` values are
  attribute text, so a style whose target type is missing (`controls:NavigationView`) is not a
  report row; at load such an entry is left out by `ParseOptions::drop_unresolved_entries` and
  listed by `uno_theme_fluent::dropped_entries()`.
- The plan mentioned 5 conditional-namespace files. At the pin 4 files declare conditional
  namespaces (`CommandBar`, `CalendarView`, `MenuFlyout`, `RevealBrush`); all 4 are checked in
  `crates/uno-theme-fluent/tests/corpus.rs` `conditional_namespace_files_keep_the_expected_branch`.

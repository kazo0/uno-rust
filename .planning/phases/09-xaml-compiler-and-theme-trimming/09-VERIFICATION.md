---
phase: 09-xaml-compiler-and-theme-trimming
verified: 2026-12-25T18:35:00Z
status: gaps_found
score: 1/4 success criteria verified
covered_files: [".github/workflows/ci.yml",".planning/phases/09-xaml-compiler-and-theme-trimming/09-01-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-01-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-02-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-02-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-03-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-03-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-04-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-04-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-05-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-05-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-06-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-06-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-07-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-07-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-08-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-08-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-09-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-09-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-10-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-10-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-11-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-11-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-12-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-12-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-13-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-13-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-14-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-14-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-15-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-15-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-16-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-16-SUMMARY.md","apps/catalog/pages/Buttons.xaml","apps/catalog/pages/CommandsLayout.xaml","apps/catalog/pages/Dropdowns.xaml","apps/catalog/pages/FlyoutsDialogs.xaml","apps/catalog/pages/Lists.xaml","apps/catalog/pages/NavigationView.xaml","apps/catalog/pages/RangeProgress.xaml","apps/catalog/pages/Settings.xaml","apps/catalog/pages/TabView.xaml","apps/catalog/pages/TextInput.xaml","apps/catalog/pages/Toggles.xaml","apps/catalog/src/browser.rs","apps/catalog/src/capture.rs","apps/catalog/src/generated/buttons.rs","apps/catalog/src/generated/commands_layout.rs","apps/catalog/src/generated/dropdowns.rs","apps/catalog/src/generated/flyouts_dialogs.rs","apps/catalog/src/generated/helpers.rs","apps/catalog/src/generated/lists.rs","apps/catalog/src/generated/mod.rs","apps/catalog/src/generated/navigation_view.rs","apps/catalog/src/generated/range_progress.rs","apps/catalog/src/generated/settings.rs","apps/catalog/src/generated/tab_view.rs","apps/catalog/src/generated/text_input.rs","apps/catalog/src/generated/theme.rs","apps/catalog/src/generated/toggles.rs","apps/catalog/src/generated/xamlc-coverage.json","apps/catalog/src/main.rs","apps/catalog/src/pages.rs","apps/catalog/src/settings.rs","apps/catalog/src/shell.rs","apps/catalog/tests/compiled_reachability.rs","apps/catalog/tests/compiled_theme_flip.rs","apps/catalog/tests/goldens_catalog.rs","apps/catalog/xamlc-rust-types.json","baseline/theme-size-09.json","crates/uno-element/src/flyout.rs","crates/uno-element/src/page.rs","crates/uno-theme-fluent/src/lib.rs","crates/uno-theme-fluent/tests/compiled_theme.rs","crates/uno-theme-fluent/tests/template_contract.rs","crates/uno-xaml/src/front_end.rs","crates/uno-xaml/src/loader.rs","crates/uno-xaml/src/object_writer.rs","crates/uno-xamlc/src/bind/bindable.rs","crates/uno-xamlc/src/bind/mod.rs","crates/uno-xamlc/src/bind/parser.rs","crates/uno-xamlc/src/bind/phase.rs","crates/uno-xamlc/src/bind/validate.rs","crates/uno-xamlc/src/code_behind.rs","crates/uno-xamlc/src/coverage.rs","crates/uno-xamlc/src/emit/deferred.rs","crates/uno-xamlc/src/emit/events.rs","crates/uno-xamlc/src/emit/helpers.rs.in","crates/uno-xamlc/src/emit/ident.rs","crates/uno-xamlc/src/emit/markup.rs","crates/uno-xamlc/src/emit/mod.rs","crates/uno-xamlc/src/emit/object.rs","crates/uno-xamlc/src/emit/page.rs","crates/uno-xamlc/src/emit/resources.rs","crates/uno-xamlc/src/emit/templates.rs","crates/uno-xamlc/src/emit/uid.rs.in","crates/uno-xamlc/src/emit/value.rs","crates/uno-xamlc/src/front_end.rs","crates/uno-xamlc/src/lib.rs","crates/uno-xamlc/src/main.rs","crates/uno-xamlc/src/theme/graph.rs","crates/uno-xamlc/src/theme/mod.rs","crates/uno-xamlc/src/theme/reachable.rs","crates/uno-xamlc/src/types.rs","crates/uno-xamlc/tests/build_modes.rs","crates/uno-xamlc/tests/catalog_regressions.rs","crates/uno-xamlc/tests/diagnostics.rs","crates/uno-xamlc/tests/emit_pages.rs","crates/uno-xamlc/tests/events.rs","crates/uno-xamlc/tests/ir_equivalence.rs","crates/uno-xamlc/tests/markup.rs","crates/uno-xamlc/tests/ported_events.rs","crates/uno-xamlc/tests/ported_pages.rs","crates/uno-xamlc/tests/ported_resources.rs","crates/uno-xamlc/tests/ported_uris.rs","crates/uno-xamlc/tests/ported_xbind.rs","crates/uno-xamlc/tests/size_report.rs","crates/uno-xamlc/tests/templates.rs","crates/uno-xamlc/tests/theme_units.rs","crates/uno-xamlc/tests/xbind.rs","crates/uno-xamlc/tests/xbind_parser.rs","crates/uno-xamlc/tests/xbind_templates.rs","image-diff-policy.toml","tools/xtask/src/image_diff.rs","tools/xtask/src/size_report.rs","tools/xtask/src/xaml_gen.rs"]
covered_digest: "v4:sha256:8db12143e7acb8e8e29caffcea8e424b025141fcc5648834cebfd5a306ea77cf"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "SC1 / goal: the compiled catalog is image-identical to the loader catalog on every page and state, and the theme links by use"
    status: failed
    reason: "Theme reachability never selects styles for controls the framework creates itself. In the compiled catalog, FlyoutsDialogs > 'Show flyout' opens a FlyoutPresenter with no style and no template, so nothing is drawn. The loader catalog draws the flyout. 7,917 of 737,280 pixels differ (1.07 %, limit 0.01 %); with the whole-theme unit list the difference is 0. The 65 captured image pairs all match, but none has an open popup. This also falsifies the 09-15 truth that every Control rendered on every catalog page finds its default style in the by-use dictionary, and D-08's rule in 09-06 that a used type without a unit fails the build."
    artifacts:
      - path: "crates/uno-xamlc/src/theme/reachable.rs:67-86"
        issue: "select_type selects only the named type. It returns true, with no unit and no error, for a type that creates other controls (Flyout, or a ToolTipService.ToolTip attribute)"
      - path: "apps/catalog/src/generated/theme.rs"
        issue: "BY_USE_UNITS has no PriorityDefault/FlyoutPresenter_themeresources.xaml"
      - path: "crates/uno-element/src/flyout.rs:133"
        issue: "create_presenter creates the FlyoutPresenter at run time; the compiler has no record of it"
      - path: "apps/catalog/tests/compiled_reachability.rs"
        issue: "Walks the visual tree without opening a popup, so it cannot see the missing style"
      - path: "apps/catalog/src/capture.rs"
        issue: "The 65-case matrix has no open popup, so image parity cannot see it either"
    missing:
      - "Select the types a control creates in Rust (at least Flyout to FlyoutPresenter, ToolTipService.ToolTip and Slider to ToolTip, FlipView to FlipViewItem)"
      - "A compiled-versus-loader test that opens the flyout and a tooltip"
      - "Regenerate the catalog theme and re-measure baseline/theme-size-09.json after the fix"
  - truth: "SC2: Style and ControlTemplate behave identically in compiled output"
    status: failed
    reason: "Same root cause as the first gap. The default Style and ControlTemplate of FlyoutPresenter apply in the loader build and are missing in the by-use compiled build. The two checks SC2 names, the template contract on both backends and the theme flip, pass; the contract suite runs over all 112 units, not the by-use set."
    artifacts:
      - path: "crates/uno-xamlc/src/theme/reachable.rs:67-86"
        issue: "See the first gap"
    missing:
      - "Closed by the first gap's fix and its popup test"
  - truth: "XAML-05 (09-10, 09-11, D-13): every construct the loader honours is compiled to the same behaviour or rejected with a position"
    status: failed
    reason: "Two kinds of valid XAML that the loader accepts compile without a diagnostic and then panic at run time. A third silently shows the wrong text. A fourth is valid but is rejected at build time."
    artifacts:
      - path: "crates/uno-xamlc/src/emit/object.rs:440-462"
        issue: "A <Binding/> property element is assigned as an object instead of being passed to BindingOperations::set_binding. Panics with TypeMismatch on TextBlock.Text"
      - path: "crates/uno-xamlc/src/emit/resources.rs:920-922"
        issue: "The page version of assign does not convert a string resource. Border Width=\"{StaticResource PanelWidth}\" with an x:String panics with TypeMismatch; the loader gives 100"
      - path: "crates/uno-xamlc/src/emit/object.rs:530-543"
        issue: "ms-resource: attribute values are emitted as the literal URI text"
      - path: "crates/uno-xamlc/src/theme/reachable.rs:187-201"
        issue: "{ThemeResource SystemAccentColor}, which the loader resolves, is rejected at build time"
    missing:
      - "Emit set_binding for a Binding element, except on Setter.Value"
      - "Convert string resources in the page helper, as the theme-unit helper already does"
      - "Resolve ms-resource: values, or reject them with a position"
      - "Accept keys that framework_theming supplies"
      - "Compiled-versus-loader fixtures for each of these forms"
  - truth: "SC3: x:Bind function binding works"
    status: partial
    reason: "A function call whose last argument is a quoted literal fails to compile when theme selection is on, which the uno-xamlc CLI always sets. Plan 09-12 names this exact form, Format(Title, 'x'). The same input compiles with theme selection off. Every other SC3 clause is proven."
    artifacts:
      - path: "crates/uno-xamlc/src/theme/graph.rs:186-191"
        issue: "visit_keys sends x:Bind text to the generic markup parser, which fails with: unexpected ')'"
      - path: "tools/xtask/src/xaml_gen.rs:130-149"
        issue: "Both x:Bind jobs set theme: None, so CI never combines x:Bind with theme selection"
    missing:
      - "Use bind::parse_binding for x:Bind text in visit_keys, visiting only its options"
      - "A theme-enabled compile job that contains an x:Bind function call"
human_verification:
  - test: "Decide whether SC1's 'event wiring' clause is met by fixture pages"
    expected: "Either an override accepting fixture evidence, or a catalog page that uses an event attribute"
    why_human: "No catalog page has an event attribute, so the compiled catalog contains no generated event wiring. Generated wiring is proven on uno-xamlc fixtures and ported upstream pages. 09-04-PLAN.md:156 asks the verifier to accept that and flags it; the owner has not decided."
  - test: "Decide whether OneTime x:Bind may be evaluated during activation instead of on Loading"
    expected: "Either a recorded deviation, or a change to initialise bindings on Loading"
    why_human: "The code does what plan 09-05 specifies. WinUI and Uno initialise bindings on Loading, so a value set after construction and before the page loads appears there and not here. No deviation file records the difference."
---

# Phase 9: XAML Compiler and Theme Trimming Verification Report

**Phase Goal:** The same markup compiles to Rust as a second backend over the loader's IR, the compiled catalog is image-identical to the loader catalog, and the theme links by use.
**Verified:** 2026-12-25
**Status:** gaps_found
**Re-verification:** No, initial verification (merged 2026-12-20)
**Source checked:** branch `chore/verify-phase-9` at `a0c8a0db`; Rust source identical to `main` `8827d295`

**Verdict.** The goal is not fully met. Every gate and test the phase defined is green, including all 65 catalog image pairs, which are byte-identical. Those gates do not cover an open flyout, several XAML forms the loader accepts, or x:Bind combined with theme selection, and the compiled backend fails in each. The most visible failure is in the shipped page set: in the compiled catalog, "Show flyout" shows nothing.

## Goal Achievement

### Observable Truths

| # | Success criterion | Status | Evidence |
| --- | --- | --- | --- |
| 1 | Compiled catalog has `x:Name` fields, `InitializeComponent` and event wiring; images match the loader on every page and state | FAILED | **Holds:** 11 of 11 pages compile with no opt-out; fields and `initialize_component` are generated; 65 of 65 fresh image pairs are byte-identical. **Fails:** the open flyout on FlyoutsDialogs, a state the capture matrix leaves out, differs by 7,917 of 737,280 pixels. **Owner decision:** no catalog page has an event attribute. |
| 2 | Style, template, VSM, ThemeResource and part names behave identically; contract suite passes on both backends; theme flip updates compiled templates | FAILED | **Holds:** `contracts_loader_backend`, `contracts_compiled_backend`, `live_template_theme_flips_match_loader_pixels` and `compiled_pages_follow_loader_through_live_theme_changes` pass. **Fails:** the default Style and template of `FlyoutPresenter` are missing in the by-use build. |
| 3 | `x:Bind` modes, function binding, event binding, `x:Phase`; bad path fails with file, line and column | FAILED (partial) | **Holds:** OneTime default, OneWay, TwoWay, event binding, most function calls, `x:Phase` under ItemsRepeater, and positioned errors. **Fails:** a function call with a trailing quoted literal when theme selection is on. **Owner decision:** OneTime timing. |
| 4 | One IR from one front end, compared by a test; by-use theme smaller than whole theme | VERIFIED | `ir_equivalence.rs` 9 of 9, including `catalog_pages_ir_is_identical`. Fresh `size-report --check`: by-use 10,726,912 bytes and 58 units; whole theme 11,220,480 bytes and 112 units. |

**Score:** 1/4 success criteria verified (0 present but behaviour-unverified).

SC4 caveat: the by-use figure omits at least one unit the catalog needs. Both sizes must be measured again after the fix. The current difference is 493,568 bytes (4.4 %).

### Reproduced Findings

The parallel code review (`09-REVIEW.md`) found these by reading the source and had not run them. I reproduced each one with a scratch crate outside the repository, which links the workspace crates by path and uses `uno-xamlc.exe` output.

| # | Review ID | Input | Loader | Compiled |
| --- | --- | --- | --- | --- |
| 1 | CR-01 | Open the `FlyoutButton` flyout on the catalog's FlyoutsDialogs page | Styled presenter: Border, ScrollViewer, text | Default style not found, `Template` null, presenter has no children |
| 2 | CR-02 | `<TextBlock.Text><Binding ElementName="Src" Path="Text"/></TextBlock.Text>` | `hello` | Compiles, then panics: `compiled property: TypeMismatch` |
| 3 | CR-03 | `<x:String x:Key="PanelWidth">100</x:String>` with `Width="{StaticResource PanelWidth}"` | 100 | Compiles, then panics: `compiled property: TypeMismatch` |
| 4 | WR-01 | `Text="ms-resource:Greeting"` | `Hi` (`ms_resource_attribute_resolves_through_the_resource_loader` passes) | Emits the literal text `ms-resource:Greeting` |
| 5 | WR-02 | `{ThemeResource SystemAccentColor}` | `#FF0078D7` | Build error: `no local resource or Fluent unit defines 'SystemAccentColor'` |
| 6 | WR-03 | `{x:Bind Join(Title, 'x')}` | n/a | Theme selection off: compiles. On, as the CLI always is: build error `5:34: markup extension: unexpected ')'` |
| 7 | WR-05 | `{x:Bind Title}`, with `set_title` called after activation and before the page is shown | n/a | OneTime target stays empty; the OneWay target updates |

**Cause of row 1.** I opened every flyout, drop-down and popup that the catalog pages expose through a `Flyout`, `IsDropDownOpen` or `IsOpen` property, in the Light theme, with three builds: loader, by-use and whole theme.

- The by-use flyout differs from the loader by 7,917 pixels. That is the same number that separates the loader's open and closed states, so the compiled flyout draws nothing.
- With all 112 units the difference is 0, which makes trimming the cause.
- The other opened popups match in all three builds: ComboBox, MenuFlyout, CommandBar and the NavigationView menu flyouts.
- The TextInput page never became idle in this sweep, in any of the three builds, so its popups are unchecked. ContentDialog, tooltips and date or time pickers were not opened.
- A page containing only a `Slider`, and one with a `ToolTipService.ToolTip` attribute, also compile without the ToolTip unit. The catalog itself does include that unit.

**Row 7 is not counted as a failure.** Plan 09-05 specifies this timing and `tracer_xbind_onetime_and_bad_path` covers it. It is an unrecorded difference from upstream. WinUI hooks `Loading += bindings.Loading` (`CSharpPagePass2.tt:300` and `:991`, `14364e6c`). Uno does the same (`XamlFileGenerator.cs:1182`, `2644c82a6f`).

**Review findings not reproduced.** WR-04, WR-06, WR-07 and WR-08 were not run and are not counted here. See `09-REVIEW.md`.

### Required Artifacts

| Artifact | Status | Details |
| --- | --- | --- |
| `crates/uno-xamlc` (library and CLI) | VERIFIED, with defects | Substantive and wired through `xtask xaml-gen` and `xaml-check`; `#![forbid(unsafe_code)]`; no new external dependency |
| `crates/uno-xaml/src/front_end.rs` | VERIFIED | `parse_and_fold` is used by the loader and the compiler |
| `apps/catalog/src/generated/` | VERIFIED | Regenerating into a scratch directory gives identical output; a one-word page edit is reported as drift |
| `apps/catalog/src/generated/theme.rs` | INCOMPLETE | Wired, but the unit list lacks `FlyoutPresenter` |
| `crates/uno-theme-fluent/src/compiled/` | VERIFIED | 112 units; the whole set matches the loader theme |
| `baseline/theme-size-09.json` | VERIFIED | Internal record, `published_claim: false` |

`verify.artifacts` reports five directory artifacts as "not a file". The directories exist and have content.

### Key Link Verification

`verify.key-links` cannot resolve Rust module paths, so I traced the links by hand.

| From | To | Status |
| --- | --- | --- |
| `XamlReader::load_with_options` | `parse_and_fold` | WIRED (`loader.rs:129-141`) |
| `uno_xamlc::front_end` | `parse_and_fold` | WIRED (`front_end.rs:9`) |
| Catalog `compiled` feature | generated pages and by-use theme | WIRED; `load_into` makes no loader call, so the image comparison is genuine |
| Page activation | generated `initialize_component` | WIRED through `PageOverrides` |
| Event attribute | `add_handler` with a slot id | WIRED on fixtures; no catalog use |
| `<Binding/>` element | `BindingOperations::set_binding` | NOT WIRED (`emit/object.rs:440-462`) |
| `Flyout` type | `FlyoutPresenter` style unit | NOT WIRED (`theme/reachable.rs:67-86`) |

### Data-Flow Trace (Level 4)

| Artifact | Data | Status |
| --- | --- | --- |
| Compiled pages | Object graph built by generated code | FLOWING |
| By-use theme | Selected unit builders | PARTIAL: styles for framework-created controls are missing |
| x:Bind OneWay and TwoWay | Code-behind fields and notifications | FLOWING |
| x:Bind OneTime | Code-behind fields | FLOWING, but only values present at activation reach the target |

### Checks Run for This Report

All were run on this machine on 2026-12-25. Every command exited 0.

| Check | Result |
| --- | --- |
| `cargo test -p uno-xaml -p uno-xamlc` | All pass, 0 ignored |
| `cargo test -p uno-theme-fluent --features compiled` | All pass |
| `goldens_catalog`, loader build | 13 passed |
| `goldens_catalog`, `--features compiled` | 13 passed |
| `image-diff --compare-dirs` (compiled against loader) | 65 PASS, 0 differing pixels; all 130 files newer than the start of the run; `cmp` confirms 65 byte-identical pairs |
| `compiled_theme_flip` | 1 passed (11 pages, 4 theme steps) |
| `compiled_reachability` | 3 passed; 4 passed with `whole-theme` |
| `catalog_pages`, `--features compiled` | 24 passed |
| `theme_units`, `--features whole-theme` | 14 passed |
| `xaml-check`, `template-contract --check`, `stub-gate`, `xaml-strict`, `core-purity`, `skia-gate`, `corpus-unknowns --check` | Pass |
| `port-status --check`, closed phases 1 to 9 | Pass, with `--test-log target/close10/workspace-test.log` (today's log: 4,882 passed, 0 failed, 1 ignored) |
| `size-report --check` | Pass; both dist builds relinked |

I did not rerun the full workspace suite, as instructed. `port-status` starts that suite when it has no `--test-log`. My first attempt did so, and I stopped it after about a minute.

CI run [51727200568](https://github.com/kazo0/uno-rust/actions/runs/51727200568) on `8827d295` is green in all 10 jobs, including the Phase 9 steps on Windows and Ubuntu.

### Probe Execution

SKIPPED. The phase declares no `probe-*.sh` scripts.

### Requirements Coverage

| Requirement | Plans | Status | Evidence |
| --- | --- | --- | --- |
| XAML-05 | 09-02 to 09-07, 09-09 to 09-11, 09-14 to 09-16 | BLOCKED | The compiler exists and works widely; reproduced failures 1 to 5 |
| XAML-06 | 09-01, 09-07, 09-08 | SATISFIED | One front end; IR comparison passes |
| BIND-03 | 09-05, 09-12, 09-13 | BLOCKED (partial) | Reproduced failure 6; row 7 awaits an owner decision |

No requirement is orphaned. `REQUIREMENTS.md` lists all three as Pending (lines 258, 264 and 265). XAML-06 can be marked complete; the other two should wait.

### Prohibitions

The plans flag all their prohibitions as `unverified`. I checked each group against the code.

| Prohibition group | Result | Evidence |
| --- | --- | --- |
| No second parser, no new external crate, narrow public surface (09-01, 09-08) | Holds | No `roxmltree` or scanner in `uno-xamlc`; `Cargo.lock` adds only workspace crates |
| No build-script or proc-macro generation, no hand edits, no XAML text in Rust, no `on_created` (09-02, 09-09) | Holds | `xaml-check` clean; text search |
| Live ThemeResource, one template mechanism, no ControlTemplate x:Bind (09-03, 09-13) | Holds | Theme flip tests; diagnostics tests |
| No stored closures; context pointer never dereferenced (09-04) | Holds | `emit/events.rs` uses an integer slot id |
| OneTime default; bad paths fail in the compiler (09-05) | Holds | CLI probes |
| No source scan; no hand-written unit list (09-06) | Holds | The type list is explicit JSON. It includes `FlipViewItem`, a hand-added workaround for the same cause as gap 1 |
| No loosened tolerance, no golden rewrites, no leftover `awaiting:phase9` (09-07) | Holds | Policies unchanged; golden changes in the period come from Phase 8 commits |
| No weakened upstream assertion, no edited upstream XAML (09-08, 09-09, 09-14) | Holds in the sample | 54 fixtures match upstream apart from the provenance comment. A script matched 105 of 108 ported tests; 28 have fewer literal assertion calls. I compared 8 of those by hand and all use loops or helpers with the same checks |
| No markup text spliced into Rust (09-10) | Holds | Typed helpers with `{:?}` escaping |
| No silent loader fallback; per-profile output (09-11) | Holds | `xamlc-coverage.json` lists all 11 pages as compiled |
| One notification system; no borrow across callbacks (09-12) | Holds | `Changes::notify` works on a snapshot |
| No size claim, default build unchanged, no page opt-out (09-15) | Holds | Record is internal; no claim found in the docs |
| Loader theme and `install()` unchanged (09-16) | Holds | The code change factors out `parse_options()`; the `build.rs` change is comments only |

### Decision Coverage

The decision check reports 13 of 13 trackable `09-CONTEXT.md` decisions as honoured. It is a reference check, not a behaviour check. D-08's promise that trimming cannot cause a missing style is broken by gap 1, and D-13's rule that unsupported constructs fail with a position is broken by gap 3.

### Test Quality Audit

- **Blind spot, popups.** The capture matrix and `compiled_reachability` never open a popup. State sheets cover 6 of the 11 pages.
- **Blind spot, job settings.** The x:Bind fixture jobs disable theme selection, while the CLI always enables it.
- **Blind spot, backend parity.** IR equality is compared, but no systematic test compares what the two backends do with the same small XAML inputs. That is how gap 3 went unnoticed.
- No `#[ignore]` tests and no circular golden were found.

### Anti-Patterns Found

No `TBD`, `FIXME` or `XXX` markers and no stubs were found in Phase 9 files.

| File | Issue | Severity |
| --- | --- | --- |
| `crates/uno-xamlc/src/emit/object.rs:486-490` | x:Bind inside a page's `x:Load` subtree is rejected with a misleading message ("requires a Page or UserControl"). WinUI allows it. The limit is recorded only in `09-12-SUMMARY.md` | Warning |
| `crates/uno-xamlc` | `x:DefaultBindMode` is rejected as an unknown member, and this is not documented | Warning |
| `tracking/deviations/09-13-xbind-templates.md` | ListView and GridView apply all x:Phase phases at once. This is recorded as a deviation but is absent from `deferred-items.md` | Info |
| `09-VALIDATION.md` | Still `status: draft` with every row pending | Info |

### Human Verification Required

**1. Event wiring in SC1**

**Test:** Decide whether fixture evidence satisfies the "event wiring" clause.
**Expected:** An override in this file, or a catalog page with an event attribute.
**Why human:** Catalog handlers are written by hand in Rust for both builds (`apps/catalog/src/shell.rs:73` and `:159`, `settings.rs:149`). Generated wiring works on fixtures (`tracer_click_handler_wired`, 5 ported event tests). Accepting that is a change to the criterion, which is the owner's call.

To accept it, add:

```yaml
overrides:
  - must_have: "Compiling the catalog's XAML at build time yields Rust with event wiring"
    reason: "Catalog pages have no event attributes; wiring is proven on fixture and ported upstream pages"
    accepted_by: "{name}"
    accepted_at: "{ISO timestamp}"
```

The override covers only this clause. SC1 still needs gap 1 closed.

**2. OneTime x:Bind timing**

**Test:** Decide whether OneTime bindings may be evaluated during activation.
**Expected:** A recorded deviation in `tracking/deviations/`, or bindings initialised on `Loading`.
**Why human:** The implementation matches its plan but not WinUI or Uno, and fidelity trade-offs are the owner's call.

### Gaps Summary

Four gaps, with two root causes:

1. **Theme selection is incomplete.** It does not know which controls the framework creates (gaps 1 and 2), which keys the framework supplies (part of gap 3), or how to read x:Bind function calls (gap 4).
2. **The emitter does not match all of the loader's value handling.** Binding elements, string resources and `ms-resource:` values are treated differently (the rest of gap 3).

No later phase in the roadmap covers any of these, so none is deferred.

---

_Verified: 2026-12-25_
_Verifier: Claude (gsd-verifier)_

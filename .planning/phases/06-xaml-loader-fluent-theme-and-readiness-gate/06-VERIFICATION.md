---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
verified: 2026-12-18T21:30:00Z
status: gaps_found
score: 4/5 success criteria verified (SC2 fails as written); 12/12 requirement IDs accounted for; 2 project CI gates red
tree: main @ 95472d1 (plus uncommitted .planning/state, config and TOOLCHAIN.md edits, none of them code)
gaps:
  - id: G-06-01
    criterion: "ROADMAP SC2"
    kind: scope
    summary: "The parsed corpus is Uno.UI.FluentTheme (114 files + 1 generated merged dictionary + Material AppBarButton.xaml), not 'Themes (127 files) and Toolkit (49 files)'. The ranked unknowns report holds 142 names: 74 deferred-v2, 68 not (6 phase-7, 38 phase-8, 24 unscheduled: Pivot, WinUI ScrollView). SC2 asks for a report that contains only deferred-v2 controls."
    evidence: "tracking/xaml-unknowns-baseline.txt; tracking/deviations/06-09-unknowns-baseline-scope.md; 06-CONTEXT.md 'Deferred' (Toolkit corpus); `cargo xtask corpus-unknowns --check` -> '142 names, all in baseline'"
    closure: "Owner decision. Either (a) accept an override that amends SC2 to 'Fluent corpus; baseline classed deferred-v2 / phase-7 / phase-8 / unscheduled and ratcheting', moving the Toolkit corpus and the full Uno.Themes corpus to Phase 8-9, and scheduling Pivot / WinUI ScrollView in a tier or v2; or (b) keep SC2 and add those types to the API model before Phase 7."
  - id: G-06-02
    criterion: "CI gate (port-status) / project rule 'upstream tests ported with the code'"
    kind: tracking
    summary: "`cargo xtask port-status --check` exits 1 with 21 violations, all 'awaiting:<completed plan>'. 19 of 21 name Phase 6 plans (06-07 x4, 06-08 x3, 06-09 x12); 2 name 06-04 and come from Phase 5 inventories. Phase 6 plans promised these rows and completed without porting or re-dispositioning them."
    evidence: "port-status output 2026-12-18 (Given_Flyout, Given_MenuFlyout, Given_ToolTip, Given_ElementTheme, Given_ResourceDictionary incl. When_External_Source_Miscased, When_XamlControlsResources, When_Created_From_Local_Source_In_Codebehind[_Ensure_Lazy]); deferred-items.md 06-05..06-10"
    closure: "One gap-closure plan: port each row or give it a new disposition (e.g. awaiting:phase7:<reason>), so that port-status --check is green. Cheap; no design change."
  - id: G-06-03
    criterion: "CI gate (size budget, TOOL-05)"
    kind: owner-decision
    summary: "`cargo xtask size`: x86_64-pc-windows-msvc actual=4289536 max=4262400, OVER BUDGET by 27136 bytes. Phase 5 closed at delta=+0, so the growth is from Phase 6. The 06-09 SUMMARY measured the pre-06-09 tree (3542f6a) at +25088, and 06-09 added 1024. The MSVC toolset also moved from 14.51 to 14.52 during the phase (uncommitted TOOLCHAIN.md edit), which may account for part of it. That was not measured."
    evidence: "size-budget.toml max_bytes=4262400 (05-30); cargo xtask size output 2026-12-18"
    closure: "The owner applies G-01 (extend, never trim) to the measured value with a dated reason line, as was done in 04/05, or asks for an investigation first."
overrides_applied: 1
overrides:
  - must_have: "Themes (127) and Toolkit (49) corpus parse into the IR; platform prefixes and mc:Ignorable resolve per platform id; every unknown is in a ranked report that contains only deferred v2 controls"
    reason: "Narrowed by owner decision (G-06-01): the parsed corpus is the Fluent corpus as landed (114 Uno.UI.FluentTheme files, the generated merged themeresources.xaml and Material AppBarButton.xaml); the Uno.Themes and Toolkit corpora are not vendored; the unknowns report is fully attributed (deferred-v2 / phase-7..phase-10) and ratcheting, enforced by `cargo xtask corpus-unknowns --check`; see tracking/deviations/06-11-sc2-scope-override.md."
    accepted_by: "Steve Bilogan"
    accepted_at: "2026-12-18T00:00:00Z"
human_verification:
  - "APP-05 member table and UNO_ERR_NOT_SUPPORTED list were decided by the orchestrator under the 06-CONTEXT delegation while the owner was away (tracking/deviations/06-08-app05-unsupported-members.md). Owner review pending, including UISettings.GetDisplayRange (in the approved table but not a real WinRT member, so it was not implemented) and Launcher.LaunchFileAsync always returning NotSupported."
  - "SC5 says 'live-object counters at zero'. The C gate gets live handles to 0, and live objects back to the baseline taken after launch and one warm-up frame. The first frame leaves 7-8 unidentified thread-lifetime framework objects (deferred-items 06-10), and the launched Application/Window are part of that baseline. Owner to accept this reading or ask for the caches to be identified."
  - "WR-08 (skipped): the xaml-strict gate does not materialize the Fluent merged dictionary's lazy entries. A trial that did reported ~1,900 findings (System*Color keys, unresolved StaticResource aliases). SC3 is met by the four checked-in unresolved fixtures, but the corpus-wide 'loads clean' check is close to vacuous."
  - "WR-05 (skipped): attribute-value prefixes resolve against the first document-wide xmlns declaration, not the in-scope one. Needs a planned refactor of the node model."
  - "WR-09 (partial): the Win32 host still runs input dispatch, the dispatcher pump and app.frame under the CORE RefCell borrow."
---

# Phase 6: XAML Loader, Fluent Theme and Readiness Gate — Verification

**Goal:** Real WinUI XAML (the Fluent `generic.xaml` and the Themes templates) loads at runtime into the Rust object model, a templated Button reacts to input, an application launches, and the C ABI proves it can host a foreign subclass before the control wave starts.

**Verdict: gaps_found.** The goal is achieved in substance. Fluent XAML loads at runtime, the Fluent-templated Button walks its visual states on real pointer input, an Application subclass launches a Window, and a pure C program hosts a foreign Control subclass end to end. SC2 is not met as written (corpus scope, and the unknowns report is not deferred-v2 only). Two project CI gates are red on `main`: `port-status --check` (stale Phase 6 tracking rows) and `size` (+27 KB over budget). All three gaps need either a small closure plan or an owner decision. None of them needs object-model work, so the SC5 condition "if it fails, the object model changes before Phase 7" is not triggered.

## Commands run (main checkout, `X:/src/uno-rust`, this session)

| Command | Result |
|---------|--------|
| `cargo test --workspace` | **2652 passed, 0 failed**, 1 ignored (a doctest ` ```ignore ` block in `crates/uno-element/src/control_template.rs`, not a test stub) |
| `cargo run -q -p api-gen -- check` | exit 0 |
| `cargo xtask capi-header-check` | exit 0, `capi-header-check: ok` |
| `cargo xtask capi-readiness-gate` | exit 0; all checks `ok`, incl. `live_handles_zero`, `live_objects_back_to_start`, `stale_handle_after_teardown` |
| `cargo xtask stub-gate` | exit 0 |
| `cargo xtask core-purity` | exit 0 |
| `cargo xtask xaml-strict` | exit 0 |
| `cargo xtask corpus-unknowns --check` | exit 0, `142 names, all in tracking/xaml-unknowns-baseline.txt` |
| `cargo xtask port-status --check` | **exit 1, 21 violations** (G-06-02) |
| `cargo xtask size` | **exit 1, OVER BUDGET by 27136 bytes** (G-06-03) |

The orchestrator's numbers (2652/0, the green gates, and port-status and size red) match what I measured. CI wires `xaml-strict`, `corpus-unknowns --check`, `port-status --check`, `size` and `capi-readiness-gate` (`.github/workflows/ci.yml` lines 51, 56, 70, 78, 164), so CI on `main` would be red for the two failing gates.

## Success criteria

| # | Criterion | Status | Evidence |
|---|-----------|--------|----------|
| 1 | Material `AppBarButton.xaml` and the Fluent Button section load through `XamlReader.Load`, `Application.LoadComponent` and dictionary-from-URI; the templated Button changes visual state on hover, press, focus and disabled with WinUI's exact part and state names | **VERIFIED** | `crates/uno-theme-fluent/tests/corpus.rs` `material_app_bar_button_loads_through_xaml_reader_and_load_component` (XamlReader.Load, LoadComponent, LoadComponent-into, all via `ms-appx:///`; parts Root/AppBarButtonInnerBorder/ContentRoot/ContentViewbox/IconPresenter/ContentPresenter and the 4 states present) and `fluent_button_section_loads_from_uri_and_from_the_registered_dictionary` (`load_dictionary_from_uri`, merged dictionary, registered generic). `template_contract.rs` `button_pointer_input_drives_the_fluent_visual_states`: real `window_input` pointer events drive Normal → PointerOver → Pressed (FocusState::Pointer) → PointerOver → Disabled → Normal, and check `ContentPresenter.Background` against `ButtonBackground*` theme brushes. Focus: the pinned Fluent template has no Focused state (the test asserts this). Focus is expressed by the `UseSystemFocusVisuals=True` / `FocusVisualMargin=-3` setters, asserted live by `focus_visual_setters_are_the_focus_contract`. This reading matches the upstream template and is recorded in `tracking/deviations/06-09-minimal-button.md`. Material's `Ripple` is registered as a dynamic ContentControl for the test; Material's template is loaded and checked by name only, not driven by input. |
| 2 | Themes (127) and Toolkit (49) corpus parse into the IR; platform prefixes and `mc:Ignorable` resolve per platform id; every unknown is in a ranked report that contains **only deferred v2 controls** | **FAILED as written** (G-06-01) | Met: the 114 vendored Fluent files parse under the default profile (`every_vendored_file_parses_under_the_default_profile`). Conditional namespaces are checked in the 4 files that have them at the pin (`conditional_namespace_files_keep_the_expected_branch`). `mc:Ignorable` / `win`/`not_win` and the Skia/WASM profiles are covered by `crates/uno-xaml/tests/conditional.rs` (06-03). The ranked report and its gate exist and ratchet (`corpus_unknowns.rs` tests for new and stale names). Not met: the Toolkit corpus is not parsed (deferred in 06-CONTEXT); the 134-file Uno.Themes library is not parsed (only AppBarButton.xaml); 68 of 142 baseline names are phase-7/phase-8/unscheduled, not deferred-v2. |
| 3 | Parse error reports file/line/column as `XamlParseException`; strict mode turns unresolved `Storyboard.TargetName`, `TemplateBinding`, `ThemeResource` key or VSM state into a failing CI check | **VERIFIED** (with WR-08 caveat) | `crates/uno-xaml/tests/diagnostics.rs` (positioned exception, `file:line:column` format; each of the 4 kinds records in strict mode and is permissive by default; the strict flag comes only from the host). `tools/xtask/src/xaml_strict.rs` unit tests `unresolved_theme_resource_fails_at_load`, `unresolved_template_binding_fails_on_apply`, `unresolved_storyboard_target_fails_on_go_to_state`, `unresolved_visual_state_fails_on_go_to_state` show the gate fails on each kind. CI runs `cargo xtask xaml-strict`. The C ABI maps parse errors to `UNO_ERR_XAML_PARSE` with `<string>:1:…` (readiness gate `xaml_parse_error_positioned`). Caveat: WR-08, the corpus check does not materialize lazy entries. |
| 4 | Application subclass launches a Window and loads `ms-appx:///` resources; `x:Uid` localises from `.resw`; `x:Load` realises on `FindName`; Clipboard, UISettings, DisplayInformation, Launcher, ApplicationData, ResourceLoader callable; unsupported areas return typed NotSupported | **VERIFIED** | `crates/uno-element/tests/application.rs` (OnLaunched fills the core Window, which binds to a root; Activate/Closed/SizeChanged; Exit closes). `Application::load_component` via `ms-appx:///` in corpus.rs. `crates/uno-xaml/tests/resources.rs` (`tracer_xuid_sets_text_block_text_from_resw`, x:Uid overrides, attached/using-qualified members, `ms-resource:`, traversal refused, strict diagnostics). `crates/uno-xaml/tests/deferred.rs` (x:Load=False / DeferLoadStrategy=Lazy → stub; FindName realises, same object on repeat; template-part realisation). `crates/uno-appmodel/tests/appmodel.rs` covers the APP-05 members headlessly. `crates/uno-capi/tests/capi.rs` `every_unsupported_member_returns_not_supported_naming_type_member` checks that model flags equal the approved list, -13 at the ABI, `uno_last_error` naming `Type.Member`, and the Rust `ApiError::NotSupported`. The member table needs owner review (human_verification). |
| 5 | C program (no Rust, no C#) subclasses `Control` with `on_measure` and a `Foreign` custom property, loads a template from XAML text, binds to a foreign view-model, handles `Click`, tears down with live-object counters at zero | **VERIFIED** (counter nuance) | `tests/c/readiness_gate.c` (363 lines, compiled against generated headers only), run by `cargo xtask capi-readiness-gate` (green here; CI line 164). It registers a foreign Application → `uno_application_start` → `on_launched_ran`. It registers a Control subclass with `UNO_SLOT_MEASURE_OVERRIDE` (`measure_callback_invoked`, available width 200 from a real window frame) and OnApplyTemplate, plus a `UNO_VALUE_KIND_FOREIGN` property (set/get/released once). It creates the subclass from XAML by `using:` name, loads a ControlTemplate from text, sets `{Binding Name}` on a foreign bindable DataContext and follows a host change, and handles Click subscribe/raise/unsubscribe via `UNO_EVENT_BUTTONBASE_CLICK`. At teardown, `live_handles_zero` passes and `live_objects_back_to_start` passes against a post-launch, post-warm-up baseline (see human_verification). The Rust test `bases_every_abi02_base_is_subclassable` covers all nine ABI-02 bases. |

## Requirement traceability

Every phase requirement ID is claimed by at least one plan's frontmatter and is marked Complete for Phase 6 in `REQUIREMENTS.md`. No ID is orphaned and none is extra.

| ID | Plan(s) | Status | Note |
|----|---------|--------|------|
| XAML-01 | 06-01 | Satisfied | `crates/uno-xaml/{scanner,parser,node,namespace,type_registry}.rs`, `tests/parse.rs`; roxmltree owner-approved (D-15, TOOLCHAIN.md) and confined to `scanner.rs` |
| XAML-02 | 06-02 | Satisfied | `markup_extensions.rs`, `tests/markup_extensions.rs`; WR-10 fix converts custom-extension args. WR-05 (prefix scoping) open |
| XAML-03 | 06-03 | Satisfied | `namespace.rs` keep/skip before resolution; `tests/conditional.rs`; deviation 06-03 |
| XAML-04 | 06-04 | Satisfied | `object_writer.rs`, `loader.rs`, `tests/{loader,templates,dictionary}.rs`; `SourceLoadPhase6` removed (no occurrences) |
| XAML-07 | 06-05 | Satisfied | see SC3 |
| TMPL-06 | 06-06 | Satisfied | `element_stub.rs`, `deferred.rs`; WR-06 fix extends materialisation to content hosts. The name-restore path is untestable today |
| RES-07 | 06-07 | Satisfied | `uno-appmodel/{resw,resource_loader,application_languages}.rs`, `uno-xaml/xuid.rs`; CR-01 (stack overflow) fixed with regression test |
| RES-06 | 06-09 | Satisfied (requirement text) / SC2 gap | The requirement ("Fluent theme consumed as XAML data") is met. The SC2 corpus and report wording is not (G-06-01) |
| APP-01 | 06-08, 06-10 | Satisfied | Rust and C launch through `start_with_object` (one path) |
| APP-05 | 06-08 | Satisfied, owner review pending | CR-02 (`ms_appdata` backslash traversal), WR-02 (launcher `file:`/drive), WR-03, WR-04 fixed. Win32 clipboard/launcher have no automated test (they would touch the real OS) |
| ABI-02 | 06-10 | Satisfied | nine bases, callbacks, C gate |
| ABI-04 | 06-10 | Satisfied | `uno_type_by_name`, `uno_register_type/class/property`, assignability, XAML activation of host types (capi.rs tests and C gate `type_by_name`, `xaml_creates_foreign_control`) |

## Must-have and prohibition spot checks

- Corpus is embedded through a generated `include_str!` table (`crates/uno-theme-fluent/build.rs:64`). It is not inlined and not compiled to Rust (Pitfall 10, XAML-05 kept for Phase 9). The merged `themeresources.xaml` is regenerated and its provenance recorded (`tracking/deviations/06-09-fluent-corpus-provenance.md`, `corpus/README.md`). 115 `.xaml` files are on disk under `corpus/` (114 Uno + Material).
- No `todo!()` / `unimplemented!()` in `uno-xaml`, `uno-capi`, `uno-appmodel`, `uno-theme-fluent`, and `stub-gate` is green.
- `SourceLoadPhase6` is gone from `crates/`.
- Every ABI-02 base is subclassable in the Rust test, and Page/Selector vtables exist (06-10).
- Review: CR-01 and CR-02 are fixed with regression tests. 10 of 12 Critical/Warning findings are fixed, and WR-05 and WR-08 are skipped with reasons (06-REVIEW-FIX.md). The IN-01..IN-07 findings remain open as Info.

## Known open items (not blocking the goal; already logged in deferred-items.md)

- XAML whitespace collapsing (`xml:space`, mixed inline runs): 3 TextBlock rows are `awaiting:phase9:xaml-whitespace`.
- Default text foreground brush and theme-change refreeze: `awaiting:phase7:default-text-brush`.
- `ContentControlThemeFontFamily` (a framework resource outside Uno.UI.FluentTheme) is unresolved. It is listed in the template-contract `framework_keys`.
- `ENUM_LIGHTDISMISSOVERLAYMODE_ON` compares a member id where it should compare a value (`popup.rs:803`, `popup_root.rs:343`). This is latent and will bite once the value is set from XAML.
- Foreign-class callback chaining and object-valued foreign-bindable properties are not supported yet (06-10 notes).

## Recommendation

Run a short gap-closure plan for G-06-02: port or re-disposition the 21 stale rows. Get owner decisions on G-06-01 (override SC2 wording or extend scope) and G-06-03 (G-01 budget extension). Then re-verify. Phase 7 needs no object-model change from this phase's results.

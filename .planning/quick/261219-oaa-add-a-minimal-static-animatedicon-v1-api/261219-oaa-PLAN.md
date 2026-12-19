---
phase: quick-261219-oaa
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - api/sources/overrides.json
  - api/model/ids.lock
  - api/model/uno-api.json
  - crates/uno-meta/src/generated.rs
  - bindings/c/uno.h
  - crates/uno-element/src/icons/animated_icon.rs
  - crates/uno-element/src/icons/mod.rs
  - crates/uno-element/tests/icons.rs
  - crates/uno-theme-fluent/tests/corpus.rs
  - crates/uno-theme-fluent/tests/contract/CheckBox.json
  - crates/uno-theme-fluent/tests/contract/ProgressRing.json
  - tracking/xaml-unknowns-baseline.txt
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/AnimatedIcon/AnimatedIconTests.mux.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AnimatedIcon.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CheckBox.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/IconSource/IconSourceApiTests.mux.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
  - tracking/deviations/08-02-checkbox-fluent-style-animated-icon.md
  - tracking/deviations/08-03-progress-ring-lottie.md
  - tracking/deviations/08-09-combo-box-deviations.md
autonomous: true
requirements: [CTRL-02, CTRL-03]

estimate:
  tokens: 140000
  raw_tokens: 110000
  tasks: 3
  confidence: low

must_haves:
  truths:
    - "Microsoft.UI.Xaml.Controls.AnimatedIcon exists in the API model (base IconElement, FallbackIconSource, MirroredWhenRightToLeft, attached State) with ids appended after the current maximum and no existing id changed"
    - "An AnimatedIcon with a FallbackIconSource shows the element that IconSource::create_icon_element builds for that source, and swaps it when FallbackIconSource changes (AnimatedIcon.cpp SetRootPanelChildToFallbackIcon)"
    - "AnimatedIcon.State is a settable/gettable attached string property; on load an icon with no State copies the nearest ancestor's State and follows that ancestor's changes (AnimatedIcon.cpp OnLoaded)"
    - "Loading the Fluent theme no longer reports AnimatedIcon in uno_theme_fluent::dropped_entries() or as a deferred unknown type; DefaultCheckBoxStyle, NavigationView PaneToggleButtonStyle and DefaultComboBoxStyle resolve and their CheckGlyph/Icon/DropDownGlyph template part is an AnimatedIcon (not a placeholder ContentControl)"
    - "No Lottie/AnimatedVisualPlayer rendering is added: Source (IAnimatedVisualSource2), AnimatedIconSource and the animatedvisuals:* sources stay deferred-v2 REND-05"
  artifacts:
    - path: crates/uno-element/src/icons/animated_icon.rs
      provides: "AnimatedIcon vtable, FallbackIconSource child swap, State attached property and ancestor propagation"
    - path: api/sources/overrides.json
      provides: "add_type patch for Microsoft.UI.Xaml.Controls.AnimatedIcon citing AnimatedIcon.idl:15"
    - path: crates/uno-theme-fluent/tests/contract/CheckBox.json
      provides: "CheckBox Fluent template contract (only if the suite passes with it)"
  key_links:
    - from: crates/uno-element/src/icons/mod.rs
      to: crates/uno-element/src/icons/animated_icon.rs
      via: "AnimatedIcon::class_vtable() in ICON_VTABLES, sorted by TypeIndex (activation finds it, so uno-xaml activates controls:AnimatedIcon)"
    - from: crates/uno-element/src/icons/animated_icon.rs
      to: crates/uno-element/src/icons/icon_source.rs
      via: "IconSource::create_icon_element + icon_element::set_child_element/remove_child_element"
    - from: tracking/xaml-unknowns-baseline.txt
      to: tools/xtask/src/corpus_unknowns.rs
      via: "cargo xtask corpus-unknowns --check (stale AnimatedIcon lines removed)"
---

<objective>
Promote a minimal static `AnimatedIcon` into v1 (owner decision 2026-12-19) so the Fluent styles that use it as a glyph load with a real icon instead of being dropped or getting a placeholder `ContentControl`.

Static only: AnimatedIcon renders its `FallbackIconSource` through the existing icon-source path; `AnimatedIcon.State` is stored and propagated from ancestors as upstream does on load; there is no `Source`/Lottie/AnimatedVisualPlayer rendering (REND-05 stays v2).

Purpose: Fluent CheckBox, NavigationView PaneToggleButton and ComboBox drop-down glyph render as in WinUI's fallback path; CheckBox (and ProgressRing if it now applies) get template contracts; tracker rows blocked only by AnimatedIcon are re-dispositioned.
Output: API-model type, `crates/uno-element/src/icons/animated_icon.rs`, tests, updated baseline/contracts/tracker/deviations.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@.claude/CLAUDE.md
@.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-01-SUMMARY.md
@tracking/README.md
@tracking/deviations/08-02-checkbox-fluent-style-animated-icon.md
@tracking/deviations/08-03-progress-ring-lottie.md
@tracking/deviations/08-09-combo-box-deviations.md
@crates/uno-element/src/icons/icon_source_element.rs
@crates/uno-element/src/icons/mod.rs

Facts gathered at planning time (HEAD 4be8d85):
- Upstream is `X:\src\microsoft-ui-xaml` at winui@14364e6c: `src/controls/dev/AnimatedIcon/AnimatedIcon.idl:15` (`unsealed runtimeclass AnimatedIcon : IconElement`, `[contentproperty("Source")]` at :14; members `IAnimatedVisualSource2 Source`, `IconSource FallbackIconSource`, `Boolean MirroredWhenRightToLeft`, static Get/SetState(String) + `StateProperty`) and `src/controls/dev/AnimatedIcon/AnimatedIcon.cpp` (699 lines; the upstream file is `AnimatedIcon.cpp`, there is no `_Partial`). Uno: `X:\src\uno` at uno@2644c82a6f `src/Uno.UI/UI/Xaml/Controls/AnimatedIcon/AnimatedIcon.cs` (+ `.Properties.cs`, `.Uno.cs`). Upstream tests: `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/AnimatedIcon/AnimatedIconTests.mux.cs` (10 tests: State propagation, foreground inheritance, Source transitions) and `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AnimatedIcon.cs`. Neither has a tracker inventory yet.
- `Foreground` is inherited from IconElement; nothing to add for it.
- Icon types register by adding a vtable to `ICON_VTABLES` in `crates/uno-element/src/icons/mod.rs` (sorted by TypeIndex); `activation.rs` and `uno-xaml/src/type_registry.rs` need no edit (the type registry is model-driven).
- `uno-xaml` (08-09) already turns an unknown template element into a placeholder `ContentControl` keeping its `x:Name`, and skips unknown members, under `drop_unresolved_entries` (object_writer.rs ~:505-560, ~:833-846, ~:1446-1456). So the AnimatedIcon element itself may no longer cause a whole-entry drop; the measurable delta of this plan is that the part becomes a real AnimatedIcon and the `controls:AnimatedIcon*` unknowns go away. Measure, do not assume.
- The AnimatedIcon element's content child (`<animatedvisuals:AnimatedAcceptVisualSource />`, etc.) is an unknown type targeting the omitted `Source` content property; it must be skipped (recorded deferred error) without failing the template. Verify this path holds once AnimatedIcon is a known type.
- ProgressRing's Fluent template (`corpus/.../ProgressRing.xaml:32`) has no AnimatedIcon; it uses `controls:AnimatedVisualPlayer`. AnimatedIcon does not unblock it. Only add `ProgressRing.json` if the contract suite already passes with the placeholder path.
- `tracking/xaml-unknowns-baseline.txt` has 15 lines mentioning AnimatedIcon (`grep -c AnimatedIcon` HEAD=15). Several generic `Property` lines (Width, Height, Margin, Foreground, ...) name AnimatedIcon as "first owner"; when AnimatedIcon resolves they either go stale or get re-attributed to another unknown owner per `cargo xtask corpus-unknowns` output.
- Tracker rows citing AnimatedIcon (HEAD counts): Given_CheckBox.cs.json 3, Given_ContentControl.cs.json 2, Given_NavigationView.cs.json 2, IconSourceApiTests.mux.cs.json 1 (AnimatedIconSourceTest), Given_ElementTheme.cs.json 2.
- Toolchain: `export PATH="$HOME/.cargo/bin:$PATH"` before cargo. Skia-backed tests need `.cache/nuget` or `UNO_SKIA_LIB` (see 08-01 SUMMARY) in a worktree.
- AVOID (concurrent executor 08-13): `tracking/upstream-tests/**/KeyboardAcceleratorTests.cs.json`, `crates/uno-element/src/commands/*`.
</context>

<tasks>

<task type="tracer">
  <name>Task 1: AnimatedIcon end to end: API model, icons vtable, fallback rendering, State</name>
  <files>api/sources/overrides.json, api/model/ids.lock, api/model/uno-api.json, crates/uno-meta/src/generated.rs, bindings/c/uno.h, crates/uno-element/src/icons/animated_icon.rs, crates/uno-element/src/icons/mod.rs, crates/uno-element/tests/icons.rs</files>
  <behavior>
    - AnimatedIcon::create() is an IconElement (is_assignable_from TYPE_ICONELEMENT) with no child until a FallbackIconSource is set and the icon applies its template / loads.
    - With FallbackIconSource = a SymbolIconSource, the icon's child is a SymbolIcon carrying that symbol; replacing it with a FontIconSource leaves exactly one child, a FontIcon (Given_AnimatedIcon When_FallbackIconSource_Changes_Then_Single_Fallback_Shown); clearing it removes the child.
    - Foreground set on AnimatedIcon reaches the fallback element the same way IconSourceElement's does (AnimatedIconTests ForegroundInheritsFromParent, fallback case).
    - AnimatedIcon::set_state/get_state round-trip on any DependencyObject; default is the empty string.
    - Loaded under a Grid whose State is "Hover": the icon's State becomes "Hover"; changing the Grid's State updates the icon; an icon with its own State keeps it; a non-AnimatedIcon child is not given a State; a Grid with no State propagates nothing (AnimatedIconTests SettingStateOnParent..., SettingStateOnGrandParent..., SettingStateOnParentDoesNotPropagateToChildNonAnimatedIcon, AddingAnimatedIconToGridWithoutAStateDoesNotPropogateState, CanSetStateOnAnimatedIconDirectlyWithoutPropagationToChild; Given_AnimatedIcon When_Ancestor_State_Changes_Then_Icon_State_Follows).
    - XAML `<AnimatedIcon><AnimatedIcon.FallbackIconSource><SymbolIconSource Symbol="Accept"/></AnimatedIcon.FallbackIconSource></AnimatedIcon>` loads through uno-xaml and shows the SymbolIcon.
  </behavior>
  <action>
API model (per owner decision 2026-12-19). Append one `add_type` patch to `api/sources/overrides.json` in the 08-01 RadioMenuFlyoutItem style: name `Microsoft.UI.Xaml.Controls.AnimatedIcon`, kind class, base `Microsoft.UI.Xaml.Controls.IconElement`, flags `activatable` (unsealed: follow how 08-01 transcribed other unsealed controls/dev classes), properties `FallbackIconSource` (value_type `Microsoft.UI.Xaml.Controls.IconSource`, `dp_handle_public`), `MirroredWhenRightToLeft` (bool, `dp_handle_public`), and attached `State` (string, flags `attached` + `dp_handle_public`, target_type `Microsoft.UI.Xaml.DependencyObject` as the IDL Get/Set signature takes DependencyObject). Omit `Source` because `IAnimatedVisualSource2` is a Lottie interface (REND-05, v2) that is not in the model; say so in the patch `reason`, which must cite `winui@14364e6c src/controls/dev/AnimatedIcon/AnimatedIcon.idl:15` and this quick task. Read the IDL yourself and confirm every name/type before writing. Regenerate with `cargo run -p api-gen -- generate`; confirm `git diff api/model/ids.lock` only adds lines (new ids above the current max, none changed) and that generated.rs / uno-api.json / `bindings/c/uno.h` changed accordingly (re-run whatever generator `cargo xtask capi-header-check` reports as out of date).

Rust port: create `crates/uno-element/src/icons/animated_icon.rs` with the standard header (`//! Port of:` winui@14364e6c src/controls/dev/AnimatedIcon/AnimatedIcon.cpp and uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AnimatedIcon/AnimatedIcon.cs, `.Properties.cs`; `//! Implements: Microsoft.UI.Xaml.Controls.AnimatedIcon`; `//! Tests:` the two Uno runtime-test files above). Model it on `icon_source_element.rs`: a ClassVTable whose base is `ICON_ELEMENT_VTABLE`, reusing `init_icon_element_data`, `icon_element_drain_class_data`, `icon_element_for_each_child`, `set_child_element`, `remove_child_element` and `IconSource::create_icon_element`. Port `SetRootPanelChildToFallbackIcon` / `OnFallbackIconSourcePropertyChanged` (AnimatedIcon.cpp:567-591) as "replace the child with the element the fallback source creates" (the port has no Lottie visual, so the fallback is always the displayed content; the Path-collapsing and Composition-visual steps of OnApplyTemplate :30-68 have nothing to act on and are noted in the module doc, not stubbed). Apply the fallback on template apply and on loaded (upstream defers to OnLoaded so bound source properties are set) and on every FallbackIconSource change. Port `OnLoaded` ancestor State copy plus following the ancestor's State changes (:70-107, :189-210) using the `on_loaded` pattern in `crates/uno-element/src/range/progress_ring.rs` and `DependencyObject::register_property_changed_callback`; revoke on unload so an ancestor does not root the icon (Given_AnimatedIcon When_Unloaded_From_Ancestor_With_State_Then_Not_Rooted_By_Ancestor). `MirroredWhenRightToLeft` is stored only: UpdateMirrorTransform (:483-503) mirrors only when the animated visual is displayed (`m_canDisplayPrimaryContent`), which never happens without Source. Do NOT port TransitionStates/PlaySegment/marker logic, the queue test hooks, or Source handling (Lottie, REND-05). Public entry points: `AnimatedIcon::class_vtable()`, `create()`, `set_fallback_icon_source`, `set_state`, `get_state`. Register the vtable in `ICON_VTABLES` in `mod.rs` at its sorted TypeIndex position with the `// <id> TYPE_ANIMATEDICON` comment, add `pub mod animated_icon;` and the re-export, and add AnimatedIcon to the module doc list.

Tests: add the behaviours above to `crates/uno-element/tests/icons.rs`, naming each test after the upstream test it ports (snake_case) so the tracker can point at it.
  </action>
  <verify>
    <automated>export PATH="$HOME/.cargo/bin:$PATH" &amp;&amp; cargo run -p api-gen -- check &amp;&amp; cargo xtask capi-header-check &amp;&amp; cargo test -p uno-element --test icons animated_icon &amp;&amp; cargo test -p uno-element --test activation</automated>
  </verify>
  <done>api-gen check and capi-header-check pass; `git diff api/model/ids.lock` shows additions only; the new AnimatedIcon tests in tests/icons.rs pass and activation tests still pass.</done>
</task>

<task type="auto">
  <name>Task 2: Fluent styles load with a real AnimatedIcon; baseline and contracts</name>
  <files>crates/uno-theme-fluent/tests/corpus.rs, tracking/xaml-unknowns-baseline.txt, crates/uno-theme-fluent/tests/contract/CheckBox.json, crates/uno-theme-fluent/tests/contract/ProgressRing.json</files>
  <action>
Run `cargo xtask corpus-unknowns --check`. Delete every baseline line it reports stale (expected: `Type controls:AnimatedIcon`, `Property controls:AnimatedIcon.FallbackIconSource`, `Property controls:AnimatedIcon.State`, `Property local:AnimatedIcon.State`, `Property MirroredWhenRightToLeft`, `Property State`, `Property controls:AnimatedIcon.RenderTransform`, and the generic `(member of controls:AnimatedIcon)` lines). For a generic Property line the tool still reports as unknown under a different owner, rewrite its comment to that owner's class/reason per the file's header rules. Keep the `animatedvisuals:*VisualSource`, `controls:AnimatedVisualPlayer` and AnimatedVisualPlayer member lines as deferred-v2 REND-05 (Lottie). Re-run until `--check` passes.

Add one test to `crates/uno-theme-fluent/tests/corpus.rs` (pattern: `dropped_entries_only_name_types_the_registry_does_not_have`): after `install()`, no dropped entry and no `uno_xaml::take_deferred_errors()` entry names `AnimatedIcon` (an `animatedvisuals:` source child may still be reported); `DefaultCheckBoxStyle`, the NavigationView `PaneToggleButtonStyle` and `DefaultComboBoxStyle` resolve; applying DefaultCheckBoxStyle to a CheckBox gives a `CheckGlyph` template child whose type is TYPE_ANIMATEDICON with a SymbolIcon/FontIcon child after layout/load (whatever the corpus FallbackIconSource at CheckBox_themeresources.xaml:607-609 builds). If the `<animatedvisuals:...>` content child now fails the template instead of being skipped, fix it in the uno-xaml drop_unresolved path (unknown content child of a known type in template mode is recorded and skipped) rather than weakening the test, and note the file in the SUMMARY.

Contracts: run `cargo xtask template-contract --extract CheckBox` to write `crates/uno-theme-fluent/tests/contract/CheckBox.json`, then `cargo test -p uno-theme-fluent --test template_contract`. Keep the file only if it passes; if it fails for a reason other than AnimatedIcon, delete the file and record the failure text and reason in the SUMMARY "Deferred" section and in Task 3's deviation update. Do the same for ProgressRing (expected to still fail or be blocked by AnimatedVisualPlayer; record outcome either way). Do not touch ComboBox.json / NavigationView.json except if `--check` reports them changed because DropDownGlyph/Icon are now AnimatedIcon; then re-extract and confirm the diff is only that part's type/state slots.
  </action>
  <verify>
    <automated>export PATH="$HOME/.cargo/bin:$PATH" &amp;&amp; cargo xtask corpus-unknowns --check &amp;&amp; cargo test -p uno-theme-fluent &amp;&amp; cargo xtask template-contract --check</automated>
  </verify>
  <done>corpus-unknowns --check passes; `grep -c "controls:AnimatedIcon\b\|AnimatedIcon\.State\|AnimatedIcon\.FallbackIconSource" tracking/xaml-unknowns-baseline.txt` [HEAD=15 EXPECT==0]; the new corpus test passes; CheckBox.json is checked in and passing, or its absence is explained with the failing message; ProgressRing outcome recorded.</done>
</task>

<task type="auto">
  <name>Task 3: Tracker rows, AnimatedIcon test inventories, deviations; full gates</name>
  <files>tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/AnimatedIcon/AnimatedIconTests.mux.cs.json, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AnimatedIcon.cs.json, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CheckBox.cs.json, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs.json, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/IconSource/IconSourceApiTests.mux.cs.json, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json, tracking/deviations/08-02-checkbox-fluent-style-animated-icon.md, tracking/deviations/08-03-progress-ring-lottie.md, tracking/deviations/08-09-combo-box-deviations.md</files>
  <action>
Inventories: run `cargo xtask port-status --capture` (local; reads pinned blobs) so the two `//! Tests:` files cited by animated_icon.rs get JSON inventories. Disposition every row: `ported` with the Rust test from Task 1 for the State-propagation, single-fallback and foreground rows; `awaiting:v2:rend-05-lottie` with a one-line reason for rows that need a real `Source`/IAnimatedVisualSource2 (ChangingVisualTrees if it asserts animation, CanChangeSourceAfterState, TransitionFallbackLogic, ChangingSourcePropertyChangesRenderSize, When_Builtin_Source_Then_Renders_Foreground, the brush-color-reaches-source rows, and the `withSource=true` variants). Use the exact disposition vocabulary of `tracking/upstream-tests/README.md`.

Re-disposition the 10 AnimatedIcon-blocked rows: for each, read the upstream body and decide with evidence. Given_CheckBox (3, ListView vs standalone CheckBox) and Given_ElementTheme (2, Fluent CheckBox brushes): if the Fluent CheckBox style now applies (Task 2), port the row as a test where it passes (add to the existing CheckBox/ElementTheme Rust test file the tracker already maps that upstream file to) else re-tag with the real remaining blocker (e.g. ListView container behaviour). Given_ContentControl (2): the reason also names DropDownButton (not ported) so keep `awaiting:08-21` but rewrite the reason to drop the AnimatedIcon clause. Given_NavigationView: the toggle-glyph colour row was `n/a` only because of AnimatedIcon; port it if the PaneToggleButton Icon's fallback foreground follows theme flips, else re-tag `awaiting:` with the actual reason; check whether NavigationBackButton styles still drop and update that row's reason to match reality. IconSourceApiTests AnimatedIconSourceTest: AnimatedIconSource is still not modelled; re-tag `awaiting:v2:animated-icon-source-not-in-milestone` (static AnimatedIcon landed; AnimatedIconSource did not). No row may keep text saying AnimatedIcon is deferred.

Deviations: in `08-02-checkbox-fluent-style-animated-icon.md` and `08-03-progress-ring-lottie.md` append a dated paragraph (2026-12-19, quick 261219-oaa) saying static AnimatedIcon landed (FallbackIconSource rendering, State storage + ancestor propagation, MirroredWhenRightToLeft stored only), what it changed (CheckBox contract state; ProgressRing unaffected because its template uses AnimatedVisualPlayer) and what stays deferred (Source/IAnimatedVisualSource2, AnimatedIconSource, animatedvisuals sources, AnimatedVisualPlayer, state-transition animation: REND-05 v2). Keep each file's `kind`/`files`/`upstream` lines valid for port-status. In `08-09-combo-box-deviations.md` replace the "DropDownGlyph placeholder is a ContentControl" bullet with the new fact (DropDownGlyph is a static AnimatedIcon showing its fallback glyph). Do not edit KeyboardAcceleratorTests.cs.json or crates/uno-element/src/commands/*.

Then run every gate below and record results (pass/fail, counts) in the SUMMARY.
  </action>
  <verify>
    <automated>export PATH="$HOME/.cargo/bin:$PATH" &amp;&amp; cargo build --workspace &amp;&amp; cargo test --workspace --no-fail-fast 2>&amp;1 | tee target/quick-261219-oaa-test.log; cargo xtask port-status --check --test-log target/quick-261219-oaa-test.log &amp;&amp; cargo xtask template-contract --check &amp;&amp; cargo xtask stub-gate &amp;&amp; cargo xtask core-purity &amp;&amp; cargo xtask corpus-unknowns --check &amp;&amp; cargo run -p api-gen -- check &amp;&amp; cargo xtask capi-header-check</automated>
  </verify>
  <done>All gates pass (the workspace test run's own exit status is checked separately from the tee'd pipeline: `grep -c "test result: FAILED" target/quick-261219-oaa-test.log` [EXPECT==0]); `grep -rlE "AnimatedIcon is deferred|deferred-v2 AnimatedIcon|AnimatedIcon-and-AnimatedIconSource" tracking/upstream-tests | wc -l` [HEAD=5 EXPECT==0]; both AnimatedIcon inventories exist with every row dispositioned; deviation files updated.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| embedded Fluent corpus -> uno-xaml loader | checked-in theme XAML, not user input; app XAML using AnimatedIcon goes through the same loader |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-q261219-01 | Denial of service | animated_icon.rs ancestor State subscription | low | mitigate | revoke the ancestor property-changed registration on unload/reload so an ancestor cannot keep the icon alive or fire into a dropped icon (Given_AnimatedIcon unload test) |
| T-q261219-02 | Tampering | api/model/ids.lock | medium | mitigate | append-only ids checked by `cargo run -p api-gen -- check` and a manual `git diff` showing additions only; C ABI header kept in sync by capi-header-check |
| T-q261219-SC | Tampering | package installs | low | accept | no new crates or packages are added |
</threat_model>

<verification>
- `cargo run -p api-gen -- check`, `cargo xtask capi-header-check`
- `cargo build --workspace`, `cargo test --workspace --no-fail-fast`
- `cargo xtask port-status --check --test-log target/quick-261219-oaa-test.log`
- `cargo xtask template-contract --check`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask corpus-unknowns --check`
</verification>

<success_criteria>
- AnimatedIcon is a modelled, activatable IconElement that shows its FallbackIconSource and carries the attached State with upstream ancestor propagation.
- Fluent CheckBox / NavigationView PaneToggleButton / ComboBox templates contain a real AnimatedIcon part; no AnimatedIcon unknowns remain in the baseline.
- CheckBox contract checked in if it passes; ProgressRing outcome recorded honestly.
- No tracker row still blames AnimatedIcon; Lottie-dependent behaviour remains explicitly `awaiting:v2:rend-05-lottie`.

Deferred (by owner decision, not in this plan): `Source` / IAnimatedVisualSource2, AnimatedIconSource, `animatedvisuals:*` visual sources, AnimatedVisualPlayer, state-transition animation and the test hooks (REND-05, v2).
</success_criteria>

<output>
Create `.planning/quick/261219-oaa-add-a-minimal-static-animatedicon-v1-api/261219-oaa-SUMMARY.md` when done
</output>

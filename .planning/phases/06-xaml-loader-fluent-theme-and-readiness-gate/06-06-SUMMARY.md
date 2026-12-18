---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 06
subsystem: xaml
tags: [xaml, x:Load, x:DeferLoadStrategy, ElementStub, FindName, deferred-instantiation]

requires:
  - phase: 06-04
    provides: object writer, ObjectNode IR, TemplateFactory replay against TemplateContext
  - phase: 06-05
    provides: positioned XamlError, deferred-error reporting
provides:
  - uno_element::element_stub::ElementStub (Load DP, IsMaterialized, materialize/dematerialize, content builder as TemplateFactory)
  - Microsoft.UI.Xaml.ElementStub in the API model (TYPE_ELEMENTSTUB 990, PROP_ELEMENTSTUB_LOAD, PROP_ELEMENTSTUB_ISMATERIALIZED)
  - uno_xaml::deferred (x:Load / x:DeferLoadStrategy -> ElementStub, replay of the IR subtree)
  - FrameworkElement::find_name realizes a stub it resolves
  - VisualTreeHelper child walks and hit testing skip ElementStub nodes
affects: [06-09, 06-10, phase-07, phase-09-compiler]

actuals:
  tokens: 13200
  tasks: 3
  commits: 4
plan_head_before: 5cb1b273920c5dc469fc7905c68429f1acb42fab
plan_head_after: e417f03c5b8ad6764fad1490fe3e36565de175ae

tech-stack:
  added: []
  patterns:
    - "Deferred content is a TemplateFactory recipe (fn pointer + Rc context holding the IR subtree), like template content"
    - "The stub swaps itself for the real element in the parent slot (Uno SwapViews), so stub and element are never in the tree together"
    - "The stub carries the x:Name until it materializes; the replay moves the name to the real element in the same namescope (document root or template namescope)"

key-files:
  created:
    - crates/uno-element/src/element_stub.rs
    - crates/uno-xaml/src/deferred.rs
    - crates/uno-element/tests/element_stub.rs
    - crates/uno-xaml/tests/deferred.rs
  modified:
    - api/sources/overrides.json
    - api/model/uno-api.json
    - api/model/ids.lock
    - bindings/c/uno.h
    - crates/uno-meta/src/generated.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/framework_template.rs
    - crates/uno-element/src/visual_tree_helper.rs
    - crates/uno-element/src/hit_test.rs
    - crates/uno-element/tests/hit_test.rs
    - crates/uno-xaml/src/lib.rs
    - crates/uno-xaml/src/object_writer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json

key-decisions:
  - "Follow Uno's cross-runtime swap model: materializing replaces the stub in its parent slot (Panel Children index or Border.Child) and the stub keeps the real element in class data. Measure/arrange forward to a first child as Uno does, which in this model means an unmaterialized stub measures to zero."
  - "The content builder reuses TemplateFactory itself instead of a parallel ContentBuilder type: same function pointer + Rc context shape, and the stub can build through TemplateContext with the templated parent, so names, templated-parent marks and TemplateBindings work for deferred template parts."
  - "FindName materializes a stub directly (Uno ConvertFromStubToElement), so Load stays false after a FindName realization, as in Uno."
  - "x:Load rules come from the WinUI compiler as Uno's generator applies them: x:Load needs x:Name (WMC0907), not on a document/template/dictionary-entry root (WMC0913), non-FrameworkElement ignores deferral, x:Load=\"True\" loads normally, a markup-extension x:Load is an error for the runtime loader (x:Bind is phase 9)."

patterns-established:
  - "Pattern: a deferred subtree is validated at load (validate) and stored as an IR recipe, exactly like template content and dictionary entries"

requirements-completed: [TMPL-06]

coverage:
  - id: D1
    description: "x:Load=\"False\" puts an ElementStub in the tree; FindName returns the realized Border with its Background and the stub is replaced in the parent (tracer)"
    requirement: TMPL-06
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/deferred.rs#tracer_x_load_false_builds_a_stub_and_find_name_realizes_the_element"
        status: pass
    human_judgment: false
  - id: D2
    description: "Loader deferral: DeferLoadStrategy=Lazy, repeated FindName returns the same object, nested names register on realization, x:Load=True, x:Load rules, deferred template part realizes into the template namescope with its TemplateBinding"
    requirement: TMPL-06
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/deferred.rs (8 tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "ElementStub: Load materializes/dematerializes, idempotent, no parent means no build, live-tree enter does not materialize, zero size until materialized, VisualTreeHelper skips stubs"
    requirement: TMPL-06
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/element_stub.rs (11 tests)"
        status: pass
    human_judgment: false
  - id: D4
    description: "A stub is never a hit-test result, including include-all-elements mode; a materialized stub's real element is hit"
    requirement: TMPL-06
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#element_stub_is_never_a_hit_test_result"
        status: pass
    human_judgment: false
  - id: D5
    description: "Uno Given_VisualTreeHelper_GetChild stub rows ported (When_StubsSkipped, When_StubMaterialized, When_StubsCleared_ThenFastPath); inventory has no violations"
    requirement: TMPL-06
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/element_stub.rs#when_stubs_skipped, when_stub_materialized, when_stubs_cleared_then_fast_path"
        status: pass
    human_judgment: true
    rationale: "port-status --check exits 1 on the 2 pre-existing violations (Given_Flyout / Given_MenuFlyout awaiting:06-04, from 44e2e13); the GetChild inventory itself is clean. The verifier should confirm."

duration: 14min
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 06: Deferred Instantiation Summary

**`x:Load="False"` and `x:DeferLoadStrategy="Lazy"` now put a `Microsoft.UI.Xaml.ElementStub` in the tree. The stub holds the element's IR subtree as a `TemplateFactory` recipe. `FindName` or `Load = true` builds the real element and swaps it into the stub's place. Visual-tree walks and hit testing never see a stub.**

## Performance

- **Duration:** about 14 min (2026-12-18T22:45Z to 22:59Z)
- **Tasks:** 3 (one tracer, one TDD)
- **Files:** 19 changed (+956 / -19)

## Accomplishments

- `ElementStub` (`uno-element`):
  - It derives from FrameworkElement and is registered in `VTABLES` at 990.
  - `Load` is a DP whose change callback materializes or dematerializes. `IsMaterialized` is written through `set_value_internal`.
  - Materializing builds the content through `TemplateContext` and then fills the stub's slot: `UIElementCollection::set_at` for a Panel, or `Border::set_child`.
  - It is idempotent and guards against re-entry. No class-data borrow is held while the builder runs or the tree changes.
  - It does nothing when the stub has no parent slot.
- The `on_enter_tree` slot is a no-op (Uno's empty `EnterImpl`). Measure and arrange forward to the first child.
- `uno_xaml::deferred`:
  - `build_stub` runs in `build_value`. It validates the subtree at load, strips the deferral directives and registers the stub under the `x:Name`.
  - `replay_deferred` unregisters the stub's name and replays the subtree in the right namescope: the document root's, or the templated parent's template namescope.
- `FrameworkElement::find_name` materializes a stub it resolves, then looks the name up again.
- Walks:
  - `VisualTreeHelper::get_children_count` and `get_child` skip stubs.
  - `hit_test::walk` treats a stub as pass-through.

## Task Commits

1. **Task 1 (tracer):** `aea56f4` feat(element): ElementStub and x:Load FindName realisation (TMPL-06). Tracer gate: auto mode is on, the verify re-run passed (deferred, templates, api-gen check, stub-gate, core-purity), and expansion went ahead.
2. **Task 2 (TDD):**
   - RED `5e8d132` test(06-06): add failing tests for ElementStub Load, layout and stub-skipping walks
   - GREEN `4644ebe` feat(element): ElementStub Load DP, forwarded layout and stub-skipping walks (TMPL-06)
3. **Task 3:** `e417f03` test(element): port VisualTreeHelper GetChild stub tests (TMPL-06)

## TDD Gate Compliance

- **RED (`5e8d132`):** two target tests failed on their planned assertions:
  - `visual_tree_helper_skips_stubs`: `get_children_count` returned 2 where 1 was expected (element_stub.rs:139).
  - `element_stub_is_never_a_hit_test_result`: the stub appeared in the include-all-elements results (hit_test.rs:974).
- **Already green at RED:** the other 7 element_stub tests and the 7 new deferred tests. The Task 1 tracer had already delivered the Load DP callback, the swap, the measure forwarding and the loader rules, because the tracer needed them to work end to end. This is unexpected-green by design, not a broken test. Each one asserts behaviour that a Task 1 commit introduced.
- **RED evidence check:** `gsd_run check tdd-red-evidence` was not run. It has no adapter for cargo's libtest console format (same as 06-05). The semantic assessment above is the record.
- **GREEN (`4644ebe`):** element_stub 8/8, hit_test 23/23, deferred 8/8.
- **REFACTOR:** none.

## Decisions Made

See `key-decisions` in the frontmatter.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `TemplateContext::new` and `mark_template_members` are now `pub(crate)`**
- **Found during:** Task 1.
- **Issue:** The stub builds through `TemplateContext` so that a deferred template part registers in the template namescope and gets its TemplateBindings. The constructor was private to `framework_template.rs`.
- **Fix:** Two visibility changes in `crates/uno-element/src/framework_template.rs`. That file is not in `files_modified`.
- **Commit:** `aea56f4`.

**2. [Rule 3 - Blocking] `FrameworkElement::find_name` is the realization hook**
- **Issue:** FindName lives in `framework_element.rs`, which is not in `files_modified`.
- **Fix:** The wrapper materializes a stub it resolves and looks the name up again.
- **Commit:** `aea56f4`.

**3. [Rule 3 - Blocking] A few object-writer items are now `pub(crate)`**
- **Items:** `DocumentInfo::error`, `register_name`, `record_deferred_error` and `validate`. `deferred.rs` reuses them.
- **Also:** `validate` now rejects `x:Load` on the root of a template or dictionary entry (WMC0913), so the error comes at load rather than at replay.
- **Commit:** `aea56f4`.

**4. [Scope] Plan wording versus Uno's model**
- **Content builder:** the plan's content builder is `TemplateFactory` itself rather than a new struct of the same shape.
- **Layout properties:** "copying layout properties as Uno does": Uno's cross-runtime `SwapViews` copies none, because attached layout properties are written on the deferred element itself. Nothing is copied here either.
- **Measure forwarding:** "forwards Measure/Arrange to its first child": implemented as in Uno. In the swap model a stub has no children, so the observable behaviour is tested this way: the stub measures to zero, and after `Load` the panel measures the real element.

---

**Total deviations:** 4 (3 blocking, 1 scope). **Impact:** no new dependency, and no new public surface beyond `ElementStub`. All three prohibitions hold:
- Nothing in a deferred subtree is created at load. The tests check that the builder counter does not move on enter, on layout or without a parent.
- The builder is a function pointer plus an `Rc` context.
- Stubs never appear in VisualTreeHelper children, hit-test results or layout size.

## Issues Encountered

- `cargo xtask port-status --check --test-log target/test.log` exits 1 with the same 2 violations as before this plan: `Given_Flyout` `When_PlacementTarget_Binding` and `Given_MenuFlyout` `When_MenuFlyout_DataContext_Changes_In_Opening`, both still `awaiting:06-04`, from Phase 5 commit `44e2e13`. They are already logged in `deferred-items.md`. The GetChild inventory reports no violations.
- `cargo xtask port-status --capture` still stops on the bad `uno-binding` WinUI citation that was already logged. The GetChild inventory already existed, so only its dispositions were edited.
- Merge note: `api-gen generate` assigned type id 990 and property ids 4793 and 4794. If another branch adds model types in parallel, `ids.lock` needs a regenerate after the merge.

## Known Limits

- A stub whose `Load` is set to true before it has a parent does not materialize when it is added later. Uno handles that case in `OnLoaded`. The loader never produces it, because `x:Load="True"` builds the element directly.
- A slot is found only in a Panel's `Children` or a Border's `Child`. A stub as `ContentControl.Content` or `UserControl.Content` does not materialize. The Fluent corpus uses `x:Load` and `x:DeferLoadStrategy` on panel children.
- `get_child` now scans from index 0 (marked with a `ponytail:` comment). Uno's stub-count fast path can be added if wide-panel walks show up in a profile. There are no internal callers.
- `Control::get_template_child` returns the stub for a deferred part and does not realize it. `FindName` realizes it.

## Known Stubs

None. Every `ElementStub` mention in this plan is the WinUI/Uno type, not placeholder code.

## Threat Flags

None. T-06-09 is mitigated: materializing is idempotent, the builder is copied out of the `RefCell` before it runs, and a stub with no parent builds nothing.

## User Setup Required

None.

## Next Phase Readiness

- 06-09 can load Fluent templates that use `x:Load="False"` and `x:DeferLoadStrategy="Lazy"`. Their deferred parts load as stubs.
- Phase 7 controls that call `GetTemplateChild` on a deferred part should realize it the way WinUI does. See the `get_template_child` limit above.

## Self-Check: PASSED

- **Files exist:** `crates/uno-element/src/element_stub.rs`, `crates/uno-xaml/src/deferred.rs`, `crates/uno-element/tests/element_stub.rs`, `crates/uno-xaml/tests/deferred.rs`.
- **Commits:** `aea56f4`, `5e8d132`, `4644ebe` and `e417f03` are on this branch, 4 measured from `plan_head_before`.
- **Verification:**
  - `cargo test --workspace --no-fail-fast` (with `UNO_SKIA_LIB` set): 2542 passed, 0 failed.
  - `cargo test -p uno-element --test element_stub`: 11 pass. `--test hit_test`: 23 pass. `--test templates`: 24 pass.
  - `cargo test -p uno-xaml --test deferred`: 8 pass.
  - `cargo clippy -p uno-element -p uno-xaml --all-targets -- -D warnings`: clean.
  - `cargo run -p api-gen -- check`, `cargo xtask stub-gate` and `cargo xtask core-purity`: all exit 0.
  - `cargo xtask port-status --check`: exit 1, on the 2 violations that predate this plan only.
- **Acceptance greps** (match counts):
  - `ElementStub` in `overrides.json`: 3.
  - `ElementStub` in `activation.rs`: 1.
  - `IsMaterialized` in `element_stub.rs`: 1.
  - `ElementStub` in `visual_tree_helper.rs`: 4.
  - `when_stub_materialized` in `tests/element_stub.rs`: 2.
  - element_stub tests listed: 11, against a floor of 6.

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-18*

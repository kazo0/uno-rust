---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 30
subsystem: controls
tags: [content-presenter, binding, data-context, layout-slot, fluent-button, gap-closure]

requires:
  - phase: 08-35
    provides: Fluent Button chrome (template root ContentPresenter draws/insets BorderThickness)
  - phase: 08-26
    provides: coercion
provides:
  - ContentPresenter no longer feeds a DataContext-sourced Content binding back into its own DataContext (no re-evaluation loop)
  - BindingExpression::is_explicitly_sourced (Uno IsExplicitlySourced, plus RelativeSource)
  - When_ContentPresenter_ContentBindingNonPath ported (all six page elements)
  - Given_FrameworkElement_LayoutSlot When_Border_Applied_In_Templated_Control(_And_Page) ported
affects: [content-presenter, binding, button, catalog]

actuals:
  tokens: 3700
  tasks: 2
  commits: 2
plan_head_before: 2a2cc4a50279b0e8422ec98b4ebd564c9d18bdb3
plan_head_after: d7f8995487af9140d675bd0da00b180f00e15197

tech-stack:
  added: []
  patterns:
    - "ContentPresenter pushes Content into DataContext only when Content is not a DataContext-sourced Binding (Uno OnContentChanged)"

key-files:
  created:
    - tracking/deviations/08-30-content-presenter-bound-content-data-context.md
  modified:
    - crates/uno-element/src/content_presenter.rs
    - crates/uno-binding/src/binding_expression.rs
    - crates/uno-element/tests/content_controls.rs
    - crates/uno-theme-fluent/tests/button_chrome.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_LayoutSlot.cs.json

key-decisions:
  - "The Content binding loop is broken the way Uno does it: no DataContext push for a DataContext-sourced Content Binding. WinUI's m_bInOnApplyTemplate guard leaves DC=content instead. The ported upstream row asserts Uno's tree (DC=TestData), so that is the target. Recorded as a behaviour deviation."
  - "The LayoutSlot rows live in crates/uno-theme-fluent/tests/button_chrome.rs, because uno-element tests cannot load the Fluent theme (no dev-dependency). The file now also cites Given_FrameworkElement_LayoutSlot.cs."

patterns-established:
  - "Uno IsExplicitlySourced checks go through uno_binding::get_binding_expression(..).is_explicitly_sourced()"

requirements-completed: [CTRL-02]

coverage:
  - id: D1
    description: "A templated ContentPresenter with Content=\"{Binding Text}\" settles: Content='lalala~', DC inherited, and no DataContext sets on further layout passes"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/content_controls.rs#when_content_presenter_content_binding_non_path"
        status: pass
    human_judgment: false
  - id: D2
    description: "The content Border of a Fluent Button with BorderThickness 50 sits at (50,50), with or without a bordered Page around it"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/button_chrome.rs#when_border_applied_in_templated_control"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/button_chrome.rs#when_border_applied_in_templated_control_and_page"
        status: pass
    human_judgment: false

duration: 85min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 30: ContentPresenter Content-binding loop and Fluent Button LayoutSlot rows Summary

**A ContentPresenter whose Content is `{Binding Text}` no longer copies that content into its own DataContext, so the binding stops re-evaluating against itself (the upstream page used to hang). The two LayoutSlot rows for the Fluent Button Border pass at (50,50).**

## Performance

- **Duration:** about 85 min, mostly cargo builds and the workspace test run that `port-status --check` does
- **Completed:** 2026-12-20
- **Tasks:** 2/2
- **Files modified:** 6, plus 1 deviation record created

## Accomplishments

- Found the cause of G5's ContentPresenter loop. `update_hosted_child` called `set_data_context` on every Content change. For `Content="{Binding Text}"` that set DC = "lalala~", the binding re-evaluated against the string and returned null, which cleared DC, which brought the binding back to "lalala~", and so on. The ported test reproduced it: before the fix it ran until the 20-minute timeout killed it.
- Fix (Uno `ContentPresenter.OnContentChanged`, ContentPresenter.cs:737-745): the DataContext push is skipped when Content is a Binding that reads the inherited DataContext. Bindings with a `Source`, `ElementName` or `RelativeSource`, TemplateBindings and plain values are unchanged.
- Added `BindingExpression::is_explicitly_sourced` to uno-binding.
- Ported `When_ContentPresenter_ContentBindingNonPath` with all six elements of the upstream page. The test asserts the upstream expected tree, then asserts that two more layout passes after `invalidate_measure` set no DataContext on the bound presenter (threat T-08-39).
- Ported `When_Border_Applied_In_Templated_Control` and `When_Border_Applied_In_Templated_Control_And_Page` against the real Fluent Button style, in a headless host. Both passed without a layout fix. 08-35 had already wired the Button's BorderThickness into the template's root ContentPresenter.

## Task Commits

1. **Task 1 (tracer): stop Content binding re-evaluation loop**: `82a4bb2` (fix)
2. **Task 2: port the LayoutSlot rows for the Fluent Button Border**: `d7f8995` (test)

## Verification (exact results)

- `cargo test -p uno-element --test content_controls --test binding --test data_templates`: ok, 30 + 3 + 53 passed, 0 failed
- `cargo test -p uno-element --test layout`: ok, 9 passed
- `cargo test -p uno-theme-fluent`: ok, all targets passed, 0 failed (button_chrome 4/4)
- `cargo test -p uno-element -p uno-binding`: 2973 passed, 0 failed
- `cargo xtask port-status --check`: exit 0, run once after each task
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0
- Acceptance: `grep -c 'not ported at the Phase 8 close'` gives 0 for Given_ContentPresenter.cs.json (was 1) and 0 for Given_FrameworkElement_LayoutSlot.cs.json (was 2)
- Tracer gate: the tracer's verify was re-run after the Task 1 commit and passed. Then Task 2 started.

## Deviations from Plan

### Auto-fixed / resolved decisions

**1. [Rule 4 resolved by fidelity, owner away] DataContext of a DataContext-bound presenter follows Uno, not WinAppSdk**
- **Found during:** Task 1
- **Issue:** WinUI breaks the recursion with `m_bInOnApplyTemplate`. Its presenter ends with DC=String. Uno's fix leaves DC as the inherited TestData, and the upstream test's expected tree asserts that value.
- **Fix:** Implemented Uno's rule. The shown content and Content value are the same either way. Recorded in `tracking/deviations/08-30-content-presenter-bound-content-data-context.md`.
- **Files modified:** crates/uno-element/src/content_presenter.rs, crates/uno-binding/src/binding_expression.rs
- **Commit:** 82a4bb2

**2. [Rule 3 - Blocking] The LayoutSlot rows are in uno-theme-fluent, not uno-element/tests/layout.rs**
- **Found during:** Task 2
- **Issue:** uno-element has no dev-dependency on uno-theme-fluent, so its tests cannot load the Fluent Button style. The plan allowed this fallback.
- **Fix:** Added the rows to `crates/uno-theme-fluent/tests/button_chrome.rs` and added a `Tests:` line for Given_FrameworkElement_LayoutSlot.cs. port-status finds tests in any crate that cites the file. layout.rs is unchanged.
- **Commit:** d7f8995

**3. [Scope] uno-binding was touched (not in files_modified)**
- `BindingExpression::is_explicitly_sourced` is 11 lines in crates/uno-binding/src/binding_expression.rs. The plan's key_link names uno-binding.

**Total deviations:** 3 (1 fidelity decision recorded as a deviation, 1 test location, 1 small extra file). **Impact:** none on scope. Both gaps are closed.

## Issues Encountered

None.

## Known Stubs

None.

## Next Phase Readiness

Gap G5's control-core remainder is closed: the ContentPresenter loop and the LayoutSlot rows. Ready for re-verification.

## Self-Check: PASSED

- FOUND: crates/uno-element/src/content_presenter.rs, crates/uno-theme-fluent/tests/button_chrome.rs, tracking/deviations/08-30-content-presenter-bound-content-data-context.md
- FOUND commits: 82a4bb2, d7f8995 (ancestors of HEAD)

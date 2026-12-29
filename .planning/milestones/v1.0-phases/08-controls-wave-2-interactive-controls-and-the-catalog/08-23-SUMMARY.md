---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 23
subsystem: ui
tags: [element-stub, x-load, defer-load-strategy, get-template-child, visual-state-manager, fluent, headers]
gap_closure: true

requires:
  - phase: 06
    provides: ElementStub (TMPL-06) and the XAML x:Load / x:DeferLoadStrategy replay
provides:
  - Control::get_template_child realizes a deferred template part (WinUI GetNamedObject / Uno FindName)
  - Control::conditionally_get_template_part_and_update_visibility (Control_Partial.h port)
  - TextBox / PasswordBox UpdateHeaderPresenterVisibility; Slider/ToggleSwitch/NumberBox/ComboBox headers through the shared helper
  - VisualState Storyboard.TargetName and Setter.Target resolution realize deferred targets
  - mark_template_members no longer adopts outside content when a part is realized late
  - VisualTreeHelper skips an ElementStub that is a single-child host's content
affects: [G1 fluent text/template defaults, G2 control chrome, catalog goldens, 08-22..08-49 gap closure]

actuals:
  tokens: 13372
  tasks: 3
  commits: 5
plan_head_before: c03ae0183ba51f4d0979d7ff668d6b7d82a220e6
plan_head_after: f61c11dcc5e52bbb8c54812deb371b76dd0729ca

tech-stack:
  added: []
  patterns:
    - "A deferred template part is fetched with Control::conditionally_get_template_part_and_update_visibility when it is shown on demand (Header presenters)"
    - "VSM name resolution goes through FrameworkElement::find_name, which realizes ElementStubs"

key-files:
  created:
    - crates/uno-theme-fluent/tests/deferred_parts.rs
    - tracking/deviations/08-23-deferred-targets-outside-vsm.md
  modified:
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/src/framework_template.rs
    - crates/uno-element/src/visual_tree_helper.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_editing/password_box.rs
    - crates/uno-element/src/text_editing/number_box.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/range/slider.rs
    - crates/uno-element/src/buttons/toggle_switch.rs
    - crates/uno-element/tests/element_stub.rs
    - crates/uno-theme-fluent/Cargo.toml
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_VisualTreeHelper.cs.json

key-decisions:
  - "GetTemplateChild realizes deferred parts unconditionally (WinUI GetNamedObject); controls that show a part on demand use ConditionallyGetTemplatePartAndUpdateVisibility so a hidden header stays unrealized, as in WinUI"
  - "ComboBox stops fetching HeaderContentPresenter in OnApplyTemplate (WinUI only fetches it in UpdateHeaderPresenterVisibility), so a header-less ComboBox keeps the part deferred"
  - "Storyboards begun directly by app code (outside the VSM) do not realize deferred targets: uno-anim cannot depend on uno-element; recorded in tracking/deviations/08-23-deferred-targets-outside-vsm.md"
  - "uno-host-headless added as a uno-theme-fluent dev-dependency (workspace crate, D-10) so deferred_parts.rs can compare rendered pixels"

patterns-established:
  - "Header presenters: realize on demand through Control::conditionally_get_template_part_and_update_visibility"

requirements-completed: [CTRL-02]

coverage:
  - id: D1
    description: "GetTemplateChild realizes a deferred template part and returns the real element; a hidden on-demand part stays unrealized"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/element_stub.rs#get_template_child_materializes_stub"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/element_stub.rs#conditionally_get_template_part_leaves_a_hidden_deferred_part_unrealized"
        status: pass
    human_judgment: false
  - id: D2
    description: "Fluent TextBox/PasswordBox/NumberBox/AutoSuggestBox/Slider/ToggleSwitch Headers are realized and drawn"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/deferred_parts.rs#fluent_text_box_header_is_realized_and_drawn"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask image-diff target/golden-candidates/catalog-textinput-light-ts100-100.png tests/golden/catalog-textinput-light-ts100-100.png --measure (17.5387% -> 17.4129%)"
        status: pass
    human_judgment: false
  - id: D3
    description: "VisualState storyboards and setters realize deferred targets; the Fluent Slider Disabled state changes the header foreground and pixels"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/element_stub.rs#storyboard_target_realizes_lazy_element"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/element_stub.rs#setter_target_realizes_lazy_element"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/deferred_parts.rs#fluent_slider_disabled_state_changes_pixels"
        status: pass
    human_judgment: false
  - id: D4
    description: "Given_VisualTreeHelper.When_ElementStub_Not_Counted ported; tracker row flipped to ported"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/element_stub.rs#when_element_stub_not_counted"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/test.log --closed-phase phase7 --closed-phase phase8"
        status: pass
    human_judgment: false

duration: 72min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 23: Deferred template parts realized on demand and by visual states Summary

**GetTemplateChild and VisualState storyboard/setter resolution now realize `x:DeferLoadStrategy="Lazy"` / `x:Load` parts, so Fluent TextBox, PasswordBox, NumberBox, AutoSuggestBox, Slider and ToggleSwitch Headers draw and the Fluent Slider Disabled storyboard runs every animation.**

## Performance

- **Duration:** 72 min
- **Started:** 2026-12-20T05:48:59Z
- **Completed:** 2026-12-20T07:00:44Z
- **Tasks:** 3
- **Files modified:** 16

## Accomplishments

- `Control::get_template_child` materializes an `ElementStub` found under the name and returns the real element. This follows WinUI `CControl::GetTemplateChild` -> `GetNamedObject`, which realizes a `CDeferredElement`, and Uno's `GetTemplateChild` -> `FindName`.
- `Control::conditionally_get_template_part_and_update_visibility` ports `Control_Partial.h` `ConditionallyGetTemplatePartAndUpdateVisibility`. TextBox (`ShouldHeaderBeVisible`, where an empty string counts as no header) and PasswordBox now port `UpdateHeaderPresenterVisibility`. Slider, ToggleSwitch, NumberBox and ComboBox call the same helper. AutoSuggestBox gets its header through its embedded TextBox.
- The VSM resolves `Storyboard.TargetName` and `Setter.Target` through `FrameworkElement::find_name`, which realizes a stub. A deferred target is realized once, even when two storyboards target it (T-08-28).
- The stale `Given_VisualTreeHelper.When_ElementStub_Not_Counted` row (`awaiting:phase6`) is ported.

## Golden measurements (image-diff `--measure`, T=4)

| Golden | Before (verifier, 238bbb3) | After |
|--------|----------------------------|-------|
| catalog-textinput-light-ts100-100 | 17.5387% | **17.4129%** |
| catalog-textinput-dark-ts100-100 | 16.4734% | 16.2169% |
| catalog-textinput-highcontrast-ts100-100 | 17.7615% | 17.9267% |
| catalog-textinput-light-ts150-100 | 19.3137% | 18.5992% |
| catalog-rangeprogress-light-ts100-100 | 2.2418% | 2.2742% |
| catalog-toggles-light-ts100-100 | 2.7504% | 2.7753% |

The candidates now draw every Header ("Empty", "Filled", "Long text", "Disabled", "Password", "Inline spin buttons", "Search", the Slider "With ticks"/"Disabled" and the ToggleSwitch "Off"/"On"/"Disabled"). The headers are still drawn at the 11px default instead of Fluent's 14px (the separate G1 font-size gap). Because of that, and because HighContrast text is still invisible (G4), the HighContrast, RangeProgress and Toggles percentages rose slightly. Newly drawn header text sits next to differently sized and shifted reference text.

## Task Commits

1. **Task 1: Tracer, GetTemplateChild realizes deferred template parts** - `a30ad38` (fix)
2. **Task 2: VisualState storyboards and setters realize lazy targets** - `619ae12` (fix). The test-first RED was confirmed before the fix: `storyboard_target_realizes_lazy_element`, `setter_target_realizes_lazy_element` and `fluent_slider_disabled_state_changes_pixels` failed against the old VSM.
   - Follow-up: `656f288` (fix), a late-realized part no longer adopts outside content (deviation 1)
3. **Task 3: Port the stale Given_VisualTreeHelper x:Load row** - `595a320` (test)
   - `f61c11d` (docs), deviation register entry

Tracer gate: the Task 1 `<verify>` was re-run end to end (element_stub, deferred_parts, goldens_catalog, image-diff measure, stub-gate, core-purity) and passed before expansion.

## Verification

- `cargo test --workspace --no-fail-fast`: **4114 passed, 0 failed, 1 ignored** (EXIT=0)
- `cargo xtask port-status --check --test-log target/test.log --closed-phase phase7 --closed-phase phase8`: exit 0
- `cargo xtask stub-gate`: exit 0; `cargo xtask core-purity`: exit 0
- `cargo test -p catalog` (catalog_pages 15/15, catalog_a11y 8/8, goldens_catalog 5/5): pass
- Acceptance greps: `get_template_child_materializes_stub` = 1, `storyboard_target_realizes_lazy_element|setter_target_realizes_lazy_element` = 2, `fluent_text_box_header_is_realized_and_drawn` = 1, `fluent_slider_disabled_state_changes_pixels` = 1, `awaiting:phase6` in Given_VisualTreeHelper.cs.json = 0
- `cargo clippy -p uno-element -p uno-theme-fluent --tests`: no warnings

## Decisions Made

- WinUI's `GetTemplateChild` realizes deferred parts in every case. Controls that show a part only on demand use the conditional helper, so a header-less control keeps the part deferred, as in WinUI.
- ComboBox's `OnApplyTemplate` no longer fetches `HeaderContentPresenter`. WinUI fetches it only in `UpdateHeaderPresenterVisibility`, and fetching it here would now realize the part for every ComboBox. The write-only `header_presenter` caches in ComboBox and NumberBox were removed.
- `uno-host-headless` is now a dev-dependency of `uno-theme-fluent`. It is a workspace crate (D-10), not a new external crate, and it lets the deferred-part tests compare rendered pixels.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] A late-realized part adopted the control's outside content as template members**
- **Found during:** Task 2 (catalog_pages regression after the VSM change)
- **Issue:** `mark_template_members` walked the subtree of every member of the template namescope. When the SplitView `HCPaneBorder` was realized after the template had been applied, the walk went through the existing content presenter into the page, so the page got `SplitView` as its templated parent. 8 of the 15 catalog_pages tests then found no page-authored controls.
- **Fix:** A namescope member outside the freshly built subtree is walked only if it was not marked yet.
- **Files modified:** crates/uno-element/src/framework_template.rs, crates/uno-element/tests/element_stub.rs
- **Verification:** New test `realizing_a_part_late_does_not_adopt_outside_content` (it fails without the fix); catalog_pages 15/15.
- **Committed in:** 656f288

**2. [Rule 1 - Bug] VisualTreeHelper counted an ElementStub that is a single-child host's content**
- **Found during:** Task 3 (the ported row failed)
- **Issue:** `visible_children` filtered stubs only from Panel children. A Page whose content was an `x:Load="False"` stub reported 1 child.
- **Fix:** Stubs are also skipped in the single-child `for_each_child` path.
- **Files modified:** crates/uno-element/src/visual_tree_helper.rs
- **Verification:** `when_element_stub_not_counted` passes; the workspace suite is green.
- **Committed in:** 595a320

**3. [Scope] Plan-listed files not changed**
- `crates/uno-element/src/visual_state.rs` and `crates/uno-anim/src/storyboard.rs` did not need changes. Target realization happens in the VSM before the storyboard begins. A storyboard that app code begins directly does not realize its target (uno-anim cannot depend on uno-element). This is recorded in `tracking/deviations/08-23-deferred-targets-outside-vsm.md`, together with the `RequiredHeaderPresenter` omission: `IsValueRequired` is not ported, and the pinned Fluent templates do not declare that part.

---

**Total deviations:** 2 auto-fixed (Rule 1 bugs), plus 1 scope note
**Impact on plan:** Both fixes were needed for the plan's own changes to be correct. There was no scope creep.

## Issues Encountered

- The worktree has no `.cache/nuget` Skia binary. The headless tests ran with `UNO_SKIA_LIB` pointing to the main checkout's `libSkiaSharp.dll`.
- The Task 2 commit was created before catalog_pages had been re-run, which exposed deviation 1. The fix is a separate commit (656f288).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Headers and lazy visual-state targets are realized. The remaining textinput difference comes mostly from the 11px vs 14px default font size (the separate G1 plan) and from TextBox wrap and disabled dimming (G2).

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

## Self-Check: PASSED

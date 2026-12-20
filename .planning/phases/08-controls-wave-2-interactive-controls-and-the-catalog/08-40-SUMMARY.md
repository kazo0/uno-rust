---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 40
subsystem: commands / layout controls / animation / templates
tags: [CTRL-02, G2, CommandBar, AppBarButton, InfoBar, SplitView, goldens]
status: complete
requires: [08-35, 08-36]
provides:
  - AppBarButton LabelOnRight state applies (attached-property storyboard targets, scalar key-frame coercion)
  - LabelOnRight width storyboard (UpdateInternalStyles)
  - CommandBar LayoutRoot.Clip bound to TemplateSettings.ClipRect
  - InfoBar Title/Message draw (InfoBarPanel child walk)
affects: [08-45, 08-49]
tech-stack:
  added: []
  patterns: ["VSM timeline pruning reuses uno_anim::resolve_property_path (ParsePropertyPath)"]
key-files:
  created:
    - crates/uno-theme-fluent/tests/commands_fluent.rs
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-40-golden-handoff.md
  modified:
    - crates/uno-element/src/commands/app_bar_button_helpers.rs
    - crates/uno-element/src/layout_controls/info_bar_panel.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/src/framework_template.rs
    - crates/uno-anim/src/animation.rs
    - crates/uno-anim/src/key_frame_collection.rs
    - crates/uno-anim/src/lib.rs
    - apps/catalog/tests/catalog_a11y.rs
    - tracking/deviations/08-13-command-bar.md
key-decisions:
  - "Fixed the AppBarButton/InfoBar/CommandBar root causes in the shared files where they live (VSM pruning, key-frame coercion, template-member clip, InfoBarPanel vtable) rather than working around them in command_bar.rs/info_bar.rs (Rule 3)"
  - "Remaining CommandsLayout residuals (AppBarExpandButtonThemeWidth system resource, Expander chevron/animation, ts150 label height) handed off to 08-49 per the plan's hand-off rule"
requirements-completed: [CTRL-02]
duration: ~2h
completed: 2026-12-20
actuals:
  tokens: 9000
  tasks: 2
  commits: 2
plan_head_before: 46c364329084112281841eae87542436ee8055c6
plan_head_after: cb7978d
coverage:
  - deliverable: "AppBarButton/AppBarToggleButton draw icon and label"
    human_judgment: false
    verification:
      - {kind: test, ref: "crates/uno-theme-fluent/tests/commands_fluent.rs#app_bar_button_draws_icon_and_label", status: pass}
      - {kind: test, ref: "apps/catalog/tests/catalog_a11y.rs#themes_leave_no_invisible_text_on_any_page", status: pass}
  - deliverable: "InfoBar draws Title and Message"
    human_judgment: false
    verification:
      - {kind: test, ref: "crates/uno-theme-fluent/tests/commands_fluent.rs#info_bar_draws_title_and_message", status: pass}
  - deliverable: "SplitView pane background"
    human_judgment: false
    verification:
      - {kind: test, ref: "crates/uno-theme-fluent/tests/commands_fluent.rs#split_view_draws_pane_background", status: pass}
  - deliverable: "CommandsLayout goldens"
    human_judgment: true
    rationale: "All four pairs still exceed the image-diff policy; residuals are handed off to 08-49 (08-40-golden-handoff.md)"
---

# Phase 08 Plan 40: CommandsLayout — AppBarButton, InfoBar, SplitView Summary

**CommandBar commands and InfoBar text now render under the Fluent templates: attached-property storyboard targets resolve, string key frames coerce to int targets, the LabelOnRight width storyboard is ported, the CommandBar clip binds its TemplateSettings, and InfoBarPanel walks its children. CommandsLayout diffs fell from 12.3–20.3% to 1.5–5.4%.**

## Root causes found (diagnosed with a tree/state/pixel dump of CommandsLayout.xaml)

1. **AppBarButton stayed full size (68x85) with the label below the icon.** `visual_state_manager::prune_unresolved_timelines` resolved `Storyboard.TargetProperty` by taking the last dotted segment: `(Grid.Row)` became `Row`, which no TextBlock has, so the timeline was dropped. It now uses `uno_anim::resolve_property_path`, the same resolver the animation uses when it begins (made `pub`).
2. **`DiscreteObjectKeyFrame Value="0"` on `(Grid.Row)` was refused.** `coerce_object_value` coerced strings only to enums. It now also parses I32/I64/F64/Bool targets.
3. **The style's fixed `Width=68` squeezed the right-hand label.** Ported `UpdateInternalStyles`' LabelOnRight width storyboard (`CreateStoryboardForWidthAdjustmentsForLabelOnRightStyle`, `Start/StopAnimationForWidthAdjustments`, the `OnBeforeApplyTemplate` stop). It is shared by AppBarButton and AppBarToggleButton in `app_bar_button_helpers.rs`.
4. **The whole CommandBar drew nothing.** `LayoutRoot.Clip`'s RectangleGeometry binds `RelativeSource TemplatedParent` to `TemplateSettings.ClipRect`, but `mark_template_members` never gave that unnamed geometry a templated parent, so its rect stayed at 0x0. Template members' `UIElement.Clip` is now walked too (a `ponytail:` note gives the ceiling).
5. **InfoBar Title/Message were laid out but never live or drawn.** `INFO_BAR_PANEL_VTABLE` lacked Panel's `default_value`/`drain_class_data`/`for_each_child`. It was the only Panel subclass missing them, so the live tree and the renderer never entered its children. The earlier InfoBar a11y gap removal passed only because those text blocks were not "visible" to the ratchet.
6. SplitView pane background was already drawn and matches the reference; it is now covered by a test.

## Task Commits

1. **Task 1 (tracer): AppBarButton, InfoBar and SplitView pane render** - `bc8f4de` (fix)
2. **Task 2: CommandsLayout goldens / hand-off** - `cb7978d` (docs). No residual had its root in a file this plan lists, so there were no code commits.

## Verification

- `cargo test -p uno-element --test commands --test layout_controls`: 21 + 28 passed
- `cargo test -p uno-theme-fluent --test commands_fluent`: 3 passed (the 3 named tests)
- `cargo test -p catalog --test catalog_a11y`: 8 passed, with INVISIBLE_GAPS now empty
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0
- Extra checks: `cargo test -p uno-theme-fluent` (all suites), `-p uno-anim` and `-p uno-element` all pass
- `cargo test -p catalog --test goldens_catalog`: 5 passed. Task 2's image-diff loop prints VERIFY-OK: all 4 pairs are listed in the hand-off file, and references and policy are unchanged
- Acceptance: the gap grep returns 0; `--list` shows the 3 named tests

| pair | baseline (08-36/08-43) | after 08-40 |
|------|------------------------|-------------|
| commandslayout-light-ts100-100 | 12.34% (verif) / 19.39% (this base) | 1.9784% |
| commandslayout-dark-ts100-100 | 12.35% | 2.0550% |
| commandslayout-highcontrast-ts100-100 | 18.75% | 1.5400% |
| commandslayout-light-ts150-100 | 20.33% | 5.4104% |

## Deviations from Plan

**1. [Rule 3 - Blocking] Root causes in shared files outside the plan's file list.** Found during Task 1. Fixes 1, 2, 4 and 5 live in `visual_state_manager.rs`, `uno-anim` (`animation.rs`, `key_frame_collection.rs`, `lib.rs`), `framework_template.rs` and `info_bar_panel.rs`. Without them the Task 1 truths cannot hold, and Task 1 asks for fixes "at its root". Each change is small and covered by `commands_fluent.rs`. All of uno-element, uno-anim and uno-theme-fluent still pass. Commit `bc8f4de`.

**2. [Rule 2 - Fidelity] LabelOnRight width storyboard ported.** It was previously a recorded deviation in `tracking/deviations/08-13-command-bar.md` item (6), which is updated.

**3. Plan premise.** The InfoBar KnownGap had already been removed after wave 1, so only the AppBarButton entry was removed here. The InfoBar text was nevertheless still not drawn; it is fixed by root cause 5.

**4. Goldens not green.** All four CommandsLayout pairs are handed off to 08-49 in `08-40-golden-handoff.md`. The causes are the unresolved `AppBarExpandButtonThemeWidth` system resource (MoreButton 26 px instead of 48, `uno-styling/framework_theming.rs`), the Expander expanded-state chevron and content animation (`expander.rs`), and the ts150 LabelOnRight label height (`uno-text`).

**Total deviations:** 2 auto-fixed (Rule 3, Rule 2), 1 plan-premise note, 1 hand-off. **Impact:** the controls render. Golden closure moves to 08-49 as the plan's hand-off rule allows.

## Known Stubs

None.

## Self-Check: PASSED

- crates/uno-theme-fluent/tests/commands_fluent.rs: FOUND
- 08-40-golden-handoff.md: FOUND
- bc8f4de, cb7978d: FOUND in HEAD history

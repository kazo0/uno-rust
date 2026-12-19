---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 03
subsystem: ui
tags: [content-control, content-presenter, user-control, focus-visuals, right-tapped, cursor, template-contract, ctrl-01, ctrl-04]

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-01 automation peers and window peer walk; 07-02 data-driven template-contract suite; 07-12 test queue owned by 07-03
provides:
  - ContentControlOverrides (OnContentChanged, OnContentTemplateChanged, OnContentTemplateSelectorChanged)
  - ContentControl::content_template_root through the registered template presenter
  - UserControl content as its first visual child (layout, VisualTreeHelper, VSM implementation root)
  - ControlOverrides.on_right_tapped_unhandled raised after an unhandled RightTapped
  - FocusVisualPrimary/SecondaryBrush theme-resource defaults
  - IsTabStop per-class default through Control's default_value hook
  - InputSystemCursor::close and NO_CURSOR
  - contract/ContentControl.json and a `(template root)` part name in the contract suite
affects: [07-21, 07-22, 08-01, 08-03, 08-04, 08-05, phase8, phase9]

actuals:
  tokens: 30900
  tasks: 3
  commits: 3
  plan_head_before: 5539108288ea416a731e710dccb312a7002a69cc
  plan_head_after: 1081fc9525a5f7802e37574914776a21bce97c35

tech-stack:
  added: []
  patterns:
    - "Control-family overridables live in per-class tables on ClassVTable::overrides (ContentControlOverrides, ControlOverrides), read with overrides_chain"
    - "A per-class property default is a class default_value hook (IsTabStop on Control, FocusVisual*Brush on FrameworkElement), so GetMetadata(type).DefaultValue is default_value_for on an instance"
    - "get_ImplementationRoot = control::implementation_root (template child or UserControl content), shared by layout, GoToState and state triggers"

key-files:
  created:
    - crates/uno-element/tests/content_controls.rs
    - crates/uno-theme-fluent/tests/contract/ContentControl.json
    - crates/uno-theme-fluent/tests/focus_visual_brushes.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_UserControl.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/Given_UserControl.cs.json
  modified:
    - crates/uno-element/src/content_control.rs
    - crates/uno-element/src/content_presenter.rs
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/user_control.rs
    - crates/uno-element/src/visual_tree_helper.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/focus_properties.rs
    - crates/uno-element/src/gesture_input.rs
    - crates/uno-element/src/input_cursor.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/input_rows.rs
    - crates/uno-element/tests/tree.rs
    - crates/uno-theme-fluent/tests/template_contract.rs
    - six existing inventories (ContentPresenter, FocusVisuals, RightTappedUnhandled, DependencyProperty, InputManager, VisualStateManager, ThemeResource)

key-decisions:
  - "ContentControl, ContentPresenter, UserControl, Border and Viewbox get no automation peer: WinUI's UIElement::OnCreateAutomationPeerImpl returns none and none of them overrides it; the tracer proves the window peer walk descends through ContentControl and its presenter"
  - "UserControl.Content is the UserControl's first visual child (CUserControl::SetContent, Control.cpp:1215); setting Template on a UserControl is refused (CUserControl::SetValue)"
  - "The focus-visual brush default returns none when neither theme key resolves, so focus_rect keeps FocusRectManager's black/white fallback in theme-less hosts (ponytail comment in framework_element.rs)"
  - "A closed ProtectedCursor sends NO_CURSOR (u32::MAX) to the host on the next cursor update; the Win32 host maps unknown shapes to the arrow"
  - "ContentControl has no Fluent style; its contract checks the generic.xaml template's unnamed ContentPresenter root through a `(template root)` part name"

patterns-established:
  - "ContentControlOverrides / ControlOverrides tables follow ItemsControlOverrides"
  - "Fluent-dependent upstream rows are ported in uno-theme-fluent tests with a Port of/Tests header"

requirements-completed: [CTRL-01, CTRL-04]

coverage:
  - id: D1
    description: "Tracer: string content flows through the default template's ContentPresenter as an implicit TextBlock, ContentTemplateRoot reports it, ContentControl has no peer and the peer walk reaches peered content; null content creates no TextBlock"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/content_controls.rs#tracer_string_content_flows_through_the_template_presenter"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/content_controls.rs#null_content_creates_no_implicit_text_block"
        status: pass
    human_judgment: false
  - id: D2
    description: "ContentControl overridables receive old and new values after the base logic"
    requirement: CTRL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/content_controls.rs#content_control_overridables_receive_old_and_new_values"
        status: pass
    human_judgment: false
  - id: D3
    description: "ContentControl template contract (generic.xaml ContentPresenter root)"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test template_contract"
        status: pass
      - kind: other
        ref: "cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D4
    description: "Given_ContentControl (6), Given_UserControl runtime (5) and unit (1), Given_ContentPresenter DataContext (6) rows ported; UserControl hosts content without a presenter; VisualTreeHelper walks single-child hosts"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test content_controls (30 passed)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Control carry-overs: OnRightTappedUnhandled (5 rows), IsTabStop metadata and unsubscribe (2 rows), focus-visual theme brushes (7 rows), ProtectedCursor disposal (1 row), VSM setter-still-wins (1 row)"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test content_controls --test input_rows --test focus_visuals"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test focus_visual_brushes (7 passed)"
        status: pass
    human_judgment: false
  - id: D6
    description: "Every row owned by 07-03 ported or re-dispositioned (no awaiting:07-03 left)"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-03 --test-log <workspace log>: 0 violations for 07-03; exits 1 on 2 pre-existing awaiting:07-07 rows"
        status: fail
    human_judgment: false

duration: 61min
completed: 2026-12-19
status: complete
---

# Phase 07 Plan 03: Content controls with peers, contract, Control carry-overs and tests Summary

**ContentControl overridables and ContentTemplateRoot, UserControl content as a real visual child, OnRightTappedUnhandled, theme-resource focus-visual brushes, IsTabStop metadata and cursor disposal, with 37 upstream rows ported and every 07-03 row closed.**

## Performance

- **Duration:** about 61 min
- **Completed:** 2026-12-19
- **Tasks:** 3
- **Files modified:** 27

## Accomplishments

- `ContentControlOverrides` (`on_content_changed`, `on_content_template_changed`, `on_content_template_selector_changed`) run after the base logic. `ContentControl::content_template_root` returns the child of the template presenter that registered itself (`ConsiderContentPresenterForContentTemplateRoot`), and it is cleared with the template.
- ContentPresenter re-runs `SetDataContext` in ApplyTemplate while it has no child, so a null content drops a local DataContext as WinUI does.
- UserControl: `Content` is the first visual child, laid out by Control's single-child layout and used as the VSM/state-trigger implementation root. UserControl now initializes its state triggers on enter (`CControl::EnterImpl`). Setting `Template` on it is refused.
- VisualTreeHelper walks single-child hosts (Border, ContentPresenter, UserControl, Viewbox). Untemplated ContentControl content and `Popup.Child` stay non-visual.
- `ControlOverrides.on_right_tapped_unhandled` and `Control::invoke_right_tapped_unhandled`. An unhandled `RightTapped` on a right-tap-enabled element bubbles to each Control until one handles it.
- `FocusVisualPrimaryBrush`/`FocusVisualSecondaryBrush` default to `SystemControlFocusVisual*Brush` for the element's theme, then a brush of `SystemBaseHighColor`/`SystemAltMediumColor`.
- `IsTabStop` defaults per class: true on Control, false on UserControl.
- `InputSystemCursor::close`. A closed `ProtectedCursor` resolves to `NO_CURSOR` on the next pointer move.
- `contract/ContentControl.json`. The suite accepts `(template root)` for an unnamed template root.

## Task Commits

1. **Task 1: Tracer, ContentPresenter implicit text and ContentControl overridables:** `dc6629d` (feat)
2. **Task 2: UserControl, Border and Viewbox completion with ported tests:** `56c80f7` (feat)
3. **Task 3: Control carry-overs:** `1081fc9` (feat)

## Verification

- `cargo test --workspace --no-fail-fast`: every test binary passed (exit 0).
- `cargo test -p uno-element --test content_controls`: 30 passed. `--test input_rows`: 6 passed. `focus_visuals`, `panels_border` and `tree` passed in the workspace run.
- `cargo test -p uno-theme-fluent --test template_contract`: 3 passed. `--test focus_visual_brushes`: 7 passed.
- `cargo clippy -p uno-element -p uno-theme-fluent --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask template-contract --check`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-03 --test-log <ws.log>`: **exit 1**, with no 07-03 violation. The two violations are pre-existing `awaiting:07-07` rows in `Given_ItemsControl.cs.json` (`Check_Creation_Count_ItemsSource_After_Load` and `_Before_Load`). 07-07 is already complete, and this plan does not touch those rows.
- `grep -c on_right_tapped_unhandled crates/uno-element/src/control.rs` is 4. `grep -c ContentControlOverrides crates/uno-element/src/content_control.rs` is 7.

## Rows

Ported (37): Given_ContentControl 6, Given_UserControl runtime 5, Given_UserControl unit 1, Given_ContentPresenter 6, Given_FrameworkElement_FocusVisuals 7, Given_UIElement.RightTappedUnhandled 5, Given_DependencyProperty 2, Given_InputManager 1, Given_VisualStateManager 1 (`When_Setter_Value_Equals_Inherited_Value_Setter_Still_Wins`), plus the existing Given_Viewbox row.

Re-dispositioned, each with a reason taken from the upstream body:
- To 08-01: `When_ContentTemplateSelector_And_Default_Style` and `..._And_Uwp` (they use the Tier 2 button family).
- To 08-03: both `When_FindName_ContentControl_*` (TextBox).
- To 08-05: `When_Template_Applied_On_Loading_DataContext_Propagation` and `When_Content_Set_Null_ComboBox` (ComboBox).
- To 08-04: `When_ContentPresenter_ContentBindingPath` (ListView).
- To phase9: `When_UserControl_WriteOnlyProperty_Binding` (a write-only CLR property assigned from XAML) and `When_Theme_Changed_From_Setter_Library` (an x:Class page and a C#-declared control).
- To phase8: 5 rows that are not content-control behaviour. See "Rows needing an owner" below.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] UserControl content was not a visual child and was never laid out**
- **Found during:** Task 2
- **Issue:** `VisualTreeHelper` reported 0 children for a UserControl with content. Control's measure/arrange ignored the content, and `tree.rs` asserted that wrong behaviour.
- **Fix:** Added `control::implementation_root`, used by layout, GoToState and state triggers. VisualTreeHelper now walks single-child hosts. `tree.rs` asserts WinUI's behaviour (`CUserControl::SetContent`).
- **Files modified:** control.rs, visual_tree_helper.rs, visual_state_manager.rs, tests/tree.rs
- **Commits:** 56c80f7, 1081fc9

**2. [Rule 3 - Blocking] The contract suite could not name an unnamed template root**
- **Found during:** Task 1
- **Issue:** ContentControl has no Fluent style. Its generic.xaml template root is an unnamed ContentPresenter, and the contract suite only resolves parts by `x:Name`.
- **Fix:** A part named `(template root)` resolves to `Control::template_root`.
- **Files modified:** crates/uno-theme-fluent/tests/template_contract.rs
- **Commit:** dc6629d

**3. [Rule 1 - Bug] UserControl did not initialize its state triggers**
- **Found during:** Task 3
- **Issue:** `control_enter_tree` returned before `InitializeStateTriggers` for a UserControl.
- **Fix:** The order now matches `CControl::EnterImpl`: the built-in style only for non-UserControl, then the triggers for every live control.
- **Commit:** 1081fc9

**4. Placement:** The focus-visual brush default lives in `framework_element.rs`, not `control.rs`, because the properties belong to FrameworkElement and the upstream rows use a Border. The Fluent-dependent rows are in a new `crates/uno-theme-fluent/tests/focus_visual_brushes.rs`, because uno-element tests cannot load the Fluent corpus. `When_ProtectedCursor_Disposed` was added to `input_rows.rs`, next to the other cursor rows and their helpers.

## Rows needing an owner (flagged for the orchestrator)

07-12 assigned these to 07-03, but their bodies need machinery outside the content-control pass. They are now `awaiting:phase8`, and someone needs to give them a concrete owner:
- `Given_ContentPresenter.When_ContentPresenter_ContentBindingNonPath`: a ControlTemplate presenter with `Content="{Binding Text}"` **loops forever**. SetDataContext runs on every Content change, the Content binding re-points at the string, the binding then fails and the cycle repeats. WinUI breaks this with `m_bInOnApplyTemplate` (ContentPresenter.cpp:80-89). A guard around SetDataContext did not help, because the binding engine re-evaluates after the guarded write returns. The other five page elements are asserted by `content_binding_elements_without_path_match_the_winappsdk_tree`. **This is a UI-thread hang (DoS) for a real pattern.**
- `Given_VisualStateManager.When_Custom_StateTriggers_Initial_State`: template expansion sets the templated parent only on visual members, so a StateTrigger's `RelativeSource TemplatedParent` binding never resolves. This happens for both code-built and XAML-loaded templates.
- `Given_VisualStateManager.When_GoToState_Current_State_Without_Transitions_Setter_Binding_Is_Reevaluated` / `..._Storyboard_Completes_With_New_Values`: binding-valued VisualState setters and `DoubleAnimation.To`.
- `Given_ThemeResource.When_Theme_Changed_ContentControl`: WinUI's default text brush (generic.xaml DefaultTextForegroundThemeBrush plus the theme refreeze) is not ported.

## Known Stubs

None.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: dos | crates/uno-element/src/content_presenter.rs | T-07-04 is only partly mitigated: a presenter whose `Content` is bound with a path that does not exist on its own content loops through SetDataContext (see "Rows needing an owner"). Template and selector callouts hold no class-data borrow. |

## Next Phase Readiness

- 07-21 (icons) and 07-22 (TextBlock peer) can build on `ContentControlOverrides` and the content-template-root plumbing.
- Phase 8 controls get `ControlOverrides.on_right_tapped_unhandled` (ButtonBase, ComboBox and ListBoxItem override it in WinUI).
- The ContentPresenter binding loop should be fixed before the catalog binds presenter content.

## Self-Check: PASSED

- Files: content_controls.rs, ContentControl.json, focus_visual_brushes.rs and the three new inventories exist.
- Commits: dc6629d, 56c80f7 and 1081fc9 are ancestors of HEAD.

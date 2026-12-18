---
phase: 05-input-focus-gestures-and-popups
plan: 26
subsystem: input
tags: [menuflyout, flyout, flyoutbase, placement, d-09, d-10, d-11, tree-08, tracking, flow-direction]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-20 FlyoutBase lifecycle/placement/show-modes/presenter registry, 05-25 Popup target placement and in-window constraint, 05-19 Popup/PopupRoot light dismiss and focus save/restore, 05-18 keyboard routing, 05-15 FocusManager, Phase 4 styling (Style/Setter), 03-12 ContentRoot, 03 FlowDirection transform"
provides:
  - "crates/uno-element/src/menu_flyout.rs: MenuFlyout FlyoutBase subtype (registered at TYPE_MENUFLYOUT 343) with show_at_point(target, point) through the base options path, MenuFlyoutPresenterStyle on a code-built ContentControl/StackPanel presenter (D-09) and the WinUI menu point-placement rule"
  - "flyout_base_placement.rs: update_target_position takes is_menu_flyout (menu ignores Placement at a point; corner at the point, clamped inside the root) + unit test"
  - "flyout_base.rs: presenter registry gains MenuFlyout, Given_Flyout/Given_Flyout_PropertyPropagation Tests headers, FlowDirection mirror fix (popup is not given the target's FlowDirection)"
  - "tracking/deviations/05-20-menu-flyout-presenter.md (D-09 deviation record) and tracking/deviations/05-26-flyout-flow-direction-mirror.md"
  - "crates/uno-element/tests/flyout.rs: 48 tests (21 prior + 27 new: 3 MenuFlyout, 24 ported Uno cases)"
  - "Inventories for Given_Flyout.cs (16 ported/36), Given_MenuFlyout.cs (0/12), Given_Flyout_PropertyPropagation.cs (0/2); every awaiting:05-26 and awaiting:05-20 flyout row settled"
affects: [08-06 Flyout/MenuFlyout/ContentDialog controls, 06-09 Fluent theme XAML, verify-work]

actuals:
  tokens: 21450
  tasks: 1
  commits: 1
  plan_head_before: 53c5f173a1669b9cb8117f9547b76411c4ab8ec7
  plan_head_after: 44e2e13ef519274aa24d06d25f54cd3b113e2320

tech-stack:
  added: []
  patterns:
    - "MenuFlyout is a FlyoutBase subtype whose presenter creator is a PRESENTER_CREATORS row; MenuFlyoutPresenterStyle is applied to the code-built presenter's Style (re-applied on change), shared with Flyout via flyout::apply_presenter_style"
    - "The menu point-placement rule (FlyoutBase_partial.cpp:3247-3283, ctl::is<IMenuFlyout>) is an is_menu_flyout flag on update_target_position: the placement offset switch is skipped, the exclusion rect and root-bounds clamp still apply"
    - "The flyout popup is the presenter's parent in this port's transform chain, so the target's FlowDirection is forwarded to the presenter only; the presenter is the element that differs from its parent and gets the GetFlowDirectionTransform mirror"
    - "Upstream inventories were generated in the capture schema from the pinned Uno blobs (blob + sorted tests + sorted keys) because cargo xtask port-status --capture exits 3 repo-wide on a pre-existing WinUI path citation"

key-files:
  created:
    - crates/uno-element/src/menu_flyout.rs
    - tracking/deviations/05-20-menu-flyout-presenter.md
    - tracking/deviations/05-26-flyout-flow-direction-mirror.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout_PropertyPropagation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs.json
  modified:
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/flyout.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/flyout_base_placement.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/flyout.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_Popup.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_LightDismiss_UITest.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager_DetachedElements.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_VisualTreeHelper.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json

key-decisions:
  - "MenuFlyout ignores Placement when shown at a point: show_at_point passes Position through FlyoutShowOptions and update_target_position skips the placement offset switch for a MenuFlyout, so the presenter's top-left corner is the point (clamped inside the root bounds); the exclusion rect still applies"
  - "D-09: the MenuFlyout presenter is a plain code-built ContentControl holding an empty vertical StackPanel with MenuFlyoutPresenterStyle on its Style; MenuFlyoutItem/MenuFlyoutSubItem/ToggleMenuFlyoutItem/RadioMenuFlyoutItem/MenuFlyoutSeparator, MenuFlyoutPresenter (ItemsControl), Items, presenter default style/TemplateSettings and automation peers are not built and are recorded as awaiting plans 08-06/07-01/06-09 in 05-20-menu-flyout-presenter.md"
  - "show_at_point(target, point) builds FlyoutShowOptions and delegates to FlyoutBase::show_at_with_options, so finite validation (T-05-54), live-tree checks and the lifecycle are the base's"
  - "The flyout popup is not given the target's FlowDirection: in this port the popup is the presenter's parent in the transform chain and forwarding the same direction would suppress the RTL mirror; recorded in 05-26-flyout-flow-direction-mirror.md"
  - "Given_Flyout.cs inventories one row per [TestMethod] (36 rows, 16 ported); the plan's 77 figure counts DataRow/CombinatorialData expansions, which the tracker does not extract"

patterns-established:
  - "MenuFlyout placement tests size the empty D-09 presenter through MenuFlyoutPresenterStyle (ContentControl Width/Height setters) since no menu items exist yet"
  - "Settling a plan's flyout test tracker rows includes inherited awaiting rows pointing at completed flyout plans (05-20) so port-status --check stays at zero violations"

requirements-completed: [TREE-08]

coverage:
  - id: D1
    description: "MenuFlyout opens at a point with FlyoutBase lifecycle and placement rules: show_at_point places the presenter's top-left corner at the point (menu ignores Placement at a point), clamps inside the root bounds near the bottom-right corner, raises Opening/Opened/Closing/Closed, light-dismisses on an outside press, rejects non-finite points, and honors all 12 placement modes via ShowAt with a code-built presenter"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyout.rs#menu_flyout_show_at_point_places_presenter_corner_at_point, menu_flyout_near_corner_stays_inside_root_and_outside_press_closes, menu_flyout_show_at_point_rejects_non_finite_point, check_placement_all_menu_flyout"
        status: pass
      - kind: unit
        ref: "crates/uno-element/src/flyout_base_placement.rs#update_target_position_for_menu_places_corner_at_point_and_clamps_inside"
        status: pass
    human_judgment: false
  - id: D2
    description: "D-09 deviation recorded: code-built ContentControl/StackPanel presenter; menu item types, Items, MenuFlyoutPresenter, presenter default styles, TemplateSettings, automation peers and cascading sub-menus listed as awaiting plans 08-06/07-01/06-09, not stubbed; no ControlTemplate/default style/theme transition required (D-11)"
    requirement: TREE-08
    verification:
      - kind: other
        ref: "tracking/deviations/05-20-menu-flyout-presenter.md; cargo xtask port-status --check (exit 0, 0 violations); cargo xtask stub-gate (exit 0)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Uno's flyout tests ported or dispositioned: Given_Flyout.cs 16 ported / 16 awaiting / 4 n/a of 36 extracted rows; Given_MenuFlyout.cs 0/12/0; Given_Flyout_PropertyPropagation.cs 0/2/0; every inherited awaiting:05-26 and awaiting:05-20 flyout row settled (no token remains)"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/flyout.rs (24 ported Uno cases across Given_Flyout/Given_FlowDirection/Given_Popup/Given_ElementTheme); grep -rho awaiting:05-26 tracking/upstream-tests == 0"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; flyout_base.rs 16/38 tests ported, 16/16 passing; menu_flyout.rs 0/12)"
        status: pass
    human_judgment: false

duration: 12min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 26: MenuFlyout Open/Close/Placement Members, D-09 Record and Ported Uno Flyout Tests Summary

**MenuFlyout opens at a point with the FlyoutBase lifecycle and WinUI's menu corner placement (clamped inside the root), its D-09 code-built presenter is recorded rather than stubbed, and 16 Uno Given_Flyout rows plus 8 inherited flyout rows are ported — 48 flyout tests and a clean port-status gate.**

## Performance

- **Duration:** 12 min
- **Started:** 2026-12-18T06:21:40Z
- **Completed:** 2026-12-18T06:33:40Z
- **Tasks:** 1
- **Files modified:** 20 (6 created, 14 modified)

## Accomplishments
- `crates/uno-element/src/menu_flyout.rs`: `MenuFlyout` (`FlyoutBase` subtype, `TYPE_MENUFLYOUT` 343, registered in `activation.rs`) with `show_at_point(target, point)` via `FlyoutBase::show_at_with_options` + `FlyoutShowOptions.Position`, `MenuFlyoutPresenterStyle` applied to a code-built `ContentControl` holding an empty vertical `StackPanel` (D-09) and re-applied on change, and `create_presenter` appended to `PRESENTER_CREATORS`.
- `flyout_base_placement.rs`: `update_target_position` gains `is_menu_flyout` — a `MenuFlyout` ignores `Placement` at a point (corner at the point, `FlyoutBase_partial.cpp:3247-3283`), exclusion rect and root-bounds clamp still apply; new unit test.
- `flyout_base.rs`: `Tests:` headers for `Given_Flyout.cs` and `Given_Flyout_PropertyPropagation.cs`; presenter registry row for `MenuFlyout`; FlowDirection forwarding fix (popup is the presenter's parent in this port's transform chain, so only the presenter receives the target's direction and mirrors).
- `crates/uno-element/tests/flyout.rs`: 48 tests — 21 prior + 27 new: MenuFlyout corner placement / root clamp / outside press / events, non-finite point rejection, 12-mode menu placement, and 22 ported Uno cases plus 4 inherited rows (`when_flyout_closed_target_does_not_hold_flyout`, `when_flyout_opened_from_ltr_target`, `when_flyout_opened_from_rtl_target`, `when_escape_canceled`, `when_window_deactivated_and_flyout_closing_canceled`, `when_closed_flyout_content_has_active_logical_owner_should_not_accept_focus`, `open_popups_flyouts_unique`, `when_flyout_content_tap_does_not_dismiss_transparent_area_tap_dismisses`).
- Tracking: `tracking/deviations/05-20-menu-flyout-presenter.md` (D-09) and `tracking/deviations/05-26-flyout-flow-direction-mirror.md`; inventories written for the three Uno flyout test files; 7 inherited inventory files updated. `awaiting:05-26` count is 0 (and inherited `awaiting:05-20` flyout rows settled so `port-status --check` is clean).
- Uno test dispositions (inventory rows):
  - `Given_Flyout.cs`: **16 ported / 16 awaiting / 4 n/a** of **36** extracted rows (the plan's "77" counts DataRow/CombinatorialData expansions, which the tracker's `[TestMethod]` extraction does not produce; the inventory has 36 rows).
  - `Given_MenuFlyout.cs`: **0 ported / 12 awaiting / 0 n/a** of **12** (all need MenuFlyoutItem/MenuBar/MenuFlyoutPresenter/theme XAML).
  - `Given_Flyout_PropertyPropagation.cs`: **0 ported / 2 awaiting / 0 n/a** of **2** (need AllowFocusWhenDisabled and live focus-property propagation).

## Task Commits

Each task was committed atomically:

1. **Task 1: MenuFlyout open/close/placement members, the D-09 record, and Uno's flyout tests** - `44e2e13` (feat)

**Plan metadata:** (this commit) (docs: complete 05-26 plan)

## Files Created/Modified
- `crates/uno-element/src/menu_flyout.rs` - `MenuFlyout` vtable/create/`show_at_point`/`MenuFlyoutPresenterStyle`/code-built presenter (D-09)
- `crates/uno-element/src/activation.rs` - `MenuFlyout` vtable at TYPE_MENUFLYOUT 343 (sorted position)
- `crates/uno-element/src/lib.rs` - `menu_flyout` module and `MenuFlyout` re-export
- `crates/uno-element/src/flyout.rs` - `apply_presenter_style` made `pub(crate)` for reuse
- `crates/uno-element/src/flyout_base.rs` - presenter registry row, `Tests:` headers, `is_menu_flyout` into placement, FlowDirection mirror fix
- `crates/uno-element/src/flyout_base_placement.rs` - `is_menu_flyout` parameter on `update_target_position` + unit test
- `crates/uno-element/tests/flyout.rs` - 27 new tests (3 MenuFlyout + 24 ported/inherited Uno cases)
- `tracking/deviations/05-20-menu-flyout-presenter.md` - D-09 deviation record
- `tracking/deviations/05-26-flyout-flow-direction-mirror.md` - FlowDirection forwarding deviation record
- `tracking/upstream-tests/uno/.../Given_Flyout.cs.json`, `Given_Flyout_PropertyPropagation.cs.json`, `Given_MenuFlyout.cs.json` - new inventories
- `tracking/upstream-tests/uno/.../Given_Popup.cs.json`, `Given_Popup_LightDismiss_UITest.cs.json`, `Given_ElementTheme.cs.json`, `Given_FlowDirection.cs.json`, `Given_FocusManager_DetachedElements.cs.json`, `Given_VisualTreeHelper.cs.json`, `KeyboardAcceleratorTests.cs.json`, `Given_FindName.cs.json` - awaiting:05-26/05-20 rows settled

## Decisions Made
- MenuFlyout ignores `Placement` when positioned at a point: the point is the presenter's top-left corner, clamped inside the root; the exclusion rect still shifts it (`FlyoutBase_partial.cpp:3247-3283`).
- D-09 presenter is a plain `ContentControl` with an empty vertical `StackPanel`; menu item types, `Items`, `MenuFlyoutPresenter`, default style, TemplateSettings, automation peers and cascading sub-menus are recorded as awaiting plans 08-06/07-01/06-09, not stubbed.
- `show_at_point` delegates to the base options path, so non-finite points are rejected with `PropertyValue::InvalidValue` before any state change (T-05-54).
- The target's `FlowDirection` is forwarded to the presenter only (not the popup): the popup is the presenter's parent in this port's transform chain, so forwarding the same direction would suppress the RTL mirror; recorded as a behaviour deviation.
- The D-09 deviation file is named `05-20-menu-flyout-presenter.md` as the plan's file list specifies, though authored in plan 05-26.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] RTL flyout content was not mirrored**
- **Found during:** Task 1 (porting `Given_FlowDirection.When_Flyout_Opened_From_RTL_Target`)
- **Issue:** `forward_target_properties_to_presenter` set the target's `FlowDirection` on both the presenter and the popup. In this port the popup is the presenter's parent in `transform_to_visual`, so presenter and parent had equal directions and `flow_direction_transform` returned identity — the first StackPanel child stayed left of the second.
- **Fix:** forward the target's `FlowDirection` to the presenter only (popup keeps its default LTR, modelling WinUI's LTR `PopupPanel` parent); documented in `tracking/deviations/05-26-flyout-flow-direction-mirror.md`.
- **Files modified:** `crates/uno-element/src/flyout_base.rs`, `tracking/deviations/05-26-flyout-flow-direction-mirror.md`
- **Verification:** `when_flyout_opened_from_rtl_target` and `when_flyout_opened_from_ltr_target` pass; full workspace tests pass in `port-status --check`.
- **Committed in:** `44e2e13` (Task 1)

**2. [Rule 2 - Missing Critical] Menu point-placement rule added beyond the listed files**
- **Found during:** Task 1 (menu placement requirement)
- **Issue:** `update_target_position` always applied the placement offset; WinUI's `UpdateTargetPosition` skips it for a `MenuFlyout` (`ctl::is<IMenuFlyout>`), so the menu corner would not sit at the point.
- **Fix:** added `is_menu_flyout` to `flyout_base_placement::update_target_position`, computed from `is_assignable_from(TYPE_MENUFLYOUT, …)` in `flyout_base::perform_placement`; updated two unit-test call sites and added a menu placement unit test.
- **Files modified:** `crates/uno-element/src/flyout_base_placement.rs`, `crates/uno-element/src/flyout_base.rs`
- **Verification:** `menu_flyout_show_at_point_places_presenter_corner_at_point`, `menu_flyout_near_corner_stays_inside_root_and_outside_press_closes`, `update_target_position_for_menu_places_corner_at_point_and_clamps_inside`.
- **Committed in:** `44e2e13` (Task 1)

**3. [Rule 3 - Blocking] `apply_presenter_style` reuse in `flyout.rs`**
- **Found during:** Task 1
- **Issue:** `MenuFlyoutPresenterStyle` needs the same Style application as `Flyout.FlyoutPresenterStyle`; the helper was private to `flyout.rs`.
- **Fix:** made `flyout::apply_presenter_style` `pub(crate)` and reused it in `menu_flyout.rs`.
- **Files modified:** `crates/uno-element/src/flyout.rs`
- **Verification:** `check_placement_all_menu_flyout` (presenter sized through the style) and all flyout tests pass.
- **Committed in:** `44e2e13` (Task 1)

**4. [Rule 2 - Missing Critical] Settled inherited `awaiting:05-20` flyout rows**
- **Found during:** Task 1 (`port-status --check`)
- **Issue:** `port-status --check` failed on four flyout-related rows still pointing at the completed plan 05-20 (`Given_Popup.When_Window_Deactivated_And_Flyout_Closing_Canceled`, `Given_Popup_LightDismiss_UITest.When_Flyout_ContentTap_DoesNotDismiss_TransparentAreaTap_Dismisses`, `Given_FocusManager_DetachedElements.When_Closed_Flyout_Content_Has_Active_Logical_Owner_Should_Not_Accept_Focus`, `Given_VisualTreeHelper.OpenPopups_Flyouts_Unique`).
- **Fix:** ported all four as code-built tests in `tests/flyout.rs` and marked the rows `ported`.
- **Files modified:** `crates/uno-element/tests/flyout.rs`, the four inventory JSON files
- **Verification:** `port-status --check` exits 0 with 0 violations.
- **Committed in:** `44e2e13` (Task 1)

---

**Total deviations:** 4 auto-fixed (1 bug, 2 missing critical, 1 blocking)
**Impact on plan:** No scope creep; the menu point-placement flag and the FlowDirection fix are required for the plan's stated placement and ported RTL tests, and the extra four ports settle the `port-status --check` gate.

## Prohibitions Check

- **MUST NOT build MenuFlyoutItem, MenuFlyoutSubItem, ToggleMenuFlyoutItem, RadioMenuFlyoutItem, MenuFlyoutSeparator or MenuFlyoutPresenter (D-09):** none are built; the presenter is a plain `ContentControl` with an empty vertical `StackPanel`; `MenuFlyout.Items` accessor is not implemented. The D-09 deviation record lists every awaited item and its owning ROADMAP phase/plan (08-06, 07-01, 06-09).
- **MUST NOT require a ControlTemplate, default style or theme transition for MenuFlyout to open, place or close (D-11):** all tests build trees in code; the presenter hosts its content with no template and no transition; placement and light dismiss are pure layout/hit-test logic.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; T-05-54 is mitigated by the base options path's finite checks (`menu_flyout_show_at_point_rejects_non_finite_point`) and root-bounds clamping in `update_target_position` (`menu_flyout_near_corner_stays_inside_root_and_outside_press_closes`, unit test) |

## Known Stubs

None - no stub patterns in the created/modified files. Documented D-09 ceiling: the menu opens an empty code-built presenter until plan 08-06 builds `MenuFlyoutPresenter`, `Items` and the menu item types; cascading sub-menus, presenter default styles/TemplateSettings and automation peers are recorded in `tracking/deviations/05-20-menu-flyout-presenter.md`.

## Issues Encountered
- `cargo xtask port-status --capture` exits 3 repo-wide (pre-existing: `crates/uno-binding/src/property_path_listener.rs` cites a WinUI path absent at pin `14364e6c`). The three new inventories were generated in the capture schema from the pinned Uno blobs (`671b53b8…`, `c5736b13…`, `c2a14723…`) with the tracker's `[TestMethod]` extraction and sorted keys, as plan 05-25 did.
- `libSkiaSharp` is not cached inside the worktree, so the workspace tests in `port-status --check` fail to load Skia without `UNO_SKIA_LIB`; verification ran with `UNO_SKIA_LIB` pointing at the main checkout's cached `libSkiaSharp.dll` (no repo change).
- The plan's "Given_Flyout.cs (77)" count counts `DataRow`/`CombinatorialData` expansions; the tracker extracts 36 `[TestMethod]` rows. `grep -c '"ported"'` is 16 (>= 15).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 08-06 (`Flyout, MenuFlyout, ContentDialog`) can build `MenuFlyoutPresenter` (ItemsControl), `Items`, the menu item types and cascading sub-menus on this subtype, replacing the D-09 code-built presenter; the deviation record lists what it owns.
- Plan 06-09 (Fluent theme XAML) owns presenter default styles, TemplateSettings and theme forwarding to the presenter (the `awaiting:06-09` rows in `Given_ElementTheme` and `Given_MenuFlyout`).
- Plan 06-08 owns `FlyoutBase.XamlRoot` (the `awaiting:06-08` rows in `Given_Flyout`).
- Open for verify-work: the plan's "77" test count vs 36 tracker rows; the RTL FlowDirection forwarding deviation; `MenuFlyout` member count 1/3 in `port-status` (Items and ShowAt method name not present by design).

## Verification Results
- `cargo test -p uno-element --test flyout` - 48 passed
- `cargo test -p uno-element --test activation` - 7 passed
- `cargo test -p uno-element --lib flyout_base_placement` - 12 passed
- `cargo xtask port-status --check` (with `UNO_SKIA_LIB`) - exit 0, 0 violations; `flyout_base.rs | 19/28 | 16/38 | 16/16`, `menu_flyout.rs | 1/3 | 0/12 | 0/0`
- `cargo xtask stub-gate` - exit 0
- `cargo xtask core-purity` - exit 0
- `cargo clippy -p uno-element --all-targets -- -D warnings` - clean
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/menu_flyout.rs`, `tracking/deviations/05-20-menu-flyout-presenter.md`, `tracking/deviations/05-26-flyout-flow-direction-mirror.md`, `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json`, `Given_Flyout_PropertyPropagation.cs.json`, `Given_MenuFlyout.cs.json`, `05-26-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `44e2e13`.
- Gates: flyout (48 passed), activation (7 passed), placement unit tests (12 passed), port-status --check (exit 0, 0 violations), stub-gate, core-purity, clippy workspace (clean).

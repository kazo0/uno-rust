---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 14
subsystem: testing
tags: [tracking, port-status, flyout, tooltip, theme, gap-closure]
requires:
  - phase: 06-xaml-loader-fluent-theme-and-readiness-gate
    provides: 06-12 SUMMARY (the 6 Given_ResourceDictionary rows settled first)
provides:
  - 15 Given_Flyout / Given_MenuFlyout / Given_ToolTip / Given_ElementTheme rows re-dispositioned
  - port-status --check green (0 violations)
affects: [07-09, 08-11]
actuals:
  tokens: 2165
  tasks: 2
  commits: 2
plan_head_before: a43da524bf4fb3cccaa8f4f9b14cba2e96555849
plan_head_after: c70b3c2cdd09dbc01b482737cdea65390a1a8154
tech-stack:
  added: []
  patterns: []
key-files:
  created: []
  modified:
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
key-decisions:
  - "Flyout/MenuFlyout/ElementTheme rows re-point to 08-11, whose Task 3 owns the Flyout/MenuFlyout retrofit and flips awaiting:08-11 rows in these inventories"
  - "ToolTip owner-subtree theme row re-points to 07-09, which owns Given_ToolTip.cs.json and the ToolTip control pass"
  - "No row was portable today: FlyoutBase.XamlRoot is never populated, FlyoutBase forwards no theme to the presenter, and uno-element cannot reach the XAML loader without a cyclic dev-dependency"
requirements-completed: [APP-05, RES-06]
coverage:
  - id: D1
    description: "All 15 stale flyout/menu-flyout/tooltip/theme rows carry true dispositions and port-status --check is green"
    requirement: APP-05
    verification:
      - kind: other
        ref: "cargo xtask port-status --check"
        status: pass
    human_judgment: false
  - id: D2
    description: "Each re-pointed reason is grounded in the upstream test body and names an existing unexecuted PLAN.md"
    verification: []
    human_judgment: true
    rationale: "Whether a re-point reason accurately matches the upstream body and the owning plan's scope is a review judgment; the automated gate only checks plan existence and completed-plan staleness."
duration: 20min
completed: 2026-12-19
status: complete
---

# Phase 6 Plan 14: G-06-02 Flyout/MenuFlyout/ToolTip/ElementTheme stale-row closure Summary

**All 15 remaining G-06-02 rows re-dispositioned to their real owners (08-11 for Flyout/MenuFlyout/ElementTheme, 07-09 for ToolTip); none was portable without production code, and `cargo xtask port-status --check` exits 0.**

## Performance

- **Started:** 2026-12-19T04:35:00Z
- **Completed:** 2026-12-19T04:55:08Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments

- Re-pointed the 5 rows that pointed at completed 06-04/06-08 plans (Given_Flyout x4, Given_MenuFlyout x1).
- Re-pointed the 10 rows that pointed at completed 06-09 (Given_Flyout x2, Given_MenuFlyout x3, Given_ToolTip x1, Given_ElementTheme x4).
- `cargo xtask port-status --check` exits 0 with zero violations (was 207 at the base, of which 15 were these rows and 192 were the missing-libSkiaSharp environmental failures in the fresh worktree — see Issues Encountered).

## Re-dispositions

| Row | Inventory | New disposition | Target | Evidence (upstream body vs port) |
|-----|-----------|-----------------|--------|----------------------------------|
| When_AttachedFlyout_Popup_XamlRoot | Given_Flyout | awaiting:08-11 | 08-11 | Asserts `flyout.XamlRoot == host.XamlRoot` before/after ShowAttachedFlyout. `FlyoutBase` never writes `PROP_FLYOUTBASE_XAMLROOT`; Popup and Child XamlRoot do resolve while open, but FlyoutBase.XamlRoot stays null. |
| When_Flyout_Popup_XamlRoot | Given_Flyout | awaiting:08-11 | 08-11 | Same assertions after `flyout.ShowAt(host)`; FlyoutBase.XamlRoot is null. |
| When_Opening_XamlRootIsSet | Given_Flyout | awaiting:08-11 | 08-11 | Captures `Flyout.XamlRoot` in the `Opening` handler and compares to `host.XamlRoot`; FlyoutBase.XamlRoot is never set (let alone before Opening). |
| When_PlacementTarget_Binding | Given_Flyout | awaiting:08-11 | 08-11 | XAML-loaded page with `Button.ContextFlyout`, DataContext=42 bound to `Button.Content`. `ContextFlyout` is table-only (no uno-element wiring), and uno-element tests cannot reach uno-xaml (cyclic dev-dependency). |
| When_MenuFlyout_DataContext_Changes_In_Opening | Given_MenuFlyout | awaiting:08-11 | 08-11 | XAML page with `Button.Flyout` (MenuFlyout) and `MenuFlyoutItem.Text` bound to DataContext changed in Opening. `MenuFlyoutItem` is not ported yet (08-11 Task 1/2). |
| When_Flyout_Opened_From_Inner_Light_Boundary_Resolves_Light_ThemeResource | Given_Flyout | awaiting:08-11 | 08-11 | XAML nested Dark/Light boundaries; asserts flyout content ActualTheme=Light and its `{ThemeResource}` resolves Green. Needs XamlReader and FlyoutBase theme forwarding (not implemented). |
| When_Flyout_Opened_From_Light_Subtree_Under_Dark_App_Resolves_Light_ThemeResource | Given_Flyout | awaiting:08-11 | 08-11 | XAML Light subtree under Dark app; same ActualTheme + ThemeResource assertions; FlyoutBase forwards no theme. |
| When_Flyout_Menu_Uses_Owner_Subtree_Theme_Light_Under_Dark_App | Given_MenuFlyout | awaiting:08-11 | 08-11 | XAML Light host with `Button.Flyout`; asserts owner and flyout TextBlock ActualTheme=Light and Foreground `{ThemeResource}` Green. Needs XamlReader, ThemeResource resolution, FlyoutBase theme forwarding. |
| When_MenuFlyout_Item_Uses_Owner_Subtree_Theme_Light_Under_Dark_App | Given_MenuFlyout | awaiting:08-11 | 08-11 | Same setup with `MenuFlyoutItem.Foreground` `{ThemeResource}`; needs MenuFlyoutItem plus theme forwarding. |
| When_MenuFlyout_Opens_First_Time_Foreground_Should_Not_Flash_Wrong_Theme | Given_MenuFlyout | awaiting:08-11 | 08-11 | Snapshots MenuFlyoutItem Foreground at ShowAt's synchronous tail and later idles; needs MenuFlyoutItem and theme forwarding before the first frame. |
| When_ToolTip_Label_Uses_Owner_Subtree_Theme_Light_Under_Dark_App | Given_ToolTip | awaiting:07-09 | 07-09 | XAML Light host, `ToolTip.IsOpen = true`; asserts label ActualTheme=Light and `{ThemeResource}` Foreground Green. ToolTip's popup is parentless and inherits no owner theme; 07-09 owns Given_ToolTip.cs.json and the ToolTip control pass. |
| When_Flyout_Opened_From_Dark_Region_Has_Dark_Theme | Given_ElementTheme | awaiting:08-11 | 08-11 | Code-built Dark border + attached flyout; asserts flyout content ActualTheme=Dark. Needs `FlyoutBase::ForwardThemeToPresenter` from the nearest RequestedTheme boundary. |
| When_Flyout_PlacementTarget_Theme_Changes_Flyout_Updates | Given_ElementTheme | awaiting:08-11 | 08-11 | Opens flyout, changes root RequestedTheme Light->Dark while open, asserts content ActualTheme=Dark. Needs forwarding plus ActualThemeChanged tracking while open. |
| When_Flyout_Target_Theme_Changes_Flyout_Updates | Given_ElementTheme | awaiting:08-11 | 08-11 | Same assertion with the target's ancestor theme changed while open; needs forwarding plus ActualThemeChanged tracking. |
| When_Nested_Theme_Boundary_Flyout_Gets_Nearest_Theme | Given_ElementTheme | awaiting:08-11 | 08-11 | Outer Light / inner Dark with attached flyout; asserts Dark (nearest boundary). Needs theme forwarding. |

## Task Commits

1. **Task 1: XamlRoot and XAML-page flyout rows (5 rows)** - `f14de0e` (chore)
2. **Task 2: Theme-forwarding rows (10 rows) and the whole-gate check** - `c70b3c2` (chore)

## Files Created/Modified

- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json` - 6 rows re-dispositioned
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs.json` - 4 rows re-dispositioned
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json` - 1 row re-dispositioned
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json` - 4 rows re-dispositioned

No `crates/*/src` or `crates/*/Cargo.toml` file changed; no Rust test was added because no row's assertions hold today.

## Decisions Made

- 08-11 owns the flyout/menu/ElementTheme rows: its Task 3 is the Flyout/MenuFlyout retrofit and explicitly flips `awaiting:08-11` rows in `Given_Flyout.cs.json`, `Given_MenuFlyout.cs.json` and `Given_ElementTheme.cs.json`.
- 07-09 owns the ToolTip theme row: its Task 3 owns `Given_ToolTip.cs.json` and the ToolTip control pass. Note that 07-09's plan text names DataContext propagation but not owner-subtree theme forwarding explicitly; its Task 3 "port every row reachable ... else re-disposition with a body-grounded reason" still covers this row.
- `When_PlacementTarget_Binding` points to 08-11 rather than 08-01 (where the existing Button.ContextFlyout rows point): 08-11 owns `Given_Flyout.cs.json` and the Flyout retrofit, while 08-01 is the API-model foundation only.

## Deviations from Plan

None - plan executed exactly as written (all 15 rows were non-portable, which the plan's "otherwise re-pointed" branch covers; no test file needed editing).

## Issues Encountered

- The fresh worktree lacked `.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`, so the first `port-status --check` and `cargo test --workspace` reported 192 "ported ... is not passing" violations across Skia-dependent tests (environmental, not a regression). Copied the cached DLL from `X:/src/uno-rust/.cache/` (gitignored) into the worktree cache; with it present `cargo xtask port-status --check` exits 0 and `cargo test --workspace --no-fail-fast` exits 0 with 0 failed. No repository file changed.

## Known Stubs

None.

## Threat Flags

None - tracker JSON only; no new surface.

## Verification

- `cargo test -p uno-element --test flyout --test theme_flip --test tool_tip`: 54 + 46 + 42 passed, 0 failed.
- `cargo xtask port-status --check`: exit 0, 0 violations.
- `cargo test --workspace --no-fail-fast`: exit 0, 0 failed.
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
- `cat <4 JSONs> | grep -c '"awaiting:06-0'`: 0.
- `git diff --name-only -- crates/*/src crates/*/Cargo.toml`: empty.
- 07-09-PLAN.md and 08-11-PLAN.md exist; neither has a SUMMARY.md.

## Self-Check: PASSED

- All 4 modified files exist; commits f14de0e and c70b3c2 are ancestors of HEAD.
- port-status reports no violation in the four inventories; workspace tests pass.

## Next Phase Readiness

G-06-02 is closed: all 21 rows (6 in 06-12, 15 here) carry true dispositions and `port-status --check` is green.

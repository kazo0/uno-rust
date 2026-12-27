# Phase 11: Popup, Event and Lost-Edit Fixes - Context

**Gathered:** 2026-12-26, from the milestone audit and the owner's answers to it. No separate discussion was held.
**Status:** Ready for planning

<domain>
## Phase Boundary

Close gaps G1, G2 and G3 and warnings W1, W2, W8 and W10 of `.planning/v1.0-MILESTONE-AUDIT.md`. The success criteria in ROADMAP.md (Phase 11) fix the scope.

Out of scope, by the owner on 2026-12-26: `WrapGrid` (G4, now LAYT-11), C input callbacks (W3 and W4, now ABI-06), and the browser host services (W5 to W7, now APP-13). `NavigationViewItem.MenuItems` (W9) is not part of this phase either.
</domain>

<decisions>
## Implementation Decisions

- **D-01:** Fix the shared core once. The loader, the compiler and the C ABI share the popup, property and event code, so no fix may live in only one of them. If a fix needs generated code to change, say why the core cannot carry it.
- **D-02:** Follow the WinUI C++ at `14364e6c`, with Uno at `2644c82a6f` for edge cases. In particular: `FlyoutBase::OnPresenterSizeChanged`, `PerformPlacement` and `ForwardThemeToPresenter`; the theme walk in `CCoreServices::NotifyThemeChange` and `CPopup`; `ToolTipService` property-changed registration; `UIElement` `ContextRequested` and `ContextFlyout`.
- **D-03:** Port the upstream rows that name the missing behaviour, now `n/a` or `awaiting`, in the Flyout, MenuFlyout, ToolTip and ElementTheme inventories. A row that stays excluded needs a reason that is still true.
- **D-04:** Every fix has a test that fails on the code before it. Flyout placement and theme tests check both the first open and a reopen. At least one test uses the catalog's own `FlyoutsDialogs` page, because comparing the compiled build with the loader hid these defects.
- **D-05:** The event inventory is a test over the API model. It lists the events that nothing raises, with a reason for each. It may not pass by listing the seven events in criterion 5.
- **D-06:** Goldens, references, comparison policies, thresholds and the size budget stay unchanged. If a correct fix changes a golden, stop and report the image pair; only the owner approves a new one.
- **D-07:** No new dependency.
- **D-08:** Never hold a `RefCell` borrow across a callback, and never let a handler panic a page (Phase 9, 09-28 and 09-29).
</decisions>

<canonical_refs>
## Canonical References

- `.planning/v1.0-MILESTONE-AUDIT.md`: evidence with file and line for each gap
- `.planning/phases/09-xaml-compiler-and-theme-trimming/deferred-items.md`: entries 09-27 (tooltips) and 09-29 (NumberBox)
- `.planning/phases/09-xaml-compiler-and-theme-trimming/09-26-SUMMARY.md`: how a `{Binding}` edit is written when an element leaves the tree, the pattern for NumberBox
- `crates/uno-element/src/flyout_base.rs:905-960`, `crates/uno-styling/src/framework_theming.rs:225-255`, `crates/uno-element/src/text_block.rs:175-195`, `crates/uno-element/src/tool_tip_service.rs:922-942`
- `C:/Users/SteveBilogan/AppData/Local/Temp/claude/631830fcb65265d0/7ba7074c-220e-4829-9e0b-4d032ba49499/scratchpad/integration-audit-TmEOOd/tests/p.rs` and `cat.rs`: the audit's probes. They are temporary, so tests must not depend on them.
</canonical_refs>

<deferred>
## Deferred Ideas

- `NavigationViewItem.MenuItems` (hierarchical navigation, CTRL-03)
- The empty right-click menu of a TextBox in the browser (Phase 10 deferred items), unless the `ContextRequested` work explains it
</deferred>

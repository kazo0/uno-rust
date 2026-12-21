---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
reviewed: 2026-12-21T01:14:47Z
revision: ae843e74a6ef35338f5781c0059040d55a572aea
depth: standard
files_reviewed: 111
files_reviewed_list:
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-01-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-02-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-03-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-04-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-05-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-06-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-07-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-08-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-09-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-10-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-11-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-12-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-13-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-14-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-15-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-16-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-17-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-18-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-19-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-20-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-21-PLAN.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-VERIFICATION.md
  - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md
  - Cargo.lock
  - api/model/ids.lock
  - apps/catalog/Cargo.toml
  - apps/catalog/pages/TextInput.xaml
  - apps/catalog/src/main.rs
  - apps/catalog/src/pages.rs
  - apps/catalog/src/settings.rs
  - apps/catalog/src/shell.rs
  - apps/catalog/tests/catalog_a11y.rs
  - apps/catalog/tests/catalog_focus.rs
  - apps/catalog/tests/catalog_pages.rs
  - apps/catalog/tests/goldens_catalog.rs
  - crates/uno-element/src/automation/automation_event_sink.rs
  - crates/uno-element/src/automation/automation_peer.rs
  - crates/uno-element/src/automation/framework_element_automation_peer.rs
  - crates/uno-element/src/button.rs
  - crates/uno-element/src/buttons/button_automation_peer.rs
  - crates/uno-element/src/buttons/radio_button.rs
  - crates/uno-element/src/commands/app_bar.rs
  - crates/uno-element/src/commands/app_bar_button.rs
  - crates/uno-element/src/commands/command_bar.rs
  - crates/uno-element/src/dialogs/content_dialog.rs
  - crates/uno-element/src/dropdowns/auto_suggest_box.rs
  - crates/uno-element/src/dropdowns/auto_suggest_box_event_args.rs
  - crates/uno-element/src/dropdowns/combo_box.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/items_control.rs
  - crates/uno-element/src/layout_controls/expander.rs
  - crates/uno-element/src/layout_controls/info_bar.rs
  - crates/uno-element/src/layout_controls/split_view.rs
  - crates/uno-element/src/menu_flyout.rs
  - crates/uno-element/src/menu_flyout_item.rs
  - crates/uno-element/src/menu_flyout_sub_item.rs
  - crates/uno-element/src/navigation/navigation_view.rs
  - crates/uno-element/src/popup.rs
  - crates/uno-element/src/range/progress_bar.rs
  - crates/uno-element/src/range/progress_ring.rs
  - crates/uno-element/src/range/slider.rs
  - crates/uno-element/src/range/tick_bar.rs
  - crates/uno-element/src/scrolling/range_base.rs
  - crates/uno-element/src/selectors/grid_view.rs
  - crates/uno-element/src/selectors/list_view.rs
  - crates/uno-element/src/selectors/list_view_base.rs
  - crates/uno-element/src/selectors/selector.rs
  - crates/uno-element/src/tabs/tab_view.rs
  - crates/uno-element/src/text_block.rs
  - crates/uno-element/src/text_editing/mod.rs
  - crates/uno-element/src/text_editing/number_box.rs
  - crates/uno-element/src/text_editing/number_box_parser.rs
  - crates/uno-element/src/text_editing/parsed_text.rs
  - crates/uno-element/src/text_editing/password_box.rs
  - crates/uno-element/src/text_editing/password_box_automation_peer.rs
  - crates/uno-element/src/text_editing/text_box.rs
  - crates/uno-element/src/text_editing/text_selection.rs
  - crates/uno-element/src/text_input.rs
  - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
  - crates/uno-element/src/virtualization/modern_collection_base_panel_container_content_changing.rs
  - crates/uno-element/src/virtualization/modern_collection_base_panel_iicg2.rs
  - crates/uno-element/src/virtualization/modern_collection_base_panel_interaction.rs
  - crates/uno-element/tests/buttons.rs
  - crates/uno-element/tests/commands.rs
  - crates/uno-element/tests/dropdowns.rs
  - crates/uno-element/tests/flyouts.rs
  - crates/uno-element/tests/items_wrap_grid.rs
  - crates/uno-element/tests/layout_controls.rs
  - crates/uno-element/tests/navigation_view.rs
  - crates/uno-element/tests/range.rs
  - crates/uno-element/tests/scroll_primitives.rs
  - crates/uno-element/tests/selectors.rs
  - crates/uno-element/tests/support/mod.rs
  - crates/uno-element/tests/tab_view.rs
  - crates/uno-element/tests/text_input.rs
  - crates/uno-element/tests/theme_flip.rs
  - crates/uno-host-headless/src/headless_host.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-props/src/events.rs
  - crates/uno-styling/src/framework_theming.rs
  - crates/uno-text/src/unicode_text.rs
  - crates/uno-theme-fluent/corpus/Resources/PriorityDefault/CommandBar_themeresources.xaml
  - crates/uno-theme-fluent/tests/range_fluent.rs
  - image-diff-policy.toml
  - tools/oracles/uno-capture/Scenes/CatalogScene.cs
  - tools/xtask/src/port_status.rs
  - tracking/deviations/08-01-tracker-out-of-plan.md
  - tracking/deviations/08-13-command-bar.md
  - tracking/deviations/08-21-a11y-scope.md
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json
findings:
  critical: 2
  warning: 5
  info: 0
  total: 7
  necessity: 0
status: issues_found
---

# Phase 8: Code Review Report

**Reviewed:** 2026-12-21T01:14:47Z

**Depth:** standard

**Files Reviewed:** 111

**Status:** issues_found

## Summary

At `ae843e74a6ef35338f5781c0059040d55a572aea`, 42 of the 47 flagged statements have supporting evidence in the paths reviewed. Five have conflicting evidence. Two blockers affect range controls. The warnings cover numeric validation, progress geometry, diagnostic privacy, outside-click dismissal and an already documented high-contrast limitation.

This is a targeted review of the flags in `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-VERIFICATION.md:150`. The phase resolver returned a resolved task-commit scope. I traced the relevant implementation, shared dependencies and tests at the integrated revision. G1–G10 remain closed here. G11–G13 have separate owners. No v2 work, approvals, policy changes or changes to the verification status are proposed.

**Evidence limits.** Supported means no counterexample found on the inspected paths. Automated review cannot substitute for human judgment or prove the absence of all reentrant call chains, diagnostic sinks or platform-specific behavior. Direct and routed events use snapshots at `crates/uno-props/src/events.rs:298-325` and `crates/uno-element/src/event_manager.rs:294-313`. I also checked the calling scopes because a snapshot alone cannot release a caller's borrow. Some tests exercise ordinary event order only.

## Narrative Findings (AI reviewer)

The two blockers affect valid public Slider calls. The additional findings below distinguish reproduced behavior from static analysis.

## Critical Issues

### CR-01: A ValueChanged handler can leave a Slider with inverted bounds

**File:** `crates/uno-element/src/scrolling/range_base.rs:155-169,234-267,332-335`, `crates/uno-element/src/range/slider.rs:434-436,820-824`

**Issue:** BLOCKER. The shared RangeBase bypass for internal writes stays active during callbacks. The same control's public setter then skips coercion. The outer write commits a maximum calculated before the callback. The final value clamp cannot repair the inverted bounds. This is a state error even though the callback holds no RefCell borrow.

**Reproduction:** Start a Slider at 0..100 with Value 50. In ValueChanged, if Value is 10 set Minimum to 200. Set Maximum to 10. Both setters returned Ok in the probe. The final (Minimum, Value, Maximum) was (200, 200, 10). `crates/uno-element/tests/scroll_primitives.rs:529-549` checks a handler writing to a *different* range.

**Fix:** Limit the bypass to the specific internal write. Serialize reentrant public changes until the enclosing range transition commits or reconcile the bounds again before committing. Exercise this sequence on Slider and ProgressBar and check the invariant after every dispatch and on return.

### CR-02: TickBar can exhaust memory for finite slider ranges

**File:** `crates/uno-element/src/range/tick_bar.rs:50,89-121,128-140`

**Issue:** BLOCKER. Flooring pixel spacing at one before computing the skip factor caps that factor at 20. The loop creates a Rectangle per retained logical tick even when its position lies far outside the track.

**Reproduction:** Use the Fluent fixture in `crates/uno-theme-fluent/tests/range_fluent.rs:185-209`, width 218, Inline ticks, Minimum 0, Maximum 10,000 and TickFrequency 1. The probe counted 501 children for roughly 200 pixels of track with a 20-pixel minimum gap. Maximum 1,000,000,000 implies 50,000,001 children by arithmetic. I did not run that allocation.

**Fix:** Bound the count by the usable track length divided by the minimum gap, plus the initial tick. Choose a logical stride using the unfloored spacing. Handle zero length and non-finite intermediate ratios before allocating. Test the count and last offset for dense ranges in both orientations.

## Warnings

### WR-01: Finite opposite bounds overflow progress layout

**File:** `crates/uno-element/src/range/progress_bar.rs:248-255`, `crates/uno-element/src/range/slider.rs:820-843`

**Issue:** WARNING. The difference of two finite endpoints can be infinite. ProgressBar multiplies by a zero increment and Slider divides by an infinite span.

**Reproduction:** In the 200-pixel Fluent bar from `crates/uno-theme-fluent/tests/range_fluent.rs:90-100`, use −f64::MAX and f64::MAX. The probe read indicator Width 0 at Value 0 and NaN at the maximum, where 100 and 200 were expected. Slider's midpoint calculation similarly yields 1 by inspection.

**Fix:** Normalize the operands by the larger magnitude when subtraction overflows, compute a bounded fraction before multiplying by pixels, and test both endpoints and the midpoint for finite dimensions.

### WR-02: Debug formatting reveals committed and composing text

**File:** `crates/uno-element/src/text_editing/mod.rs:72-78`, `crates/uno-element/src/text_editing/text_box.rs:168-171,686-695`

**Issue:** WARNING. Derived Debug includes the model's text and IME buffer and the BeforeTextChanging payload's NewText. I found no automatic logging or disk write. The exposure occurs when diagnostic code formats these public types.

**Reproduction:** Call set_text("DUMMY", false, 0) and composition_updated("TEMP") on a new TextEditModel, then format with Debug. Both markers appeared in the probe. The event payload likewise owns the proposed string.

**Fix:** Implement redacted Debug for both types, retaining only metadata such as selection bounds and cancellation. Assert that neither sentinel appears in ordinary or pretty Debug output.

### WR-03: NumberBox accepts expressions containing overflow

**File:** `crates/uno-element/src/text_editing/number_box_parser.rs:186-216`, `crates/uno-element/src/text_editing/number_box.rs:523-543`

**Issue:** WARNING. Only the final stack result must be finite. An overflowing intermediate can disappear before validation and replace a previously valid value.

**Reproduction:** Enable AcceptsExpression with Value 4. Validate `1 / (10 ^ 400)`. The parser probe returned Ok(0.0), while standalone `10 ^ 400` returned Err(NonFinite). The control stores the former as Valid. `crates/uno-element/tests/text_input.rs:2854-2886` covers direct rejection and division by zero.

**Fix:** Propagate NonFinite immediately for each parsed operand and operation. Preserve Unparseable for syntax errors. Add the nested expression and an overflowing denominator literal under both validation modes and assert Value stays 4.

### WR-04: Outside presses leave non-sticky CommandBar overflow open

**File:** `crates/uno-element/src/commands/app_bar.rs:9-11,616-648`, `crates/uno-element/src/commands/command_bar.rs:1222-1245,1253-1258`, `crates/uno-theme-fluent/corpus/Resources/PriorityDefault/CommandBar_themeresources.xaml:926`

**Issue:** WARNING. The inline overlay omission is documented in `tracking/deviations/08-13-command-bar.md:7`. The template Popup does not enable light dismiss. WinUI at 14364e6c, `src/dxaml/xcp/dxaml/lib/AppBar_Partial.cpp:1653-1691,1885-1892`, intercepts the press, calls TryDismissInlineAppBar and handles it. This finding is specific to an outside press. Other focus transfers require separate judgment.

**Reproduction:** Put a hit-testable sibling Button above the bar from `crates/uno-element/tests/commands.rs:574-594`. Open More, focus a secondary command and tap the sibling via `crates/uno-element/tests/commands.rs:86-102`. The sibling received one Click and pointer focus, the command lost keyboard focus and both IsOpen flags stayed true. Escape already has coverage at `crates/uno-element/tests/commands.rs:599-614`.

**Fix:** Route outside presses through in-window light dismiss for non-sticky bars, consume the press and synchronize bar and popup closure. Test that the first tap dismisses without click-through, sticky bars remain open and internal focus moves still work.

### WR-05: TextBlock selection ignores the high-contrast palette

**File:** `crates/uno-element/src/text_editing/text_selection.rs:66-68,206-229,655-669`, `crates/uno-element/src/text_block.rs:956-968`, `crates/uno-text/src/unicode_text.rs:525-543,687-692`

**Issue:** WARNING. Already tracked in `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md:177-178`. Highlighted glyphs take a literal white foreground over the system text color. The fallback background and gripper brushes are fixed as well. This concerns TextBlock color resolution, separate from caret and pointer behavior.

**Reproduction:** Install high contrast with white Highlight and black HighlightText, set SelectionHighlightColor to the white highlight brush and select text on a focused selectable TextBlock. The paint path resolves white glyphs on white by inspection. `crates/uno-element/tests/theme_flip.rs:1370` checks ordinary foreground and `crates/uno-element/tests/text_input.rs:3445` exercises grippers. I did not measure these pixels.

**Fix:** Resolve the high-contrast selection pair through `crates/uno-styling/src/framework_theming.rs:291-295,327-328` and refresh gripper brushes on palette changes. Test a live switch between contrasting palettes with an active selection.

## Prohibition audit

Each first-column reference gives the plan number and the statement line in its `08-NN-PLAN.md` frontmatter. Paths are repository-relative at the reviewed revision.

| Plan and line | Prohibition | Disposition | Implementation and evidence |
| --- | --- | --- | --- |
| 08-01:102 | ABI IDs | Supported | Compared all keys with 7b38e51b. All 1,052 types and 5,120 members retained their IDs. New IDs start at 1,053 and 5,121, with no reuse. `api/model/ids.lock:3,1128` |
| 08-01:105 | MenuBar, Pivot, RichTextBlock | Supported | D-11 dispositions at `tracking/deviations/08-01-tracker-out-of-plan.md:6` and `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json:72,136`, `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json:76-80`. No control implementation found. |
| 08-01:108 | New crates | Supported | Lock diff from 7b38e51b adds local packages at `Cargo.lock:181,2332` and workspace edges. No new external source or package. |
| 08-02:82 | Click, command and peer borrows | Supported | Function table and parameter retrieved before execution, click dispatched separately. `crates/uno-element/src/button.rs:332-349,420-425,757-762`, `crates/uno-element/src/buttons/button_automation_peer.rs:67-74`, `crates/uno-element/tests/buttons.rs:448-456,495` |
| 08-02:85 | Peer retention | Supported | Registry weakly keys controls, peer stores a downgrade and upgrades per call. `crates/uno-element/src/automation/framework_element_automation_peer.rs:179,293-302`, `crates/uno-element/src/automation/automation_peer.rs:70,498`, `crates/uno-element/tests/buttons.rs:316-323` |
| 08-03:61 | Range layout | Conflict | CR-01, CR-02 and WR-01. Ordinary invalid input is rejected at `crates/uno-element/src/scrolling/range_base.rs:213-220` and `crates/uno-element/tests/range.rs:363-364,598`. ProgressRing deliberately stores NaN at `crates/uno-element/tests/range.rs:451-454` but its sizing reads width at `crates/uno-element/src/range/progress_ring.rs:194-200`. No ring layout violation established. |
| 08-03:64 | ValueChanged and peer borrows | Supported | Class-data access returns before event dispatch. `crates/uno-element/src/scrolling/range_base.rs:172-177,305-330,409-412`, `crates/uno-element/src/automation/automation_event_sink.rs:109-149`, `crates/uno-element/tests/range.rs:302-311,920-939`. CR-01 concerns a live flag. |
| 08-04:61 | Text positions | Supported | UTF-16 model and surrogate-aware selection, including emoji copy. `crates/uno-element/src/text_editing/mod.rs:80-92,247-266`, `crates/uno-element/tests/text_input.rs:1621,1664` |
| 08-04:64 | User text, clipboard and offsets | Supported | Negative arguments return InvalidArgument. Saturating selection, bounded splice and failed clipboard reads at `crates/uno-element/src/text_editing/mod.rs:269-283,368-397,534-536`, `crates/uno-element/tests/text_input.rs:1637-1659`. No exhaustive fuzzing. |
| 08-04:67 | Text diagnostics | Conflict | WR-02. Derived formatting includes text at `crates/uno-element/src/text_editing/mod.rs:72-78` and `crates/uno-element/src/text_editing/text_box.rs:168-171`. |
| 08-05:52 | Password handling | Supported | Masked peer and no copy or cut in tested paths. `crates/uno-element/src/text_editing/password_box_automation_peer.rs:113-119`, `crates/uno-element/tests/text_input.rs:2240,2297,2359,2488`, `apps/catalog/pages/TextInput.xaml:14`. No log or persistence sink found. |
| 08-05:55 | Typed NumberBox rejection | Conflict | WR-03. Final-only finite check at `crates/uno-element/src/text_editing/number_box_parser.rs:211-216` misses nested overflow. `crates/uno-element/tests/text_input.rs:2782,2854` |
| 08-06:54 | RichTextBlock exclusion | Supported | Inline traversal remains on TextBlock at `crates/uno-element/src/text_editing/parsed_text.rs:42-67`. `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json:76-80` explicitly defers the rich-text cases. |
| 08-06:57 | Selection offset units | Supported | Runs counted via encode_utf16, endpoints floored on u16 slices. `crates/uno-element/src/text_editing/parsed_text.rs:48-52`, `crates/uno-element/src/text_editing/text_selection.rs:113-119,145-157`, `crates/uno-element/tests/text_input.rs:3732-3743` |
| 08-07:73 | Virtualized containers | Supported | Virtual hosts skip eager sync. Windowed generation uses pins and recycling. `crates/uno-element/src/items_control.rs:478-486,510-512`, `crates/uno-element/src/virtualization/modern_collection_base_panel.rs:513-547`, `crates/uno-element/src/virtualization/modern_collection_base_panel_iicg2.rs:68-103`, `crates/uno-element/tests/items_wrap_grid.rs:260`, `crates/uno-element/tests/selectors.rs:758,782,822` |
| 08-07:76 | Selection, clicks and preparation | Supported | Queued requests, event calls outside state access and preparation after lookup. `crates/uno-element/src/selectors/selector.rs:585-593,755-768,856-884`, `crates/uno-element/src/virtualization/modern_collection_base_panel_iicg2.rs:137-161`, `crates/uno-element/tests/selectors.rs:654,703,854` |
| 08-08:54 | Reorder, phased events and selection | Supported | Source operations use owned indices. Pending queue taken before callbacks. `crates/uno-element/src/virtualization/modern_collection_base_panel_interaction.rs:245-280`, `crates/uno-element/src/virtualization/modern_collection_base_panel_container_content_changing.rs:151,259-283`, `crates/uno-element/tests/selectors.rs:1657,1804`. Pointer drag transport is v2. |
| 08-08:57 | Repeater separation | Supported | ListViewBase calls the panel preparation hook. No repeater reference in virtualization modules. `crates/uno-element/src/selectors/list_view_base.rs:152-159`, `crates/uno-element/src/virtualization/modern_collection_base_panel.rs:364,513-547`, `crates/uno-element/tests/selectors.rs:809-813` |
| 08-09:51 | ComboBox window | Supported | Template popup opens on the existing root. `crates/uno-element/src/dropdowns/combo_box.rs:728-731`, `crates/uno-element/src/popup.rs:507-529`, `crates/uno-element/tests/dropdowns.rs:341,911` |
| 08-09:54 | Dropdown callbacks | Supported | Open and close events dispatched after data access. Item click writes the open property separately. `crates/uno-element/src/dropdowns/combo_box.rs:530,774,862,881-884,934-936`, `crates/uno-element/tests/dropdowns.rs:341,362` |
| 08-10:44 | Suggestion window | Supported | SuggestionsPopup part uses the same root dispatch. `crates/uno-element/src/dropdowns/auto_suggest_box.rs:320,681-707`, `crates/uno-element/src/popup.rs:529`, `crates/uno-element/tests/dropdowns.rs:1427,1519` |
| 08-10:47 | Suggestion callbacks | Supported | Owned payloads leave the registry before TextChanged, SuggestionChosen and QuerySubmitted. `crates/uno-element/src/dropdowns/auto_suggest_box.rs:186-203,533,794-837`, `crates/uno-element/tests/dropdowns.rs:1427,1825` |
| 08-11:70 | Menu callbacks | Supported | Click and command run separately from presenter lookup. Submenu opens after sibling handling. `crates/uno-element/src/menu_flyout_item.rs:587-616`, `crates/uno-element/src/menu_flyout_sub_item.rs:256-299`, `crates/uno-element/tests/flyouts.rs:261,422` |
| 08-11:73 | Presenter replacement | Supported | Single real presenter factory and nested presenters. `crates/uno-element/src/menu_flyout.rs:147-167`, `crates/uno-element/src/menu_flyout_sub_item.rs:197-206`, `crates/uno-element/tests/flyouts.rs:229` |
| 08-12:47 | Dialog host | Supported | Smoke layer and dialog are root popups. `crates/uno-element/src/dialogs/content_dialog.rs:1099,1155,1238-1242`, `crates/uno-element/tests/flyouts.rs:1097` |
| 08-12:50 | Dialog callbacks | Supported | Continuation taken before invocation, closing and button events outside registry borrows. `crates/uno-element/src/dialogs/content_dialog.rs:241-245,1414,1529,1645`, `crates/uno-element/tests/flyouts.rs:1201,1217,1285,1402` |
| 08-13:56 | Command and overflow borrows | Supported | AppBarButton delegates after closing logic. Overflow payload built after comparison returns. `crates/uno-element/src/commands/app_bar_button.rs:199-204`, `crates/uno-element/src/commands/command_bar.rs:1171-1187`, `crates/uno-element/tests/commands.rs:574,680` |
| 08-13:59 | Outside focus loss | Conflict | WR-04. Outside pointer activation left overflow open at `crates/uno-element/src/commands/command_bar.rs:1222-1245`. Scope note at `tracking/deviations/08-13-command-bar.md:7`. |
| 08-14:56 | Pane, InfoBar and Expander borrows | Supported | Direct raises outside state closures. Expander exposes Expanding and Collapsed. `crates/uno-element/src/layout_controls/split_view.rs:666,701`, `crates/uno-element/src/layout_controls/info_bar.rs:402-418`, `crates/uno-element/src/layout_controls/expander.rs:256-270`, `crates/uno-element/tests/layout_controls.rs:628,854,1231` |
| 08-14:59 | SplitView window | Supported | Template overlay visual state and pane focus stay in the same root. `crates/uno-element/src/layout_controls/split_view.rs:714-726,808-825`, `crates/uno-element/tests/layout_controls.rs:446,580` |
| 08-15:55 | Navigation events | Supported | Pending flag updated separately from invocation. Owned selection and back event arguments. `crates/uno-element/src/navigation/navigation_view.rs:2414-2426,2462-2501`, `crates/uno-element/tests/navigation_view.rs:549,562,593` |
| 08-15:58 | Frame ownership | Supported | NavigationView raises intent. The shell navigates its Frame and loads the page. `crates/uno-element/src/navigation/navigation_view.rs:2478-2501`, `apps/catalog/src/shell.rs:94-120`, `apps/catalog/tests/catalog_focus.rs:132` |
| 08-16:45 | Top navigation callbacks | Supported | Flyout and items copied out before rebuilding. Click maps back to normal invocation. `crates/uno-element/src/navigation/navigation_view.rs:774-789,961-1005,2414-2454`, `crates/uno-element/tests/navigation_view.rs:1208` |
| 08-16:48 | Menu reuse | Supported | MenuFlyout and MenuFlyoutItem are constructed directly. `crates/uno-element/src/navigation/navigation_view.rs:782-789,970-981`, `crates/uno-element/tests/navigation_view.rs:1165,1208` |
| 08-17:52 | Tear-out window | Supported | Typed requests and drops only. `crates/uno-element/src/tabs/tab_view.rs:1328-1404`, `crates/uno-element/tests/tab_view.rs:844` |
| 08-17:55 | Tab callbacks | Supported | Direct raises with owned arguments. Handler removes a tab during dispatch. `crates/uno-element/src/tabs/tab_view.rs:1103-1122,1224-1280`, `crates/uno-element/tests/tab_view.rs:67,473,515,724` |
| 08-18:60 | High-contrast colors | Conflict | WR-05. Fixed selection and handle colors at `crates/uno-element/src/text_editing/text_selection.rs:66-68,660-669`. The separate caret work remains with G12. |
| 08-18:63 | Host settings boundary | Supported | Win32 reads OS settings and delegates installation. Core consults the provider. `crates/uno-host-win32/src/host.rs:639-642,743,805-834`, `crates/uno-host-headless/src/headless_host.rs:273-274`, `crates/uno-styling/src/framework_theming.rs:123,291-295`, `crates/uno-element/tests/theme_flip.rs:1370` |
| 08-18:66 | UIA bridge exclusion | Supported | Peer sink only. No Win32 UIA implementation found. `crates/uno-element/src/automation/automation_event_sink.rs:94-109`, `tracking/deviations/08-21-a11y-scope.md:41-42` |
| 08-19:70 | Page construction | Supported | Package loader uses XAML. Rust populates grouped data and style references on existing elements. `apps/catalog/src/pages.rs:78-109,122-141`, `apps/catalog/tests/catalog_pages.rs:289-348` |
| 08-19:73 | Page wiring and overrides | Supported | Shell wires Settings as specifically required by `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-19-PLAN.md:148`. No page code-behind or state override found. `apps/catalog/src/shell.rs:114-122`, `apps/catalog/src/settings.rs:93-105,139-146`, `apps/catalog/tests/catalog_pages.rs:167` |
| 08-19:76 | Catalog dependencies | Supported | Workspace crates and existing serde_json test dependency only. `apps/catalog/Cargo.toml:10-37`, `Cargo.lock:181-203,1696` |
| 08-20:46 | Transient golden states | Supported | Mouse movement, tap and host activation drive the control tree. `apps/catalog/tests/goldens_catalog.rs:148-163,191-194,278` |
| 08-20:49 | Diff tolerance | Supported | No net policy change from 7b38e51b. `image-diff-policy.toml:5-6,22-23` retains 4 and 0.0001. `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-VERIFICATION.md:125-127` records separate baseline decisions. No new approval inferred. |
| 08-20:52 | Golden password data | Supported | Fixed dummy in `apps/catalog/pages/TextInput.xaml:14`. `apps/catalog/tests/goldens_catalog.rs:503-504,561,593-605` checks sidecars and markup. No independent recapture. |
| 08-21:73 | Tracker closure | Supported | Zero matches for `awaiting:phase8` or `awaiting:08-NN` in 252 tracker files. `tools/xtask/src/port_status.rs:7-8,278-283` defines the token format. `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-VERIFICATION.md:131-137` distinguishes remaining dispositions from closed tokens. |
| 08-21:76 | Accessibility input | Supported | Keyboard events enter via host.input. Focus and control changes are observed. `apps/catalog/tests/catalog_a11y.rs:68-81,155-174,229-272`, `apps/catalog/tests/catalog_focus.rs:67-79,132` |

## Verification performed

Two locked Cargo test invocations compiled and ran 17 suites against a private Windows target with the supplied Skia DLL and profile settings. **689 passed, 0 failed, 0 ignored.**

- 641 passed across `uno-element` suites `buttons`, `commands`, `dropdowns`, `flyouts`, `items_wrap_grid`, `layout_controls`, `navigation_view`, `range`, `selectors`, `tab_view`, `text_input`, `theme_flip` and `uno-theme-fluent` suite `range_fluent`.
- 48 passed across `uno-element` suite `scroll_primitives` and catalog suites `catalog_a11y`, `catalog_focus` and `catalog_pages`.
- Separate disposable Rust probes reproduced CR-01, the bounded CR-02 example, WR-01 on ProgressBar, WR-02 on TextEditModel, WR-03 in the parser and WR-04 in a headless input fixture. WR-05 is a static trace. No permanent regression tests were added.
- I did not rerun the whole workspace, image comparisons, native desktop interaction, WebAssembly or OS accessibility checks. The supplied parent gate is separate evidence. Existing tests passing does not resolve the counterexamples.

---

_Reviewed: 2026-12-21T01:14:47Z_
_Reviewer: gsd-code-reviewer_
_Depth: standard_

# Phase 25: Phone Width and Long Lists - Research

**Researched:** 2027-01-01, code at `724fb8ce` (phases 13 and 14 are in it), WinUI at `14364e6c`, Uno at `2644c82a6f`
**Domain:** NavigationView in narrow panes, ComboBox with a virtualizing panel, name scopes, layout state, effective viewport, list item looks, a
time check for catalog pages
**Confidence:** HIGH for what is still true and for the causes (each was traced in the source and measured with a headless probe). MEDIUM for the
shape of the fixes. No test of the repository, no golden run and no CI job was run for this research.

<user_constraints>
## User Constraints (from ROADMAP.md; there is no 25-CONTEXT.md)

### Locked Decisions

#### From the roadmap (phase 25)
- **Goal:** "Every catalog page is usable at 360 px width, and long lists and pages open fast."
- **Criterion 1:** "At 360, 390 and 412 px every catalog page shows its whole title and a menu button that nothing covers."
- **Criterion 2:** "The narrow pane shows nested items, a click on the expand arrow does not choose the item, and visual states inside an inline
  UserControl are seen."
- **Criterion 3:** "A ComboBox with a long list makes only the items it shows, and a zoomed page makes the right items. The items of ListView and
  GridView show that the pointer is over them or pressed (found in phase 13)."
- **Criterion 4:** "CI measures the time to open each catalog page and fails when it is above the number of the owner."
- **Criterion 5:** "A person goes through all catalog pages in a narrow window."
- **Owner decides:** "after the first measurement, how long a catalog page may take to open"

#### Conditions for every phase (ROADMAP.md:21-29) and standing decisions
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture says so
  before the work starts and stops for the owner.
- **D-91:** No new crate. A plan that needs one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is written
  down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.
- The owner is away until about 2027-01-22. New reference pictures, a higher size budget and packages outside the set wait
  (`.planning/OWNER-RETURN.md`). The total size (`max_bytes`) is never raised.

### the agent's Discretion
- How the work is cut into plans, the inner shape of the code, and the recommended answers in `## Open Choices`.

### Deferred Ideas (OUT OF SCOPE)
- Nothing is named as deferred. Out of scope by this research: the turning expand arrow (needs the AnimatedIcon drawing source), drag and reorder states
  of list items (TREE-10), the blurred look of the open pane (REND-04).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (REQUIREMENTS.md) | Research support |
|----|-------------------------------|------------------|
| CTRL-06 | Every catalog page is usable at 360 px width: whole titles, a menu button that nothing covers, and nested items in the narrow pane. (CO-27, CO-35, CO-57, CO-101, CO-106) | Sections 1 to 6 and 9; plans 25-04, 25-05, 25-06, 25-08, 25-09, 25-10 |
| CTRL-07 | Long lists stay fast: a ComboBox makes only the items it shows, a zoomed page makes the right items, and the time to open each catalog page is measured in CI against a number the owner has set. (CO-76, CO-119, CO-169) | Sections 7, 8, 10, 11 and 12; plans 25-01, 25-02, 25-03, 25-04, 25-07, 25-10, 25-11 |
</phase_requirements>

## How to read the labels

- **Verified in source**, also written `[VERIFIED: path:lines]`: the file was opened for this research. Line numbers are of the revisions above.
- **Measured**: a throw-away probe program rendered or counted it, in a release build with the XAML loader, on Windows. Every *time* was taken while 7
  to 10 compiler processes of other work ran on the same PC, so read times as sizes, not as exact values. Counts and pictures do not depend on load.
- **Experiment**: the repository was copied to a scratch folder, one change was made there, and the probe ran again. It proves a cause. It does not
  prove that the change is the right design.
- **Assumed**, also `[ASSUMED]`: a conclusion, a design, or something only a run can settle. See the Assumptions Log.
- Short names: *NV* = `crates/uno-element/src/navigation/navigation_view.rs`, *NVI* = `navigation_view_item.rs`, *NVIP* =
  `navigation_view_item_presenter.rs` in the same folder. `winui@` and `uno@` are files of the two upstream repositories. WinUI paths:
  NavigationView in `src/controls/dev/NavigationView/`, `uielement.cpp`, `framework.cpp` and `ListViewBaseItemChrome.cpp` in
  `src/dxaml/xcp/core/core/elements/`, `*_Partial.cpp` in `src/dxaml/xcp/dxaml/lib/`.

## Summary

The phase has nine points: eight carry-over items and the looks of list items. Eight are still true. CO-119 (zoom) is largely done by plan 13-06. CO-76 and
CO-101 are much larger than their text, and the search found two faults that no list names.

1. **One small function makes pages and long lists slow (new).** Every question to the name registry first walks *all* name tables and *all* template
   parts of the thread (`name_scope_root.rs:67-72`). The cost of a page grows with the square of its templated controls. With that walk made rare
   (experiment), the 11 catalog pages open in a half to a fifth of the time, a ComboBox with 200 items opens in 0.14 s instead of 5.0 s, and the
   curve is a straight line. This is the cheapest and largest gain of the phase and comes first.
2. **On a phone the first opening of the menu shows one item (new).** In the minimal pane (360 and 390 px) `NavigationView` shows only its first menu
   item when it is opened for the first time. The second opening is right. The catalog escapes only because its page causes one more layout.
3. **CO-76** says 0.2 s for 1000 items. Measured: 0.9 s for 100 items, 5.0 s for 200; 1000 did not finish within minutes. Two causes: point 1, and a panel that
   makes all items. A virtualizing panel makes 26 items. It is not enough to change the panel: selection, focus, End and Home need scrolling to an
   item that does not exist yet.
4. **Criterion 1 is already met by the catalog.** At 360, 390 and 412 px each title is whole and nothing covers the menu button. What fails are fixed
   widths in seven pages; what is cut off there cannot be reached at all, because a page scrolls only up and down.
5. **No item needs a new or changed reference picture.** Only four things wait for the owner: the number for the time, the walk through the pages, and, if wanted,
   phone-width pictures and a picture of a list item under the pointer.

**Primary recommendation:** fix the name registry first (25-01), then measure for the owner's number; run the NavigationView plans one after the other
because they share files; give ComboBox the `VirtualizingStackPanel` that exists instead of writing a `CarouselPanel`; make the pages narrow with `MaxWidth`
columns and `AdaptiveTrigger`, so that nothing moves at 1024 px.

## Architectural Responsibility Map

| Capability | Primary tier | Secondary tier | Rationale |
|------------|--------------|----------------|-----------|
| Name tables, template parts | Object model (`uno-props/src/namescope`) | loader and XAML compiler, which say who owns a scope | One registry for all front ends |
| Layout state on entering the tree | Core (`live_tree.rs`) | none | All controls pass here; CommandBar and flyouts carry their own cure today |
| Effective viewport | Layout (`layout_manager.rs`, `ui_element.rs`) | repeater and list panels as listeners | The panels must not know why a viewport moved |
| Nested items, chevron, toggle size | Control (`navigation/*`) | Fluent template (has all parts) | Same split as WinUI |
| ComboBox list | Control (`dropdowns/combo_box.rs`) | panel (`virtualization/*`) | The control says which item, the panel makes and scrolls it |
| Look of list items | Presenter (`list_view_item_presenter.rs`) | item (`selector_item.rs`) picks the state | As `ListViewBaseItemChrome` |
| Phone width of pages | Sample app (`apps/catalog/pages/*.xaml`) | none | No control is at fault |
| Time to open a page | Tooling (catalog example, CI) | a budget file with the owner's number | Clocks are forbidden in core crates (`core_purity.rs`) |

## Project Constraints (from CLAUDE.md)

- Rust for everything; one upstream file to one Rust file; upstream tests ported with the code; nothing stubbed with `todo!()`.
- WinUI's C++ is the source of truth, Uno's C# the guide. Skia Desktop first, then WebAssembly.
- No new dependency without asking; no push or PR without asking; Conventional Commits; "done" means it builds and the relevant tests pass.
- Binary size is a design input: no start-up registration per type, thin generics, function pointers, optional parts behind features.
- Every `unsafe` stays in the crates that already have it. This phase needs none.
- Work goes through a GSD plan; one executor per plan, in its own worktree. The `plan-gate` tool wants a plan id in the pull request.

## 1. The name registry: the cause of slow pages and lists (new)

**Ours** `[VERIFIED: crates/uno-props/src/namescope/name_scope_root.rs:67-72]`:

```rust
fn prune_dead(&mut self) {
    self.tables.retain(|_, entry| entry.owner.upgrade().is_some());
    self.template_members.retain(|_, (member, parent)| {
        member.upgrade().is_some() && parent.upgrade().is_some()
    });
}
```

`ensure_table`, `has_name_scope`, `unregister_name`, `get_named_object`, `name_of`, `template_scope_elements`, `remove_name_scope`,
`set_templated_parent`, `templated_parent` and `scope_count` all call it first (:79-193). `template_members` has one entry for each part of each
template on the thread, and each new part calls `set_templated_parent`. So n controls cost n². `find_name` (`namescope/mod.rs:147-180`) calls it once
for each ancestor.

**WinUI** removes a table when its owner dies or drops its template: `depends.cpp:79`, `Control.cpp:71` and `:272`, `ContentPresenter.cpp:22`,
`Popup.cpp:2939` call `RemoveNameScope` (verified in source). It has no sweep.

**Measured, first frame of n controls in a StackPanel, in ms:**

| Controls | 50 | 100 | 200 | 400 | Experiment: 50 | 100 | 200 | 400 |
|----------|----|-----|-----|-----|----|-----|-----|-----|
| Button | 26 | 59 | 198 | 933 | 16 | 29 | 57 | 120 |
| ListBox items | 75 | 182 | 710 | 11,671 | 37 | 58 | 112 | 229 |
| ListView items | 37 | 70 | 158 | 1,445 | 35 | 58 | 118 | 214 |
| Border and TextBlock, no template | 5 | 6 | 12 | 16 | 8 | 6 | 13 | 27 |

In the experiment the sweep runs only when the registry has twice as many entries as were alive after the last sweep, plus 64. The effect on catalog pages
is in section 11, on ComboBox in section 7.

**Fix (assumed):** keep the sweep but make it rare, in this one file. Rules it must keep:
- Lookups by owner or element stay right with a dead entry in the map: a box is freed only when no weak reference is left
  `[VERIFIED: crates/uno-base/src/refcount.rs:315-324, 358-365]`, so a new object cannot get the address of a dead one while its entry is there.
  One test keeps it so: make, register, drop, make again, ask.
- `name_of` walks all tables, so it must skip tables whose owner is dead. Today the sweep does that. Only two automation peers call it.
- `scope_count` must still sweep: `owner_tables_pruned_when_owners_die` (`crates/uno-element/tests/namescope.rs:204-218`) counts exactly, and the restart
  tests of plan 15-11 count what an ended app leaves behind.

**Test that is red first:** compare n = 100 with n = 400 in one process; the time may grow by at most 8 times (today about 16 to 64, after the fix about 4).
A ratio does not depend on how fast the machine is. The clock is allowed there: `core-purity` scans only `crates/*/src`
`[VERIFIED: tools/xtask/src/core_purity.rs:1-60]`.

**Goldens:** none. **Without the owner:** yes.

## 2. CO-35: names inside an inline UserControl

**Still true.** Measured: in a UserControl written inside a page, `go_to_state` gives `true` but the setter does nothing, and `find_name` from inside
finds nothing. A UserControl that is the root of its file works.

**Cause:** `create_user_control` makes an empty name table for *every* UserControl `[VERIFIED: crates/uno-element/src/user_control.rs:45-49]`:
"`ensure_name_scope(&object);`". The loader registers names with the root of the document (`object_writer.rs:510-526`). A lookup from inside stops at the
empty table of the inline UserControl (`namescope/mod.rs:147-180`).

**WinUI:** only the root of a parse owns a scope. `CParser::CreateNamescope` calls `EnsureNameScope(pFrameworkRoot, nullptr)` (`parser.cpp:303-325`,
verified in source). An inline UserControl has none.

**Who makes scopes in our code without that line (verified in source):**
- the loader, for each parse root, also one without named children: `object_writer.rs:466-472`, "`namescope::ensure_name_scope(&object);`";
- a DataTemplate root that has names: `framework_template.rs:334-340`;
- `Page`: `page.rs:129`. Leave it. A Page is a parse root in practice.
- **The generated code does not.** It makes the table with the first `register_name`. A generated UserControl without any named child would lose its
  border. The compiler must call `ensure_name_scope` on the root it builds.

**Fix (assumed):** drop the line in `user_control.rs`; add the call for the component root in the XAML compiler; remove `inline_scope` there
(`crates/uno-xamlc/src/emit/object.rs:167-169, 377-383, 498-504`), which today registers the same name twice to work around this. The generated files that change
with it are checked by `cargo xtask xaml-check`.

**Experiment:** with only the line removed, the inline case works (`go_to_state=true text="on" find_name=true`), and the root case stays right.

**Tests that say the opposite today:** `owner_tables_pruned_when_owners_die` ("UserControl owns a standard scope"), and in
`crates/uno-xamlc/tests/events.rs` `a_name_that_a_handler_takes_in_an_inline_control_is_reported` ("An inline UserControl has a scope of its own").
Both change with the code, with a note. `user_control_scope_is_a_namescope_boundary` stays: it registers its names itself.

**Goldens:** none. **Without the owner:** yes.

## 3. CO-57: SizeChanged after coming back into the tree

**Still true.** Measured: one `SizeChanged` after the first layout, still one after leaving and coming back.

**WinUI** clears the stored layout when an element *enters* the tree: `uielement.cpp:1494` "`ResetLayoutInformation();`" in `EnterImpl`. It clears
previous available size, desired size, final rect, offset, unclipped desired size, size and layout clip (`LayoutStorage.cpp:11-22`, verified in source). The
next arrange then sees old size 0 and queues the event (`framework.cpp:1867-1878`). The older note "at leave" is wrong.

**Ours:** `live_tree::enter` marks measure and arrange dirty (`live_tree.rs:216-222`) but keeps the old sizes, and `ui_element.rs:572, 607` compares them.

**Fix (assumed):** reset the same fields in `enter()`, at the place of the two invalidate calls. Then look at the two cures it replaces:
`command_bar.rs:1304-1306` and `on_popup_opened` in `flyout_base.rs:1232-1239`; both comments name this gap.

**Experiment:** with the reset, the count is 2. All 48 shell pictures (11 pages at 360, 390, 412 and 1024 px, and the open menu) stayed the same, byte for byte.

**What still pictures cannot show; the plan must test it:** popups and flyouts that open again (placing could run twice), recycled containers of
ListView and ItemsRepeater (they enter again and again, and each now raises `SizeChanged`), layout transitions that read the old rect
(`layout_transition.rs:568`), and a control moved from one parent to another. Users of the event: `toggle_switch.rs:299`, `app_bar.rs:196, 361`,
`command_bar.rs:712`, `content_dialog.rs:775`, `auto_suggest_box.rs:158`, `flyout_base.rs:474`, `expander.rs:220`, `navigation_view.rs:597`.

**Goldens:** none expected; the golden run decides. **Without the owner:** yes, unless a picture moves.

## 4. CO-27: a click on the expand arrow chooses the item

**Still true.** Measured: one click on the arrow opens the item and also selects it.

**Ours:** NVIP finds the part `"ExpandCollapseChevron"` `[VERIFIED: navigation_view_item_presenter.rs:135]` but sets no pointer handler. The release goes
to the presenter handler (`navigation_view_item.rs:536-557`) and on to `on_item_clicked` (NV:3549) and `on_item_invoked` (NV:3570).

**WinUI** `NavigationViewItemPresenter.cpp:79-175` (verified in source): `LoadChevron` hooks `PointerPressed` and `PointerReleased` on the chevron, and
`PointerCanceled`, `PointerExited` and `PointerCaptureLost` on the presenter with `handledEventsToo`. Pressed: takes only the tracked pointer and the left button, sets
`m_isChevronPressed`, marks the event handled. Released: if pressed before, calls `OnExpandCollapseChevronPointerReleased`, which is
"`IsExpanded(!IsExpanded());`" (`NavigationViewItem.cpp:921-924`), and marks it handled.

**Care:** our press handling must see that the event is handled, otherwise the item stays in the look "pressed". The record to change is the first entry of
`tracking/deviations/261228-g48-chevron-and-string-forms.md`.

**Goldens:** none. **Without the owner:** yes.

## 5. CO-101: nested items

**Still true, and wider than its text.** Verified in source and measured:

| What | Ours | WinUI |
|------|------|-------|
| Depth of a child | `configure_container` (NV:3213) writes depth 0 for all; `on_repeater_element_prepared` (NV:3236) is hooked only to the four root lists (NV:917-933) | each item hooks its own repeater: `NavigationViewItem.cpp:147-174`; `NavigationView.cpp:1189-1266` |
| Look, 800 px open pane | children stand at x = 16, the same as their parent | indented by depth |
| Closed narrow pane (48 px) | children are put into the pane itself (NVI:380-391, `update_children_visibility`) | a flyout beside the item |
| Top pane | the child is drawn in the place of its parent, which disappears | a flyout under the item |
| `IsChildSelected` | never set to true, only cleared (NVI:401-407) | `UpdateSelectionModelSelection` `NavigationView.cpp:2477-2525` |
| Indicator when the parent is closed | not moved to the parent (NV:1678, 1736) | `:5455-5486`, `GetContainerForIndexPath(lastVisible)` `:5321-5383` |
| `MenuItemContainerStyle` and selector for children | not read | `ApplyCustomMenuItemContainerStyling` `:1268-1287` |

**The flyout in WinUI** (verified in source, `NavigationViewItem.cpp:796-929`): `ShouldRepeaterShowInFlyout` is
"`return (m_isClosedCompact && IsTopLevelItem()) || IsOnTopPrimary();`". `ShowHideChildren` moves the repeater into the flyout (`ReparentRepeater`) and
calls `ShowAttachedFlyout` in the next frame; `PropagateDepthToChildren` gives 0 in the flyout and 1 in the pane; `OnFlyoutClosing` sets `IsExpanded(false)`.
In `NavigationView.cpp`: `CloseFlyoutIfRequired` `:357-387`, `OnFlyoutClosing` `:901-924`, `ShowHideChildrenItemsRepeater` `:5488-5513`.

**What we have already:** the template has all parts `[VERIFIED: corpus NavigationView.xaml:437, 470, 494]`: "`NVIRootGrid`", "`ChildrenFlyout`",
"`FlyoutContentGrid`". NVI finds `FlyoutContentGrid` (:264) and does not use it. `FlyoutBase::show_attached_flyout` exists (`flyout_base.rs:1838`).

**Two looks that stay:** the arrow does not turn (recorded; needs the AnimatedIcon source), and the first item of the catalog, which has no icon, stands 32 px
further right than the others (found in phase 11, still there).

**Goldens:** the page NavigationView has no nested item, so none. **Without the owner:** yes.

## 6. CO-106: a long PaneTitle, and the menu that opens with one item (new)

**CO-106 is still true.** There is no `UpdatePaneToggleSize`. Measured with a long title: open pane of 320 px, toggle button 348 px wide, the text runs over the
edge; at 360 px with the pane *closed* the toggle button is 313 px wide, so it covers the whole top row.

**WinUI** `NavigationView.cpp:4498-4538` (verified in source), called at `:1749`, `:1790`, `:2578`, `:4058`: the width starts as `PaneToggleButtonWidth`. Only with a
title and not in the closed compact pane it becomes the length of the open pane; in an open overlay pane minus the back or close button; in a closed
overlay pane it stays small. Ours would call it from `update_is_closed_compact` (NV:2351), `set_display_mode` (NV:2415), and where title, buttons or pane
length change. The catalog sets no `PaneTitle`, so no page shows this fault.

**The first opening (new, measured).** At 360×640, 390×844 and 360×1500 a `NavigationView` with 3 or 10 items shows *one* item after the first
opening, all after the second. With or without a selected item.

**Cause, traced:**
1. In the frame of the opening, layout computes the viewport of the menu list while the storyboard holds the pane at x = -320. The result is an empty
   viewport: `(inf,inf -infx-inf)`. The list makes its first item only.
2. The animation moves the pane to 0. That changes a transform, not the layout, so `layout_pass` returns early (`layout_manager.rs:411-430`) and nobody
   computes the viewport again.

**WinUI** also computes the viewport only after an arrange or a scroll (`uielement.cpp:4405`, `UIElementLayout.cpp:351-362`). Neither its SplitView and
NavigationView nor Uno's have an explicit cure that I could find. How they avoid it is **not known**.

**Experiment:** a changed render transform marks the viewport as old, and the next frame computes it once more without a layout. Result: all items from
the second frame on, in every case. Cost to weigh: the experiment uses one flag for the whole thread, so *any* moving transform causes the walk, and
the list got one event in each frame of the opening. See Open Choice 3.

**Goldens:** none. **Without the owner:** yes.

## 7. CO-76: ComboBox with a long list

**What upstream uses.** The Fluent style asks for a `CarouselPanel` `[VERIFIED: corpus ComboBox_themeresources.xaml:384-390]`.
- WinUI: `CarouselPanel_Partial.cpp`, 2,452 lines, a virtualizing panel close to `VirtualizingStackPanel`. It goes round at the end only when the list was
  opened by touch and the box is not editable: "`m_bShouldCarousel = m_inputDeviceTypeUsedToOpen == DirectUI::InputDeviceType::Touch && !IsEditable();`"
  (`ComboBox_Partial.cpp:1675`).
- Uno: `CarouselPanel.crossruntime.cs`, a small class over `ItemsStackPanelLayout` with "`_layout.CacheLength = 0.5;`". It never goes round.

**What we use.** The type is in the API model (`TYPE_CAROUSELPANEL = 362`) but has no class. `ItemsPanelTemplate::load_content` refuses what the template
gives (`items_panel_template.rs:94-96`), and `items_control.rs:649-658` takes a `StackPanel`. The generated theme holds a `Border` in that place
(`compiled/pdefault_combobox_themeresources.rs:2693-2695`, `activate(TypeIndex(2))`), because the compiler replaces types without a class
(`emit/resources.rs:293-304, 355-366`). Both builds therefore end at the same `StackPanel`. A new class `CarouselPanel` would change the generated theme file.

**Measured, time to open (set `IsDropDownOpen` + first frame), ms:**

| Items | Today | Experiment of section 1, StackPanel | Experiment + `VirtualizingStackPanel` as `ItemsPanel` |
|-------|-------|------|------|
| 100 | 880 + 102 | 81 + 21 | |
| 200 | 4,989 + 236 | 140 + 34 | |
| 1000 | not finished in minutes | 843 + 147 | 23 + 23, 26 items made |
| 2000 | | 2,002 + 348 | 14 + 12, 26 items made |

Without the experiment, 1000 items with `VirtualizingStackPanel` already open in 52 + 27 ms. So the panel alone cures ComboBox; section 1 cures the rest.

**What breaks with a virtualizing panel today (measured):**

| Case | Result | Needed |
|------|--------|--------|
| Opening with item 500 or 999 selected | that item is not made, nothing has the focus, the list stands at the start | scroll to the item, make it, then focus |
| Down, PageDown | work | |
| End, type to search | the item does not exist, the focus does not move | as above |
| Home after PageDown | fails with `VirtualizingStackPanel`, works with `ItemsStackPanel` | as above |

**Ours:** `focus_item` only focuses a container that exists `[VERIFIED: combo_box.rs:1212-1216]`. It is called from `on_open` (:1041), and the keys go through
`popup_key_down` (:1843), `move_search_result` (:1945) and `focused_item_index` (:1976). **WinUI** calls
`SetFocusedItem(index, shouldScrollIntoView, forceFocus, state)` and `ScrollIntoView(..., ensureContainerRealized, ...)` (`:1720`, `:1741`, `:2953-2970`, `:3707`,
`:3986`).

**Selection** itself does not need a container and stays right. **Opening position:** the list stays where it is today (recorded in
`14-08-combo-box-open.md`); inside the list the selected item must be seen. With today's StackPanel item 19 of 20 already lies below the 504 px list, so this
is an old fault too.

**A class `CarouselPanel` is not cheap.** The API model gives it the base `VirtualizingPanel` and its own properties (ids from 1748), while our shared panel code
works on `OrientedVirtualizingPanel`: it uses the property ids of that class, and `scroll_content_presenter.rs:214, 224, 239`, `selector.rs:1313` ask for that
type (verified in source). Each of these places would need a second case. WinUI can do without because its panel is a copy of 2,452 lines.

**Recommended:** in `items_control.rs:649-658`, where the template gives no usable panel, a ComboBox gets a `VirtualizingStackPanel`. This is what the table above
measured. An app that sets its own `ItemsPanel` keeps it. `selector.rs:1161` already knows the type. Then one function in ComboBox, "scroll to, make, focus", over
the existing `virtualizing_stack_panel::scroll_into_view` (:772). Test also a ComboBox with groups: the probe did not cover it.

**Goldens:** no reference shows an open list. Tests to watch: `lists_fluent.rs:1891 page_keys_in_an_open_combo_box` (60 items; it asks for the exact
targets of End and Home), `dropdowns.rs`, `combo_box_editable.rs`, `popup_theme_pages.rs`, `theme_animations_fluent.rs`, `compiled_popups.rs`.
**Without the owner:** yes.

## 8. CO-119: a zoomed page makes the right items

**Largely done by 13-06.** The walk (`ui_element.rs:2020-2158`) follows `EffectiveViewportWalkCore` and multiplies all matrices up to the window, which now
hold the zoom, render transforms and every scroll area above.

**Measured:** an `ItemsRepeater` with 1000 items, first in the page or below 600 px, zoom 0.5, 1, 2 and 4, offsets 0, 400 and 3000. In all 24 cases
the made items cover all that is visible. Example: zoom 4, offset 3000: made 22 to 57, visible 37 to 42.

**What is left:**
- **Clip of a scroll area.** WinUI cuts the viewport of a scroller with the scroller's *own* `Clip` (`uielement.cpp:4545-4566`, verified in source). Ours does
  not (`crates/uno-element/src/scroll_content_presenter.rs:149-173`, `ui_element.rs:2048-2051`). Small; do it in `scroller_viewport`.
- **Ten waiting upstream tests** (section 13). The tracker says two of them need a viewport that knows `Clip`. That reason is wrong: Uno's tests assert
  that a `Clip` on an *element* changes nothing (`vp.Effective == WindowBounds`). They probably pass as they are `[ASSUMED]`.
- **A ListView inside a zoomed outer page.** `modern_collection_base_panel_window_management.rs:15` still says "Zoom is 1 (the managed ScrollViewer does not
  zoom)". The probe did not cover it. Write the test first; change the file only if it is red.

**Goldens:** none. **Without the owner:** yes.

## 9. The catalog at 360, 390 and 412 px

All 11 pages were rendered in the shell at the three widths and at 1024 px, and the pictures at 360 px were looked at.

**Criterion 1 is met today.** Back button at [4,6 40×36], menu button at [40,4 52×40], title from x = 56, the longest ("CommandsLayout") 238 px. Their boxes
overlap by 4 px, their signs do not. Nothing covers the menu button. A test must keep it so.

| Page | What is cut or out of reach | At | Whose fault |
|------|------------------------------|----|-------------|
| Buttons | `LongTextButton`, x 281 to 778, in a row | 360, 390, 412 | page: row without wrap |
| Toggles | `CheckIndeterminate` to 402, `CheckDisabled` to 530, `RadioDisabled` to 400, `SwitchDisabled` to 502 | 360, 390 (at 412 only `CheckDisabled` and `SwitchDisabled`) | page: rows |
| RangeProgress | content 24 to 424 | 360, 390, 412 | page: `Width="400"` (:5) |
| TextInput | content 24 to 424, also the spin buttons of NumberBox | 360, 390, 412 | page: `Width="400"` (:5) |
| Lists | second column 408 to 828 not reachable; first column cut at 360 | all | page: two columns, `Width="360"` (:16) and `Width="420"` (:40) |
| CommandsLayout | the "more" button of the CommandBar and the close buttons of the InfoBars | all | page: `Width="560"` (:5) |
| FlyoutsDialogs | right edge of the button "Show dialog" beside the title, up to 17 px | 360 | page: its header row (`DialogHeader`, :6-9) |
| Dropdowns, NavigationView, TabView, Settings | fit | | |

On TabView the text of a tab is cut inside the tab at 360 and 390, because tabs have a smallest width. That is the control's own rule, not a fault; the
owner sees it on the walk.

**No fault of a control was found here.** The faults of controls on a phone are those of sections 4 to 6. The page scroller moves only up and down, so
cut content cannot be reached at all.

**How to fix it without moving a pixel at 1024 px (assumed, to prove with the golden run):**
- Pages with one column: put the StackPanel into a Grid with one column `MaxWidth="448"` (400 + 2 × 24) and take `Width` and `HorizontalAlignment` away.
  At 1024 px it is 400 wide as before, at 360 px it is 312.
- Rows and the two columns of Lists: write the narrow form as the base, and switch to the row in a visual state with an `AdaptiveTrigger`. The type is ported
  (`crates/uno-element/src/adaptive_trigger.rs`) and the XAML compiler knows it. The references render the page alone at 1024×720, so the wide state is active there.
- After each change: `cargo xtask xaml-gen`. The generated files and the browser build use the same XAML.

**Goldens:** the 65 catalog references, the compiled ones and those of the browser show these pages at 1024 px. They must stay equal; if one moves, the page
change is wrong, not the reference. Nothing in a reference names the page source: the keys of all 325 side files were listed, and their only hashes are of fonts and of
the Uno build. So equal pixels need no new reference. One test reads a page as text: the password in `TextInput.xaml` (`goldens_catalog.rs:488-500`).
**Without the owner:** yes.

## 10. CO-169: the accessibility walks see only the top of a page

**Still true** `[VERIFIED: apps/catalog/tests/catalog_a11y.rs:490-525]`: `visible_text_blocks` keeps only text that is fully inside 1024×720, and
`keyboard_focus_shows_a_visible_focus_visual_on_every_page` presses Tab once. The cure is written in V6 and V7 of phase 8's `08-VALIDATION.md` (:111-112):
scroll each page to its end and check each stop of `tab_cycle`. `scroll_lists_page` (`catalog_pages.rs:378`) is a helper to copy. Only tests change. New
findings are possible: fix small ones, record others in `KnownGap` with an owner, as the file does today. **Goldens:** none.

## 11. Measuring the time to open each catalog page

**First table.** Release, loader build, headless 1024×720, a fresh process for each run, 5 runs, Windows, **under load**. "First frame" is the time from
`navigate` to the first frame, smallest / middle value.

| Page | Today, ms | With section 1, ms | Allocations (min to max of 5 runs) | KB | Elements |
|------|-----------|--------------------|-------------------------------------|----|----------|
| Buttons | 29 / 47 | 16 / 16 | 33,142 to 33,148 | 5,437 | 69 |
| Toggles | 119 / 178 | 37 / 38 | 98,539 to 98,541 | 14,632 | 170 |
| RangeProgress | 94 / 97 | 24 / 24 | 60,513 to 60,518 | 9,513 | 163 |
| TextInput | 158 / 186 | 67 / 71 | 104,555 to 104,559 | 33,167 | 277 |
| Lists | 127 / 131 | 38 / 39 | 75,888 to 75,898 | 10,722 | 225 |
| Dropdowns | 45 / 69 | 22 / 24 | 50,289 to 50,300 | 7,728 | 107 |
| FlyoutsDialogs | 41 / 42 | 15 / 16 | 30,269 to 30,275 | 4,805 | 58 |
| CommandsLayout | 184 / 198 | 38 / 42 | 103,420 to 103,427 | 17,067 | 190 |
| NavigationView | 155 / 219 | 29 / 35 | 88,663 to 88,670 | 16,560 | 301 |
| TabView | 45 / 61 | 16 / 18 | 42,990 to 42,993 | 7,085 | 116 |
| Settings | 44 / 83 | 14 / 14 | 47,476 to 47,481 | 7,260 | 97 |

Start of the app (host, theme, shell): 190 to 370 ms more, once. The compiled build was not measured.

**What is stable:** the number of allocations is the same within 0.02 %. The smallest of several runs is much steadier than the middle one. **But** the count
did not move by even 0.1 % between the two columns, while the time fell to between a half and a fifth. A count of allocations is blind to exactly the fault that made these pages
slow. So it can explain a change, and it cannot be the check.

**Method:**
1. A program `apps/catalog/examples/page_open.rs`. Started without arguments it starts itself once for each page and run, 7 runs, and takes the smallest
   time. One page per process, because caches stay warm in a process. It prints the table above.
2. It reads `page-open-budget.toml` in the root, made like `size-budget.toml`: the history as comments, and one value for all pages.
   `max_ms` is missing until the owner sets it. Without it the program prints "no number set" and ends well; with it, it ends with 1 if a page is above.
3. The ratio test of section 1 runs as an ordinary test on each pull request. It catches growth by the square, needs no number and no quiet machine.
4. The time check runs each night and on demand, like the size budget (owner decision of 2026-12-29), on `windows-latest` and `ubuntu-latest`, as a **new
   job** `page-open`. The names of today's jobs do not change; "`tests (<os>)` is a required-check name for main" `[VERIFIED: ci.yml:32]`. The job `size`
   is no place for it: it does not fetch Skia.

**Cost (assumed):** 11 pages × 7 runs × about 0.7 s is 1 minute, plus a release build of 10 to 20 minutes. Nothing is added to a pull request.

**The number.** Ask for it after 25-01 and after three nightly runs, so that it comes from CI machines and not from this table. Suggest to the owner: three times the
slowest page on the slower of the two machines, rounded up. Shared machines differ by about two times, a real fault is larger.

## 12. Looks of ListView and GridView items

**Still missing.** Measured: the pixels at rest, under the pointer and pressed are equal; only "selected" differs. Two causes:

1. **The presenter paints two cases only** `[VERIFIED: list_view_item_presenter.rs:258-279]`: `SelectedBackground`, or the background of the item. WinUI
   `SetBackplateBackground` (`ListViewBaseItemChrome.cpp:4232-4302`, verified in source), in this order:

   | State | Selected | Not selected |
   |-------|----------|--------------|
   | disabled | `SelectedDisabledBackground` | none |
   | pressed | `SelectedPressedBackground` | `PressedBackground` |
   | pointer over | `SelectedPointerOverBackground` | `PointerOverBackground` |
   | rest | `SelectedBackground` | background of the item |

   All these properties are in our tables (`PROP_LISTVIEWITEMPRESENTER_PRESSEDBACKGROUND` and so on). GridView also has a border under the pointer
   (`PointerOverBorderBrush`, `SelectedPointerOverBorderBrush`, `SelectedPressedBorderBrush`; `:2775`, `:4441-4469`), and the selection mark has its own
   brushes (`SelectionIndicatorPointerOverBrush`, `SelectionIndicatorPressedBrush`, `SelectionIndicatorDisabledBrush`; `:2581`, `:2851-2885`).
2. **The item throws the state away** `[VERIFIED: selector_item.rs:200-224]`: it goes to "Pressed" or "PointerOver", and then, if it is not selected, to
   "Normal" in the same group. WinUI picks *one*: "PressedSelected", "PointerOverSelected", "Selected", "Pressed", "PointerOver" or "Normal"
   (`VisualStatesHelper.cpp:9-130`, verified in source). When disabled, WinUI goes to "Disabled" *and* to "Selected" or "Normal" (:131-143). The rules for what
   counts are in `ListViewBaseItem_Partial.cpp:2395-2480`: a list with `SelectionMode` None and no `IsItemClickEnabled` shows neither.

The pressed item in WinUI also shrinks a little (`:2894-2940`). See Open Choice 10.

**Records to change:** `08-07-list-view-item-presenter-chrome.md`, `08-24-pointer-replay-and-presenter-chrome.md`. **Goldens:** the Lists page has no state picture
(`STATE_SHEETS`, `capture.rs:39-46`, names Buttons, Toggles, RangeProgress, TextInput, Dropdowns, FlyoutsDialogs), so none. A disabled item could look
different; no page shows one. **Without the owner:** yes; a new picture would wait.

## 13. Upstream tests to port

The tracker (`tracking/upstream-tests`) lists only Uno's tests. WinUI's are named in the code and in the records.

| Item | Tests | State today |
|------|-------|-------------|
| CO-76 | `Given_ComboBox.cs`: `Check_Creation_Count_Many_Items` (fewer than 30 of 500), `Check_Dropdown_Measure_Count`, `When_ComboBox_ScrollIntoView_SelectedIndex`, `When_ComboBox_ScrollIntoView_SelectedItem`, `When_ComboPopup_Rearrange_ScrollShouldNotReset` | `n/a`; the reason goes away for all but `Check_Dropdown_Measure_Count`, which needs a class derived from `CarouselPanel`. `When_ComboBox_Opened_With_Selection_ScrollIntoView` is ignored upstream; write our own |
| CO-119 | `Given_FrameworkElement_EffectiveViewport.cs`: `EVP_When_ClippedInSV`, `_Constrained`, `_ConstrainedInNonScrollableSV`, `_ConstrainedInSV`, `_ItemsInSV`, `_NestedSV`, `_Transform`, `_TransformInSV`, `_TransformWithScalingInSV`, `_UnconstrainedClipped` | ten rows `awaiting:v2` |
| List looks | `Given_ListViewBaseItem.cs`: `When_Mouse_Hover_PointerOver`, `When_Touch_Press_Pressed_After_Delay`, `When_Touch_Tap_Holds_Pressed`, `When_Right_Button_Pressed`, `When_GamepadA_Pressed_But_Not_Enter`, `When_ReadOnly_Masks_PointerOver`, `When_Disabled_Clears_Touch_Flags`, `When_Recycled_Clears_Interaction_State`, `When_Container_Prepared_Clears_Interaction_State`, `When_SelectionMode_Changes_Refresh_SelectionIndicator_States`, `When_SelectionMode_And_CheckBox_Change_Refresh_MultiSelect_States`, `When_ChangeVisualState_Emits_WinUI_Sequence` | `n/a`, "needs ... ListViewItemPresenter chrome (not painted)"; that reason goes away. The six drag tests stay `n/a` (TREE-10) |
| CO-101 | WinUI `NavigationView_ApiTests/NavigationViewTests.cs`: `VerifySelectingACollapsedItemShowsSelectionIndicator` (:1372), `VerifyContainerIsNonNullWhenSelectingANewlyAddedItem` (:1461), `VerifySelectingANewItemAfterExpandingShowsSelectionIndicatorInTheCorrectLocation` (:1578), `VerifyHierarchicalNavigationTopModeMenuItemsSourceDoesNotCrash` (:1212), `VerifyExpandCollapseChevronVisibility` (:1090) | not in the tracker; check each against `tests/navigation_view.rs` first |
| CO-101, CO-27, CO-106 | WinUI `NavigationView_InteractionTests`: the tests over "HierarchicalNavigationView Markup Test" in `SelectionTests.cs` (:254, :285, :428, :554), `FocusBehaviorTests.cs` (:295, :628), `PaneBehaviorTests.cs` (:377 `VerifyPaneTitlePresentAndUpdates`, :1239), `CommonTests.cs` (:875, :1557, :1637, :1787, :1837) | they drive a test app; take the expected values, write them against the headless host |
| CO-35, CO-57 | none upstream fits | own tests |

## 14. Existing tests and references, per item

| Item | References or budgets that change | Can it be finished without the owner? |
|------|-----------------------------------|----------------------------------------|
| Name registry, CO-35 | none; CO-35 changes generated fixtures of the XAML compiler | yes |
| CO-57 | none expected; 48 shell pictures equal in the experiment | yes, if the golden run agrees |
| CO-27, CO-101, CO-106 | none; the page has no nested item and no title | yes |
| First menu opening | none | yes |
| CO-76 | none; no reference shows an open list | yes |
| CO-119 | none | yes |
| List looks | none | yes |
| Pages at phone width | must stay equal at 1024 px | yes; **if** one moves, change the page |
| CO-169 | none | yes |
| Time check | new file `page-open-budget.toml` | all but the number |
| Walk, number, new pictures | | **no**: plan 25-11 only |

**What the experiment proves about pictures, and what it does not:** the base and the copy with all four changes (registry, scope, reset, viewport) gave the
same 48 pictures and the same list of positions (963 lines). Those are pages in the shell, at rest, loader build, normal text size. It is not the golden run:
state pictures, text sizes, themes and the compiled build are still to be proven.

**Size.** `max_bytes = 7119974` for Windows `[VERIFIED: size-budget.toml]`. Last measured in 13-10: 6,982,144, so 137,830 bytes are left. Phase 15 and 28
take from the same rest. Plans that add code to the measured app: 25-07 (scrolling; the panel is linked already), 25-09 (flyout and depth), 25-02 (looks). Each of them
runs `cargo xtask size` before and after and writes the difference down. Plans of phase 13 took 0 to 16 KB each, so about 40 KB here `[ASSUMED]`. For Linux the
last value in the file is 7,258,688 of 7,621,622. A second gate, `cargo xtask size-report --check`, compares only the *names* of the theme parts in use with
`baseline/theme-size-09.json` `[VERIFIED: tools/xtask/src/size_report.rs:334-356]`. It moves only if a page uses a control type it did not use before, so the page
changes must add none (Grid and visual states have no theme part).

## 15. Files that phases 13, 15 and 28 also change

There is no crate `uno-shell` on `phase-15/planning`: a search of the whole branch finds the name nowhere. Phase 15 is called "One host driver" and its new file is
`crates/uno-element/src/host_driver.rs`.

| Our plan | Shared file | Other plan | What to do |
|----------|-------------|------------|------------|
| 25-05 | `live_tree.rs` | 15-04, 15-10 (done on their branch: `clear_waiting`, `leave_silently`) | start after phase 15 is merged |
| 25-05 | `command_bar.rs`, `flyout_base.rs` | 28-03 | start after phase 28 is merged, or leave the old cures in place and remove them last |
| 25-04 | `layout_manager.rs`, `ui_element.rs` | 15-05, 28-01, 28-03, 28-05 | start after both; 28-05 changes the same loop |
| 25-04 | `modern_collection_base_panel_window_management.rs` | 28-03 | only if the test is red |
| 25-06, 25-09 | `navigation_view.rs` | 28-04 | start after 28 |
| 25-07 | `combo_box.rs` | 15-11 (done on their branch) | start after phase 15 |
| 25-10 | none (`shell.rs` is changed by 15-06 and stays as it is here) | | |
| 25-03 | `ci.yml` | none found | |
| 25-07 | `items_control.rs` | none found | |
| 25-08 | generated fixtures of `uno-xamlc/tests` (`xbind/helpers.rs` and others), `uno-xamlc/src` | phase 15 (done on their branch), 28-07 (`bind/*`) | start after both, then write them again with `xaml-gen` |
| 25-01, 25-02 | `name_scope_root.rs`, `selector_item.rs`, `list_view_item_presenter.rs` | none | can start at once |

The open gap of phase 13 (`13-VERIFICATION.md`) is in `scroll_viewer_scroll_chaining.rs` and `scroll_content_presenter_managed.rs`. This phase touches neither.

## 16. Security and stability

- A list with very many items can stop the app today (T-08-12 in `08-SECURITY.md:81, 171`, "medium"). Sections 1 and 7 close it.
- The pass for an old viewport (section 6) must not loop: a handler that moves a transform again marks the viewport again. At most once per frame, and the limit
  `MAX_LAYOUT_ITERATIONS` stays in force.
- An item that closes its own flyout from a handler, or a menu list that changes while the flyout is open: our code must not hold a borrow while
  handlers run (ADR 0003).

## Standard Stack

### Core

| Part | Version | Purpose | Why |
|------|---------|---------|-----|
| Rust | 1.100.1 (pinned) | everything | `rust-toolchain.toml` |
| `uno-props`, `uno-element`, `uno-xamlc`, `uno-theme-fluent` | workspace | the fixes | the code is there |
| `uno-host-headless` | workspace | tests and measuring | own clock, mouse, finger, pictures |
| `cargo xtask` | workspace | `xaml-gen`, `xaml-check`, `size`, `image-diff`, `port-status` | the gates of CI |

**Installation:** nothing to install.

### Alternatives Considered

| Instead of | Could use | Why not |
|------------|-----------|---------|
| own measuring program | `criterion` or another benchmark crate | a new crate (D-91); a fresh process per page is the point here |
| counting CPU instructions | `valgrind`, `perf` | not on Windows; a new tool in CI |

## Package Legitimacy Audit

No package is added. **Packages removed due to [SLOP] verdict:** none. **Packages flagged as suspicious [SUS]:** none.

## Architecture Patterns

### System Architecture Diagram

```
 open a page / a list / the menu
        |
        v
 loader or generated code --names--> name registry (25-01: no walk per question)
        |                                 ^
        v                                 | find_name, go_to_state (CO-35)
 element enters the tree --(25-05: forget old layout)--> measure / arrange
        |                                                     |
        |                          transform moves (25-04) --->|
        v                                                     v
 control picks item or state                     effective viewport of each listener
   NavigationView: depth, flyout, chevron                     |
   ComboBox: "scroll to, make, focus"                         v
        |                                        panel makes only what is seen
        +--------------------------------------> (ItemsRepeater, list panels)
                                                              |
                                                              v
                                            presenter paints the state (25-02)
                                                              |
                                                              v
                                     page-open example -> table -> owner's number
```

### Files (new ones marked)

| File | Plan |
|------|------|
| `crates/uno-props/src/namescope/name_scope_root.rs` | 25-01 |
| `apps/catalog/examples/page_open.rs` (new), `page-open-budget.toml` (new) | 25-03 |
| `apps/catalog/tests/phone_width.rs` (new) | 25-10 |

### Pattern 1: scroll to, make, then focus
**What:** a control never asks "is there a container?" before it has told the panel to make it. **When:** each place in ComboBox that focuses an item.
**Order in WinUI:** `ScrollIntoView` with `ensureContainerRealized`, then focus (`ComboBox_Partial.cpp:2953-2970`).

### Pattern 2: use the panel that exists
ComboBox takes `VirtualizingStackPanel`. No new type, no generated file, and every key and scroll test of that panel counts for ComboBox too.

### Pattern 3: the narrow form is the base
The page XAML describes the phone; a visual state adds the wide form. Without a window width (a test without a window) the page is still whole.

### Anti-Patterns to Avoid
- **A cure in the control that shows the fault.** `command_bar.rs:1304` and `flyout_base.rs:1237` are two such cures for CO-57.
- **A new `invalidate_arrange` after each animation.** It hides section 6 in one control and costs a layout.
- **A time limit inside an ordinary test.** Test machines are loaded; use the ratio there and the time only in its own job.
- **Changing a reference because a page moved.** The page is wrong then (D-90).

## Don't Hand-Roll

| Problem | Don't build | Use instead | Why |
|---------|-------------|-------------|-----|
| Panel for ComboBox | a third virtualizing panel | `VirtualizingStackPanel` | recycling, snap points and keys are tested |
| Flyout for nested items | a popup by hand | `FlyoutBase::show_attached_flyout` (`flyout_base.rs:1838`) | closing, focus, placement |
| Pages that change with the width | code in `shell.rs` | `AdaptiveTrigger`, Grid `MaxWidth` | it is what an app would write |
| Budget file | a new format | the shape of `size-budget.toml` | known to the owner |
| Scroll a page in a test | new helper | copy `scroll_lists_page` (`catalog_pages.rs:378`) | |

## Common Pitfalls

### Pitfall 1: The sweep of the registry hides a dead entry
**What goes wrong:** with a rare sweep, a function that walks the whole map (`name_of`, `scope_count`) sees tables of dead owners. **Avoid:** `name_of` skips them,
`scope_count` sweeps. **Sign:** the restart tests of phase 15 or `namescope.rs` fail.

### Pitfall 2: Generated code without a scope
**What goes wrong:** the loader passes, the compiled build finds a name of the outer page from inside a UserControl. **Avoid:** the compiler calls
`ensure_name_scope` for its root; test both builds. **Sign:** only `--features compiled` is red.

### Pitfall 3: The panel is changed, the keys are forgotten
**What goes wrong:** the list opens fast and stands at the top without focus; Enter does nothing. **Avoid:** the four cases of section 7 are tests before
the panel changes. **Sign:** `page_keys_in_an_open_combo_box` fails at End.

### Pitfall 4: Only one of the two builds gets the panel
**What goes wrong:** the loader and the generated theme reach the panel by different ways (an error in one, a `Border` in the other). **Avoid:** change the one place where
both end, `items_control.rs`, and run the ComboBox tests with and without `--features compiled`.

### Pitfall 5: SizeChanged at each recycling
**What goes wrong:** after CO-57 a list that reuses containers raises the event again and again, and a handler that changes the layout makes a cycle.
**Avoid:** a scroll test that counts events and layouts before and after. **Sign:** `LayoutError::Cycle`, slower scrolling.

### Pitfall 6: The chevron release reaches the item
**What goes wrong:** the press is handled at the chevron, the item never sees it, but the release does, or the item stays "pressed". **Avoid:** test press
on the arrow and release on the text, and the other way round. Nothing may be chosen in the first case.

### Pitfall 7: The flyout is measured before its list is inside
**What goes wrong:** the flyout opens empty or at the wrong place. WinUI waits one frame ("There seems to be a race condition"). **Avoid:** do the same.
Section 6 also bites here: the flyout has an opening animation.

### Pitfall 8: A page change that moves by half a pixel
**What goes wrong:** the page looks the same, the image comparison does not. **Avoid:** run the golden tests of the loader build and the compiled build, all
themes and text sizes, before the commit.

### Pitfall 9: The owner's number is taken from a loaded PC
**Avoid:** take it from three nightly runs after 25-01, and write machine and date beside it.

## Code Examples

### The size of the toggle button
```cpp
// winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:4518-4530
if (!m_isClosedCompact && PaneTitle().size() > 0)
{
    if (splitView.DisplayMode() == winrt::SplitViewDisplayMode::Overlay && IsPaneOpen())
    {
        width = m_OpenPaneLength;
        togglePaneButtonWidth = m_OpenPaneLength - ((ShouldShowBackButton() || ShouldShowCloseButton()) ? c_backButtonWidth : 0);
    }
    else if (!(splitView.DisplayMode() == winrt::SplitViewDisplayMode::Overlay && !IsPaneOpen()))
    {
        width = m_OpenPaneLength;
        togglePaneButtonWidth = m_OpenPaneLength;
    }
}
```

### A column that is 400 wide on a desktop and narrow on a phone
```xml
<!-- Assumed; was Width="400" HorizontalAlignment="Left" on the StackPanel -->
<Grid>
    <Grid.ColumnDefinitions>
        <ColumnDefinition MaxWidth="448" />
    </Grid.ColumnDefinitions>
    <StackPanel Margin="24" Spacing="12">
```

### The budget file before the owner has decided
```toml
# Time to open a catalog page (CTRL-07). `cargo run --release -p catalog --example page_open -- --check` fails when the
# smallest of 7 runs of a page is above max_ms. Only the owner sets or raises max_ms.
# measured <date>, <CI run>: slowest page <name>, <n> ms on windows-latest, <n> ms on ubuntu-latest
# max_ms = (waits for the owner)
```

## State of the Art

| Old view | Now | Changed by | Effect |
|----------|-----|------------|--------|
| The viewport does not know zoom (CO-119) | It does | 13-06 | only tests and the clip of a scroller are left |
| 1000 ComboBox items take 0.2 s (CO-76) | minutes | T-08-12 measured something else, or the code grew since; not followed up | the item is urgent, not cosmetic |
| `CarouselPanel` waits for a later version, so ComboBox makes all items | the type can wait, the speed cannot | criterion 3 | four of five tracker rows are open again |
| WinUI clears layout when an element leaves | when it enters | read in `uielement.cpp:1494` | one place to fix |

## Suggested plans

| Plan | Wave | Content | Files (code) | Requirement | Waits for the owner |
|------|------|---------|--------------|-------------|---------------------|
| 25-01 | 1 | Name registry without the walk, ratio test | `uno-props/src/namescope/name_scope_root.rs`, new test file `uno-element/tests/namescope_cost.rs` | CTRL-07 | no |
| 25-02 | 1 | Looks of ListView and GridView items, 12 upstream tests | `selectors/selector_item.rs`, `selectors/list_view_item_presenter.rs`, new test file `tests/list_view_item_states.rs`, two records | CTRL-07 | no |
| 25-03 | 1 | Measuring program, budget file without a number, CI job `page-open` | `apps/catalog/examples/page_open.rs`, `page-open-budget.toml`, `ci.yml` | CTRL-07 | no |
| 25-04 | 2 | Viewport after a moving transform (first menu opening), clip of a scroller, ten upstream tests, ListView in a zoomed page (CO-119) | `layout_manager.rs`, `ui_element.rs`, `tests/effective_viewport.rs`, `uno-theme-fluent/tests/navigation_phone.rs`, perhaps `modern_collection_base_panel_window_management.rs` | CTRL-06, 07 | no |
| 25-05 | 2 | Forget the old layout on entering (CO-57), remove two cures | `live_tree.rs`, `commands/command_bar.rs`, `flyout_base.rs`, `tests/commands.rs`, `tests/size_changed_on_enter.rs` | CTRL-06 | no |
| 25-06 | 2 | Chevron (CO-27) and toggle size (CO-106) | `navigation/navigation_view_item_presenter.rs`, `navigation_view_item.rs`, `navigation_view.rs`, `tests/navigation_view.rs` | CTRL-06 | no |
| 25-07 | 2 | ComboBox with a virtualizing panel; scroll to, make, focus (CO-76) | `items_control.rs`, `dropdowns/combo_box.rs`, perhaps `virtualizing_stack_panel.rs`, `tests/dropdowns.rs`, `uno-theme-fluent/tests/lists_fluent.rs` | CTRL-07 | no |
| 25-08 | 2 | Scopes as in WinUI, loader and compiler (CO-35) | `user_control.rs`, `uno-xamlc/src/emit/*.rs`, `uno-xamlc/tests/*` with generated files, `tests/namescope.rs` | CTRL-06 | no |
| 25-09 | 3 | Nested items: depth, flyout, `IsChildSelected`, indicator (CO-101) | the three `navigation/*` files again, `tests/navigation_view.rs` | CTRL-06 | no |
| 25-10 | 3 | Pages at phone width, `phone_width.rs`, walks to the end of each page (CO-169) | `apps/catalog/pages/*.xaml`, `apps/catalog/src/generated/*`, `tests/phone_width.rs`, `tests/catalog_a11y.rs` | CTRL-06, 07 | no |
| 25-11 | 4 | Table from CI, list for the owner, carry-over file; then the number, the walk, optional pictures | `page-open-budget.toml`, `25-OWNER-CHECKS.md`, `OWNER-RETURN.md`, `v1.0-CARRYOVER.md` | all | **yes, only its last step** |

**Dependencies:** wave 1 can start now. Wave 2 starts when phases 15 and 28 are in `main` (section 15). 25-09 needs 25-06 (same files), 25-05 (the repeater moves between
two parents) and 25-04 (the flyout is animated). 25-10 needs 25-08 (generated files, setters in a page). 25-11 needs all. Plans of one wave share no code file.

**Shared book-keeping:** several plans change `tracking/upstream-tests/**` (a different file each) and the port status. Nobody but 25-11 edits `v1.0-CARRYOVER.md`.

## Assumptions Log

| # | Claim | Section | Risk if wrong |
|---|-------|---------|---------------|
| A1 | The rare sweep is enough, without removal at death | 1, choice 2 | Dead entries use memory until the next sweep, at most as many as live ones plus 64 |
| A2 | `MaxWidth` columns and `AdaptiveTrigger` keep every pixel at 1024 px | 9 | Choose another page form; references stay |
| A3 | Uno's two clip tests pass as they are | 8 | Small work on the walk |
| A4 | The reset on entering moves no reference in states, themes and the compiled build | 3 | The plan stops for the owner (D-90) |
| A5 | The CI job costs 11 to 21 minutes, and CI machines differ by about two times | 11 | Fewer runs, or a higher number |
| A6 | The phase needs about 40 KB of the 137,830 bytes left | 14 | Each plan measures; stop above the total |
| A7 | In a page `AdaptiveTrigger` setters find their targets in both builds | 9 | 25-10 depends on 25-08 for this reason |
| A8 | A ComboBox with groups works with `VirtualizingStackPanel` | 7 | Keep `StackPanel` for a grouped source and record it |
| A9 | The ratio limit of 8 is safe on CI machines | 1 | Take the smallest of three runs, or a larger n |

## Open Choices

Nobody can answer now. The recommended answer is used unless the owner says otherwise.

1. **Which panel does ComboBox get?**
   Options: (a) the `VirtualizingStackPanel` that exists, where the template's `CarouselPanel` cannot be made; (b) an own class `CarouselPanel` over the shared panel code;
   (c) a full port of WinUI's 2,452 lines, with going round on touch.
   **Recommended: (a).** It is the case that was measured (26 items made), changes one place for both builds, and meets criterion 3. (b) has another base type in the API
   model, so the shared code needs a second case in several places, and a user sees no difference. (c) adds only the going round. The missing type and the missing
   going round stay in the record `08-09-combo-box-deviations.md`, and an app that writes `<CarouselPanel/>` in an own ComboBox template gets the fallback, as today.
2. **How does the name registry get fast?**
   Options: (a) sweep rarely, in one file; (b) as WinUI, remove the entry when the object dies.
   **Recommended: (a).** It is measured, touches one file, and behaves the same from outside. (b) needs a call in the release of every object
   (`dependency_object.rs`, which phase 28 changes) and can run while the registry is borrowed.
3. **How is the first opening of the menu cured?**
   Options: (a) a moved transform above a listener makes the next frame compute the viewport again; (b) SplitView asks for an arrange when its pane has opened;
   (c) NavigationView makes all items.
   **Recommended: (a),** because every animated popup and pane with a long list has the same fault (D-94). Conditions: only when a listener is below the moved
   element, at most once per frame, and a test that a moving transform elsewhere causes no walk. If the cost is seen in the page times, fall back to (b). Record it
   as a deviation: WinUI has no such step that I could find.
4. **Does an inline UserControl keep a scope of its own?**
   Options: (a) no, as in WinUI; (b) yes, and lookups go on outwards.
   **Recommended: (a),** with `ensure_name_scope` at the component root in the compiler. (b) keeps a difference and finds names that WinUI does not find.
5. **How do the pages get narrow?**
   Options: (a) `MaxWidth` columns and `AdaptiveTrigger`; (b) let the page scroll sideways; (c) change the pages for all widths.
   **Recommended: (a).** It changes no picture at 1024 px and shows how an app does it. (b) is poor on a phone and turns off wrapping. (c) needs new references.
6. **What happens to the two columns of Lists?**
   Options: (a) one below the other under 900 px; (b) hide the second.
   **Recommended: (a).** The columns need 828 px and the margin; nothing may be missing on a phone.
7. **New reference pictures at phone width?**
   Options: (a) tests on positions now, pictures later if the owner wants them; (b) pictures now.
   **Recommended: (a).** Positions say exactly what criterion 1 asks (title whole, button free, nothing past the edge). 25-11 offers 390 px pictures as an extra.
8. **What does CI compare?**
   Options: (a) the smallest time of 7 fresh starts against the owner's number each night, and the ratio test on each pull request; (b) allocations; (c) time on
   each pull request.
   **Recommended: (a).** Allocations did not see the fault that made the pages slow. Time on each pull request needs a release build there and would fail by chance.
   Allocations are printed in the table.
9. **What happens while there is no number?**
   Options: (a) print the table, say "no number set", end well; (b) set a temporary number.
   **Recommended: (a).** The number is the owner's. The plan is complete when a test with a small made-up number shows that the check fails.
10. **Does a pressed list item shrink as in WinUI?**
    Options: (a) no, record it; (b) yes.
    **Recommended: (a).** The criterion asks that the item shows it is pressed; the brush does that. The movement needs its own timing and pictures.
11. **How much of CO-101 is done?**
    Options: (a) pane, closed narrow pane and top pane; (b) only what the phone shows.
    **Recommended: (a).** The top pane and the closed narrow pane use the same flyout code; leaving one out saves little.
12. **When may the plans start that share files with phases 15 and 28?**
    Options: (a) after both are merged; (b) at once, and merge later.
    **Recommended: (a).** 25-01, 25-02 and 25-03 give enough to begin with, and 25-01 brings most of the speed.

**Left open, no choice needed:** how WinUI avoids the fault of section 6; why CO-76 once measured 0.2 s; why the first menu item without an icon stands 32 px to the
right (look at it in 25-09, record it if it is not small).

## Environment Availability

| Dependency | Required by | Available | Version | Fallback |
|------------|-------------|-----------|---------|----------|
| Rust | all | yes | 1.100.1 | none |
| libSkiaSharp | tests, measuring | yes | 4.159.0, through `tools/fetch-skia.ps1` or `UNO_SKIA_LIB` | none |
| git LFS files | goldens | yes, after `git lfs pull` | | none |
| WinUI and Uno sources | porting | yes, local, read only | `14364e6c`, `2644c82a6f` | none |
| CI machines | time table | yes | `windows-latest`, `ubuntu-latest` | none |
| Uno oracle build | only if a reference has to be made | not checked | | not needed in this phase |

**Missing dependencies with no fallback:** none.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test`, Rust 1.100.1 |
| Config file | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| Quick run command | `cargo test -p uno-element --test <file> <name>` |
| Full suite command | `cargo test --workspace --no-fail-fast` |

### How to test without a phone

1. **Headless host:** `HeadlessHost::new(360.0, 640.0, 1.0)` with `shell::startup()` and `shell::navigate(name)`, as `show_at` in `catalog_pages.rs:33-39`.
   Its own clock makes animations exact. Mouse and finger are there.
2. **Without a theme, in `uno-element`:** `tests/support/mod.rs`, for names, `SizeChanged`, viewports and states.
3. **With the Fluent style:** `uno-theme-fluent/tests/lists_fluent.rs`, loaded and with `--features compiled`.
4. **Pixels of a state:** read the pixels of one item at rest, under the pointer and pressed, and compare them with the brush of the style. No reference needed.

### Phase Requirements to Test Map

| Requirement | Behaviour | Type | Command | Exists? |
|-------------|-----------|------|---------|---------|
| CTRL-07 | 400 templated controls take at most 8 times as long as 100 | element | `cargo test -p uno-element --test namescope_cost` | new |
| CTRL-06 | State and name inside an inline UserControl; a root UserControl without names keeps its border; loaded and compiled | loader, compiler | `cargo test -p uno-xaml`; `cargo test -p uno-xamlc` | files yes, cases new |
| CTRL-06 | `SizeChanged` again after coming back; a flyout opens twice at the right place; a scrolling list makes no layout cycle | element | `cargo test -p uno-element --test size_changed_on_enter --test commands` | first file new |
| CTRL-06 | First opening of the menu at 360, 390 px shows all items | theme | `cargo test -p uno-theme-fluent --test navigation_phone` | new |
| CTRL-06 | Click on the arrow opens and does not choose; press on the arrow and release on the text chooses nothing | element | `cargo test -p uno-element --test navigation_view chevron` | file yes, cases new |
| CTRL-06 | Toggle button widths with a long title, pane open and closed, with and without back button | element | `cargo test -p uno-element --test navigation_view pane_toggle` | new cases |
| CTRL-06 | Children: depth, flyout in the closed narrow and in the top pane, `IsChildSelected`, indicator on the closed parent, parent removed | element, theme | `cargo test -p uno-element --test navigation_view nested` | new cases |
| CTRL-06 | At 360, 390, 412 px: title whole, menu button hit by a click in its middle, no named element past the right edge, all pages | catalog | `cargo test -p catalog --test phone_width` | new |
| CTRL-06 | At 1024 px nothing moved | reference | `cargo test -p catalog --test goldens_catalog`, also `--features compiled`, then `cargo xtask image-diff --all` | yes |
| CTRL-07 | 500 items: fewer than 30 made; opening with item 499 chosen shows and focuses it; End, Home, search, PageDown | element, theme | `cargo test -p uno-element --test dropdowns`; `cargo test -p uno-theme-fluent --test lists_fluent combo` | files yes, cases new |
| CTRL-07 | Zoom 0.5, 2, 4: the made items cover what is seen; ListView in a zoomed page; ten ported tests | element | `cargo test -p uno-element --test effective_viewport` | file yes, cases new |
| CTRL-07 | Pointer over, pressed, selected, disabled, read-only list; the right brush | element | `cargo test -p uno-element --test list_view_item_states` | new |
| CTRL-07 | Text and focus down to the end of each page | catalog | `cargo test -p catalog --test catalog_a11y` | file yes, cases change |
| CTRL-07 | The time check fails above the number and passes without one | tool | `cargo run --release -p catalog --example page_open -- --check` | new |
| all | Walk through the pages | person | the owner | 25-11 |

### Sampling Rate

- **Per task commit:** the quick command, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **Per wave merge:** the full suite, `cargo test -p catalog --test goldens_catalog`, `cargo test -p uno-theme-fluent --features compiled`,
  `cargo xtask xaml-check`, `cargo xtask size`
- **Phase gate:** full suite and CI green, three nightly runs of `page-open`, then the owner's steps

### Wave 0 Gaps

- [ ] `uno-element/tests/namescope_cost.rs` (25-01)
- [ ] `uno-element/tests/list_view_item_states.rs`: a list with the brushes set to plain colours, and a reader for one pixel of an item (25-02)
- [ ] `uno-element/tests/size_changed_on_enter.rs` (25-05)
- [ ] `uno-theme-fluent/tests/navigation_phone.rs`: a NavigationView at 360 px with the Fluent style (25-04)
- [ ] `apps/catalog/tests/phone_width.rs`: all pages at three widths, listing each element past the edge (25-10)

No framework has to be installed.

### The owner's list (short)

1. **The number.** Read the table in `page-open-budget.toml` and set `max_ms`. One minute.
2. **The walk.** Start the catalog in a window about 360 px wide (or open it on a phone), go through all 11 pages and write down what is cut or hard to hit:
   open the menu (all entries at the first time), read the title, scroll to the end, open a list, put the pointer over a list item and press it. About
   ten minutes. Known and not part of this phase: the page shows a little through the open menu; the first entry of the menu stands further right; long tab names
   are cut inside the tab.
3. **Nested items.** The normal catalog has none. The check needs a small page behind a feature, as `touch-page` in phase 13, or is left to the tests.
4. **If wanted:** pictures at 390 px, and one of a list item under the pointer.

## Security Domain

### Applicable ASVS Categories (level 1)

| Category | Applies | Control |
|----------|---------|---------|
| V2 Authentication, V3 Session, V4 Access Control | no | none in this phase |
| V5 Input Validation | yes | the budget file: a number that is finite and above 0, otherwise an error; item indexes checked against the count before scrolling |
| V6 Cryptography | no | none |

### Known Threat Patterns

| Pattern | STRIDE | Mitigation | Plan |
|---------|--------|------------|------|
| A list with very many items stops the app (T-08-12) | Denial of service | make only what is seen; no walk over all names | 25-01, 25-07 |
| A handler moves a transform in each viewport event | Denial of service | at most one extra pass in a frame | 25-04 |
| `SizeChanged` on each entry makes a layout cycle | Denial of service | the limit of the layout loop stays; test with recycling | 25-05 |
| A name lookup gives an object of another scope | Tampering | scope at each component root; `name_of` skips dead owners | 25-01, 25-08 |
| A click on the arrow also runs the action of the item | Spoofing | press and release are handled at the arrow | 25-06 |
| The list changes while its flyout is open | Denial of service | no borrow over handlers; test | 25-09 |
| A CI step that gets more rights than it needs | Elevation | the new job takes the workflow's `contents: read` and no secret | 25-03 |

No new unsafe code, no network, no files written outside `target/`.

## Sources

### Primary (HIGH confidence)
- Our code at `724fb8ce`, files and lines as named
- WinUI at `14364e6c`: `NavigationView.cpp`, `NavigationViewItem.cpp`, `NavigationViewItemPresenter.cpp`, `uielement.cpp`, `LayoutStorage.cpp`, `LayoutStorage.h`,
  `UIElementLayout.cpp`, `LayoutManager.cpp`, `framework.cpp`, `parser.cpp`, `depends.cpp`, `xcpcore_namescope.cpp`, `NameScopeRoot.cpp`, `ComboBox_Partial.cpp`,
  `CarouselPanel_Partial.cpp`, `ListViewBaseItemChrome.cpp`, `ListViewBaseItem_Partial.cpp`, `VisualStatesHelper.cpp`, `NavigationViewTests.cs`
- Uno at `2644c82a6f`: `CarouselPanel.crossruntime.cs`, `ComboBox.partial.mux.cs`, `Given_FrameworkElement_EffectiveViewport.cs`, `Given_ComboBox.cs`
- `tracking/upstream-tests`, `tracking/deviations`, `size-budget.toml`, `.github/workflows/ci.yml`
- The probe and the experiments, described where their numbers stand

### Secondary (MEDIUM confidence)
- Plans on `phase-15/planning` and `phase-28/planning`, read for their file lists only

### Tertiary (LOW confidence)
- None. No web search was needed.

## Metadata

**Confidence breakdown:**
- What is still true, and causes: HIGH. Traced in the source and measured; four causes confirmed by an experiment
- Fixes: MEDIUM. The experiments show that the cause goes away, not that nothing else breaks
- Times: LOW as exact values (loaded PC), HIGH as a comparison of the two columns
- Pictures at 1024 px: MEDIUM until the golden run

**Research date:** 2027-01-01
**Valid until:** the merge of phases 15 and 28 for line numbers in shared files; otherwise about 30 days

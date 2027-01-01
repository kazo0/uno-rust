# Phase 19: Screen Reader Core and Windows Bridge - Research

**Researched:** 2027-01-01, code at `18665065` (`main` with phases 13 and 14), Windows host also at `phase-15/planning`, WinUI at `14364e6c`, Uno at
`2644c82a6f`, AccessKit 0.25.2 with `accesskit_windows` 0.35.3 and `accesskit_consumer` 0.39.3
**Domain:** accessibility tree, UI Automation (UIA), AccessKit, text for screen readers
**Confidence:** HIGH for what AccessKit does and for the cost of it (source read, four small probes run); HIGH for what the port has today; MEDIUM for
the design; LOW for what Narrator says, because nobody has listened yet.

<user_constraints>
## User Constraints (from ROADMAP, REQUIREMENTS, OWNER-RETURN and the standing decisions)

There is no `19-CONTEXT.md`. The owner is away until about 2027-01-22.

### Locked Decisions
- **D-01:** AccessKit is the library. No own UIA provider in v2.0. AccessKit "leaves out Scroll, Grid, ItemContainer and Drag; look at it again if
  exact parity is needed." (REQUIREMENTS, out of scope)
- **D-02:** One tree with stable ids from the automation peers, which takes actions back and costs nothing while no reader is on. (A11Y-04)
- **D-03:** With Narrator on Windows a user can read and operate every catalog page. (A11Y-05)
- **D-04:** The plain AccessKit adapters, not `accesskit_winit`; the tree is built again after a frame, only while a reader is on. (research/SUMMARY)
- **D-05:** The same core serves Linux, macOS, browser, Android and iOS later. No trait with one implementation, no code for hosts that do not exist.

### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. Total `max_bytes` stays 7,119,974.
- **D-91:** Crates only from the set in `research/STACK.md`, which the owner approved as one set.
- **D-92:** WinUI's C++ is the reference, Uno's C# the guide. Upstream tests come with the code. Deviations go to `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass. A bug gets a test that is red before the fix.

### the agent's Discretion
- The cut into plans, the shape of the code, and the answers under "Open Choices" until the owner is back.

### Deferred Ideas (OUT OF SCOPE)
- An own UIA provider; the bridges for Linux, macOS, browser, Android and iOS (phases 21, 23, 24, 30, 32).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (REQUIREMENTS.md) | Still open today? | Research support |
|----|-------------------------------|-------------------|------------------|
| A11Y-04 | One accessibility tree with stable ids comes from the automation peers, takes actions back, and costs nothing while no reader is on | Yes. Nothing outside the tests registers an event sink, and no code builds a tree | Sections 1, 3, 4, 6; plans 19-01 to 19-06 |
| A11Y-05 | With Narrator on Windows, a user can read and operate every catalog page | Yes. The window hook has no `WM_GETOBJECT` arm | Sections 2, 5; plans 19-07 to 19-09 |

Carried over: the roadmap names no item. Check 4 of `research/v1.0-CARRYOVER.md:405` belongs to this phase: "Open a Flyout and a MenuFlyout and move
with Tab and the arrow keys. Expected: Narrator says the flyout, the menu and each item."
</phase_requirements>

## How to read the labels

- `[VERIFIED: path:lines]`: the file was opened for this research. *Measured* means a probe ran on this PC; see "Probes".
- `[CITED: url]`: official documentation. `[ASSUMED]`: a conclusion or something only a run can settle; see the Assumptions Log.
- Short names: *core* = `crates/uno-element`. *FE peer* = `src/automation/framework_element_automation_peer.rs` in it. *AK* = AccessKit; `ak-win` =
  `accesskit_windows-0.35.3/src`, `ak-con` = `accesskit_consumer-0.39.3/src`. `winui@` and `uno@` name files of the two upstream repositories.

## Summary

The peers are good and complete: about 45 peer files with WinUI's control types and pattern tables. What is missing is everything between them and the
system: a tree, ids, actions, announcements with text, text places for TextBox, and the Windows glue. AccessKit fits this well. A probe with a winit
window, a hook of our kind and the plain `Adapter` worked at the first run, also for a window that is never shown, and a UIA client could read, press,
set text, move by word and get events.

Four findings shape the plan:

1. **AccessKit is too big for the size budget of `hello`: +165,376 bytes** (measured). About 53,000 are free after phases 15, 25 and 28. So the bridge
   sits behind a Cargo feature that `hello` does not turn on, and the tree builder lives in an own small crate that `hello` does not link. Only the
   repairs in the core count, at most 22,000 bytes together.
2. **Nothing needs its own diff.** AccessKit compares each node itself and raises events only for what changed. Giving it a full tree with 1,000 items,
   including the making of the nodes, took 0.9 to 1.9 ms (measured). The slow part is on our side: the peer cache is searched from start to end for
   each element. 3,000 peers cost 65 ms for one lookup each (measured). That must be a map first.
3. **AccessKit stops the program when the tree is wrong** (a child twice, a focus that is not in the tree, a node nobody owns). Our release profile
   aborts on a panic. So the builder must make a wrong tree impossible, and a headless test feeds every catalog page through AccessKit's own checker.
4. **The source of `accesskit_windows` has no call that raises Notification or StructureChanged.** Announcements go out as a "live region": a node whose text Narrator reads.

**Primary recommendation:** a new crate `crates/uno-accessibility` with one struct (`AccessTree`: `update` gives a `TreeUpdate`, `perform` takes an
`ActionRequest`), no trait; the plain `accesskit_windows::Adapter` driven from our own window hook, in a thread-local of its own outside `CORE`; the
feature `accessibility` in `uno-host-win32`, on for the catalog and off for `hello`.

## Architectural Responsibility Map

| Capability | Primary tier | Secondary | Rationale |
|------------|-------------|-----------|-----------|
| Names, control types, patterns, set position | Core: peers in `uno-element` | none | WinUI's model lives there; each host needs the same |
| Node ids, role table, text runs, one update | `uno-accessibility` | none | Same for all systems; AccessKit types are the neutral format |
| Turning an action into a peer call | `uno-accessibility` | Core: pattern providers | One place decides between press, toggle and select |
| Is a reader on | Bridge in the host | none | Each system tells it in its own way |
| `WM_GETOBJECT`, window focus, raising events | `uno-host-win32` | AccessKit | Window procedure and threads are the host's |
| Comparing trees, UIA objects, events | `accesskit_windows` | none | Do not write it again |
| When to build | Host, after a frame or a sink event | `uno-accessibility` says if something is waiting | The host owns the loop |

## Project Constraints (from CLAUDE.md)

- WinUI's behaviour is the measure. One upstream file to one Rust file, tests ported with the code, nothing stubbed with `todo!()`.
- No new dependency without asking; the approved set is in STACK.md. No push and no PR without asking (given on 2027-01-01, see OWNER-RETURN).
- Size rules: no registration per type at start, thin generics, function pointers instead of stored closures, optional parts behind Cargo features.
- The core has one thread and a dispatcher that the host drives; no `tokio`, no clock in core crates (`cargo xtask core-purity` refuses
  `"Instant::now"` and threads in every crate except `"uno-host-headless", "uno-host-win32", "uno-skia-sys"`
  [VERIFIED: tools/xtask/src/core_purity.rs:14-23]). So the new crate takes the time as a number.
- Conventional Commits. "Done" means it builds and the tests pass. Work goes through the GSD commands.

## 1. Peers and AccessKit: the full table

### How AccessKit decides

The Windows adapter does not take patterns from us. It works them out from role, properties and actions [VERIFIED: ak-win/node.rs:576-740]:

| UIA pattern | AccessKit gives it when | What arrives at our side |
|---|---|---|
| Invoke | action `Click`, not a text input, no `toggled`, no expand state, no `selected` [VERIFIED: ak-con/node.rs:674] | `Click` |
| Toggle | `toggled` is set and it is not a selection item | `Click` |
| SelectionItem | role `RadioButton` or `MenuItemRadio` with `toggled`; `ListBoxOption`, `ListItem`, `MenuListOption`, `Tab`, `TreeItem` with `selected` | `Click`, for Select, Add and Remove alike |
| Selection | role is one of `ComboBox`, `EditableComboBox`, `Grid`, `ListBox`, `ListGrid`, `Menu`, `MenuBar`, `MenuListPopup`, `RadioGroup`, `TabList`, `Toolbar`, `Tree`, `TreeGrid` [VERIFIED: ak-con/node.rs:974-992]. **`List` is not one** | none |
| ExpandCollapse | `expanded` or `has_popup` is set, or role `ComboBox`, `EditableComboBox`, `DisclosureTriangle`, `TreeItem` | `Expand`, `Collapse`; an error if it is so already |
| Value | has a value, and the name does not come from it; or a URL | `SetValue(Value)` |
| RangeValue | `numeric_value` is set | `SetValue(NumericValue)` |
| Text | a text input, label or document with `TextRun` children | `SetTextSelection`, `ScrollIntoView` |
| ScrollItem | action `ScrollIntoView` | `ScrollIntoView` |
| Window | only roles `Dialog` and `AlertDialog`; Close is refused | none |
| Scroll, Grid, GridItem, Table, ItemContainer, VirtualizedItem, Drag, Text2, TextEdit | never | none |

Three rules follow. **One `Click` has three meanings**, so `perform` must look at the peer's pattern table: Toggle first, then SelectionItem, then
Invoke. **Press and select exclude each other.** **Set position counts from 0** in AccessKit (the adapter adds 1), and the **size of the set is read
from the container**, not from the item [VERIFIED: ak-win/node.rs:682-693; ak-con/node.rs:633-645].

### The table

Column 2 is read from the code: the `const CONTROL_TYPE_...` lines and the `PatternProviders` statics in `crates/uno-element/src/`, files named
`..._automation_peer.rs`. "As WinUI" is what the headers of those files say; I checked it in WinUI only for lists, text and password boxes. Columns 3 and 4
are the design, so `[ASSUMED]` until 19-03 tests them. Column 5 follows from the rules above, which are read from the source.

| Peer | Our control type and patterns (as WinUI) | AccessKit role | Properties and actions | What UIA shows; gap |
|---|---|---|---|---|
| Button, RepeatButton, AppBarButton | 0 Button; Invoke | `Button` | `Click`, `Focus` | same. A button with a flyout: `has_popup`, which takes Invoke away, so **leave `has_popup` off** |
| ToggleButton, AppBarToggleButton | 0 Button; Toggle | `Button` | `toggled`, `Click` | same |
| ToggleSwitch | 0 Button; Toggle; own type name | `Switch` | `toggled`, `role_description` | same |
| CheckBox | 2; Toggle with three states | `CheckBox` | `toggled` with `Mixed` | same |
| RadioButton | 13; SelectionItem | `RadioButton` | `toggled` | same |
| HyperlinkButton, Hyperlink | 5; Invoke | `Link` | `Click` | same. Do not set a URL: it would show as Value |
| TextBlock | 20; Text | `Label` | **`value`, not `label`**; text runs | same. One run per line (section 4) |
| TextBox | 4; Value (WinUI also Text, from its edit control) | `TextInput`, `MultilineTextInput` | `value`, `placeholder`, `read_only`, runs, selection, `SetValue`, `SetTextSelection` | same, once the runs exist |
| PasswordBox | 4, IsPassword; Value with one dot per unit | `PasswordInput` | the dots from the peer | WinUI's own peer has no Value; see section 4 |
| NumberBox | 16 Spinner; RangeValue | `SpinButton` | `numeric_value`, min, max, step, `SetValue` | same. Its inner TextBox stays a child |
| AutoSuggestBox | 26 Group; Invoke, Value | `Group` | `value`, `Click`, `SetValue` | same |
| ComboBox | 3; ExpandCollapse, Selection, ItemContainer, Value if editable | `ComboBox`, `EditableComboBox` | `expanded`, `Expand`, `Collapse`, `value` | the value shows also when not editable; ItemContainer missing |
| ComboBoxItem | 7; SelectionItem | `ListBoxOption` | `selected`, place, `Click`, `ScrollIntoView` | same |
| ListView, GridView, ListBox, Selector | 8 List; Selection, ItemContainer, Scroll | **`ListBox`** | `multiselectable`, `size_of_set` | Scroll and ItemContainer missing |
| ListViewItem, GridViewItem, ListBoxItem | 7; SelectionItem | `ListBoxOption` | `selected` (not when SelectionMode is None, then `Click` is Invoke = ItemClick), place, `ScrollIntoView` | Add and Remove arrive as `Click` |
| ListViewHeaderItem, GridViewHeaderItem | 26 Group | `Group` | name | same |
| FlipView / FlipViewItem | 41 / 7; Selection, ItemContainer / SelectionItem | `ListBox` / `ListBoxOption` | as lists | UIA knows no type 41 either; WinUI's own map decides there `[ASSUMED]` |
| TabView / TabViewItem | 18 Tab / 19; Selection / Invoke, SelectionItem | `TabList` / `Tab` | `selected`, place | Invoke of the item missing; Select does the same |
| NavigationView | Custom; Selection | `Navigation` | name | shows as Group; **Selection missing**. It is a container without own text, so nothing is lost for a reader |
| NavigationViewItem | 7, or 19 when on top; Invoke, SelectionItem, ExpandCollapse | `ListItem` or `Tab` | `selected`, `expanded` if it has children, place, level | Invoke missing; `Click` selects and opens |
| Expander | 26 Group; ExpandCollapse | `Group` | `expanded`, `Expand`, `Collapse` | same |
| MenuFlyoutPresenter | 9 Menu; ItemContainer, Scroll | `Menu` | `size_of_set` | MenuOpened and MenuClosed events missing |
| MenuFlyoutItem | 11; Invoke | `MenuItem` | `Click`, place | same |
| MenuFlyoutSubItem | 11; ExpandCollapse | `MenuItem` | `expanded`, place | same |
| ToggleMenuFlyoutItem, RadioMenuFlyoutItem | 11; Toggle | `MenuItemCheckBox`, `MenuItemRadio` | `toggled`, place | **type becomes CheckBox or RadioButton.** With role `MenuItem` and `toggled` it stays a menu item with Toggle: do that |
| FlyoutPresenter | 33 Pane; Invoke (closes) | `Pane` | `Click` | same |
| Popup | 32 Window; Window if it closes by a tap outside or is a dialog | `Window` | name | Window pattern missing, Escape and the next row do its work |
| Popup of a ContentDialog (`is_content_dialog`) | 32 Window | `Dialog` with `modal` | name from the title | WindowOpened event and IsDialog come for free |
| PopupRoot, SplitViewLightDismiss | 0 Button "Close"; Invoke | `Button` | `Click` | same |
| ToolTip | 22 | `Tooltip` | name | ToolTipOpened event missing |
| Slider | 15; RangeValue | `Slider` | numbers, `orientation`, `SetValue`, `Increment`, `Decrement` | same |
| ProgressBar, ProgressRing | 12; RangeValue | `ProgressIndicator` | numbers; none when indeterminate | same |
| ScrollBar | 14; RangeValue | `ScrollBar` | numbers, `orientation` | same |
| ScrollViewer | 33 Pane; Scroll | `ScrollView` | `scroll_x`, `scroll_y` | **Scroll missing.** Do not set `clips_children`: it hides all but the next rows |
| Thumb | 27 | `Unknown` | name | Custom instead of Thumb |
| Image | 6 | `Image` | name | same |
| InfoBar | 17 StatusBar; Notification | `Status` | name, announcement node | section 4 |
| AppBar, CommandBar | 40; Toggle, ExpandCollapse, Window | `Toolbar` | `expanded` | type ToolBar instead of AppBar; Toggle and Window missing |
| Repeater | 26 Group | `Group` | `size_of_set` | same |
| Plain FrameworkElement peer, unknown types | Custom | `Unknown`, or the role of the AutomationControlType that the app set | name | `GenericContainer` is **left out of the tree** (ak-con/filters.rs), so use it only on purpose |

### Properties

| Peer property | AccessKit | Seen in UIA? |
|---|---|---|
| Name | `label` (`value` for text) | yes |
| AutomationId | `author_id` | yes |
| ClassName | `class_name` | yes |
| FullDescription | `description` | yes |
| HelpText | `placeholder` | **only for an empty text input.** So: if there is no FullDescription, put HelpText into `description` |
| LocalizedControlType | `role_description` | yes |
| Culture | `language` (a name; AccessKit makes the number) | yes |
| IsEnabled | `disabled` | yes |
| IsKeyboardFocusable | action `Focus` | yes |
| LiveSetting | `live` | yes, and a name change then raises LiveRegionChanged by itself |
| IsRequiredForForm, Level, Orientation | same names; level counts from 0 | yes |
| LabeledBy | the peer's name already uses it | as the name |
| ControlledPeers | `controls` | yes, **stops the program if the id is not in the tree** |
| DescribedBy, FlowsTo, FlowsFrom | exist, not given out on Windows | no; put the text of DescribedBy into `description` |
| HeadingLevel | role `Heading` with `level` for a TextBlock | as Level, not as HeadingLevel: Narrator's jump by heading may not work `[ASSUMED]` |
| LandmarkType | roles `Main`, `Navigation`, `Search`, `Form`, `Region` | Group with an ARIA role; Narrator's jump by landmark may not work `[ASSUMED]` |
| AccessKey, AcceleratorKey | `access_key`, `keyboard_shortcut` | **no** |
| ItemStatus, ItemType, IsPeripheral, IsDataValidForForm | none | no |
| BoundingRectangle | `bounds` in pixels of the client area; the adapter adds the window's place | yes; the peer gives DIPs, so multiply by the scale |
| IsOffscreen, ClickablePoint | none | no |
| AccessibilityView | leave the peer out, as our `get_children` does | yes |

None of the gaps stops a page from being read or used. The gaps in bold go into one deviation record.

### Uno, for comparison

Uno has its own UIA provider for Windows and no AccessKit: `uno@ src/Uno.UI.Runtime.Win32/Accessibility/` (`Win32Accessibility.cs` 1,599 lines,
`Win32RawElementProvider.cs` 1,790, `Win32AccessibilityPatterns.cs` 1,503), over the shared `SkiaAccessibilityBase.cs` (1,578). It gives all patterns,
Notification events and structure events (bulk from 20 children on, `BulkChildrenLimit = 20`, `Win32Accessibility.cs:69`). It asks
`UiaClientsAreListening()` (:151) and sends announcements with `UiaRaiseNotificationEvent` (:189, :1377). Worth copying: the rules for announcements
(100 ms to settle, then at most one each 500 ms, or 200 ms if assertive, `SkiaAccessibilityBase.cs:30-32`), that nothing behind an open dialog is
announced (:786), and that the bridge gives no value for a password (:761).

## 2. AccessKit and our window procedure

### Which adapter

| | `SubclassingAdapter` | `accesskit_winit` | plain `Adapter` (use this) |
|---|---|---|---|
| Window procedure | replaces it, so there are two hooks | the same | none; we call it from our hook |
| Window already visible | **panics** [VERIFIED: ak-win/subclass.rs:161-171] | panics | no rule |
| Window focus | does it | does it | **we must call `update_window_focus_state`** |
| Nested messages | `borrow_mut()` in its procedure | the same | we decide |

### The path of a question and of an action

Today `hook_proc` has arms for settings, cursor, IME and pointer messages, and passes everything else on
[VERIFIED: phase-15 crates/uno-host-win32/src/wndproc_hook.rs:203-254]. It copies its data out of the map before it calls anything, so a nested message
is safe. `with_core` uses `try_borrow_mut` and skips when the core is in use (host.rs:209-215). The new arm:

1. `WM_GETOBJECT` arrives on the window's thread, possibly nested in our own work. Borrow the adapter's **own** thread-local cell with
   `try_borrow_mut`; never touch `CORE`.
2. `handle_wm_getobject` calls `request_initial_tree` the first time. Answer `None`, set the flag "wanted" and wake the loop. AccessKit answers with a
   placeholder window [VERIFIED: ak-win/adapter.rs:554-580].
3. **Drop the borrow, then** turn the result into an `LRESULT`. This calls UIA and may bring a nested `WM_GETOBJECT` (:529-533, :622).
4. The next turn of the loop builds the full tree and gives it with `update_if_active`. Drop the borrow, then `raise()` the events.

After that UIA reads AccessKit's own copy of the tree, on its own threads, and never our core. Actions arrive on those threads too: in the probe the
window had thread 54336 and the actions came on 50336. The handler must be `Send`; it pushes the request into a `Mutex<Vec<_>>` and sends
`HostEvent::Wake`. The loop then performs it on the UI thread.

| Situation | What happens |
|---|---|
| Core is borrowed when `WM_GETOBJECT` comes | the adapter is elsewhere: it answers from the copy, or with the placeholder |
| Move, resize or menu loop of Windows | reads go on. Actions wait for the next turn; the thread timer (`timer_proc`, host.rs:686) already turns the core there, so the queue must be emptied in `Core::pump`, not in winit's event |
| A long turn of the app | reads show the old state, no hang |
| Client reads right after an action | it sees the **old** state; `Invoke` returns at once. Tests must wait and ask again |
| Window closes | drop the adapter at `WM_DESTROY`, before the hook goes; later questions go to the old procedure, as WinUI does (`winui@ JupiterWindow.cpp:384-390`) |

Two more rules from the source. `Adapter::new` must not run inside `WM_GETOBJECT`, because it starts UIA (ak-win/adapter.rs:416-422). And
AccessKit's own hook counts the move, size and menu loops as "focus lost" (`WM_ENTERMENULOOP`, `WM_ENTERSIZEMOVE`, subclass.rs:62-65); do the same.

### Start before the window is shown

winit creates our window visible (host.rs:405-410) and the hook comes after the drawing surface (:428). A client that asks in between gets the answer of
an ordinary window. Whether Narrator asks again is not documented `[ASSUMED]`. **Create the window hidden, install hook and adapter, then show it**;
WinUI also has its window procedure from the start. `Adapter::new` took 3 to 46 ms here (measured, it loads UIA), which each start of an app with the
feature pays. To create it later is the alternative, but then the race is back.

## 3. When the tree is built, and ids

### Is a reader on?

Windows does not tell. The sign is the first `WM_GETOBJECT` for the client area. Before it, `update_if_active` does not run our closure
(ak-win/adapter.rs:467-468), and the probe ended with "asked 0, built 0". `UiaClientsAreListening` says only whether a client "has subscribed to
events" [CITED: https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcoreapi/nf-uiautomationcoreapi-uiaclientsarelistening].

Two honest limits for A11Y-04: **any** UIA client wakes the tree, also a password manager or a remote-control tool; and AccessKit for Windows never goes
back to sleep. So "costs nothing" holds until the first question. To sleep again: when a build is due, ask `UiaClientsAreListening`; if it says no for
30 seconds, build only once a second. That is an idea for later, not part of the plan.

### Building

- After a frame that changed something, and after a sink event or a focus change that brought no frame. `FocusManager::add_handler` exists
  (focus_manager.rs:486); the sinks `on_property_changed` and `on_invalidate_peer` exist (automation_event_sink.rs:65-79).
- Build the `TreeUpdate` **first**, outside `update_if_active`. AccessKit calls the closure with its write lock held, and a peer may run code of the app.
- At most every 100 ms while only frames come (scrolling, a progress ring). At once for focus, caret, announcement and the answer to an action.
- Give the whole tree each time. AccessKit compares (`Tree::update`), drops what is no longer reached and raises only what changed. Keeping our own copy
  of the last nodes to send less would save about 1 ms and add a place for errors. Not now.

### Ids

UIA's runtime id is made from our node id, so an id must never name two controls. Use a counter that never goes back, in `AccessTree`, one per window.

The trap is in lists. Our peers belong to **containers**: `get_children_core` gives "a peer per realised container"
[VERIFIED: selectors/list_view_base_automation_peer.rs:52-79], and a recycled container keeps its peer while it shows another item. WinUI has a peer per
**item** (`winui@ ItemAutomationPeer_Partial.cpp`) that asks the container when there is one. With the container as key, row 3 would become row 40 under
the same id. So:

- key for a normal control: its peer;
- key for an item container: (peer of the list, the item). The item is the object itself, or the index if the item is a plain value.

This gives WinUI's visible result without porting `ItemAutomationPeer`. Entries of peers that are gone, and of items that were not in the last tree, are
dropped after each build; an item that comes back gets a new id. That is allowed: it is a new element for the client, as with WinUI's containers.

### Virtualised lists

Only rows that exist are in the tree, plus the rows the panel keeps ready. The list says `size_of_set` = number of all items, each row its index; the
probe showed "pos 1000 of 100000". Rows outside the view keep the action `ScrollIntoView`; Narrator uses it when it moves there, the list makes more
rows, and the reading goes on `[ASSUMED]`. What does not work: jump to an item by name that was never made (ItemContainer, VirtualizedItem). This is D-01.

**Set positions are missing in the core.** WinUI gives each item of an items control index + 1 and the count, unless the app sets them, and counts within
the group when grouped (`winui@ ItemAutomationPeer_Partial.cpp:869-928`, `ItemsControlAutomationPeer_Partial.cpp:1011-1060`). Here only menu items and
NavigationViewItem compute them; all others return the attached property [VERIFIED: FE peer:535-541]. `ItemsControl::index_from_container` is there
(items_control.rs:1153).

### Popups

`window_root_children` gives the peers of the content, then the open popups that are not in the live tree, then the "Close" button of the light-dismiss
layer [VERIFIED: FE peer:242-269]. That is WinUI's order; use it as the children of the root window. The ComboBox gives its items itself while it is open.
A popup inside the live tree appears at its place. The builder keeps a set of peers it has seen: a second visit is skipped.

### Cost (measured on this PC, optimised build)

| What | Cost |
|---|---|
| AccessKit: make and give a full tree with 1,000 simple items | 0.9 to 1.9 ms; raising events 0.1 to 0.2 ms |
| UIA client: find all 1,011 elements | 17 to 19 ms |
| `cached_peer` today, one lookup for each of 200 / 1,000 / 3,000 peers | 0.23 / 5.7 / 65 ms |

`cached_peer` cleans the whole list and then searches it at each call [VERIFIED: FE peer:130-149; its comment says "key by element id if peer counts get
large"]. One element is looked up several times in a walk, so the real cost is a multiple. A virtualised list of 1,000 items has perhaps 40 rows and is
harmless; a plain ItemsControl or ComboBox with 1,000 items is not. The real walk of our peers is not measured: plan 19-05 measures it, as criterion 2
asks. Phase 15 (15-11) has already split out `drop_dead_peers` and calls it in each lookup; the map must replace that too.

## 4. Text, passwords, announcements, focus

### Text

AccessKit's text comes from `TextRun` children. Each run has `value`, `character_lengths` (bytes of UTF-8 per character), `word_starts`, and if wanted
positions, widths and links to the runs before and after on the same line. The selection is two places (run, character index). AccessKit then does all
moving by character, word, line, format and document, and all range rectangles.

| Need | There today? |
|---|---|
| Lines as UTF-16 ranges | `text_block_layout_lines` (text_block.rs:1117) |
| Boxes of a range | `text_block_range_bounds` (:1152) |
| Caret | `text_block_caret_position` (:1137) |
| Words, graphemes | `word_breaks`, `grapheme_breaks` (crates/uno-text/src/unicode_text_icu.rs:52-64) |
| Selection of a TextBox | `selection_start`, `selection_length`; direction only inside the editor |
| The TextBlock that draws a TextBox | trait function `display` (text_editing/mod.rs:158) |
| Text pattern on TextBlock's peer | yes, complete; **not needed**: AccessKit does its own ranges from the runs |
| Text pattern on TextBox's peer | no: "a UIA leaf" with Value only (text_box_automation_peer.rs:36-86) |

All of these are `pub(crate)`, so the core needs one public read function that gives text, lines, character boxes and selection. WinUI gets this from its
edit control (`winui@ TextBoxBaseAutomationPeer.cpp:36-76`).

Traps: our places are UTF-16, AccessKit counts characters (use graphemes, so an emoji is one step). `word_starts` is a list of `u8`, and AccessKit
searches it with `character_index as u8` [VERIFIED: ak-con/text.rs:422]: **a run may have at most 255 characters**, so split long lines. An empty line
needs a run too, and a line break belongs to the end of its run. During an IME composition the drawn text is longer than `Text`; take text and caret from
the same source. The boxes of 10,000 characters cost; give `character_positions` only for the box that has focus.

Phase 17 makes "one contract for text, selection and place" for the systems' keyboards. This is the same data. So the text plan comes last, and uses that
contract if it is there (Open Choice 4).

### Password

Three ways for the text to leak, all in our hands: the value, the runs, and the **reveal button**, which draws the plain text in the same TextBlock that
text runs would read. Rule: for a peer with `is_password` the builder takes only the peer's value, which is `"\u{2022}".repeat(units)`
[VERIFIED: text_editing/password_box_automation_peer.rs:113-120], and never the drawn block. AccessKit would mask as well; do not depend on it. A test
puts a marked word into the box, turns reveal on, and searches the whole update for it. The dots give away the length, as on the screen. WinUI's own peer
has no Value pattern; Uno's peer gives dots, Uno's bridge nothing (Open Choice 5).

### Announcements

The core raises a bare `EVENT_NOTIFICATION = 30` from InfoBar, and the text is thrown away: the parameter is called `_display_string`
[VERIFIED: layout_controls/info_bar_automation_peer.rs:32, 71-75, 90, 100]. WinUI passes kind, processing, text and activity id
(`winui@ AutomationPeer.cpp:1548-1556`). So the sink gets one more function, `on_notification(peer, kind, processing, text, activity_id)`, and
`AutomationPeer::raise_notification_event`.

On our side it becomes a node under the root: role `Label`, the text as value, `live` = `Assertive` for ImportantAll and ImportantMostRecent, else
`Polite`. AccessKit raises LiveRegionChanged when such a node is new or its name changes [VERIFIED: ak-win/adapter.rs:256-262, 313-325], and the client
got the event in the probe. The same text twice in a row changes nothing, so **each announcement gets a new node id**. The node has no size and is
dropped after the next announcement. Follow Uno's times. What is lost against UIA's Notification: the activity id and "most recent only".

### Focus

`focus` of each update is the node of the focused element, or its nearest ancestor in the tree, or the root. WinUI does the same for a control without a
peer in a popup (`winui@ focusmgr.cpp:2169-2209`). AccessKit raises the focus event by itself when window focus and node say so. Keyboard focus in a
menu is real focus here, so menus need nothing more. A control that keeps focus while the selection moves (AutoSuggestBox) needs `active_descendant`.

Setting focus from a client: `FE peer::set_focus_core` focuses with `FocusState::Programmatic` (:605). **UIA sets focus before most actions**: by
default "most UI Automation methods that perform an action on an element ... set focus to the element before performing the action"
[CITED: https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-get_autosetfocus]. In the probe each
`Invoke` came as `Focus`, then `Click`. For a menu item this is right; a light-dismiss popup must not close by it (test).

## 5. Tests with a UIA client

**What the probes showed.** A client in Rust (crate `windows` 0.62.2, `CUIAutomation8`, in a multi-threaded apartment) and one in Windows PowerShell 5.1
with `UIAutomationClient` both read a window that was **never shown**: types, names, patterns and `Invoke`. The PowerShell client also did `SetValue` and
read text by character and word; the Rust client read the set positions and got LiveRegionChanged and TextSelectionChanged. For the password box only the
Rust client saw the dots; PowerShell got an empty value. I do not know which layer empties it, so **PowerShell cannot prove that nothing leaks**: use the
Rust client and the headless test. **FocusChanged did not arrive** for the hidden window, though the
focus moved and the event was raised.

**On GitHub.** The Windows jobs already open real windows and read their pixels (`catalog_live_win32`, `surface_loss_win32`; ci.yml:137, 388). AccessKit
runs its own UIA client tests, with a focus event, on `windows-latest` with "-p accesskit_windows"
[CITED: https://raw.githubusercontent.com/AccessKit/accesskit/main/.github/workflows/ci.yml]. So both kinds work there.

**Choice: a Rust test in `apps/catalog/tests/`** that starts `catalog --page <name>` as a child (as `catalog_live_win32.rs:125` does) and asks as a
client. `windows` and `windows-core` 0.62.2 are in `Cargo.lock` already (`fontique`), so only features of a dev-dependency are new. `windows-sys` has no
COM interfaces. PowerShell needs compiled C# for event handlers and gives worse messages. Rules for the test:

- wait for the placeholder to go: ask again until the root has children;
- find by AutomationId or by name and type; the list begins with title bar buttons that are not ours;
- after an action wait until the state is there, never sleep a fixed time;
- the focus test shows the window in front (`SetForegroundWindow`); it is the only one that needs it;
- ids: read all runtime ids, go to another page and back, scroll a list and back; same ids for what stayed.

**What a machine cannot tell:** what Narrator says, and in which order. That is the owner's check (plan 19-09).

## 6. The border to the other systems

The border is AccessKit's own data: `TreeUpdate` out, `ActionRequest` in. No trait of ours.

| System | Bridge gets | What the core part must not do |
|---|---|---|
| Linux, phase 21 | `accesskit_unix` | assume that handlers run on the UI thread |
| macOS, phase 23 | `accesskit_macos` | give positions without `character_positions`: VoiceOver needs them |
| Android, iOS, phases 30 and 32 | `accesskit_android`, `accesskit_ios` | use Windows names or pixels of a screen |
| Browser, phase 24 | no adapter; writes ARIA | see below |

**`accesskit` and `accesskit_consumer` compile for `wasm32-unknown-emscripten`** (measured: `cargo check`, Rust 1.100.1). So phase 24 can take the same
`TreeUpdate` and let `accesskit_consumer` tell it what changed (its `ChangeHandler`, ak-con/tree.rs:581). Linking and running in a browser is not tested.

What belongs to the border now: bounds in pixels of the client area with the scale as a parameter; ids as `NodeId`; time as a number. What does not belong
there: whether a reader is on, threads, throttling by a clock, window focus.

ARCHITECTURE.md puts this into `uno-host-common`. **That crate does not exist**: phase 15 put its driver into `uno-element/src/host_driver.rs`.
A module in the core behind a feature would work, but then tests of the whole workspace run with the feature on or not at all, and `cfg` goes through the
core. An own crate needs no `cfg`, and `hello` cannot link it by accident.

## 7. Phase 15, phase 16 and the files

`git diff main...phase-15/planning`: one file of the automation folder (FE peer, 10 lines) and the Windows host (`host.rs`, `render_thread.rs`,
`surfaces.rs`, `wndproc_hook.rs`). Plans 15-07 and 15-08, not done yet, rewrite `host.rs` and `wndproc_hook.rs`. Phase 16 has no plans yet and moves the
loop.

| File | Also touched by | Consequence |
|---|---|---|
| `automation/framework_element_automation_peer.rs` | 15-11 (done on its branch) | 19-01 after phase 15 is merged, or with a small merge |
| `selectors/selector.rs`, `dropdowns/combo_box.rs`, `items_control.rs` | 25-07, 28-07 | do not touch; only the peer files |
| `focus_manager.rs`, `content_root.rs` | 28-04, 28-05, 28-09 | do not touch; use `add_handler` |
| `tabs/tab_view*.rs`, `selectors/flip_view.rs` | 28-03 | only the peer files |
| `text_editing/text_box.rs` | 17 | the new read function goes into a new file |
| `uno-host-win32/src/host.rs`, `wndproc_hook.rs` | 15-07, 15-08, 16 | the bridge waits for phase 16 |
| `Cargo.toml` of the workspace | many | 19-03 adds all pins |
| `Cargo.lock` | many | 19-03, 19-07 and 19-08 each change it: a crate enters only when a member uses it. They are in different waves |

**Before phase 16:** 19-01 to 19-06, all without a window. **After it:** 19-07, 19-08, 19-09.

## 8. Upstream tests that are not ported

Folder `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/` of Uno. 13 files have an inventory in `tracking/upstream-tests/uno/`. Entries that wait for
this phase, by their reason:

| File | Tests | Plan |
|---|---|---|
| `Given_AccessibleListView.cs` | `When_List_Focused_Then_ItemCount_Announced`, `When_Arrow_Pressed_Then_Position_Announced` ("UIA event/announcement host bridge is v2 A11Y-03"), the semantic element type | 19-02, 19-03 |
| `Given_AccessibleListView.cs`, `Given_ListViewBaseAutomationPeer.cs` | five with "needs the ItemAutomationPeer data-peer/EventsSource model": peer identity, name of an item that is not made, duplicates, recycling in order | recycling and duplicates in 19-05 as tests of node ids; the rest stays n/a with a new reason |
| `Given_AccessibleTextBox.cs` | five with "range snapshot semantics are not ported for TextBox" | 19-06, as far as AccessKit's ranges can show it |

Without an inventory: `Given_Win32Accessibility.cs` (15), `Given_AccessibilityAnnouncements.cs` (4), `Given_AccessibilityFocus.cs` (4),
`Given_AccessibilityOnDemand.skia.cs` (7), `Given_AccessibleHeading.cs` (4), `Given_AccessibleGeometry.cs` (5), `Given_MultiWindowAccessibility.cs`,
`Given_SkiaAccessibilityPeerOwner.skia.cs`, and `Given_AtspiRoleMap.cs` (phase 21). Worth porting: `When_Element_Moves_BoundingRectangle_Is_Current`, the
clipped bounds, all of Focus and Announcements, and from OnDemand `When_No_Client_Then_Scrolling_A_ListView_Creates_No_Automation_Peers`,
`When_First_Queried_Then_Tree_Includes_Content_Added_Without_A_Client` and `When_Checking_For_Listeners_Then_Nothing_Is_Allocated`. Not portable with
AccessKit: ClickablePoint, IsOffscreen events, `FindItemByProperty`, EventsSource.

WinUI: I did not search its test folder for automation tests; 19-02 does that for the set positions.

## Standard Stack

### Core

| Library | Version | Purpose | Where | Provenance |
|---------|---------|---------|-------|---------|
| `accesskit` | `=0.25.2` | Node, role, action, `TreeUpdate` | `uno-accessibility` | STACK pin; source read; registry check OK |
| `accesskit_windows` | `=0.35.3` | UIA provider | `uno-host-win32`, optional | the same |

### Supporting

| Library | Version | Purpose | Where |
|---------|---------|---------|-------|
| `accesskit_consumer` | `=0.39.3` | AccessKit's own checks, in tests | dev-dependency; it comes with the adapter anyway |
| `windows`, `windows-core` | `=0.62.2` | UIA client in tests | dev-dependency of the catalog on Windows; both are in the lock file (Open Choice 9) |

New in `Cargo.lock`: the three crates, `uuid` and `static_assertions` (`hashbrown` 0.17.2, `foldhash` and `windows` are there already). Put AccessKit's Chromium
notice into `NOTICE`, as STACK.md asks, and the crates into `TOOLCHAIN.md`.

### Alternatives Considered

| Instead of | Could use | Tradeoff |
|------------|-----------|----------|
| plain `Adapter` | `SubclassingAdapter` | a second hook and a panic if the window is visible |
| live region node | `UiaRaiseNotificationEvent` called by us | needs the provider object, which AccessKit does not give out |
| own crate | feature in `uno-element` | `cfg` in the core; see section 6 |

**Installation:** no command; the lines go into `[workspace.dependencies]` and the two manifests.

## Package Legitimacy Audit

Checked with `gsd-tools query package-legitimacy check --ecosystem crates` on 2027-01-01.

| Package | Registry | Since | Downloads per week | Source | Verdict | Disposition |
|---------|----------|-------|-----------|--------|---------|-------------|
| `accesskit` | crates.io | 2021-12 | 1.88 M | github.com/AccessKit/accesskit | OK | Approved (STACK set) |
| `accesskit_windows` | crates.io | 2021-12 | 0.91 M | the same | OK | Approved (STACK set) |
| `accesskit_consumer` | crates.io | 2021-12 | 1.79 M | the same | OK | Approved as part of the set |
| `windows` | crates.io | 2019-01 | 11.8 M | github.com/microsoft/windows-rs | OK | in the lock file already |

Removed: none. Suspicious: none.

## Architecture Patterns

### System Architecture Diagram

```
  Narrator / UIA client                                     the app's events, layout, focus
        |                                                              |
        | WM_GETOBJECT (UI thread)                                     v
        v                                                   uno-element: peers, FocusManager
  wndproc_hook.rs --borrows--> ADAPTER cell                  |  sink: property, notification
        |                       (never CORE)                 |  frame done
        | first time: None = placeholder                     v
        +------ flag "wanted" + Wake ---------------> Core turn: wanted and something changed?
                                                         | no --> nothing is built
                                                         v yes
                                              uno-accessibility: AccessTree::update
                                              walk peers -> ids -> roles -> text runs -> TreeUpdate
                                                         |
                       drop CORE borrow  <---------------+
                                |
                                v
            Adapter::update_if_active (compares, own copy) --> drop borrow --> raise() --> UIA --> Narrator
                                |
  UIA threads: reads <--- AccessKit's copy of the tree
  UIA threads: action ---> handler: push to queue, Wake ---> Core turn: AccessTree::perform --> pattern provider of the peer
```

### Recommended Project Structure

```
crates/uno-accessibility/src/
  lib.rs            AccessTree: update, perform; the walk
  roles.rs          control type and patterns -> role, properties, actions (the table)
  ids.rs            keys and the counter
  actions.rs        ActionRequest -> pattern provider
  text.rs           text snapshot -> runs and selection
  announce.rs       notification sink, live nodes
crates/uno-element/src/
  text_editing/text_snapshot.rs     the one new read function
crates/uno-host-win32/src/
  accessibility.rs  adapter cell, queue, focus, feature "accessibility"
apps/catalog/tests/
  accessibility_tree.rs   all pages through AccessKit's checker, no window
  uia_win32.rs            UIA client against the window
```

### Pattern 1: Build outside all locks
Build with the core borrowed and nothing else. Give with the adapter borrowed and nothing else. Raise with nothing borrowed.

### Pattern 2: One peer that fails costs one node
Each getter of a peer returns a `Result`. An error gives an empty property; an error of `get_children` gives no children. Never stop the walk.

### Pattern 3: The host tells, the crate decides nothing about time
`AccessTree` has no clock and no thread. The host asks `is_waiting()` and passes `now_ns`.

### Anti-Patterns to Avoid
- **Update from single events:** the core raises almost no structure events; the tree would be old (PITFALLS 5).
- **`has_popup` on buttons with a flyout:** takes Invoke away.
- **Own event or diff code:** AccessKit has it.
- **A trait `AccessibilityBridge`:** there is one bridge.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| UIA provider objects, runtime ids | COM classes | `accesskit_windows` | Uno needs about 5,000 lines for it |
| Comparing trees | own copy of the nodes | `update_if_active` with the full tree | 1 ms for 1,000 items, measured |
| Moving by word, line, paragraph | our `text_range_adapter.rs` for the bridge | AccessKit's ranges over runs | would be a second set of rules |
| Checking the tree | own checker | `accesskit_consumer::Tree` in tests | it is what will stop the program |
| UIA client | PowerShell scripts | `windows` in a Rust test | same harness, event handlers |

## Common Pitfalls

### Pitfall 1: A wrong tree ends the app
**What goes wrong:** `ak-con/tree.rs` panics for a root or a focus that is not in the list (:88, :91), a child twice (:236), nodes without a parent
(:321) and children without a node (:328). With `panic = "abort"` the app is gone, only when a reader is on. **How to avoid:** one set "seen" in the walk; focus falls back to the root;
references only to ids in this update. **Warning signs:** the headless test over all pages, with popups open, fails.

### Pitfall 2: A client can end the app
`SetValue` with broken UTF-16 panics inside AccessKit: `value.to_string() }.unwrap()` [VERIFIED: ak-win/node.rs:1351]. `raise()` panics when UIA returns
an error (ak-win/adapter.rs:647, :663). We cannot catch a panic in the release build. Report both upstream with the owner's consent; write it into the security list.

### Pitfall 3: Focus without window focus
Without `update_window_focus_state` no focus event is ever raised, and Narrator is silent while every read works.

### Pitfall 4: The same announcement twice
Same id and same text: no event. New id each time.

### Pitfall 5: Text in `label`
For role `Label` the name comes from `value`. A TextBlock with `label` is silent in text mode and shows a wrong pattern.

### Pitfall 6: Pixels
Peers give DIPs of the window; AccessKit wants pixels of the client area. At 100 % the fault does not show. Test at 150 %.

### Pitfall 7: Feature on by accident
`cargo build --workspace` joins features, `cargo build -p hello` does not. The size gate uses `-p hello`
[VERIFIED: tools/xtask/src/main.rs:90-101]. A default feature in `uno-host-win32` would break the budget.

### Pitfall 8: Peers that exist only for the reader
Creating peers must not happen without a reader. After a build the cache holds a peer for each element; dead ones are dropped by `drop_dead_peers`.

### Pitfall 9: Long runs
More than 255 characters in a run: word moves go to wrong places, without an error.

### Pitfall 10: The reveal button
Section 4. The drawn text of a password box is the password while the button is held.

## Code Examples

From the probe, which ran. The hook:

```rust
// Source: probe of this research; rules from accesskit_windows-0.35.3/src/adapter.rs:529-533
if msg == WM_GETOBJECT {
    // The borrow ends before `.into()`, which calls UIA and may bring a nested WM_GETOBJECT.
    let answer = ADAPTER.with(|a| {
        a.try_borrow_mut().ok()?.as_mut()?.handle_wm_getobject(WPARAM(wparam), LPARAM(lparam), &mut Activation)
    });
    if let Some(answer) = answer {
        let result: LRESULT = answer.into();
        return result.0;
    }
}
```

The update, after the core is free again:

```rust
let events = ADAPTER.with(|a| a.borrow_mut().as_mut().and_then(|a| a.update_if_active(|| update)));
if let Some(events) = events {
    events.raise(); // no borrow is held here
}
```

The border:

```rust
pub struct AccessTree { /* ids, next id, announcements */ }
impl AccessTree {
    /// Every node that is in the window now. Called on the UI thread, only while a reader is on.
    pub fn update(&mut self, root: &ContentRoot, scale: f64) -> accesskit::TreeUpdate;
    /// Runs one action of a reader. Unknown ids and refused actions do nothing.
    pub fn perform(&mut self, root: &ContentRoot, request: &accesskit::ActionRequest);
}
```

## Probes

Scratch folder only, nothing in the repository. Rust 1.100.1, Windows 11 (build 26300).

| Probe | Result |
|---|---|
| winit window and hook, profile of `dist` (opt z, fat LTO, abort, strip), without and with AccessKit | 278,528 and 443,904 bytes: **+165,376**, of which a few KB are the probe's own tree |
| Hook installed after the window was made, window hidden, 1,000 items, PowerShell client | all reads and actions worked; placeholder first, then the full tree |
| The same with a Rust client and event handlers | LiveRegionChanged, TextSelectionChanged arrive; FocusChanged does not. After `SetFocus` one StructureChanged (child removed) came, which the source does not explain: no call for it in AccessKit or winit. Perhaps UIA itself `[ASSUMED]` |
| `cargo check` of `accesskit` and `accesskit_consumer` for `wasm32-unknown-emscripten` | passes |
| The search of `cached_peer`, with `uno-base` types | see section 3 |

## State of the Art

| Old approach | Current approach | Impact |
|--------------|------------------|--------|
| MSAA (`IAccessible`) | UIA; AccessKit answers `OBJID_CLIENT` with UIA too | nothing to do |
| LiveRegionChanged for messages | Notification event (since Windows 10) | AccessKit is not there yet; a live region is still read by Narrator |
| Providers on the UI thread | a copy of the tree, read on any thread | no hang when the app is busy, but state can be a moment old |

## Suggested plans

Limits are for `hello` on Windows. Sum 22,000 of about 53,000 free. Linux has more room.

| Plan | Wave | Waits for | Content | Files | Limit |
|------|:---:|---|---------|-------|---:|
| **19-01** Peer cache and announcements in the core | 1 | phase 15 merged | Map by element instead of the list; `on_notification` with text; InfoBar passes its text | `automation/{framework_element_automation_peer,automation_event_sink,automation_peer}.rs`, `layout_controls/info_bar{,_automation_peer}.rs`, `tests/automation.rs` | 6,000 |
| **19-02** Place in the set | 1 | nothing | Index and count as in WinUI for list, grid, combo, tab, flip and AppBar items, grouped lists; attached property wins; upstream tests | the peer files in `selectors/`, `dropdowns/`, `tabs/`, `commands/`; new `tests/automation_sets.rs` | 8,000 |
| **19-03** The tree | 1 | nothing | New crate, pins, `NOTICE`, `TOOLCHAIN.md`; walk, roles, ids for plain controls, bounds, focus, popups; **all 11 pages and open popups through AccessKit's checker**; no build without a reader | `crates/uno-accessibility/**`, `Cargo.toml`, `Cargo.lock`, `NOTICE`, `TOOLCHAIN.md`, `apps/catalog/Cargo.toml`, `apps/catalog/tests/accessibility_tree.rs` | 0 |
| **19-04** Actions | 2 | 19-03 | `perform`: press, toggle, select with single, multiple and no selection, expand, values, focus, scroll into view, context menu; read-only and disabled refuse | `uno-accessibility/src/actions.rs`, `tests/actions.rs` | 0 |
| **19-05** Lists, announcements, cost | 2 | 19-01, 19-02, 19-03 | Ids by item, recycling, insert, duplicates; live nodes and their times; **cost for 1,000 items measured and written down** | `uno-accessibility/src/{ids,announce}.rs`, `tests/{lists,announce}.rs`, `baseline/` note | 0 |
| **19-06** Text | 3 | 19-03; phase 17 if it is merged by then | Read function, runs, selection, caret, line by line, IME, password with reveal; TextBox tests of Uno | `text_editing/text_snapshot.rs`, one line in `text_editing/mod.rs`, `uno-accessibility/src/text.rs`, `tests/text.rs` | 8,000 |
| **19-07** Windows bridge | 4 | **phase 16**, 19-04, 19-05 | Feature, hook arm, adapter cell, hidden start, window focus, queue, when to build; catalog turns it on | `uno-host-win32/src/{accessibility,wndproc_hook,lib}.rs`, the loop file of phase 16, `uno-host-win32/{Cargo.toml,README.md}`, `apps/catalog/Cargo.toml`, `Cargo.lock` | 0 |
| **19-08** UIA client in CI | 5 | 19-07, 19-06 | Every page read twice with the same ids; press, choose, enter text; focus event; announcement; caret; no password; 150 % | `apps/catalog/tests/uia_win32.rs`, `apps/catalog/Cargo.toml`, `Cargo.lock`, `.github/workflows/ci.yml` | 0 |
| **19-09** Records and the owner's check | 6 | 19-08 | Inventories of section 8, deviation record of the gaps, A11Y-03 entries, the list for the owner. **Only its last step waits for the owner** | `tracking/**`, `research/v1.0-CARRYOVER.md` | 0 |

Plans of one wave share no file: 19-03 creates all module files of the crate, so 19-04 and 19-05 each fill their own; if 19-05 needs a line in the walk,
19-03 leaves the call to `ids::key_of` there. The checks for -1 in `tests/automation.rs` are about a
ContentControl and a plain element, so 19-02 does not need that file. 19-02 must not touch `selector.rs`, `combo_box.rs` or `items_control.rs` (phases 25 and 28). If the files of
19-02 in `tabs/` collide with 28-03, the peer files are separate ones.

**Gates:** `plan-gate` wants a plan id for each pull request or commit that touches code. A file without an upstream source needs no `Port of:` header
(`uno-dispatch/src/lib.rs` has none), but each test that is marked `ported` needs the `Tests:` header and a passing Rust test (`port-status --check`).

**Goldens, references, budgets:** none changes. No plan draws anything. Showing the window only after the hook (19-07) changes the start, not a picture.

## Assumptions Log

| # | Claim | How sure | Risk if wrong |
|---|-------|----------|---------------|
| A1 | Narrator reads a live region node without size that is added and removed | 75 % | Give it the size of the window, or keep it longer |
| A2 | Narrator moves past the last made row with `ScrollIntoView` | 65 % | The panel must keep more rows while a reader is on |
| A3 | Narrator does not ask a window again after an ordinary answer, so the hidden start is needed | 60 % | None; the hidden start costs nothing |
| A4 | Heading and landmark jumps of Narrator need UIA's own properties | 70 % | Better than planned |
| A5 | The real walk of 1,000 peers stays under one frame after 19-01 | 60 % | Build less often, or only what changed |
| A6 | The focus event arrives on GitHub's Windows machines for the catalog window, as in AccessKit's own test. **No probe here ever got a focus event**, because no window was put in front | 80 % | The machine half of criterion 3 is weaker: the test asks `GetFocusedElement` instead |
| A7 | The core parts need at most 22,000 bytes | 75 % | 19-02 is the one to shrink |
| A8 | UIA never returns an error to `raise()` in normal use | 85 % | The app ends; needs a fix upstream |
| A9 | The role `MenuItem` with `toggled` is read well by Narrator | 80 % | Use the other two roles |
| A10 | The size found in the probe is near that in a real app; parts of `windows` are linked already through `fontique` | 80 % | Only the catalog and apps with the feature see it |
| A11 | Phase 16 keeps an own window hook on Windows | 85 % | 19-07 finds another place for the arm |
| A12 | UIA clients such as password managers do wake the tree | 90 % | none |
| A13 | The one StructureChanged event of the probe comes from UIA, not from AccessKit, so nobody may rely on it | 60 % | None for the plan |

## Open Choices

Nobody can answer now. The recommended answer is used.

1. **Where does the tree builder live?** (a) own crate `uno-accessibility`; (b) a module in `uno-element` behind a feature; (c) in each host.
   **Recommended: (a).** `hello` cannot link it by accident, no `cfg` in the core, tests run in the normal workspace run, six later phases use it.
2. **Is accessibility on by default?** (a) a feature of `uno-host-win32`, off by default, the catalog turns it on; (b) on by default.
   **Recommended: (a) for now.** (b) is better for users, but needs about 165 KB more in `hello`, and only the owner may raise the budget. Ask them when
   they are back; until then the README of the host says it clearly.
3. **What is an item's id?** (a) list and item object, index for plain values; (b) the container's peer; (c) port `ItemAutomationPeer`.
   **Recommended: (a).** (b) gives one id to two rows after recycling. (c) is WinUI's way, large, and AccessKit could not show the extra (items that are
   not made).
4. **Where does the text come from, with phase 17 open?** (a) 19-06 writes a small read function in an own file, and phase 17 takes it over or replaces
   it; (b) wait for phase 17. **Recommended: (a)**, unless phase 17's contract is merged when 19-06 starts; then use that one.
5. **Password value?** (a) dots from the peer, one for each unit; (b) no value, as WinUI's peer; (c) a fixed number of dots.
   **Recommended: (a).** The peer already does it, the user hears that a key arrived, and the length is on the screen anyway. The text never leaves.
6. **Announcements?** (a) live region node; (b) our own UIA call beside AccessKit. **Recommended: (a).** It works on all systems. (b) needs AccessKit's
   inner objects.
7. **How often to build?** (a) after each frame; (b) at most each 100 ms, at once for focus, caret, announcement and after an action.
   **Recommended: (b).** A progress ring would otherwise build 60 trees a second.
8. **Show the window before or after the hook?** **Recommended: after.** One property of the window, and it removes a race.
9. **Which client tests?** STACK.md:302 proposes PowerShell "without new dependencies". (a) Rust with `windows`; (b) PowerShell. **Recommended: (a).**
   STACK.md names `windows` 0.62.2 only as locked by `fontique` and does not name `accesskit_consumer`; both would be direct dev-dependencies, with no new
   download and nothing in an app. Tell the owner (D-91).
10. **HelpText?** AccessKit has no place for it. **Recommended:** into `description` when there is no FullDescription, else both, joined. Narrator reads
   FullDescription on demand `[ASSUMED]`.

## Environment Availability

| Dependency | Needed for | Available | Version | Fallback |
|------------|-----------|-----------|---------|----------|
| Rust | all | yes | 1.100.1 (pinned) | none |
| AccessKit crates | 19-03 on | in the local registry | see stack | download |
| Target `wasm32-unknown-emscripten` | check of the border | yes | | CI |
| UIA client (`UIAutomationCore`, `windows` 0.62.2) | 19-08 | yes | Windows 11 | none |
| Windows PowerShell 5.1 with UIAutomationClient | looking at a tree by hand | yes | 5.1 | none |
| Narrator | the owner's check | part of Windows | | none |
| Skia library | tests of the core and the catalog | not checked | | `tools/fetch-skia.ps1` |

Nothing blocks the start.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test`, Rust 1.100.1 |
| Config file | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| Quick run command | `cargo test -p uno-accessibility` |
| Full suite command | `cargo test --workspace --no-fail-fast` |

### Phase Requirements to Test Map

| Requirement | Behaviour | Type | Command | Exists? |
|-------------|-----------|------|---------|---------|
| A11Y-04 | Every catalog page, and each popup of it, gives a tree that `accesskit_consumer::Tree` accepts | headless | `cargo test -p catalog --test accessibility_tree` | new, 19-03 |
| A11Y-04 | Each row of the table: role, patterns, properties | unit | `cargo test -p uno-accessibility --test roles` | new, 19-03 |
| A11Y-04 | Same id after a second build, scroll and back, insert at the top; never one id for two rows | headless | `cargo test -p uno-accessibility --test lists` | new, 19-05 |
| A11Y-04 | No reader: 100 frames, scroll, page change; no build and no peer is made (counters, not time) | headless | `cargo test -p catalog --test accessibility_tree no_reader` | new, 19-03 |
| A11Y-04 | Cost of 1,000 items, virtualised and not, written down with date and machine; the test asserts the number of lookups, not the time | measured | `cargo test -p uno-accessibility --release --test cost -- --nocapture` | new, 19-05 |
| A11Y-04 | Each action on each pattern; disabled and read-only refuse; an unknown id does nothing | headless | `cargo test -p uno-accessibility --test actions` | new, 19-04 |
| A11Y-04 | One peer that returns errors costs one node | headless | `cargo test -p uno-accessibility --test tree failing_peer` | new, 19-03 |
| A11Y-04 | The peer map: 3,000 peers, dead ones go, an element gets its peer back | element | `cargo test -p uno-element --test automation peer_cache` | file yes, case new |
| A11Y-04 | Position and size of set, grouped too | element | `cargo test -p uno-element --test automation_sets` | new, 19-02 |
| A11Y-05 | Notification text goes through the sink; the same text twice gives two announcements | element, headless | `cargo test -p uno-element --test automation notification`; `-p uno-accessibility --test announce` | new, 19-01, 19-05 |
| A11Y-05 | Character, word, line, caret, selection; emoji, right-to-left, empty line, 300 characters, composition | headless | `cargo test -p uno-accessibility --test text` | new, 19-06 |
| A11Y-05 | The password is nowhere in the update, also with reveal on | headless, window | the same; `--test uia_win32 password` | new, 19-06, 19-08 |
| A11Y-05 | A UIA client reads every page, same ids twice, presses, chooses, enters text | window | `cargo test -p catalog --test uia_win32` | new, 19-08 |
| A11Y-05 | Focus event, announcement event, caret event | window | `cargo test -p catalog --test uia_win32 events` | new, 19-08 |
| A11Y-05 | A question while the core is in use, in a resize loop, and while the window closes | window | `cargo test -p catalog --test uia_win32 nested` | new, 19-08 |
| all | `hello` stays in the budget | gate | `cargo xtask size` | yes |
| A11Y-05 | Narrator reads and operates every page | person | the owner | 19-09 |

### Sampling Rate

- **Per task commit:** the quick command, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **Per wave merge:** the full suite, `cargo xtask size`, `cargo xtask core-purity`
- **Phase gate:** full suite and CI green, then the owner's check

### Wave 0 Gaps

- [ ] `crates/uno-accessibility` with a test helper that loads XAML headless and returns the update (19-03)
- [ ] A counter of builds and of peers made (19-03)
- [ ] The UIA client helper: start the catalog, find its window, wait for the tree (19-08)

No framework has to be installed.

### The owner's list (short)

On the Windows PC, Narrator on (Ctrl + Win + Enter), newest catalog:

1. Go through all 11 pages with Tab and with Caps Lock + arrows. Each control has a name, a kind and a state.
2. Check 4: open a Flyout and a MenuFlyout, move with Tab and the arrow keys: Narrator says the flyout, the menu and each item. Escape says where you are.
3. TextBox: type, move by letter, word and line, select. PasswordBox: never the text, also with the reveal button held.
4. Open and close an InfoBar: its message is read, once each time.
5. Choose in a list, a ComboBox, tabs and the navigation: "3 of 12" and the like.
6. Open the dialog: its title is read, and nothing behind it.

## Security Domain

### Applicable ASVS Categories (level 1)

| Category | Applies | Control |
|----------|---------|---------|
| V2 Authentication, V3 Session, V6 Cryptography | no | none in this phase |
| V4 Access Control | yes | a client can do only what the user can do: disabled, read-only and hidden controls refuse |
| V5 Input Validation | yes | ids, numbers and texts from a client are checked before they reach a peer |
| V7 Errors and logging | yes | no text of a control in a log |

### Trust boundaries

Another program of the same user may read the whole tree and send any action; that is the purpose of UIA, and Windows guards it between privilege levels.
The border in our code is `perform` and the `WM_GETOBJECT` arm.

### Known Threat Patterns

| Pattern | STRIDE | Mitigation | Plan |
|---------|--------|------------|------|
| A password reaches a reader, an event or a log | Information disclosure | only the peer's dots, never the drawn text; test with a marked word and reveal | 19-06, 19-08 |
| `SetValue` with NaN, infinity or beyond the range | Tampering, denial of service | finite and inside min and max, as the peers check | 19-04 |
| `SetValue` with a huge text | Denial of service | the same path and limits as a paste, `MaxLength` | 19-04 |
| Broken UTF-16 or a UIA error stops the app inside AccessKit | Denial of service | cannot be caught; same user only; accept, record, report upstream | 19-09 |
| A flood of actions | Denial of service | the queue keeps at most 256; newer ones are dropped | 19-07 |
| An action on an id that now means something else | Tampering | ids are never used twice | 19-03, 19-05 |
| An action on a control behind an open dialog | Elevation of privilege | `perform` refuses nodes that are not in the last tree; what is behind a dialog is `disabled` or left out | 19-04 |
| A nested message while something is borrowed | Denial of service | `try_borrow`, own cell, raise without borrow | 19-07 |
| New unsafe code | all | one file, `accessibility.rs`, with the handle that the hook already has | 19-07 |

No network, no files.

## Sources

### Primary (HIGH confidence)
- The port at `18665065` and `phase-15/planning`: the files named above.
- Crate sources: `accesskit-0.25.2`, `accesskit_consumer-0.39.3`, `accesskit_windows-0.35.3` (with its tests).
- `winui@14364e6c`: `ItemAutomationPeer_Partial.cpp`, `ItemsControlAutomationPeer_Partial.cpp`, `AutomationPeer.cpp`, `focusmgr.cpp`, `JupiterWindow.cpp`,
  `JupiterControl.cpp`, `TextBoxBaseAutomationPeer.cpp`, `PasswordBoxAutomationPeer_Partial.cpp`.
- `uno@2644c82a6f`: `Win32Accessibility.cs`, `Win32RawElementProvider.cs`, `SkiaAccessibilityBase.cs`, the automation runtime tests.
- The probes of this research.

### Secondary (MEDIUM confidence)
- https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcoreapi/nf-uiautomationcoreapi-uiaclientsarelistening
- https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-get_autosetfocus
- https://raw.githubusercontent.com/AccessKit/accesskit/main/.github/workflows/ci.yml

### Tertiary (LOW confidence)
- None used. What Narrator says is marked as assumed.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH, read in source and run
- Architecture: MEDIUM; the Windows path ran in a probe, not in our host
- Pitfalls: HIGH where a line is named
- Narrator: LOW until the owner has listened

**Research date:** 2027-01-01
**Valid until:** 2027-01-31; the file table of section 7 only until phase 16 has plans

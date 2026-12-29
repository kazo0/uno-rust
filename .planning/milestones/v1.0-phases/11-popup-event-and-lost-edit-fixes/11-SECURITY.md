---
phase: "11"
slug: "popup-event-and-lost-edit-fixes"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-27"
---

# Phase 11 — Security

> Threat register, accepted risks and audit trail for the popup, event and lost-edit fixes.

The gsd-security-auditor wrote this register on 2026-12-27 and audited it again the same day, after the gap plans 11-15 to 11-18. It holds 43 threats: 38 closed, 3 accepted by their plans and 2 open, both low (T-11-39, T-11-40). None is open at the blocking severity (high). The owner has not decided on the open ones or on the accepted ones.

The sections up to "Accepted risks" are the first audit, at `181e11af`. For T-11-28 to T-11-31 and everything newer, "Second audit" at the end is what counts.

The first audit left T-11-29, a panic that app code can cause, open at medium. Plan 11-17 fixed it.

## Scope and method

- The register covers all 14 plans: T-11-01 to T-11-28, and T-11-SC, which repeats in every plan. No ID is reused for another threat. The audit added T-11-29 to T-11-31.
- The code is `181e11af`. The base of the phase is `7ea3b6c1`, the code of the phase 8 audit.
- **Everything was checked by reading.** Another process was building in the checkout, so the audit ran no test, no probe and no cargo command. Every test named here exists. The bodies of the main re-entry, password and lifetime tests were read; many others are cited by name only. Whether any of them passes was not checked. T-11-29 to T-11-31 were traced in the code and not reproduced.
- **Rule for partial mitigations**, as in phase 8: a row is closed when the threat itself is stopped at the right place, and the evidence cell names any missing clause. A row is open when the threat is not stopped.
- A claim in a summary or in `11-REVIEW-FIX.md` was not taken as evidence.
- No summary has a `## Threat Flags` section. 11-10-SUMMARY says that it adds no new surface. So there are no unregistered flags.

**Paths:**

| Short form | Full path |
|---|---|
| `el` | `X:/src/uno-rust/crates/uno-element` |
| `props` | `X:/src/uno-rust/crates/uno-props` |
| `capi` | `X:/src/uno-rust/crates/uno-capi` |
| `tf` | `X:/src/uno-rust/crates/uno-theme-fluent` |
| `cat` | `X:/src/uno-rust/apps/catalog` |
| `xaml` | `X:/src/uno-rust/crates/uno-xaml` |
| `xamlc` | `X:/src/uno-rust/crates/uno-xamlc` |
| `styling` | `X:/src/uno-rust/crates/uno-styling` |
| `dev` | `X:/src/uno-rust/tracking/deviations` |
| `ci.yml` | `X:/src/uno-rust/.github/workflows/ci.yml` |

Other paths are relative to `X:/src/uno-rust`.

## Trust Boundaries

| Boundary | Description | Data crossing |
|---|---|---|
| Layout to app handlers | A new presenter size places the flyout again and runs `SizeChanged` | Sizes, callbacks |
| Pointer, touch and keyboard to app handlers | A press, hold or key raises `ContextRequested` and opens a flyout | Input events, positions |
| C host and XAML to the core | Property values by handle, among them `ToolTipService.ToolTip` | Handles, strings, property ids |
| System settings to app handlers | A theme or contrast change walks the open popups | Theme values |
| User text to app data | Typed text becomes `Value`, `SelectedItem` or a bound property | Text, numbers |
| IME and keyboard to app handlers | Composition and password changes raise events | Text, offsets, password |
| Property system to app handlers | `DataContext` and `IsEnabled` changes run app code during a walk | Callbacks, data objects |
| Tree changes to app handlers | An element that leaves commits its edit, so app code runs inside the change | Callbacks |
| App markup to the build | The trimmed theme must hold every style the framework needs | XAML |
| Automation clients to controls | Invoke on a flyout peer | Pattern calls |
| Test records to the release decision | Tracker rows, event list and requirement ticks | JSON, Markdown |

## Threat Register

Category: T tampering, R repudiation, I information disclosure, D denial of service, E elevation of privilege, S spoofing.

| ID | Plan | Cat. | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|---|
| T-11-01 | 11-01 | D | flyout placement loop | high | mitigate | `el/src/flyout_base.rs` 713 sets `presenter_resized` before the size, 743 checks it, 1041 resets it for each open. Layout also stops after 250 rounds (`el/src/layout_manager.rs` 47, 429). `el/tests/flyout.rs` 2351 (larger than the window), 2372 | closed |
| T-11-02 | 11-01 | D | handler hides or drops the flyout | medium | mitigate | `flyout_base.rs` 732-752 finds the flyout through the weak link of the popup and does nothing when it is gone or closed. `flyout.rs` 2440 hides from `SizeChanged` and `Opened` and drops the last reference | closed |
| T-11-03 | 11-02 | D | `ContextRequested` raise | high | mitigate | `el/src/context_menu_processor.rs` 69-98: live check first, no borrow, strong reference to each element on the route. `el/tests/context_requested.rs` 385, 517, 662, 691 (flyout cleared), 712 (target removed) | closed |
| T-11-04 | 11-02 | D | 500 ms delayed request | medium | mitigate | `context_menu_processor.rs` 193-204 upgrades weak references. The request stops when its element leaves (213-222, called from `el/src/gesture_input.rs` 292), at any input that is not a move (`gesture_input.rs` 347) and when a pan starts (`el/src/direct_manipulation.rs` 852). `context_requested.rs` 1104, 1140, 1178, 1195 (page freed), 1212 | closed |
| T-11-05 | 11-02 | I | PasswordBox context menu | medium | mitigate | `el/src/text_editing/text_command_bar_flyout.rs` 175, 451 treat a PasswordBox on their own. `context_requested.rs` 794-822 asserts no Cut and no Copy; run by 826 (right-click), 831 (Shift+F10) and 871 (hold) | closed |
| T-11-06 | 11-03 | D | tooltip registrations | medium | mitigate | `el/src/tool_tip_service.rs` 129-142 holds the owner weakly; 237-240 drops the entry with the owner's handlers. `el/tests/tool_tip.rs` 2468 (weak references, owner off and in the tree), 2440 (one set of handlers after ten changes). Missing clause: a `ToolTip` that is set as its own tooltip is kept alive by its registration, and no test covers it | closed |
| T-11-07 | 11-03 | D | `Closed` handler changes the property | high | mitigate | `tool_tip_service.rs` 904-918: `superseded` is checked before and after the conversion, so the last change wins. `tool_tip.rs` 2416 | closed |
| T-11-08 | 11-03 | T | C host sets a wrong kind | low | mitigate | `props/src/property_system.rs` 278-285 refuses the kind. `capi/tests/capi.rs` 210 checks this with `Opacity` and `TabIndex`; no test tries a wrong kind on the tooltip property. The good path is 1209 and 1259 | closed |
| T-11-09 | 11-04 | D | handlers during the theme walk | high | mitigate | `el/src/popup_root.rs` 184-191 collects the popups first; `styling/src/framework_theming.rs` 241-246 walks that list. `el/tests/popup_theme.rs` 325 (close and open during the walk), 355 (close the popup that opens) | closed |
| T-11-10 | 11-04 | D | theme handler on the target | medium | mitigate | `flyout_base.rs` 1237 adds, 1256-1258 removes on close; `el/src/tool_tip.rs` 637, 648 for tooltips. `popup_theme.rs` 660 counts handlers after close, after a refused open and after the owner left, then checks weak references | closed |
| T-11-11 | 11-04 | I | high contrast in popups | medium | mitigate | `popup_root.rs` 197-202 and `framework_theming.rs` 244 force the refresh, because `Theme` does not carry contrast. `popup_theme.rs` 166, 188, 295; `cat/tests/popup_lifecycle.rs` 464-484, run by 500 and 507: all pixels equal those of a fresh popup, from and to `highcontrast` | closed |
| T-11-12 | 11-05 | D | `TextSubmitted` handler | high | mitigate | `el/src/dropdowns/combo_box.rs` 700-741 and 799-831 hold no borrow and read mode, items and text again after the event. `el/tests/combo_box_editable.rs` 584, 595, 613, 626 (items replaced), 652 (control removed), 671. A handler loop is separate (T-11-30) | closed |
| T-11-13 | 11-05 | T | values outside `Items` | medium | mitigate | `el/src/selectors/selector.rs` 469; its only callers are `combo_box.rs` 479 and 522. 655-666 checks the flag again when a queued request runs. `combo_box_editable.rs` 887 (ComboBox, ListView, ListBox) | closed |
| T-11-14 | 11-06 | R | rows marked ported | medium | mitigate | In the six files for `ContextRequested` 55 rows are ported and 1 says what it waits for. `ci.yml` 94 checks the tracker against the test log. The bodies of two were read (`el/tests/context_requested_rows.rs` 414, `context_requested_input.rs` 278). No row was compared with its upstream test | closed |
| T-11-15 | 11-07 | D | `DataContext` and `IsEnabled` handlers | high | mitigate | `props/src/inherited_properties.rs` 351-388: works on a snapshot of strong references, no borrow, skips what a later change has told (122). `el/src/event_manager.rs` 314-322 runs one pass over the queue. `el/tests/property_events.rs` 326, 342 (always toggles), 356, 775, 827, 860, 872 | closed |
| T-11-16 | 11-07 | D | cost of the raise on a large page | low | accept | Accepted by 11-07-PLAN. Without a handler the cost is one look at the handler list (`el/src/framework_element.rs`, `hears_data_context`) | closed (accepted) |
| T-11-17 | 11-08 | D | compiled build lacks a style | medium | mitigate | `xamlc/src/theme/created.rs` 40, 201, 224. `xamlc/tests/created_controls.rs` 225 compares the table with the sources, 238 shows that each row is needed. `xamlc/tests/theme_units.rs` 496, 523, 543; `cat/tests/compiled_popups.rs` 456, 507 | closed |
| T-11-18 | 11-08 | T | app tooltip overwritten | low | mitigate | `el/src/navigation/navigation_view_item.rs` 733-747 replaces only its own string (`Rc::ptr_eq`). `el/tests/navigation_tooltips.rs` 301, 415 | closed |
| T-11-19 | 11-09 | R | an exclusion hides a defect | medium | mitigate | The changed rows in `tracking/upstream-tests` name a concrete reason; the two Uno-only flyout rows name the own test that covers the rest (`tf/tests/flyout_pages.rs` 457, 532). `When_Button_ContextFlyout_XamlRoot`, which 11-09 left out for a real defect, is ported (319) since `d8aa3217` fixed the defect. Missing clause: 27 rows were read again and not run (11-09-SUMMARY) | closed |
| T-11-20 | 11-10 | D | handlers during an edit | high | mitigate | `el/src/text_editing/text_box.rs` 736, 829, 1848-1927; `password_box.rs` 469-490 holds no borrow over a raise. `el/tests/text_events.rs` 264, 283, 297 (password), 644 (text, focus or removal in each composition event) | closed |
| T-11-21 | 11-10 | I | password in arguments, logs, panics | medium | mitigate | `el/src/text_editing/text_event_args.rs` 13-15 holds one bool; `password_box.rs` 479-481 sets only that. The C callback gets only a handle and an event id (`capi/src/exports.rs` 1490). The product code of the phase adds no print and no log. `xamlc/tests/events.rs` 423 checks what a handler gets. No test asserts the Debug text. T-08-92 stays as it was | closed |
| T-11-22 | 11-11 | T | edit lost, doubled or invented | high | mitigate | `el/src/text_editing/number_box.rs` 676 and `combo_box.rs` 762 compare with the last committed text; the ComboBox notes it before the event (703). `el/tests/lost_edits.rs` 349, 435, 509 (NumberBox), 774, 821, 869 (ComboBox) | closed |
| T-11-23 | 11-11 | D | app code during `leave` | high | mitigate | `el/src/live_tree.rs` 285-365: strong stack and a new live check after each callout. `el/src/ui_element_collection.rs` 50, 60-68; `content_presenter.rs` 408-449; `content_root.rs` 424-430. `lost_edits.rs` 531, 600, 618, 649, 911, 1245, 1592, 1763, 1823, 1861. Missing: an ItemsRepeater whose `Layout` changes (T-11-29) | closed |
| T-11-24 | 11-11 | D | content root dropped at thread end | low | mitigate | `el/src/content_root.rs` 456-464 and 387 leave the tree only with a dispatcher and live thread-locals; older than the phase. `el/tests/loaded_order.rs` tests a root whose queue is gone. The plan names `lifetime.rs`, which has no such test, and none has an edit in the tree. Missing clause: `ContentRootState::drop` (69-77) closes a popup without a parent through `popup_root.rs` 290, with no such check, so an edit in it is committed there | closed |
| T-11-25 | 11-12 | D | peer without its presenter | medium | mitigate | `el/src/flyout_presenter_automation_peer.rs` 81-88 returns `ElementNotAvailable` when the flyout is closed or gone. `el/tests/automation_popups.rs` 187-200, 229, 338-360 | closed |
| T-11-26 | 11-13 | R | event scanner | medium | mitigate | `el/tests/event_inventory.rs` 463 runs over the model; the scanner has its own tests: 501 (raises), 527 and 555 (a mention or a subscription is no raise), 561 (mistakes in the list) | closed |
| T-11-27 | 11-13 | D | typed handler without a payload | medium | mitigate | `xamlc/tests/events.rs` 423 (compiled) and `xaml/tests/loader_events.rs` 411 (loader) compare a value from the arguments of each typed handler | closed |
| T-11-28 | 11-14 | R | requirement ticked without proof | medium | mitigate | 11-14-SUMMARY 97-103 names tests for each of the seven requirements, and those searched for exist (for example `xaml/tests/resources.rs` 378). Missing: the phase verification that the plan calls for. See open threats | closed by the second audit |
| T-11-SC | all 14 | T | Cargo installs | high | mitigate | `Cargo.lock`, every `.toml` file and `.github` are identical at `7ea3b6c1` and `181e11af`; 271 registry packages, as in phase 8 | closed |
| T-11-29 | added by the audit | D | ItemsRepeater, change of `Layout` | medium | mitigate | See new threats | closed by the second audit |
| T-11-30 | added by the audit | D | ComboBox that handlers open and close | low | mitigate | See new threats | closed by the second audit |
| T-11-31 | added by the audit | D | popup and flyout recursion | low | mitigate | See new threats | closed by the second audit |

## Open threats by severity

**Critical, high:** none.

**Medium**
- **T-11-28, requirements ticked before the verification.**
  - `.planning/REQUIREMENTS.md` marks TREE-03, TREE-08, RES-05, CTRL-01, CTRL-02, CTRL-04 and A11Y-02 as Complete. There is no `11-VERIFICATION.md`, and the file names no test for them.
  - The tests are named only in 11-14-SUMMARY. That the parity test failed on the old code is a claim of the same summary.
  - **Fix:** run the phase verification before the phase closes. If it confirms the seven requirements, this row closes.
- **T-11-29, ItemsRepeater:** below.

**Low:** T-11-30 and T-11-31, below.

## New threats (all added by the audit)

**T-11-29, medium: a handler that runs while an ItemsRepeater changes its `Layout` can panic** (by reading, not reproduced).
- **The borrow.** `el/src/repeater/flow_layout_algorithm.rs` 192-194 returns a mutable borrow of the element manager. Line 220 holds it over `clear_all_realized`. That recycles each element (`element_manager.rs` 180-197), which runs app code in `view_manager.rs` 577-608:
  - `ElementClearing` handlers. This was so before the phase.
  - `DataContextChanged` handlers, when the `DataContext` is cleared. New in this phase.
  - The commit of an edited NumberBox or ComboBox, when an element without an `ItemTemplate` is removed. New in this phase.
- **The gap.** The fixes `3867b5bc` and `c184a92b` guard the ways back in, but the guards look at `processing_change` or `is_layout_in_progress` (`items_repeater.rs` 494, 751, 760, 955). `on_layout_changed` (547-612) sets neither before it calls `uninitialize_for_context` at 570. It is the only caller of that function.
- **What a handler has to do.** While the app sets `Layout`, the handler sets `ItemsSource`, changes the bound collection, or runs a layout pass. The new layout then finds the old state in the context, because the state is cleared only later (584), and borrows the element manager again: "already borrowed".
- **Condition.** The old and the new layout must use the same kind of state, for example two `StackLayout` objects, or none (the default is a `StackLayout`) and a `StackLayout`. From `StackLayout` to `UniformGridLayout` the state does not match and nothing panics. A test needs the first pair. `LinedFlowLayout` moves its state out first and is not affected.
- **Effect.** The app ends. Over the C ABI `guard` turns the panic into an error (`capi/src/exports.rs` 128), but the nested call may leave `processing_change` set (704), and the repeater then ignores later changes. The `dist` profile aborts (`Cargo.toml` 80), so `guard` does not help there.
- **No test covers it.** `lost_edits.rs` 1763 starts every case with a change of `ItemsSource`, which has the guard.
- **Why medium.** Phase 8 rated handlers that re-enter a control medium when only some apps meet them (T-08-14, T-08-34) and high for the Click of every button (T-08-03). It rated a panic that needs faulty app code low (T-08-95); these handlers do nothing wrong, so this one is higher. But the case needs a layout of the same kind and a handler that changes the same repeater at that moment. It ends the app's own process; it corrupts and discloses nothing.
- **Fix:** add a busy flag that `on_layout_changed` sets around lines 569-582, let the four guards look at it too, and call `flush_deferred_changes` at the end. Do not reuse `processing_change`: `clear_element_impl` (1078-1095) would then unpin elements. Add the `Layout` cases to `lost_edits.rs` 1763. The lasting fix is to take the elements out of the manager before they are recycled, as `LinedFlowLayout` does (`lined_flow_layout.rs` 437-454). The same borrow is held in the measure pass, which the guards cover.

**T-11-30, low: two ComboBox handlers can hang the app** (by reading).
- `el/src/dropdowns/combo_box.rs` 995-1013 repeats until `IsDropDownOpen` stays as it was handled. A `DropDownClosed` handler that opens the list, together with a `DropDownOpened` handler that closes it, never ends. The loop is new in this phase; the code before it ignored the second change.
- One handler alone ends (`combo_box_editable.rs` 1151). It needs faulty app code, like T-08-95.
- **Fix:** stop after one reopen, as `Popup` does with `reopening` (`el/src/popup.rs` 531-549).

**T-11-31, low: popup and flyout handlers can recurse without a limit** (by reading).
- The limits `reopening` (`popup.rs` 538) and `showing_after_close` (`flyout_base.rs` 1281-1294) cover a reopen that is asked for while the child leaves. `Popup.Closed` is raised after that, when `closing` is false again (`popup.rs` 749-762), and `Flyout.Closed` too (`flyout_base.rs` 1271).
- So a `Closed` handler that opens, together with an `Opened` handler that closes, nests until the stack overflows. `11-REVIEW-FIX.md` 140 says that such handlers "end with it closed". That holds for the first case only. The tests `lost_edits.rs` 1190 and 1519 cover only that case.
- For `Popup` the order of events is the same at `7ea3b6c1`, so this is older than the phase.
- New in this phase: `hide_internal` (`flyout_base.rs` 1069-1100) hides child flyouts first, with no mark that it is running. Two flyouts that are each shown on an element of the other would call each other for ever. That state needs a cancelled `Closing` first.
- **Fix:** set the reopen mark for a change of `IsOpen` or a `ShowAt` that comes from `Closed` too, and add a mark for a running hide.

**Checked, no new threat:**
- **Password path.**
  - `PasswordChanging` carries no password, and no peer or C callback adds one.
  - The new payloads of `DataContextChanged`, `TextSubmitted` and the composition events derive Debug. The first two print app data in full, which belongs to T-08-92; none of them is used for a password.
- **IME input that a host sends to the wrong box.**
  - A PasswordBox ignores every composition call (`password_box.rs` 448-456, 1021-1032; `text_events.rs` 629).
  - A read-only TextBox refuses start, update and commit (`text_box.rs` 1852, 1886, 1903; `text_events.rs` 392, 409, 616).
- **Tooltips over the C ABI.**
  - The host passes handles and never a pointer; each handle is looked up (`exports.rs` 760-771). The raw address in the service is only a key and is never read (`tool_tip_service.rs` 145, 237).
  - The host can pass the owner itself or one of its ancestors as the tooltip. The property does not check that. An owner that has a parent gives an empty tooltip (`el/src/content_control.rs` 117-124 refuses it). A `ToolTip` that is its own tooltip is kept alive for good: a leak that the host makes for itself, named in T-11-06.
- **The internal property id `CHILD_DATA_CONTEXT`.** A host cannot subscribe to it: `uno_subscribe_property_changed` checks the id against the type (`exports.rs` 1021-1045).
- **Flyout peer.** Invoke works only while the flyout is open and goes through `Closing`. When a handler cancels the close, Invoke still reports success.
- **UIA `ShowContextMenu`.** It does not check that the element is enabled (`el/src/automation/framework_element_automation_peer.rs` 613-624), but only tests call it. Add the check when a provider calls it (compare T-08-32).
- **Loops.**
  - A handler that resizes the presenter is limited by T-11-01, and tooltips and sub-menus change only their offsets.
  - A handler that opens another popup does not extend the theme walk. A handler that always flips the theme, or that takes its own element out and puts it back in `DataContextChanged`, recurses. That is faulty app code, as in T-08-95.

## Accepted risks

| Risk ID | Threat | Rationale | Accepted by |
|---|---|---|---|
| R-11-1 | T-11-16 | Without a handler the cost is one look at the handler list | 11-07-PLAN |
| R-11-2 | T-11-35 | Uno behaves the same; the 800 ms and the tap range still apply | 11-17-PLAN |
| R-11-3 | T-11-37 | WinUI does the same; the bar shows only while the mouse is in use and there is something to scroll | 11-18-PLAN |

## Security Audit Trail

| Audit Date | Threats Total | Closed | Accepted | Open | Run By |
|------------|---------------|--------|----------|------|--------|
| 2026-12-27 | 32 | 27 | 1 | 4 (none high) | gsd-security-auditor on `181e11af`, by reading only |
| 2026-12-27 | 43 | 38 | 3 | 2 (both low) | gsd-security-auditor on `8cdb5064`, by reading only |

## Second audit

At `8cdb5064`, after 11-15 to 11-18. By reading only: no test was run by the auditor. Red results and golden comparisons are claims of the summaries. `input` = `X:/src/uno-rust/crates/uno-input`.

| ID | Cat. | Component | Severity | Disposition | Status | Evidence |
|---|---|---|---|---|---|---|
| T-11-28 | R | requirement ticked without proof | medium | mitigate | closed | The verification ran, and `b188626e` took back the ticks of CTRL-01 and CTRL-02 that it did not confirm. Reopens if they are ticked before a new verification |
| T-11-29 | D | ItemsRepeater, change of `Layout` | medium | mitigate | closed | `el/src/repeater/items_repeater.rs` 230, 235, 580, 635, 775-801, 984. `el/tests/lost_edits.rs` 2138, 2149, 2178. One case that the first audit counted as covered is not: T-11-40 |
| T-11-30 | D | ComboBox that handlers open and close | low | mitigate | closed | `el/src/dropdowns/combo_box.rs` 995, 1014-1019. `el/tests/combo_box_editable.rs` 1267, 1288 |
| T-11-31 | D | popup and flyout recursion | low | mitigate | closed | `el/src/popup.rs` 481, 543, 773-775; `el/src/flyout_base.rs` 955, 1079-1108, 1288-1298. `lost_edits.rs` 1229, 1636, 1677, 1713 |
| T-11-32 | D | corrected Grid sort | medium | mitigate | closed | `el/src/grid.rs` 642. `el/tests/panels_grid.rs` 3366-3413; `tf/tests/flyout_mouse.rs` 169, 200, 224 |
| T-11-33 | D | NavigationView template without the parts | medium | mitigate | closed | `el/src/navigation/navigation_view.rs` 653, 2132, 2224. `el/tests/navigation_view.rs` 1134 |
| T-11-34 | D | handler changes the template or pane during the layout | low | mitigate | closed | `navigation_view.rs` 2378 holds no borrow over a write. No test has a handler that does this |
| T-11-35 | T | hold at any pressure | low | accept | closed (accepted) | `dev/05-03-gesture-recognition-follows-uno.md`. `input/tests/gesture_recognizer.rs` 274 |
| T-11-36 | D | hide delay, storyboard outlives the ScrollViewer | medium | mitigate | closed | No timer; `el/src/scrolling/scroll_viewer.rs` 322. `tf/tests/scroll_indicators.rs` 406, 414, 420, 432 |
| T-11-37 | D | bar takes a click beside the edge | low | accept | closed (accepted) | `scroll_viewer.rs` 410. `scroll_indicators.rs` 364 |
| T-11-38 | T | queued event taken for a generated one | low | mitigate | closed | `el/src/input_manager.rs` 163, 309. `el/tests/scroll_viewer.rs` 1674, 1685 |
| T-11-39 | D | ToolTip, AppBar and CommandBar, NavigationView pane, `Flyout.Opening` | low | mitigate (deferred) | **open (non-blocking)** | See below |
| T-11-40 | D | ItemsRepeater, first `ItemTemplate` set during a measure pass | low | mitigate | **open (non-blocking)** | See below |
| T-11-41 | T, D | string converter behind `{ThemeResource}` | low | mitigate | closed | `styling/src/theme_resource.rs` 229-254: the converter `{StaticResource}` uses; a failure is recorded. `styling/tests/theme_resource.rs` 556; `tf/tests/theme_resource_strings.rs` |
| T-11-42 | D | pointer handlers of ScrollViewer | low | mitigate | closed | `scroll_viewer.rs` 348-453: no borrow over a state change. `scroll_indicators.rs` 268, 303, 345, 432 |
| T-11-SC | T | Cargo installs (11-15 to 11-18) | high | mitigate | closed | `Cargo.lock` and every `.toml` are as at `7ea3b6c1` |

**T-11-39.** App handlers that open and close a control in turn nest until the stack overflows. A probe of 11-17 showed it for ToolTip and AppBar/CommandBar (`el/src/tool_tip.rs` 379-390, `el/src/commands/app_bar.rs` 487). By reading only: `PaneOpening`/`PaneClosing` of NavigationView (`navigation_view.rs` 1761-1779, 2458), and a `Flyout.Opening` handler that calls `ShowAt` on its own flyout (`flyout_base.rs` 1052). Low, as T-11-30: it needs handlers that work against each other, and ends only the app's own process. Fix: one reopen for each outer change, as in `Popup`. SplitView, Expander and ContentDialog were not traced.

**T-11-40.** By reading only. `on_item_template_changed` (`items_repeater.rs` 641) refuses a change during layout only when there was a template before, which is WinUI's rule (`ItemsRepeater.cpp` 594). A handler of `ElementPrepared` that sets the first template then borrows the element manager (`flow_layout_algorithm.rs` 377) while the measure pass holds it (567), and the process ends. Older than the phase. Low: much rarer than a change of the source. Fix: defer the change while the layout runs, or do not hold the borrow while app code runs.

**Flags that could stay set.** No early return leaves one set. A panic in an `extern "C"` handler ends the process. Only a panic in a plain Rust hook, such as a custom layout, can unwind to `guard` (`capi/src/exports.rs` 128) and leave the control ignoring later changes; the `dist` profile aborts.

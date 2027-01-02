---
phase: "28"
slug: "app-faults-that-end-or-hang-the-app"
status: secured
# Only open threats at or above the blocking severity count here.
threats_open: 0
asvs_level: 1
block_on: high
created: "2027-01-02"
---

# Phase 28 — Security

> App faults that end or hang the app

**SECURED at the high threshold.** Of 46 distinct threats, 44 have verified mitigations after the follow-up at `f71f90ed`. One was accepted in the plan. T-28-36 remains open at medium severity for stack headroom and event cost. No high or critical threat remains open.

**Phase verification is still incomplete.** Eleven Windows screen checks failed and the blocking owner checkpoint is pending. This audit records no owner approval.

## Scope and method

- The register was authored at plan time. The ten `28-01-PLAN.md` through `28-10-PLAN.md` threat models contain 55 rows. T-28-SC repeats ten times. The plan column gives the plan number and original line. The ten corresponding summaries supplied the test inventory, deviations and flags.
- Source and test lines refer to `37227b19` compared with `d0e03073`. The later planning update at `bcc826ea` records the mixed-scroll rerun and changes no implementation or tests.
- ASVS level 1 checks the presence of the specified controls. I inspected source, test assertions, generated package exports and existing logs. I ran no builds, tests or desktop actions. A summary alone does not establish a mitigation. The review covers the registered threats only.
- Paths are relative to the repository. `E` means `crates/uno-element/src`, `ET` means `crates/uno-element/tests`, `P` means `crates/uno-props/src`, `PT` means `crates/uno-props/tests`, `G` means `crates/uno-gfx-skia`, `C` means `crates/uno-composition` and `ABI` means `crates/uno-capi`. `H` is `P/handler_nesting.rs`, `LM` is `E/layout_manager.rs` and `AF` is `ET/app_faults.rs`. Phase documents are in this directory. Log names beginning with `28-10-` are local to `target/`.

## Trust Boundaries

| Boundary | Description | Data crossing |
|---|---|---|
| App to framework | An event, property hook or direct callback may restart itself, edit a control or remove an event payload | Callbacks, indices, property values, queued edits |
| Framework to app | Recovery reports can invoke the app again | Type and member names, fixed explanations |
| App to layout and drawing | Numbers can come from bindings, animations or custom panels | Dimensions, spans, dash patterns, effect parameters |
| Rust to Skia and C callers | Native code consumes buffers and calls registered handlers | Byte counts, statuses, handles, UTF-8 messages |
| Page to Wasm | A diagnostic page requests a nesting trial on a partly occupied stack | Export names and trial selector |
| Owner to repository | Later verification depends on the origin and contents of manual results | Observation, date, device description and commit |
| Build to dependencies | Scripts and manifests determine what the phase installs | Package declarations and lockfiles |

## Threat Register

D denotes denial of service, T tampering, I information disclosure and R repudiation.

| ID | Plan | Cat. | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|---|
| T-28-01 | 28-01:288 | D | Recursive handlers | medium | mitigate | `P/events.rs:350` and `P/property_system.rs:1063,1091,1125` call `enter`. `H:32-41,222-245` checks levels and stack bytes. `AF:49,74-81,153,331` exercises a 1 MiB stack and a deep measure. | closed |
| T-28-02 | 28-01:289 | D | Branching handler chains | medium | mitigate | `H:48,154-182` refuses active app callbacks and caps calls after a stop at 10,000. `PT/handler_nesting.rs:317-352` covers double writes and twelve handlers. | closed |
| T-28-03 | 28-01:290 | D | Recursive reports | medium | mitigate | `H:187-191,257-269,316-337` keeps one pending cause and suppresses re-reporting during delivery. `PT/handler_nesting.rs:441-465` and `AF:286` exercise both paths. | closed |
| T-28-04 | 28-01:291 | T | Partial control state | medium | mitigate | `P/property_system.rs:1059-1136` guards callbacks, falls back to the built-in hook and retains framework observers. `H:165-169` applies the hard bounds. `AF:253-285,467-498` compares binding results. `ABI/tests/app_faults.rs:319-349` counts built-in changes. | closed |
| T-28-05 | 28-01:292 | I | Report text | low | mitigate | `H:52-63,341-371` formats metadata names or numeric IDs and static text. No property value enters this formatter. `AF:127-138` checks the reported cause. | closed |
| T-28-06 | 28-01:293 | D | False stops | medium | mitigate | `AF:416-462` checks 100 bindings and 40 controls. The ordinary debug and release logs have zero stop messages. See T-28-36 for the separate headroom requirement and the audit trail for exclusions. | closed |
| T-28-07 | 28-02:240 | D | Tiny dash walk | medium | mitigate | `G/src/skia_geometry_factory.rs:446-505,667-704` bounds path operations, detects a stationary round and debits a shared two-million-step budget after the first two rounds. `G/tests/dashes.rs:43-91,215-239,285-300` uses timeouts. | closed |
| T-28-08 | 28-02:241 | D | Nonfinite dashes | medium | mitigate | `G/src/skia_geometry_factory.rs:194-240` checks every interval and the offset before constructing a dash effect. `G/tests/dashes.rs:92` compares the solid fallback. | closed |
| T-28-09 | 28-02:242 | T | Short Skia uniforms | high | mitigate | `G/src/skia_effect_filter.rs:601-604` writes four bytes per f32. Lines 549-561 compare the byte length with Skia, release the effect and return null on mismatch before copying or making the filter. Tests at 830 and 882 passed in `28-10-test.log:6004,6011`. | closed |
| T-28-10 | 28-02:243 | D | Dead brush users | medium | mitigate | `C/src/composition_object.rs:128-147` prunes weak references during registration. `C/tests/dependents.rs:13,32-110` cycles through 10,000 users. `28-10-test.log:932` records the pass. | closed |
| T-28-11 | 28-02:244 | T | Premature unregister | medium | mitigate | `C/src/composition_shape.rs:752,783` passes the other brush slot to `C/src/composition_object.rs:153-163` for an identity check. `C/tests/dependents.rs:201-254` covers the last release. | closed |
| T-28-34 | 28-03:289 | D | Lost control listeners | medium | mitigate | `P/events.rs:265-278` separates registration paths. `E/commands/app_bar.rs:359,373` and `E/layout_controls/split_view.rs:502-504` use framework registration via `E/event_manager.rs:152` where applicable. See `28-03-SUMMARY.md:200-438` and `AF:551-617`. | closed |
| T-28-35 | 28-03:290 | D | Public app registrations | low | mitigate | `E/event_manager.rs:160-177` and `P/events.rs:265` use the app path. `H:165-169` enforces hard limits for both kinds. `ET/listener_doors.rs:146-209` checks named calls and public functions. This source inventory cannot resolve arbitrary macros or function pointers. | closed |
| T-28-36 | 28-03:291 | D | Guard headroom and cost | medium | mitigate | `28-03-PLAN.md:56-57,237-243` sets both targets. `28-10-guard-debug.log:1259-1267` and `28-10-guard-release.log:1276-1284` exceed the half-limit target for bindings. `28-03-SUMMARY.md:125-137,177-178` reports 11% event overhead. | open |
| T-28-12 | 28-04:261 | D | Repeater reentry | medium | mitigate | `E/repeater/items_repeater.rs:543-556,834-836,944-973` queues changes while busy and applies them outside the accessor. `ET/handler_borrows.rs:251-415,738-806` exercises edits in four layouts. | closed |
| T-28-13 | 28-04:262 | D | Changes on every pass | medium | mitigate | `E/repeater/items_repeater.rs:883-938,1101,1177-1184,1267-1274` holds work after 30 changing passes, reports once and schedules later application before the 60-iteration shortcut can dominate. `ET/handler_borrows.rs:452-617` checks rendering, clicks and continued progress. | closed |
| T-28-14 | 28-04:263 | D | Missing payloads | medium | mitigate | `E/focus_manager.rs:970-990,1008-1009` preserves the target. `E/navigation/navigation_view.rs:1792,1822` checks the optional payload. `E/virtualization/modern_collection_base_panel_container_content_changing.rs:160,209` skips the missing phase. `ET/handler_borrows.rs:824-943` tests removal. | closed |
| T-28-15 | 28-04:264 | T | Stale item positions | medium | mitigate | `E/repeater/element_manager.rs:118-138` recomputes the realized index. `E/repeater/items_repeater.rs:847-879` keeps the item count from the start of the pass, maps through queued edits and checks current bounds. This differs from rereading the count on every call. `ET/handler_borrows.rs:676-702,738-806` compares displayed items with the source. | closed |
| T-28-16 | 28-04:265 | D | Accessor borrow regression | low | mitigate | `P/dependency_object.rs:75-106,248-268` tracks active accessors. `H:229-230,248-254,418-433` checks each debug entry and tests the expected panic. `28-10-test.log:6829` passed. | closed |
| T-28-37 | 28-05:295 | D | Layout cycle starvation | medium | mitigate | `LM:526-543,603-662` retries with framework listeners, closes the pass if needed and reports the cycle once before returning success. `ET/layout_limits.rs:335-384,418-480,545-621` and `ET/host_driver.rs:205` cover events, ActualWidth, panels, drawing and input. | closed |
| T-28-38 | 28-05:296 | D | Endless SizeChanged batches | medium | mitigate | `LM:404-426,629` charges each further batch against remaining rounds. `ET/layout_limits.rs:384` arranges in a handler. `28-10-test.log:3437` passed. | closed |
| T-28-45 | 28-05:297 | D | Multiplying arrange loops | medium | mitigate | `LM:244-262,587-588` and `E/ui_element.rs:706-721,749-757` restrict subsequent calls to one turn during the pass. `ET/layout_limits.rs:409-458,608-615` counts calls under five ancestors. This rule is scoped to a running layout pass. | closed |
| T-28-39 | 28-05:298 | D | Deep layout tree | medium | mitigate | `LM:66,217-232,686` checks 250 levels and stack bytes. `E/ui_element.rs:725-747` clears stale slots iteratively. `ET/layout_limits.rs:855,914-941,979-998` tests 1,000 levels on 1 MiB. | closed |
| T-28-40 | 28-05:299 | T | Final size and viewport delivery | medium | mitigate | `LM:282-286,408-413,530-534,654-661` retains pending batches across recovery rounds and delivers framework events before cleanup. `P/events.rs:389` filters the snapshot. `ET/layout_limits.rs:806` and `28-10-test.log:3405` cover the adjacent repeater. | closed |
| T-28-41 | 28-05:300 | D | Invalid layout sizes | medium | mitigate | `E/ui_element.rs:459,577-581,1859-1873` replaces NaN during measure and nonfinite arrange inputs before comparisons. `ET/layout.rs:657-695,728` checks zero equivalence and a settled second frame. | closed |
| T-28-17 | 28-06:242 | D | Invalid property numbers | medium | mitigate | `P/property_system.rs:332-443,670-672,686-688,924-926` applies property-specific checks to ordinary and animated writes. `PT/number_checks.rs:149-247,293` tests boundary values and unchanged state. | closed |
| T-28-18 | 28-06:243 | D | Wrap grid allocation and work | medium | mitigate | `E/variable_sized_wrap_grid.rs:348-370` saturates span sums. `E/variable_sized_wrap_grid_occupancy_map.rs:21-23,65,122-136,307-325,336-344` sizes the flat map with a 2²²-cell budget and bounds the searched row and filled columns. Column clipping follows the row search. `ET/panels_vswg.rs:605-615,651-701` checks huge spans, memory and time. | closed |
| T-28-19 | 28-06:244 | D | Animation tick interruption | low | mitigate | `P/property_system.rs:917-945` rejects before storage. `crates/uno-anim/src/animation.rs:685` and `crates/uno-anim/src/key_frame_collection.rs:383` let the tick continue. See `crates/uno-anim/tests/key_frames.rs:1182-1220` and `tracking/deviations/28-06-animated-values-that-are-refused.md:4-7`. | closed |
| T-28-20 | 28-06:245 | T | Valid framework values rejected | medium | mitigate | `P/property_system.rs:347-443` preserves property-specific exceptions. `PT/number_checks.rs:248-292` tests unlisted and app properties. `28-10-test.log:123-155,6932,7343` covers catalog, numbers and theme code. `28-06-SUMMARY.md:100,126-134,168-169` records combined checks instead of staged runs. Windows screen checks remain separate. | closed |
| T-28-21 | 28-07:264 | D | Unbounded Loaded work | medium | mitigate | `E/event_manager.rs:398-424,435-467` limits rounds, reschedules work and checks ancestry in slow mode. `ET/handler_loops.rs:251-283,333-351,391-421,458-510` checks input between passes, branching and deep nesting. | closed |
| T-28-22 | 28-07:265 | D | Selection, collection and x:Bind loops | medium | mitigate | `H:45`, `E/observable_vector.rs:118-139,341-351`, `E/selectors/selector.rs:673-706` and `crates/uno-xamlc/src/bind/bindable.rs:473-488` bound rounds and report the stop. See `ET/handler_loops.rs:663,744,919,970` and `crates/uno-xamlc/tests/xbind.rs:1886-1940,1980`. Reports are per outer call. | closed |
| T-28-23 | 28-07:266 | T | Final selection and list contents | medium | mitigate | Selection revalidation is covered by `ET/handler_loops.rs`. The follow-up checks the mirrored Items collection, its realized containers and an indexer through both public subscription paths. See the follow-up below. | closed |
| T-28-24 | 28-07:267 | T | Lost Loaded event | medium | mitigate | `E/event_manager.rs:399-424,435-447` breaks before taking the next entry and reschedules remaining work. `ET/handler_loops.rs:208-218,251-282,490` checks uniqueness, delivery and reentry higher in the tree. The depth exception is explicit in `28-CONTEXT.md:26-27`. | closed |
| T-28-25 | 28-08:223 | T | Unwind across C | high | mitigate | `H:165-175,232-244` returns refusal. `ABI/src/exports.rs:130-134,209-215,615-618,682-685,1040,1510` and `ABI/src/host_contract.rs:781-786` retain panic guards at the exercised boundaries. `ABI/tests/app_faults.rs:43-58,206-232,253-358` checks statuses and reuse. All four cases passed in `28-10-test.log:763-782`. | closed |
| T-28-26 | 28-08:224 | D | Growth across frames | medium | mitigate | `LM:217-232` and `E/event_manager.rs:422,466-467` combine layout and Loaded limits. `E/hit_test.rs:298-352` uses an explicit walk and `P/dependency_object.rs:450-453` finds inherited drains. `ET/nested_loaded.rs:45,64,205-215,244-293` covers 100 frames on 1 MiB, clicks and teardown. | closed |
| T-28-27 | 28-08:225 | T | Incomplete control recovery | medium | mitigate | `AF:139-188,794-822,861-907,1059-1109` verifies another normal operation, popup counts and scroll recovery. `crates/uno-theme-fluent/tests/app_faults.rs:106-154,174` exercises templated controls. See the corrected release evidence below. | closed |
| T-28-28 | 28-08:226 | I | C report text | low | mitigate | `H:341-371` supplies member names and fixed wording. `ABI/src/foreign_class.rs:472-481` sends message bytes with length. `ABI/tests/app_faults.rs:132-135,215-225` decodes exactly that range as UTF-8 and checks the reported name. | closed |
| T-28-29 | 28-08:227 | D | Self-recursing app overrides | low | accept | `28-08-SUMMARY.md:137` explicitly scopes these out of D-01. See Accepted risks for the plan disposition and missing owner decision. | accepted by plan |
| T-28-42 | 28-09:247 | D | Direct callbacks bypass the guard | medium | mitigate | `28-09-SUMMARY.md:64-91` inventories callbacks. All files named by `28-09-PLAN.md:150,185` have `handler_nesting::enter`. See the direct call evidence below and `ET/direct_handlers.rs:95-484`. | closed |
| T-28-43 | 28-09:248 | T | Framework data listeners skipped | medium | mitigate | `H:165-169,232-239` distinguishes app calls from framework calls. `E/repeater/items_source_view.rs:370`, `E/virtualization/item_container_generator.rs:468` and `crates/uno-binding/src/property_path_listener.rs:302` retain framework delivery. `ET/direct_handlers.rs:129,337-364,386-411` checks items, quiet delivery and target equality. The T-28-23 follow-up covers Reset ordering. | closed |
| T-28-44 | 28-09:249 | D | Borrow across direct calls | medium | mitigate | Direct calls use `H:229-230,248-254`. The debug accessor assertion runs before dispatch. `H:418-433` is the negative test and `28-10-test.log:6829` records its expected panic. | closed |
| T-28-30 | 28-10:255 | D | Browser stack | medium | mitigate | `apps/catalog/src/browser.rs:819-860` checks one stop and reuse. `tools/wasm/scenarios/measure.mjs:1392-1441` measures headroom. Both pairs recovered at 50% and 75% estimated JS depth with 250 handler levels in `28-10-final-nesting.log:2-22`. Chrome only. | closed |
| T-28-31 | 28-10:256 | I | Public diagnostic export | medium | mitigate | `apps/catalog/src/browser.rs:789-790,819` gates the module. `tools/wasm/build.ps1:329,748,761,770` restricts exports and rejects diagnostic glue in Release. `tools/wasm/test.mjs:483,530` checks the build marker. `28-10-link.log:17,34` passed. The package comparison below checks the specific export. | closed |
| T-28-32 | 28-10:257 | R | Attributing observations to the owner | medium | mitigate | `28-10-PLAN.md:217-236` establishes a blocking human gate. `28-OWNER-CHECKS.md:52-61` reserves answers for the owner, allows “not done” and leaves all four rows unfilled. The safeguard is present. The checkpoint remains open. | closed |
| T-28-33 | 28-10:258 | I | Identifying details in notes | low | mitigate | `28-10-PLAN.md:88,258` excludes names, machine names and user paths. Browser notes in `28-10-SUMMARY.md:38-42` at `bcc826ea` use system and browser versions and build identifiers. `28-OWNER-CHECKS.md:54-61` has no identifying results. Check any future device descriptions before publication. | closed |
| T-28-SC | 28-01 to 28-10 | T | Package installation | high | mitigate | `git diff d0e03073 37227b19` shows no manifest or lockfile changes, including `Cargo.lock`, and no added package installation commands. `tools/wasm/build.ps1:329` adds an export. `tools/wasm/scenarios/measure.mjs:1417-1455` uses the existing runner. | closed |

## Open threats

No open threat meets the high blocking threshold. The two medium threats below remain outside `threats_open`.

### T-28-23 — Final collection state

`E/observable_vector.rs:373-399` removes observers that enqueue a change while receiving Reset from subsequent rounds of notification. A list can act as one of those writers when an observer of its own Items edits the source again. The list can then miss the last source change when the queue is cleared. This is the case identified in `28-07-SUMMARY.md:168` and `tracking/deviations/28-07-loops-of-handlers-end.md:13`. The passing test in `28-10-test.log:2755` covers observers on the source. It leaves this case unverified.

**Closed at `f71f90ed`.** The original test through ItemCollection and the additional test through BindingSource both reproduced the missing final change. The list retained edit 250 while the source held edit 251. `8ec7d5e7` and `f71f90ed` separate app observers from framework callbacks. `check_items_observer` in `ET/handler_loops.rs` checks the displayed containers, the repeater, an indexer and the next independent edit. See `target/28-23-red.log`, `target/28-recovery-red.log` and `target/28-recovery-indexer.log`. The latter passed all 100 focused debug tests.

## Open threats

### T-28-36 — Headroom and cost

The 100-binding case reached 200 levels and 560,480 bytes in debug and 200 levels and 333,456 bytes in release. Both exceed half even of the framework limits of 300 levels and 655,360 bytes (`H:32-41`). The separate 40-control case stayed below half. `AF:428-437` checks whether the binding chain fits a 1 MiB stack with reserve. That assertion passed.

The benchmark in `crates/uno-props/examples/handler_cost.rs:46-60` is present. `28-03-SUMMARY.md:125-137,177-178` records a median of 68.0 ns per event against 61.3 ns before the guard, about 11% above baseline. The plan allows 10%. No fresh benchmark was run for this audit. The summary records the orchestrator's decision to proceed with a different rule for framework listeners. The original register still requires half-limit headroom. Closing this item requires evidence meeting those targets or an explicit decision revising them.

## Accepted risks

| ID | Severity | Risk | Reason | Accepted by |
|---|---|---|---|---|
| T-28-29 | low | An app override that calls itself can still exhaust its stack. | D-01 covers handlers. `28-08-PLAN.md:227` and `28-08-SUMMARY.md:137` name self-recursing overrides as outside that scope. Layout has its own depth guard. | The plan specifies `accept`. No owner decision is recorded for this risk. |

The audit accepts no risk on the owner's behalf. The documented D-06 ancestry exception in `28-CONTEXT.md:27` does not decide the separate 2,500-change limit in `28-OWNER-CHECKS.md:63-65`.

## Direct call evidence

For T-28-42 through T-28-44, the following calls enter the shared guard. The registration inventory is in `28-09-SUMMARY.md:64-91`.

| Call group | Source lines |
|---|---|
| Repeater and collections | `E/repeater/items_source_view.rs:370`, `E/repeater/layout.rs:406,424`, `E/repeater/selection_model.rs:165,211,248`, `E/virtualization/item_container_generator.rs:468`, `E/virtualization/modern_collection_base_panel_container_content_changing.rs:292` |
| Commands, focus, completion and roots | `E/button.rs:348,364`, `E/access_key_manager.rs:165`, `E/focus_manager.rs:1059`, `E/focus_async_operation.rs:121`, `E/dialogs/content_dialog.rs:430`, `E/xaml_root.rs:185` |
| Theme, binding, images and application events | `P/theming.rs:319`, `crates/uno-binding/src/property_path_listener.rs:302`, `crates/uno-imaging/src/bitmap_image.rs:1058,1090`, `crates/uno-imaging/src/image_source.rs:591,771`, `crates/uno-appmodel/src/lib.rs:116`, `crates/uno-xamlc/src/bind/bindable.rs:269` |
| Automation and manipulation | `E/automation/automation_event_sink.rs:125,146,166,181,197`, `E/direct_manipulation.rs:883,899,937,976,1177,1189` |

`28-10-test.log:2044,2060,2073` records quiet framework transfer and both reentrant scale paths. The debug assertion covers tracked DependencyObject accessors. This audit makes no claim about every possible borrow in app code.

## Threat flags and verification limits

- The only explicit summary flag, `28-02-SUMMARY.md:247-251`, maps to T-28-07. No unregistered flags were found. The uniform check in T-28-09 does not restore support for the four legacy effects described in `28-02-SUMMARY.md:256`.
- The public link scenario checks the diagnostic build marker. The specific `_uno_diag_nesting` export appears in `target/wasm/diagnostic/manifest.json:75` and the diagnostic glue. It is absent from `target/wasm/release/manifest.json:8-43` and the release glue. Build IDs at line 4 of each manifest match `28-10-final-nesting.log:1` and `28-10-link.log:2`.
- **Windows remains open.** All three full runs below exited 101. The separate `surface_loss_win32` harness failed the same eleven scenarios with zero of 100 sampled points readable. A readable desktop rerun is still needed. The local runs also excluded synthetic touch and pen injection. No unfiltered CI or other operating system was verified here.
- **The human gate remains open.** Only the owner can supply the four observations, including a possible “not done” for Chrome. Automated runs do not establish appearance, typing, window movement or a normal manual close. The revised checklist compares against `f71f90ed` and expects an empty diff for the implementation (`28-OWNER-CHECKS.md:3-15`). The owner also has an outstanding decision on finite batches above 2,500 answered changes.

## Security Audit Trail

| Audit date | Source | Threats total | Closed | Accepted by plan | Open | Blocking | Run by |
|---|---|---|---|---|---|---|---|
| 2027-01-02 | `d0e03073` to `37227b19` | 46 | 43 | 1 | 2 medium | 0 | gsd-security-auditor |
| 2027-01-02 | T-28-23 follow-up through `f71f90ed` | 46 | 44 | 1 | 1 medium | 0 | Phase 28 integration |

All results below come from existing logs. The first three runs predate the test-only correction. Counts in those rows are Rust harness totals and exclude the separate Windows harness.

| Evidence | Observed result |
|---|---|
| `28-10-test.log:273-335,9331-9332` | Workspace debug had 6,903 passes, one ignored and one filtered. The Windows harness had eleven failures. |
| `28-10-guard-debug.log:289-351,9237-9238` | Ordinary debug had 6,788 passes, 116 filtered and zero guard messages. The Windows harness had eleven failures. |
| `28-10-guard-release.log:313-375,9249-9250` | Ordinary release had 6,785 passes, 116 filtered and zero guard messages. The Windows harness had eleven failures. |
| `28-10-release-focused.log:491,520` and `AF:1038-1109` | The initial mixed-scroll test counted returning confirmations together with nested reversals. `37227b19` separates the counters and checks their relationship, depth and recovery. No production limit changed. |
| `28-10-recheck-release-focused.log:1-1402`, especially lines 527 and 534 | All 719 focused release tests passed, with zero failed, ignored or filtered. Mixed scroll passed. |
| `28-10-recheck-release-standalone.log:197-209` and `28-10-recheck-release-workspace.log:211-252` | The element suite passed 25 of 25 in both contexts. The mixed-scroll release failure is resolved. |
| `28-10-recheck-build.log:1` and `28-10-recheck-clippy.log:1-2` | The recorded build and Clippy rechecks finished successfully. |

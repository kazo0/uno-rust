---
phase: "13"
slug: "touch-and-scrolling"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2027-01-01"
---

# Phase 13 — Security

> Threat register, accepted risks and audit trail for touch and scrolling.

The gsd-security-auditor wrote this register on 2027-01-01. It holds 34 threats: 29 closed (one of them by transfer to phase 28), 1 accepted by its plan, 1 pending and 3 open. None is open at the blocking severity (high). Open are T-13-31 (medium, a finger whose end never arrives), T-13-32 (low, the firewall rule that stays) and T-13-33 (low, needs a real finger on Windows). Pending is T-13-27 (medium, the owner's check).

**After the audit** (2027-01-01): the commit in 13-OWNER-CHECKS.md is corrected, T-13-31 and T-13-32 are closed, and T-13-33 waits for the owner like T-13-27. The sections below describe the state at the audit.

## Scope and method

- The register covers all ten plans: T-13-01 to T-13-30, and T-13-SC, which repeats in every plan. The audit added T-13-31 to T-13-33.
- The audit read the worktree at `c84cb653`. The base of the phase is `6f9894a0` (`main`).
- **Checked by reading only.** The audit ran no build and no test and did not start the server, because other work used the PC. A named test exists and checks the named thing; that it passes is a claim of the summaries. No log of CI was read. A claim in a summary or in 13-REVIEW-FIX.md was not taken as evidence.
- A row is closed when the threat is stopped at the right place; the evidence names any missing clause.
- No summary has a part "Threats" or `## Threat Flags`. New surface without a threat ID is listed below.

**Paths:** `el` = `crates/uno-element`, `inp` = `crates/uno-input`, `w32` = `crates/uno-host-win32/src`, `dm.rs` = `el/src/direct_manipulation.rs`, `managed.rs` = `el/src/scrolling/scroll_content_presenter_managed.rs`, `sv.rs` = `el/src/scrolling/scroll_viewer.rs`, `snap.rs` = `el/src/scrolling/scroll_viewer_snap_points.rs`, `chaining.rs` = `el/src/scrolling/scroll_viewer_scroll_chaining.rs`, `ovp.rs` = `el/src/virtualization/oriented_virtualizing_panel.rs`, `serve-lan.mjs` and `build.ps1` are in `tools/wasm`. Tests are in `el/tests`, if no other place is given: `vsp` = `virtualizing_stack_panel.rs`, `snap_zoom` = `scroll_viewer_snap_zoom.rs`. All are relative to the repository.

## Trust Boundaries

| Boundary | Description | Data crossing |
|---|---|---|
| Host to core | The system or a web page gives ids, positions, times and the order of down, move, up and cancel; they can be incomplete | Input events |
| App to core | The app chooses item sizes, zoom limits and snap points, and calls the scroll functions with its own numbers | Numbers |
| Core to app | Handlers of the app run while a gesture or the presenter changes | Events |
| Person to app | A click can start something that cannot be taken back | Touch |
| Local network to the PC | While the check runs, a server on the PC answers devices of the network | Files of one package |
| Repository to public | What is committed, or is in the normal build, can be read by everybody | Code, addresses, names |
| Person to record | Later work relies on the record | Results, decisions |

## Threat Register

Category: S spoofing, T tampering, R repudiation, I information disclosure, D denial of service.

| ID | Plan | Cat. | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|---|
| T-13-01 | 13-01 | D | upward loop of `translate_vertical_pixel_delta_to_offset` | high | mitigate | `ovp.rs` 1229: a distance that is not finite returns at once, 1240: the loop ends at item 0; 1287 and 1298 are the horizontal twins. `limit_pixel_delta` (1176) gives only a distance that there is room for; `managed.rs` 593, 596 call it. Tests in `ovp.rs` 2534 (NaN, infinity), 2545 (1e300), 2554; `vsp` 1221 | closed |
| T-13-02 | 13-01 | D | items of height zero in `limit_pixel_delta` | medium | mitigate | `ovp.rs` 1197, 1204: both walks end at the first or last item. `vsp` 1123, 1132. Missing clause: for items that are not realized each step adds up the realized ones again (1106, 1155), so the cost is the product of both numbers. It is bounded; only very many items without a height would show it | closed |
| T-13-03 | 13-01 | T | offset outside its range between two layouts | low | mitigate | `ovp.rs` 554 and `managed.rs` 443-451 use the last requested offset; the measure limits it again. `vsp` 888, 1007 | closed |
| T-13-04 | 13-02 | T | Click after sliding off | medium | mitigate | `el/src/button.rs` 564-582: `IsPressed` follows the pointer. `button.rs` (tests) 508-538 (three devices), 653, 688; `buttons.rs` 1488 (six controls with three devices each), 1603-1638 (items) | closed |
| T-13-05 | 13-02 | T | second pointer over a held button | low | accept | The reason holds: `ButtonBase::OnPointerMoved` in WinUI's `ButtonBase_Partial.cpp` compares no pointer either | closed (accepted) |
| T-13-06 | 13-03 | D | fling that never ends | medium | mitigate | `managed.rs` 1265-1306: an axis runs only while its time lasts (1275). `vsp` 1425 checks that no frame callback stays; 1682, 1731, 1787 | closed |
| T-13-07 | 13-03 | D | endless or very large speed | medium | mitigate | `managed.rs` 1186-1191 starts nothing. `el/src/scrolling/scroll_fling_simulation.rs` 57 limits the first speed, test 153. Each step goes through `scroll_axis_by_pixels` (592). Test in `managed.rs` 1820; `vsp` 1425 | closed |
| T-13-08 | 13-03 | T | distance used twice in nested ScrollViewers | low | mitigate | `managed.rs` 580-588 returns the used pixels; `chaining.rs` 143 takes them off. A number that is not finite is refused (114). `vsp` 1645, 1989, 2049 | closed |
| T-13-09 | 13-04 | D | two fingers on one point | high | mitigate | There is no `safe_scale`; it is `has_scale` with `SMALLEST_DISTANCE` in `inp/src/manipulation.rs` 870, and 927 against a scale of zero. `inp/src/inertia_processor.rs` 370 does the same for the coast. A second guard is in `managed.rs` 630. `inp/tests/manipulation.rs` 2045 and following; `snap_zoom` 1754 | closed |
| T-13-10 | 13-04 | D | ids that stay after a cancel | medium | mitigate | `dm.rs` 769-774, 806-829, 1388-1414; 1237-1242: a press without an earlier release cancels the old finger. `direct_manipulation.rs` (tests) 1151 (each order), 1188, 1214; `scroll_viewer.rs` (tests) 2774, 2805. Missing clause: an end that never reaches the core, see T-13-31 | closed |
| T-13-11 | 13-04 | T | Click under the second finger, or the end of a drag of a control | medium | mitigate | `steal_pointer` `dm.rs` 1062, called at 1217 and 1374-1379; a third finger is swallowed (1190, 1292); no join while a control is dragged (685, 1184). `direct_manipulation.rs` (tests) 1114, 1421, 1599 (Slider and Thumb), 1656 | closed |
| T-13-12 | 13-04 | D | handler changes the tree during a gesture | medium | mitigate | `dm.rs` 969-986: the manipulation is out of the list while handlers run; they run from a copy (308-322, 886). A presenter is found through a weak reference (`managed.rs` 299-307). `direct_manipulation.rs` (tests) 1715; `scroll_viewer.rs` (tests) 2465, 3162 | closed |
| T-13-13 | 13-04 | D | many fingers | low | mitigate | `MAX_CONTACTS` `dm.rs` 527, 679, 1180; further ids are only remembered (1190, 1390-1394). `direct_manipulation.rs` (tests) 1114. An id that never ends costs four bytes | closed |
| T-13-14 | 13-05 | D | counting loop with a tiny interval | high | mitigate | One calculation in its place: `snap.rs` 301, 314. Tests in `snap.rs` 650 (1e-6, 1e-30, 0, -1, NaN, infinity), 662; `snap_zoom` 974 | closed |
| T-13-15 | 13-05 | T | release point from a value that lags | low | mitigate | `snap.rs` 149: `target_offsets` of the presenter; `managed.rs` 1698-1701, 1718. `scroll_viewer.rs` (tests) 1755; `a_swipe_without_a_layout_flips_one_page` in `lists_fluent.rs` | closed |
| T-13-16 | 13-06 | D | zoom that is not finite | high | mitigate | `managed.rs` 481-483 refuse it before 495, the only line that writes the zoom. `sv.rs` 1061 refuses it in `ChangeView` too, and the limits must be finite. Test in `managed.rs` 1832 | closed |
| T-13-17 | 13-06 | S | tap in zoomed content presses another button | high | mitigate | `el/src/ui_element.rs` 1534: the matrix has the zoom; `el/src/hit_test.rs` 234: nothing outside the view is hit. `hit_test.rs` (tests) 1277; `pinch_zoom.rs` 227, 248, 265; `transform_to_visual_knows_the_zoom` in `transforms.rs`. Missing clause: content that is taken out of a zoomed ScrollViewer keeps its scale in the picture, so it is drawn larger than it is hit. It is in `deferred-items.md` | closed |
| T-13-18 | 13-06 | T | pinch clicks a button | medium | mitigate | `pinch_zoom.rs` 1193, with a tap as the other direction; `direct_manipulation.rs` (tests) 1421 | closed |
| T-13-19 | 13-06 | D | division by a zoom of zero | low | mitigate | `zoom_bounds` `managed.rs` 347, at least 0.1 (362); `pinch_axis` 677. `pinch_zoom.rs` 843 | closed |
| T-13-20 | 13-07 | D | handler scrolls or removes while the state is borrowed | high | mitigate | `managed.rs` 853-896, 722-737: no borrow is open at a raise, and the state is read again. `sv.rs` 1502: a view that the handler changed wins. `scroll_viewer.rs` (tests) 2358, 2415, 2445, 2465 (each event, with and without a coast), 3162; `snap_zoom` 1730 | closed |
| T-13-21 | 13-07 | D | handlers that scroll again without end | medium | transfer | 13-07-PLAN and 13-07-SUMMARY (line 222) hand it to phase 28 and name the events and the place. Criterion 1 of phase 28 in ROADMAP.md covers handlers that call each other without end. Until then such a handler of the app ends the app. Missing clause: ROADMAP.md, OBJM-10 and the carry-over items do not name ViewChanging or this ID, so phase 28 can miss it | closed (transferred) |
| T-13-22 | 13-08 | D | zoom glides without end or after an unload | medium | mitigate | `managed.rs` 1379-1405; `on_unloaded` 1782-1800, called by `sv.rs` at an unload (374) and at a new template (566). `snap_zoom` 1659 checks that no frame callback stays; `vsp` 1777; `scroll_viewer.rs` (tests) 2805, 2909 (closed window) | closed |
| T-13-23 | 13-08 | T | NaN or infinity as snap point | low | mitigate | `nearest_zoom_snap_point` `snap.rs` 561 skips them; `managed.rs` 481 refuses them. Test in `snap.rs` 593 | closed |
| T-13-26 | 13-09 | T | test page in the public package | medium | mitigate | Feature `touch-page` in `apps/catalog/Cargo.toml`, off. `apps/catalog/tests/touch_page.rs` 17 and 45 check both directions, and CI has a step for it. `build.ps1` 758 gives the feature only to the kind Touch. Missing clause: that the Release package for the browser is without the page was looked at once by hand (13-10); neither `build.ps1` nor CI checks it | closed |
| T-13-24 | 13-10 | I | server gives out files of the PC | high | mitigate | `serve-lan.mjs` 81-89: only names of the manifest, without separators, and not `manifest.json`; 98-107: a request is looked up in a list, no path is made from it. Cases 197-223 of `--check`. Missing clause for all rows of the server: `--check` is run by hand, not in CI | closed |
| T-13-25 | 13-10 | I | server stays on | medium | mitigate | `serve-lan.mjs` 29, 113-114: it ends after 30 minutes and closes its connections; 112: one address. Cases 208, 247-257. What Windows keeps afterwards is T-13-32 | closed |
| T-13-27 | 13-10 | R | check recorded that no person made | medium | mitigate | The gate `blocking-human` holds: each row of 13-OWNER-CHECKS.md says TO FILL. **The commit in it must be corrected first,** see below | **pending** |
| T-13-28 | 13-10 | I | address or name in the public repo | low | mitigate | The list says ADDRESS. The audit searched all lines that the phase adds: no name of a person, a PC or a user folder and no e-mail address; the only private addresses are the values of the test. Search again when the owner's answers are in | closed |
| T-13-29 | 13-10 | I | paths with the user's name go to other devices | medium | mitigate | `serve-lan.mjs` 51-71, 81-89: overwritten in memory at each start; the server does not start when the name is left. Cases 172-188, 233-245. Missing clause: the short form of a folder name (six letters, `~1`) is not looked for; five packages on this PC do not have it | closed |
| T-13-30 | 13-10 | I | server open to the internet | high | mitigate | `serve-lan.mjs` 30, 38-45: only 127/8, 10/8, 172.16/12 and 192.168/16, compared as numbers; checked before anything else (92-95). The only `listen` (112) takes this address; no option allows more. The sender (108) and the host name (99) are checked too. Cases 125-170 refuse 18 values, with 0.0.0.0, `::` and none; 225-231 | closed |
| T-13-SC | all ten | T | package installs | high | mitigate | `Cargo.lock` is identical to `6f9894a0`. One `Cargo.toml` changed, by a feature without a dependency. The server uses modules of Node only | closed |
| T-13-31 | added by the audit | D | finger whose end never reaches the core | medium | mitigate | `fb690239`: a press that is the first finger, or uses an id again, cancels what is left over (`input_manager.rs` `end_lost_contacts`); tests in `tests/direct_manipulation.rs`, red before | closed |
| T-13-32 | added by the audit | I | firewall rule for Node stays after the check | low | mitigate | 13-OWNER-CHECKS.md says how to take the rule away | closed |
| T-13-33 | added by the audit | T, D | own change of the capture taken for a loss, or the other way round | low | mitigate | See new threats. Only a finger on a touch screen can decide it, and point 6 of the owner's list asks for it | **pending** |

## Open threats by severity

**Critical, high:** none.

**Medium:** T-13-31, below. T-13-27 is pending.

**Low:** T-13-32 and T-13-33, below.

**What waits for the owner:**

| Point | State |
|---|---|
| T-13-27, the five points at the machine | Not done yet. First correct the commit, see below |
| T-13-31, T-13-32 | To decide: fix now or write down as an item |
| T-13-33 | To decide: add two checks to the list, a tap on a button and a drag of a Slider, both with a finger on Windows. The list has no Slider, and it allows a phone alone |

**T-13-27: what is wrong in the list.** It names `4a946e62` and says that the last change of the program is `66565d7a`. The fixes of the code review came in with `8df29522`, after both. So `git diff --stat 4a946e62 HEAD -- . ':!.planning' ':!tracking' ':!.github'` prints ten files, among them `dm.rs`, `managed.rs` and three files of the Windows host, and the list says that it must print nothing. The owner would stop there, or would check a program without the fixes, and the record would then name the wrong code. Put the final commit in all three places.

## New threats (added by the audit)

**T-13-31, medium, open: one lost finger makes its ScrollViewer dead for touch** (by reading, not tried).

- **What is wrong.** A finger leaves a manipulation only by an up, a cancel, a lost capture or a new press with the same id. When none of them arrives, `is_held_by` (`dm.rs` 615) stays true and each later finger joins the one that is gone. While the old gesture moves the content, this press is swallowed (1210-1222).
- **What the person sees.** No tap in this ScrollViewer clicks any more. A drag goes at half its speed, or zooms around a finger that is not there. `holds` (664) stays true too, so an outer page does not coast and its gesture does not end. Only a new template, a new ScrollViewer or `CancelDirectManipulations` frees it. Systems seldom use the id of a finger again, and losing the window's activation does not help (`el/src/input_manager.rs` 394).
- **Joining is new in this phase** (13-04), and so is `holds` (WR-01). The test `no_finger_joins_one_that_the_host_lost` (`direct_manipulation.rs` 1244) covers only a lost capture that the host reports.
- **How an end gets lost:**
  1. Windows: `on_pointer` (`w32/host.rs` 170-185) drops the event when the core is in use (`with_core`, 205). A handler that opens a system dialog with its own message loop during a drag can do that.
  2. Windows: `w32/wndproc_hook.rs` 287, 292. When the system gives no data for the pointer, no event is sent, also for a release or a lost capture.
  3. All hosts: `window_input` (`input_manager.rs` 297) and the check of the browser host (`crates/uno-host-wasm/src/input.rs` 231) refuse an event with a number that is not finite as a whole, also a release or a cancel.
  4. Any other host, through the C interface.
- **Why medium.** The same as T-13-10: a part of the app stops to answer, nothing is lost, and it needs a rare case.
- **Idea for the fix.** The hosts for Windows and the browser already send which finger is the first one (`UNO_INPUT_FLAG_PRIMARY`). A touch press with this flag means that no other finger is down, so `handle_down` can cancel each touch contact that is left. That covers the first three ways in one place; a foreign host has to set the flag too. Add a test with a press that has no end, followed by one with another id.

**T-13-32, low, open: the firewall rule for Node stays after the check.**

The list tells the owner to allow Node in private networks. Windows keeps this rule for the program, not for this server. Later each Node server that listens on all addresses can be reached from a private network. **Fix:** one line in 13-OWNER-CHECKS.md that says how to remove the rule afterwards, or that the way with the USB cable needs none.

**T-13-33, low, open: the host can mistake its own change of the capture for a loss.**

`w32/host_services.rs` 57, 149-157, 179 marks a change that the program makes itself; `w32/pointer_map.rs` 223-236 reads the mark at the next message. The mark is one for all fingers.
- If the message about our own change comes late, after another pointer message, a finger that is still down is cancelled: the tap does not click, or a drag of a Slider stops.
- If Windows takes the finger right after our change, the loss is not seen as a cancel, and the gesture stays open until the next press.

Both are written down in `tracking/deviations/13-04-a-lost-finger-is-a-cancel.md`. The test that injects touch was skipped on this PC (access denied), so nobody has seen the order of the messages. **What is missing:** a tap on a button and a drag of a Slider with a finger on Windows.

## New surface without a threat ID (information, no open threat)

- **`CancelDirectManipulations` inside an event works now** (WR-02, `dm.rs` 413-433, 1452-1471). Three tests in `scroll_viewer.rs` (from 2977) and `snap_zoom` 1499. It does not stop a coast that already runs, as in Uno.
- **Another gesture from inside an event:** input that a handler sends is queued (`input_manager.rs` 299-327), so it cannot start in the middle of one.
- **Input that is not finite, or out of order:** refused before any state changes (`window_input`). Very large positions and times that stand still or go back give no jump (`snap_zoom` 1754). The hosts for Windows and the browser use their own clock.
- **Timers and memory after a gesture that the system takes away:** a cancel completes the recogniser; `Drop` ends the timers and the coast (`inp/src/inertia_processor.rs` 523, `dm.rs` 962). Without a cancel, a gesture stays in the list with a few KB, see T-13-31.
- **A private address is no proof of a trusted network.** In a public Wi-Fi or a VPN other people can read the package while the server runs. It contains only what the public package has, and the test page.
- **Packages built on a PC contain the name of the user folder.** The audit found it in each of five existing browser packages. Only `serve-lan.mjs` hides it. This is older than the phase, and no carry-over item was found for it. It matters as soon as somebody publishes a package from a PC; packages from CI have the path of the runner. It deserves an item.
- **`PointerMessage` of the Windows host** has one more public field. The new step in CI uses no secret.
- The phase adds no `unsafe` to the product. `uno-element` and `uno-input` forbid it; the new ones are in tests.

## Accepted risks

| Risk ID | Threat | Rationale | Accepted by |
|---|---|---|---|
| R-13-1 | T-13-05 | WinUI's handler does not compare the pointer either, and the next move of the first pointer corrects it | 13-02-PLAN |

## Doubtful

- **T-13-31** follows from the code. How often a real system loses the end of a finger is not known, and no run has shown it.
- **T-13-33** depends on the order in which Windows sends its messages. Only a real finger shows it.
- **The firewall** (T-13-32): that Windows makes the rule for the program is its usual behaviour; it was not looked up on this PC.

## Security Audit Trail

| Audit date | Threats total | Closed | Accepted | Pending | Open | Run by |
|---|---|---|---|---|---|---|
| 2027-01-01, at `c84cb653` | 34 | 29 (one by transfer) | 1 | 1 (T-13-27, medium) | 3 (T-13-31 medium, T-13-32 and T-13-33 low) | gsd-security-auditor |
| 2027-01-01, after the fixes, at `6271a6dd` | 34 | 31 (one by transfer) | 1 | 2 (T-13-27 medium, T-13-33 low) | 0 | the orchestrator, only the open rows |

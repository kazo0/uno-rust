---
phase: "05"
slug: "input-focus-gestures-and-popups"
status: secured
threats_open: 0
asvs_level: 1
created: "2026-12-18"
---

# Phase 05 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| host/app → hit test | host-supplied coordinates and app-built trees (transforms, clips, geometry) | untrusted coordinates / tree data |
| host → core | input events, window handles and the `HostServices` table | untrusted host input / fn-pointer table |
| host pointer stream → recogniser | raw, possibly incomplete pointer sequences (missing up, repeated down) | untrusted pointer samples |
| app handlers → input manager / gesture wiring | handlers may re-enter input, remove elements or complete manipulations mid-route | app callbacks |
| host pointer stream / app settings → inertia engine | sample timestamps and caller-supplied inertia parameters | untrusted timing / parameters |
| app code → capture registry | any element may ask to capture any pointer id; core → host capture/cursor requests | pointer ids / host calls |
| committed reference data → test verdict | oracle JSON decides whether the engine is accepted | trusted test fixtures |
| C host → core exports | raw pointers, sizes, handles and thread identity | untrusted ABI input |
| core → host callbacks | `HostServices` entries and posted work run host code with host-owned ctx | host-owned context |
| Win32 message queue → hook | any process may post window messages; pointer ids/structures are OS-supplied | OS-supplied messages |
| core → Win32 | cursor and capture requests change global window state | host calls |
| OS keyboard → host → core | keystrokes and typed text | sensitive user input |
| app handlers → focus manager | handlers can cancel, redirect or re-request focus during a change | app callbacks |
| host keyboard events → focused element | keystrokes and typed text reach app handlers | sensitive user input |
| host IME events → text client | composition text, caret and clause ranges | host-supplied / sensitive text |
| text client → host | caret rectangle and input scope | layout / input scope |
| app tree → navigation search | app-controlled TabIndex, navigation modes and tree shape | app tree data |
| IMM32 / IME process → hook | composition buffers, lengths and message order from a third-party IME | third-party IME data |
| core → IMM32 | caret rectangle and enable state | system UI placement |
| app tree → XY search | app-controlled geometry, explicit XYFocus targets and options | app tree data |
| host key events → accelerator search | a key press can trigger app commands anywhere in the root | sensitive input / commands |
| app handlers → accelerator collections | handlers can mutate collections during the search | app callbacks |
| pointer and key input → popup layer | input must reach the topmost popup, not content beneath | untrusted input |
| app handlers → popup state | handlers open and close popups during Opened/Closed and dismiss processing | app callbacks |
| app code → ShowAt options | caller-supplied points and rectangles drive placement | untrusted coordinates |
| app handlers → flyout state | handlers show, hide and cancel during lifecycle events | app callbacks |
| host services → tooltip timing | hover time is host-supplied; tooltip layer sits above pointer input | host setting / overlay |
| host key events → access-key layer | typed characters can trigger commands while display mode is on | sensitive input |
| app tree → scope tree | app-controlled access-key strings and scope owners shape the search | app tree data |
| access-key layer → popup layer | display mode creates and destroys many small popups above app content | overlay state |
| upstream test inventory → port tracker | disposition strings drive which tests the tracker gate enforces | test metadata |
| app-supplied target geometry/offsets → placement math | target rect, offsets and root bounds drive computed position | untrusted geometry |
| app-supplied show point → menu placement | caller-supplied point drives presenter position | untrusted coordinates |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-05-01 | Denial of service | hit test | medium | mitigate | non-finite points rejected and zero/non-finite determinant skipped (`crates/uno-element/src/hit_test.rs:456,166,178`; test `tests/hit_test.rs:311` `zero_scale_never_hit`) | closed |
| T-05-02 | Denial of service | hit-test callback borrow | medium | mitigate | child lists snapshotted, borrows dropped before vtable call (`crates/uno-element/src/hit_test.rs` hit-test walk; ADR 0003); nested-tree test `tests/gestures.rs:851` | closed |
| T-05-03 | Tampering | `InputEvent` validation | high | mitigate | `InputEvent::validate` returns `InputError` (`crates/uno-host/src/input_event.rs:453-540`); tests `input_event.rs:624,641` | closed |
| T-05-04 | Denial of service | `HostServices` table | medium | mitigate | `Option` fn pointers; `install` checks size/version; wrappers no-op when absent and copy before call (`crates/uno-host/src/services.rs:115-150`; tests `services.rs:288,363`) | closed |
| T-05-05 | Tampering | routed-event payload | low | mitigate | `Any` downcast returns `None` (`crates/uno-props/src/events.rs:126-133`); mismatch tests `events.rs:350,373` | closed |
| T-05-06 | Denial of service | gesture pointer state map | medium | mitigate | repeated down replaces; up/cancel/complete remove (`crates/uno-input/src/gesture_recognizer.rs:347,369,384`); bounded-map test in `tests/gesture_recognizer.rs` | closed |
| T-05-07 | Tampering | holding timer stale context | medium | mitigate | `HoldingTimer::Drop` stops timer and removes tick (`crates/uno-input/src/gesture.rs:102-123`); `Drop` removes registry key (`gesture_recognizer.rs:456-465`); test `tests/gesture_recognizer.rs:394` | closed |
| T-05-08 | Tampering | malformed event at `window_input` | high | mitigate | `event.validate()?` before any state change (`crates/uno-element/src/input_manager.rs:170`); tests `uno-capi/tests/host_contract.rs:303`, `tests/pointer.rs:444` | closed |
| T-05-09 | Denial of service | re-entrant `window_input` | high | mitigate | nested events queued per root, drained after outer event (`input_manager.rs:47-48,172-197`); test `tests/pointer.rs:918` | closed |
| T-05-10 | Tampering | stale element refs in pointer state | medium | mitigate | over chain weak + `is_live`; state dropped on release/cancel/leave (`input_manager.rs`, `pointer_input.rs`); tests `tests/pointer.rs:846,871` | closed |
| T-05-11 | Denial of service | inertia never stops | high | mitigate | deceleration validated finite and positive (`crates/uno-input/src/inertia_processor.rs:312-327,443-476`); tests `tests/manipulation.rs:420,524,549` | closed |
| T-05-12 | Denial of service | velocity on bad timestamps | medium | mitigate | spans clamped non-negative, zero span yields zero velocity (`inertia_processor.rs`); test `tests/manipulation.rs:623` | closed |
| T-05-13 | Denial of service | host capture left set | high | mitigate | release on leave/collapse/disable/up/cancel/host capture-lost (`crates/uno-element/src/pointer_capture.rs:255-299`, `pointer_input.rs:777`, `uno-host-win32/src/host_services.rs:117`); tests `tests/pointer_capture.rs:373,412,503,620` | closed |
| T-05-14 | Elevation of privilege | pointer capture hijack | medium | mitigate | `try_capture` requires pressed pointer and no other owner (`pointer_capture.rs:151-190`); tests `tests/pointer_capture.rs:337,816` | closed |
| T-05-15 | Tampering | oracle integrity | medium | mitigate | `uno_commit` pin asserted (`crates/uno-input/tests/gesture_oracle.rs:135`); tolerance ceiling test (`gesture_oracle.rs:571`) | closed |
| T-05-16 | Tampering | malformed `UnoInputEvent` | high | mitigate | bounded size/kind/length reads, 65536 text cap, 1024 clause cap, UTF-8 check, then `validate` (`crates/uno-capi/src/host_contract.rs:177-179,282-389`); tests `host_contract.rs:180-303` | closed |
| T-05-17 | Denial of service | panic across C boundary | high | mitigate | every export runs under `guard`/`with_object` (`crates/uno-capi/src/exports.rs:125,199`; `composition_exports.rs`; `host_contract.rs`) | closed |
| T-05-18 | Tampering | stale/wrong-kind window handle | medium | mitigate | generational slotmap lookup `get_window` (`crates/uno-capi/src/handles.rs:183`); test `host_contract.rs:360` | closed |
| T-05-19 | Tampering | cross-thread UI export | medium | mitigate | `require_ui_thread` on exports (`exports.rs:139`, `host_contract.rs:554`); test `host_contract.rs:387` | closed |
| T-05-20 | Tampering | host ctx used after free | low | mitigate | null install clears table (`host_contract.rs:413-434`, `services.rs:133`); posted work runs once and is dropped | closed |
| T-05-21 | Denial of service | panic in window procedure | high | mitigate | hook body wrapped in `catch_unwind`, forwards on panic (`crates/uno-host-win32/src/wndproc_hook.rs:200-214`) | closed |
| T-05-22 | Tampering | forged/stale pointer id | medium | mitigate | trusts only `GetPointerInfo`; forwards message on failure (`wndproc_hook.rs:275-276`) | closed |
| T-05-23 | Denial of service | hook/capture left on destroyed window | medium | mitigate | `remove` on `WM_NCDESTROY` (`wndproc_hook.rs:175-180`); release on `WM_POINTERCAPTURECHANGED` (`wndproc_hook.rs:335`, `host_services.rs:117,229`) | closed |
| T-05-24 | Denial of service | timer gesture to dropped element / re-entrant borrow | high | mitigate | weak registry, local drain list, weak notify key (`crates/uno-element/src/gesture_input.rs:30-34,191-207,404-406,492-531`); tests `tests/gestures.rs:542`, `tests/manipulations.rs:697` | closed |
| T-05-25 | Denial of service | inertia requesting frames forever | medium | mitigate | frame requested only while coasting (`gesture_input.rs:895`); teardown on leave-tree (`gesture_input.rs:287-299,505`); test `tests/manipulations.rs:697` | closed |
| T-05-26 | Tampering | stuck modifiers after focus loss | medium | mitigate | `PressedKeys` tracking and `release_all` before `Deactivated` (`crates/uno-host-win32/src/key_map.rs:346,429`); test `key_map.rs:624` | closed |
| T-05-27 | Information disclosure | keystrokes/typed text logged | medium | mitigate | no logging of key codes or text in host path (grep of `key_map.rs` clean); prohibition recorded in plan/summary | closed |
| T-05-28 | Denial of service | focus ping-pong recursion | high | mitigate | re-entrancy guard (focus lock) ported from `focusmgr.cpp` (`crates/uno-element/src/focus_manager.rs:36-38,629,1996,2064`); tests `tests/focus.rs:736,751` | closed |
| T-05-29 | Tampering | focus on removed/dead element | medium | mitigate | weak focused reference + liveness/focusability re-checked (`focus_manager.rs:107-108,139,582,848`); tests `tests/focus.rs:656,1208` | closed |
| T-05-30 | Tampering | key input to removed/wrong element | medium | mitigate | target resolved from focus manager with liveness check, fallback to root (`crates/uno-element/src/keyboard.rs:260-264,283,294`); test `tests/keyboard.rs:484` | closed |
| T-05-31 | Information disclosure | typed characters retained/logged | medium | mitigate | key state keeps only down/locked bits; no text buffer or logging (`crates/uno-element/src/key_state.rs`, `keyboard.rs:23-25`) | closed |
| T-05-32 | Tampering | caret/clause offset slicing panic | high | mitigate | `validate` at entry plus `utf16_floor` clamping (`crates/uno-element/src/text_input.rs:212-244`); test `tests/text_input.rs:430` | closed |
| T-05-33 | Information disclosure | composed text logged / password IME | medium | mitigate | no logging in seam; password input scope sends IME disabled (`text_input.rs:106-107,333-340`) | closed |
| T-05-34 | Denial of service | tab-stop search non-termination | high | mitigate | visited budget derived from live element count (`focus_manager.rs:1229-1270,1824`); test `tests/focus_tab.rs:594` | closed |
| T-05-35 | Spoofing | stale focus rectangle | medium | mitigate | overlay rebuilt each frame from live focused element and `FocusState` (`crates/uno-element/src/focus_rect.rs:19-20,372`); test `tests/focus_visuals.rs:395` | closed |
| T-05-36 | Tampering | IME composition buffer OOB read | high | mitigate | two-call length protocol, negative/odd/65536 cap checks (`crates/uno-host-win32/src/ime.rs:334-420`); test `ime.rs:934` | closed |
| T-05-37 | Denial of service | invalid UTF-16 / message order | medium | mitigate | `from_utf16_lossy` (`ime.rs:154-155`); hook inside `catch_unwind` (`wndproc_hook.rs:200-214`) | closed |
| T-05-38 | Information disclosure | composed text logged / password IME | medium | mitigate | no logging in `ime.rs`; password scope keeps IME disabled (`ime.rs:561-599`); test `ime.rs:1016` | closed |
| T-05-39 | Denial of service | degenerate rects / dead override | medium | mitigate | finite-bounds filter on candidates (`crates/uno-element/src/xy_focus/tree_walker.rs:110`); override revalidated live/focusable (`xy_focus/bubbling.rs:102-122`) | closed |
| T-05-40 | Elevation of privilege | accelerator on invalid owner | high | mitigate | enabled/visible/live/scope checks and exact modifier equality (`crates/uno-element/src/keyboard_accelerator_utility.rs:139-157,182-205,238-263`); tests `tests/keyboard_accelerators.rs:334,361,383,414,435,459` | closed |
| T-05-41 | Denial of service | collection mutated during search | medium | mitigate | candidates snapshotted before any event is raised (`keyboard_accelerator_utility.rs:22-24,217-226`); tests `tests/keyboard_accelerators.rs:695,720` | closed |
| T-05-42 | Spoofing | popup click-through | high | mitigate | popup-first topmost hit test; dismiss layer hit-testable only while a light-dismiss popup is open (`crates/uno-element/src/hit_test.rs:377-421`); tests `tests/popup.rs:358,409,1019` | closed |
| T-05-43 | Denial of service | re-entrant popup open/close / leak | medium | mitigate | short borrows, `closing` guard, weak root/flyout links (`crates/uno-element/src/popup.rs:79-108,522-560`, `popup_root.rs:59,103`); tests `tests/popup.rs:709,745,782` | closed |
| T-05-44 | Denial of service | re-entrant flyout ShowAt/Hide | medium | mitigate | state snapshotted, event raised, state re-read; `opening_canceled` flag (`crates/uno-element/src/flyout_base.rs:38-40,576-596,828-830,875-880`); test `tests/flyout.rs:698` | closed |
| T-05-45 | Tampering | non-finite `Position`/`ExclusionRect` | medium | mitigate | finite-value validation in `show_at_impl` (`flyout_base.rs:652-665`); position clamped to root bounds (`flyout_base.rs:727-730`); tests `tests/flyout.rs:473` | closed |
| T-05-46 | Denial of service | tooltip timers/hover overflow | medium | mitigate | weak owners, timers stopped on cleanup/leave, hover time clamped to 1..=10000 with saturating math (`crates/uno-element/src/tool_tip_service.rs:34-36,76-77,150-168,191-207,814-864`); tests `tests/tool_tip.rs:420,633,730` | closed |
| T-05-47 | Spoofing | tooltip swallowing/redirecting clicks | medium | mitigate | tooltip popup is not hit-testable and never takes focus (`tool_tip.rs:470`; `hit_test.rs:392-399`); test `tests/tool_tip.rs:895` | closed |
| T-05-48 | Elevation of privilege | access-key on invalid/out-of-scope element | high | mitigate | validity and scope checks (`access_keys/tree_analyzer.rs:168-175`, `scope_tree.rs:283-300`, `owner.rs:142-155`); consumed input skips routing and `CharacterReceived` (`keyboard.rs:277-295,418`); tests `tests/access_keys.rs:751,841` | closed |
| T-05-49 | Denial of service | malformed AccessKey / cycles / mutation | medium | mitigate | parser validation (`access_keys/parser.rs:16-41`); bounded walks `MAX_DEPTH 200`, back-out tries 100 (`tree_analyzer.rs:45,208,270`, `scope_tree.rs:343`); weak event snapshots (`owner.rs:88-105`); tests `tests/access_keys.rs:804,841` | closed |
| T-05-50 | Spoofing | KeyTip popups lingering/intercepting | medium | mitigate | per-root manager closes on every exit path (`key_tip_manager.rs:31-32,276-323,586-605`); popup `IsHitTestVisible=false`, not tab stop (`key_tip_manager.rs:419-428`); tests `tests/key_tips.rs:279,722` | closed |
| T-05-51 | Denial of service | keytip auto-placement unbounded/NaN | low | mitigate | bounded `NUM_ITERATIONS` passes and empty-bounds skip (`key_tip_automatic_placement_algorithm.rs:68,482`; `key_tip_manager.rs:373-378`); non-finite transform inputs rejected upstream (`transform.rs:175-195`); test `key_tip_automatic_placement_algorithm.rs:572` | closed |
| T-05-52 | Tampering | tracker disposition misstatement | low | mitigate | `port-status --check` rejects empty reason, unknown token, undecided row (`tools/xtask/src/port_status.rs:252-274,695-707`); tests `port_status.rs:1059,1088` | closed |
| T-05-53 | Tampering | non-finite placement inputs | medium | mitigate | finite checks at `show_at_impl` (`flyout_base.rs:652-665`); result clamped to root/available bounds (`flyout_base_placement.rs:492-497,640-670`); placement edge tests `flyout_base_placement.rs:750-1072` | closed |
| T-05-54 | Tampering | non-finite menu show point | medium | mitigate | menu `show_at_point` routes through base options finite validation (`menu_flyout.rs:113-121`, `flyout_base.rs:652-665`); root-bounds clamp (`flyout_base_placement.rs:640-670`); tests `tests/flyout.rs:916,940` | closed |
| T-05-55 | Tampering | `uno_host_services_install` reads the full table before the size check | high | mitigate | size read at offset 0 with `read_unaligned::<u32>` and rejected with `UNO_ERR_INVALID_ARGUMENT` before the full struct (`crates/uno-capi/src/host_contract.rs:426`); 4-byte buffer test `host_services_install_rejects_small_size_without_reading_full_table` (`tests/host_contract.rs:592`) | closed |
| T-05-56 | Tampering | negative `Resize` dimensions reach layout/placement and a `f32::clamp` panic | medium | mitigate | `InputEvent::validate` rejects negative width/height with `InvalidSize` (`crates/uno-host/src/input_event.rs:496,499`; tests `:630,632`); `ContentRoot::set_size` ignores negative/non-finite sizes (`content_root.rs:285-289`; test `:497`); non-panicking `max(0.0).min(root.max(0.0))` clamp (`flyout_base.rs:730-731`; test `tests/flyout.rs:435`) | closed |
| T-05-57 | Integrity | `uno_window_destroy` releases the handle while a surviving element stays in the live tree | medium | mitigate | `set_root_visual(None)` called before handle release (`crates/uno-capi/src/host_contract.rs:574`); live-tree observer test `window_destroy_leaves_live_tree_so_element_reenters_next_window` (`tests/host_contract.rs:672`) | closed |
| T-05-58 | Tampering | thread-local ToolTipService / FlyoutBase state shared across content roots | medium | mitigate | `seen_roots` prunes dead roots and resets only when no earlier root is alive; registrations kept while live; root-scoped close hooks (`crates/uno-element/src/tool_tip_service.rs:94,735-774,1062-1073`; tests `tests/tool_tip.rs:1402,1433,1466,1522`); `on_pointer_moved` filters by `popup::registered_root_state` (`flyout_base.rs:977,992`; test `tests/flyout.rs:609`) | closed |
| T-05-59 | Tampering | `ContentRoot::set_root_visual` / `uno_window_set_content` | high | mitigate | reject an already-live root with `LiveTreeError::AlreadyLive` before any state change (`crates/uno-element/src/live_tree.rs:46,55`, `content_root.rs:387`), mapped to `UNO_ERR_INVALID_ARGUMENT`; `window_set_content_rejects_root_of_another_window` (`crates/uno-capi/tests/host_contract.rs:715`) proves the owning window is undisturbed | closed |
| T-05-60 | Denial of service | `set_root_visual` same-root re-set | low | mitigate | early `Ok(())` when the new root `ptr_eq`s the current one (`crates/uno-element/src/content_root.rs:377`); `setting_the_same_root_visual_again_is_a_no_op` (`crates/uno-element/tests/loaded_order.rs:281`) | closed |
| T-05-61 | Tampering | `uno_window_create` f64 -> f32 cast | medium | mitigate | post-cast f32 validation (finite, scale > 0) before creating the root (`crates/uno-capi/src/host_contract.rs:520`); table-driven tests in `crates/uno-capi/tests/host_contract.rs` | closed |
| T-05-62 | Repudiation | `uno_window_destroy` | low | mitigate | propagate the `set_root_visual(None)` error through `map_live_tree_error` with `uno_last_error()` set and keep the handle valid (`crates/uno-capi/src/host_contract.rs:575`); test in `crates/uno-capi/tests/host_contract.rs` | closed |
| T-05-63 | Denial of service | `flyout_base.rs::on_element_leaving` | medium | mitigate | `is_self_or_ancestor(&target, &leaving)` so only the target or its ancestors leaving hides the flyout (`crates/uno-element/src/flyout_base.rs:984`); `removing_descendant_of_placement_target_keeps_flyout_open` (`crates/uno-element/tests/flyout.rs:765`) | closed |
| T-05-64 | Tampering | `flyout_base.rs::open_flyout` / `set_popup_light_dismiss_behavior`, `popup.rs::opening_root_state_for` | medium | mitigate | popup given the placement target's root via `popup::set_visual_tree_root` (WinUI `SetVisualTree`) before it opens (`crates/uno-element/src/popup.rs:86,170`, `flyout_base.rs:877`); pass-through element taken from that root state; two-root tests in `crates/uno-element/tests/flyout.rs` | closed |
| T-05-65 | Information disclosure | `on_popup_closed` ownership flag | low | mitigate | ownership kept across close (WinUI) so a stale owned root visual is cleared on the next Standard show; Transient show in another root keeps the owned element (WinUI null-only rule); tests in `crates/uno-element/tests/flyout.rs` | closed |
| T-05-66 | Tampering | `size-budget.toml` | low | mitigate | raised only on a red gate to the measured `actual` with a dated measurement and G-01 reason line; `cargo xtask size` exit 0 and `size-canary` still OVER BUDGET (05-30 run) | closed |
| T-05-67 | Repudiation | `05-REVIEW-DISPOSITION.md` | low | mitigate | each `fixed` row carries its commit hash; each `skipped`/`deferred` row carries an upstream citation or reason; `open: 0` (05-30 Task 2 verify) | closed |
| T-05-68 | Denial of service | `ContentRoot` drop vs the already-live guard | low | mitigate | `impl Drop for ContentRoot` leaves the root's live tree (`crates/uno-element/src/content_root.rs:411,426`); `HANDLES` wrapped in `ManuallyDrop` (`crates/uno-capi/src/handles.rs:65`); `dropping_a_content_root_leaves_its_root_visual` (`crates/uno-element/tests/loaded_order.rs:303`) and `window_with_content_left_at_thread_exit_does_not_abort` (`crates/uno-capi/tests/host_contract.rs:756`) | closed |
| T-05-SC | Tampering | supply chain | high | accept | no package installs (D-20); only workspace/pinned deps (`windows-sys` 0.101.0 features, existing locked `serde`/`serde_json`, existing `cbindgen`) — see Accepted Risks Log | closed |

*Status: open · closed*
*Severity: critical > high > medium > low*
*Disposition: mitigate · accept · transfer*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-05-01 | T-05-SC | No package installs this phase (D-20). All 30 plans declare the same supply-chain threat; only workspace crates, features of the already-pinned `windows-sys` 0.101.0, already-locked `serde`/`serde_json`, and existing `cbindgen` are used — verified in the phase crates' `Cargo.toml` files | plan owner (D-20) | 2026-12-18 |

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-18 | 55 | 55 | 0 | gsd-security-auditor (ASVS L1) — 54 numbered threats T-05-01..54 plus T-05-SC declared in each of the 26 plans (80 register rows across 26 plans; 55 distinct threat IDs) |
| 2026-12-18 | 69 | 69 | 0 | gap-closure re-audit (ASVS L1) — adds T-05-59..T-05-68 from plans 05-28..05-30; register now 68 numbered threats T-05-01..68 plus T-05-SC (69 distinct) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: secured` set in frontmatter

**Approval:** verified 2026-12-18; gap-closure re-audit 2026-12-18 (T-05-59..T-05-68 closed against the 05-28/05-29 fixes and the 05-30 gate run)

## Security Audit 2026-12-18

| Metric | Count |
|---|---|
| Threats found | 69 |
| Closed | 69 |
| Open | 0 |

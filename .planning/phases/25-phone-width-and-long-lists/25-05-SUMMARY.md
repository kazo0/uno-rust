---
phase: 25-phone-width-and-long-lists
plan: 05
subsystem: layout
status: complete
workspace-tests: failed
tags: [namescope, user-control, xaml, layout, size-changed]
requires: [25-03, 15-09, 28-10]
provides:
  - Shared names for an inline UserControl and its surrounding page
  - Name lookup in inline Pages and isolation between component roots
  - Fresh layout on live tree entry and one flyout placement per opening
affects: [25-06, 25-09]
actuals:
  tasks: 2
  commits: 2
  plan_head_before: 8c7081ff7d5ca913ffd9aff32b671b018f3be3be
  plan_head_after: 1ba1c85360f9480ba8398988f0bfb26c69313fa7
key-files:
  created:
    - crates/uno-element/tests/size_changed_on_enter.rs
    - crates/uno-xamlc/tests/fixtures/catalog_regressions/InlineControls.xaml
    - crates/uno-xamlc/tests/fixtures/catalog_regressions/ScopeChild.xaml
    - crates/uno-xamlc/tests/fixtures/catalog_regressions/ScopeEmpty.xaml
  modified:
    - crates/uno-element/src/user_control.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/commands/command_bar.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/render_target_bitmap.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/src/deferred.rs
    - crates/uno-xamlc/src/emit/object.rs
requirements-completed: []
coverage:
  - id: D1
    description: Names and state setters resolve inside inline controls in both XAML builds.
    requirement: CTRL-06
    verification:
      - {kind: integration, ref: "cargo test --locked -p uno-xaml --test loader", status: pass}
      - {kind: integration, ref: "cargo test --locked -p uno-xamlc --test catalog_regressions", status: pass}
    human_judgment: false
  - id: D2
    description: Reentry resets layout while preserving the frame limits and listener inventory.
    requirement: CTRL-06
    verification:
      - {kind: integration, ref: "cargo test --locked -p uno-element --test size_changed_on_enter --test listener_doors --test layout_limits", status: pass}
    human_judgment: false
completed: 2027-01-02
---

# Phase 25 plan 05

## Names and visual states

**22075a06** follows WinUI `14364e6c`, CParser::CreateNamescope in parser.cpp lines 303–325. A bare UserControl now shares its surrounding scope until a name is registered on it. The compiler emits an explicit scope for a UserControl component before its first name, even for a component without names. Page construction stays unchanged. The loader registers named descendants of an inline Page with that Page and the document root. A weak reference in deferred.rs carries the inner scope through deferred loading so that both tables replace the stub with the real element.

**Release note for CO-35**

A page and an inline UserControl share names, so reusing a name across them is an error in both builds, and no app sample uses an inline UserControl.

Before the change, both loader state tests returned success from GoToState but reported `left: Str("off")` and `right: Str("on")`. The deferred name was missing inside the inline Page. A bare control created one scope instead of zero. The compiled inline Page passed. The compiled inline UserControl setter worked through the extra registration, but the lookup of Outer from Label failed. The compiler also omitted the explicit scope. Both builds already rejected Repeated at line 4, column 9. The tests preserve the loader's `x:Name 'Repeated': DuplicateName("Repeated")` and the compiler's `duplicate name 'Repeated'`. Two instances of one component and a nameless component were isolated before and after. See `red-final.log` and `green-retry.log`.

Only two existing tests changed. `owner_tables_pruned_when_owners_die` now creates its standard scope explicitly. `a_name_that_a_handler_takes_in_an_inline_control_is_reported` now takes Inside on the declaring page. Taking it on the inner control would create an unrelated scope. The original collision assertions and `user_control_scope_is_a_namescope_boundary` remain intact. Two additional component fixtures exercise named and nameless roots. All generated changes came from `xaml-gen`. The catalog and compiled theme output did not change.

## Layout on entry

**1ba1c853** resets just the previous constraint, desired and unclipped sizes, final slot, offset, render size and clip flag on entry. This follows WinUI uielement.cpp line 1494, LayoutStorage.cpp lines 11–22 and framework.cpp lines 1867–1878. It leaves layout limits, queue flags, viewport tracking and the listener inventory alone. Research section 13 found no matching upstream tests for these two issues.

| Test in size_changed_on_enter | Before the reset | After |
|---|---|---|
| Same size after reentry | Failed with `left: []` | One more event from 0 × 0 to 50 × 20 |
| Move to a different parent | Passed | Pixel moves from the first to the second parent, y = 40 |
| Flyout reopened | Failed with horizontal offset 80 before the size event | One offset change and one size event on each opening, same final position |
| CommandBar overflow reopened | Failed with `left: []` on the second opening | Both openings report 100 × 40 from zero and select the correct mode for the current window |
| Recycled items | Passed | Both controls traverse all 1,000 rows with at most two events per preparation and no layout error |
| Returning transition | Passed | Entrance starts 24 px below its new destination at y = 60, then settles there |

The recycling test counts prepared items because a container can stay live while representing many records. The initial probe saw only 53 ListView containers and 33 repeater containers. The final test checks each visible row and its handler through 100 scroll positions. ListView made 1,000 preparations and raised 53 events. ItemsRepeater made 1,001 preparations and raised 237 events. See `red-layout-prepared.log` and `green-layout-final.log`.

Both workarounds are gone. CommandBar updates its overflow presenter from the existing size handler. FlyoutBase calculates placement in the presenter’s size handler. Removing eager placement also removed a measure that created menu items before focus moved. Two existing menu keyboard tests then failed at the initial focus assertion. WinUI moves focus on Loaded (FlyoutBase_partial.cpp lines 2206–2294). Here Popup.Opened runs earlier, so the focus path measures the presenter before looking for the first focusable child. It does no placement. See `focused.log` and `focused-final.log`.


### Regressions caught by the first workspace run

- `a_flyout_that_is_shown_again_keeps_the_options` got (0, 0) instead of (100, 150). A zero-size presenter never raises SizeChanged. Following `FlyoutBase::ApplyTargetPosition`, opening now sets the requested point on the popup after checking for cancellation. A normal size event can refine it. The new zero-size test failed before this fix.
- `a_capture_of_an_element_that_changed_places_with_its_parent` returned `InvalidSize`. WinUI queues RequestRender for a frame. A synchronous capture here can precede the first arrange after reentry. Both bitmap overloads now ask the existing layout manager for layout when a live element lacks a slot, then check attachment again. The new natural-size capture test failed before the fix and now reports 75 × 20 after the width changes from 50 to 75. This required an additional change in render_target_bitmap.rs.

See `workspace.log`, `red-additional.log` and `additional.log`. The latter passed all 337 tests, including the original failures. No existing layout or listener test changed.

## Verification

All log names in this summary use the prefix `target/25-05-`. The base is in `target/base-25-05.txt`. The phase 15 and 28 integration at `d7ab2bc8` was already present. No merge was needed.

| Check | Result | Log |
|---|---|---|
| Namescope and VisualStateManager, loader, compiler | 68, 273 and 355 passed. An earlier combined run hit a locked compiler executable and passed on retry | `names.log`, `xaml.log`, `xamlc.log`, `green-retry.log` |
| Individual tests | All 12 name tests and 8 layout tests passed under their exact names | `exact.log` |
| Locked workspace build and Clippy on all targets with warnings denied | Passed | `build-verified.log`, `clippy-final.log` |
| Compiled theme and catalog | All 567 Fluent tests and 28 catalog tests passed, including 14 golden tests, 5 popup tests, 2 theme tests and 7 phone width tests | `final-compiled-theme.log`, `final-compiled.log` |
| XAML check, stub gate, core purity and Skia gate | Passed | `xaml-check-final.log`, `stub-gate-final.log`, `core-purity-final.log`, `skia-gate-final.log` |
| Adapter | All five groups passed, final Node line `ADAPTER_OK 5`, Wasm 12,404,912 bytes | `final-adapter.log`, `final-adapter-node.log` |
| Windows size report | Passed at 10,150,400 bytes for 59 compiled units and 10,500,096 bytes for 112 whole-theme units | `size-report-final.log` |
| Locked workspace tests with --no-fail-fast | **Failed**, exit 101. 7,021 passed, 11 failed, 1 ignored, 1 filtered | `before-workspace.log`, `final-workspace.log` |
| Port status | Passed for closed phases 1 through 9 using the unedited final workspace log. A premature invocation had no log to read | `final-port-status.log`, `verified-port-status.log` |
| Pictures | All 83 fresh golden comparisons and the stored s01-scene evidence passed. All 65 catalog pairs had zero differing pixels | `verified-image-diff.log`, `fresh-image-diff.log`, `verified-parity.log` |
| Protected files and plan gate | Unchanged, including generated catalog and theme, Page, Phase 28 guards, all picture references, policies, budgets and Cargo.lock. Plans 25-01 through 25-05 passed against main | `static.log`, `plan-gate.log`, `plan-gate-final.log` |

Windows dist **hello** measured 7,052,800 bytes before the change and after CO-35. CO-57 took it to 7,053,312 bytes. The 512-byte increase first appeared with the layout reset and removal of eager placement. The point and capture fixes did not increase the final file size further. This uses exactly the plan allowance and leaves 66,662 bytes under the unchanged cap of 7,119,974. See `size-before.log`, `size-scopes.log`, `size.log` and `size-final.log`.

Before any code change, the loader and compiled runs produced 84 and 65 PNGs respectively in the local baseline copies `target/25-05-base-loader` and `target/25-05-base-compiled`. All 149 final candidates were freshly written and byte-identical to those copies. The golden check also passed with UNO_ORACLE_STARTED set to the final workspace log creation time. It checks its own set of references and uses the saved spike image for s01-scene. CO-57 stays in full. No D-90 fallback or new owner decision is needed. See `base-parity.log`, `pictures-final.log` and `pictures-after-workspace.log`.

### Workspace failures and checkpoints

The Rust harness passed 7,017 tests, up from 6,998 at the base. The separate catalog `surface_loss_win32` runner passed four scenarios and failed the same eleven as the base on the disconnected Windows desktop. Each reported 0 of 100 readable window points. The failures were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. See `failure-check.log`.

Only `synthetic_touch_and_pen_streams_arrive_as_input_events` was filtered to prevent desktop input. The existing control_template.rs doc example at line 13 was ignored. The Windows capture failures and synthetic input still need a connected desktop. No physical device, browser reference, CI, macOS or Linux run was performed. Central planning files and publication belong to the parent.

## Self-Check: PASSED

Both scoped code commits and the new tests are present. The workspace remains red on the eleven Windows scenarios above.

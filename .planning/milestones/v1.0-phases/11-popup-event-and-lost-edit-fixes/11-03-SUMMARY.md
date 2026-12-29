---
phase: 11-popup-event-and-lost-edit-fixes
plan: "03"
subsystem: element
tags: [tooltip, attached-property, xaml, x-uid, c-abi, lifetime]
status: complete
requires:
  - phase: "05-21"
    provides: ToolTipService with its timers and close triggers
provides:
  - A change of ToolTipService.ToolTip registers the owner, whoever sets the property
  - A tooltip registration that lasts as long as its owner and survives a stay outside the tree
affects: ["11-08"]
actuals:
  tokens: 12478
  tasks: 2
  commits: 3
  plan_head_before: 9c615651031894620db5977c30dd0cd8d6eea689
  plan_head_after: 063bb041146fca2f0a7afc70f7eeffd4cae7d7a8
tech-stack:
  added: []
  patterns:
    - State keyed by owner address, removed by the release callback of one of the owner's handler records
key-files:
  created: []
  modified:
    - crates/uno-element/src/tool_tip_service.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/tests/tool_tip.rs
    - crates/uno-xaml/tests/resources.rs
    - crates/uno-capi/tests/capi.rs
key-decisions:
  - A tooltip registration ends when the property changes or the owner is freed, not when the owner leaves the tree.
  - The tooltip service attaches its root handler on the first hover or keyboard focus, so entering the tree costs elements nothing.
requirements-completed: [CTRL-02, CTRL-04]
coverage:
  - id: D1
    description: A tooltip set as a property opens on hover and keyboard focus, also from a style and a binding
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/tool_tip.rs#tool_tip_property::tool_tip_set_as_a_property_opens_on_hover_and_keyboard_focus"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/tool_tip.rs#tool_tip_property::tool_tip_from_a_style_setter_follows_the_style"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/tool_tip.rs#tool_tip_property::tool_tip_from_a_binding_follows_the_source"
        status: pass
    human_judgment: false
  - id: D2
    description: Tooltips from loaded XAML, x:Uid and a C host open
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/resources.rs#tool_tip_from_xuid_opens_a_tool_tip"
        status: pass
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#tool_tip_property_set_by_the_host_opens_the_tool_tip"
        status: pass
    human_judgment: false
  - id: D3
    description: A tooltip works after its page came back, and is freed with its owner
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/tool_tip.rs#tool_tip_property::tool_tip_opens_again_after_its_page_left_the_tree_and_came_back"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/tool_tip.rs#tool_tip_property::a_dropped_owner_frees_its_tool_tip"
        status: pass
    human_judgment: false
completed: 2026-12-27
---

# Phase 11 Plan 03: Tooltip Registration on the Property Change Summary

**Setting `ToolTipService.ToolTip` now registers its owner through FrameworkElement's property hook, so tooltips from XAML, `x:Uid`, a style, a binding and a C host open like those from `set_tool_tip`.**

## What changed

- `framework_element_property_changed` calls `tool_tip_service::on_tool_tip_changed` for `ToolTipService.ToolTip` (WinUI: `DependencyObject.cpp` 2199-2216, `ToolTipService_Partial.cpp` 1608-1630). `set_tool_tip` only sets the value.
- **Lifetime.** Registrations were in a list that was searched on each hover. They are now in a table by owner address. The release callback of the owner's `PointerEntered` handler removes the entry when the owner is freed.
- **Leaving the tree.** The tooltip closes and the timer stops, but the registration stays. The leave step looks up only the leaving element, instead of filtering every registration.
- **Root handler.** The `PointerMoved` handler of the content root is attached on the first hover or keyboard focus. WinUI also does this late (`ToolTip_Partial.cpp:612`). `live_tree::enter` is unchanged.
- **Nested changes.** After the old tooltip closes, and again after the new value is converted, the code checks that the value is still current and that nothing registered. No borrow is held while a tooltip closes.

## Commits

| Commit | Content |
|---|---|
| 9bbe6078 | test: a tooltip set as a property never opens |
| 337ac7e4 | fix: the property registers its owner |
| 063bb041 | test: tooltips from markup, `x:Uid` and a C host |

## Red tests (run on the code before the fix)

- `uno-element --test tool_tip`: all 13 tests then in the new module `tool_tip_property` failed, because the owner had no registration, no tooltip opened, or clearing the property left the old registration. The AppBarButton test is one of them. The test for an object that is not a FrameworkElement failed because `set_tool_tip` registered it.
- `uno-xaml --test resources`: `tool_tip_attribute_opens_a_tool_tip`, `tool_tip_property_element_opens_the_tool_tip_of_the_markup` and `tool_tip_from_xuid_opens_a_tool_tip` failed with "the loaded value registers the Button".
- `uno-capi --test capi`: `tool_tip_property_set_by_the_host_opens_the_tool_tip` failed with "the property registers the Button".

Two tests changed after their red run:

- `nested_owners_registered_off_the_tree_use_the_handler_of_their_root` still failed after the fix, because it entered the inner owner directly (see "Open"). It now enters the outer owner first. With the root attachment removed it fails, so it does test that.
- The C ABI test's helper could read an object only once. It now clears its probe property.

`the_first_hover_closes_a_tool_tip_that_the_app_opened_before_it` was added with the fix. It guards the later root attachment, and it fails if the first hover clears the list of open tooltips.

## Existing test changed

`owner_removed_from_tree_stops_timer_closes_tooltip_and_releases_owner` expected no handlers after the owner left the tree. It now expects the six handlers to stay. In WinUI only `OnToolTipChanged` (`ToolTipService_Partial.cpp:1608-1630`) unregisters a FrameworkElement; the other caller of `UnregisterToolTip` is `CHyperlink`. The rest of the test is unchanged: the tooltip closes, the timer stops and the owner is freed.

## Deviations from Plan

1. **The AppBarButton test uses `KeyboardAcceleratorTextOverride`, not a `KeyboardAccelerator`.** `KeyboardAccelerator::GetStringRepresentation` is not ported (`tracking/deviations/08-13-command-bar.md`, item 6), so an accelerator alone gives no text and no tooltip. With the override text "Ctrl+S" the button opens "Save (Ctrl+S)". 11-08 has to use the override property too.
2. **No code runs when an owner enters the tree.** The plan asked to connect the root handler then. Doing it on the first hover or focus gives the same result, is closer to WinUI and costs other elements nothing.
3. **Three listed files did not change.** `slider.rs` and `info_bar.rs` still call `set_tool_tip`. `created.rs` keeps its counts. No file outside the plan's list changed.

## Commands and results

| Command | Result |
|---|---|
| `cargo test -p uno-element` | 3029 passed, 0 failed, 1 ignored (`tool_tip`: 70 passed) |
| `cargo test -p uno-xaml` | 232 passed |
| `cargo test -p uno-capi` | 67 passed |
| `cargo test -p uno-xamlc --test created_controls --test theme_units` | 4 and 24 passed |
| `cargo test -p uno-theme-fluent` | all passed |
| `cargo test -p catalog --test goldens_catalog --test catalog_pages --test compiled_popups --test catalog_focus --test catalog_a11y` | 14, 26, 0, 7 and 11 passed; no golden changed. `compiled_popups` has no tests in this configuration |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 |

`cargo fmt --check` was not run: the repo has no rustfmt configuration and CI does not check the format. The full workspace suite and `port-status` are left to the orchestrator. `Cargo.lock` is unchanged.

## Open (not caused by this plan, not fixed)

- **Nested owners.** If the pointer enters an inner owner directly, without crossing the outer owner first, the outer tooltip does not open when the pointer moves back to the outer owner. WinUI's `OnOwnerPointerEntered` adds every entered owner to the nested list before it decides which one to show. The port returns first when an inner owner is already current.
- **Hyperlink.** A tooltip on an inline `Hyperlink` never opens. WinUI registers it from `CHyperlink` (`Hyperlink.cpp` 473 and 814), a path that is not ported.

## Self-Check: PASSED

The three commits are ancestors of HEAD, and all modified files exist.

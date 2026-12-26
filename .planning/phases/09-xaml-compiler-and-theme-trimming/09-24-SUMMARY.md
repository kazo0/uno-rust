---
phase: 09-xaml-compiler-and-theme-trimming
plan: "24"
subsystem: element
tags: [loaded, loading, lifecycle, events, layout, frame]
requires:
  - phase: "09-18"
    provides: FrameworkElement::LOADING raised from the first live measure
  - phase: "02-13"
    provides: The event manager, the Loaded list and the deferred Unloaded queue
provides:
  - prepare_frame drains Unloaded, lays out, raises Loaded for its root and lays out again
  - The dispatcher work item raises Loaded only for content roots with clean layout
affects: ["09-22"]
actuals:
  tokens: 19151
  tasks: 2
  commits: 7
  plan_head_before: 4d4d7797ac70c002b93a9edc92325379937a382e
  plan_head_after: 1add8f1c96903d79bf6abf554fb0f8040be56525
tech-stack:
  added: []
  patterns: [list entries with increasing ids, so a pass keeps its place across re-entrant removals]
key-files:
  created:
    - crates/uno-host-headless/tests/loaded_after_layout.rs
  modified:
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/layout_manager.rs
    - crates/uno-element/src/popup_root.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/tests/loading_event.rs
    - crates/uno-element/tests/navigation_view.rs
    - tracking/deviations/09-18-loaded-before-first-layout.md
key-decisions:
  - Raise Loaded in the frame; the work item only covers roots that are already laid out.
  - Raise per content root, because each root has its own frame in the port.
  - The public update_layout enqueues the work item when Loaded entries still wait; the frame's own passes do not.
requirements-completed: []
coverage:
  - id: D1
    description: On every host an element gets Loading, then Loaded, and Loaded sees its template and size
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-host-headless/tests/loaded_after_layout.rs"
        status: pass
      - kind: integration
        ref: "crates/uno-host-win32/tests/element_host.rs#a_pump_before_the_first_frame_raises_nothing_and_loaded_sees_the_window_size"
        status: pass
      - kind: integration
        ref: "crates/uno-host-wasm/src/lib.rs#an_element_gets_loading_then_loaded_and_the_page_goes_idle"
        status: pass
      - kind: integration
        ref: "crates/uno-capi/tests/host_contract.rs#window_frame_raises_loading_then_loaded_with_or_without_a_pump_before_it"
        status: pass
    human_judgment: false
  - id: D2
    description: Several roots, popups, moved elements, handlers that pump or change the tree, and idle cost
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/loading_event.rs"
        status: pass
    human_judgment: false
  - id: D3
    description: NavigationView sets the SplitView DisplayMode from OnLoaded without the port's own flag
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/navigation_view.rs#split_view_display_mode_is_set_by_the_first_frame, #split_view_display_mode_is_set_when_a_collapsed_navigation_view_is_shown"
        status: pass
    human_judgment: false
duration: 40 min
completed: 2026-12-25
status: complete
---

# Phase 9 Plan 24: Loaded After Layout Summary

**Every host's frame now lays out, raises `Loaded` for its content root and lays out again, so an app's Loaded handler runs after Loading, the template and the first layout. 09-22 can move x:Bind initialisation to Loading.**

## Open: a storyboard begun by a Loaded handler starts one frame late

An app that begins a fade-in from a Loaded handler now shows one frame with the un-animated value. A probe on the WASM host with a fade from 0.25 to 1.0 gave these opacities:

| | First frame | Second frame |
|---|---|---|
| Before this plan | 0.25 | 0.262 |
| Now | 1.0 | 0.25 |

- **Cause:** the frame ticks the animations once, before layout, and Loaded now runs after that tick.
- **WinUI:** it ticks the newly added timelines a second time, after layout (xcpcore.cpp:6247-6270). The port never had that second tick.
- **Why it is not fixed here:** the second tick belongs in `uno-anim`, which this plan does not cover. It would also start storyboards begun from layout or Rendering a frame earlier, which could move goldens.
- **Recorded in:** difference (3) of `tracking/deviations/09-18-loaded-before-first-layout.md`, and pinned by `a_storyboard_begun_by_a_loaded_handler_starts_on_the_next_frame`.

It does not affect 09-22, but it needs a decision or a follow-up plan.

## Implementation

- `prepare_frame` drains Unloaded after the animation tick, lays out, raises Loaded, and lays out again only if an entry was due. All four frame paths go through it. No host code changed.
- `raise_loaded_events` raises the entries of the roots it is given, plus entries with no root. The others keep their place in the list.
- The dispatcher work item still drains Unloaded, then raises Loaded for roots whose layout is clean. It never enqueues itself again.
- Nothing is raised while a layout pass or a measure or arrange callout runs.
- The Loaded list gives each entry an increasing id. A pass resumes from the last id, so handlers and nested passes can remove entries safely.
- NavigationView's `loaded` flag and the block in `navigation_view_on_apply_template` are gone. `OnLoaded` applies the deferred display mode, as in WinUI.

## Test-first record

**Task 1** (`943e01aa`): five of the six headless tests failed at the base commit.

| Test | Failure at the base commit |
|------|----------------------------|
| content set before the first frame | Loaded, then Loading |
| child added between frames | Loaded, then Loading |
| handler sees size and template | width 0, template false |
| size set by a Loaded handler | the handler saw width 0, not 200 |
| child added by a Loaded handler | the panel got Loaded before Loading |

The collapsed-element test passed already; WinUI's order there did not change. The size test failed on what the handler saw. Its second assertion would have passed before, because the handler ran ahead of the only layout.

**Task 2:** the host and `loading_event` tests were written after Task 1, then run against the old `uno-element` sources:

- The Win32, WASM and C ABI tests failed, and so did 8 of the 9 new `loading_event` tests. The ninth, an element added from Rendering, describes behaviour that did not change.
- With only the layout guard removed, the two tests that pump from a Loading handler fail.

**NavigationView:** with the old raise and no workaround, `split_view_display_mode_is_set_by_the_first_frame` failed: the SplitView was Overlay, not CompactOverlay. With the new raise it passes. The case that shows this is top mode with a hidden pane. In the left modes SizeChanged sets the mode anyway, so they never needed the workaround. With the workaround put back, the collapsed test fails: it expects WinUI's Overlay and gets CompactOverlay.

## Existing tests changed

Every one expected Loaded from a pump with no layout before it. WinUI raises Loaded only after `UpdateLayout` (winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6121, 6166-6177). Each now lays out before that pump. All assertions are unchanged.

| File | Tests |
|------|-------|
| `loaded_order.rs` | `enter_is_synchronous_pre_order_and_loaded_waits_for_the_pump`, `loaded_handlers_added_while_live_fire_in_registration_order_on_the_next_request`, `child_added_by_a_loaded_handler_is_loaded_in_the_same_pump`, `content_of_a_live_content_control_enters_and_leaves`, `moving_a_child_between_live_parents_raises_unloaded_then_loaded`, `setting_the_same_root_visual_again_is_a_no_op` |
| `lifetime.rs` | `wide_10k_live_children_detach_pump_drop_to_baseline`, `deep_10k_live_chain_on_a_256_kib_stack_drops_to_baseline`, `weak_ctx_handler_does_not_keep_its_element_alive_and_releases_once` |
| `icons.rs` | the `load` helper (four `animated_icon_tests` failed without it), `when_ancestor_state_changes_then_icon_state_follows`, `when_unloaded_from_ancestor_with_state_then_not_rooted_by_ancestor` |
| `xaml_root.rs` | `when_loaded_matches_window_root` and its comment |

- The first full run failed exactly the tests the plan listed: 15 failures. `setting_the_same_root_visual_again_is_a_no_op` passed without the edit, but then checked nothing about Loaded.
- The deep test also collapses its top element, so measure does not recurse 10,000 levels. A collapsed element is not measured (uielement.cpp:4065-4078), and Loaded is still raised below it. The stack size is unchanged.
- No test outside uno-element had to change its expectation.

## Commits

1. `943e01aa` test: failing headless tests
2. `3b1649c4` feat: raise Loaded after layout in the shared frame (Task 1)
3. `b1d737df` test: the order on every host and with several roots
4. `65ccc2de` fix: drop the NavigationView workaround
5. `2178417d` docs: deviation records
6. `0b81a445` docs: the first version of this summary
7. `1add8f1c` test: storyboards begun by Loaded, and the hidden top pane

## Deviations from Plan

**1. `update_layout` enqueues the work item now.** The plan made this conditional on a failing test outside uno-element, and none failed. It is needed anyway: the first pump uses up the work item while the root is dirty, so entries laid out by a direct `update_layout` call would have waited for a frame. The frame's own passes use the internal `layout_pass` and enqueue nothing. Test: `loaded_that_waits_for_an_update_layout_call_is_raised_by_the_next_pump`.

**2. `raise_loaded_events` returns whether an entry was due**, not whether a pass ran. If only another root's entries are pending, the frame does not lay out twice.

**3. The golden tests ran before Task 1 was committed**, not only after Task 2, because Task 1 is what moves the handlers.

## Behaviour to know about

- NavigationView in top mode with a hidden pane, collapsed when it loads and shown later, keeps the SplitView's default Overlay mode. That is what NavigationView.cpp does (`OnLoaded` has already run, and `UpdateAdaptiveLayout` returns at once in top mode, 1414-1418). The old workaround set CompactOverlay. `split_view_display_mode_is_set_when_a_collapsed_navigation_view_is_shown` covers it.
- A foreign host that only calls `uno_pump` gets no Loaded. The `uno_window_frame` doc comment and `uno_generic.h` say so.

## Verification

| Check | Result |
|-------|--------|
| `cargo test -p uno-host-headless --test loaded_after_layout` | exit 0: 6 passed |
| `cargo test -p uno-element -p uno-theme-fluent --no-fail-fast` | exit 0: 3,174 passed, 0 failed, 1 ignored |
| `cargo test -p uno-props --no-fail-fast` | exit 0: 122 passed |
| `cargo test -p uno-host-headless -p uno-host-win32 -p uno-host-wasm -p uno-capi --no-fail-fast` | exit 0: 209 passed (210 with the test from commit 7; only `uno-host-wasm` was rerun) |
| `cargo test -p uno-xaml -p uno-xamlc --no-fail-fast` | exit 0: 460 passed |
| `cargo test -p catalog --no-fail-fast` | exit 0: 65 passed |
| `cargo test -p hello --test combined` | exit 0: 3 passed |
| `cargo test -p catalog --features compiled --test goldens_catalog --test compiled_theme_flip` | exit 0: 14 passed |
| `cargo xtask image-diff --all` | exit 0: 84 goldens, 0 failed |
| `cargo xtask image-diff --compare-dirs ... --only=catalog-` | exit 0, no failures |
| `cargo xtask capi-header-check` | exit 0: ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask core-purity`, `cargo xtask stub-gate` | exit 0 |
| `grep -c 'data\.loaded'` in `navigation_view.rs` | 0 |
| `grep -c 'raise_loaded_events'` in `composition_target.rs` | 1 |
| `git diff --stat` on `Cargo.lock`, goldens, image policies, size budget | empty |

The 84 golden candidates and the 65 compiled ones, rendered with the final sources, are byte-identical to those the main checkout rendered earlier today, before this plan.

**Not run here:** the browser goldens, which run only in CI (`wasm-browser`), and `cargo xtask port-status --check`, which needs a full test log.

BIND-03 is left out of `requirements-completed`, because 09-22 still has to move x:Bind to Loading.

No threat surface beyond the plan's model. No stubs.

## Self-Check: PASSED

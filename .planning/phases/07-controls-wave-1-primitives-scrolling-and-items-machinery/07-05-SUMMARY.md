---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 05
subsystem: navigation
tags: [frame, page, navigation-history, navigation-cache, page-stack-entry, template-contract, ported-tests, uno-element]

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-01 automation peer slot, window_root_children and the no-peer walk
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-02 data-driven template-contract suite and contract/*.json format
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-10 navigation family vtable registry and API-model Frame/Page/PageStackEntry
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-12 test queue ownership (port-status --closed-phase 07-05)
  - phase: 06-xaml-loader-fluent-theme-and-readiness-gate
    provides: 06-10 Page vtable and foreign-vtable activation hook
provides:
  - Frame control (Frame_Partial.cpp) with Navigate/NavigateToType/GoBack/GoForward, events and page override dispatch
  - NavigationHistory, PageStackEntry, PageStackEntryTrackerCollection and NavigationCache
  - GetNavigationState/SetNavigationState bounded serialization round-trip
  - Page Frame/NavigationCacheMode properties, PageOverrides table and Uno Page.OnLoaded default focus
  - Frame default generic.xaml style and contract/Frame.json
  - 32 frame_navigation tests (tracer, Given_Frame unit/runtime rows, FocusManager navigation rows)
affects: [07-03, 08-01, 08-04]

actuals:
  tokens: 43972
  tasks: 3
  commits: 3
plan_head_before: 5539108288ea416a731e710dccb312a7002a69cc
plan_head_after: 4bb4e2bcf26975957d1039b468e18e8c84eafb7d

tech-stack:
  added: []
  patterns:
    - "Frame state lives in ControlData::extra as Rc<RefCell<FrameData>>; no FrameData borrow is held across handlers, page overrides or activation (ADR 0003)"
    - "BackStack/ForwardStack/SourcePageType/CurrentSourcePageType are class data: the model types them IVector/TypeName which the value system cannot store"
    - "Page overridables dispatch through a PageOverrides table on ClassVTable::overrides via overrides_chain"
    - "Dynamic Page subclasses register a foreign vtable that names the inherited validate_set/on_property_changed/for_each_child/drain_class_data slots (hooks are not chained)"
    - "Navigation state parser is parse-first: a malformed/truncated/oversized/unknown-type/non-Page state returns InvalidState and leaves the history untouched"

key-files:
  created:
    - crates/uno-element/src/navigation/frame.rs
    - crates/uno-element/src/navigation/navigation_history.rs
    - crates/uno-element/src/navigation/navigation_cache.rs
    - crates/uno-element/src/navigation/page_stack_entry.rs
    - crates/uno-element/src/navigation/page_stack_entry_tracker_collection.rs
    - crates/uno-element/tests/frame_navigation.rs
    - crates/uno-theme-fluent/tests/contract/Frame.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/Frame/Given_Frame.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Frame.cs.json
    - .planning/phases/07-controls-wave-1-primitives-scrolling-and-items-machinery/deferred-items.md
  modified:
    - crates/uno-element/src/page.rs
    - crates/uno-element/src/navigation/mod.rs
    - crates/uno-element/src/lib.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json

key-decisions:
  - "Frame's default style is code-built from WinUI generic.xaml:11929-11950 and registered in framework_generic at Frame creation because the Fluent corpus carries no Frame style"
  - "The Frame template registers its ContentPresenter under the name ContentPresenter so the template-contract suite can address it (generic.xaml leaves it unnamed)"
  - "BackStack/ForwardStack are kept in FrameData class data (VALUE_KIND_NAMED IVector properties reject Value::Object in the property store) and exposed through PageStackEntryTrackerCollection"
  - "NavigationCacheMode.Required pages live in an unbounded permanent map; Enabled pages in a CacheSize-bounded LRU list; Disabled never cached; Page setting Disabled removes the page from the cache"
  - "NavigationFailed handled returns Ok(false) and restores the previous content; unhandled returns Err (WinUI raises NavigationFailed only from ChangeContent failures, not activation failures)"
  - "SetNavigationState parses the whole state before clearing history so a malformed state never partially mutates the stacks; strings are length-prefixed in UTF-8 bytes"
  - "Page.OnLoaded gives default focus to the page's first focusable element when the window is active and nothing is focused (Uno Page.mux.cs:29-72), required by the two ported FocusManager rows"
  - "Runtime Given_Frame rows needing async yield or managed exceptions are dispositioned n/a with reasons; all other unit and runtime rows are ported"

patterns-established:
  - "Navigation family vtables slice is sorted [Frame(281), PageStackEntry(861)] and chained into find_vtable"

requirements-completed: [APP-02, CTRL-01, CTRL-04]

coverage:
  - id: D1
    description: "Frame.Navigate activates a Page subclass through activate_type, raises Navigating/Navigated/NavigationStopped/NavigationFailed and calls Page overrides in WinUI order; Frame and Page create no automation peer"
    requirement: "APP-02"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#tracer_navigate_activates_page_and_raises_events"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_navigating_cancels"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#frame_and_page_have_no_automation_peer_and_walk_reaches_content"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_navigating_between_pages"
        status: pass
    human_judgment: false
  - id: D2
    description: "Back/forward stacks, app stack edits, CanGoBack/CanGoForward/BackStackDepth/CacheSize/IsNavigationStackEnabled, NavigationCacheMode caching and LRU eviction; Frame template contract"
    requirement: "APP-02"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_back_stack_then_go_back"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_back_stack_entry_removed_by_app_updates_can_go_back"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_required_cache_reuses_page"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_enabled_cache_is_bounded_by_cache_size_with_lru"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test template_contract"
        status: pass
      - kind: integration
        ref: "cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D3
    description: "GetNavigationState/SetNavigationState round-trip with a bounded parser (1 MiB cap, length checks, Page-assignable types only) and ported Given_Frame + FocusManager navigation rows"
    requirement: "APP-02"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_navigation_state_round_trips"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_set_navigation_state_rejects_malformed_state"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_page_navigates_focus_without_outer_wrapper"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/frame_navigation.rs#when_page_navigates_back_without_outer_wrapper"
        status: pass
      - kind: integration
        ref: "cargo xtask port-status --check --closed-phase 07-05 (no 07-05 violations; exits 1 on two pre-existing 07-07 rows, see Issues Encountered)"
        status: pass
    human_judgment: false

duration: 15 min
completed: 2026-12-19
status: complete
---

# Phase 7 Plan 05: Frame/Page navigation, history stacks, page cache and navigation state Summary

**Frame/Page navigation with the ported NavigationHistory, NavigationCache, PageStackEntry and tracker collection, a bounded navigation-state round-trip parser, the Frame generic.xaml contract, and 32 navigation tests covering the ported Given_Frame and FocusManager rows.**

## Performance

- **Duration:** about 15 min
- **Completed:** 2026-12-19T08:02Z
- **Tasks:** 3
- **Files modified:** 14 (plus 3 new inventories and deferred-items.md)

## Accomplishments

- `navigation/frame.rs`: Frame vtable (ContentControl subclass, no automation peer slot), `Frame::navigate`/`navigate_with_transition_info`/`navigate_to_type`/`go_back`/`go_back_with_transition_info`/`go_forward`/`set_source_page_type`/`get_navigation_state`/`set_navigation_state`/`set_navigation_state_with_navigation_control`, plus the `BackStack`/`ForwardStack`/`CanGoBack`/`CanGoForward`/`BackStackDepth`/`CacheSize`/`IsNavigationStackEnabled` accessors. Navigating/Navigated/NavigationStopped/NavigationFailed payloads are plain Rust args structs on the `RoutedEventArgs` payload slot.
- WinUI ordering (`Frame_Partial.cpp`): Navigating (cancellable) → old page OnNavigatingFrom → activation/cache → Content → CommitNavigation → Navigated → old page OnNavigatedFrom → new page OnNavigatedTo. Re-entrant navigation from handlers/overrides returns `Ok(false)` and is ignored.
- `navigation/navigation_history.rs`: back/forward stack management, CommitNavigation, SetNavigationState/GetNavigationState in WinUI's comma/length format. The parser is bounded (1 MiB cap, checked lengths and indices, entry types must resolve to Page-assignable types before activation, `InvalidState` on every malformed/truncated/unknown/non-Page input, no unwrap) and parse-first so failures leave history untouched.
- `navigation/navigation_cache.rs`: Required (permanent), Enabled (transient LRU bounded by `CacheSize`, evicted on resize) and Disabled modes; `Page.NavigationCacheMode = Disabled` removes the cached page.
- `navigation/page_stack_entry.rs` + `page_stack_entry_tracker_collection.rs`: `PageStackEntry` (SourcePageType in class data, Parameter/NavigationTransitionInfo in the store, weak frame ownership) and the editable stack collection (validation while navigating or when owned by another frame, frame-pointer maintenance and CanGoBack/CanGoForward/BackStackDepth updates).
- `page.rs`: `Page.Frame`, `Page.NavigationCacheMode`, `PageOverrides` (OnNavigatedTo/OnNavigatingFrom/OnNavigatedFrom) dispatched through `overrides_chain`, content validation/parent sync, and Uno's `Page.OnLoaded` default focus (Page.mux.cs:29-72).
- Frame default style (generic.xaml:11929-11950) registered in the framework generic dictionary, and `crates/uno-theme-fluent/tests/contract/Frame.json` passing the template-contract suite.
- 32 tests in `crates/uno-element/tests/frame_navigation.rs`; both Given_Frame inventories captured and dispositioned; the two FocusManager rows still owned by 07-05 flipped to ported.

## Task Commits

1. **Task 1: Tracer — Frame.Navigate to a Page (APP-02)** — `85c1588` (feat)
2. **Task 2: History stacks, page cache and Frame contract (APP-02)** — `24db63b` (feat)
3. **Task 3: Navigation state round-trip and ported Frame tests (APP-02)** — `4bb4e2b` (feat)

## Verification

- `cargo test -p uno-element --test frame_navigation`: 32 passed.
- `cargo test -p uno-theme-fluent --test template_contract`: 3 passed (includes Frame contract).
- `cargo xtask template-contract --check`: contracts valid.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-05`: no violations for any 07-05 row (all ported rows' Rust tests passed in the workspace run); exits 1 only on two pre-existing `awaiting:07-07` rows in `Given_ItemsControl.cs.json` (see Issues Encountered / deferred-items.md).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical functionality] Page content validation and parent sync**
- **Found during:** Task 1
- **Issue:** `page.rs` had no `validate_set`/`on_property_changed`, so Page content would not parent or enter the live tree.
- **Fix:** `page_validate_set` chains `framework_element_validate_set` + `validate_content`, and `page_property_changed` chains `USER_CONTROL_VTABLE.find_property_changed()` and handles `NavigationCacheMode = Disabled`.
- **Files modified:** `crates/uno-element/src/page.rs`
- **Commit:** `85c1588`

**2. [Rule 3 - Blocking] Frame style registered in the framework generic dictionary**
- **Found during:** Task 2
- **Issue:** The Fluent corpus has no Frame style (WinUI ships it in `generic.xaml`), so the template-contract suite could not apply a template; `template-contract --extract Frame` also cannot find a Fluent Frame XAML.
- **Fix:** Code-built the generic.xaml Frame style (including a `ContentPresenter` named `ContentPresenter` so the contract suite can address the otherwise unnamed part) and registered it under `TYPE_FRAME`; curated `contract/Frame.json` citing `winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:11936`.
- **Files modified:** `crates/uno-element/src/navigation/frame.rs`, `crates/uno-theme-fluent/tests/contract/Frame.json`
- **Commit:** `24db63b`

**3. [Rule 2 - Missing critical functionality] Uno Page.OnLoaded default focus**
- **Found during:** Task 3
- **Issue:** Porting the two FocusManager navigation rows needed the new page's first button to take focus after the old focused button leaves; the engine raised only the focus-clear `GettingFocus(null)`.
- **Fix:** Ported Uno's `Page.OnLoaded` default focus (Page.mux.cs:29-72): when the window is active and nothing is focused, focus the page if focusable else its first focusable element. The tests activate the window to mirror the upstream focused-window fixture.
- **Files modified:** `crates/uno-element/src/page.rs`
- **Commit:** `4bb4e2b`

### Plan-file-list deviations
- Task 3 listed `tracking/upstream-tests/.../Given_FrameworkElement_LayoutSlot.cs.json`; 07-12 had already re-dispositioned its Page row to `awaiting:08-01`, so it was left untouched.
- Task 3 expected seven FocusManager rows for 07-05; 07-12 reassigned five (outer ToggleButton wrappers) to 08-01, leaving two, both now ported.
- `deferred-items.md` was added to the phase directory for the pre-existing 07-07 port-status violation.

## Issues Encountered

- `cargo xtask port-status --check --closed-phase 07-05` exits 1 because two rows in `Given_ItemsControl.cs.json` (`Check_Creation_Count_ItemsSource_After_Load`, `Check_Creation_Count_ItemsSource_Before_Load`) are `awaiting:07-07` while `07-07-SUMMARY.md` already exists at base `5539108`. No 07-05 row is in violation. Left untouched (not this plan's files) and logged in `deferred-items.md`.
- Runtime `Given_Frame` rows `When_Page_Loaded_Navigates_With_Yield` and the three `When_Exception_*` rows are dispositioned `n/a` with reasons (no async yield and no managed exceptions in the synchronous Rust API; handled `NavigationFailed` is covered by `when_navigation_failed_handled_restores_content`).

## Threat Flags

None. The plan's mitigations are satisfied: SetNavigationState is a bounded parser with a 1 MiB cap, length/index checks, Page-assignable type checks and no unwrap (T-07-06); the Enabled cache is bounded by CacheSize with LRU eviction and re-entrant navigation is guarded by `m_isInNavigate` with no FrameData borrow held across callbacks (T-07-07); no package was installed (T-07-SC).

## Known Stubs

None.

## Next Phase Readiness

- Frame/Page navigation, stacks, cache and navigation state are available for later plans (ListView/Frame navigation in 08-04, ToggleButton focus wrappers in 08-01).
- The pre-existing `Given_ItemsControl.cs.json` rows need their owner (07-07) to port or re-disposition them before `port-status --check` can exit 0 repo-wide.

## Self-Check: PASSED
- Created files exist: `navigation/frame.rs`, `navigation_history.rs`, `navigation_cache.rs`, `page_stack_entry.rs`, `page_stack_entry_tracker_collection.rs`, `tests/frame_navigation.rs`, `contract/Frame.json`, both Given_Frame inventories.
- Commits `85c1588`, `24db63b`, `4bb4e2b` are ancestors of HEAD.

# Phase 07 deferred items

Out-of-scope findings logged by executors (not fixed by the plan that found them).

## Found during 07-05 / 07-33 (resolved in wave 3)

- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs.json`
  rows `Check_Creation_Count_ItemsSource_After_Load` and
  `Check_Creation_Count_ItemsSource_Before_Load` were still `awaiting:07-07` after 07-07 completed.
  **Resolved:** 07-21 re-dispositioned both rows to `awaiting:phase8:` (they need a
  ContentControl-container ItemsControl with the test resources' CounterGrid item template and
  container style). `cargo xtask port-status --check` no longer flags them.
  status: acknowledged

## Found during 07-09

- The XAML loader rejects a theme animation as a `Storyboard` child: loading
  `<Storyboard><FadeOutThemeAnimation TargetName="LayoutRoot"/></Storyboard>` fails with
  `Children: InvalidArgument`. The Fluent corpus therefore loads ToolTip's `OpenStates`
  storyboards (and any other template storyboard holding a `*ThemeAnimation`) empty, so
  `contract/ToolTip.json` lists no states. Owner: the `uno-anim` timeline collection /
  `uno-element` theme animation registration (the theme animation vtables are not recognised as
  timelines by the collection's validation). **SC1 exception for ToolTip accepted by the owner
  on 2026-12-19 (07-UAT test 2):** `tracking/deviations/07-09-sc1-tooltip-override.md`; the
  loader defect itself remains open.
  status: acknowledged

## Found during 07-32

- **Queued routed events outlive the binding engine at thread exit:** a thread-local queue of
  `(Strong<DependencyObject>, Vec<HandlerSnapshot>)` (the `VecDeque` destroyed after the
  dispatcher-timer table) still held a bound TextBlock when the stress binary's main thread
  exited after unmounting a page without pumping; dropping it touched the destroyed
  `uno_binding` expression table and aborted (`AccessError`). The stress runner drains with
  `run_until_idle` after unmounting; the core teardown order (the same class as the 07-30 fix)
  is not fixed.
  status: acknowledged

## Found during 07-31

- **RecyclePool teardown order (07-34 code):** the shared recycle pool is torn down after the
  binding engine when a thread exits. A test that leaves bound elements in a template's pool
  crashes the test process on exit; 07-31 dropped one upstream cleanup step to avoid it.
  Needs a fix in the 07-34 recycle-pool teardown order.
  status: acknowledged

## Found during 07-30

- **ViewManager focus pinning not ported** (`UpdateFocusedElement`, `MoveFocusFromClearedIndex`, `FindFocusCandidate`) — 6 upstream rows re-tagged `awaiting:phase8` (UAT item 3, owner decision 2026-12-19).
- **EffectiveViewport does not divide by ScrollViewer visual zoom** — 2 rows parked `awaiting:phase8`.
- **`FrameworkElement.DataContextChanged`** — resolved by 11-07: the event is raised (`crates/uno-element/tests/property_events.rs`), and the row that waited for it is ported. It was tagged `awaiting:phase8` (UAT item 3, owner decision 2026-12-19).
- TLS teardown-order fix was applied to DataTemplate/RecyclePool/phasing tables by 07-30 (resolves the 07-31 recycle-pool note above).
  status: acknowledged

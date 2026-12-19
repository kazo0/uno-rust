# Phase 07 deferred items

Out-of-scope findings logged by executors (not fixed by the plan that found them).

## Found during 07-05 / 07-33 (resolved in wave 3)

- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsControl.cs.json`
  rows `Check_Creation_Count_ItemsSource_After_Load` and
  `Check_Creation_Count_ItemsSource_Before_Load` were still `awaiting:07-07` after 07-07 completed.
  **Resolved:** 07-21 re-dispositioned both rows to `awaiting:phase8:` (they need a
  ContentControl-container ItemsControl with the test resources' CounterGrid item template and
  container style). `cargo xtask port-status --check` no longer flags them.

## Found during 07-09

- The XAML loader rejects a theme animation as a `Storyboard` child: loading
  `<Storyboard><FadeOutThemeAnimation TargetName="LayoutRoot"/></Storyboard>` fails with
  `Children: InvalidArgument`. The Fluent corpus therefore loads ToolTip's `OpenStates`
  storyboards (and any other template storyboard holding a `*ThemeAnimation`) empty, so
  `contract/ToolTip.json` lists no states. Owner: the `uno-anim` timeline collection /
  `uno-element` theme animation registration (the theme animation vtables are not recognised as
  timelines by the collection's validation).

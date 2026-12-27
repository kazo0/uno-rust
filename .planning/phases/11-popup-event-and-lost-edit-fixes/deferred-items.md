# Phase 11 deferred items

Defects found while executing plans that did not cause them.

| Found in | Item | Evidence |
|---|---|---|
| 11-17 | ToolTip and CommandBar/AppBar still nest without a limit when handlers of `Opened` and `Closed` set `IsOpen` in turn. It is the class of T-11-30 and T-11-31. The orchestrator decided not to fix it in this phase. | 11-17-SUMMARY, "Open points": a temporary probe, since deleted, reached its limit of 20 calls for both. |
| 11-18 | A VisualState setter with `Target="Box.Padding"` does not resolve when the state groups are on the content of a UserControl that is written inline in a Page. Not confirmed against WinUI, cause unknown. | 11-18-SUMMARY, "Open points": a temporary test, in strict mode, recorded "did not resolve in the template namescope". A literal value failed as well. With the groups on the root of the page it works. |
| Security audit | The same endless nesting as the first row, by reading only: `PaneOpening`/`PaneClosing` of NavigationView, and a `Flyout.Opening` handler that calls `ShowAt` on its own flyout. | 11-SECURITY.md, T-11-39 |
| Security audit | An ItemsRepeater without a template ends the process when a handler sets the first `ItemTemplate` during a measure pass. By reading only. | 11-SECURITY.md, T-11-40 |
| Verification | Under Fluent the overflow menu of a CommandBar is clipped away and takes no clicks (CTRL-02): the port never sets `OverflowContentClipRect`, which WinUI sets in CommandBar_Partial.cpp 2257. Fixed by quick 261227-f73; the owner decides whether CTRL-02 is ticked. | 11-VERIFICATION.md |
| Verification | A Top NavigationView moves items that do not fit to its overflow menu only after a change of width, not on load (CTRL-03). Fixed by quick task 261227-f74; what still differs from WinUI is in tracking/deviations/261227-f74-top-navigation-overflow.md. | 11-VERIFICATION.md |
| Verification | `ColorAnimationUsingKeyFrames` on `(Shape.Fill).(SolidColorBrush.Color)` has no effect in a visual state (ANIM-02). Cause unknown; whether Fluent templates such as ToggleSwitch are affected was not checked. | 11-VERIFICATION.md |

kind: behaviour
files: crates/uno-element/src/scrolling/scroll_viewer.rs, crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs, crates/uno-styling/src/theme_resource.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp:509-541, 2339, 2616-2715, 4909, 5473-5557, 12950, 14560-14677, 15047-15061; winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp:389-393; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.cs:1056-1145, 1657-1765
reason: the ScrollViewer shows and hides its bars through the indicator states of its template, as WinUI does. It differs where WinUI's own rule would need a timer or a second event, where Uno's reference images show no bar, or where a storyboard would stay behind.
evidence: crates/uno-theme-fluent/tests/scroll_indicators.rs; crates/uno-theme-fluent/tests/flyout_mouse.rs (the two tests ending in _that_hides_itself); crates/uno-styling/tests/theme_resource.rs (a_string_that_does_not_convert_leaves_the_next_base_value)

The delays are WinUI's: 2 s for the mouse and 0.5 s for touch, both from the template. Uno adds a timer of 4 s; the port has no timer.

The port differs from WinUI in these points:

1. **Start of the hide.** The port goes to `NoIndicator` in the call that shows the indicator. WinUI waits for `Completed` of the indicator state's storyboard. That storyboard lasts 0 s in the Fluent template, so the result is the same. A custom template with a longer one is cut short.
2. **Pointer enters.** `PointerEntered` shows nothing. A real mouse sends a move as well.
3. **Focus.** Getting the focus shows nothing, as in Uno. WinUI shows the indicators (2339).
4. **Offset changes** show the bar only while the presenter is in motion (pan, fling, wheel, animated scroll). WinUI shows it for every change (4909). Uno shows nothing for a change by code or key. A panel that scrolls in logical units (`IScrollInfo`) has no motion, so the wheel without a move shows no bar there.
5. **Nothing to scroll.** Only a bar that is visible and has a scrollable size above 0 is shown, as in Uno. WinUI also shows a bar set to `Visible` when all content fits.
6. **Unload** also moves the states to `NoIndicator` and to the collapsed separator, without transitions. WinUI clears the flags only.
7. **`m_showingMouseIndicators`** is not ported. A pan right after a mouse move changes to the touch indicator at once.
8. **Not ported:** blocking of the indicators, which only SemanticZoom uses, and the checks for the root ScrollViewer.
9. **A string behind `{ThemeResource}` that does not convert** to the type of the property is a diagnostic in strict mode, and the property keeps its next base value. In WinUI `SetThemeResourceBinding` fails, and with it the load. Strings that do convert, such as the delays of the template, work as in WinUI.

As in WinUI, and so not a difference: a bar that appears under a resting pointer hides after the delay when the pointer does not move.

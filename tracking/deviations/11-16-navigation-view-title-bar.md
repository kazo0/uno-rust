kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:4498-4674; winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:4757-4866; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationView.cs:4812-5193
reason: the title bar object does not exist in win32, where WinUI skips the same code; the pane title margin acts only for templates from before the top pane; the width of the toggle button with a pane title is a separate function, outside the overlap of the pane buttons that 11-16 fixes.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs (pane_buttons_have_the_margins_and_sizes_of_winui, pane_title_without_a_toggle_button_has_the_margin); crates/uno-element/tests/navigation_view.rs (pane_button_layout_accepts_templates_without_the_parts)

`UpdateTitleBarPadding` and `UpdateBackAndCloseButtonsVisibility` are ported. These points of the title bar and the toggle button are not:

1. There is no `CoreApplicationViewTitleBar`, as in WinUI on win32, where `m_coreTitleBar` is null. `TemplateSettings.TopPadding` stays 0, and `IsTitleBarAutoPaddingEnabled` has no visible effect.
2. `UpdatePaneTitleMargins` acts only for a template without a `TopNavGrid`. It is not ported, so in such a template the pane title can lie under the toggle button.
3. `UpdatePaneToggleSize` is not ported. WinUI gives the toggle button the width `CompactPaneLength` (48, of which 40 are drawn). In the port it has the width of its content, which is 52 without a `PaneTitle` (44 are drawn). With a title it is as wide as its icon and title, where WinUI makes it as wide as the open pane (less 40 px in a minimal pane with a back or close button). So the hover background and the click area end after the title, a title longer than the pane runs over the content, and a closed `LeftMinimal` pane still shows the title beside the toggle button.

The port reads row 1 of `PaneContentGrid` only when it exists. WinUI checks `Size() >= 1`, which lets a grid with one row through to an index error.

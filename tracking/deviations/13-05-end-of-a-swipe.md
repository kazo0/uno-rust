kind: behaviour
files: crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs, crates/uno-element/src/scrolling/scroll_viewer.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.Managed.cs:1236 (OnCompleted); winui@14364e6c src/dxaml/xcp/dxaml/lib/FlipView_Partial.cpp:441 (FlipView::OnScrollViewerViewChanged)
reason: The end of a motion is one final view with the offset where the content stands. An item panel finds its new offset in its measure, so at the end of a motion the port first runs the layout. See the numbered points below.
evidence: crates/uno-element/tests/scroll_viewer.rs: a_release_before_the_layout_ends_once, a_list_that_goes_away_in_the_last_layout_ends_once, a_change_view_in_the_last_layout_wins, a_motion_that_ends_inside_a_layout_ends_once

1. **The layout before the final view.** Uno has no item panel under its managed presenter, and WinUI's DirectManipulation component reports its end by itself. Without the layout the final view had the offset of the last measure, a second one followed with the right offset, and FlipView went back to the page of the first. Views that come from this layout are intermediate. Nothing is run when the panel already stands at the offset that was asked for.
2. **A motion that ends inside a layout** starts no second one: the measure that follows publishes the final view.
3. **A press, an unload, a wheel notch, a key or a `ChangeView` that stops a motion** runs no layout. The final view then has the offset that is known, as before.

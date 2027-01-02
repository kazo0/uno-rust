kind: behaviour
files: crates/uno-element/src/layout_manager.rs, crates/uno-element/src/ui_element.rs
upstream: winui@14364e6c src/dxaml/xcp/core/layout/LayoutManager.cpp:165-214; src/dxaml/xcp/core/inc/LayoutManager.h:150
reason: WinUI allows 250 levels of Measure and of Arrange inside each other. At the next level the layout fails and the app gets an error. The port lays out 250 levels too, leaves out the elements below, tells the app once through UnhandledException and draws the rest. The error comes again only after a layout of this window left nothing out.
evidence: crates/uno-element/tests/layout_limits.rs (the_last_level_of_the_limit_is_laid_out, runaway_one_level_more_than_the_limit, runaway_deep_tree, runaway_deep_tree_that_moves_up)

An element that is left out has the size 0 by 0, and the elements below it have no place. They are laid out as usual when they stand higher in the tree later.

Three differences in the count:

- WinUI counts Measure and Arrange apart from each other. The port counts them together, because a measure can run inside an arrange and both use the same stack.
- WinUI counts an element only while it measures or arranges itself. The port also counts an element that only passes the layout on to a child that changed, because that is a call inside a call too.
- The port stops earlier when the layout uses more than 512 KiB of stack, half of the main stack on Windows. In a release build 250 levels of Border use 252 KB, of Grid 403 KB and of ContentControl with its template 251 KB, so the levels come first. In a debug build 250 nested Borders use 320 KB, and about 189 nested Grids reach the limit in bytes.

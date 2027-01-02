kind: behaviour
files: crates/uno-element/src/variable_sized_wrap_grid_occupancy_map.rs, crates/uno-element/src/variable_sized_wrap_grid.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_OccupancyMap.cpp:32-158, src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.cpp:231-331
reason: WinUI makes a map with a cell for each place that the item size or the spans ask for, so a tiny ItemWidth or a huge ColumnSpan fills the memory or runs for hours. The port has two limits. A line has at most 65,536 places, or as many as there are items when there are more of them (`MAX_LINE`). A map has at most 4,194,304 cells, which are 16 MB (`MAX_CELLS`), so it has at most that number divided by the places of a line as lines.
evidence: crates/uno-element/tests/panels_vswg.rs (huge_spans_need_little_memory, only_an_item_that_does_not_fit_is_cut, a_cut_is_recorded_again_after_ordinary_numbers; ordinary_grids_are_as_before compares 2,000 grids with the map from before)

A panel below both limits has the layout of WinUI. Above them a longer line wraps at `MAX_LINE`. An item that reaches over the last line of the map gets an equal share of the lines that are not used yet, and at least one line, so the first huge item does not take the place of the others. An item that finds no place is not shown, as in a panel that is full. The panel then has one diagnostic record (`NumberReplaced`), and the next one only after a layout without a cut.

Three more things differ from WinUI's code and change no result: a map stores only the lines that are used, a line is never longer than the sum of the spans, and the search looks only at the cells of its own line. An item that covers a cell of a later line behind the cursor covers the cell in this line too.

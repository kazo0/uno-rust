//! `Microsoft.UI.Xaml.Controls.VariableSizedWrapGrid` occupancy map and block.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_OccupancyMap.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.h:33-230
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/VariableSizedWrapGrid/VariableSizedWrapGrid.OccupancyMap.mux.cs
//!
//! `OccupancyMap` always arranges items in its internal row/column orientation (rows are the
//! direct dimension of the panel's `Orientation`); the public entry points swap spans when the
//! panel is horizontal (`VariableSizedWrapGrid_OccupancyMap.cpp:396-423`). So in this file a row is
//! a place within a line of the panel and a column is a line, for both orientations.
//!
//! The map needs memory for its items and not for its numbers (T-03-39, T-28-18): a column is
//! stored when an item stands in it, and [`MAX_LINE`] and [`MAX_CELLS`] limit what the spans and the
//! size of the panel can ask for. WinUI has no such limit, see
//! `tracking/deviations/28-06-cells-of-a-wrap-grid.md`.

use uno_types::{Rect, Size};

/// The most rows (places in one line) of a map that has fewer items than that.
pub const MAX_LINE: u32 = 65_536;
/// The most cells of a map, 16 MB. It has at most this number divided by its rows as columns.
pub const MAX_CELLS: u32 = 4_194_304;

/// `KeyNavigationAction` enum values (`KeyNavigationAction` in the API model).
pub const KEY_NAVIGATION_NEXT: i64 = 0;
pub const KEY_NAVIGATION_PREVIOUS: i64 = 1;
pub const KEY_NAVIGATION_FIRST: i64 = 2;
pub const KEY_NAVIGATION_LAST: i64 = 3;
pub const KEY_NAVIGATION_LEFT: i64 = 4;
pub const KEY_NAVIGATION_RIGHT: i64 = 5;
pub const KEY_NAVIGATION_UP: i64 = 6;
pub const KEY_NAVIGATION_DOWN: i64 = 7;

/// `VariableSizedWrapGrid::OccupancyBlock` (`VariableSizedWrapGrid_Partial.h:39-97`). WinUI chains
/// blocks of 50 columns; this is one list, which grows with the columns that are used.
pub struct OccupancyBlock {
    max_row: u32,
    max_col: u32,
    /// `m_pOccupancyArray`: column after column, each with `max_row` element indices. 0 is a free
    /// cell, and so is one that is not stored yet.
    occupancy_array: Vec<u32>,
}

impl OccupancyBlock {
    /// `OccupancyBlock::CreateOccupancyBlock` (`VariableSizedWrapGrid_OccupancyMap.cpp:32-61`).
    pub fn create_occupancy_block(max_row: u32, max_col: u32) -> OccupancyBlock {
        OccupancyBlock { max_row, max_col, occupancy_array: Vec::new() }
    }

    fn index_of(&self, row_index: u32, col_index: u32) -> Option<usize> {
        (col_index < self.max_col && row_index < self.max_row)
            .then(|| col_index as usize * self.max_row as usize + row_index as usize)
    }

    /// `OccupancyBlock::SetItem` (`VariableSizedWrapGrid_OccupancyMap.cpp:77-92`).
    pub fn set_item(&mut self, row_index: u32, col_index: u32, element_index: u32) {
        let Some(index) = self.index_of(row_index, col_index) else {
            return;
        };
        let cells = &mut self.occupancy_array;
        if index >= cells.len() {
            let needed = (col_index as usize + 1) * self.max_row as usize;
            if needed > cells.capacity() {
                let grown = (cells.capacity() * 2).min(MAX_CELLS as usize).max(needed);
                cells.reserve_exact(grown - cells.len());
            }
            cells.resize(needed, 0);
        }
        cells[index] = element_index;
    }

    /// `OccupancyBlock::IsOccupied` (`VariableSizedWrapGrid_OccupancyMap.cpp:96-110`).
    pub fn is_occupied(&self, row_index: u32, col_index: u32) -> bool {
        self.get_item(row_index, col_index) != 0
    }

    /// `OccupancyBlock::GetItem` (`VariableSizedWrapGrid_OccupancyMap.cpp:113-129`): 0 (empty)
    /// for an out-of-range cell.
    pub fn get_item(&self, row_index: u32, col_index: u32) -> u32 {
        self.index_of(row_index, col_index)
            .and_then(|index| self.occupancy_array.get(index).copied())
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Default)]
struct MapLocation {
    col_index: u32,
    row_index: u32,
}

/// `VariableSizedWrapGrid::OccupancyMap` (`VariableSizedWrapGrid_Partial.h:103-230`).
pub struct OccupancyMap {
    is_horizontal_orientation: bool,
    max_col: u32,
    max_row: u32,
    current_row_index: u32,
    current_column_index: u32,
    item_size: Size,
    occupancy_block: OccupancyBlock,
    element_location: Vec<MapLocation>,
    element_count: u32,
    /// The rows and the columns that are used by now.
    max_used_row: u32,
    max_used_col: u32,
    /// [`MAX_CELLS`] gives the map fewer columns than it was asked for.
    fewer_columns: bool,
    is_cut: bool,
}

impl OccupancyMap {
    /// `OccupancyMap::CreateOccupancyMap` (`VariableSizedWrapGrid_OccupancyMap.cpp:182-210`), with
    /// the limits [`MAX_LINE`] and [`MAX_CELLS`].
    pub fn create_occupancy_map(
        max_row: u32,
        max_col: u32,
        is_horizontal_orientation: bool,
        item_size: Size,
        item_count: u32,
    ) -> OccupancyMap {
        let most_rows = MAX_LINE.max(item_count);
        let is_cut = max_row > most_rows;
        let max_row = max_row.clamp(1, most_rows);
        let most_columns = (MAX_CELLS / max_row).max(1);
        let fewer_columns = max_col > most_columns;
        let max_col = max_col.min(most_columns);
        OccupancyMap {
            is_horizontal_orientation,
            max_col,
            max_row,
            current_row_index: 0,
            current_column_index: 0,
            item_size,
            occupancy_block: OccupancyBlock::create_occupancy_block(max_row, max_col),
            element_location: vec![MapLocation::default(); item_count as usize],
            element_count: item_count,
            max_used_row: 0,
            max_used_col: 0,
            fewer_columns,
            is_cut,
        }
    }

    /// Whether a limit of the map changed the place or the size of an item.
    pub fn is_cut(&self) -> bool {
        self.is_cut
    }

    /// `OccupancyMap::GetCurrentElementIndex` (`VariableSizedWrapGrid_OccupancyMap.cpp:213-221`).
    pub fn get_current_element_index(&mut self) -> u32 {
        self.occupancy_block
            .get_item(self.current_row_index, self.current_column_index)
    }

    /// `OccupancyMap::UpdateElementCount` (`VariableSizedWrapGrid_OccupancyMap.cpp:223-229`).
    pub fn update_element_count(&mut self, element_count: u32) {
        self.element_count = element_count;
    }

    /// `OccupancyMap::SetCurrentItem` (`VariableSizedWrapGrid_OccupancyMap.cpp:233-254`): sets the
    /// current row/column from the element's stored top-left location.
    pub fn set_current_item(&mut self, element_index: u32) -> bool {
        self.current_column_index = 0;
        self.current_row_index = 0;

        if self.element_count > element_index {
            let point = self.element_location[element_index as usize];
            self.current_column_index = point.col_index;
            self.current_row_index = point.row_index;
            true
        } else {
            false
        }
    }

    /// `OccupancyMap::GetCurrentItemRect` (`VariableSizedWrapGrid_OccupancyMap.cpp:259-355`).
    pub fn get_current_item_rect(&mut self) -> Rect {
        let mut element_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
        let value = self.get_current_element_index();

        // Find Column Left Index.
        let mut col_left_index = self.current_column_index as i32;
        let mut out_value = value;
        while value == out_value {
            col_left_index -= 1;
            if col_left_index < 0 {
                break;
            }
            out_value = self
                .occupancy_block
                .get_item(self.current_row_index, col_left_index as u32);
        }
        col_left_index += 1;

        // Find Column Right Index.
        let mut col_right_index = self.current_column_index as i32;
        out_value = value;
        while value == out_value {
            col_right_index += 1;
            if col_right_index >= self.max_col as i32 {
                break;
            }
            out_value = self
                .occupancy_block
                .get_item(self.current_row_index, col_right_index as u32);
        }
        col_right_index -= 1;

        // Find Row Top Index.
        let mut row_top_index = self.current_row_index as i32;
        out_value = value;
        while value == out_value {
            row_top_index -= 1;
            if row_top_index < 0 {
                break;
            }
            out_value = self
                .occupancy_block
                .get_item(row_top_index as u32, self.current_column_index);
        }
        row_top_index += 1;

        // Find Row Bottom Index.
        let mut row_bottom_index = self.current_row_index as i32;
        out_value = value;
        while value == out_value {
            row_bottom_index += 1;
            if row_bottom_index >= self.max_row as i32 {
                break;
            }
            out_value = self
                .occupancy_block
                .get_item(row_bottom_index as u32, self.current_column_index);
        }
        row_bottom_index -= 1;

        let col_span = (col_right_index - col_left_index + 1) as f64;
        let row_span = (row_bottom_index - row_top_index + 1) as f64;
        if self.is_horizontal_orientation {
            element_rect.x = self.item_size.width * f64::from(self.current_row_index);
            element_rect.y = self.item_size.height * f64::from(self.current_column_index);
            element_rect.width = self.item_size.width * row_span;
            element_rect.height = self.item_size.height * col_span;
        } else {
            element_rect.x = self.item_size.width * f64::from(self.current_column_index);
            element_rect.y = self.item_size.height * f64::from(self.current_row_index);
            element_rect.width = self.item_size.width * col_span;
            element_rect.height = self.item_size.height * row_span;
        }

        element_rect
    }

    /// `OccupancyMap::FillCurrentItemRect` (`VariableSizedWrapGrid_OccupancyMap.cpp:359-393`):
    /// occupies the current rect, which is inside of the map, and advances the cursor.
    fn fill_current_item_rect(&mut self, row_span: u32, column_span: u32, element_index: u32) {
        for column in 0..column_span {
            for row in 0..row_span {
                self.occupancy_block.set_item(
                    self.current_row_index + row,
                    self.current_column_index + column,
                    element_index,
                );
            }
        }
        self.max_used_row = self.max_used_row.max(self.current_row_index + row_span);
        self.max_used_col = self.max_used_col.max(self.current_column_index + column_span);

        // Saving the RowIndex and ColIndex for given element (FromAdjustedIndex).
        let location = MapLocation {
            row_index: self.current_row_index,
            col_index: self.current_column_index,
        };
        if let Some(slot) = self.element_location.get_mut(element_index.saturating_sub(1) as usize)
        {
            *slot = location;
        }

        self.current_row_index += row_span;
        if self.current_row_index >= self.max_row {
            self.current_row_index = 0;
            self.current_column_index += 1;
        }
    }

    /// `OccupancyMap::FindAndFillNextAvailableRect`
    /// (`VariableSizedWrapGrid_OccupancyMap.cpp:396-423`): swaps the spans for horizontal
    /// orientation, then finds and fills the next available rect. Both steps use the same spans,
    /// cut to the map.
    pub fn find_and_fill_next_available_rect(
        &mut self,
        row_span: u32,
        column_span: u32,
        value: u32,
    ) -> bool {
        let (row_span, column_span) = if self.is_horizontal_orientation {
            (column_span, row_span)
        } else {
            (row_span, column_span)
        };
        let row_span = row_span.min(self.max_row);

        if self.find_next_available_rect_internal(row_span) {
            self.is_cut |= self.fewer_columns;
            return true;
        }
        let mut column_span = column_span;
        let columns_left = self.max_col - self.current_column_index;
        if column_span > columns_left {
            column_span = columns_left;
            // Here the map ends because of MAX_CELLS, and not because the panel does: the items that
            // are left share the columns that are left, so that the first one does not take them all.
            if self.fewer_columns {
                let items_left = (self.element_count + 1).saturating_sub(value).max(1);
                column_span = ((self.max_col - self.max_used_col) / items_left).max(1);
                self.is_cut = true;
            }
        }
        self.fill_current_item_rect(row_span, column_span, value);
        false
    }

    /// `OccupancyMap::FindNextAvailableRectInternal`
    /// (`VariableSizedWrapGrid_OccupancyMap.cpp:427-517`): moves the cursor to the next place with
    /// `row_span` free cells and returns whether the map is full.
    ///
    /// WinUI looks at the cells of the later columns too. Behind the cursor they are free when those
    /// of this column are: an item that covers one of them began in an earlier column, so it
    /// covers the one in this column as well.
    fn find_next_available_rect_internal(&mut self, row_span: u32) -> bool {
        while self.current_column_index < self.max_col {
            if self.current_row_index + row_span > self.max_row {
                self.current_row_index = 0;
                self.current_column_index += 1;
                continue;
            }
            let occupied = (0..row_span).find(|row| {
                self.occupancy_block.is_occupied(self.current_row_index + row, self.current_column_index)
            });
            match occupied {
                // Each start up to this cell would meet it again.
                Some(row) => self.current_row_index += row + 1,
                None => return false,
            }
        }
        self.current_column_index = 0;
        self.current_row_index = 0;
        true
    }

    /// `OccupancyMap::FindUsedGridSize` (`VariableSizedWrapGrid_OccupancyMap.cpp:520-573`):
    /// returns `(max_col_index, max_row_index)` as the upstream out-parameters
    /// (`pMaxColIndex`, `pMaxRowIndex`) are passed in that order by `CalculateOccupancyMap`. The
    /// fill step keeps both numbers, so no cell is read here.
    pub fn find_used_grid_size(&mut self) -> (u32, u32) {
        self.max_used_row = self.max_used_row.max(1);
        self.max_used_col = self.max_used_col.max(1);
        (self.max_used_col, self.max_used_row)
    }

    /// `OccupancyMap::GetTargetIndexFromNavigationAction`
    /// (`VariableSizedWrapGrid_OccupancyMap.cpp:586-698`): returns
    /// `(computed_target_index, action_valid_for_source_index)`.
    pub fn get_target_index_from_navigation_action(
        &mut self,
        source_index: u32,
        action: i64,
        _allow_wrap: bool,
    ) -> (u32, bool) {
        let mut action_valid_for_source_index = false;
        let mut computed_target_index = 0_u32;

        if source_index > self.element_count {
            return (computed_target_index, action_valid_for_source_index);
        }

        let current_element_index = self
            .occupancy_block
            .get_item(self.current_row_index, self.current_column_index);

        if current_element_index != source_index + 1
            && let Some(point) = self.element_location.get(source_index as usize).copied() {
                self.current_row_index = point.row_index;
                self.current_column_index = point.col_index;
            }

        if action == KEY_NAVIGATION_FIRST || action == KEY_NAVIGATION_LAST {
            if action == KEY_NAVIGATION_FIRST {
                self.current_row_index = 0;
                self.current_column_index = 0;
                action_valid_for_source_index = true;
            } else if self.element_count > 0 {
                let point = self.element_location[(self.element_count - 1) as usize];
                self.current_row_index = point.row_index;
                self.current_column_index = point.col_index;
                action_valid_for_source_index = true;
            }
        } else if self.is_horizontal_orientation {
            match action {
                KEY_NAVIGATION_LEFT => {
                    let mut index = self.current_row_index;
                    action_valid_for_source_index = self.move_up_or_left(&mut index);
                }
                KEY_NAVIGATION_RIGHT => {
                    let mut index = self.current_row_index;
                    action_valid_for_source_index =
                        self.move_down_or_right(&mut index, self.max_used_row);
                }
                KEY_NAVIGATION_UP => {
                    let mut index = self.current_column_index;
                    action_valid_for_source_index = self.move_up_or_left(&mut index);
                }
                KEY_NAVIGATION_DOWN => {
                    let mut index = self.current_column_index;
                    action_valid_for_source_index =
                        self.move_down_or_right(&mut index, self.max_used_col);
                }
                _ => {}
            }
        } else {
            match action {
                KEY_NAVIGATION_LEFT => {
                    let mut index = self.current_column_index;
                    action_valid_for_source_index = self.move_up_or_left(&mut index);
                }
                KEY_NAVIGATION_RIGHT => {
                    let mut index = self.current_column_index;
                    action_valid_for_source_index =
                        self.move_down_or_right(&mut index, self.max_used_col);
                }
                KEY_NAVIGATION_UP => {
                    let mut index = self.current_row_index;
                    action_valid_for_source_index = self.move_up_or_left(&mut index);
                }
                KEY_NAVIGATION_DOWN => {
                    let mut index = self.current_row_index;
                    action_valid_for_source_index =
                        self.move_down_or_right(&mut index, self.max_used_row);
                }
                _ => {}
            }
        }

        if action_valid_for_source_index {
            computed_target_index = self
                .occupancy_block
                .get_item(self.current_row_index, self.current_column_index);
        }

        (computed_target_index, action_valid_for_source_index)
    }

    /// `OccupancyMap::MoveUpOrLeft` (`VariableSizedWrapGrid_OccupancyMap.cpp:701-735`).
    fn move_up_or_left(&mut self, move_direction_index: &mut u32) -> bool {
        let mut is_handled = false;
        let mut current_element_index = self
            .occupancy_block
            .get_item(self.current_row_index, self.current_column_index);
        let element_index = current_element_index;

        while element_index == current_element_index || current_element_index == 0 {
            if *move_direction_index == 0 {
                return is_handled;
            } else {
                *move_direction_index -= 1;
            }

            current_element_index = self
                .occupancy_block
                .get_item(self.current_row_index, self.current_column_index);
        }

        is_handled = true;
        is_handled
    }

    /// `OccupancyMap::MoveDownOrRight` (`VariableSizedWrapGrid_OccupancyMap.cpp:738-773`).
    fn move_down_or_right(
        &mut self,
        move_direction_index: &mut u32,
        max_count_in_move_direction: u32,
    ) -> bool {
        let mut is_handled = false;
        let mut current_element_index = self
            .occupancy_block
            .get_item(self.current_row_index, self.current_column_index);
        let element_index = current_element_index;

        while element_index == current_element_index || current_element_index == 0 {
            if *move_direction_index >= max_count_in_move_direction.saturating_sub(1) {
                return is_handled;
            } else {
                *move_direction_index += 1;
            }

            current_element_index = self
                .occupancy_block
                .get_item(self.current_row_index, self.current_column_index);
        }

        is_handled = true;
        is_handled
    }
}

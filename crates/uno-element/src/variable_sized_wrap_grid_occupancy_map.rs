//! `Microsoft.UI.Xaml.Controls.VariableSizedWrapGrid` occupancy map and block.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_OccupancyMap.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.h:33-230
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/VariableSizedWrapGrid/VariableSizedWrapGrid.OccupancyMap.mux.cs
//!
//! `OccupancyMap` always arranges items in its internal row/column orientation (rows are the
//! direct dimension of the panel's `Orientation`); the public entry points swap spans when the
//! panel is horizontal (`VariableSizedWrapGrid_OccupancyMap.cpp:396-423`). `OccupancyBlock`
//! stores a fixed number of rows and grows in column blocks of [`BLOCK_SIZE`] columns.
//!
//! T-03-39: `FindNextAvailableRectInternal` clamps a span to `max_row`/`max_col`
//! (`VariableSizedWrapGrid_OccupancyMap.cpp:435-443`) and `FillCurrentItemRect` checks every cell
//! against the map bounds (`:371-373`), so huge spans never allocate or index past the map.

use uno_types::{Rect, Size};

/// `OccupancyBlock::BLOCK_SIZE` (`VariableSizedWrapGrid_Partial.h:60`).
pub const BLOCK_SIZE: u32 = 50;

/// `KeyNavigationAction` enum values (`KeyNavigationAction` in the API model).
pub const KEY_NAVIGATION_NEXT: i64 = 0;
pub const KEY_NAVIGATION_PREVIOUS: i64 = 1;
pub const KEY_NAVIGATION_FIRST: i64 = 2;
pub const KEY_NAVIGATION_LAST: i64 = 3;
pub const KEY_NAVIGATION_LEFT: i64 = 4;
pub const KEY_NAVIGATION_RIGHT: i64 = 5;
pub const KEY_NAVIGATION_UP: i64 = 6;
pub const KEY_NAVIGATION_DOWN: i64 = 7;

/// `VariableSizedWrapGrid::OccupancyBlock` (`VariableSizedWrapGrid_Partial.h:39-97`).
pub struct OccupancyBlock {
    max_row: u32,
    max_col: u32,
    /// `m_pOccupancyArray`: `max_row` rows of `min(max_col, BLOCK_SIZE)` element indices.
    occupancy_array: Vec<Vec<u32>>,
    next_block: Option<Box<OccupancyBlock>>,
}

impl OccupancyBlock {
    /// `OccupancyBlock::CreateOccupancyBlock` (`VariableSizedWrapGrid_OccupancyMap.cpp:32-61`).
    pub fn create_occupancy_block(max_row: u32, max_col: u32) -> OccupancyBlock {
        let column_size = max_col.min(BLOCK_SIZE);
        OccupancyBlock {
            max_row,
            max_col,
            occupancy_array: (0..max_row)
                .map(|_| vec![0_u32; column_size as usize])
                .collect(),
            next_block: None,
        }
    }

    /// `OccupancyBlock::SetItem` (`VariableSizedWrapGrid_OccupancyMap.cpp:77-92`).
    pub fn set_item(&mut self, row_index: u32, col_index: u32, element_index: u32) {
        if col_index >= self.max_col || row_index >= self.max_row {
            return;
        }
        let mut col = col_index;
        let block = self.get_block(&mut col);
        if let Some(slot) = block
            .occupancy_array
            .get_mut(row_index as usize)
            .and_then(|row| row.get_mut(col as usize))
        {
            *slot = element_index;
        }
    }

    /// `OccupancyBlock::IsOccupied` (`VariableSizedWrapGrid_OccupancyMap.cpp:96-110`).
    pub fn is_occupied(&mut self, row_index: u32, col_index: u32) -> bool {
        self.get_item(row_index, col_index) != 0
    }

    /// `OccupancyBlock::GetItem` (`VariableSizedWrapGrid_OccupancyMap.cpp:113-129`): 0 (empty)
    /// for an out-of-range cell.
    pub fn get_item(&mut self, row_index: u32, col_index: u32) -> u32 {
        if col_index >= self.max_col || row_index >= self.max_row {
            return 0;
        }
        let mut col = col_index;
        let block = self.get_block(&mut col);
        block
            .occupancy_array
            .get(row_index as usize)
            .and_then(|row| row.get(col as usize))
            .copied()
            .unwrap_or(0)
    }

    /// `OccupancyBlock::GetBlock` (`VariableSizedWrapGrid_OccupancyMap.cpp:132-158`): walks (and
    /// lazily creates) the block chain until the block containing `col_index`, subtracting
    /// `BLOCK_SIZE` from the column index at each block.
    fn get_block(&mut self, col_index: &mut u32) -> &mut OccupancyBlock {
        let mut max_col = self.max_col;
        let mut block = self;
        while *col_index >= BLOCK_SIZE {
            *col_index -= BLOCK_SIZE;
            if block.next_block.is_none() {
                max_col = max_col.saturating_sub(BLOCK_SIZE);
                block.next_block = Some(Box::new(OccupancyBlock::create_occupancy_block(
                    block.max_row,
                    max_col,
                )));
            }
            block = block.next_block.as_mut().expect("next block was created");
        }
        block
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
    max_used_row: u32,
    max_used_col: u32,
}

impl OccupancyMap {
    /// `OccupancyMap::CreateOccupancyMap` (`VariableSizedWrapGrid_OccupancyMap.cpp:182-210`).
    pub fn create_occupancy_map(
        max_row: u32,
        max_col: u32,
        is_horizontal_orientation: bool,
        item_size: Size,
        item_count: u32,
    ) -> OccupancyMap {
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
        }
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
    /// occupies the current rect and advances the cursor.
    pub fn fill_current_item_rect(
        &mut self,
        row_span: u32,
        column_span: u32,
        element_index: u32,
    ) {
        for column in 0..column_span {
            for row in 0..row_span {
                if self.current_column_index + column < self.max_col
                    && self.current_row_index + row < self.max_row
                {
                    self.occupancy_block.set_item(
                        self.current_row_index + row,
                        self.current_column_index + column,
                        element_index,
                    );
                }
            }
        }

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
    /// orientation, then finds and fills the next available rect.
    pub fn find_and_fill_next_available_rect(
        &mut self,
        row_span: u32,
        column_span: u32,
        value: u32,
    ) -> bool {
        let (row_span_oriented, column_span_oriented) = if self.is_horizontal_orientation {
            (column_span, row_span)
        } else {
            (row_span, column_span)
        };

        let is_map_full = self.find_next_available_rect_internal(
            row_span_oriented,
            column_span_oriented,
        );
        if !is_map_full {
            self.fill_current_item_rect(row_span_oriented, column_span_oriented, value);
        }
        is_map_full
    }

    /// `OccupancyMap::FindNextAvailableRectInternal`
    /// (`VariableSizedWrapGrid_OccupancyMap.cpp:427-517`).
    fn find_next_available_rect_internal(&mut self, mut row_span: u32, mut column_span: u32) -> bool {
        if row_span > self.max_row {
            row_span = self.max_row;
        }
        if column_span > self.max_col {
            column_span = self.max_col;
        }

        while self.current_column_index < self.max_col {
            let mut is_occupied = true;

            if self.current_row_index == self.max_row {
                self.current_row_index = 0;
                self.current_column_index += 1;
            }

            for j in 0..column_span {
                if j + self.current_column_index >= self.max_col {
                    column_span = self.max_col - self.current_column_index;
                    break;
                }

                for i in 0..row_span {
                    is_occupied = true;
                    if self.current_row_index + i < self.max_row
                        && self.current_column_index + j < self.max_col
                    {
                        is_occupied = self.occupancy_block.is_occupied(
                            self.current_row_index + i,
                            self.current_column_index + j,
                        );
                    }

                    if is_occupied {
                        break;
                    }
                }

                if is_occupied {
                    break;
                }
            }

            if is_occupied {
                self.current_row_index += 1;
                if self.current_row_index == self.max_row
                    || self.current_row_index + row_span > self.max_row
                {
                    self.current_row_index = 0;
                    self.current_column_index += 1;
                }
            } else {
                break;
            }
        }

        if self.current_column_index >= self.max_col || self.current_row_index >= self.max_row {
            self.current_column_index = 0;
            self.current_row_index = 0;
            true
        } else {
            false
        }
    }

    /// `OccupancyMap::FindUsedGridSize` (`VariableSizedWrapGrid_OccupancyMap.cpp:520-573`):
    /// returns `(max_col_index, max_row_index)` as the upstream out-parameters
    /// (`pMaxColIndex`, `pMaxRowIndex`) are passed in that order by `CalculateOccupancyMap`.
    pub fn find_used_grid_size(&mut self) -> (u32, u32) {
        let mut colindex = 0_u32;
        let mut rowindex = 0_u32;

        for j in 0..self.max_col {
            for i in 0..self.max_row {
                if self.occupancy_block.is_occupied(i, j) {
                    colindex = j;
                    break;
                }
            }
        }

        for j in 0..self.max_row {
            for i in 0..self.max_col {
                if self.occupancy_block.is_occupied(j, i) {
                    rowindex = j;
                    break;
                }
            }
        }

        let max_col_index = colindex + 1;
        let max_row_index = rowindex + 1;
        self.max_used_row = rowindex + 1;
        self.max_used_col = colindex + 1;
        (max_col_index, max_row_index)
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

//! `LinedFlowLayoutItemAspectRatios`: the weighted aspect-ratio storage `LinedFlowLayout` averages
//! to estimate its items per line (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/LinedFlowLayoutItemAspectRatios.cpp
//!   winui@14364e6c src/controls/dev/Repeater/LinedFlowLayoutItemAspectRatios.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/LinedFlowLayout/LinedFlowLayoutItemAspectRatios.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/RepeaterTests/Given_LinedFlowLayoutItemAspectRatios.cs
//!
//! Ratios are tracked in blocks of 64 contiguous items whose start index is a multiple of 64.
//! When a new area of the collection needs tracking and every block is in use, the block whose
//! middle is furthest from the new item is cleared and reused; `Resize` adds blocks or drops the
//! furthest ones from a reference item. WinUI keeps the blocks in a `std::set` of `shared_ptr`
//! (ordered by address); like Uno, the port keeps them in insertion order, which only decides
//! which block wins a tie, and `Clear` drops the oldest blocks first as Uno's `RemoveAt(0)` does.
//! `SetAt` with no block allocated is a `MUX_ASSERT` in WinUI (a null dereference in release);
//! the port drops the store. The `LogItemAspectRatiosDbg` tracing is not ported.

/// One weighted aspect ratio (`ItemAspectRatio`): a weight of 0 means "not stored".
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemAspectRatio {
    pub aspect_ratio: f32,
    pub weight: i32,
}

impl ItemAspectRatio {
    /// `s_emptyItemAspectRatio`.
    pub const EMPTY: ItemAspectRatio = ItemAspectRatio { aspect_ratio: 0.0, weight: 0 };

    pub const fn new(aspect_ratio: f32, weight: i32) -> Self {
        ItemAspectRatio { aspect_ratio, weight }
    }
}

/// `ItemAspectRatioBlock::c_blockSize`.
const BLOCK_SIZE: i32 = 64;

/// `ItemAspectRatioBlock`: 64 contiguous ratios starting at `start_index` (-1 when unused).
struct ItemAspectRatioBlock {
    aspect_ratios: [ItemAspectRatio; BLOCK_SIZE as usize],
    start_index: i32,
}

impl ItemAspectRatioBlock {
    fn new() -> Self {
        ItemAspectRatioBlock { aspect_ratios: [ItemAspectRatio::EMPTY; BLOCK_SIZE as usize], start_index: -1 }
    }

    fn end_index(&self) -> i32 {
        if self.start_index == -1 { -1 } else { self.start_index + BLOCK_SIZE - 1 }
    }

    /// `ItemAspectRatioBlock::HasLowerWeight`.
    fn has_lower_weight(&self, first_item_index: i32, last_item_index: i32, weight: i32) -> bool {
        if self.start_index == -1 {
            return false;
        }
        self.aspect_ratios.iter().enumerate().any(|(offset, ratio)| {
            let current_index = self.start_index + offset as i32;
            ratio.weight > 0
                && ratio.weight < weight
                && current_index >= first_item_index
                && current_index <= last_item_index
        })
    }

    /// `ItemAspectRatioBlock::IncludesItemIndex`.
    fn includes_item_index(&self, item_index: i32) -> bool {
        self.start_index <= item_index && self.end_index() >= item_index
    }

    /// `ItemAspectRatioBlock::GetTotals`: the sum of weighted ratios and of weights; items outside
    /// `[first, last]` count only with exactly `weight`.
    fn get_totals(&self, first_item_index: i32, last_item_index: i32, weight: i32) -> ItemAspectRatio {
        if self.start_index == -1 {
            return ItemAspectRatio::EMPTY;
        }
        let mut total_aspect_ratios = 0.0f32;
        let mut total_weights = 0;
        for (offset, ratio) in self.aspect_ratios.iter().enumerate() {
            let current_index = self.start_index + offset as i32;
            if ratio.weight == weight || (current_index >= first_item_index && current_index <= last_item_index) {
                total_aspect_ratios += ratio.aspect_ratio * ratio.weight as f32;
                total_weights += ratio.weight;
            }
        }
        ItemAspectRatio::new(total_aspect_ratios, total_weights)
    }

    fn get_at(&self, item_index: i32) -> ItemAspectRatio {
        debug_assert!(self.includes_item_index(item_index));
        self.aspect_ratios[(item_index - self.start_index) as usize]
    }

    fn set_at(&mut self, item_index: i32, item_aspect_ratio: ItemAspectRatio) {
        debug_assert!(self.includes_item_index(item_index));
        self.aspect_ratios[(item_index - self.start_index) as usize] = item_aspect_ratio;
    }

    /// `ItemAspectRatioBlock::Clear`: unused again, every ratio zeroed.
    fn clear(&mut self) {
        self.start_index = -1;
        self.aspect_ratios = [ItemAspectRatio::EMPTY; BLOCK_SIZE as usize];
    }
}

/// `LinedFlowLayoutItemAspectRatios`.
#[derive(Default)]
pub struct LinedFlowLayoutItemAspectRatios {
    blocks: Vec<ItemAspectRatioBlock>,
}

impl LinedFlowLayoutItemAspectRatios {
    pub fn new() -> Self {
        Self::default()
    }

    /// `HasLowerWeight`: whether a stored ratio in `[first, last]` has a weight in `(0, weight)`.
    pub fn has_lower_weight(&self, first_item_index: i32, last_item_index: i32, weight: i32) -> bool {
        self.blocks
            .iter()
            .any(|block| block.has_lower_weight(first_item_index, last_item_index, weight))
    }

    /// `IsEmpty`: no block tracks a ratio.
    pub fn is_empty(&self) -> bool {
        self.blocks.iter().all(|block| block.start_index == -1)
    }

    /// `GetAverageAspectRatio`: the weighted average; items outside `[first, last]` count only
    /// with exactly `weight`. 0 when nothing counts.
    pub fn get_average_aspect_ratio(&self, first_item_index: i32, last_item_index: i32, weight: i32) -> f32 {
        debug_assert!(!self.is_empty());
        let mut total_aspect_ratios = 0.0f32;
        let mut total_weights = 0;
        for block in &self.blocks {
            let totals = block.get_totals(first_item_index, last_item_index, weight);
            total_aspect_ratios += totals.aspect_ratio;
            total_weights += totals.weight;
        }
        if total_aspect_ratios > 0.0 && total_weights > 0 {
            total_aspect_ratios / total_weights as f32
        } else {
            0.0
        }
    }

    /// `GetAt`: the stored ratio, or [`ItemAspectRatio::EMPTY`].
    pub fn get_at(&self, item_index: i32) -> ItemAspectRatio {
        self.blocks
            .iter()
            .find(|block| block.includes_item_index(item_index))
            .map_or(ItemAspectRatio::EMPTY, |block| block.get_at(item_index))
    }

    /// `SetAt`: stores in the covering block, else in an empty or the furthest block (cleared).
    pub fn set_at(&mut self, item_index: i32, item_aspect_ratio: ItemAspectRatio) {
        if let Some(block) = self.blocks.iter_mut().find(|block| block.includes_item_index(item_index)) {
            block.set_at(item_index, item_aspect_ratio);
            return;
        }
        let Some(reuse) = self.get_empty_or_furthest_block(item_index) else {
            debug_assert!(false, "SetAt with no block allocated");
            return;
        };
        let block = &mut self.blocks[reuse];
        if block.start_index != -1 {
            block.clear();
        }
        // Start indices are multiples of the block size so no two blocks cover one item.
        block.start_index = (item_index / BLOCK_SIZE) * BLOCK_SIZE;
        block.set_at(item_index, item_aspect_ratio);
    }

    /// `Clear`: keeps at most 4 blocks, all cleared.
    pub fn clear(&mut self) {
        const MIN_BLOCK_COUNT: usize = 4;
        if self.blocks.len() > MIN_BLOCK_COUNT {
            let excess = self.blocks.len() - MIN_BLOCK_COUNT;
            self.blocks.drain(..excess);
        }
        for block in &mut self.blocks {
            block.clear();
        }
    }

    /// `Resize`: enough blocks for `size` ratios; extra blocks furthest from
    /// `reference_item_index` are dropped.
    pub fn resize(&mut self, size: i32, reference_item_index: i32) {
        debug_assert!(size >= 1);
        debug_assert!(reference_item_index >= 0);
        let required_blocks = (f64::from(size) / f64::from(BLOCK_SIZE)).ceil() as usize;
        let existing_blocks = self.blocks.len();
        if required_blocks > existing_blocks {
            self.blocks
                .extend((existing_blocks..required_blocks).map(|_| ItemAspectRatioBlock::new()));
        } else {
            for _ in required_blocks..existing_blocks {
                if let Some(remove) = self.get_empty_or_furthest_block(reference_item_index) {
                    self.blocks.remove(remove);
                }
            }
        }
        debug_assert_eq!(required_blocks, self.blocks.len());
    }

    /// `GetEmptyOrFurthestBlock`: the first unused block, else the block whose middle is
    /// furthest from `from_item_index`.
    fn get_empty_or_furthest_block(&self, from_item_index: i32) -> Option<usize> {
        let mut furthest: Option<usize> = None;
        for (index, block) in self.blocks.iter().enumerate() {
            if block.start_index == -1 {
                return Some(index);
            }
            let distance = |b: &ItemAspectRatioBlock| ((b.start_index + b.end_index()) / 2 - from_item_index).abs();
            if furthest.is_none_or(|f| distance(&self.blocks[f]) < distance(block)) {
                furthest = Some(index);
            }
        }
        furthest
    }
}

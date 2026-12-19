//! `LinedFlowLayout` (LAYT-04, D-08a): items of varying aspect ratio laid into lines of one height
//! inside an `ItemsRepeater` (the regular path), the `ItemsInfoRequested` contract and the fast
//! path it enables, plus the `LinedFlowLayoutItemAspectRatios` rows.

mod support;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, TYPE_PANEL,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::repeater::lined_flow_layout::{
    ITEMS_JUSTIFICATION_CENTER, ITEMS_JUSTIFICATION_END, ITEMS_JUSTIFICATION_SPACE_AROUND,
    ITEMS_JUSTIFICATION_SPACE_BETWEEN, ITEMS_JUSTIFICATION_SPACE_EVENLY, ITEMS_JUSTIFICATION_START,
    ITEMS_STRETCH_FILL, ITEMS_STRETCH_NONE,
};
use uno_element::repeater::{
    ItemAspectRatio, ItemsInfoError, ItemsRepeater, LinedFlowLayout, LinedFlowLayoutError,
    LinedFlowLayoutItemAspectRatios,
    LinedFlowLayoutItemsInfoRequestedEventArgs as InfoArgs,
};
use uno_element::{Border, ItemCollection, Panel, StackPanel, UIElement};

// --- helpers ---------------------------------------------------------------------------------

fn root(width: f32, height: f32) -> support::TestRoot {
    support::TestRoot::new(SizeF { width, height }, 1.0)
}

/// Item widths with aspect ratios between 1.0 and 2.0 at a 100 px line height.
fn width_of(index: usize) -> f64 {
    100.0 + ((index * 37) % 11) as f64 * 10.0
}

fn border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn items(count: usize, make: impl Fn(usize) -> Strong<DependencyObject>) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for index in 0..count {
        ItemCollection::append(&collection, Value::Object(make(index)));
    }
    collection
}

fn repeater(collection: &Strong<DependencyObject>, layout: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection.clone())).expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, Some(layout)).expect("Layout");
    repeater
}

fn layout_with_line_height(line_height: f64) -> Strong<DependencyObject> {
    let layout = LinedFlowLayout::create();
    LinedFlowLayout::set_line_height(&layout, line_height).expect("LineHeight");
    layout
}

fn realized(repeater: &Strong<DependencyObject>, count: i32) -> Vec<i32> {
    (0..count).filter(|&index| ItemsRepeater::try_get_element(repeater, index).is_some()).collect()
}

fn slot(repeater: &Strong<DependencyObject>, index: i32) -> RectF {
    let element = ItemsRepeater::try_get_element(repeater, index).unwrap_or_else(|| panic!("index {index} realised"));
    UIElement::layout_slot(&element).expect("arranged")
}

/// The arranged slots of items `0..count`, grouped by line (y).
fn lines(repeater: &Strong<DependencyObject>, count: i32) -> Vec<Vec<RectF>> {
    let mut lines: Vec<Vec<RectF>> = Vec::new();
    let mut last_y = f32::NAN;
    for index in 0..count {
        let rect = slot(repeater, index);
        if rect.y != last_y {
            lines.push(Vec::new());
            last_y = rect.y;
        }
        lines.last_mut().expect("line").push(rect);
    }
    lines
}

fn line_width(line: &[RectF]) -> f32 {
    let last = line.last().expect("item");
    last.x + last.width - line[0].x
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.51
}

/// Lays out 40 fixed-size Borders (Width 100-200, Height 100) in a 600 px repeater.
fn forty_borders(configure: impl Fn(&Strong<DependencyObject>)) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = root(600.0, 3000.0);
    let collection = items(40, |index| border(width_of(index), 100.0));
    let layout = layout_with_line_height(100.0);
    configure(&layout);
    let repeater = repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout");
    (root, repeater, layout)
}

// --- Task 1: tracer -------------------------------------------------------------------------

#[test]
fn lined_flow_layout_lays_forty_items_into_justified_lines_of_line_height() {
    let (_root, repeater, layout) = forty_borders(|_| {});
    assert_eq!(LinedFlowLayout::actual_line_height(&layout), 100.0);
    assert_eq!(realized(&repeater, 40), (0..40).collect::<Vec<_>>(), "every line fits the window");

    let lines = lines(&repeater, 40);
    assert!(lines.len() > 1);
    for (line_index, line) in lines.iter().enumerate() {
        for rect in line {
            assert_eq!(rect.y, 100.0 * line_index as f32, "line {line_index} sits at its line offset");
            assert_eq!(rect.height, 100.0);
        }
        // ItemsJustification.Start, no spacing: items are packed from the left edge.
        assert_eq!(line[0].x, 0.0);
        for pair in line.windows(2) {
            assert!(close(pair[1].x, pair[0].x + pair[0].width), "contiguous items {pair:?}");
        }
        assert!(line_width(line) <= 600.5, "line {line_index} fits the available width");
    }
    // Lines whose items wanted more than 600 px were shrunk to exactly the available width.
    let natural: Vec<f64> = (0..40).map(width_of).collect();
    let mut first = 0;
    for line in &lines {
        let wanted: f64 = natural[first..first + line.len()].iter().sum();
        if wanted > 600.0 {
            // Pixel rounding of each shrunk item leaves at most half a pixel per item.
            assert!(
                (line_width(line) - 600.0).abs() <= 0.5 * line.len() as f32,
                "shrunk line fills 600 px, got {}",
                line_width(line)
            );
        } else {
            assert!(close(line_width(line), wanted as f32), "unshrunk line keeps its items' widths");
        }
        first += line.len();
    }
    assert_eq!(UIElement::desired_size(&repeater).height, 100.0 * lines.len() as f32);
}

// --- Task 2: justification and stretch modes --------------------------------------------------

/// Asserts every line of a `justification` layout against the Start layout: the same items per
/// line, offset and spaced as `ArrangeConstrainedLines` distributes the extra width.
fn assert_justified(justification: i64, expected: impl Fn(f32, usize) -> (f32, f32)) {
    let (_start_root, start, _) = forty_borders(|_| {});
    let (_root, justified, _) = forty_borders(|layout| {
        LinedFlowLayout::set_items_justification(layout, justification).expect("ItemsJustification");
    });
    let start_lines = lines(&start, 40);
    let justified_lines = lines(&justified, 40);
    assert_eq!(
        start_lines.iter().map(Vec::len).collect::<Vec<_>>(),
        justified_lines.iter().map(Vec::len).collect::<Vec<_>>(),
        "justification does not move items between lines"
    );
    let mut checked = 0;
    for (start_line, line) in start_lines.iter().zip(&justified_lines) {
        let widths: f32 = start_line.iter().map(|rect| rect.width).sum();
        let extra = 600.0 - widths;
        if extra <= 0.0 {
            assert_eq!(line[0].x, 0.0);
            continue;
        }
        checked += 1;
        let (first_x, spacing) = expected(extra, line.len());
        let mut x = first_x;
        for (rect, start_rect) in line.iter().zip(start_line) {
            assert!((rect.x - x).abs() <= 1.0, "item at {} expected at {x} (extra {extra})", rect.x);
            assert_eq!(rect.width, start_rect.width);
            x += rect.width + spacing;
        }
    }
    assert!(checked > 0, "some line has extra width to distribute");
}

#[test]
fn items_justification_center_centers_each_line() {
    assert_justified(ITEMS_JUSTIFICATION_CENTER, |extra, _| (extra / 2.0, 0.0));
}

#[test]
fn items_justification_end_aligns_each_line_to_the_right() {
    assert_justified(ITEMS_JUSTIFICATION_END, |extra, _| (extra, 0.0));
}

#[test]
fn items_justification_space_evenly_spaces_edges_and_gaps_equally() {
    assert_justified(ITEMS_JUSTIFICATION_SPACE_EVENLY, |extra, count| {
        let offset = extra / (count as f32 + 1.0);
        (offset, offset)
    });
}

#[test]
fn items_justification_space_around_gives_each_item_equal_margins() {
    assert_justified(ITEMS_JUSTIFICATION_SPACE_AROUND, |extra, count| {
        let offset = extra / count as f32 / 2.0;
        (offset, 2.0 * offset)
    });
}

#[test]
fn items_justification_space_between_pins_both_edges() {
    assert_justified(ITEMS_JUSTIFICATION_SPACE_BETWEEN, |extra, count| {
        (0.0, if count > 1 { extra / (count as f32 - 1.0) } else { 0.0 })
    });
    assert_eq!(ITEMS_JUSTIFICATION_START, 0);
}

/// A panel standing in for an image: its natural width at an infinite available width, else
/// exactly the available width (it grows and shrinks with its slot).
mod aspect_item {
    use super::*;

    thread_local! {
        static NATURAL: RefCell<HashMap<usize, f32>> = RefCell::new(HashMap::new());
    }

    fn address(element: &DependencyObject) -> usize {
        element as *const DependencyObject as usize
    }

    static ASPECT_ITEM_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        create: Some(create_aspect_item),
        measure_override: Some(measure),
        ..ClassVTable::EMPTY
    };

    fn create_aspect_item(type_index: TypeIndex) -> Strong<DependencyObject> {
        Panel::create_with_vtable(type_index, &ASPECT_ITEM_VTABLE)
    }

    pub fn create(natural_width: f32) -> Strong<DependencyObject> {
        let item = create_aspect_item(TypeIndex(TYPE_PANEL));
        NATURAL.with(|natural| natural.borrow_mut().insert(address(&item), natural_width));
        item
    }

    fn measure(element: &DependencyObject, available: SizeF) -> SizeF {
        let natural = NATURAL.with(|natural| natural.borrow().get(&address(element)).copied().unwrap_or(0.0));
        SizeF {
            width: if available.width.is_finite() { available.width } else { natural },
            height: if available.height.is_finite() { available.height } else { 100.0 },
        }
    }
}

#[test]
fn items_stretch_fill_expands_every_line_but_the_last_to_the_available_width() {
    let root = root(600.0, 3000.0);
    let collection = items(40, |index| aspect_item::create(width_of(index) as f32));
    let layout = layout_with_line_height(100.0);
    LinedFlowLayout::set_items_stretch(&layout, ITEMS_STRETCH_FILL).expect("ItemsStretch");
    let repeater = repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout");

    let lines = lines(&repeater, 40);
    let (last, filled) = lines.split_last().expect("lines");
    for line in filled {
        assert!(
            (line_width(line) - 600.0).abs() <= 0.5 * line.len() as f32,
            "a filled line spans 600 px, got {}",
            line_width(line)
        );
    }
    // The last line is not stretched: it keeps its items' natural widths.
    let first_last = 40 - last.len();
    let natural: f64 = (first_last..40).map(width_of).sum();
    assert!(natural <= 600.0);
    assert!((line_width(last) - natural as f32).abs() <= 0.5 * last.len() as f32);
}

#[test]
fn min_item_spacing_and_line_spacing_separate_items_and_lines() {
    let (_root, repeater, _) = forty_borders(|layout| {
        LinedFlowLayout::set_min_item_spacing(layout, 10.0).expect("MinItemSpacing");
        LinedFlowLayout::set_line_spacing(layout, 20.0).expect("LineSpacing");
    });
    let lines = lines(&repeater, 40);
    for (line_index, line) in lines.iter().enumerate() {
        assert_eq!(line[0].y, 120.0 * line_index as f32, "lines are LineHeight + LineSpacing apart");
        for pair in line.windows(2) {
            let gap = pair[1].x - (pair[0].x + pair[0].width);
            assert!(gap >= 9.5, "items keep at least MinItemSpacing apart, gap {gap}");
        }
        assert!(line_width(line) <= 600.5 + 0.5 * line.len() as f32);
    }
    let count = lines.len() as f32;
    assert_eq!(UIElement::desired_size(&repeater).height, 100.0 * count + 20.0 * (count - 1.0));
}

// --- Task 2: virtualisation and collection changes ---------------------------------------------

#[test]
fn a_thousand_items_in_a_400_px_viewport_realise_only_the_lines_near_it() {
    let root = root(600.0, 400.0);
    let collection = items(1000, |index| border(width_of(index), 100.0));
    let layout = layout_with_line_height(100.0);
    let repeater = repeater(&collection, &layout);
    support::set_f64(&repeater, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, 0.0);
    root.set_content(&repeater);
    root.layout().expect("layout");

    let realised = realized(&repeater, 1000);
    let first = realised[0];
    let last = *realised.last().expect("realised items");
    assert_eq!(first, 0);
    assert_eq!(realised, (first..=last).collect::<Vec<_>>(), "a contiguous realised range");
    assert!(realised.len() < 200, "only lines near the viewport are realised, got {}", realised.len());
    // Every item of the four visible lines is realised and arranged on its line.
    let visible = lines(&repeater, last + 1);
    assert!(visible.len() >= 4);
    for (line_index, line) in visible.iter().enumerate() {
        assert!(line.iter().all(|rect| rect.y == 100.0 * line_index as f32));
    }
}

#[test]
fn inserting_an_item_relays_the_following_lines() {
    let root = root(600.0, 3000.0);
    let collection = items(40, |index| border(width_of(index), 100.0));
    let layout = layout_with_line_height(100.0);
    let repeater = repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout");
    let before = lines(&repeater, 40).iter().map(Vec::len).collect::<Vec<_>>();
    let moved = ItemsRepeater::try_get_element(&repeater, 5).expect("item 5");

    ItemCollection::insert_at(&collection, 5, Value::Object(border(400.0, 100.0))).expect("insert");
    root.layout().expect("relayout");

    assert_eq!(realized(&repeater, 41), (0..41).collect::<Vec<_>>());
    assert!(
        ItemsRepeater::try_get_element(&repeater, 6).is_some_and(|element| element.ptr_eq(&moved)),
        "the old item 5 moved to index 6"
    );
    let after = lines(&repeater, 41);
    assert_eq!(after.iter().map(Vec::len).sum::<usize>(), 41);
    assert_ne!(after.iter().map(Vec::len).collect::<Vec<_>>(), before, "the lines were re-laid out");
    for (line_index, line) in after.iter().enumerate() {
        assert!(line.iter().all(|rect| rect.y == 100.0 * line_index as f32));
        assert!(line_width(line) <= 600.0 + 0.5 * line.len() as f32);
    }
}

#[test]
fn zero_width_items_terminate_and_stay_on_their_lines() {
    let root = root(600.0, 3000.0);
    let collection = items(50, |_| border(0.0, 100.0));
    let layout = layout_with_line_height(100.0);
    let repeater = repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout terminates");
    for (line_index, line) in lines(&repeater, 50).iter().enumerate() {
        assert!(line.iter().all(|rect| rect.y == 100.0 * line_index as f32 && rect.width == 0.0));
    }
}

#[test]
fn nan_line_height_takes_the_first_items_desired_height() {
    let root = root(600.0, 3000.0);
    let collection = items(10, |index| border(width_of(index), 80.0));
    let layout = LinedFlowLayout::create();
    assert!(LinedFlowLayout::line_height(&layout).is_nan(), "LineHeight defaults to NaN");
    assert_eq!(LinedFlowLayout::actual_line_height(&layout), 0.0);
    let repeater = repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(LinedFlowLayout::actual_line_height(&layout), 80.0);
    assert_eq!(slot(&repeater, 0).height, 80.0);
}

// --- Given_LinedFlowLayoutItemAspectRatios ---------------------------------------------------

#[test]
fn when_new_then_empty() {
    let sut = LinedFlowLayoutItemAspectRatios::new();
    assert!(sut.is_empty());
    let empty = sut.get_at(5);
    assert_eq!(empty.aspect_ratio, 0.0);
    assert_eq!(empty.weight, 0);
}

#[test]
fn when_set_at_then_get_at_round_trips() {
    let mut sut = LinedFlowLayoutItemAspectRatios::new();
    sut.resize(64, 0);
    sut.set_at(10, ItemAspectRatio::new(1.5, 2));
    assert!(!sut.is_empty());
    let stored = sut.get_at(10);
    assert_eq!(stored.aspect_ratio, 1.5);
    assert_eq!(stored.weight, 2);
    // An index never stored returns the empty ratio.
    assert_eq!(sut.get_at(11).weight, 0);
}

#[test]
fn when_items_in_separate_blocks_then_both_tracked() {
    let mut sut = LinedFlowLayoutItemAspectRatios::new();
    sut.resize(128, 0); // blocks [0,63] and [64,127]
    sut.set_at(10, ItemAspectRatio::new(1.0, 1));
    sut.set_at(70, ItemAspectRatio::new(3.0, 1));
    assert_eq!(sut.get_at(10).aspect_ratio, 1.0);
    assert_eq!(sut.get_at(70).aspect_ratio, 3.0);
}

#[test]
fn when_get_average_aspect_ratio_then_weighted_by_range() {
    let mut sut = LinedFlowLayoutItemAspectRatios::new();
    sut.resize(64, 0);
    sut.set_at(0, ItemAspectRatio::new(2.0, 1));
    sut.set_at(1, ItemAspectRatio::new(4.0, 1));
    // Both items fall in [0,1]: (2*1 + 4*1) / (1 + 1) = 3.
    assert!((sut.get_average_aspect_ratio(0, 1, 5) - 3.0).abs() < 0.0001);
}

#[test]
fn when_has_lower_weight_then_detects_below_threshold_in_range() {
    let mut sut = LinedFlowLayoutItemAspectRatios::new();
    sut.resize(64, 0);
    sut.set_at(5, ItemAspectRatio::new(1.0, 3));
    assert!(sut.has_lower_weight(0, 63, 5));
    // 3 is not strictly below 3.
    assert!(!sut.has_lower_weight(0, 63, 3));
    // Index 5 is outside [0,4].
    assert!(!sut.has_lower_weight(0, 4, 5));
}

#[test]
fn when_cleared_then_empty() {
    let mut sut = LinedFlowLayoutItemAspectRatios::new();
    sut.resize(64, 0);
    sut.set_at(5, ItemAspectRatio::new(1.0, 1));
    assert!(!sut.is_empty());
    sut.clear();
    assert!(sut.is_empty());
    assert_eq!(sut.get_at(5).weight, 0);
}

#[test]
fn when_more_blocks_needed_than_allocated_then_furthest_recycled() {
    let mut sut = LinedFlowLayoutItemAspectRatios::new();
    sut.resize(64, 0); // a single block
    sut.set_at(10, ItemAspectRatio::new(1.0, 1)); // block [0,63]
    assert_eq!(sut.get_at(10).weight, 1);
    // Index 70 needs block [64,127]: the [0,63] block is recycled.
    sut.set_at(70, ItemAspectRatio::new(2.0, 1));
    assert_eq!(sut.get_at(70).weight, 1);
    assert_eq!(sut.get_at(10).weight, 0, "the [0,63] block was recycled");
}

#[test]
fn when_shrunk_then_furthest_from_reference_removed() {
    let mut sut = LinedFlowLayoutItemAspectRatios::new();
    sut.resize(128, 0); // 2 blocks
    sut.set_at(10, ItemAspectRatio::new(1.0, 1)); // block [0,63]
    sut.set_at(70, ItemAspectRatio::new(2.0, 1)); // block [64,127]
    // Shrink to one block, keeping the one closest to reference index 70.
    sut.resize(64, 70);
    assert_eq!(sut.get_at(70).weight, 1, "the block nearest the reference index is kept");
    assert_eq!(sut.get_at(10).weight, 0, "the block furthest from the reference index is removed");
}

// --- 07-37: ItemsInfoRequested and the fast path ----------------------------------------------

/// What the test `ItemsInfoRequested` handler does on each raise.
#[derive(Clone, Default)]
struct InfoHandler {
    /// Supply ratios for the whole collection (lowering ItemsRangeStartIndex to 0).
    whole_collection: bool,
    /// The aspect ratio of item `i`; `None` supplies nothing.
    ratio: Option<fn(usize) -> f64>,
    min_width: Option<f64>,
    max_width: Option<f64>,
    /// Per-item minimum widths for the supplied range.
    min_widths: Option<fn(usize) -> f64>,
    /// Per-item maximum widths for the supplied range.
    max_widths: Option<fn(usize) -> f64>,
    /// Supply an aspect-ratio array this much shorter than required.
    short_by: usize,
    /// Try to move ItemsRangeStartIndex to this value first.
    start_index: Option<i32>,
    item_count: usize,
}

#[derive(Default)]
struct InfoLog {
    /// (ItemsRangeStartIndex, ItemsRangeRequestedLength) of every raise.
    requests: Vec<(i32, i32)>,
    errors: Vec<ItemsInfoError>,
}

thread_local! {
    static SCENE_TOKEN: std::cell::Cell<Option<uno_props::events::HandlerToken>> = const { std::cell::Cell::new(None) };
    static HANDLER: RefCell<InfoHandler> = RefCell::new(InfoHandler::default());
    static LOG: RefCell<InfoLog> = RefCell::new(InfoLog::default());
}

extern "C" fn on_items_info_requested(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let args = args.payload::<Strong<DependencyObject>>().expect("ItemsInfoRequested args").clone();
    let handler = HANDLER.with(|handler| handler.borrow().clone());
    let start = InfoArgs::items_range_start_index(&args);
    let length = InfoArgs::items_range_requested_length(&args);
    LOG.with(|log| log.borrow_mut().requests.push((start, length)));
    let record = |result: Result<(), ItemsInfoError>| {
        if let Err(error) = result {
            LOG.with(|log| log.borrow_mut().errors.push(error));
        }
    };
    if let Some(index) = handler.start_index {
        record(InfoArgs::set_items_range_start_index(&args, index));
    }
    if let Some(width) = handler.min_width {
        InfoArgs::set_min_width(&args, width);
    }
    if let Some(width) = handler.max_width {
        InfoArgs::set_max_width(&args, width);
    }
    let Some(ratio) = handler.ratio else {
        return;
    };
    let (first, count) = if handler.whole_collection {
        record(InfoArgs::set_items_range_start_index(&args, 0));
        (0, handler.item_count)
    } else {
        (InfoArgs::items_range_start_index(&args) as usize, (start + length) as usize - InfoArgs::items_range_start_index(&args) as usize)
    };
    let count = count - handler.short_by.min(count);
    let ratios: Vec<f64> = (first..first + count).map(ratio).collect();
    record(InfoArgs::set_desired_aspect_ratios(&args, &ratios));
    if let Some(min_width) = handler.min_widths {
        let widths: Vec<f64> = (first..first + count).map(min_width).collect();
        record(InfoArgs::set_min_widths(&args, &widths));
    }
    if let Some(max_width) = handler.max_widths {
        let widths: Vec<f64> = (first..first + count).map(max_width).collect();
        record(InfoArgs::set_max_widths(&args, &widths));
    }
}

fn take_log() -> InfoLog {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// A `count`-item repeater inside a vertical StackPanel (so its desired height is the layout's
/// extent) in a `width`x400 window, with `handler` answering ItemsInfoRequested.
fn info_scene(
    width: f32,
    line_height: f64,
    count: usize,
    handler: InfoHandler,
    configure: impl Fn(&Strong<DependencyObject>),
) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    HANDLER.with(|slot| *slot.borrow_mut() = InfoHandler { item_count: count, ..handler });
    take_log();
    let root = root(width, 400.0);
    let collection = items(count, |index| border(width_of(index), line_height));
    let layout = layout_with_line_height(line_height);
    configure(&layout);
    let token = LinedFlowLayout::add_items_info_requested(&layout, on_items_info_requested, std::ptr::null_mut(), None);
    SCENE_TOKEN.with(|slot| slot.set(Some(token)));
    let repeater = repeater(&collection, &layout);
    support::set_f64(&repeater, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, 0.0);
    let panel = StackPanel::create();
    support::append_child(&panel, &repeater);
    root.set_content(&panel);
    root.layout().expect("layout");
    (root, repeater, layout)
}

#[test]
fn items_info_requested_aspect_ratios_drive_the_fast_path_over_ten_thousand_items() {
    let handler = InfoHandler { whole_collection: true, ratio: Some(|_| 2.0), ..InfoHandler::default() };
    let (_root, repeater, layout) = info_scene(600.0, 100.0, 10_000, handler, |layout| {
        LinedFlowLayout::set_line_spacing(layout, 10.0).expect("LineSpacing");
    });

    let log = take_log();
    assert!(log.errors.is_empty(), "{:?}", log.errors);
    assert!(!log.requests.is_empty(), "ItemsInfoRequested was raised");
    for &(start, length) in &log.requests {
        assert!(start >= 0 && length > 0 && start + length <= 10_000, "request ({start}, {length}) within the items");
    }
    assert!(log.requests[0].1 < 10_000, "the first request covers the items around the viewport only");

    // Fast path: the info covers every item.
    assert_eq!(LinedFlowLayout::requested_range_start_index(&layout), 0);
    assert_eq!(LinedFlowLayout::requested_range_length(&layout), 10_000);

    // Only the lines crossing the 400 px realization window are realised: 4 lines of 3.
    let realised = realized(&repeater, 10_000);
    assert_eq!(realised, (0..12).collect::<Vec<_>>(), "only the visible lines are realised");
    for (line_index, line) in lines(&repeater, 12).iter().enumerate() {
        assert_eq!(line.len(), 3, "200 px items fill 600 px lines three at a time");
        for (column, rect) in line.iter().enumerate() {
            assert_eq!(rect.y, 110.0 * line_index as f32);
            assert_eq!(rect.x, 200.0 * column as f32);
            assert_eq!(rect.width, 200.0, "arranged with the width the ratio gives");
        }
    }
    // WinUI's fast-path extent: one line per 3 items plus the last, LineHeight each, LineSpacing
    // between.
    let line_count = 10_000f32 / 3.0;
    let line_count = line_count.ceil();
    assert_eq!(UIElement::desired_size(&repeater).height, line_count * 100.0 + (line_count - 1.0) * 10.0);
}

/// The arranged widths of the realised items `0..count`, line by line.
fn line_widths(repeater: &Strong<DependencyObject>, count: i32) -> Vec<Vec<f32>> {
    lines(repeater, count).iter().map(|line| line.iter().map(|rect| rect.width).collect()).collect()
}

#[test]
fn items_info_max_width_clamps_wide_items() {
    // 300 px items clamped to 150 px: four per 600 px line.
    let handler = InfoHandler { whole_collection: true, ratio: Some(|_| 3.0), max_width: Some(150.0), ..InfoHandler::default() };
    let (_root, repeater, _) = info_scene(600.0, 100.0, 1000, handler, |_| {});
    assert!(take_log().errors.is_empty());
    assert_eq!(realized(&repeater, 1000), (0..16).collect::<Vec<_>>());
    assert!(line_widths(&repeater, 16).iter().all(|line| line == &[150.0; 4]));
}

#[test]
fn items_info_min_width_widens_narrow_items() {
    // 50 px items widened to 200 px: three per line.
    let handler = InfoHandler { whole_collection: true, ratio: Some(|_| 0.5), min_width: Some(200.0), ..InfoHandler::default() };
    let (_root, repeater, _) = info_scene(600.0, 100.0, 1000, handler, |_| {});
    assert!(take_log().errors.is_empty());
    assert_eq!(realized(&repeater, 1000), (0..12).collect::<Vec<_>>());
    assert!(line_widths(&repeater, 12).iter().all(|line| line == &[200.0; 3]));
}

#[test]
fn items_info_per_item_min_widths_apply_to_their_items() {
    // 100 px items with a 200 px minimum each: three per line.
    let handler = InfoHandler {
        whole_collection: true,
        ratio: Some(|_| 1.0),
        min_widths: Some(|_| 200.0),
        ..InfoHandler::default()
    };
    let (_root, repeater, _) = info_scene(600.0, 100.0, 1000, handler, |_| {});
    assert!(take_log().errors.is_empty());
    assert!(line_widths(&repeater, 12).iter().all(|line| line == &[200.0; 3]));
}

#[test]
fn invalidate_items_info_raises_the_request_again() {
    let handler = InfoHandler { whole_collection: true, ratio: Some(|_| 2.0), ..InfoHandler::default() };
    let (root, repeater, layout) = info_scene(600.0, 100.0, 1000, handler, |_| {});
    take_log();
    root.layout().expect("layout");
    assert!(take_log().requests.is_empty(), "a clean layout does not ask again");

    // The app's ratios changed: 150 px items, four per line once the layout asks again.
    HANDLER.with(|handler| handler.borrow_mut().ratio = Some(|_| 1.5));
    LinedFlowLayout::invalidate_items_info(&layout);
    root.layout().expect("relayout");
    let log = take_log();
    assert!(!log.requests.is_empty(), "InvalidateItemsInfo re-raised ItemsInfoRequested");
    assert!(line_widths(&repeater, 16).iter().all(|line| line == &[150.0; 4]));
    assert_eq!(LinedFlowLayout::requested_range_length(&layout), 1000);
}

#[test]
fn items_info_for_the_requested_range_only_stays_on_the_regular_path() {
    let handler = InfoHandler { ratio: Some(|_| 2.0), ..InfoHandler::default() };
    let (_root, repeater, layout) = info_scene(600.0, 100.0, 10_000, handler, |_| {});
    let log = take_log();
    assert!(log.errors.is_empty(), "{:?}", log.errors);

    // The sized range comes from the info; only the realised lines inside it are realised.
    let start = LinedFlowLayout::requested_range_start_index(&layout);
    let length = LinedFlowLayout::requested_range_length(&layout);
    assert_eq!(start, 0);
    assert!(length > 0 && length < 10_000, "info for part of the collection, got {length}");
    let realised = realized(&repeater, 10_000);
    assert_eq!(realised[0], 0);
    assert_eq!(realised, (0..realised.len() as i32).collect::<Vec<_>>());
    assert!((realised.len() as i32) < length, "sized items beyond the realization window stay unrealised");
    for (line_index, line) in lines(&repeater, realised.len() as i32).iter().enumerate() {
        assert!(line.iter().all(|rect| rect.y == 100.0 * line_index as f32 && rect.width == 200.0));
    }
}

#[test]
fn items_info_shorter_than_requested_is_rejected_and_the_layout_measures_items() {
    let handler = InfoHandler { ratio: Some(|_| 2.0), short_by: 1, ..InfoHandler::default() };
    let (_root, repeater, layout) = info_scene(600.0, 100.0, 1000, handler, |_| {});
    let log = take_log();
    assert!(log.errors.contains(&ItemsInfoError::ArrayShorterThanRequested), "{:?}", log.errors);
    assert_eq!(LinedFlowLayout::requested_range_length(&layout), 0, "nothing was stored");
    // The regular path without info: items measured, laid out on their lines.
    let realised = realized(&repeater, 1000);
    assert_eq!(realised[0], 0);
    for (line_index, line) in lines(&repeater, realised.len() as i32).iter().enumerate() {
        assert!(line.iter().all(|rect| rect.y == 100.0 * line_index as f32));
        assert!(line_width(line) <= 600.0 + 0.5 * line.len() as f32);
    }
}

#[test]
fn items_range_start_index_outside_the_collection_is_rejected() {
    for (index, expected) in [(-1, ItemsInfoError::StartIndexNegative), (10_001, ItemsInfoError::StartIndexIncreased)] {
        let handler = InfoHandler { start_index: Some(index), ..InfoHandler::default() };
        let (_root, repeater, layout) = info_scene(600.0, 100.0, 1000, handler, |_| {});
        let log = take_log();
        assert!(log.errors.contains(&expected), "{index}: {:?}", log.errors);
        assert!(log.requests.iter().all(|&(start, _)| start >= 0), "the start index was not changed");
        assert_eq!(LinedFlowLayout::requested_range_start_index(&layout), -1);
        assert_eq!(realized(&repeater, 1000)[0], 0, "the regular path still lays the items out");
    }
}

#[test]
fn non_finite_aspect_ratios_are_rejected() {
    let handler = InfoHandler { whole_collection: true, ratio: Some(|index| if index == 3 { f64::NAN } else { 2.0 }), ..InfoHandler::default() };
    let (_root, repeater, layout) = info_scene(600.0, 100.0, 1000, handler, |_| {});
    assert!(take_log().errors.contains(&ItemsInfoError::NonFiniteValue));
    assert_eq!(LinedFlowLayout::requested_range_length(&layout), 0);
    for line in lines(&repeater, 8) {
        assert!(line.iter().all(|rect| rect.width.is_finite()));
    }
}

#[test]
fn removing_the_handler_returns_to_the_regular_path() {
    let handler = InfoHandler { whole_collection: true, ratio: Some(|_| 2.0), ..InfoHandler::default() };
    let (root, repeater, layout) = info_scene(600.0, 100.0, 1000, handler, |_| {});
    assert_eq!(LinedFlowLayout::requested_range_length(&layout), 1000);
    let token = SCENE_TOKEN.with(|token| token.get()).expect("scene handler");
    assert!(LinedFlowLayout::remove_items_info_requested(&layout, token));
    assert!(!LinedFlowLayout::remove_items_info_requested(&layout, token), "a token is removed once");
    take_log();

    LinedFlowLayout::invalidate_items_info(&layout);
    root.layout().expect("relayout");
    assert!(take_log().requests.is_empty(), "no listener, no request");
    assert_eq!(LinedFlowLayout::requested_range_length(&layout), 0, "the fast-path widths were dropped");
    // The Borders' own widths (100-200 px) now drive the lines, not the 200 px ratios.
    let realised = realized(&repeater, 1000);
    let lines = lines(&repeater, realised.len() as i32);
    let mut first = 0;
    for line in &lines {
        let wanted: f64 = (first..first + line.len()).map(width_of).sum();
        if wanted <= 600.0 {
            assert!(close(line_width(line), wanted as f32), "measured widths, {} vs {wanted}", line_width(line));
        }
        first += line.len();
    }
    assert!(lines.iter().any(|line| line.len() != 3), "not the ratio-driven three-per-line layout");
}

// --- 07-38: locked and frozen items -----------------------------------------------------------

thread_local! {
    static UNLOCKED_COUNT: Cell<u32> = const { Cell::new(0) };
    static UNLOCKED_SENDER: Cell<usize> = const { Cell::new(0) };
}

extern "C" fn on_items_unlocked(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    UNLOCKED_COUNT.with(|count| count.set(count.get() + 1));
    UNLOCKED_SENDER.with(|address| address.set(sender as *const DependencyObject as usize));
}

fn offset(element: &DependencyObject) -> uno_types::PointF {
    UIElement::layout_offset(element)
}

#[test]
fn lock_item_to_line_pins_item_57_across_a_resize() {
    UNLOCKED_COUNT.with(|count| count.set(0));
    let root = root(600.0, 3000.0);
    let collection = items(200, |index| border(width_of(index), 100.0));
    let layout = layout_with_line_height(100.0);
    let token = LinedFlowLayout::add_items_unlocked(&layout, on_items_unlocked, std::ptr::null_mut(), None);
    let repeater = repeater(&collection, &layout);
    root.set_content(&repeater);
    root.layout().expect("layout");

    let before_line = (slot(&repeater, 57).y / 100.0).round() as i32;
    let before_lines: Vec<usize> = lines(&repeater, 57).iter().map(Vec::len).collect();
    let locked_line = LinedFlowLayout::lock_item_to_line(&layout, 57).expect("in range");
    assert_eq!(locked_line, before_line, "LockItemToLine returns the item's current line");
    assert_eq!(UNLOCKED_COUNT.with(Cell::get), 0, "locking raises no ItemsUnlocked");

    // A 620 px resize changes the line assignment but keeps the snapped average items per line
    // (4.18), so the lock holds: item 57 stays on its line while the surrounding lines re-flow.
    root.content_root().set_size(SizeF { width: 620.0, height: 3000.0 });
    root.layout().expect("relayout");
    assert_eq!(
        (slot(&repeater, 57).y / 100.0).round() as i32,
        locked_line,
        "item 57 stays on its locked line at 620 px"
    );
    let after_lines: Vec<usize> = lines(&repeater, 57).iter().map(Vec::len).collect();
    assert_ne!(after_lines, before_lines, "the surrounding lines re-flow");
    assert_eq!(UNLOCKED_COUNT.with(Cell::get), 0, "the lock survived the resize");

    // A 500 px resize changes the snapped average items per line (4.18 -> 3.45): WinUI's
    // SetAverageItemsPerLine unlocks the items and UnlockItems raises ItemsUnlocked once.
    root.content_root().set_size(SizeF { width: 500.0, height: 3000.0 });
    root.layout().expect("relayout");
    assert_eq!(UNLOCKED_COUNT.with(Cell::get), 1, "UnlockItems raised ItemsUnlocked once");
    assert_ne!(
        (slot(&repeater, 57).y / 100.0).round() as i32,
        locked_line,
        "the unlocked item re-flows with the new average items per line"
    );
    assert!(LinedFlowLayout::remove_items_unlocked(&layout, token));
    assert!(!LinedFlowLayout::remove_items_unlocked(&layout, token), "a token is removed once");
}

#[test]
fn lock_item_to_line_rejects_out_of_range_and_defers_before_measure() {
    let root = root(600.0, 3000.0);
    let collection = items(10, |index| border(width_of(index), 100.0));
    let layout = layout_with_line_height(100.0);
    // Before the layout is attached to a repeater there are no items to lock.
    assert_eq!(
        LinedFlowLayout::lock_item_to_line(&layout, 0),
        Err(LinedFlowLayoutError::OutOfRange),
        "no items: out of range"
    );
    let host = repeater(&collection, &layout);
    root.set_content(&host);
    root.layout().expect("layout");
    for index in [-1, 10, 11] {
        assert_eq!(
            LinedFlowLayout::lock_item_to_line(&layout, index),
            Err(LinedFlowLayoutError::OutOfRange),
            "item index {index} is outside 0..10"
        );
    }
    assert_eq!(LinedFlowLayout::lock_item_to_line(&layout, 9).expect("in range"), 2, "the last item is in range");

    // LineHeight 0: the measure pass sets no average items per line, so locking is deferred (-1).
    let zero_root = support::TestRoot::new(SizeF { width: 600.0, height: 3000.0 }, 1.0);
    let zero_layout = layout_with_line_height(0.0);
    let zero_repeater = repeater(&collection, &zero_layout);
    zero_root.set_content(&zero_repeater);
    zero_root.layout().expect("layout");
    assert_eq!(
        LinedFlowLayout::lock_item_to_line(&zero_layout, 4),
        Ok(-1),
        "LockItemToLine returns -1 when ActualLineHeight <= 0"
    );
}

// --- Given_LinedFlowLayout (uno@2644c82a6f) ---------------------------------------------------

#[test]
fn when_hosted_in_items_repeater_then_realizes_expected_line_geometry() {
    let root = root(400.0, 1000.0);
    let collection = items(20, |_| border(100.0, 50.0));
    let layout = layout_with_line_height(50.0);
    LinedFlowLayout::set_line_spacing(&layout, 4.0).expect("LineSpacing");
    LinedFlowLayout::set_min_item_spacing(&layout, 4.0).expect("MinItemSpacing");
    let sut = repeater(&collection, &layout);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    root.set_content(&sut);
    root.layout().expect("layout");

    let first = ItemsRepeater::try_get_element(&sut, 0).expect("item 0 realised");
    let second = ItemsRepeater::try_get_element(&sut, 1).expect("item 1 realised");
    let third = ItemsRepeater::try_get_element(&sut, 2).expect("item 2 realised");
    let fourth = ItemsRepeater::try_get_element(&sut, 3).expect("item 3 realised");

    assert!(UIElement::render_size(&sut).height > 50.0, "the repeater is taller than one line");
    assert!(close(UIElement::render_size(&first).width, 100.0), "first width");
    assert!(close(UIElement::render_size(&first).height, 50.0), "first height");
    assert!(close(offset(&second).y, offset(&first).y), "second on the first line");
    assert!(close(offset(&third).y, offset(&first).y), "third on the first line");
    assert!(close(offset(&fourth).x, offset(&first).x), "fourth starts at the line's left edge");
    assert!(close(offset(&fourth).y, offset(&first).y + 54.0), "fourth on the second line");
}

#[test]
fn when_constructed_then_defaults_match_win_ui() {
    let sut = LinedFlowLayout::create();
    assert!(LinedFlowLayout::line_height(&sut).is_nan(), "LineHeight defaults to NaN");
    assert_eq!(LinedFlowLayout::actual_line_height(&sut), 0.0);
    assert_eq!(LinedFlowLayout::line_spacing(&sut), 0.0);
    assert_eq!(LinedFlowLayout::min_item_spacing(&sut), 0.0);
    assert_eq!(LinedFlowLayout::items_justification(&sut), ITEMS_JUSTIFICATION_START);
    assert_eq!(LinedFlowLayout::items_stretch(&sut), ITEMS_STRETCH_NONE);
}

#[test]
fn when_properties_set_then_round_trip() {
    let sut = LinedFlowLayout::create();
    LinedFlowLayout::set_line_height(&sut, 48.0).expect("LineHeight");
    LinedFlowLayout::set_line_spacing(&sut, 4.0).expect("LineSpacing");
    LinedFlowLayout::set_min_item_spacing(&sut, 6.0).expect("MinItemSpacing");
    LinedFlowLayout::set_items_justification(&sut, ITEMS_JUSTIFICATION_SPACE_EVENLY).expect("ItemsJustification");
    LinedFlowLayout::set_items_stretch(&sut, ITEMS_STRETCH_FILL).expect("ItemsStretch");

    assert_eq!(LinedFlowLayout::line_height(&sut), 48.0);
    assert_eq!(LinedFlowLayout::line_spacing(&sut), 4.0);
    assert_eq!(LinedFlowLayout::min_item_spacing(&sut), 6.0);
    assert_eq!(LinedFlowLayout::items_justification(&sut), ITEMS_JUSTIFICATION_SPACE_EVENLY);
    assert_eq!(LinedFlowLayout::items_stretch(&sut), ITEMS_STRETCH_FILL);
}

#[test]
fn when_items_info_requested_then_public_sizing_info_controls_geometry() {
    const RATIOS: [f64; 4] = [1.0, 2.0, 0.5, 1.0];
    const MIN_WIDTHS: [f64; 4] = [60.0, 10.0, 30.0, 10.0];
    const MAX_WIDTHS: [f64; 4] = [100.0, 70.0, 100.0, 100.0];
    let handler = InfoHandler {
        whole_collection: true,
        ratio: Some(|index| RATIOS[index % 4]),
        min_width: Some(10.0),
        max_width: Some(100.0),
        min_widths: Some(|index| MIN_WIDTHS[index % 4]),
        max_widths: Some(|index| MAX_WIDTHS[index % 4]),
        ..InfoHandler::default()
    };
    let (_root, sut, layout) = info_scene(240.0, 40.0, 4, handler, |layout| {
        LinedFlowLayout::set_min_item_spacing(layout, 5.0).expect("MinItemSpacing");
    });
    let log = take_log();
    assert!(log.errors.is_empty(), "{:?}", log.errors);
    assert_eq!(log.requests[0], (0, 4), "the request covers the whole collection");
    assert_eq!(LinedFlowLayout::requested_range_start_index(&layout), 0);
    assert_eq!(LinedFlowLayout::requested_range_length(&layout), 4);

    let first = ItemsRepeater::try_get_element(&sut, 0).expect("item 0 realised");
    let second = ItemsRepeater::try_get_element(&sut, 1).expect("item 1 realised");
    let third = ItemsRepeater::try_get_element(&sut, 2).expect("item 2 realised");

    assert!(close(slot(&sut, 0).width, 60.0), "first width from its 60 px minimum, got {}", slot(&sut, 0).width);
    assert!(close(slot(&sut, 1).width, 70.0), "second width clamped to its 70 px maximum, got {}", slot(&sut, 1).width);
    assert!(close(slot(&sut, 2).width, 30.0), "third width from its 30 px minimum, got {}", slot(&sut, 2).width);
    assert!(close(offset(&second).y, offset(&first).y), "second on the first line");
    assert!(close(offset(&third).y, offset(&first).y), "third on the first line");
}

#[test]
fn when_invalidate_items_info_then_requests_and_applies_updated_sizing_info() {
    let handler = InfoHandler { whole_collection: true, ratio: Some(|_| 1.0), ..InfoHandler::default() };
    let (root, sut, layout) = info_scene(240.0, 40.0, 4, handler, |layout| {
        LinedFlowLayout::set_min_item_spacing(layout, 5.0).expect("MinItemSpacing");
    });
    let log = take_log();
    assert!(log.errors.is_empty(), "{:?}", log.errors);
    assert!(close(slot(&sut, 0).width, 40.0), "40 px items at ratio 1.0, got {}", slot(&sut, 0).width);
    assert!(!log.requests.is_empty(), "the first layout requested the sizing info");

    // The app's ratios changed: item 0 is now twice as wide.
    HANDLER.with(|handler| {
        handler.borrow_mut().ratio = Some(|index| if index == 0 { 2.0 } else { 1.0 });
    });
    LinedFlowLayout::invalidate_items_info(&layout);
    root.layout().expect("relayout");

    let log = take_log();
    assert!(!log.requests.is_empty(), "InvalidateItemsInfo re-raised ItemsInfoRequested");
    assert!(close(slot(&sut, 0).width, 80.0), "the updated 2.0 ratio gives 80 px, got {}", slot(&sut, 0).width);
    assert_eq!(LinedFlowLayout::requested_range_start_index(&layout), 0);
    assert_eq!(LinedFlowLayout::requested_range_length(&layout), 4);
}

#[test]
fn when_lock_item_to_line_then_hook_reports_lock_and_collection_change_unlocks_items() {
    UNLOCKED_COUNT.with(|count| count.set(0));
    UNLOCKED_SENDER.with(|address| address.set(0));
    let root = root(170.0, 600.0);
    let collection = items(6, |_| border(50.0, 40.0));
    let layout = layout_with_line_height(40.0);
    LinedFlowLayout::set_min_item_spacing(&layout, 5.0).expect("MinItemSpacing");
    let token = LinedFlowLayout::add_items_unlocked(&layout, on_items_unlocked, std::ptr::null_mut(), None);
    let sut = repeater(&collection, &layout);
    root.set_content(&sut);
    root.layout().expect("layout");

    let first = ItemsRepeater::try_get_element(&sut, 0).expect("item 0 realised");
    let fifth = ItemsRepeater::try_get_element(&sut, 4).expect("item 4 realised");
    assert!(offset(&fifth).y > offset(&first).y, "item 4 is on a later line");

    let line_index = LinedFlowLayout::lock_item_to_line(&layout, 4).expect("in range");
    assert!(line_index > 0, "item 4 is locked on its (non-first) line, got {line_index}");
    assert_eq!(UNLOCKED_COUNT.with(Cell::get), 0, "locking raises no ItemsUnlocked");

    // The data source change unlocks the items and raises ItemsUnlocked on the layout.
    ItemCollection::append(&collection, Value::Object(border(50.0, 40.0)));
    root.layout().expect("relayout");
    assert_eq!(UNLOCKED_COUNT.with(Cell::get), 1, "the collection change raised ItemsUnlocked once");
    assert_eq!(
        UNLOCKED_SENDER.with(Cell::get),
        &*layout as *const DependencyObject as usize,
        "the layout is the event sender"
    );
    assert!(LinedFlowLayout::remove_items_unlocked(&layout, token));
}

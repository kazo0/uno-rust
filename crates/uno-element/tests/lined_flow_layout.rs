//! `LinedFlowLayout` regular path (LAYT-04, D-08a): items of varying aspect ratio laid into lines
//! of one height inside an `ItemsRepeater`, plus the `LinedFlowLayoutItemAspectRatios` rows.

mod support;

use std::cell::RefCell;
use std::collections::HashMap;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::repeater::lined_flow_layout::{
    ITEMS_JUSTIFICATION_CENTER, ITEMS_JUSTIFICATION_END, ITEMS_JUSTIFICATION_SPACE_AROUND,
    ITEMS_JUSTIFICATION_SPACE_BETWEEN, ITEMS_JUSTIFICATION_SPACE_EVENLY, ITEMS_JUSTIFICATION_START,
    ITEMS_STRETCH_FILL,
};
use uno_element::repeater::{ItemAspectRatio, ItemsRepeater, LinedFlowLayout, LinedFlowLayoutItemAspectRatios};
use uno_element::{Border, ItemCollection, Panel, UIElement};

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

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

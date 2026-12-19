//! Concrete repeater layouts (LAYT-04, SC3): `StackLayout`, `UniformGridLayout` and
//! `FlowLayout` over `FlowLayoutAlgorithm`, virtualising against the effective viewport through
//! `ViewportManagerWithPlatformFeatures`.

mod support;

use std::cell::RefCell;

use uno_base::Strong;
use uno_meta::tables::{
    PROP_CANVAS_TOP, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, PROP_ITEMSREPEATER_VERTICALCACHELENGTH,
};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::repeater::{
    FlowLayout, ItemsRepeater, ItemsRepeaterElementPreparedEventArgs, StackLayout, UniformGridLayout,
};
use uno_element::{Border, Canvas, ItemCollection, UIElement, UIElementCollection};

// --- helpers ---------------------------------------------------------------------------------

fn root(width: f32, height: f32) -> support::TestRoot {
    support::TestRoot::new(SizeF { width, height }, 1.0)
}

/// A Border of the given size (`NaN` leaves a dimension unset).
fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    if !width.is_nan() {
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    }
    if !height.is_nan() {
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    }
    border
}

/// An `ItemCollection` of `count` Borders (data as elements) built by `make`.
fn items(count: usize, make: impl Fn(usize) -> Strong<DependencyObject>) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for index in 0..count {
        ItemCollection::append(&collection, Value::Object(make(index)));
    }
    collection
}

fn repeater(collection: &Strong<DependencyObject>, layout: Option<&Strong<DependencyObject>>) -> Strong<DependencyObject> {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection.clone())).expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, layout).expect("Layout");
    repeater
}

fn zero_cache(repeater: &DependencyObject) {
    support::set_f64(repeater, PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, 0.0);
    support::set_f64(repeater, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, 0.0);
}

/// The data indices realised by the repeater's layout.
fn realized(repeater: &Strong<DependencyObject>, count: i32) -> Vec<i32> {
    (0..count)
        .filter(|&index| ItemsRepeater::try_get_element(repeater, index).is_some())
        .collect()
}

fn element(repeater: &Strong<DependencyObject>, index: i32) -> Strong<DependencyObject> {
    ItemsRepeater::try_get_element(repeater, index).unwrap_or_else(|| panic!("index {index} realised"))
}

fn slot(repeater: &Strong<DependencyObject>, index: i32) -> RectF {
    UIElement::layout_slot(&element(repeater, index)).expect("arranged")
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF { x, y, width, height }
}

thread_local! {
    static PREPARED: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_prepared(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    args: &mut uno_props::RoutedEventArgs,
) {
    let args = args
        .payload::<Strong<DependencyObject>>()
        .expect("prepared args payload")
        .clone();
    let index = ItemsRepeaterElementPreparedEventArgs::index(&args);
    PREPARED.with(|prepared| prepared.borrow_mut().push(index));
}

fn record_element_prepared(repeater: &Strong<DependencyObject>) {
    PREPARED.with(|prepared| prepared.borrow_mut().clear());
    UIElement::add_handler(
        repeater,
        uno_props::EventIndex(uno_meta::tables::EVENT_ITEMSREPEATER_ELEMENTPREPARED),
        record_prepared,
        std::ptr::null_mut(),
        None,
        false,
    );
}

fn prepared() -> Vec<i32> {
    PREPARED.with(|prepared| prepared.borrow().clone())
}

// --- Task 1: tracer -------------------------------------------------------------------------

#[test]
fn stack_layout_realises_only_the_visible_items_of_a_thousand() {
    let root = root(400.0, 300.0);
    let collection = items(1000, |_| sized_border(f64::NAN, 30.0));
    let layout = StackLayout::create();
    let repeater = repeater(&collection, Some(&layout));
    zero_cache(&repeater);
    record_element_prepared(&repeater);
    root.set_content(&repeater);
    root.layout().expect("layout");

    // 10 items fill the 300 px viewport; item 10 starts exactly at its edge and is realised
    // too (the flow algorithm stops after the first element at or past the window end).
    let realised = realized(&repeater, 1000);
    assert_eq!(realised, (0..=10).collect::<Vec<_>>());
    let children = ItemsRepeater::children(&repeater).expect("children");
    assert!(UIElementCollection::size(&children) <= 11, "no element beyond the window is kept");

    let mut prepared = prepared();
    prepared.sort_unstable();
    prepared.dedup();
    assert_eq!(prepared, realised, "ElementPrepared was raised for exactly the realised items");

    for index in 0..=10 {
        assert_eq!(slot(&repeater, index), rect(0.0, 30.0 * index as f32, 400.0, 30.0));
    }
}

/// A repeater in a Canvas is measured with infinite space; the Canvas offset moves the window.
fn canvas_with(repeater: &Strong<DependencyObject>, top: f64) -> Strong<DependencyObject> {
    let canvas = Canvas::create();
    support::append_child(&canvas, repeater);
    support::set_f64(repeater, PROP_CANVAS_TOP, top);
    canvas
}

#[test]
fn stack_layout_realises_a_disconnected_window_from_the_estimated_anchor() {
    let root = root(400.0, 300.0);
    let collection = items(1000, |_| sized_border(100.0, 30.0));
    let layout = StackLayout::create();
    let repeater = repeater(&collection, Some(&layout));
    // A finite width keeps the minor axis finite (an infinite minor size is a single line in
    // the scrolling direction, `m_scrollOrientationSameAsFlow`).
    support::set_f64(&repeater, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    root.set_content(&canvas_with(&repeater, -3000.0));
    root.layout().expect("layout");

    // The effective viewport is y = 3000..3300 in repeater space. The anchor is estimated at
    // 3000 / 30 = item 100; generating backward realises item 99, whose end touches the window.
    assert_eq!(realized(&repeater, 1000), (99..=110).collect::<Vec<_>>());
    for index in 99..=110 {
        assert_eq!(slot(&repeater, index), rect(0.0, 30.0 * index as f32, 400.0, 30.0));
    }
    // The extent is estimated from the average item size (30 px x 1000 items).
    assert_eq!(UIElement::desired_size(&repeater), SizeF { width: 400.0, height: 30000.0 });

    // Moving the window to 3150..3450 recycles what left it (keeping one element outside, as
    // ElementManager::DiscardElementsOutsideWindow tolerates) and realises what entered it.
    support::set_f64(&repeater, PROP_CANVAS_TOP, -3150.0);
    root.layout().expect("relayout");
    assert_eq!(realized(&repeater, 1000), (103..=115).collect::<Vec<_>>());
}

#[test]
fn zero_size_items_realise_every_item_and_terminate() {
    let root = root(400.0, 300.0);
    let collection = items(50, |_| sized_border(f64::NAN, 0.0));
    let layout = StackLayout::create();
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout terminates");
    // Every zero-height item starts inside the window, so generation runs to the item count.
    assert_eq!(realized(&repeater, 50), (0..50).collect::<Vec<_>>());
}

#[test]
fn stack_layout_spacing_and_horizontal_orientation() {
    let root = root(300.0, 200.0);
    let collection = items(100, |_| sized_border(40.0, f64::NAN));
    let layout = StackLayout::create();
    StackLayout::set_orientation(&layout, 1).expect("Orientation");
    StackLayout::set_spacing(&layout, 10.0).expect("Spacing");
    assert_eq!(uno_element::repeater::Layout::index_based_layout_orientation(&layout), 2, "LeftToRight");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // 40 px items every 50 px: 0, 50, ... 250 start inside 300 px, 300 is the edge item.
    assert_eq!(realized(&repeater, 100), (0..=6).collect::<Vec<_>>());
    for index in 0..=6 {
        assert_eq!(slot(&repeater, index), rect(50.0 * index as f32, 0.0, 40.0, 200.0));
    }
}

#[test]
fn stack_layout_with_virtualization_disabled_realises_every_item() {
    let root = root(400.0, 300.0);
    let collection = items(40, |_| sized_border(f64::NAN, 30.0));
    let layout = StackLayout::create();
    StackLayout::set_is_virtualization_enabled(&layout, false).expect("IsVirtualizationEnabled");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(realized(&repeater, 40), (0..40).collect::<Vec<_>>());
    assert_eq!(slot(&repeater, 39), rect(0.0, 1170.0, 400.0, 30.0));
}

#[test]
fn null_layout_is_the_shared_default_stack_layout() {
    let root = root(400.0, 300.0);
    let collection = items(100, |_| sized_border(f64::NAN, 50.0));
    let repeater = repeater(&collection, None);
    assert!(ItemsRepeater::layout(&repeater).is_none(), "Layout stays null");
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(realized(&repeater, 100), (0..=6).collect::<Vec<_>>());
    assert_eq!(slot(&repeater, 3), rect(0.0, 150.0, 400.0, 50.0));
}

#[test]
fn one_stack_layout_serves_two_repeaters_with_separate_state() {
    let root = root(400.0, 300.0);
    let layout = StackLayout::create();
    let first = repeater(&items(100, |_| sized_border(f64::NAN, 30.0)), Some(&layout));
    let second = repeater(&items(100, |_| sized_border(f64::NAN, 100.0)), Some(&layout));
    let panel = uno_element::StackPanel::create();
    support::set_f64(&first, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
    support::set_f64(&second, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
    support::append_child(&panel, &first);
    support::append_child(&panel, &second);
    root.set_content(&panel);
    root.layout().expect("layout");

    // An effective viewport is not clipped to the element itself: the first repeater sees the
    // whole 300 px window, the second (at y = 150) sees y = -150..150.
    assert_eq!(realized(&first, 100), (0..=10).collect::<Vec<_>>());
    assert_eq!(realized(&second, 100), (0..=2).collect::<Vec<_>>());
    assert_eq!(slot(&second, 1), rect(0.0, 100.0, 400.0, 100.0));
    assert_eq!(slot(&first, 4), rect(0.0, 120.0, 400.0, 30.0));
}

// --- Task 2: UniformGridLayout and FlowLayout ------------------------------------------------

#[test]
fn uniform_grid_layout_realises_only_the_visible_rows_of_a_thousand() {
    let root = root(400.0, 300.0);
    let collection = items(1000, |_| sized_border(100.0, 50.0));
    let layout = UniformGridLayout::create();
    assert_eq!(uno_element::repeater::Layout::index_based_layout_orientation(&layout), 2, "LeftToRight");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // Four 100 px columns; six 50 px rows fill 300 px, and item 24 (row 6, y = 300) is the
    // item past the window edge the generator realises before it stops.
    assert_eq!(realized(&repeater, 1000), (0..=24).collect::<Vec<_>>());
    assert_eq!(slot(&repeater, 0), rect(0.0, 0.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 5), rect(100.0, 50.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 23), rect(300.0, 250.0, 100.0, 50.0));
}

#[test]
fn uniform_grid_layout_vertical_orientation_scrolls_horizontally() {
    let root = root(400.0, 300.0);
    let collection = items(1000, |_| sized_border(100.0, 50.0));
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_orientation(&layout, 0).expect("Orientation");
    UniformGridLayout::set_min_row_spacing(&layout, 10.0).expect("MinRowSpacing");
    UniformGridLayout::set_min_column_spacing(&layout, 20.0).expect("MinColumnSpacing");
    assert_eq!(uno_element::repeater::Layout::index_based_layout_orientation(&layout), 1, "TopToBottom");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // Items flow top to bottom: (300 + 10) / 60 = 5 per column; columns every 120 px.
    assert_eq!(slot(&repeater, 1), rect(0.0, 60.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 5), rect(120.0, 0.0, 100.0, 50.0));
    // Columns at x = 0, 120, 240, 360 start inside 400 px; item 20 (column 5, x = 480) is the
    // one element past the window the generator realises before it stops.
    let realised = realized(&repeater, 1000);
    assert_eq!(realised, (0..=20).collect::<Vec<_>>());
}

#[test]
fn uniform_grid_layout_maximum_rows_or_columns_caps_the_line() {
    let root = root(400.0, 300.0);
    let collection = items(10, |_| sized_border(50.0, 50.0));
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_maximum_rows_or_columns(&layout, 3).expect("MaximumRowsOrColumns");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(slot(&repeater, 2), rect(100.0, 0.0, 50.0, 50.0));
    assert_eq!(slot(&repeater, 3), rect(0.0, 50.0, 50.0, 50.0));
    assert_eq!(slot(&repeater, 9), rect(0.0, 150.0, 50.0, 50.0));
}

#[test]
fn flow_layout_realises_only_the_visible_lines_of_a_thousand() {
    let root = root(300.0, 200.0);
    let collection = items(1000, |_| sized_border(60.0, 40.0));
    let layout = FlowLayout::create();
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // Five 60 px items fill each 300 px line (remaining space 0 still fits); five 40 px lines
    // fill 200 px, and item 25 (line 6, y = 200) is the edge item.
    assert_eq!(realized(&repeater, 1000), (0..=25).collect::<Vec<_>>());
    assert_eq!(slot(&repeater, 4), rect(240.0, 0.0, 60.0, 40.0));
    assert_eq!(slot(&repeater, 7), rect(120.0, 40.0, 60.0, 40.0));
}

#[test]
fn flow_layout_lines_take_the_tallest_item_and_wrap_on_overflow() {
    let root = root(300.0, 400.0);
    // 100 px wide items: three fit per line. Heights vary inside each line.
    let heights = [30.0, 50.0, 40.0, 20.0, 20.0, 60.0, 10.0];
    let collection = items(heights.len(), |index| sized_border(100.0, heights[index]));
    let layout = FlowLayout::create();
    FlowLayout::set_min_row_spacing(&layout, 5.0).expect("MinRowSpacing");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // Line 1 is 50 tall, so line 2 starts at 55; line 2 is 60 tall, so line 3 starts at 120.
    // Arrange gives every item of a line the line's height.
    assert_eq!(slot(&repeater, 0), rect(0.0, 0.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 2), rect(200.0, 0.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 3), rect(0.0, 55.0, 100.0, 60.0));
    assert_eq!(slot(&repeater, 5), rect(200.0, 55.0, 100.0, 60.0));
    assert_eq!(slot(&repeater, 6), rect(0.0, 120.0, 100.0, 10.0));
}

// --- Task 3: ported upstream tests -----------------------------------------------------------
//
// FlowLayoutTests.mux.cs, FlowLayoutCollectionChangeTests.mux.cs, Given_UniformGridLayout.cs and
// the LayoutTests/ItemTemplateTests rows parked on 07-31. Test-local translations of the
// upstream helpers:
//
// - `LayoutPanel` (`Microsoft.UI.Xaml.Controls.LayoutPanel`, not in the API model) is a Panel
//   that runs its layout through a NonVirtualizingLayoutContext over its children
//   (`layout_panel` below), which is what WinUI's LayoutPanel does.
// - `Common/OrientationBasedMeasures` is `Om`, with its layout rounding at scale 1. The helper
//   rounds with C# `Math.Round` (ties to even) to mimic layout rounding; `Om` rounds as WinUI's
//   layout rounding does (`XcpRound`, ties up), which is what the layout slot holds. They differ
//   only at exact halves (ValidateGridLayoutJustificationAndStretch's 122.5 px Uniform item).
// - A `Button` given an explicit `Width`/`Height` is a Border of that size; a `Button` sized by
//   its template (the 32 px default height) is a 64 x 32 Border.

use uno_element::repeater::{FlowLayoutOverrides, Layout};
use uno_element::Panel;

/// `ScrollOrientation` as the upstream tests iterate it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum So {
    Vertical,
    Horizontal,
}

const SCROLL_ORIENTATIONS: [So; 2] = [So::Vertical, So::Horizontal];

impl So {
    /// `ToLayoutOrientation()`: Vertical -> Orientation.Vertical (0), Horizontal -> 1.
    fn layout_orientation(self) -> i64 {
        match self {
            So::Vertical => 0,
            So::Horizontal => 1,
        }
    }

    /// `ToOrthogonalLayoutOrientation()`: Vertical -> Orientation.Horizontal (1).
    fn orthogonal_layout_orientation(self) -> i64 {
        1 - self.layout_orientation()
    }
}

/// `Common/OrientationBasedMeasures` (with `useLayoutRounding` at scale 1).
#[derive(Clone, Copy)]
struct Om {
    vertical: bool,
}

impl Om {
    fn new(so: So) -> Self {
        Om { vertical: so == So::Vertical }
    }
    fn round(value: f64) -> f32 {
        (value + 0.5).floor() as f32
    }
    fn major(&self, size: SizeF) -> f32 {
        Self::round(if self.vertical { size.height } else { size.width } as f64)
    }
    fn minor(&self, size: SizeF) -> f32 {
        Self::round(if self.vertical { size.width } else { size.height } as f64)
    }
    fn major_start(&self, rect: RectF) -> f32 {
        if self.vertical { rect.y } else { rect.x }
    }
    fn minor_start(&self, rect: RectF) -> f32 {
        if self.vertical { rect.x } else { rect.y }
    }
    /// `SetMajorStart(ref rect, value)`.
    fn with_major_start(&self, mut rect: RectF, value: f64) -> RectF {
        let value = Self::round(value);
        if self.vertical {
            rect.y = value;
        } else {
            rect.x = value;
        }
        rect
    }
    /// `SetMinorStart(ref rect, value)`.
    fn with_minor_start(&self, mut rect: RectF, value: f64) -> RectF {
        let value = Self::round(value);
        if self.vertical {
            rect.x = value;
        } else {
            rect.y = value;
        }
        rect
    }
    fn minor_major_rect(&self, minor: f64, major: f64, minor_size: f64, major_size: f64) -> RectF {
        let (mi, ma, mis, mas) = (
            Self::round(minor),
            Self::round(major),
            Self::round(minor_size),
            Self::round(major_size),
        );
        if self.vertical {
            rect(mi, ma, mis, mas)
        } else {
            rect(ma, mi, mas, mis)
        }
    }
}

/// `LayoutPanel`: a Panel running `Layout` through a `NonVirtualizingLayoutContext` over its
/// children, re-measured when the layout invalidates (LayoutPanel.cpp).
mod layout_panel {
    use super::*;
    use std::cell::Cell;
    use std::mem::ManuallyDrop;
    use uno_element::repeater::{NonVirtualizingLayoutContext, NonVirtualizingLayoutContextOverrides};
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::{TYPE_NONVIRTUALIZINGLAYOUTCONTEXT, TYPE_PANEL};
    use uno_props::ClassVTable;

    type LayoutSlot = (Strong<DependencyObject>, u64, u64);

    struct Entry {
        id: u64,
        panel: uno_base::Weak<DependencyObject>,
        context: Strong<DependencyObject>,
        layout: Option<LayoutSlot>,
    }

    thread_local! {
        // Never dropped: tearing objects down at thread exit would touch torn-down thread-locals.
        static PANELS: ManuallyDrop<RefCell<Vec<Entry>>> =
            const { ManuallyDrop::new(RefCell::new(Vec::new())) };
        static NEXT: Cell<u64> = const { Cell::new(1) };
    }

    fn with_entry<R>(pred: impl Fn(&Entry) -> bool, f: impl FnOnce(&mut Entry) -> R) -> Option<R> {
        PANELS.with(|panels| panels.borrow_mut().iter_mut().find(|e| pred(e)).map(f))
    }

    fn is_panel(entry: &Entry, panel: &DependencyObject) -> bool {
        entry.panel.upgrade().is_some_and(|p| std::ptr::eq(&*p, panel))
    }

    pub fn children(panel: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        let Some(collection) = Panel::children(panel) else {
            return Vec::new();
        };
        (0..UIElementCollection::size(&collection))
            .filter_map(|index| match UIElementCollection::get_at(&collection, index) {
                Ok(Value::Object(child)) => Some(child),
                _ => None,
            })
            .collect()
    }

    fn context_children(context: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
        with_entry(|e| e.context.ptr_eq(context), |e| e.panel.upgrade())
            .flatten()
            .map_or_else(Vec::new, |panel| children(&panel))
    }

    static CONTEXT_OVERRIDES: NonVirtualizingLayoutContextOverrides =
        NonVirtualizingLayoutContextOverrides { children_core: Some(context_children) };

    static CONTEXT_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_NONVIRTUALIZINGLAYOUTCONTEXT),
        base: Some(NonVirtualizingLayoutContext::class_vtable()),
        overrides: Some(&CONTEXT_OVERRIDES),
        ..ClassVTable::EMPTY
    };

    static PANEL_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        for_each_child: Some(for_each_child),
        measure_override: Some(measure),
        arrange_override: Some(arrange),
        ..ClassVTable::EMPTY
    };

    fn for_each_child(element: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
        for child in children(element) {
            f(&child);
        }
    }

    fn layout_and_context(
        panel: &DependencyObject,
    ) -> Option<(Strong<DependencyObject>, Strong<DependencyObject>)> {
        with_entry(
            |e| is_panel(e, panel),
            |e| e.layout.as_ref().map(|(layout, _, _)| (layout.clone(), e.context.clone())),
        )
        .flatten()
    }

    fn measure(element: &DependencyObject, available: SizeF) -> SizeF {
        layout_and_context(element).map_or(SizeF::default(), |(layout, context)| {
            Layout::measure(&layout, &context, available)
        })
    }

    fn arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
        let size = SizeF { width: final_rect.width, height: final_rect.height };
        layout_and_context(element)
            .map_or(size, |(layout, context)| Layout::arrange(&layout, &context, size))
    }

    extern "C" fn invalidated(ctx: *mut std::ffi::c_void) {
        let id = ctx.addr() as u64;
        if let Some(panel) = with_entry(|e| e.id == id, |e| e.panel.upgrade()).flatten() {
            UIElement::invalidate_measure(&panel);
        }
    }

    /// `new LayoutPanel()`.
    pub fn create() -> Strong<DependencyObject> {
        let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PANEL_VTABLE);
        let context = NonVirtualizingLayoutContext::create_derived(
            TypeIndex(TYPE_NONVIRTUALIZINGLAYOUTCONTEXT),
            &CONTEXT_VTABLE,
        );
        let id = NEXT.with(|next| {
            let id = next.get();
            next.set(id + 1);
            id
        });
        PANELS.with(|panels| {
            panels
                .borrow_mut()
                .push(Entry { id, panel: panel.downgrade(), context, layout: None })
        });
        panel
    }

    /// `LayoutPanel.Layout = layout`.
    pub fn set_layout(panel: &Strong<DependencyObject>, layout: &Strong<DependencyObject>) {
        let (id, context, old) = with_entry(
            |e| is_panel(e, panel),
            |e| (e.id, e.context.clone(), e.layout.take()),
        )
        .expect("a LayoutPanel");
        if let Some((old, measure, arrange)) = old {
            Layout::uninitialize_for_context(&old, &context);
            Layout::remove_measure_invalidated_handler(&old, measure);
            Layout::remove_arrange_invalidated_handler(&old, arrange);
        }
        Layout::initialize_for_context(layout, &context);
        let ctx = std::ptr::without_provenance_mut::<std::ffi::c_void>(id as usize);
        let measure = Layout::add_measure_invalidated_handler(layout, invalidated, ctx);
        let arrange = Layout::add_arrange_invalidated_handler(layout, invalidated, ctx);
        with_entry(|e| e.id == id, |e| e.layout = Some((layout.clone(), measure, arrange)));
        UIElement::invalidate_measure(panel);
    }

    pub fn child(panel: &DependencyObject, index: usize) -> Strong<DependencyObject> {
        children(panel).swap_remove(index)
    }
}

fn panel_with(layout: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let panel = layout_panel::create();
    layout_panel::set_layout(&panel, layout);
    panel
}

fn add_child(panel: &Strong<DependencyObject>, child: Strong<DependencyObject>) {
    support::append_child(panel, &child);
}

/// `SetPanelMinorSize`.
fn set_panel_minor_size(panel: &DependencyObject, om: Om, value: f64) {
    let property = if om.vertical { PROP_FRAMEWORKELEMENT_WIDTH } else { PROP_FRAMEWORKELEMENT_HEIGHT };
    support::set_f64(panel, property, value);
}

/// `PopulatePanelWithButtons`: Buttons sized by their template (32 px tall).
fn populate_panel_with_buttons(panel: &Strong<DependencyObject>, count: usize) {
    for _ in 0..count {
        add_child(panel, sized_border(64.0, 32.0));
    }
}

fn layout_slot(element: &DependencyObject) -> RectF {
    UIElement::layout_slot(element).expect("arranged")
}

/// `ValidateChildBounds`.
fn assert_child_bounds(panel: &DependencyObject, expected: &[RectF]) {
    for (index, rect) in expected.iter().enumerate() {
        assert_eq!(layout_slot(&layout_panel::child(panel, index)), *rect, "child {index}");
    }
}

/// `ValidateElementsSizeInGridLayout`.
fn assert_elements_size_in_grid_layout(panel: &DependencyObject, width: f32, height: f32) {
    for child in layout_panel::children(panel) {
        let slot = layout_slot(&child);
        assert_eq!((slot.width, slot.height), (width, height));
    }
}

/// `ModifyElementSize` (`NaN` leaves a dimension unchanged).
fn modify_element_size(panel: &DependencyObject, index: usize, width: f64, height: f64) {
    let item = layout_panel::child(panel, index);
    if !width.is_nan() {
        support::set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, width);
    }
    if !height.is_nan() {
        support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    }
}

/// `ValidateStackLayoutChildrenLayoutBounds`.
fn assert_stack_layout_children_layout_bounds(
    om: Om,
    panel: &DependencyObject,
    panel_minor_size: f64,
    item_major_size: f64,
    item_spacing: f64,
) {
    let children = layout_panel::children(panel);
    let mut expected = om.minor_major_rect(0.0, 0.0, panel_minor_size, item_major_size);
    for child in &children {
        assert_eq!(layout_slot(child), expected);
        expected = om.with_major_start(expected, om.major_start(expected) as f64 + item_major_size + item_spacing);
    }
    let count = children.len() as f64;
    assert_eq!(
        om.major(UIElement::desired_size(panel)) as f64,
        count * item_major_size + (count - 1.0) * item_spacing
    );
}

/// `ValidateGridLayoutChildrenLayoutBounds`.
fn assert_grid_layout_children_layout_bounds(
    om: Om,
    panel: &DependencyObject,
    item_minor_size: f64,
    item_major_size: f64,
    min_row_spacing: f64,
    min_column_spacing: f64,
) {
    let desired = UIElement::desired_size(panel);
    let mut expected = om.minor_major_rect(0.0, 0.0, item_minor_size, item_major_size);
    let mut extent_major = 0.0;
    let (min_item_spacing, line_spacing) = if om.vertical {
        (min_column_spacing, min_row_spacing)
    } else {
        (min_row_spacing, min_column_spacing)
    };
    for child in layout_panel::children(panel) {
        assert_eq!(layout_slot(&child), expected);
        extent_major = om.major_start(expected) as f64 + item_major_size;
        expected = om.with_minor_start(expected, om.minor_start(expected) as f64 + item_minor_size + min_item_spacing);
        if om.minor_start(expected) as f64 + item_minor_size + min_item_spacing > om.minor(desired) as f64 {
            expected = om.with_minor_start(expected, 0.0);
            expected = om.with_major_start(expected, om.major_start(expected) as f64 + item_major_size + line_spacing);
        }
    }
    assert_eq!(extent_major, om.major(desired) as f64);
}

/// `ValidateFlowLayoutChildrenLayoutBounds`.
fn assert_flow_layout_children_layout_bounds(
    om: Om,
    panel: &DependencyObject,
    min_item_spacing: f64,
    line_spacing: f64,
    expected_item_size: Option<(f32, f32)>,
) {
    let desired = UIElement::desired_size(panel);
    let mut expected = om.minor_major_rect(0.0, 0.0, 0.0, 0.0);
    let mut extent_major = 0.0;
    let mut line_size = 0.0f64;
    for child in layout_panel::children(panel) {
        let child_desired = UIElement::desired_size(&child);
        let (width, height) =
            expected_item_size.unwrap_or((child_desired.width, child_desired.height));
        expected.width = width;
        expected.height = height;
        line_size = line_size.max(om.major(child_desired) as f64);
        assert_eq!(layout_slot(&child), expected);

        extent_major = om.major_start(expected) as f64 + line_size;
        expected = om.with_minor_start(expected, om.minor_start(expected) as f64 + om.minor(child_desired) as f64 + min_item_spacing,);
        if om.minor_start(expected) as f64 + om.minor(child_desired) as f64 + min_item_spacing
            > om.minor(desired) as f64
        {
            expected = om.with_minor_start(expected, 0.0);
            expected = om.with_major_start(expected, om.major_start(expected) as f64 + line_size + line_spacing);
        }
    }
    assert_eq!(extent_major, om.major(desired) as f64);
}

fn big_root() -> support::TestRoot {
    root(1000.0, 1000.0)
}

fn top_left(element: &DependencyObject) {
    support::set_enum(element, uno_meta::tables::PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_enum(element, uno_meta::tables::PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
}

#[test]
fn validate_stack_layout() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        const PANEL_MINOR_SIZE: f64 = 400.0;
        const ITEM_MAJOR_SIZE: f64 = 50.0;
        // An item smaller and an item bigger than the panel.
        for item_minor_size in [200.0, 800.0] {
            let root = big_root();
            let layout = StackLayout::create();
            StackLayout::set_orientation(&layout, so.layout_orientation()).expect("Orientation");
            let panel = panel_with(&layout);
            set_panel_minor_size(&panel, om, PANEL_MINOR_SIZE);
            for _ in 0..5 {
                let (width, height) = if om.vertical {
                    (item_minor_size, ITEM_MAJOR_SIZE)
                } else {
                    (ITEM_MAJOR_SIZE, item_minor_size)
                };
                add_child(&panel, sized_border(width, height));
            }
            root.set_content(&panel);
            root.layout().expect("layout");
            assert_stack_layout_children_layout_bounds(om, &panel, PANEL_MINOR_SIZE, ITEM_MAJOR_SIZE, 0.0);

            StackLayout::set_spacing(&layout, 10.0).expect("Spacing");
            root.layout().expect("layout");
            assert_stack_layout_children_layout_bounds(om, &panel, PANEL_MINOR_SIZE, ITEM_MAJOR_SIZE, 10.0);
        }
    }
}

#[test]
fn validate_grid_layout() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        const PANEL_MINOR_SIZE: f64 = 400.0;
        const ITEM_MAJOR_SIZE: f64 = 50.0;
        for item_minor_size in [100.0, 800.0] {
            let root = big_root();
            let layout = UniformGridLayout::create();
            UniformGridLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
            UniformGridLayout::set_items_justification(&layout, 0).expect("ItemsJustification");
            let (width, height) = if om.vertical {
                (item_minor_size, ITEM_MAJOR_SIZE)
            } else {
                (ITEM_MAJOR_SIZE, item_minor_size)
            };
            UniformGridLayout::set_min_item_width(&layout, width).expect("MinItemWidth");
            UniformGridLayout::set_min_item_height(&layout, height).expect("MinItemHeight");
            let panel = panel_with(&layout);
            top_left(&panel);
            set_panel_minor_size(&panel, om, PANEL_MINOR_SIZE);
            populate_panel_with_buttons(&panel, 10);
            // In a Canvas the panel gets all the space it needs.
            let canvas = Canvas::create();
            support::append_child(&canvas, &panel);
            root.set_content(&canvas);
            root.layout().expect("layout");
            assert_grid_layout_children_layout_bounds(om, &panel, item_minor_size, ITEM_MAJOR_SIZE, 0.0, 0.0);

            UniformGridLayout::set_min_row_spacing(&layout, 5.0).expect("MinRowSpacing");
            UniformGridLayout::set_min_column_spacing(&layout, 10.0).expect("MinColumnSpacing");
            root.layout().expect("layout");
            assert_grid_layout_children_layout_bounds(om, &panel, item_minor_size, ITEM_MAJOR_SIZE, 5.0, 10.0);

            UniformGridLayout::set_min_item_width(&layout, width * 2.0).expect("MinItemWidth");
            UniformGridLayout::set_min_item_height(&layout, height * 2.0).expect("MinItemHeight");
            root.layout().expect("layout");
            assert_grid_layout_children_layout_bounds(
                om,
                &panel,
                item_minor_size * 2.0,
                ITEM_MAJOR_SIZE * 2.0,
                5.0,
                10.0,
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Dimension {
    Width,
    Height,
    Size,
}

const DIMENSIONS: [Dimension; 3] = [Dimension::Width, Dimension::Height, Dimension::Size];

/// The `Width`/`Height` a dimension choice sets (`NaN` leaves the other one).
fn dimension_sizes(dimension: Dimension, value: f64) -> (f64, f64) {
    match dimension {
        Dimension::Width => (value, f64::NAN),
        Dimension::Height => (f64::NAN, value),
        Dimension::Size => (value, value),
    }
}

fn grid_panel(so: So) -> Strong<DependencyObject> {
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
    panel_with(&layout)
}

/// The "ensure bounds before updating" loop: returns the width before the update.
fn assert_default_bounds(panel: &DependencyObject) -> f32 {
    let mut width_before_update = f32::NAN;
    for child in layout_panel::children(panel) {
        let slot = layout_slot(&child);
        assert_ne!(slot.width, 100.0);
        width_before_update = slot.width;
        assert_eq!(slot.height, 32.0);
    }
    width_before_update
}

#[test]
fn validate_resizing_first_item_resizes_other_items_in_grid_layout() {
    for _so in SCROLL_ORIENTATIONS {
        for dimension in DIMENSIONS {
            let root = big_root();
            let panel = panel_with(&UniformGridLayout::create());
            populate_panel_with_buttons(&panel, 10);
            root.set_content(&panel);
            root.layout().expect("layout");
            assert_default_bounds(&panel);

            let check = |value: f32| {
                for child in layout_panel::children(&panel) {
                    let slot = layout_slot(&child);
                    if dimension != Dimension::Height {
                        assert_eq!(slot.width, value);
                    }
                    if dimension != Dimension::Width {
                        assert_eq!(slot.height, value);
                    }
                }
            };

            let (width, height) = dimension_sizes(dimension, 100.0);
            modify_element_size(&panel, 0, width, height);
            // A larger first item does not change the panel's desired size by itself.
            UIElement::invalidate_measure(&panel);
            root.layout().expect("layout");
            check(100.0);

            // Make the first item smaller.
            let (width, height) = dimension_sizes(dimension, 32.0);
            modify_element_size(&panel, 0, width, height);
            root.layout().expect("layout");
            check(32.0);
        }
    }
}

/// `ValidateDimensionForGridLayoutItemsIsBasedOnFirstItem`.
fn assert_dimension_for_grid_layout_items_is_based_on_first_item(dimension: Dimension) {
    for so in SCROLL_ORIENTATIONS {
        let root = big_root();
        let panel = grid_panel(so);
        populate_panel_with_buttons(&panel, 10);
        root.set_content(&panel);
        root.layout().expect("layout");
        let width_before_update = assert_default_bounds(&panel);

        let (width, height) = dimension_sizes(dimension, 100.0);
        let expected = match dimension {
            Dimension::Width => (100.0, 32.0),
            Dimension::Height => (width_before_update, 100.0),
            Dimension::Size => (100.0, 100.0),
        };
        modify_element_size(&panel, 0, width, height);
        UIElement::invalidate_measure(&panel); // Bug 16644056
        root.layout().expect("layout");
        assert_elements_size_in_grid_layout(&panel, expected.0, expected.1);
    }
}

#[test]
fn validate_default_width_for_grid_layout_items_is_based_on_first_item() {
    assert_dimension_for_grid_layout_items_is_based_on_first_item(Dimension::Width);
}

#[test]
fn validate_default_height_for_grid_layout_items_is_based_on_first_item() {
    assert_dimension_for_grid_layout_items_is_based_on_first_item(Dimension::Height);
}

#[test]
fn validate_default_size_for_grid_layout_items_is_based_on_first_item() {
    assert_dimension_for_grid_layout_items_is_based_on_first_item(Dimension::Size);
}

#[test]
fn validate_default_size_for_first_item_doesnt_override_preset_one() {
    for so in SCROLL_ORIENTATIONS {
        let root = big_root();
        let layout = UniformGridLayout::create();
        UniformGridLayout::set_min_item_width(&layout, 50.0).expect("MinItemWidth");
        UniformGridLayout::set_min_item_height(&layout, 50.0).expect("MinItemHeight");
        UniformGridLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
        let panel = panel_with(&layout);
        populate_panel_with_buttons(&panel, 10);
        root.set_content(&panel);
        root.layout().expect("layout");

        modify_element_size(&panel, 0, 100.0, 100.0);
        root.layout().expect("layout");
        assert_elements_size_in_grid_layout(&panel, 50.0, 50.0);
    }
}

/// `ValidateAdaptabilityWhenChangingTheFirstElementForGridLayout`.
fn assert_adaptability_when_changing_the_first_element_for_grid_layout(dimension: Dimension) {
    for so in SCROLL_ORIENTATIONS {
        let root = big_root();
        let panel = grid_panel(so);
        populate_panel_with_buttons(&panel, 10);
        root.set_content(&panel);
        root.layout().expect("layout");
        let width_before_update = assert_default_bounds(&panel);

        let (width, height) = dimension_sizes(dimension, 100.0);
        let expected = match dimension {
            Dimension::Width => (100.0, 32.0),
            Dimension::Height => (width_before_update, 100.0),
            Dimension::Size => (100.0, 100.0),
        };
        modify_element_size(&panel, 1, width, height);
        let collection = Panel::children(&panel).expect("children");
        UIElementCollection::remove_at(&collection, 0).expect("RemoveAt(0)");
        root.layout().expect("layout");
        assert_elements_size_in_grid_layout(&panel, expected.0, expected.1);
    }
}

#[test]
fn validate_adaptability_when_changing_first_element_width_for_grid_layout() {
    assert_adaptability_when_changing_the_first_element_for_grid_layout(Dimension::Width);
}

#[test]
fn validate_adaptability_when_changing_first_element_height_for_grid_layout() {
    assert_adaptability_when_changing_the_first_element_for_grid_layout(Dimension::Height);
}

#[test]
fn validate_adaptability_when_changing_first_element_size_for_grid_layout() {
    assert_adaptability_when_changing_the_first_element_for_grid_layout(Dimension::Size);
}

#[test]
fn validate_grid_layout_justification_and_stretch() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        const PANEL_MINOR_SIZE: f64 = 500.0;
        const ITEM_MINOR_SIZE: f64 = 200.0;
        const ITEM_MAJOR_SIZE: f64 = 100.0;
        let root = big_root();
        let layout = UniformGridLayout::create();
        UniformGridLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
        UniformGridLayout::set_items_justification(&layout, 0).expect("ItemsJustification");
        let (width, height) = if om.vertical {
            (ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE)
        } else {
            (ITEM_MAJOR_SIZE, ITEM_MINOR_SIZE)
        };
        UniformGridLayout::set_min_item_width(&layout, width).expect("MinItemWidth");
        UniformGridLayout::set_min_item_height(&layout, height).expect("MinItemHeight");
        let panel = panel_with(&layout);
        set_panel_minor_size(&panel, om, PANEL_MINOR_SIZE);
        populate_panel_with_buttons(&panel, 2);
        root.set_content(&panel);
        root.layout().expect("layout");

        // (ItemsJustification, minor positions of the two items).
        let cases: [(i64, [f64; 2]); 5] = [
            (1, [50.0, 250.0]),        // Center
            (2, [100.0, 300.0]),       // End
            (4, [0.0, 300.0]),         // SpaceBetween
            (3, [25.0, 275.0]),        // SpaceAround
            (5, [33.3333, 266.6667]),  // SpaceEvenly
        ];
        for (justification, minors) in cases {
            UniformGridLayout::set_items_justification(&layout, justification).expect("ItemsJustification");
            root.layout().expect("layout");
            let expected: Vec<RectF> = minors
                .iter()
                .map(|&minor| om.minor_major_rect(minor, 0.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE))
                .collect();
            assert_child_bounds(&panel, &expected);
        }

        // Start + Fill.
        UniformGridLayout::set_items_justification(&layout, 0).expect("ItemsJustification");
        UniformGridLayout::set_items_stretch(&layout, 1).expect("ItemsStretch");
        UniformGridLayout::set_min_row_spacing(&layout, 10.0).expect("MinRowSpacing");
        UniformGridLayout::set_min_column_spacing(&layout, 10.0).expect("MinColumnSpacing");
        root.layout().expect("layout");
        assert_child_bounds(
            &panel,
            &[
                om.minor_major_rect(0.0, 0.0, ITEM_MINOR_SIZE + 45.0, ITEM_MAJOR_SIZE),
                om.minor_major_rect(255.0, 0.0, ITEM_MINOR_SIZE + 45.0, ITEM_MAJOR_SIZE),
            ],
        );

        // Start + Uniform.
        UniformGridLayout::set_items_stretch(&layout, 2).expect("ItemsStretch");
        root.layout().expect("layout");
        assert_child_bounds(
            &panel,
            &[
                om.minor_major_rect(0.0, 0.0, ITEM_MINOR_SIZE + 45.0, ITEM_MAJOR_SIZE + 22.5),
                om.minor_major_rect(255.0, 0.0, ITEM_MINOR_SIZE + 45.0, ITEM_MAJOR_SIZE + 22.5),
            ],
        );
    }
}

#[test]
fn validate_grid_layout_maximum_rows_or_columns() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        const PANEL_MINOR_SIZE: f64 = 500.0;
        const ITEM_MINOR_SIZE: f64 = 150.0;
        const ITEM_MAJOR_SIZE: f64 = 100.0;
        let root = big_root();
        let layout = UniformGridLayout::create();
        UniformGridLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
        UniformGridLayout::set_items_justification(&layout, 0).expect("ItemsJustification");
        let (width, height) = if om.vertical {
            (ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE)
        } else {
            (ITEM_MAJOR_SIZE, ITEM_MINOR_SIZE)
        };
        UniformGridLayout::set_min_item_width(&layout, width).expect("MinItemWidth");
        UniformGridLayout::set_min_item_height(&layout, height).expect("MinItemHeight");
        let panel = layout_panel::create();
        set_panel_minor_size(&panel, om, PANEL_MINOR_SIZE);
        populate_panel_with_buttons(&panel, 4);
        layout_panel::set_layout(&panel, &layout);
        root.set_content(&panel);
        root.layout().expect("layout");

        let r = |minor: f64, major: f64, minor_size: f64, major_size: f64| {
            om.minor_major_rect(minor, major, minor_size, major_size)
        };
        assert_child_bounds(
            &panel,
            &[
                r(0.0, 0.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE),
                r(150.0, 0.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE),
                r(300.0, 0.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE),
                r(0.0, 100.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE),
            ],
        );

        UniformGridLayout::set_maximum_rows_or_columns(&layout, 0).expect("MaximumRowsOrColumns");
        root.layout().expect("layout");
        assert_child_bounds(
            &panel,
            &[
                r(0.0, 0.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE),
                r(0.0, 100.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE),
                r(0.0, 200.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE),
                r(0.0, 300.0, ITEM_MINOR_SIZE, ITEM_MAJOR_SIZE),
            ],
        );

        UniformGridLayout::set_maximum_rows_or_columns(&layout, 1).expect("MaximumRowsOrColumns");
        UniformGridLayout::set_items_justification(&layout, 0).expect("ItemsJustification");
        UniformGridLayout::set_items_stretch(&layout, 2).expect("ItemsStretch");
        UniformGridLayout::set_min_row_spacing(&layout, 10.0).expect("MinRowSpacing");
        UniformGridLayout::set_min_column_spacing(&layout, 10.0).expect("MinColumnSpacing");
        let aspect_ratio = ITEM_MINOR_SIZE / ITEM_MAJOR_SIZE;
        let extra_major_size = (PANEL_MINOR_SIZE - ITEM_MINOR_SIZE) / aspect_ratio;
        let major_offset = ITEM_MAJOR_SIZE + extra_major_size + 10.0;
        root.layout().expect("layout");
        let expected: Vec<RectF> = (0..4)
            .map(|row| {
                r(0.0, major_offset * row as f64, PANEL_MINOR_SIZE, ITEM_MAJOR_SIZE + extra_major_size)
            })
            .collect();
        assert_child_bounds(&panel, &expected);

        UniformGridLayout::set_maximum_rows_or_columns(&layout, 2).expect("MaximumRowsOrColumns");
        UniformGridLayout::set_items_stretch(&layout, 1).expect("ItemsStretch");
        root.layout().expect("layout");
        assert_child_bounds(
            &panel,
            &[
                r(0.0, 0.0, ITEM_MINOR_SIZE + 95.0, ITEM_MAJOR_SIZE),
                r(255.0, 0.0, ITEM_MINOR_SIZE + 95.0, ITEM_MAJOR_SIZE),
                r(0.0, ITEM_MAJOR_SIZE + 10.0, ITEM_MINOR_SIZE + 95.0, ITEM_MAJOR_SIZE),
                r(255.0, ITEM_MAJOR_SIZE + 10.0, ITEM_MINOR_SIZE + 95.0, ITEM_MAJOR_SIZE),
            ],
        );
    }
}

#[test]
fn validate_grid_layout_desired_sizing_with_max_rows_or_columns_set() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        const ITEM_SIZE: f64 = 100.0;
        const NUM_ITEMS: usize = 4;
        let root = big_root();
        let layout = UniformGridLayout::create();
        UniformGridLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
        UniformGridLayout::set_min_item_width(&layout, ITEM_SIZE).expect("MinItemWidth");
        UniformGridLayout::set_min_item_height(&layout, ITEM_SIZE).expect("MinItemHeight");
        let panel = layout_panel::create();
        for _ in 0..NUM_ITEMS {
            add_child(&panel, sized_border(ITEM_SIZE, ITEM_SIZE));
        }
        layout_panel::set_layout(&panel, &layout);
        root.set_content(&panel);
        // Top left so the panel is not stretched.
        top_left(&panel);
        for i in 1..NUM_ITEMS {
            UniformGridLayout::set_maximum_rows_or_columns(&layout, i as i32).expect("MaximumRowsOrColumns");
            root.layout().expect("layout");
            let desired = UIElement::desired_size(&panel);
            // Vertical fills columns first; horizontal fills rows first.
            assert_eq!(om.minor(desired) as f64, ITEM_SIZE * i as f64);
            assert_eq!(om.major(desired) as f64, (NUM_ITEMS as f64 / i as f64).ceil() * ITEM_SIZE);
        }
    }
}

#[test]
fn validate_flow_layout() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        for panel_minor_size in [10.0, 50.0] {
            let root = big_root();
            let layout = FlowLayout::create();
            FlowLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
            FlowLayout::set_line_alignment(&layout, 0).expect("LineAlignment");
            let panel = panel_with(&layout);
            set_panel_minor_size(&panel, om, panel_minor_size);
            // Template-sized Buttons ("0".."9"): never an exact fit in a 10 or 50 px line.
            for _ in 0..10 {
                add_child(&panel, sized_border(32.0, 32.0));
            }
            root.set_content(&panel);
            root.layout().expect("layout");
            assert_flow_layout_children_layout_bounds(om, &panel, 0.0, 0.0, None);

            FlowLayout::set_min_row_spacing(&layout, 10.0).expect("MinRowSpacing");
            FlowLayout::set_min_column_spacing(&layout, 10.0).expect("MinColumnSpacing");
            root.layout().expect("layout");
            assert_flow_layout_children_layout_bounds(om, &panel, 10.0, 10.0, None);
        }
    }
}

#[test]
fn validate_flow_layout_varying_heights() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        let root = big_root();
        let layout = FlowLayout::create();
        FlowLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
        FlowLayout::set_line_alignment(&layout, 0).expect("LineAlignment");
        let panel = panel_with(&layout);
        set_panel_minor_size(&panel, om, 180.0);
        for i in 0..10 {
            let varying = 50.0 + (i % 2) as f64 * 50.0;
            let (width, height) = if so == So::Vertical { (50.0, varying) } else { (varying, 50.0) };
            add_child(&panel, sized_border(width, height));
        }
        root.set_content(&panel);
        root.layout().expect("layout");
        let expected = if so == So::Vertical { (50.0, 100.0) } else { (100.0, 50.0) };
        assert_flow_layout_children_layout_bounds(om, &panel, 0.0, 0.0, Some(expected));

        FlowLayout::set_min_row_spacing(&layout, 10.0).expect("MinRowSpacing");
        FlowLayout::set_min_column_spacing(&layout, 10.0).expect("MinColumnSpacing");
        root.layout().expect("layout");
        assert_flow_layout_children_layout_bounds(om, &panel, 10.0, 10.0, Some(expected));
    }
}

#[test]
fn validate_flow_layout_line_alignment() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        const ITEM_MAJOR_SIZE: f64 = 100.0;
        let root = big_root();
        let layout = FlowLayout::create();
        FlowLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
        FlowLayout::set_line_alignment(&layout, 0).expect("LineAlignment");
        let panel = panel_with(&layout);
        set_panel_minor_size(&panel, om, 500.0);
        for minor in [100.0, 200.0] {
            let (width, height) = if om.vertical { (minor, ITEM_MAJOR_SIZE) } else { (ITEM_MAJOR_SIZE, minor) };
            add_child(&panel, sized_border(width, height));
        }
        root.set_content(&panel);
        root.layout().expect("layout");

        // (LineAlignment, minor positions): Center, End, SpaceBetween.
        for (alignment, first, second) in [(1, 100.0, 200.0), (2, 200.0, 300.0), (4, 0.0, 300.0)] {
            FlowLayout::set_line_alignment(&layout, alignment).expect("LineAlignment");
            root.layout().expect("layout");
            assert_child_bounds(
                &panel,
                &[
                    om.minor_major_rect(first, 0.0, 100.0, ITEM_MAJOR_SIZE),
                    om.minor_major_rect(second, 0.0, 200.0, ITEM_MAJOR_SIZE),
                ],
            );
        }
    }
}

thread_local! {
    static LINES_ARRANGED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `FlowLayoutDerived.OnLineArranged` with VerifyFlowLayoutOnLineArranged's
/// `OnLineArrangedFunc`: calls the base, then checks the line.
fn derived_on_line_arranged(
    layout: &DependencyObject,
    start_index: i32,
    count_in_line: i32,
    line_size: f64,
    context: &Strong<DependencyObject>,
) {
    FlowLayout::on_line_arranged(layout, start_index, count_in_line, line_size, context);
    assert_eq!(start_index % 2, 0);
    assert_eq!(line_size, 50.0);
    // The last line has only one item.
    assert_eq!(count_in_line, if start_index == 4 { 1 } else { 2 });
    LINES_ARRANGED.with(|count| count.set(count.get() + 1));
}

static FLOW_DERIVED_OVERRIDES: FlowLayoutOverrides = FlowLayoutOverrides {
    on_line_arranged: Some(derived_on_line_arranged),
    ..FlowLayoutOverrides::NONE
};

static FLOW_DERIVED_VTABLE: uno_props::ClassVTable = uno_props::ClassVTable {
    type_index: uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_FLOWLAYOUT),
    base: Some(FlowLayout::class_vtable()),
    overrides: Some(&FLOW_DERIVED_OVERRIDES),
    ..uno_props::ClassVTable::EMPTY
};

#[test]
fn verify_flow_layout_on_line_arranged() {
    for so in SCROLL_ORIENTATIONS {
        let om = Om::new(so);
        LINES_ARRANGED.with(|count| count.set(0));
        let root = big_root();
        let layout = FlowLayout::create_derived(
            uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_FLOWLAYOUT),
            &FLOW_DERIVED_VTABLE,
            None,
        );
        FlowLayout::set_orientation(&layout, so.orthogonal_layout_orientation()).expect("Orientation");
        let panel = panel_with(&layout);
        set_panel_minor_size(&panel, om, 100.0);
        for _ in 0..5 {
            add_child(&panel, sized_border(50.0, 50.0));
        }
        root.set_content(&panel);
        root.layout().expect("layout");
        assert_eq!(LINES_ARRANGED.with(|count| count.get()), 3);
    }
}

fn int_items(count: i32) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for index in 0..count {
        ItemCollection::append(&collection, Value::I32(index));
    }
    collection
}

fn string_items(values: &[&str]) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for value in values {
        ItemCollection::append(&collection, Value::Str(std::rc::Rc::from(*value)));
    }
    collection
}

#[test]
fn validate_uniform_grid_with_available_width_narrower_than_one_item() {
    let root = big_root();
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_orientation(&layout, 1).expect("Orientation");
    UniformGridLayout::set_min_item_width(&layout, 100.0).expect("MinItemWidth");
    UniformGridLayout::set_min_item_height(&layout, 50.0).expect("MinItemHeight");
    let repeater = repeater(&string_items(&["0", "1", "2", "3", "4", "5"]), Some(&layout));
    // Constrain the repeater to a width narrower than MinItemWidth.
    let host = uno_element::Grid::create();
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_WIDTH, 5.0);
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    support::append_child(&host, &repeater);
    root.set_content(&host);
    root.layout().expect("the layout pass completes");
    assert!(UIElement::desired_size(&repeater).height >= 0.0);
    // Still one item per line: item 1 starts the second line.
    assert_eq!(slot(&repeater, 1).y, 50.0);
}

#[test]
fn validate_uniform_grid_with_no_items() {
    let root = big_root();
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_orientation(&layout, 0).expect("Orientation");
    let repeater = repeater(&string_items(&[]), Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(UIElement::desired_size(&repeater), SizeF::default());
}

#[test]
fn validate_flow_layout_with_one_item_has_non_zero_extent() {
    support::install_committed_fonts();
    for so in SCROLL_ORIENTATIONS {
        let root = big_root();
        let layout = FlowLayout::create();
        FlowLayout::set_orientation(&layout, so.layout_orientation()).expect("Orientation");
        let repeater = repeater(&string_items(&["single item"]), Some(&layout));
        root.set_content(&repeater);
        root.layout().expect("layout");
        let size = UIElement::render_size(&repeater);
        assert!(size.width > 10.0, "ActualWidth {}", size.width);
        assert!(size.height > 10.0, "ActualHeight {}", size.height);
    }
}

#[test]
fn verify_items_get_full_space_in_major_direction_when_smaller_than_line_size() {
    let root = big_root();
    let panel = panel_with(&FlowLayout::create());
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, 800.0);
    for (width, height) in [(300.0, 300.0), (350.0, 150.0), (300.0, 300.0), (350.0, 250.0)] {
        add_child(&panel, sized_border(width, height));
    }
    root.set_content(&panel);
    root.layout().expect("layout");
    assert_child_bounds(
        &panel,
        &[
            rect(0.0, 0.0, 300.0, 300.0),
            rect(300.0, 0.0, 350.0, 300.0),
            rect(0.0, 300.0, 300.0, 300.0),
            rect(300.0, 300.0, 350.0, 300.0),
        ],
    );
}

// FlowLayoutCollectionChangeTests.

#[test]
fn collection_change_without_layout_state_does_not_throw() {
    // A context whose LayoutState the layout never initialised.
    let context = uno_element::repeater::VirtualizingLayoutContext::create();
    let args = uno_element::repeater::NotifyCollectionChangedArgs::RESET;
    for layout in [FlowLayout::create(), UniformGridLayout::create()] {
        uno_element::repeater::VirtualizingLayout::on_items_changed(&layout, &context, &Value::Null, &args);
        assert_eq!(uno_element::repeater::LayoutContext::layout_state(&context), Value::Null);
    }
}

// Given_UniformGridLayout.

/// `new TextBlock { Text = "some_text_00 ... some_text_15", TextWrapping = Wrap }`.
fn adaptive_text_block(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
    let text = (0..16).map(|i| format!("some_text_{i:02}")).collect::<Vec<_>>().join(" ");
    let text_block = uno_element::TextBlock::create();
    uno_element::TextBlock::set_text(&text_block, Value::Str(std::rc::Rc::from(text.as_str())))
        .expect("Text");
    support::set_enum(&text_block, uno_meta::tables::PROP_TEXTBLOCK_TEXTWRAPPING, 2);
    text_block
}

#[test]
fn when_adaptive_children_then_does_not_constraints_them() {
    support::install_committed_fonts();
    let root = big_root();
    let template =
        uno_element::DataTemplate::create(uno_element::TemplateFactory::new(adaptive_text_block));
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_items_stretch(&layout, 1).expect("ItemsStretch");
    UniformGridLayout::set_maximum_rows_or_columns(&layout, 2).expect("MaximumRowsOrColumns");
    UniformGridLayout::set_min_column_spacing(&layout, 10.0).expect("MinColumnSpacing");
    UniformGridLayout::set_min_item_width(&layout, 75.0).expect("MinItemWidth");
    UniformGridLayout::set_min_row_spacing(&layout, 10.0).expect("MinRowSpacing");
    let sut = repeater(&int_items(10), Some(&layout));
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    ItemsRepeater::set_item_template(&sut, Some(&template)).expect("ItemTemplate");
    root.set_content(&sut);
    root.layout().expect("layout");

    let first_item = element(&sut, 0);
    let original_height = UIElement::render_size(&first_item).height;

    // Halve the width: each item gets half the width, so about twice the height.
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    root.layout().expect("relayout");
    let new_height = UIElement::render_size(&first_item).height;

    assert!(original_height > 50.0, "original height {original_height}");
    assert!(new_height > original_height, "{new_height} > {original_height}");
    // About a line of difference is allowed for wrapping.
    assert!(
        (original_height * 2.0 - new_height).abs() < 20.0,
        "{original_height} x 2 ~ {new_height}"
    );
}

/// `new Border { Background = SkyBlue, Child = new TextBlock() }`.
fn border_with_text_block(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
    let border = Border::create();
    Border::set_child(&border, Some(&uno_element::TextBlock::create())).expect("Child");
    border
}

#[test]
fn when_available_minor_size_smaller_than_item_then_does_not_throw() {
    let root = big_root();
    let template =
        uno_element::DataTemplate::create(uno_element::TemplateFactory::new(border_with_text_block));
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_min_item_width(&layout, 140.0).expect("MinItemWidth");
    UniformGridLayout::set_min_item_height(&layout, 40.0).expect("MinItemHeight");
    let sut = repeater(&int_items(20), Some(&layout));
    ItemsRepeater::set_item_template(&sut, Some(&template)).expect("ItemTemplate");
    // The host is narrower than one MinItemWidth.
    let host = uno_element::Grid::create();
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    support::append_child(&host, &sut);
    root.set_content(&host);
    root.layout().expect("layout");

    // An extra measure pass through the realization-rect anchoring path.
    UIElement::invalidate_measure(&sut);
    root.layout().expect("relayout");
    assert!(
        ItemsRepeater::try_get_element(&sut, 0).is_some(),
        "the layout clamps to a single column"
    );
}

// LayoutTests / ItemTemplateTests rows parked on 07-31 (they need StackLayout or
// UniformGridLayout, or the default StackLayout of a null Layout).

/// `<DataTemplate><Button Content="{Binding}" Height="10" Width="100"/></DataTemplate>`.
fn small_bound_button(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
    let button = uno_element::Button::create();
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    let binding = uno_binding::Binding::with_path("");
    uno_binding::set_binding(
        &button,
        uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_CONTENTCONTROL_CONTENT),
        &binding,
    );
    button
}

fn content_of(element: &DependencyObject) -> Value {
    element.get_value(uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_CONTENTCONTROL_CONTENT))
}

#[test]
fn verify_items_repeater_null_layout_is_treated_as_stack_layout() {
    let root = big_root();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(int_items(10))).expect("ItemsSource");
    let template = uno_element::DataTemplate::create(uno_element::TemplateFactory::new(small_bound_button));
    ItemsRepeater::set_item_template(&repeater, Some(&template)).expect("ItemTemplate");

    let validate_stack_layout = || {
        for i in 0..10 {
            let child = element(&repeater, i);
            assert_eq!(layout_slot(&child).y, 10.0 * i as f32);
            assert_eq!(content_of(&child), Value::I32(i));
        }
    };
    let validate_grid_layout = || {
        let total_columns = 5;
        for i in 0..10 {
            let child = element(&repeater, i);
            let slot = layout_slot(&child);
            assert_eq!(slot.y, (i / total_columns) as f32 * 10.0);
            assert_eq!(slot.x, (i % total_columns) as f32 * 100.0);
            assert_eq!(content_of(&child), Value::I32(i));
        }
    };

    let grid = uno_element::Grid::create();
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    support::append_child(&grid, &repeater);
    root.set_content(&grid);

    // The default null Layout.
    assert!(ItemsRepeater::layout(&repeater).is_none());
    root.layout().expect("layout");
    validate_stack_layout();

    // Switch Layout to UniformGridLayout.
    let uniform_grid_layout = UniformGridLayout::create();
    UniformGridLayout::set_maximum_rows_or_columns(&uniform_grid_layout, 5).expect("MaximumRowsOrColumns");
    UniformGridLayout::set_min_item_height(&uniform_grid_layout, 10.0).expect("MinItemHeight");
    UniformGridLayout::set_min_item_width(&uniform_grid_layout, 100.0).expect("MinItemWidth");
    ItemsRepeater::set_layout(&repeater, Some(&uniform_grid_layout)).expect("Layout");
    root.layout().expect("layout");
    validate_grid_layout();

    // Switch Layout back to the null Layout.
    ItemsRepeater::set_layout(&repeater, None).expect("Layout");
    root.layout().expect("layout");
    validate_stack_layout();
}

thread_local! {
    static CYCLE_MEASURES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static CYCLE_ARRANGES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `MockStackLayout.MeasureLayoutFunc`: simulates variable-sized children that keep the
/// repeater's layout from settling (the layout invalidates itself on every measure).
fn cycling_measure(
    layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    _available: SizeF,
) -> SizeF {
    Layout::invalidate_measure(layout);
    let count = CYCLE_MEASURES.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    SizeF { width: 100.0, height: 200.0 + count as f32 }
}

/// `MockStackLayout.ArrangeLayoutFunc`.
fn cycling_arrange(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    _final_size: SizeF,
) -> SizeF {
    let count = CYCLE_ARRANGES.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    SizeF { width: 100.0, height: 200.0 + count as f32 }
}

static MOCK_STACK_OVERRIDES: uno_element::repeater::VirtualizingLayoutOverrides =
    uno_element::repeater::VirtualizingLayoutOverrides {
        measure_override: Some(cycling_measure),
        arrange_override: Some(cycling_arrange),
        ..uno_element::repeater::VirtualizingLayoutOverrides::NONE
    };

static MOCK_STACK_VTABLE: uno_props::ClassVTable = uno_props::ClassVTable {
    type_index: uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_STACKLAYOUT),
    base: Some(StackLayout::class_vtable()),
    overrides: Some(&MOCK_STACK_OVERRIDES),
    ..uno_props::ClassVTable::EMPTY
};

/// `<DataTemplate><Button Content="{Binding}" Height="200"/></DataTemplate>`.
fn tall_bound_button(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
    let button = uno_element::Button::create();
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    button
}

#[test]
fn verify_stack_layout_cycle_shortcut() {
    CYCLE_MEASURES.with(|c| c.set(0));
    CYCLE_ARRANGES.with(|c| c.set(0));
    let root = big_root();
    let repeater = ItemsRepeater::create();
    let mock_stack_layout = StackLayout::create_derived(
        uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_STACKLAYOUT),
        &MOCK_STACK_VTABLE,
        None,
    );
    ItemsRepeater::set_layout(&repeater, Some(&mock_stack_layout)).expect("Layout");
    ItemsRepeater::set_items_source(&repeater, Value::Object(int_items(10))).expect("ItemsSource");
    let template = uno_element::DataTemplate::create(uno_element::TemplateFactory::new(tall_bound_button));
    ItemsRepeater::set_item_template(&repeater, Some(&template)).expect("ItemTemplate");
    root.set_content(&repeater);

    // Without ItemsRepeater::m_stackLayoutMeasureCounter this is a layout cycle.
    root.layout().expect("the StackLayout cycle shortcut settles the layout");
    let measures = CYCLE_MEASURES.with(|c| c.get());
    assert!(
        (1..60).contains(&measures),
        "the layout is shortcut after 60 repeater measures, got {measures} layout measures"
    );
}

#[test]
fn validate_no_size_when_empty_data_template() {
    let element_factory = uno_element::repeater::RecyclingElementFactory::create();
    let pool = uno_element::repeater::RecyclePool::create();
    uno_element::repeater::RecyclingElementFactory::set_recycle_pool(&element_factory, Some(&pool));
    // `<DataTemplate/>`: a template with no content.
    let empty = uno_element::activate("Microsoft.UI.Xaml.DataTemplate").expect("DataTemplate");
    uno_element::repeater::RecyclingElementFactory::set_template(&element_factory, "Item", &empty);

    let repeater = ItemsRepeater::create();
    let labels: Vec<String> = (0..10).map(|i| format!("Item #{i}")).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    ItemsRepeater::set_items_source(&repeater, Value::Object(string_items(&labels))).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&element_factory)).expect("ItemTemplate");
    // The default Layout is StackLayout. Upstream calls `repeater.UpdateLayout()` on the
    // detached repeater, which lays nothing out.

    let size = UIElement::render_size(&repeater);
    assert!(size.width < 0.0001);
    assert!(size.height < 0.0001);
}

/// `MySelector`: `TemplateOdd` for odd items, `TemplateEven` for even ones.
fn parity_select(selector: &DependencyObject, item: &Value) -> Option<Strong<DependencyObject>> {
    let ctx = uno_element::DataTemplateSelector::ctx(selector)?;
    let (odd, even) = ctx.downcast_ref::<(Strong<DependencyObject>, Strong<DependencyObject>)>()?;
    match item {
        Value::I32(value) if value % 2 == 1 => Some(odd.clone()),
        _ => Some(even.clone()),
    }
}

static PARITY_OVERRIDES: uno_element::DataTemplateSelectorOverrides =
    uno_element::DataTemplateSelectorOverrides {
        select_template_core: None,
        select_template_for_item_core: Some(parity_select),
    };

static PARITY_VTABLE: uno_props::ClassVTable = uno_props::ClassVTable {
    type_index: uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_DATATEMPLATESELECTOR),
    base: Some(uno_element::DataTemplateSelector::class_vtable()),
    overrides: Some(&PARITY_OVERRIDES),
    ..uno_props::ClassVTable::EMPTY
};

/// `<TextBlock Text="{Binding}" Height="30" Width="50"/>`.
fn odd_text_block(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
    let text_block = uno_element::TextBlock::create();
    support::set_f64(&text_block, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::set_f64(&text_block, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    let binding = uno_binding::Binding::with_path("");
    uno_binding::set_binding(
        &text_block,
        uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT),
        &binding,
    );
    text_block
}

/// `<Border Height="0"/>`.
fn even_border(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
    sized_border(f64::NAN, 0.0)
}

#[test]
fn validate_correct_size_when_empty_data_template_in_selector() {
    support::install_committed_fonts();
    let root = big_root();
    let odd = uno_element::DataTemplate::create(uno_element::TemplateFactory::new(odd_text_block));
    let even = uno_element::DataTemplate::create(uno_element::TemplateFactory::new(even_border));
    let selector = uno_element::DataTemplateSelector::create_derived(
        uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_DATATEMPLATESELECTOR),
        &PARITY_VTABLE,
        Some(std::rc::Rc::new((odd, even))),
    );
    const NUM_ITEMS: i32 = 10;
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_item_template(&repeater, Some(&selector)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    ItemsRepeater::set_items_source(&repeater, Value::Object(int_items(NUM_ITEMS))).expect("ItemsSource");
    top_left(&repeater);
    root.set_content(&repeater);
    root.layout().expect("layout");

    let children = ItemsRepeater::children(&repeater).expect("children");
    assert_eq!(UIElementCollection::size(&children), NUM_ITEMS as u32);
    for i in 0..NUM_ITEMS {
        let element = element(&repeater, i);
        let height = element.get_value(uno_meta::metadata_api::PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT));
        assert_eq!(height, Value::F64(if i % 2 == 0 { 0.0 } else { 30.0 }));
    }
    assert_eq!(UIElement::render_size(&repeater).height, 5.0 * 30.0);
    // Upstream's `repeater.ItemsSource = null` cleanup is not repeated: it parks the bound
    // elements in the template's thread-local recycle pool, which is torn down after the
    // binding engine's thread-locals at thread exit (07-31-SUMMARY.md, Deferred Issues).
}

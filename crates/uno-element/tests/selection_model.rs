//! `IndexPath` and `SelectionModel` (LAYT-04, D-08a): flat and nested selection, source
//! changes, events, and the ported `IndexPathTests` / `SelectionModelTests` rows.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_props::{DependencyObject, Value};

use uno_element::ItemCollection;
use uno_element::repeater::{IndexPath, PropertyChangedEventArgs, SelectionModel};

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn log_selection_changed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &DependencyObject,
) {
    LOG.with(|log| log.borrow_mut().push("SelectionChanged".into()));
}

extern "C" fn log_property_changed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &PropertyChangedEventArgs,
) {
    LOG.with(|log| {
        log.borrow_mut()
            .push(format!("PropertyChanged:{}", args.property_name))
    });
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn collection(values: impl IntoIterator<Item = Value>) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for value in values {
        ItemCollection::append(&collection, value);
    }
    collection
}

#[test]
fn tracer_flat_select_reports_index_path_and_raises_selection_changed() {
    let items: Vec<Value> = (0..10)
        .map(|i| Value::Str(format!("item{i}").into()))
        .collect();
    let source = collection(items.clone());
    let model = SelectionModel::create();
    SelectionModel::set_source(&model, Value::Object(source));
    SelectionModel::add_selection_changed(&model, log_selection_changed, std::ptr::null_mut());
    SelectionModel::add_property_changed(&model, log_property_changed, std::ptr::null_mut());
    take_log();

    SelectionModel::select(&model, 3);

    assert_eq!(SelectionModel::is_selected(&model, 3), Some(true));
    let selected = SelectionModel::selected_index(&model).expect("SelectedIndex");
    assert_eq!(
        IndexPath::compare_to(&selected, &IndexPath::create_from(3)),
        0
    );
    assert_eq!(IndexPath::to_string(&selected), "R.3");
    assert_eq!(SelectionModel::selected_item(&model), items[3]);
    let log = take_log();
    assert_eq!(
        log.iter().filter(|e| *e == "SelectionChanged").count(),
        1,
        "SelectionChanged once: {log:?}"
    );
    assert!(
        log.contains(&"PropertyChanged:SelectedIndex".to_string()),
        "{log:?}"
    );
    assert!(
        log.contains(&"PropertyChanged:AnchorIndex".to_string()),
        "{log:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Helpers mirroring SelectionModelTests.mux.cs (Select, SelectRangeFromAnchor, ValidateSelection,
// GetIndexPathsInSource, CreateNestedData, Path).
// ---------------------------------------------------------------------------------------------

use std::cell::Cell;

use uno_element::repeater::{SelectionError, SelectionModelChildrenRequestedEventArgs};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_SELECTIONMODEL_SELECTEDITEM;

type Path = Strong<DependencyObject>;

fn path(indices: &[i32]) -> Path {
    IndexPath::create_from_indices(Some(indices))
}

thread_local! {
    static NEXT_DATA: Cell<i32> = const { Cell::new(0) };
    static RAISED: Cell<i32> = const { Cell::new(0) };
    static EXPECT_SELECTED: Cell<bool> = const { Cell::new(true) };
    static SOURCE_PATHS: RefCell<Vec<Vec<i32>>> = const { RefCell::new(Vec::new()) };
}

/// `CreateNestedData(levels, groupsAtLevel, countAtLeaf)`.
fn create_nested_data(levels: i32, groups_at_level: i32, count_at_leaf: i32) -> Path {
    let data = ItemCollection::create();
    if levels != 0 {
        for _ in 0..groups_at_level {
            let child = create_nested_data(levels - 1, groups_at_level, count_at_leaf);
            ItemCollection::append(&data, Value::Object(child));
        }
    } else {
        for _ in 0..count_at_leaf {
            let next = NEXT_DATA.with(|n| {
                let v = n.get();
                n.set(v + 1);
                v
            });
            ItemCollection::append(&data, Value::I32(next));
        }
    }
    data
}

/// `Enumerable.Range(0, count).ToList()` / `new ObservableCollection<int>(...)`.
fn int_list(count: i32) -> Path {
    collection((0..count).map(Value::I32))
}

fn new_model(source: &Path) -> Path {
    let model = SelectionModel::create();
    SelectionModel::set_source(&model, Value::Object(source.clone()));
    model
}

fn select_path(model: &DependencyObject, index: &Path, select: bool) {
    if select {
        SelectionModel::select_at(model, index).expect("SelectAt");
    } else {
        SelectionModel::deselect_at(model, index).expect("DeselectAt");
    }
}

fn select_index(model: &DependencyObject, index: i32, select: bool) {
    if select {
        SelectionModel::select(model, index);
    } else {
        SelectionModel::deselect(model, index);
    }
}

fn select_group(model: &DependencyObject, group: i32, item: i32, select: bool) {
    if select {
        SelectionModel::select_with_group(model, group, item).expect("Select(group, item)");
    } else {
        SelectionModel::deselect_with_group(model, group, item).expect("Deselect(group, item)");
    }
}

fn select_range_from_anchor(model: &DependencyObject, index: i32, select: bool) {
    if select {
        SelectionModel::select_range_from_anchor(model, index);
    } else {
        SelectionModel::deselect_range_from_anchor(model, index);
    }
}

fn select_range_from_anchor_group(model: &DependencyObject, group: i32, item: i32, select: bool) {
    if select {
        SelectionModel::select_range_from_anchor_with_group(model, group, item).expect("range");
    } else {
        SelectionModel::deselect_range_from_anchor_with_group(model, group, item).expect("range");
    }
}

fn select_range_from_anchor_path(model: &DependencyObject, index: &Path, select: bool) {
    if select {
        SelectionModel::select_range_from_anchor_to(model, index).expect("range");
    } else {
        SelectionModel::deselect_range_from_anchor_to(model, index).expect("range");
    }
}

/// `GetIndexPathsInSource(source)`: every path in a nested source, the root included.
fn index_paths_in_source(source: &Value) -> Vec<Vec<i32>> {
    let mut paths = Vec::new();
    let mut pending = vec![(source.clone(), Vec::new())];
    while let Some((current, current_path)) = pending.pop() {
        if let Value::Object(list) = &current {
            for i in (0..ItemCollection::size(list) as i32).rev() {
                let child = ItemCollection::get_at(list, i as u32).expect("child");
                if child != Value::Null {
                    let mut child_path = current_path.clone();
                    child_path.push(i);
                    pending.push((child, child_path));
                }
            }
        }
        if !paths.contains(&current_path) {
            paths.push(current_path);
        }
    }
    paths
}

/// `GetData(selectionModel, indexPath)`.
fn get_data(model: &DependencyObject, index: &DependencyObject) -> Value {
    let mut data = SelectionModel::source(model);
    for i in IndexPath::indices(index) {
        let Value::Object(list) = &data else {
            panic!("not a list");
        };
        data = ItemCollection::get_at(list, i as u32).expect("item");
    }
    data
}

/// `ValidateSelection(selectionModel, expectedSelected, expectedPartialSelected,
/// selectedInnerNodes)`.
fn assert_selection(
    model: &DependencyObject,
    expected_selected: &[Path],
    expected_partial: Option<&[Path]>,
    selected_inner_nodes: i32,
) {
    let contains = |list: &[Path], index: &DependencyObject| {
        list.iter()
            .any(|item| IndexPath::compare_to(item, index) == 0)
    };
    let source = SelectionModel::source(model);
    if source != Value::Null {
        for indices in index_paths_in_source(&source) {
            let index = path(&indices);
            let is_selected = SelectionModel::is_selected_at(model, &index).expect("IsSelectedAt");
            let name = IndexPath::to_string(&index);
            if contains(expected_selected, &index) {
                assert_eq!(is_selected, Some(true), "{name} is Selected");
            } else if expected_partial.is_some_and(|partial| contains(partial, &index)) {
                assert_eq!(is_selected, None, "{name} is partially Selected");
            } else {
                assert_eq!(is_selected, Some(false), "{name} is not Selected");
            }
        }
    } else {
        for index in expected_selected {
            assert_eq!(
                SelectionModel::is_selected_at(model, index).expect("IsSelectedAt"),
                Some(true)
            );
        }
    }
    if !expected_selected.is_empty() {
        let selected_index = SelectionModel::selected_index(model).expect("SelectedIndex");
        assert_eq!(
            IndexPath::compare_to(&selected_index, &expected_selected[0]),
            0
        );
        if source != Value::Null {
            assert_eq!(
                SelectionModel::selected_item(model),
                get_data(model, &expected_selected[0])
            );
        }
        let items_count = SelectionModel::selected_items(model).size() as i32;
        let expected_items = if source != Value::Null {
            expected_selected.len() as i32 - selected_inner_nodes
        } else {
            0
        };
        assert_eq!(items_count, expected_items, "SelectedItems.Count");
        let indices_count = SelectionModel::selected_indices(model).size() as i32;
        assert_eq!(
            indices_count,
            expected_selected.len() as i32 - selected_inner_nodes,
            "SelectedIndices.Count"
        );
    }
}

macro_rules! paths {
    ($([$($i:expr),*]),* $(,)?) => { [$(path(&[$($i),*])),*] };
}

extern "C" fn count_raised(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &DependencyObject,
) {
    RAISED.with(|r| r.set(r.get() + 1));
}

fn raised() -> i32 {
    RAISED.with(Cell::get)
}

fn reset_raised() {
    RAISED.with(|r| r.set(0));
}

// ---------------------------------------------------------------------------------------------
// IndexPathTests.mux.cs
// ---------------------------------------------------------------------------------------------

#[test]
fn validate_index_path() {
    let p = IndexPath::create_from_indices(None);
    assert_eq!(IndexPath::get_size(&p), 0);

    let p = IndexPath::create_from(5);
    assert_eq!(IndexPath::get_size(&p), 1);
    assert_eq!(IndexPath::get_at(&p, 0), Some(5));

    let p = IndexPath::create_from_group_and_item_index(1, 2);
    assert_eq!(IndexPath::get_size(&p), 2);
    assert_eq!(IndexPath::get_at(&p, 0), Some(1));
    assert_eq!(IndexPath::get_at(&p, 1), Some(2));

    let from = IndexPath::create_from_group_and_item_index;
    assert_eq!(IndexPath::compare_to(&from(0, 1), &from(0, 1)), 0);
    assert_eq!(IndexPath::compare_to(&from(0, 1), &from(1, 0)), -1);
    assert_eq!(IndexPath::compare_to(&from(0, 1), &from(0, 0)), 1);
    assert_eq!(IndexPath::compare_to(&from(1, 0), &from(1, 1)), -1);
    assert_eq!(IndexPath::compare_to(&from(1, 0), &from(1, 0)), 0);
    assert_eq!(IndexPath::compare_to(&from(1, 1), &from(1, 0)), 1);

    let empty = IndexPath::create_from_indices(None);
    assert_eq!(IndexPath::compare_to(&empty, &empty), 0);
    let path1 = IndexPath::create_from(1);
    assert_eq!(IndexPath::compare_to(&empty, &path1), -1);
    assert_eq!(IndexPath::compare_to(&path1, &empty), 1);
    let path12 = from(1, 2);
    assert_eq!(IndexPath::compare_to(&path1, &path12), -1);
    assert_eq!(IndexPath::compare_to(&path12, &path1), 1);
}

// ---------------------------------------------------------------------------------------------
// SelectionModelTests.mux.cs
// ---------------------------------------------------------------------------------------------

#[test]
fn validate_one_level_single_selection_no_source() {
    let model = SelectionModel::create();
    SelectionModel::set_single_select(&model, true);
    select_index(&model, 4, true);
    assert_selection(&model, &paths![[4]], None, 0);
    select_index(&model, 4, false);
    assert_selection(&model, &[], None, 0);
}

#[test]
fn validate_one_level_single_selection() {
    let model = SelectionModel::create();
    SelectionModel::set_single_select(&model, true);
    SelectionModel::set_source(&model, Value::Object(int_list(10)));

    select_index(&model, 3, true);
    assert_selection(&model, &paths![[3]], Some(&paths![[]]), 0);
    select_index(&model, 3, false);
    assert_selection(&model, &[], None, 0);

    select_path(&model, &path(&[4]), true);
    assert_selection(&model, &paths![[4]], Some(&paths![[]]), 0);
    select_path(&model, &path(&[4]), false);
    assert_selection(&model, &[], None, 0);
}

extern "C" fn validate_in_selection_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &DependencyObject,
) {
    RAISED.with(|r| r.set(r.get() + 1));
    // SelectionChanged is raised after the model's state changed.
    if EXPECT_SELECTED.with(Cell::get) {
        assert_selection(sender, &paths![[4]], Some(&paths![[]]), 0);
    } else {
        assert_selection(sender, &[], None, 0);
    }
}

#[test]
fn validate_selection_changed_event_single_selection() {
    let model = SelectionModel::create();
    SelectionModel::set_single_select(&model, true);
    SelectionModel::set_source(&model, Value::Object(int_list(10)));
    reset_raised();
    SelectionModel::add_selection_changed(
        &model,
        validate_in_selection_changed,
        std::ptr::null_mut(),
    );

    EXPECT_SELECTED.with(|s| s.set(true));
    select_path(&model, &path(&[4]), true);
    assert_eq!(raised(), 1);

    EXPECT_SELECTED.with(|s| s.set(false));
    select_path(&model, &path(&[4]), false);
    assert_eq!(raised(), 2);
}

#[test]
fn validate_selection_changed_event_multiple_selection() {
    let model = new_model(&int_list(10));
    reset_raised();
    EXPECT_SELECTED.with(|s| s.set(true));
    SelectionModel::add_selection_changed(
        &model,
        validate_in_selection_changed,
        std::ptr::null_mut(),
    );
    select_index(&model, 4, true);
    assert_eq!(raised(), 1);
}

#[test]
fn validate_can_set_selected_index() {
    let model = SelectionModel::create();
    let ip = IndexPath::create_from(34);
    SelectionModel::set_selected_index(&model, &ip).expect("SelectedIndex");
    let selected = SelectionModel::selected_index(&model).expect("SelectedIndex");
    assert_eq!(IndexPath::compare_to(&ip, &selected), 0);
}

#[test]
fn validate_one_level_multiple_selection() {
    let model = new_model(&int_list(10));
    select_index(&model, 4, true);
    assert_selection(&model, &paths![[4]], Some(&paths![[]]), 0);
    select_range_from_anchor(&model, 8, true);
    assert_selection(
        &model,
        &paths![[4], [5], [6], [7], [8]],
        Some(&paths![[]]),
        0,
    );

    SelectionModel::clear_selection(&model);
    SelectionModel::set_anchor_index(&model, 6).expect("anchor");
    select_range_from_anchor(&model, 3, true);
    assert_selection(&model, &paths![[3], [4], [5], [6]], Some(&paths![[]]), 0);

    SelectionModel::set_anchor_index(&model, 4).expect("anchor");
    select_range_from_anchor(&model, 5, false);
    assert_selection(&model, &paths![[3], [6]], Some(&paths![[]]), 0);
}

#[test]
fn validate_two_level_single_selection() {
    let model = new_model(&create_nested_data(1, 2, 2));
    select_group(&model, 1, 1, true);
    assert_selection(&model, &paths![[1, 1]], Some(&paths![[], [1]]), 0);
    select_group(&model, 1, 1, false);
    assert_selection(&model, &[], None, 0);
}

#[test]
fn validate_two_level_multiple_selection() {
    let model = new_model(&create_nested_data(1, 3, 3));

    select_group(&model, 1, 2, true);
    assert_selection(&model, &paths![[1, 2]], Some(&paths![[], [1]]), 0);
    select_range_from_anchor_group(&model, 2, 2, true);
    assert_selection(
        &model,
        &paths![[1, 2], [2], [2, 0], [2, 1], [2, 2]],
        Some(&paths![[], [1]]),
        1,
    );

    SelectionModel::clear_selection(&model);
    SelectionModel::set_anchor_index_with_group(&model, 2, 1).expect("anchor");
    select_range_from_anchor_group(&model, 0, 1, true);
    assert_selection(
        &model,
        &paths![[0, 1], [0, 2], [1, 0], [1, 1], [1, 2], [1], [2, 0], [2, 1]],
        Some(&paths![[], [0], [2]]),
        1,
    );

    SelectionModel::set_anchor_index_with_group(&model, 1, 1).expect("anchor");
    select_range_from_anchor_group(&model, 2, 0, false);
    assert_selection(
        &model,
        &paths![[0, 1], [0, 2], [1, 0], [2, 1]],
        Some(&paths![[], [1], [0], [2]]),
        0,
    );

    SelectionModel::clear_selection(&model);
    assert_selection(&model, &[], None, 0);
}

#[test]
fn validate_nested_single_selection() {
    let model = SelectionModel::create();
    SelectionModel::set_single_select(&model, true);
    SelectionModel::set_source(&model, Value::Object(create_nested_data(3, 2, 2)));
    let p = path(&[1, 0, 1, 1]);
    select_path(&model, &p, true);
    assert_selection(
        &model,
        std::slice::from_ref(&p),
        Some(&paths![[], [1], [1, 0], [1, 0, 1]]),
        0,
    );
    select_path(&model, &path(&[0, 0, 1, 0]), true);
    assert_selection(
        &model,
        &paths![[0, 0, 1, 0]],
        Some(&paths![[], [0], [0, 0], [0, 0, 1]]),
        0,
    );
    select_path(&model, &path(&[0, 0, 1, 0]), false);
    assert_selection(&model, &[], None, 0);
}

extern "C" fn record_children_requested(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &DependencyObject,
) {
    let source_index =
        SelectionModelChildrenRequestedEventArgs::source_index(args).expect("SourceIndex");
    SOURCE_PATHS.with(|p| p.borrow_mut().push(IndexPath::indices(&source_index)));
    let source = SelectionModelChildrenRequestedEventArgs::source(args).expect("Source");
    // `args.Children = args.Source is IEnumerable ? args.Source : null`.
    let children = if matches!(source, Value::Object(_)) {
        source
    } else {
        Value::Null
    };
    SelectionModelChildrenRequestedEventArgs::set_children(args, children);
}

fn assert_nested_multiple_selection(handle_children_requested: bool) {
    SOURCE_PATHS.with(|p| p.borrow_mut().clear());
    let model = new_model(&create_nested_data(3, 2, 4));
    if handle_children_requested {
        SelectionModel::add_children_requested(
            &model,
            record_children_requested,
            std::ptr::null_mut(),
        );
    }

    let start = path(&[1, 0, 1, 0]);
    select_path(&model, &start, true);
    assert_selection(
        &model,
        std::slice::from_ref(&start),
        Some(&paths![[], [1], [1, 0], [1, 0, 1]]),
        0,
    );

    let end = path(&[1, 1, 1, 0]);
    select_range_from_anchor_path(&model, &end, true);

    if handle_children_requested {
        let expected: Vec<Vec<i32>> = vec![
            vec![1],
            vec![1, 0],
            vec![1, 0, 1],
            vec![1, 1],
            vec![1, 0, 1, 3],
            vec![1, 0, 1, 2],
            vec![1, 0, 1, 1],
            vec![1, 0, 1, 0],
            vec![1, 1, 1],
            vec![1, 1, 0],
            vec![1, 1, 0, 3],
            vec![1, 1, 0, 2],
            vec![1, 1, 0, 1],
            vec![1, 1, 0, 0],
            vec![1, 1, 1, 0],
        ];
        assert_eq!(SOURCE_PATHS.with(|p| p.borrow().clone()), expected);
    }

    assert_selection(
        &model,
        &paths![
            [1, 0, 1, 0],
            [1, 0, 1, 1],
            [1, 0, 1, 2],
            [1, 0, 1, 3],
            [1, 0, 1],
            [1, 1, 0, 0],
            [1, 1, 0, 1],
            [1, 1, 0, 2],
            [1, 1, 0, 3],
            [1, 1, 0],
            [1, 1, 1, 0],
        ],
        Some(&paths![[], [1], [1, 0], [1, 1], [1, 1, 1]]),
        2,
    );

    SelectionModel::clear_selection(&model);
    assert_selection(&model, &[], None, 0);

    let start = path(&[0, 1, 0, 2]);
    SelectionModel::set_anchor_index_path(&model, Some(&start)).expect("anchor");
    let end = path(&[0, 0, 0, 2]);
    select_range_from_anchor_path(&model, &end, true);
    assert_selection(
        &model,
        &paths![
            [0, 0, 0, 2],
            [0, 0, 0, 3],
            [0, 0, 1, 0],
            [0, 0, 1, 1],
            [0, 0, 1, 2],
            [0, 0, 1, 3],
            [0, 0, 1],
            [0, 1, 0, 0],
            [0, 1, 0, 1],
            [0, 1, 0, 2],
        ],
        Some(&paths![[], [0], [0, 0], [0, 0, 0], [0, 1], [0, 1, 0]]),
        1,
    );

    SelectionModel::set_anchor_index_path(&model, Some(&start)).expect("anchor");
    select_range_from_anchor_path(&model, &end, false);
    assert_selection(&model, &[], None, 0);
}

#[test]
fn validate_nested_multiple_selection() {
    assert_nested_multiple_selection(true);
    assert_nested_multiple_selection(false);
}

#[test]
fn validate_inserts() {
    let data = int_list(10);
    let model = new_model(&data);
    SelectionModel::select(&model, 3);
    SelectionModel::select(&model, 4);
    SelectionModel::select(&model, 5);
    assert_selection(&model, &paths![[3], [4], [5]], Some(&paths![[]]), 0);

    // Insert in selected range: 3 items at index 4.
    for v in [41, 42, 43] {
        ItemCollection::insert_at(&data, 4, Value::I32(v)).expect("insert");
    }
    assert_selection(&model, &paths![[3], [7], [8]], Some(&paths![[]]), 0);

    // Insert before selected range: 3 items at index 0.
    for v in [100, 101, 102] {
        ItemCollection::insert_at(&data, 0, Value::I32(v)).expect("insert");
    }
    assert_selection(&model, &paths![[6], [10], [11]], Some(&paths![[]]), 0);

    // Insert after selected range: 3 items at index 12.
    for v in [1000, 1001, 1002] {
        ItemCollection::insert_at(&data, 12, Value::I32(v)).expect("insert");
    }
    assert_selection(&model, &paths![[6], [10], [11]], Some(&paths![[]]), 0);
}

#[test]
fn validate_group_inserts() {
    let data = create_nested_data(1, 3, 3);
    let model = new_model(&data);
    SelectionModel::select_with_group(&model, 1, 1).expect("select");
    assert_selection(&model, &paths![[1, 1]], Some(&paths![[], [1]]), 0);

    // Insert before selected range: an item at group index 0.
    ItemCollection::insert_at(&data, 0, Value::I32(100)).expect("insert");
    assert_selection(&model, &paths![[2, 1]], Some(&paths![[], [2]]), 0);

    // Insert after selected range: an item at group index 3.
    ItemCollection::insert_at(&data, 3, Value::I32(1000)).expect("insert");
    assert_selection(&model, &paths![[2, 1]], Some(&paths![[], [2]]), 0);
}

#[test]
fn validate_removes() {
    let data = int_list(10);
    let model = new_model(&data);
    SelectionModel::select(&model, 6);
    SelectionModel::select(&model, 7);
    SelectionModel::select(&model, 8);
    assert_selection(&model, &paths![[6], [7], [8]], Some(&paths![[]]), 0);

    // Remove before selected range.
    ItemCollection::remove_at(&data, 0).expect("remove");
    assert_selection(&model, &paths![[5], [6], [7]], Some(&paths![[]]), 0);

    // Remove from before to the middle of the selected range: indices 3, 4, 5.
    for _ in 0..3 {
        ItemCollection::remove_at(&data, 3).expect("remove");
    }
    assert_selection(&model, &paths![[3], [4]], Some(&paths![[]]), 0);

    // Remove after selected range.
    ItemCollection::remove_at(&data, 5).expect("remove");
    assert_selection(&model, &paths![[3], [4]], Some(&paths![[]]), 0);
}

#[test]
fn validate_group_removes() {
    let data = create_nested_data(1, 3, 3);
    let model = new_model(&data);
    SelectionModel::select_with_group(&model, 1, 1).expect("select");
    SelectionModel::select_with_group(&model, 1, 2).expect("select");
    assert_selection(&model, &paths![[1, 1], [1, 2]], Some(&paths![[], [1]]), 0);

    // Remove before selected range: group 0.
    ItemCollection::remove_at(&data, 0).expect("remove");
    assert_selection(&model, &paths![[0, 1], [0, 2]], Some(&paths![[], [0]]), 0);

    // Remove after selected range: group 1.
    ItemCollection::remove_at(&data, 1).expect("remove");
    assert_selection(&model, &paths![[0, 1], [0, 2]], Some(&paths![[], [0]]), 0);

    // Remove the group holding the selected items.
    ItemCollection::remove_at(&data, 0).expect("remove");
    assert_selection(&model, &[], None, 0);
}

#[test]
fn can_replace_item() {
    let data = int_list(10);
    let model = new_model(&data);
    SelectionModel::select(&model, 3);
    SelectionModel::select(&model, 4);
    SelectionModel::select(&model, 5);
    assert_selection(&model, &paths![[3], [4], [5]], Some(&paths![[]]), 0);

    ItemCollection::set_at(&data, 3, Value::I32(300)).expect("replace");
    ItemCollection::set_at(&data, 4, Value::I32(400)).expect("replace");
    assert_selection(&model, &paths![[5]], Some(&paths![[]]), 0);
}

#[test]
fn validate_group_replace_loses_selection() {
    let data = create_nested_data(1, 3, 3);
    let model = new_model(&data);
    SelectionModel::select_with_group(&model, 1, 1).expect("select");
    assert_selection(&model, &paths![[1, 1]], Some(&paths![[], [1]]), 0);

    ItemCollection::set_at(&data, 1, Value::Object(int_list(5))).expect("replace");
    assert_selection(&model, &[], None, 0);
}

#[test]
fn validate_clear() {
    let data = int_list(10);
    let model = new_model(&data);
    SelectionModel::select(&model, 3);
    SelectionModel::select(&model, 4);
    SelectionModel::select(&model, 5);
    assert_selection(&model, &paths![[3], [4], [5]], Some(&paths![[]]), 0);

    ItemCollection::clear(&data);
    assert_selection(&model, &[], None, 0);
}

fn group(data: &DependencyObject, index: u32) -> Path {
    match ItemCollection::get_at(data, index).expect("group") {
        Value::Object(group) => group,
        other => panic!("not a group: {other:?}"),
    }
}

#[test]
fn validate_group_clear() {
    let data = create_nested_data(1, 3, 3);
    let model = new_model(&data);
    SelectionModel::select_with_group(&model, 1, 1).expect("select");
    assert_selection(&model, &paths![[1, 1]], Some(&paths![[], [1]]), 0);

    ItemCollection::clear(&group(&data, 1));
    assert_selection(&model, &[], None, 0);
}

#[test]
fn validate_event_when_inner_node_changes_selection_state() {
    let data = create_nested_data(1, 3, 3);
    let model = new_model(&data);
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());

    SelectionModel::select_with_group(&model, 1, 0).expect("select");
    SelectionModel::select_with_group(&model, 1, 1).expect("select");
    SelectionModel::select_with_group(&model, 1, 2).expect("select");
    assert_selection(
        &model,
        &paths![[1, 0], [1, 1], [1, 2], [1]],
        Some(&paths![[]]),
        1,
    );

    // Inserting 1.0 makes group 1 partially selected.
    reset_raised();
    ItemCollection::insert_at(&group(&data, 1), 0, Value::I32(100)).expect("insert");
    assert!(raised() > 0, "SelectionChanged event was not raised");
    assert_selection(
        &model,
        &paths![[1, 1], [1, 2], [1, 3]],
        Some(&paths![[], [1]]),
        0,
    );

    // Removing 1.0 makes group 1 selected again.
    reset_raised();
    ItemCollection::remove_at(&group(&data, 1), 0).expect("remove");
    assert!(raised() > 0, "SelectionChanged event was not raised");
    assert_selection(
        &model,
        &paths![[1, 0], [1, 1], [1, 2], [1]],
        Some(&paths![[]]),
        1,
    );
}

extern "C" fn record_property(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &PropertyChangedEventArgs,
) {
    LOG.with(|log| log.borrow_mut().push(args.property_name.to_string()));
}

#[test]
fn validate_property_changed_event_is_raised() {
    let model = new_model(&int_list(10));
    take_log();
    SelectionModel::add_property_changed(&model, record_property, std::ptr::null_mut());

    select_index(&model, 3, true);

    let expected = [
        "SelectedIndex",
        "SelectedIndices",
        "SelectedItem",
        "SelectedItems",
        "AnchorIndex",
    ];
    let log = take_log();
    for name in &log {
        assert!(
            expected.contains(&name.as_str()),
            "unexpected PropertyChanged {name}"
        );
    }
    for name in expected {
        assert!(log.iter().any(|n| n == name), "{name} raised: {log:?}");
    }
}

#[test]
fn can_extend_selection_model_inpc() {
    // `CustomSelectionModel.IntProperty`'s setter calls the protected OnPropertyChanged.
    let model = SelectionModel::create();
    take_log();
    SelectionModel::add_property_changed(&model, record_property, std::ptr::null_mut());
    SelectionModel::on_property_changed(&model, "IntProperty");
    assert!(take_log().iter().any(|n| n == "IntProperty"));
}

#[test]
fn can_read_selected_item_via_icustom_property_provider() {
    let model = new_model(&int_list(10));
    SelectionModel::select(&model, 3);
    // WinUI exposes SelectedItem to binding through ICustomPropertyProvider; the core reach is
    // the generic property read.
    let value = model.get_value(PropertyIndex(PROP_SELECTIONMODEL_SELECTEDITEM));
    assert_eq!(value, Value::I32(3));
}

#[test]
fn select_range_regression_test() {
    let model = new_model(&create_nested_data(1, 2, 3));
    // A start path shorter than the end path used to read out of range.
    SelectionModel::select_range(&model, &IndexPath::create_from(0), &path(&[1, 1]))
        .expect("range");
    assert_selection(
        &model,
        &paths![[0, 0], [0, 1], [0, 2], [0], [1, 0], [1, 1]],
        Some(&paths![[], [1]]),
        1,
    );

    let model = new_model(&create_nested_data(2, 2, 1));
    SelectionModel::select_range(&model, &path(&[1]), &path(&[2])).expect("range");
    assert_selection(
        &model,
        &paths![
            [1, 0, 0],
            [1],
            [2],
            [1, 0],
            [1, 1],
            [2, 0],
            [2, 1],
            [1, 0, 1],
            [1, 1, 0],
            [1, 1, 1],
            [2, 0, 0],
            [2, 0, 1],
            [2, 1, 0],
            [2, 1, 1],
        ],
        Some(&paths![[]]),
        12,
    );
}

#[test]
fn already_selected_does_not_raise_event() {
    let list = int_list(10);
    let single = |model: &DependencyObject| {
        SelectionModel::set_source(model, Value::Object(list.clone()));
        SelectionModel::set_single_select(model, true);
    };
    reset_raised();

    // Select(int32 index), single select.
    let model = SelectionModel::create();
    single(&model);
    SelectionModel::select(&model, 0);
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::select(&model, 0);
    assert_eq!(raised(), 0, "Select(int32 index), single select");

    // SelectAt(IndexPath index), single select.
    let model = SelectionModel::create();
    single(&model);
    SelectionModel::select_at(&model, &IndexPath::create_from(1)).expect("select");
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::select_at(&model, &IndexPath::create_from(1)).expect("select");
    assert_eq!(raised(), 0, "SelectAt(IndexPath index), single select");

    // Select(int32 index), multiselect.
    let model = new_model(&list);
    SelectionModel::select(&model, 1);
    SelectionModel::select(&model, 2);
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::select(&model, 1);
    SelectionModel::select(&model, 2);
    assert_eq!(raised(), 0, "Select(int32 index), multiselect");

    // SelectAt(IndexPath index), multiselect.
    let model = new_model(&list);
    SelectionModel::select_at(&model, &IndexPath::create_from(1)).expect("select");
    SelectionModel::select_at(&model, &IndexPath::create_from(2)).expect("select");
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::select_at(&model, &IndexPath::create_from(1)).expect("select");
    SelectionModel::select_at(&model, &IndexPath::create_from(2)).expect("select");
    assert_eq!(raised(), 0, "SelectAt(IndexPath index), multiselect");
}

#[test]
fn already_deselected_does_not_raise_event() {
    let list = int_list(10);
    reset_raised();

    // Deselect(int32 index), single select.
    let model = new_model(&list);
    SelectionModel::set_single_select(&model, true);
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::deselect(&model, 0);
    assert_eq!(raised(), 0, "Deselect(int32 index), single select");

    // DeselectAt(IndexPath index), single select.
    let model = new_model(&list);
    SelectionModel::set_single_select(&model, true);
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::deselect_at(&model, &IndexPath::create_from(1)).expect("deselect");
    assert_eq!(raised(), 0, "DeselectAt(IndexPath index), single select");

    // Deselect(int32 index), multiselect.
    let model = new_model(&list);
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::deselect(&model, 1);
    SelectionModel::deselect(&model, 2);
    assert_eq!(raised(), 0, "Deselect(int32 index), multiselect");

    // DeselectAt(IndexPath index), multiselect.
    let model = new_model(&list);
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::deselect_at(&model, &IndexPath::create_from(1)).expect("deselect");
    SelectionModel::deselect_at(&model, &IndexPath::create_from(2)).expect("deselect");
    assert_eq!(raised(), 0, "DeselectAt(IndexPath index), multiselect");
}

#[test]
fn validate_selection_mode_change_from_multiple_to_single() {
    let model = new_model(&int_list(10));

    // One selected item: switching to single select keeps it.
    SelectionModel::select(&model, 4);
    SelectionModel::set_single_select(&model, true);
    let selected = SelectionModel::selected_index(&model).expect("SelectedIndex");
    assert_eq!(IndexPath::compare_to(&selected, &path(&[4])), 0);

    // Several selected items: only the lowest stays.
    SelectionModel::set_single_select(&model, false);
    SelectionModel::select(&model, 5);
    SelectionModel::select(&model, 6);
    SelectionModel::set_single_select(&model, true);

    let indices = SelectionModel::selected_indices(&model);
    assert_eq!(
        indices.size(),
        1,
        "exactly one item selected after switching to single"
    );
    let selected = SelectionModel::selected_index(&model).expect("SelectedIndex");
    assert_eq!(
        IndexPath::compare_to(&indices.get_at(0).expect("first"), &selected),
        0
    );
    assert_eq!(IndexPath::compare_to(&selected, &path(&[4])), 0);
}

#[test]
fn validate_selection_mode_change_from_multiple_to_single_selection_changed_event() {
    let model = new_model(&int_list(10));

    // One selected item: no SelectionChanged.
    SelectionModel::select(&model, 4);
    reset_raised();
    let token = SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::set_single_select(&model, true);
    assert_eq!(raised(), 0, "only one item was selected");

    // Two selected items: SelectionChanged once.
    SelectionModel::remove_selection_changed(&model, token);
    SelectionModel::set_single_select(&model, false);
    SelectionModel::select(&model, 5);
    SelectionModel::add_selection_changed(&model, count_raised, std::ptr::null_mut());
    SelectionModel::set_single_select(&model, true);
    assert_eq!(raised(), 1, "the selection changed");
}

// ---------------------------------------------------------------------------------------------
// Threat-model checks (T-07-45, T-07-46) and behaviour beyond the upstream rows.
// ---------------------------------------------------------------------------------------------

#[test]
fn out_of_range_and_negative_indices_return_errors_not_panics() {
    assert_eq!(IndexPath::get_at(&IndexPath::create_from(1), 1), None);
    assert_eq!(IndexPath::get_at(&IndexPath::create_from(1), -1), None);

    let model = new_model(&create_nested_data(1, 2, 2));
    assert_eq!(
        SelectionModel::select_with_group(&model, 5, 0),
        Err(SelectionError::OutOfRange)
    );
    assert_eq!(
        SelectionModel::select_with_group(&model, -1, 0),
        Err(SelectionError::OutOfRange)
    );
    assert_eq!(
        SelectionModel::select_at(&model, &path(&[9, 0])),
        Err(SelectionError::OutOfRange)
    );
    assert_eq!(
        SelectionModel::is_selected_at(&model, &path(&[-1])),
        Err(SelectionError::InvalidArgument)
    );
    assert_eq!(
        SelectionModel::select_range_from_anchor_to(&model, &path(&[1, 1])),
        Err(SelectionError::InvalidArgument),
        "no anchor"
    );
    SelectionModel::select(&model, -3);
    assert_eq!(SelectionModel::selected_indices(&model).size(), 0);
}

#[test]
fn self_referencing_source_is_bounded() {
    let data = int_list(3);
    ItemCollection::append(&data, Value::Object(data.clone()));
    let model = new_model(&data);

    SelectionModel::select_all(&model);
    assert_eq!(SelectionModel::is_selected(&model, 3), Some(true));
    assert_eq!(SelectionModel::selected_indices(&model).size(), 4);

    // Break the strong cycle.
    SelectionModel::set_source(&model, Value::Null);
    ItemCollection::clear(&data);
}

#[test]
fn children_requested_args_are_unreadable_after_the_handler() {
    SOURCE_PATHS.with(|p| p.borrow_mut().clear());
    let model = new_model(&create_nested_data(1, 2, 2));
    SelectionModel::add_children_requested(&model, record_children_requested, std::ptr::null_mut());
    SelectionModel::select_with_group(&model, 0, 1).expect("select");
    assert!(SOURCE_PATHS.with(|p| p.borrow().contains(&vec![0])));
    assert_eq!(
        SelectionModel::is_selected_with_group(&model, 0, 1),
        Some(true)
    );

    let args = uno_element::activate(
        "Microsoft.UI.Xaml.Controls.SelectionModelChildrenRequestedEventArgs",
    )
    .expect("activates");
    assert_eq!(
        SelectionModelChildrenRequestedEventArgs::source(&args),
        Err(SelectionError::AccessOutsideHandler)
    );
}

#[test]
fn select_all_and_selected_items_view_over_nested_source() {
    let model = new_model(&create_nested_data(1, 2, 2));
    SelectionModel::select_all(&model);
    // SelectAll selects every level: the two groups at the root and their four leaves.
    let items = SelectionModel::selected_items(&model);
    assert_eq!(items.size(), 6);
    let leaves = items
        .iter()
        .filter(|item| matches!(item, Ok(Value::I32(_))))
        .count();
    assert_eq!(leaves, 4);
    assert_eq!(
        SelectionModel::is_selected_at(&model, &path(&[])),
        Ok(Some(true))
    );

    // A view read before the selection changed reports the change.
    let indices = SelectionModel::selected_indices(&model);
    SelectionModel::clear_selection(&model);
    assert_eq!(
        indices.get_at(0).err(),
        Some(SelectionError::SelectionChanged)
    );
}

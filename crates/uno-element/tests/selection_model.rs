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

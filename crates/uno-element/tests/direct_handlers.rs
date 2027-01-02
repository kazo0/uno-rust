//! Callbacks outside the routed event and property systems (OBJM-10). Each probe stops
//! itself even without a guard. Keep the call count and the stack bounded independently.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_element::repeater::{ItemsRepeater, ItemsSourceView, Layout, PropertyChangedEventArgs, SelectionModel, StackLayout};
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::selector;
use uno_element::{
    Border, ContentControl, ControlTemplate, DataTemplate, ItemCollection, ItemsControl, Panel, StackPanel,
    TemplateContext, TemplateFactory, UIElementCollection,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CONTROL_TEMPLATE, PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT, TYPE_LISTVIEWITEM,
};
use uno_props::{DependencyObject, UnhandledExceptionEventArgs, Value, handler_nesting};
use uno_styling::application::Application;
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
    static REPEAT: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn report(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    REPORTS.with_borrow_mut(|reports| reports.push(args.message.clone()));
}

extern "C" fn again(_: *mut c_void) {
    CALLS.set(CALLS.get() + 1);
    if CALLS.get() < 310 && handler_nesting::stack_used() < 700 * 1024
        && let Some(action) = REPEAT.with_borrow(Clone::clone)
    {
        action();
    }
}

/// Run the chain, then run its first step again without recursion.
#[track_caller]
fn check(name: &str, action: impl Fn() + 'static) {
    let token = Application::add_unhandled_exception(report, null_mut());
    let action = Rc::new(action);
    CALLS.set(0);
    REPEAT.set(Some(action.clone()));
    handler_nesting::note_stack_top();
    action();
    REPEAT.set(None);
    let reports = REPORTS.take();
    assert_eq!(reports.len(), 1, "{name} after {} calls: {reports:?}", CALLS.get());
    assert!(reports[0].contains(name), "{reports:?}");
    assert!((2..=300).contains(&CALLS.get()), "{name}: {} calls", CALLS.get());

    CALLS.set(0);
    action();
    assert_eq!(CALLS.get(), 1, "{name} after the stop");
    assert!(REPORTS.take().is_empty());
    Application::remove_unhandled_exception(token);
}

#[test]
fn runaway_selection_model() {
    extern "C" fn changed(ctx: *mut c_void, _: &DependencyObject, _: &DependencyObject) {
        again(ctx);
    }
    let model = SelectionModel::create();
    SelectionModel::set_source(&model, Value::Object(ItemsSourceView::from_values(vec![Value::Str("a".into())])));
    SelectionModel::add_selection_changed(&model, changed, null_mut());
    check("SelectionChanged", move || {
        if SelectionModel::is_selected(&model, 0) == Some(true) {
            SelectionModel::deselect(&model, 0);
        } else {
            SelectionModel::select(&model, 0);
        }
    });
}

#[test]
fn runaway_layout_invalidated() {
    let layout = Layout::create();
    Layout::add_measure_invalidated_handler(&layout, again, null_mut());
    Layout::add_arrange_invalidated_handler(&layout, again, null_mut());
    let measure = layout.clone();
    check("MeasureInvalidated", move || Layout::invalidate_measure(&measure));
    check("ArrangeInvalidated", move || Layout::invalidate_arrange(&layout));
}

fn row(_: &mut TemplateContext) -> Element {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    border
}

#[test]
fn runaway_collection_view_keeps_the_items() {
    extern "C" fn changed(ctx: *mut c_void, _: &DependencyObject, _: &PropertyChangedEventArgs) {
        again(ctx);
    }
    let root = TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    let source = ItemCollection::create();
    for index in 0..100 {
        ItemCollection::append(&source, Value::Str(format!("item {index}").into()));
    }
    let list = ListView::create();
    let ty = TypeIndex(TYPE_LISTVIEWITEM);
    let style = Style::create_for_target(ty);
    let template = ControlTemplate::create_for_target(ty, TemplateFactory::new(row));
    let setter = Setter::create_with(PropertyIndex(PROP_CONTROL_TEMPLATE), Value::Object(template));
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    ItemsControl::set_item_container_style(&list, Some(&style)).expect("style");
    support::set_f64(&list, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    ItemsControl::set_items_source(&list, Value::Object(source.clone())).expect("list source");

    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("layout");
    ItemsRepeater::set_item_template(&repeater, Some(&DataTemplate::create(TemplateFactory::new(row)))).expect("template");
    ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("repeater source");
    let panel = StackPanel::create();
    for child in [&list, &repeater] {
        UIElementCollection::append(&Panel::children(&panel).expect("children"), Value::Object(child.clone())).expect("append");
    }
    root.set_content(&panel);
    root.layout().expect("layout");
    root.pump();

    let model = SelectionModel::create();
    SelectionModel::add_property_changed(&model, changed, null_mut());
    let items = source.clone();
    check("PropertyChanged", move || {
        // Leave the last edit in place for the frame after the stop.
        if CALLS.get() > 0 {
            ItemCollection::set_at(&items, 0, Value::Str(format!("edit {}", CALLS.get()).into())).expect("edit");
        }
        SelectionModel::on_property_changed(&model, "Source");
    });
    root.layout().expect("layout after stop");
    root.pump();
    let expected: Vec<_> = (0..100).map(|i| ItemCollection::get_at(&source, i).expect("item")).collect();
    assert_ne!(expected[0], Value::Str("item 0".into()));
    assert_eq!(selector::item_values(&list), expected);
    let visible: Vec<_> = (0..100).filter_map(|i| ItemsControl::container_from_index(&list, i))
        .map(|item| ContentControl::content(&item)).collect();
    assert!((5..100).contains(&visible.len()), "{} containers", visible.len());
    assert_eq!(visible, expected[..visible.len()]);
    let repeated: Vec<_> = (0..100).map_while(|i| ItemsRepeater::try_get_element(&repeater, i))
        .map(|item| item.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT))).collect();
    assert!(repeated.len() >= 5);
    assert_eq!(repeated, expected[..repeated.len()]);
}

//! Callbacks outside the routed event and property systems (OBJM-10). Each probe stops
//! itself even without a guard. Keep the call count and the stack bounded independently.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::rc::Rc;

use support::TestRoot;
use uno_appmodel::DisplayInformation;
use uno_base::Strong;
use uno_binding::{BindableObject, BindingSource, PropertyChangeFn, PropertyPathListener, SourceError};
use uno_element::access_key_manager;
use uno_element::automation::automation_event_sink::{self, AutomationEventSinkFns};
use uno_element::buttons::{ICommand, ICommandFns};
use uno_element::dialogs::content_dialog::{ContentDialog, ContentDialogResult};
use uno_element::repeater::{
    ItemsRepeater, ItemsSourceView, Layout, NotifyCollectionChangedArgs, PropertyChangedEventArgs, SelectionModel, StackLayout,
};
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::selector;
use uno_element::{
    Border, Button, ButtonBase, ContentControl, ControlTemplate, DataTemplate, EventIndex, FocusManager,
    FocusMovementResult, FocusState, ItemCollection, ItemContainerGenerator, ItemsControl, RoutedEventArgs, StackPanel,
    TemplateContext, TemplateFactory, UIElement, XamlRoot, XamlRootChangedEventArgs, window_input,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_imaging::BitmapImage;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FOCUSMANAGER_GETTINGFOCUS, PROP_BUTTONBASE_COMMAND, PROP_CONTROL_ISENABLED, PROP_CONTROL_TEMPLATE,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT, TYPE_LISTVIEWITEM, TYPE_XAMLUICOMMAND,
};
use uno_props::theming::{self, Theme};
use uno_props::{ClassVTable, DependencyObject, UnhandledExceptionEventArgs, Value, handler_nesting};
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
fn check(name: &str, action: impl Fn() + 'static) -> usize {
    check_before_recovery(name, action, || {})
}

#[track_caller]
fn check_before_recovery(name: &str, action: impl Fn() + 'static, after_stop: impl FnOnce()) -> usize {
    let token = Application::add_unhandled_exception(report, null_mut());
    let action = Rc::new(action);
    CALLS.set(0);
    REPEAT.set(Some(action.clone()));
    handler_nesting::note_stack_top();
    action();
    REPEAT.set(None);
    let reports = REPORTS.take();
    let calls = CALLS.get();
    assert_eq!(reports.len(), 1, "{name} after {calls} calls: {reports:?}");
    assert!(reports[0].contains(name), "{reports:?}");
    assert!((2..=300).contains(&calls), "{name}: {calls} calls");

    after_stop();

    CALLS.set(0);
    action();
    assert_eq!(CALLS.get(), 1, "{name} after the stop");
    assert!(REPORTS.take().is_empty());
    Application::remove_unhandled_exception(token);
    calls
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
    let calls = check("MeasureInvalidated", move || Layout::invalidate_measure(&measure));
    assert_eq!(calls, 300);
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
        support::append_child(&panel, child);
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

fn window() -> TestRoot {
    let root = TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(&Button::create());
    root.layout().expect("layout");
    root.pump();
    root
}

#[test]
fn runaway_static_focus() {
    extern "C" fn getting(ctx: *mut c_void, _: &mut RoutedEventArgs) {
        again(ctx);
    }
    let window = TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    let root = window.content_root();
    let panel = StackPanel::create();
    let (first, second) = (Button::create(), Button::create());
    support::append_child(&panel, &first);
    support::append_child(&panel, &second);
    window.set_content(&panel);
    window.layout().expect("layout");
    assert!(UIElement::focus(&first, FocusState::Programmatic));
    let token = FocusManager::add_handler(EventIndex(EVENT_FOCUSMANAGER_GETTINGFOCUS), getting, null_mut(), None);
    check("FocusManager", move || {
        if CALLS.get() == 0 {
            // Window activation lets a GettingFocus handler change focus again.
            window_input(&root, &InputEvent::new(InputKind::Activated, 1)).expect("activate");
        } else {
            UIElement::focus(&second, FocusState::Programmatic);
        }
    });
    assert!(FocusManager::remove_handler(token));
}

#[test]
fn runaway_completed_set_again() {
    extern "C" fn completed(ctx: *mut c_void, _: FocusMovementResult) {
        again(ctx);
    }
    let operation = FocusManager::try_focus_async(&Button::create(), FocusState::Programmatic);
    assert!(operation.get_results().is_some());
    let calls = check("Completed", move || operation.set_completed(completed, null_mut()));
    assert_eq!(calls, 250);
}

#[test]
fn runaway_dialog_completed_set_again() {
    extern "C" fn completed(ctx: *mut c_void, _: ContentDialogResult) {
        again(ctx);
    }
    let root = window();
    let dialog = ContentDialog::create();
    let operation = ContentDialog::show_async(&dialog).expect("ShowAsync");
    root.pump();
    ContentDialog::hide(&dialog);
    root.pump();
    assert!(operation.get_results().is_some());
    let calls = check("Completed", move || operation.set_completed(completed, null_mut()));
    assert_eq!(calls, 250);
}

#[test]
fn runaway_access_key_mode() {
    let window = window();
    let root = window.content_root();
    let token = access_key_manager::add_is_display_mode_enabled_changed(again, null_mut());
    check("IsDisplayModeEnabledChanged", move || {
        if access_key_manager::is_display_mode_enabled() {
            access_key_manager::exit_display_mode();
        } else {
            access_key_manager::enter_display_mode(&root.xaml_root());
        }
    });
    assert!(access_key_manager::remove_is_display_mode_enabled_changed(token));
}

#[test]
fn runaway_theme_listener() {
    fn changed(ctx: *mut c_void, _: &DependencyObject, _: Theme, _: Theme) {
        again(ctx);
    }
    let object = Border::create();
    theming::register_post_theme_changed_listener(&object, changed, null_mut());
    check("Theme", move || theming::notify_theme_changed_force_refresh(&object, Theme::Dark));
}

thread_local! {
    static TEST_CAN_EXECUTE: Cell<bool> = const { Cell::new(false) };
    static ENABLED: Cell<bool> = const { Cell::new(true) };
}

fn command_button() -> (Element, Element) {
    static COMMAND: ICommandFns = ICommandFns {
        can_execute: |_, _| {
            if TEST_CAN_EXECUTE.get() {
                again(null_mut());
            }
            ENABLED.get()
        },
        execute: |_, _| again(null_mut()),
    };
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_XAMLUICOMMAND),
        overrides: Some(&COMMAND),
        ..ClassVTable::EMPTY
    };
    let command = DependencyObject::new(&VTABLE);
    let button = Button::create();
    button.set_value(PropertyIndex(PROP_BUTTONBASE_COMMAND), Value::Object(command.clone())).expect("Command");
    (button, command)
}

#[test]
fn runaway_command_executes_itself() {
    let (button, command) = command_button();
    let calls = check("ICommand.Execute", move || {
        ICommand::execute(&command, &Value::Null);
    });
    assert_eq!(calls, 250);
    CALLS.set(0);
    ButtonBase::on_click(&button);
    assert_eq!(CALLS.get(), 1);
}

#[test]
fn runaway_can_execute_raises_the_change() {
    let (button, command) = command_button();
    TEST_CAN_EXECUTE.set(true);
    ENABLED.set(false);
    let nested = command.clone();
    let enabled = || button.get_value(PropertyIndex(PROP_CONTROL_ISENABLED));
    check_before_recovery(
        "ICommand.CanExecute",
        move || ICommand::raise_can_execute_changed(&nested),
        || assert_eq!(enabled(), Value::Bool(false), "outermost answer"),
    );
    assert_eq!(enabled(), Value::Bool(false));
    ENABLED.set(true);
    ICommand::raise_can_execute_changed(&command);
    assert_eq!(enabled(), Value::Bool(true));
}

#[test]
fn command_without_an_implementation_is_unchanged() {
    let button = Button::create();
    assert_eq!(ICommand::can_execute(&button, &Value::Null), None);
    assert!(!ICommand::execute(&button, &Value::Null));
}

/// During a final transfer the command and service handlers are quiet. A virtualizing
/// panel and a repeater must still hear about the reset.
#[test]
fn quiet_transfer_keeps_framework_listeners() {
    extern "C" fn reset(ctx: *mut c_void, _: &DependencyObject, _: &NotifyCollectionChangedArgs) {
        again(ctx);
    }
    let (_button, command) = command_button();
    let list = ListView::create();
    let generator = ItemsControl::item_container_generator(&list);
    let view = ItemsSourceView::create();
    ItemContainerGenerator::add_items_changed(&generator, |ctx, _, _| again(ctx), null_mut());
    ItemsSourceView::add_collection_changed(&view, reset, null_mut());
    let token = DisplayInformation::add_orientation_changed(again, null_mut());

    ENABLED.set(false);
    let quiet = handler_nesting::without_app_listeners();
    assert_eq!(ICommand::can_execute(&command, &Value::Null), Some(true));
    ICommand::execute(&command, &Value::Null);
    DisplayInformation::notify_orientation_changed();
    assert_eq!(CALLS.get(), 0);
    ItemsSourceView::on_items_source_changed(&view, &NotifyCollectionChangedArgs::RESET);
    assert_eq!(CALLS.get(), 1);
    ItemContainerGenerator::refresh(&generator);
    assert_eq!(CALLS.get(), 2);
    drop(quiet);

    assert_eq!(ICommand::can_execute(&command, &Value::Null), Some(false));
    DisplayInformation::notify_orientation_changed();
    assert_eq!(CALLS.get(), 3);
    assert!(DisplayInformation::remove_orientation_changed(token));
}

/// A BindableObject backed by a real observable property.
struct Model(Element);

impl BindableObject for Model {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        self.0.get(name)
    }
    fn set(&self, name: &str, value: Value) -> Result<(), SourceError> {
        self.0.set(name, value)
    }
    fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64 {
        self.0.subscribe(name, callback, ctx)
    }
    fn unsubscribe(&self, name: &str, token: u64) {
        self.0.unsubscribe(name, token);
    }
}

#[test]
fn runaway_binding_path() {
    thread_local! {
        static TARGET: RefCell<Option<Value>> = const { RefCell::new(None) };
    }
    fn deliver(ctx: *mut c_void, value: Option<&Value>) {
        TARGET.set(value.cloned());
        again(ctx);
    }
    let source = BindingSource::Bindable(Rc::new(Model(Border::create())));
    source.set("Height", Value::F64(42.0)).expect("Height");
    let nested = source.clone();
    check_before_recovery(
        "PropertyPath",
        move || {
            // A new listener at each level. A single listener queues changes (28-01).
            let path = PropertyPathListener::from_path("Height", deliver, null_mut()).expect("path");
            path.start(nested.clone());
        },
        || assert_eq!(TARGET.take(), source.get("Height").expect("Height")),
    );
    assert_eq!(TARGET.take(), Some(Value::F64(42.0)));
    let path = PropertyPathListener::from_path("Height", deliver, null_mut()).expect("path");
    path.start(source.clone());
    source.set("Height", Value::F64(17.0)).expect("Height");
    assert_eq!(TARGET.take(), Some(Value::F64(17.0)));
}

#[test]
fn runaway_image_invalidated() {
    let image = BitmapImage::create();
    uno_imaging::add_invalidated_handler(&image, again, null_mut(), None);
    check("Invalidated", move || {
        let uri = BitmapImage::uri_source(&image).is_none().then_some("ms-appx:///image.png");
        BitmapImage::set_uri_source_from_string(&image, uri);
    });
}

#[test]
fn runaway_automation_listener() {
    static SINK: AutomationEventSinkFns = AutomationEventSinkFns {
        listener_exists: |_, _| {
            again(null_mut());
            true
        },
        on_event: |_, _, _| {},
        on_property_changed: |_, _, _, _, _| {},
        on_structure_changed: |_, _, _, _| {},
        on_invalidate_peer: |_, _| {},
    };
    let id = automation_event_sink::register_automation_event_sink(&SINK, 0);
    check("ListenerExists", || {
        automation_event_sink::listener_exists(automation_event_sink::EVENT_PROPERTY_CHANGED);
    });
    automation_event_sink::unregister_automation_event_sink(id);
}

fn recursive_scale(from_dpi: bool) {
    thread_local! {
        static ORDER: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }
    extern "C" fn changed(ctx: *mut c_void, _: &XamlRoot, _: &XamlRootChangedEventArgs) {
        ORDER.with_borrow_mut(|events| events.push("root"));
        if ctx.is_null() {
            again(ctx);
        }
    }
    extern "C" fn dpi(ctx: *mut c_void) {
        ORDER.with_borrow_mut(|events| events.push("dpi"));
        if !ctx.is_null() {
            again(ctx);
        }
    }
    let window = window();
    let root = window.content_root();
    let ctx = std::ptr::without_provenance_mut(usize::from(from_dpi));
    let root_token = root.xaml_root().add_changed_handler(changed, ctx, None);
    let dpi_token = DisplayInformation::add_dpi_changed(dpi, ctx);
    let nested = root.clone();
    check(if from_dpi { "DpiChanged" } else { "XamlRoot.Changed" }, move || {
        if CALLS.get() == 0 {
            ORDER.take();
        }
        let scale = if nested.rasterization_scale() == 1.0 { 1.5 } else { 1.0 };
        nested.set_metrics(nested.size(), scale);
    });
    assert_eq!(ORDER.take(), ["root", "dpi"]);
    root.set_metrics(root.size(), root.rasterization_scale());
    assert!(ORDER.take().is_empty());
    assert!(root.xaml_root().remove_changed_handler(root_token));
    assert!(DisplayInformation::remove_dpi_changed(dpi_token));
}

#[test]
fn runaway_xaml_root_changed() {
    recursive_scale(false);
}

#[test]
fn runaway_dpi_changed() {
    recursive_scale(true);
}

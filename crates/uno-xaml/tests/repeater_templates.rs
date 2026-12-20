//! XamlReader-built templates driving ItemsRepeater under a headless dispatcher (XAML-06).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewManagerTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RecyclePoolTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RepeaterTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater.cs

use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::repeater::{
    ItemsRepeater, ItemsRepeaterScrollHost, RecyclePool, RecyclingElementFactory,
    SelectTemplateEventArgs, StackLayout,
};
use uno_element::{
    ContentControl, ContentRoot, Control, ItemCollection, TextBlock, UIElementCollection,
    scrolling::ScrollViewer,
};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_TEXTBLOCK};
use uno_props::{DependencyObject, RoutedEventArgs, Value};
use uno_types::SizeF;
use uno_xaml::XamlReader;

type Object = Strong<DependencyObject>;

fn load(xaml: &str) -> Object {
    XamlReader::load(xaml, None).unwrap_or_else(|error| panic!("{xaml}: {error}"))
}

struct Window {
    queue: DispatcherQueue,
    root: Rc<ContentRoot>,
}

impl Window {
    fn new(width: f32, height: f32) -> Self {
        extern "C" fn noop(_: *mut std::ffi::c_void) {}
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let root = Rc::new(ContentRoot::new());
        root.set_size(SizeF { width, height });
        Self { queue, root }
    }

    fn mount(&self, content: &Object) {
        self.root
            .set_root_visual(Some(content.clone()))
            .expect("root");
        self.idle();
    }

    fn frame(&self) {
        let now = self.queue.now_ns().expect("clock") + 100_000_000;
        uno_element::prepare_frame(&self.root, now).expect("frame");
        self.queue.pump(now).expect("dispatcher");
    }

    fn idle(&self) {
        for _ in 0..100 {
            uno_element::update_layout(&self.root).expect("layout");
            self.queue
                .pump(self.queue.now_ns().expect("clock"))
                .expect("dispatcher");
            uno_element::update_layout(&self.root).expect("layout after dispatch");
            if self.queue.next_wake() != Some(0) {
                assert!(uno_xaml::take_deferred_errors().is_empty());
                return;
            }
        }
        panic!("dispatcher did not settle");
    }
}

fn collection(values: impl IntoIterator<Item = Value>) -> Object {
    let source = ItemCollection::create();
    for value in values {
        ItemCollection::append(&source, value);
    }
    source
}

fn repeater(source: &Object, template: Option<&Object>, layout: &Object) -> Object {
    let view = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&view, Value::Object(source.clone())).expect("ItemsSource");
    ItemsRepeater::set_layout(&view, Some(layout)).expect("Layout");
    ItemsRepeater::set_item_template(&view, template).expect("ItemTemplate");
    view
}

fn apply_presenter(viewer: &Object) {
    // Supply the presenter normally provided by the theme.
    let template = load(
        r#"<ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="ScrollViewer">
        <Border x:Name="Root"><Grid><ScrollContentPresenter x:Name="ScrollContentPresenter"/></Grid></Border>
    </ControlTemplate>"#,
    );
    Control::set_template(viewer, Some(&template)).expect("template");
}

fn scroll_host(content: &Object) -> Object {
    let viewer = ScrollViewer::create();
    apply_presenter(&viewer);
    ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("content");
    let host = ItemsRepeaterScrollHost::create();
    ItemsRepeaterScrollHost::set_scroll_viewer(&host, Some(&viewer)).expect("ScrollViewer");
    host
}

fn count(view: &Object) -> u32 {
    UIElementCollection::size(&ItemsRepeater::children(view).expect("children"))
}

fn element(view: &Object, index: i32) -> Object {
    ItemsRepeater::try_get_element(view, index).unwrap_or_else(|| panic!("missing index {index}"))
}

fn string(value: impl ToString) -> Value {
    Value::Str(value.to_string().into())
}

fn assert_binding(view: &Object) {
    for i in 0..10 {
        let item = element(view, i);
        assert_eq!(item.type_index(), TypeIndex(TYPE_TEXTBLOCK));
        if i % 2 == 0 {
            assert_eq!(TextBlock::text(&item), string(i));
            assert_eq!(
                item.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)),
                Value::I32(i)
            );
        } else {
            assert_eq!(TextBlock::text(&item), string("static"));
        }
    }
}

const BOUND: &str =
    "<DataTemplate  xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
                        <TextBlock Text='{Binding}' />
                    </DataTemplate>";

#[test]
fn validate_binding_and_template_selection() {
    extern "C" fn select(
        _: *mut std::ffi::c_void,
        _: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(event) = args.payload::<Object>()
            && let Value::I32(i) = SelectTemplateEventArgs::data_context(event)
        {
            SelectTemplateEventArgs::set_template_key(
                event,
                if i % 2 == 0 { "bind" } else { "static" },
            );
        }
    }

    let window = Window::new(400.0, 400.0);
    let factory = RecyclingElementFactory::create();
    RecyclingElementFactory::set_recycle_pool(&factory, Some(&RecyclePool::create()));
    RecyclingElementFactory::set_template(
        &factory,
        "static",
        &load(
            "<DataTemplate  xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
                        <TextBlock Text='static' />
                    </DataTemplate>",
        ),
    );
    RecyclingElementFactory::set_template(&factory, "bind", &load(BOUND));
    RecyclingElementFactory::add_select_template_key(&factory, select, std::ptr::null_mut());
    let view = repeater(
        &collection((0..10).map(Value::I32)),
        Some(&factory),
        &StackLayout::create(),
    );
    window.mount(&scroll_host(&view));
    assert_eq!(count(&view), 10);
    assert_binding(&view);
}

// ItemTemplateTests

use uno_element::repeater::{
    ElementFactory, ElementFactoryOverrides, ItemsSourceView, NonVirtualizingLayout,
    NonVirtualizingLayoutContext, NonVirtualizingLayoutOverrides, UniformGridLayout,
};
use uno_element::{
    Border, Button, DataTemplateSelector, DataTemplateSelectorOverrides, Grid, Panel, StackPanel,
    UIElement,
};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_BUTTON,
    TYPE_DATATEMPLATESELECTOR, TYPE_ELEMENTFACTORY, TYPE_NONVIRTUALIZINGLAYOUT,
    TYPE_RECYCLINGELEMENTFACTORY,
};
use uno_props::ClassVTable;
use uno_types::RectF;

fn set(object: &Object, property: u32, value: Value) {
    object
        .set_value(PropertyIndex(property), value)
        .expect("set property");
}

fn numbers(n: i32) -> Object {
    collection((0..n).map(Value::I32))
}

fn numbered(n: i32) -> Object {
    collection((0..n).map(|i| string(format!("Item #{i}"))))
}

fn button(content: Value) -> Object {
    let item = Button::create();
    ContentControl::set_content(&item, content).expect("Content");
    item
}

fn assert_buttons(view: &Object, expected: fn(i32) -> Value) {
    for i in 0..10 {
        let item = element(view, i);
        assert_eq!(item.type_index(), TypeIndex(TYPE_BUTTON));
        assert_eq!(ContentControl::content(&item), expected(i));
    }
}

#[test]
fn validate_null_item_template_and_container_in_items() {
    let window = Window::new(400.0, 400.0);
    let items = collection((0..10).map(|i| Value::Object(button(Value::I32(i)))));
    let view = repeater(&items, None, &StackLayout::create());
    window.mount(&scroll_host(&view));
    assert_eq!(count(&view), 10);
    assert_buttons(&view, Value::I32);
    let first = element(&view, 0);
    assert!(first.parent().is_some());
    ItemsRepeater::set_items_source(&view, Value::Null).expect("clear");
    assert!(first.parent().is_none());
}

fn index_of(parent: Option<&Object>, data: &Value) -> i32 {
    let source = parent
        .and_then(|view| ItemsRepeater::items_source_view(view))
        .expect("source");
    ItemsSourceView::index_of(&source, data)
}

#[test]
fn validate_custom_element_factory() {
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_ELEMENTFACTORY),
        base: Some(ElementFactory::class_vtable()),
        overrides: Some(&ElementFactoryOverrides {
            get_element_core: Some(|_, data, parent| {
                Ok(Some(button(string(index_of(parent, data)))))
            }),
            recycle_element_core: Some(|_, item, _| {
                assert_eq!(item.type_index(), TypeIndex(TYPE_BUTTON));
                Ok(())
            }),
        }),
        ..ClassVTable::EMPTY
    };
    let window = Window::new(400.0, 400.0);
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &VTABLE, None);
    let view = repeater(&numbers(10), Some(&factory), &StackLayout::create());
    window.mount(&scroll_host(&view));
    assert_buttons(&view, string);
    ItemsRepeater::set_items_source(&view, Value::Null).expect("clear");
}

fn factory(template: &Object, pool: &Object) -> Object {
    let factory = RecyclingElementFactory::create();
    RecyclingElementFactory::set_recycle_pool(&factory, Some(pool));
    RecyclingElementFactory::set_template(&factory, "key", template);
    factory
}

fn custom_factory() -> Object {
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_RECYCLINGELEMENTFACTORY),
        base: Some(RecyclingElementFactory::class_vtable()),
        overrides: Some(&ElementFactoryOverrides {
            get_element_core: Some(|factory, data, parent| {
                let item = RecyclingElementFactory::base_get_element_core(factory, data, parent)?
                    .expect("TextBlock");
                TextBlock::set_text(&item, string(index_of(parent, data))).expect("set text");
                Ok(Some(item))
            }),
            recycle_element_core: Some(|factory, item, parent| {
                TextBlock::set_text(item, string("uninitialized")).expect("clear text");
                RecyclingElementFactory::base_recycle_element_core(factory, item, parent)
            }),
        }),
        ..ClassVTable::EMPTY
    };
    let factory = RecyclingElementFactory::create_derived(
        TypeIndex(TYPE_RECYCLINGELEMENTFACTORY),
        &VTABLE,
        None,
    );
    RecyclingElementFactory::set_recycle_pool(&factory, Some(&RecyclePool::create()));
    RecyclingElementFactory::set_template(
        &factory,
        "key",
        &load(
            "<DataTemplate  xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
            <TextBlock Text='uninitialized' />
        </DataTemplate>",
        ),
    );
    factory
}

fn assert_text(view: &Object) {
    assert_eq!(count(view), 10);
    for i in 0..10 {
        let item = element(view, i);
        assert_eq!(item.type_index(), TypeIndex(TYPE_TEXTBLOCK));
        assert_eq!(TextBlock::text(&item), string(i));
    }
}

#[test]
fn validate_custom_recycling_element_factory() {
    let window = Window::new(400.0, 400.0);
    let view = repeater(
        &numbered(10),
        Some(&custom_factory()),
        &StackLayout::create(),
    );
    window.mount(&scroll_host(&view));
    assert_text(&view);
}

#[test]
fn validate_recycling_element_factory_with_single_template() {
    extern "C" fn unexpected(
        _: *mut std::ffi::c_void,
        _: &DependencyObject,
        _: &mut RoutedEventArgs,
    ) {
        SELECTED.set(true);
    }
    thread_local! { static SELECTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    let window = Window::new(400.0, 400.0);
    let factory = custom_factory();
    RecyclingElementFactory::add_select_template_key(&factory, unexpected, std::ptr::null_mut());
    let view = repeater(&numbered(10), Some(&factory), &StackLayout::create());
    window.mount(&scroll_host(&view));
    assert!(!SELECTED.get());
    assert_text(&view);
}

fn selector(even: Object, odd: Object, container_only: bool) -> Object {
    fn choose(selector: &DependencyObject, data: &Value) -> Option<Object> {
        let templates = DataTemplateSelector::ctx(selector)?
            .downcast::<[Object; 2]>()
            .ok()?;
        let Value::I32(i) = data else { return None };
        Some(templates[(i % 2) as usize].clone())
    }
    static BY_ITEM: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_DATATEMPLATESELECTOR),
        base: Some(DataTemplateSelector::class_vtable()),
        overrides: Some(&DataTemplateSelectorOverrides {
            select_template_core: None,
            select_template_for_item_core: Some(choose),
        }),
        ..ClassVTable::EMPTY
    };
    static BY_CONTAINER: ClassVTable = ClassVTable {
        overrides: Some(&DataTemplateSelectorOverrides {
            select_template_core: Some(|s, item, _| choose(s, item)),
            select_template_for_item_core: None,
        }),
        ..BY_ITEM
    };
    DataTemplateSelector::create_derived(
        TypeIndex(TYPE_DATATEMPLATESELECTOR),
        if container_only {
            &BY_CONTAINER
        } else {
            &BY_ITEM
        },
        Some(Rc::new([even, odd])),
    )
}

fn assert_pool(template: &Object, n: u32, height: Option<f64>) {
    let pool = RecyclePool::get_pool_instance(template).expect("template pool");
    for _ in 0..n {
        let item = RecyclePool::try_get_element(&pool, "", None)
            .expect("pool")
            .expect("recycled");
        if let Some(height) = height {
            assert_eq!(
                item.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT)),
                Value::F64(height)
            );
        }
    }
    assert!(
        RecyclePool::try_get_element(&pool, "", None)
            .expect("pool")
            .is_none()
    );
}

#[test]
fn validate_data_template_as_item_template() {
    let window = Window::new(400.0, 400.0);
    let template = load(BOUND);
    let view = repeater(
        &collection((0..10).map(string)),
        Some(&template),
        &StackLayout::create(),
    );
    window.mount(&scroll_host(&view));
    assert_text(&view);
    ItemsRepeater::set_items_source(&view, Value::Null).expect("clear");
    window.idle();
    assert_pool(&template, 10, None);
}

#[test]
fn validate_data_template_selector_as_item_template() {
    let window = Window::new(400.0, 400.0);
    let even = load(
        "<DataTemplate  xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
        <TextBlock Text='{Binding}' Height='40' />
    </DataTemplate>",
    );
    let odd = load(
        "<DataTemplate  xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
        <TextBlock Text='{Binding}' Height='30' />
    </DataTemplate>",
    );
    let template = selector(even.clone(), odd.clone(), false);
    let view = repeater(&numbers(10), Some(&template), &StackLayout::create());
    window.mount(&scroll_host(&view));
    assert_text(&view);
    for i in 0..10 {
        assert_eq!(
            element(&view, i).get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT)),
            Value::F64(if i % 2 == 0 { 40.0 } else { 30.0 })
        );
    }
    ItemsRepeater::set_items_source(&view, Value::Null).expect("clear");
    window.idle();
    assert_pool(&odd, 5, Some(30.0));
    assert_pool(&even, 5, Some(40.0));
}

#[test]
fn verify_select_template_layout_fallback() {
    let window = Window::new(400.0, 400.0);
    let template = selector(
        load(
            "<DataTemplate  xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
            <TextBlock Text='{Binding}' Height='30' />
        </DataTemplate>",
        ),
        load(
            "<DataTemplate  xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
            <TextBlock Text='static' Height='30' />
        </DataTemplate>",
        ),
        true,
    );
    let view = repeater(&numbers(10), Some(&template), &StackLayout::create());
    window.mount(&scroll_host(&view));
    assert_eq!(count(&view), 10);
    assert_binding(&view);
}

fn assert_switch(layout: &Object) {
    let window = Window::new(400.0, 400.0);
    let view = repeater(&collection((0..10).map(string)), Some(&load(BOUND)), layout);
    window.mount(&scroll_host(&view));
    assert_text(&view);
    let second = load(
        "<DataTemplate  xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
        <Button Content='{Binding}' />
    </DataTemplate>",
    );
    ItemsRepeater::set_item_template(&view, Some(&second)).expect("switch");
    window.idle();
    assert_eq!(count(&view), 20);
    assert_buttons(&view, string);
}

#[test]
fn validate_template_switching_refreshes_elements_virtualizing_layout() {
    assert_switch(&StackLayout::create());
}

#[test]
fn validate_template_switching_refreshes_elements_non_virtualizing_layout() {
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT),
        base: Some(NonVirtualizingLayout::class_vtable()),
        overrides: Some(&NonVirtualizingLayoutOverrides {
            measure_override: Some(|_, context, available| {
                let mut size = SizeF::default();
                for child in NonVirtualizingLayoutContext::children(context) {
                    UIElement::measure(&child, available);
                    let desired = UIElement::desired_size(&child);
                    size.width = size.width.max(desired.width);
                    size.height += desired.height;
                }
                size
            }),
            arrange_override: Some(|_, context, size| {
                let mut y = 0.0;
                for child in NonVirtualizingLayoutContext::children(context) {
                    let height = UIElement::desired_size(&child).height;
                    UIElement::arrange(
                        &child,
                        RectF {
                            x: 0.0,
                            y,
                            width: size.width,
                            height,
                        },
                    );
                    y += height;
                }
                size
            }),
            ..NonVirtualizingLayoutOverrides::NONE
        }),
        ..ClassVTable::EMPTY
    };
    assert_switch(&NonVirtualizingLayout::create_derived(
        TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT),
        &VTABLE,
        None,
    ));
}

fn append(parent: &Object, child: &Object) {
    UIElementCollection::append(
        &Panel::children(parent).expect("children"),
        Value::Object(child.clone()),
    )
    .expect("append");
}

fn size(object: &Object, width: f64, height: f64) {
    set(object, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(object, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
}

fn children(view: &Object) -> Vec<Object> {
    let children = ItemsRepeater::children(view).expect("children");
    (0..UIElementCollection::size(&children))
        .map(|i| {
            let Value::Object(item) = UIElementCollection::get_at(&children, i).expect("child")
            else {
                panic!("element")
            };
            item
        })
        .collect()
}

#[test]
fn validate_recycled_element_owner_affinity() {
    let window = Window::new(400.0, 400.0);
    let pool = RecyclePool::create();
    let template = load(BOUND);
    let layout = StackLayout::create();
    let data = numbers(10);
    let stack = StackPanel::create();
    let views = [0, 1].map(|_| {
        let view = repeater(&data, Some(&factory(&template, &pool)), &layout);
        append(&stack, &view);
        view
    });
    window.mount(&scroll_host(&stack));
    for view in &views {
        assert_eq!(count(view), 10);
    }
    ItemCollection::clear(&data);
    window.idle();
    for _ in 0..10 {
        for view in &views {
            let item = RecyclePool::try_get_element(&pool, "key", Some(view))
                .expect("pool")
                .expect("item");
            assert!(item.parent().expect("parent").ptr_eq(view));
        }
    }
}

// Given_ItemsRepeater

const GRID_ITEM: &str = r#"<DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
<Border Height="40"
Margin="4"
Background="LightSteelBlue"
CornerRadius="8">
<TextBlock HorizontalAlignment="Center"
   VerticalAlignment="Center"
   Text="{Binding}" />
</Border>
</DataTemplate>"#;

fn assert_two_repeaters(shared: bool) {
    let window = Window::new(300.0, 300.0);
    let grid = Grid::create();
    size(&grid, 300.0, 300.0);
    let stack = StackPanel::create();
    append(&grid, &stack);
    let label = TextBlock::create();
    TextBlock::set_text(&label, string("If you can read this, the page rendered.")).expect("label");
    append(&stack, &label);
    let first = load(GRID_ITEM);
    let second = if shared {
        first.clone()
    } else {
        load(GRID_ITEM)
    };
    let views = [("A", first), ("B", second)].map(|(prefix, template)| {
        let layout = UniformGridLayout::create();
        UniformGridLayout::set_min_item_width(&layout, 80.0).expect("width");
        UniformGridLayout::set_min_column_spacing(&layout, 8.0).expect("columns");
        UniformGridLayout::set_min_row_spacing(&layout, 8.0).expect("rows");
        let data = collection((1..=3).map(|i| string(format!("{prefix}{i}"))));
        let view = repeater(&data, Some(&template), &layout);
        append(&stack, &view);
        view
    });
    window.mount(&grid);
    for (view, prefix) in views.iter().zip(["A", "B"]) {
        assert!(UIElement::render_size(view).height > 0.0);
        for i in 0..3 {
            let item = element(view, i);
            assert_eq!(
                item.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)),
                string(format!("{prefix}{}", i + 1))
            );
            assert!(item.parent().expect("parent").ptr_eq(view));
        }
    }
    let second = children(&views[1]);
    assert!(
        children(&views[0])
            .iter()
            .all(|a| second.iter().all(|b| !a.ptr_eq(b)))
    );
}

#[test]
fn when_two_uniform_grid_layout_repeaters_share_item_template_then_layout_settles() {
    assert_two_repeaters(true);
}

#[test]
fn when_two_uniform_grid_layout_repeaters_use_distinct_item_templates_then_layout_settles() {
    assert_two_repeaters(false);
}

use uno_binding::{
    BindableObject, BindingSource, ExternalObjectReference, PropertyChangeFn, SourceError,
};

struct ItemsHolder(Value);

impl BindableObject for ItemsHolder {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok((name == "Items").then(|| self.0.clone()))
    }
    fn set(&self, _: &str, _: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }
    fn subscribe(&self, _: &str, _: PropertyChangeFn, _: *mut std::ffi::c_void) -> u64 {
        0
    }
    fn unsubscribe(&self, _: &str, _: u64) {}
}

fn holder(items: Value) -> Value {
    let source: Rc<dyn BindableObject> = Rc::new(ItemsHolder(items));
    let wrapped = ExternalObjectReference::wrap(source);
    assert!(matches!(
        BindingSource::from_object(&wrapped),
        BindingSource::Bindable(_)
    ));
    Value::Object(wrapped)
}

#[test]
fn when_bound_items_source_goes_null_after_unload_and_reload_then_does_not_throw() {
    let window = Window::new(200.0, 300.0);
    let template = load(
        r#"<DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
<Border Width="120"
Height="40"
Background="SkyBlue">
<TextBlock Text="{Binding}" />
</Border>
</DataTemplate>"#,
    );
    let view = ItemsRepeater::create();
    ItemsRepeater::set_layout(&view, Some(&StackLayout::create())).expect("layout");
    ItemsRepeater::set_item_template(&view, Some(&template)).expect("template");
    uno_binding::set_binding(
        &view,
        PropertyIndex(uno_meta::tables::PROP_ITEMSREPEATER_ITEMSSOURCE),
        &uno_binding::Binding::with_path("Items"),
    );
    let root = Border::create();
    size(&root, 200.0, 300.0);
    set(
        &root,
        PROP_FRAMEWORKELEMENT_DATACONTEXT,
        holder(Value::Object(numbered(5))),
    );
    Border::set_child(&root, Some(&view)).expect("child");
    window.mount(&root);
    assert!(uno_element::is_live(&view));
    assert!(ItemsRepeater::items_source_view(&view).is_some());
    Border::set_child(&root, Some(&TextBlock::create())).expect("unload");
    window.idle();
    assert!(!uno_element::is_live(&view));
    Border::set_child(&root, Some(&view)).expect("reload");
    window.idle();
    assert!(uno_element::is_live(&view));
    set(
        &root,
        PROP_FRAMEWORKELEMENT_DATACONTEXT,
        holder(Value::Null),
    );
    window.idle();
    set(&root, PROP_FRAMEWORKELEMENT_DATACONTEXT, Value::Null);
    window.idle();
    assert!(ItemsRepeater::items_source_view(&view).is_none());
}

// RepeaterTests

use std::cell::Cell;
use uno_element::scrolling::ScrollViewerViewChangedEventArgs;
use uno_props::namescope;

fn scroll(
    window: &Window,
    viewer: &Object,
    horizontal: bool,
    offset: f64,
    disable_animation: bool,
) {
    thread_local! {static DONE: Cell<bool> = const {Cell::new(false)};}
    extern "C" fn changed(
        _: *mut std::ffi::c_void,
        _: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(event) = args.payload::<ScrollViewerViewChangedEventArgs>()
            && !event.is_intermediate
        {
            DONE.set(true);
        }
    }
    DONE.set(false);
    let token = UIElement::add_handler(
        viewer,
        ScrollViewer::VIEW_CHANGED,
        changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    ScrollViewer::change_view_with_animation(
        viewer,
        horizontal.then_some(offset),
        (!horizontal).then_some(offset),
        None,
        disable_animation,
    )
    .expect("ChangeView");
    for _ in 0..20 {
        if DONE.get() {
            break;
        }
        window.frame();
    }
    window.idle();
    UIElement::remove_handler(viewer, token);
    assert!(DONE.get(), "final ViewChanged at {offset}");
}

fn nested(window: &Window, xaml: &str, name: &str, n: i32) -> (Object, Object) {
    // Provide a line box for unstyled text in the fontless host, plus a presenter
    // for ScrollViewers created inside a group template.
    let styles = uno_xaml::loader::load_dictionary_from_string(r#"
        <ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <Style TargetType="TextBlock"><Setter Property="MinHeight" Value="20"/></Style>
            <Style TargetType="ScrollViewer">
                <Setter Property="Template"><Setter.Value>
                    <ControlTemplate TargetType="ScrollViewer">
                        <Border x:Name="Root"><Grid><ScrollContentPresenter x:Name="ScrollContentPresenter"/></Grid></Border>
                    </ControlTemplate>
                </Setter.Value></Setter>
            </Style>
        </ResourceDictionary>"#,None).expect("host styles");
    uno_styling::Application::set_resources(&styles).expect("resources");
    let host = load(xaml);
    let viewer = namescope::find_name(&host, "scrollviewer").expect("scrollviewer");
    apply_presenter(&viewer);
    window.mount(&host);
    let view = namescope::find_name(&host, name).expect("root repeater");
    let source = collection((0..100).map(|_| Value::Object(numbers(n))));
    ItemsRepeater::set_items_source(&view, Value::Object(source)).expect("groups");
    window.idle();
    (view, viewer)
}

#[test]
fn nested_repeater_with_data_template_scenario() {
    let window = Window::new(400.0, 600.0);
    let (_, viewer) = nested(
        &window,
        r#"<controls:ItemsRepeaterScrollHost Width='400' Height='600'
                        xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
                        xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
                        xmlns:controls='using:Microsoft.UI.Xaml.Controls'>
                    <controls:ItemsRepeaterScrollHost.Resources>
                        <DataTemplate x:Key='ItemTemplate' >
                            <TextBlock Text='{Binding}' />
                        </DataTemplate>
                        <DataTemplate x:Key='GroupTemplate'>
                            <StackPanel>
                                <TextBlock Text='{Binding}' />
                                <controls:ItemsRepeater ItemTemplate='{StaticResource ItemTemplate}' ItemsSource='{Binding}' VerticalCacheLength='0'/>
                            </StackPanel>
                        </DataTemplate>
                    </controls:ItemsRepeaterScrollHost.Resources>
                    <ScrollViewer x:Name='scrollviewer'>
                        <controls:ItemsRepeater x:Name='rootRepeater' ItemTemplate='{StaticResource GroupTemplate}' VerticalCacheLength='0' />
                    </ScrollViewer>
                </controls:ItemsRepeaterScrollHost>"#,
        "rootRepeater",
        5,
    );
    // The animated branch returns immediately on RS5 and later.
    for i in 1..10 {
        let offset = f64::from(i * 200);
        scroll(&window, &viewer, false, offset, true);
        assert_eq!(ScrollViewer::vertical_offset(&viewer), offset);
    }
}

#[test]
fn verify_corrections_in_non_scrollable_direction() {
    let window = Window::new(400.0, 600.0);
    let (_, viewer) = nested(
        &window,
        r#"<controls:ItemsRepeaterScrollHost Width='400' Height='600'
                     xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
                     xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
                     xmlns:controls='using:Microsoft.UI.Xaml.Controls'>
                    <ScrollViewer Width='400' Height='400' x:Name='scrollviewer'>
                        <controls:ItemsRepeater x:Name='repeater'>
                            <DataTemplate>
                                <StackPanel>
                                    <controls:ItemsRepeater ItemsSource='{Binding}'>
                                        <controls:ItemsRepeater.Layout>
                                            <controls:StackLayout Orientation='Horizontal' />
                                        </controls:ItemsRepeater.Layout>
                                    </controls:ItemsRepeater>
                                </StackPanel>
                            </DataTemplate>
                        </controls:ItemsRepeater>
                    </ScrollViewer>
                </controls:ItemsRepeaterScrollHost>"#,
        "repeater",
        4,
    );
    for i in 1..5 {
        scroll(&window, &viewer, false, f64::from(i * 200), false);
        assert!(!ScrollViewer::is_in_manipulation(&viewer));
    }
}

#[test]
fn verify_store_scenario_cache() {
    let window = Window::new(400.0, 200.0);
    let (view, _) = nested(
        &window,
        r#" <controls:ItemsRepeaterScrollHost Width='400' Height='200'
                        xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
                        xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
                        xmlns:controls='using:Microsoft.UI.Xaml.Controls'>
                        <controls:ItemsRepeaterScrollHost.Resources>
                            <DataTemplate x:Key='ItemTemplate' >
                                <TextBlock Text='{Binding}' Height='100' Width='100'/>
                            </DataTemplate>
                            <DataTemplate x:Key='GroupTemplate'>
                                <StackPanel>
                                    <TextBlock Text='{Binding}' />
                                    <controls:ItemsRepeaterScrollHost>
                                        <ScrollViewer HorizontalScrollMode='Enabled' VerticalScrollMode='Disabled' HorizontalScrollBarVisibility='Auto' VerticalScrollBarVisibility='Hidden'>
                                            <controls:ItemsRepeater ItemTemplate='{StaticResource ItemTemplate}' ItemsSource='{Binding}'>
                                                <controls:ItemsRepeater.Layout>
                                                    <controls:StackLayout Orientation='Horizontal' />
                                                </controls:ItemsRepeater.Layout>
                                            </controls:ItemsRepeater>
                                        </ScrollViewer>
                                    </controls:ItemsRepeaterScrollHost>
                                </StackPanel>
                            </DataTemplate>
                        </controls:ItemsRepeaterScrollHost.Resources>
                        <ScrollViewer x:Name='scrollviewer'>
                            <controls:ItemsRepeater x:Name='rootRepeater' ItemTemplate='{StaticResource GroupTemplate}'/>
                        </ScrollViewer>
                    </controls:ItemsRepeaterScrollHost>"#,
        "rootRepeater",
        4,
    );
    let group = element(&view, 2);
    assert_eq!(
        group.type_index(),
        TypeIndex(uno_meta::tables::TYPE_STACKPANEL)
    );
    let Value::Object(host) =
        UIElementCollection::get_at(&Panel::children(&group).expect("children"), 1).expect("host")
    else {
        panic!("inner host")
    };
    let viewer = ItemsRepeaterScrollHost::scroll_viewer(&host).expect("inner viewer");
    let Value::Object(inner) = ContentControl::content(&viewer) else {
        panic!("inner repeater")
    };
    assert!(ItemsRepeater::try_get_element(&inner, 0).is_some());
}

// ViewManagerTests. Keep event order and old indices as delivered during layout.
use std::cell::RefCell;
use uno_element::repeater::{
    ItemsRepeaterElementClearingEventArgs as Clearing,
    ItemsRepeaterElementIndexChangedEventArgs as Changed,
    ItemsRepeaterElementPreparedEventArgs as Prepared, ItemsSourceViewOverrides,
    NotifyCollectionChangedArgs as Change,
};
use uno_meta::tables::{
    EVENT_ITEMSREPEATER_ELEMENTCLEARING, EVENT_ITEMSREPEATER_ELEMENTINDEXCHANGED,
    EVENT_ITEMSREPEATER_ELEMENTPREPARED, PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH,
    PROP_ITEMSREPEATER_VERTICALCACHELENGTH, TYPE_ITEMSSOURCEVIEW,
};
use uno_props::EventIndex;

#[derive(Default, Debug)]
struct Events {
    prepared: Vec<i32>,
    cleared: Vec<i32>,
    changed: Vec<(i32, i32)>,
}
thread_local! {static EVENTS: RefCell<Events> = RefCell::default();}

fn events() -> Events {
    EVENTS.take()
}

fn record(view: &Object) {
    extern "C" fn prepared(
        _: *mut std::ffi::c_void,
        _: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        let args = args.payload::<Object>().expect("prepared");
        EVENTS.with_borrow_mut(|e| e.prepared.push(Prepared::index(args)));
    }
    extern "C" fn clearing(
        _: *mut std::ffi::c_void,
        sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        let view = uno_base::Weak::from_ref(sender).upgrade().expect("view");
        let item = Clearing::element(args.payload::<Object>().expect("clearing")).expect("item");
        EVENTS.with_borrow_mut(|e| {
            e.cleared
                .push(ItemsRepeater::get_element_index(&view, &item))
        });
    }
    extern "C" fn changed(
        _: *mut std::ffi::c_void,
        _: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        let args = args.payload::<Object>().expect("index");
        EVENTS.with_borrow_mut(|e| {
            e.changed
                .push((Changed::old_index(args), Changed::new_index(args)))
        });
    }
    events();
    UIElement::add_handler(
        view,
        EventIndex(EVENT_ITEMSREPEATER_ELEMENTPREPARED),
        prepared,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        view,
        EventIndex(EVENT_ITEMSREPEATER_ELEMENTCLEARING),
        clearing,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        view,
        EventIndex(EVENT_ITEMSREPEATER_ELEMENTINDEXCHANGED),
        changed,
        std::ptr::null_mut(),
        None,
        false,
    );
}

// CustomItemsSource emits a single range notification, including for multi-item changes.
struct Source {
    data: RefCell<Vec<i32>>,
    reads: Cell<usize>,
    stable: bool,
}

impl Source {
    fn of(view: &DependencyObject) -> Rc<Self> {
        ItemsSourceView::ctx(view)
            .expect("source")
            .downcast::<Self>()
            .ok()
            .expect("source type")
    }
    fn new_view(n: i32, stable: bool) -> Object {
        static VTABLE: ClassVTable = ClassVTable {
            type_index: TypeIndex(TYPE_ITEMSSOURCEVIEW),
            base: Some(ItemsSourceView::class_vtable()),
            overrides: Some(&ItemsSourceViewOverrides {
                get_size_core: Some(|v| Source::of(v).data.borrow().len() as i32),
                get_at_core: Some(|v, i| {
                    let source = Source::of(v);
                    source.reads.set(source.reads.get() + 1);
                    Value::I32(source.data.borrow()[i as usize])
                }),
                has_key_index_mapping_core: Some(|v| Source::of(v).stable),
                key_from_index_core: Some(|v, i| {
                    Source::of(v).data.borrow()[i as usize].to_string()
                }),
                index_from_key_core: Some(|v, key| {
                    Source::of(v)
                        .data
                        .borrow()
                        .iter()
                        .position(|i| i.to_string() == key)
                        .map_or(-1, |i| i as i32)
                }),
                index_of_core: Some(|v, item| {
                    Source::of(v)
                        .data
                        .borrow()
                        .iter()
                        .position(|i| Value::I32(*i) == *item)
                        .map_or(-1, |i| i as i32)
                }),
            }),
            ..ClassVTable::EMPTY
        };
        ItemsSourceView::create_derived(
            TypeIndex(TYPE_ITEMSSOURCEVIEW),
            &VTABLE,
            Some(Rc::new(Self {
                data: RefCell::new((0..n).collect()),
                reads: Cell::new(0),
                stable,
            })),
        )
    }
}

fn cache(view: &Object, length: f64) {
    set(
        view,
        PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH,
        Value::F64(length),
    );
    set(
        view,
        PROP_ITEMSREPEATER_VERTICALCACHELENGTH,
        Value::F64(length),
    );
}

fn setup(window: &Window, source: &Object, layout: &Object, template: &Object) -> (Object, Object) {
    let view = repeater(source, Some(template), layout);
    cache(&view, 0.0);
    let host = scroll_host(&view);
    let viewer = ItemsRepeaterScrollHost::scroll_viewer(&host).expect("viewer");
    window.mount(&host);
    (view, viewer)
}

fn view_manager(window: &Window, source: &Object, body: &str) -> (Object, Object) {
    let template = load(&format!(
        "<DataTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'> {body}</DataTemplate>"
    ));
    setup(
        window,
        source,
        &StackLayout::create(),
        &factory(&template, &RecyclePool::create()),
    )
}

fn assert_index_events(stable: bool) {
    let window = Window::new(200.0, 200.0);
    let source = Source::new_view(10, stable);
    let (view, _) = view_manager(
        &window,
        &source,
        "<Button Content='{Binding}' Height='100' />",
    );
    record(&view);
    Source::of(&source).data.borrow_mut().insert(1, 2000);
    ItemsSourceView::on_items_source_changed(
        &source,
        &if stable {
            Change::RESET
        } else {
            Change::add(1, 1)
        },
    );
    window.idle();
    let mut inserted = events();
    inserted.changed.sort();
    assert_eq!(inserted.prepared, [1]);
    assert_eq!(
        inserted.changed,
        if stable {
            vec![(1, 2)]
        } else {
            vec![(1, 2), (2, 3)]
        }
    );
    assert_eq!(inserted.cleared, [if stable { 2 } else { 3 }]);
    Source::of(&source).data.borrow_mut().remove(0);
    ItemsSourceView::on_items_source_changed(
        &source,
        &if stable {
            Change::RESET
        } else {
            Change::remove(0, 1)
        },
    );
    window.idle();
    let mut removed = events();
    removed.changed.sort();
    assert_eq!(removed.cleared, [0]);
    assert_eq!(removed.changed, [(1, 0), (2, 1)]);
    assert_eq!(removed.prepared, if stable { vec![2] } else { vec![] });
}

#[test]
fn validate_element_events() {
    assert_index_events(false);
}

#[test]
fn validate_element_index_changed_event_on_stable_reset() {
    assert_index_events(true);
}

#[test]
fn validate_element_clearing_order_from_flow_layout() {
    extern "C" fn resize(
        _: *mut std::ffi::c_void,
        _: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        let item = Prepared::element(args.payload::<Object>().expect("prepared")).expect("item");
        set(&item, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(20.0));
    }
    let window = Window::new(200.0, 200.0);
    let (view, viewer) = view_manager(
        &window,
        &numbers(15),
        "<Button Content='{Binding}' Height='100' />",
    );
    ItemsRepeater::set_layout(&view, None).expect("null layout");
    window.idle();
    ItemsRepeater::set_layout(&view, Some(&StackLayout::create())).expect("layout");
    UIElement::add_handler(
        &view,
        EventIndex(EVENT_ITEMSREPEATER_ELEMENTPREPARED),
        resize,
        std::ptr::null_mut(),
        None,
        false,
    );
    window.idle();
    record(&view);
    scroll(&window, &viewer, false, 100.0, true);
    assert!(events().cleared.starts_with(&[0, 1, 2, 3]));
    scroll(&window, &viewer, false, 0.0, true);
    assert!(events().cleared.starts_with(&[14, 13, 12, 11]));
}

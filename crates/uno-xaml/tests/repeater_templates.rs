//! XamlReader-built templates driving ItemsRepeater under a headless dispatcher (XAML-06).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewManagerTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RecyclePoolTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RepeaterTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/FlowLayoutCollectionChangeTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/FlowLayoutTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LayoutTests.mux.cs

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

// FlowLayoutCollectionChangeTests

use uno_element::repeater::{FlowLayout, NotifyCollectionChangedAction};

fn data_template(body: &str) -> Object {
    load(&format!(
        "<DataTemplate
                            xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'>
                           {body}
                        </DataTemplate>"
    ))
}

struct Fixture {
    window: Window,
    source: Object,
    view: Object,
    viewer: Object,
}

impl Fixture {
    fn new(n: i32, stable: bool, layout: &Object, template: &Object) -> Self {
        let window = Window::new(200.0, 200.0);
        let source = Source::new_view(n, stable);
        let (view, viewer) = setup(&window, &source, layout, template);
        let result = Self {
            window,
            source,
            view,
            viewer,
        };
        if n > 0 {
            assert!(result.verify() > 0);
        }
        result
    }

    fn stack(n: i32) -> Self {
        Self::new(n, false, &StackLayout::create(), &text_factory())
    }

    fn verify(&self) -> usize {
        let data = Source::of(&self.source);
        let mut realized = 0;
        for (index, value) in data.data.borrow().iter().enumerate() {
            if let Some(item) = ItemsRepeater::try_get_element(&self.view, index as i32) {
                assert_eq!(item.type_index(), TypeIndex(TYPE_TEXTBLOCK));
                assert_eq!(TextBlock::text(&item), string(value), "index {index}");
                realized += 1;
            }
        }
        realized
    }

    fn notify(&self, args: Change) {
        ItemsSourceView::on_items_source_changed(&self.source, &args);
    }

    fn apply(&self, args: Change) -> usize {
        let source = Source::of(&self.source);
        let mut data = source.data.borrow_mut();
        let new = args.new_starting_index as usize;
        let old = args.old_starting_index as usize;
        let end = old + args.old_items_count as usize;
        match args.action {
            NotifyCollectionChangedAction::Add => {
                data.splice(new..new, 1000..1000 + args.new_items_count);
            }
            NotifyCollectionChangedAction::Remove => {
                data.drain(old..end);
            }
            NotifyCollectionChangedAction::Replace => {
                data.splice(old..end, 10000..10000 + args.new_items_count);
            }
            NotifyCollectionChangedAction::Move => {
                let moved: Vec<_> = data.drain(old..end).collect();
                data.splice(new..new, moved);
            }
            NotifyCollectionChangedAction::Reset => {}
        }
        drop(data);
        self.notify(args);
        self.window.idle();
        self.verify()
    }
}

fn text_factory() -> Object {
    factory(
        &data_template("<TextBlock Text='{Binding}' Height='100' />"),
        &RecyclePool::create(),
    )
}

#[test]
fn validate_inserts() {
    let f = Fixture::stack(10);
    for index in [4, 0, 10] {
        assert!(f.apply(Change::add(index, 3)) > 0);
    }
}

#[test]
fn can_remove_items_starting_in_realized_range() {
    let f = Fixture::stack(10);
    assert_eq!(f.verify(), 3);
    assert_eq!(f.apply(Change::remove(1, 3)), 3);
    assert_eq!(f.apply(Change::remove(1, 6)), 1);
}

#[test]
fn can_remove_and_insert_items_in_realized_range() {
    let f = Fixture::stack(3);
    assert_eq!(f.verify(), 3);
    assert_eq!(f.apply(Change::remove(1, 1)), 2);
    assert_eq!(f.apply(Change::add(1, 5)), 3);
}

#[test]
fn can_remove_items_after_realized_range() {
    let f = Fixture::stack(10);
    assert_eq!(f.verify(), 3);
    assert_eq!(f.apply(Change::remove(8, 2)), 3);
}

#[test]
fn can_remove_items_starting_before_realized_range_async() {
    let f = Fixture::stack(20);
    scroll(&f.window, &f.viewer, false, 600.0, true);
    assert_eq!(f.apply(Change::remove(0, 2)), 4);
    assert_eq!(f.apply(Change::remove(0, 5)), 3);
    f.apply(Change::add(0, 10));
    f.apply(Change::add(19, 10));
    assert!(f.apply(Change::remove(5, 20)) >= 2);
}

fn assert_one_replacement() {
    let log = events();
    assert_eq!(log.prepared.len(), 1);
    assert_eq!(log.cleared.len(), 1);
}

#[test]
fn can_replace_single_item() {
    let f = Fixture::stack(10);
    record(&f.view);
    scroll(&f.window, &f.viewer, false, 200.0, true);
    assert_eq!(f.verify(), 4);
    assert_eq!(f.apply(Change::replace(0, 1, 1)), 4);
    events();
    assert_eq!(f.apply(Change::replace(2, 1, 1)), 4);
    assert_one_replacement();
    assert_eq!(f.apply(Change::replace(8, 1, 1)), 4);
}

#[test]
fn can_move_item() {
    let f = Fixture::stack(10);
    scroll(&f.window, &f.viewer, false, 400.0, true);
    assert_eq!(f.verify(), 4);
    for (old, new) in [(0, 1), (3, 5), (7, 8)] {
        let change = Change {
            action: NotifyCollectionChangedAction::Move,
            old_starting_index: old,
            new_starting_index: new,
            old_items_count: 2,
            new_items_count: 2,
        };
        assert_eq!(f.apply(change), 4);
    }
}

#[test]
fn ensure_replace_of_anchor_does_not_reset_all_containers() {
    let f = Fixture::stack(10);
    assert_eq!(f.verify(), 3);
    record(&f.view);
    assert_eq!(f.apply(Change::replace(0, 1, 1)), 3);
    assert_one_replacement();
}

#[test]
fn validate_stable_resets() {
    let f = Fixture::new(3, true, &StackLayout::create(), &text_factory());
    let source = Source::of(&f.source);
    // Random(123) in CustomItemsSource.Reset produces [1, 0, 2] for three items.
    source.data.borrow_mut().swap(0, 1);
    source.reads.set(0);
    f.notify(Change::RESET);
    f.window.idle();
    assert_eq!(source.reads.get(), 0);
    assert_eq!(f.verify(), 3);
}

#[test]
fn regular_reset_retains_stack_layout_size_estimate() {
    let f = Fixture::stack(3);
    let source = Source::of(&f.source);
    // WinUI StackLayout.cpp:354-375 samples element zero only on a cold layout.
    assert_eq!(source.reads.get(), 4);
    // Random(123) in CustomItemsSource.Reset produces [1, 0, 2] for three items.
    source.data.borrow_mut().swap(0, 1);
    source.reads.set(0);
    f.notify(Change::RESET);
    f.window.idle();
    assert_eq!(source.reads.get(), 3);
    assert_eq!(f.verify(), 3);
}

#[test]
fn verify_element0_ownership_in_uniform_grid_layout() {
    let f = Fixture::new(0, false, &UniformGridLayout::create(), &text_factory());
    record(&f.view);
    let source = Source::of(&f.source);
    for i in 0..2 {
        source.data.borrow_mut().push(1000);
        f.notify(Change::add(i, 1));
    }
    f.window.idle();
    assert_eq!(f.verify(), 2);
    assert_eq!(f.apply(Change::replace(0, 1, 1)), 2);
    for i in [1, 0] {
        source.data.borrow_mut().remove(i);
        f.notify(Change::remove(i as i32, 1));
    }
    f.window.idle();
    assert_eq!(f.verify(), 0);
    let log = events();
    assert_eq!(log.prepared.len(), log.cleared.len());
}

#[test]
fn validate_clear() {
    let f = Fixture::new(3, false, &FlowLayout::create(), &text_factory());
    Source::of(&f.source).data.borrow_mut().clear();
    assert_eq!(f.apply(Change::RESET), 0);
    assert!(ItemsRepeater::try_get_element(&f.view, 0).is_none());
}

// FlowLayoutTests. Orientation is the scrolling axis. Grid and Flow run lines across it.
use uno_element::repeater::FlowLayoutOverrides;
use uno_meta::tables::{
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
    PROP_STACKPANEL_ORIENTATION, TYPE_FLOWLAYOUT,
};

fn orient(viewer: &Object, horizontal: bool) {
    for (mode, bar, enabled) in [
        (
            PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
            PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
            horizontal,
        ),
        (
            PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
            PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
            !horizontal,
        ),
    ] {
        set(viewer, mode, Value::Enum(i64::from(enabled)));
        set(viewer, bar, Value::Enum(if enabled { 2 } else { 0 }));
    }
}

fn host(content: &Object, horizontal: bool) -> (Object, Object) {
    let host = scroll_host(content);
    let viewer = ItemsRepeaterScrollHost::scroll_viewer(&host).expect("viewer");
    orient(&viewer, horizontal);
    (host, viewer)
}

fn rect(horizontal: bool, minor: f32, major: f32, width: f32, height: f32) -> RectF {
    if horizontal {
        RectF {
            x: major,
            y: minor,
            width: height,
            height: width,
        }
    } else {
        RectF {
            x: minor,
            y: major,
            width,
            height,
        }
    }
}

fn major(view: &Object, horizontal: bool) -> f32 {
    let size = UIElement::desired_size(view);
    if horizontal { size.width } else { size.height }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Stack,
    Grid,
    Flow,
}

impl Kind {
    fn layout(self, horizontal: bool, item: f64, spacing: f64, across: f64) -> Object {
        let (row, column) = if horizontal {
            (across, spacing)
        } else {
            (spacing, across)
        };
        match self {
            Kind::Stack => {
                let layout = StackLayout::create();
                StackLayout::set_orientation(&layout, i64::from(horizontal)).expect("orientation");
                StackLayout::set_spacing(&layout, spacing).expect("spacing");
                layout
            }
            Kind::Grid => {
                let layout = UniformGridLayout::create();
                UniformGridLayout::set_orientation(&layout, i64::from(!horizontal))
                    .expect("orientation");
                UniformGridLayout::set_min_item_width(&layout, item).expect("width");
                UniformGridLayout::set_min_item_height(&layout, item).expect("height");
                UniformGridLayout::set_min_row_spacing(&layout, row).expect("row");
                UniformGridLayout::set_min_column_spacing(&layout, column).expect("column");
                layout
            }
            Kind::Flow => {
                let layout = FlowLayout::create();
                FlowLayout::set_orientation(&layout, i64::from(!horizontal)).expect("orientation");
                FlowLayout::set_min_row_spacing(&layout, row).expect("row");
                FlowLayout::set_min_column_spacing(&layout, column).expect("column");
                layout
            }
        }
    }
}

thread_local! {static EXTENT:Cell<Option<RectF>>=const {Cell::new(None)};}

fn estimation_flow(horizontal: bool) -> Object {
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_FLOWLAYOUT),
        base: Some(FlowLayout::class_vtable()),
        overrides: Some(&FlowLayoutOverrides {
            on_line_arranged: Some(|layout, start, n, size, ctx| {
                FlowLayout::on_line_arranged(layout, start, n, size, ctx);
                assert_eq!(start % 4, 0);
                assert_eq!(n, 4);
                assert_eq!(size, 90.0);
            }),
            get_extent: Some(|layout, available, ctx, first, i, a, last, j, b| {
                let base = FlowLayout::get_extent(layout, available, ctx, first, i, a, last, j, b);
                EXTENT.get().unwrap_or(base)
            }),
            ..FlowLayoutOverrides::NONE
        }),
        ..ClassVTable::EMPTY
    };
    let layout = FlowLayout::create_derived(TypeIndex(TYPE_FLOWLAYOUT), &VTABLE, None);
    FlowLayout::set_orientation(&layout, i64::from(!horizontal)).expect("orientation");
    if horizontal {
        FlowLayout::set_min_column_spacing(&layout, 10.0)
    } else {
        FlowLayout::set_min_row_spacing(&layout, 10.0)
    }
    .expect("spacing");
    layout
}

fn assert_estimations(kind: Kind, horizontal: bool) {
    let window = Window::new(400.0, 400.0);
    let layout = if kind == Kind::Flow {
        estimation_flow(horizontal)
    } else {
        kind.layout(horizontal, 90.0, 10.0, 0.0)
    };
    let template = data_template("<Button Content='{Binding}' Width='90' Height='90'/>");
    let view = repeater(
        &numbers(1000),
        Some(&factory(&template, &RecyclePool::create())),
        &layout,
    );
    cache(&view, 0.0);
    let (root, viewer) = host(&view, horizontal);
    window.mount(&root);
    let expected = if kind == Kind::Stack {
        99990.0
    } else {
        24990.0
    };
    assert_eq!(major(&view, horizontal), expected);
    for offset in [200.0, 20000.0] {
        scroll(&window, &viewer, horizontal, offset, true);
        assert_eq!(major(&view, horizontal), expected);
    }
    let realized: Vec<_> = (0..1000)
        .filter(|&i| {
            !(kind == Kind::Grid && i == 0) && ItemsRepeater::try_get_element(&view, i).is_some()
        })
        .collect();
    let range = if kind == Kind::Stack {
        199..205
    } else {
        799..817
    };
    assert_eq!(realized, range.collect::<Vec<_>>());
    if kind == Kind::Flow {
        EXTENT.set(Some(rect(horizontal, 0.0, 0.0, 400.0, 22500.0)));
    }
    scroll(&window, &viewer, horizontal, 10000.0, true);
    assert_eq!(
        major(&view, horizontal),
        if kind == Kind::Flow {
            22500.0
        } else {
            expected
        }
    );
}

#[test]
fn validate_estimations_stack_horizontal() {
    assert_estimations(Kind::Stack, true);
}

#[test]
fn validate_estimations_stack_vertical() {
    assert_estimations(Kind::Stack, false);
}

#[test]
fn validate_estimations_grid_horizontal() {
    assert_estimations(Kind::Grid, true);
}

#[test]
fn validate_estimations_grid_vertical() {
    assert_estimations(Kind::Grid, false);
}

#[test]
fn validate_estimations_flow_horizontal() {
    assert_estimations(Kind::Flow, true);
}

#[test]
fn validate_estimations_flow_vertical() {
    assert_estimations(Kind::Flow, false);
}

#[test]
fn validate_stack_layout_arrange_with_stretch() {
    let window = Window::new(1000.0, 400.0);
    let viewer = ScrollViewer::create();
    apply_presenter(&viewer);
    set(&viewer, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(1000.0));
    set(
        &viewer,
        PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
        Value::Enum(1),
    );
    let view = repeater(
        &numbers(10),
        Some(&data_template(
            "<TextBlock HorizontalAlignment='Stretch' Text='{Binding}' />",
        )),
        &StackLayout::create(),
    );
    ContentControl::set_content(&viewer, Value::Object(view.clone())).expect("content");
    window.mount(&viewer);
    assert_eq!(
        UIElement::layout_slot(&element(&view, 0))
            .expect("slot")
            .width,
        1000.0
    );
}

#[test]
fn validate_stack_layout_arrange_with_insertion() {
    let window = Window::new(800.0, 400.0);
    let source = numbers(3);
    let layout = Kind::Stack.layout(true, 0.0, 0.0, 0.0);
    let view = repeater(
        &source,
        Some(&data_template(
            "<TextBlock Width='64' Height='32' Text='{Binding}'/>",
        )),
        &layout,
    );
    let stack = StackPanel::create();
    append(&stack, &view);
    window.mount(&stack);
    for n in 3..=6 {
        if n > 3 {
            ItemCollection::insert_at(&source, (n - 4) as u32, Value::I32(n - 1)).expect("insert");
            window.idle();
        }
        for i in 0..n {
            assert_eq!(
                UIElement::layout_slot(&element(&view, i)),
                Some(rect(false, 64.0 * i as f32, 0.0, 64.0, 32.0))
            );
        }
    }
}

#[test]
fn validate_layout_sharing() {
    for horizontal in [false, true] {
        let window = Window::new(400.0, 400.0);
        let kinds = [Kind::Stack, Kind::Grid, Kind::Flow];
        let layouts = kinds.map(|kind| kind.layout(horizontal, 20.0, 0.0, 0.0));
        for a in 0..3 {
            let shared = factory(
                &data_template("<Button Content='{Binding}' Width='20' Height='20'/>"),
                &RecyclePool::create(),
            );
            let stack = StackPanel::create();
            set(
                &stack,
                PROP_STACKPANEL_ORIENTATION,
                Value::Enum(i64::from(horizontal)),
            );
            let views = [(a, 5), ((a + 1) % 3, 10)].map(|(j, n)| {
                let view = repeater(&numbers(n), Some(&shared), &layouts[j]);
                cache(&view, 0.0);
                append(&stack, &view);
                (view, kinds[j], n)
            });
            window.mount(&host(&stack, horizontal).0);
            for (view, kind, n) in views {
                let stacked = kind == Kind::Stack;
                for i in 0..n {
                    let pos = 20.0 * i as f32;
                    let expected = if stacked {
                        rect(horizontal, 0.0, pos, 400.0, 20.0)
                    } else {
                        rect(horizontal, pos, 0.0, 20.0, 20.0)
                    };
                    assert_eq!(UIElement::layout_slot(&element(&view, i)), Some(expected));
                }
                assert_eq!(
                    major(&view, horizontal),
                    if stacked { 20.0 * n as f32 } else { 20.0 }
                );
            }
        }
    }
}

fn mapped_factory(items: Vec<Object>) -> Object {
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_ELEMENTFACTORY),
        base: Some(ElementFactory::class_vtable()),
        overrides: Some(&ElementFactoryOverrides {
            get_element_core: Some(|factory, data, parent| {
                let index = index_of(parent, data);
                let items = ElementFactory::ctx(factory)
                    .expect("mapping")
                    .downcast::<Vec<Object>>()
                    .expect("mapped elements");
                Ok(Some(items[index as usize].clone()))
            }),
            recycle_element_core: Some(|_, _, _| Ok(())),
        }),
        ..ClassVTable::EMPTY
    };
    ElementFactory::create_derived(
        TypeIndex(TYPE_ELEMENTFACTORY),
        &VTABLE,
        Some(Rc::new(items)),
    )
}

fn control(side: f64) -> Object {
    let item = ContentControl::create();
    size(&item, side, side);
    item
}

#[test]
fn validate_layout_with_infinite_measure_size_in_non_virtualizing_direction() {
    for horizontal in [false, true] {
        let window = Window::new(600.0, 600.0);
        let template = mapped_factory((1..=4).map(|i| control(40.0 * f64::from(i))).collect());
        let view = repeater(&numbers(4), Some(&template), &StackLayout::create());
        let root = scroll_host(&view);
        let viewer = ItemsRepeaterScrollHost::scroll_viewer(&root).expect("viewer");
        set(
            &viewer,
            PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
            Value::Enum(1),
        );
        set(
            &viewer,
            PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
            Value::Enum(2),
        );
        size(&viewer, 600.0, 600.0);
        window.mount(&root);
        for (kind, minor, major) in [
            (Kind::Stack, 160.0, 430.0),
            (Kind::Grid, 190.0, 40.0),
            (Kind::Flow, 430.0, 160.0),
        ] {
            let layout = kind.layout(horizontal, 40.0, 10.0, 10.0);
            ItemsRepeater::set_layout(&view, Some(&layout)).expect("layout");
            window.idle();
            let bounds = rect(horizontal, 0.0, 0.0, minor, major);
            assert_eq!(
                UIElement::desired_size(&view),
                SizeF {
                    width: bounds.width,
                    height: bounds.height
                }
            );
        }
    }
}

#[test]
fn validate_intersection_with_realization_window() {
    for horizontal in [false, true] {
        let window = Window::new(200.0, 200.0);
        for kind in [Kind::Stack, Kind::Grid, Kind::Flow] {
            let mapping: Vec<_> = (0..4).map(|_| control(40.0)).collect();
            let template = mapped_factory(mapping.clone());
            let view = repeater(
                &numbered(4),
                Some(&template),
                &kind.layout(horizontal, 40.0, 10.0, 10.0),
            );
            cache(&view, 3.0);
            let stack = StackPanel::create();
            set(
                &stack,
                PROP_STACKPANEL_ORIENTATION,
                Value::Enum(i64::from(horizontal)),
            );
            let border = Border::create();
            size(&border, 300.0, 300.0);
            append(&stack, &border);
            append(&stack, &view);
            record(&view);
            window.mount(&host(&stack, horizontal).0);
            assert!(events().prepared.contains(&3));
            for (i, item) in mapping.iter().enumerate() {
                assert!(item.ptr_eq(&element(&view, i as i32)));
            }
        }
    }
}

#[test]
fn validate_grid_layout_with_same_orientation_as_scrolling() {
    fn assert_span() {
        let indices = events().prepared;
        if let (Some(first), Some(last)) = (indices.iter().min(), indices.iter().max()) {
            assert!(last - first < 10);
        }
    }
    let window = Window::new(400.0, 200.0);
    let template = data_template("<Button Content='{Binding}' Width='100' Height='100'/>");
    let grid = UniformGridLayout::create();
    UniformGridLayout::set_orientation(&grid, 0).expect("vertical");
    let view = repeater(
        &collection((1..=1000).map(Value::I32)),
        Some(&template),
        &grid,
    );
    cache(&view, 0.0);
    record(&view);
    let root = scroll_host(&view);
    let viewer = ItemsRepeaterScrollHost::scroll_viewer(&root).expect("viewer");
    set(&viewer, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(200.0));
    window.mount(&root);
    assert_span();
    for i in 1..=3 {
        scroll(&window, &viewer, false, f64::from(i * 80), true);
        assert_span();
    }
}

#[derive(Default)]
struct Calls {
    gets: Cell<usize>,
    recycles: Cell<usize>,
}

fn counting_factory(template: &Object) -> (Object, Rc<Calls>) {
    fn calls(factory: &DependencyObject) -> Rc<Calls> {
        RecyclingElementFactory::ctx(factory)
            .expect("calls")
            .downcast::<Calls>()
            .expect("counts")
    }
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_RECYCLINGELEMENTFACTORY),
        base: Some(RecyclingElementFactory::class_vtable()),
        overrides: Some(&ElementFactoryOverrides {
            get_element_core: Some(|factory, data, parent| {
                let item = RecyclingElementFactory::base_get_element_core(factory, data, parent)?;
                let state = calls(factory);
                state.gets.set(state.gets.get() + 1);
                Ok(item)
            }),
            recycle_element_core: Some(|factory, item, parent| {
                let state = calls(factory);
                state.recycles.set(state.recycles.get() + 1);
                RecyclingElementFactory::base_recycle_element_core(factory, item, parent)
            }),
        }),
        ..ClassVTable::EMPTY
    };
    let counts = Rc::new(Calls::default());
    let factory = RecyclingElementFactory::create_derived(
        TypeIndex(TYPE_RECYCLINGELEMENTFACTORY),
        &VTABLE,
        Some(counts.clone()),
    );
    RecyclingElementFactory::set_recycle_pool(&factory, Some(&RecyclePool::create()));
    RecyclingElementFactory::set_template(&factory, "key", template);
    (factory, counts)
}

#[test]
fn validate_sentinels_during_inserts() {
    let (template, calls) = counting_factory(&data_template(
        "<TextBlock Text='{Binding}' Height='100' />",
    ));
    let f = Fixture::new(10, false, &StackLayout::create(), &template);
    calls.gets.set(0);
    calls.recycles.set(0);
    assert!(f.apply(Change::add(1, 100)) > 0);
    assert!(calls.gets.get() < 6);
    assert!(calls.recycles.get() < 6);
}

#[test]
fn validate_make_anchor() {
    for horizontal in [false, true] {
        let window = Window::new(400.0, 400.0);
        // Unstyled buttons have no content presenter in the headless host.
        let styles = uno_xaml::loader::load_dictionary_from_string(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
            <Style TargetType="Button">
                <Setter Property="MinWidth" Value="64"/>
                <Setter Property="MinHeight" Value="32"/>
            </Style>
        </ResourceDictionary>"#, None).expect("button sizing");
        uno_styling::Application::set_resources(&styles).expect("resources");
        let (template, calls) = counting_factory(&data_template("<Button Content='{Binding}' />"));
        let view = repeater(
            &numbers(1000),
            Some(&template),
            &Kind::Flow.layout(horizontal, 0.0, 0.0, 0.0),
        );
        cache(&view, 0.0);
        window
            .root
            .set_root_visual(Some(host(&view, horizontal).0))
            .expect("host");
        uno_element::update_layout(&window.root).expect("layout");
        let realized = || {
            (0..1000)
                .filter(|&i| ItemsRepeater::try_get_element(&view, i).is_some())
                .count()
        };
        let before = realized();
        assert!(before < 1000);
        calls.gets.set(0);
        let anchor = ItemsRepeater::get_or_create_element(&view, 1).expect("visible");
        assert_eq!(ItemsRepeater::get_element_index(&view, &anchor), 1);
        assert_eq!(calls.gets.get(), 0);
        calls.recycles.set(0);
        let anchor = ItemsRepeater::get_or_create_element(&view, 900).expect("outside");
        assert_eq!(ItemsRepeater::get_element_index(&view, &anchor), 900);
        assert_eq!(calls.gets.get(), 1);
        uno_element::update_layout(&window.root).expect("anchor layout");
        assert!(element(&view, 900).ptr_eq(&anchor));
        assert_eq!(calls.recycles.get(), before);
        assert!((2..150).contains(&realized()));
        assert!(ItemsRepeater::get_or_create_element(&view, 1010).is_none());
    }
}

use uno_element::repeater::virtualizing_layout_context::{
    ELEMENT_REALIZATION_FORCE_CREATE, ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE,
};
use uno_element::repeater::{
    VirtualizingLayout, VirtualizingLayoutContext as Context, VirtualizingLayoutOverrides,
};
use uno_meta::tables::TYPE_VIRTUALIZINGLAYOUT;

#[test]
fn validate_mapping_and_auto_recycling() {
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
        base: Some(VirtualizingLayout::class_vtable()),
        overrides: Some(&VirtualizingLayoutOverrides {
            measure_override: Some(|layout, context, available| {
                let enabled = VirtualizingLayout::ctx(layout)
                    .expect("state")
                    .downcast::<Cell<bool>>()
                    .expect("flag");
                if enabled.get() {
                    let a = Context::get_or_create_element_at(context, 0).expect("item 0");
                    let same = Context::get_or_create_element_at_with_options(context, 0, 0)
                        .expect("lookup");
                    let flags = ELEMENT_REALIZATION_FORCE_CREATE
                        | ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE;
                    let b = Context::get_or_create_element_at_with_options(context, 1, flags)
                        .expect("first");
                    let c = Context::get_or_create_element_at_with_options(context, 1, flags)
                        .expect("second");
                    assert!(a.ptr_eq(&same));
                    assert!(!b.ptr_eq(&c));
                    for item in [a, b, c] {
                        UIElement::measure(&item, available);
                    }
                }
                SizeF {
                    width: 100.0,
                    height: 100.0,
                }
            }),
            ..VirtualizingLayoutOverrides::NONE
        }),
        ..ClassVTable::EMPTY
    };
    let enabled = Rc::new(Cell::new(true));
    let layout = VirtualizingLayout::create_derived(
        TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
        &VTABLE,
        Some(enabled.clone()),
    );
    let window = Window::new(400.0, 400.0);
    let (view, _) = setup(
        &window,
        &numbers(5),
        &layout,
        &data_template("<Button>Hello</Button>"),
    );
    assert!(ItemsRepeater::try_get_element(&view, 0).is_some());
    assert!(ItemsRepeater::try_get_element(&view, 1).is_some());
    enabled.set(false);
    UIElement::invalidate_measure(&view);
    window.idle();
    assert!(ItemsRepeater::try_get_element(&view, 0).is_none());
    assert!(ItemsRepeater::try_get_element(&view, 1).is_some());
}

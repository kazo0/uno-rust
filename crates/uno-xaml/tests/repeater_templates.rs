//! XamlReader-built templates driving ItemsRepeater under a headless dispatcher (XAML-06).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs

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

    fn idle(&self) {
        for _ in 0..100 {
            uno_element::update_layout(&self.root).expect("layout");
            self.queue.pump(0).expect("dispatcher");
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

fn scroll_host(content: &Object) -> Object {
    let viewer = ScrollViewer::create();
    // Supply the presenter normally provided by the theme.
    let template = load(
        r#"<ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="ScrollViewer">
        <Border x:Name="Root"><Grid><ScrollContentPresenter x:Name="ScrollContentPresenter"/></Grid></Border>
    </ControlTemplate>"#,
    );
    Control::set_template(&viewer, Some(&template)).expect("template");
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

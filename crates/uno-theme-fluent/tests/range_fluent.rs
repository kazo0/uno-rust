//! Range family under the real Fluent styles (CTRL-02): the ported Uno rows that load a
//! ProgressBar or Slider with its default template from the embedded corpus.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressBar/ProgressBar.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressBar.cs

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::range::ProgressBar;
use uno_element::scrolling::RangeBase;
use uno_element::{ContentRoot, Control, Grid, update_layout};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_STYLE, PROP_FRAMEWORKELEMENT_WIDTH};
use uno_props::{DependencyObject, Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_types::SizeF;

extern "C" fn noop(_: *mut c_void) {}

/// A live headless window with the Fluent theme merged into the application resources, as in
/// every WinUI 3 app's `App.xaml`.
struct Window {
    _queue: DispatcherQueue,
    root: Rc<ContentRoot>,
}

impl Window {
    fn new(width: f32, height: f32) -> Window {
        let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
        let resources = Application::resources();
        if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
            ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
        }
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let root = Rc::new(ContentRoot::new());
        root.set_size(SizeF { width, height });
        root.set_rasterization_scale(1.0);
        Window { _queue: queue, root }
    }

    /// `WindowContent = content`, then layout until idle.
    fn load(&self, content: &Strong<DependencyObject>) {
        self.root.set_root_visual(Some(content.clone())).expect("root visual");
        self.idle();
    }

    fn idle(&self) {
        for _ in 0..3 {
            update_layout(&self.root).expect("layout");
            self._queue.pump(0).expect("pump");
        }
    }
}

fn fluent_style(key: &str) -> Value {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    ResourceDictionary::lookup(&dictionary, &ResourceKey::string(key), Theme::Light, false)
        .unwrap_or_else(|| panic!("no {key}"))
}

fn f64_of(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("not a double: {other:?}"),
    }
}

/// Uno `When_DefaultProgressBarStyle_Then_Default_Template_Applies`: WinUI's keyed
/// `DefaultProgressBarStyle` is empty, so the implicit Fluent template still applies and a
/// half-full 200 px bar sizes its determinate indicator to 100 px.
#[test]
fn when_default_progress_bar_style_then_default_template_applies() {
    let window = Window::new(400.0, 400.0);
    let bar = ProgressBar::create();
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    RangeBase::set_maximum(&bar, 100.0).expect("Maximum");
    RangeBase::set_value(&bar, 50.0).expect("Value");
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), fluent_style("DefaultProgressBarStyle")).expect("Style");
    let host = Grid::create();
    uno_element::Panel::children(&host)
        .map(|children| uno_element::UIElementCollection::append(&children, Value::Object(bar.clone())))
        .expect("Children")
        .expect("append");
    window.load(&host);

    let indicator = Control::get_template_child(&bar, "DeterminateProgressBarIndicator").expect("indicator");
    assert!((f64_of(&indicator, PROP_FRAMEWORKELEMENT_WIDTH) - 100.0).abs() < 0.01);
}

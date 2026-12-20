//! Given_ElementTheme rows that run Fluent-styled controls built in code (G4, A11Y-02): Fluent
//! Button/CheckBox/NumberBox brushes and visual states re-resolve after a `RequestedTheme` or root
//! theme change.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (NotifyThemeChangedCore)
//!   winui@14364e6c src/dxaml/xcp/core/animation/VisualStateManager2.cpp (RefreshAllAppliedPropertySetters)
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentControl, ContentRoot, Control, update_layout};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_CONTENTPRESENTER_FOREGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_FRAMEWORKELEMENT_WIDTH,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_types::{Color, SizeF};

extern "C" fn noop(_: *mut c_void) {}

/// A live headless window with the Fluent theme merged into the application resources, as in
/// every WinUI 3 app's `App.xaml`. The application theme is Light (`UseApplicationLightTheme`).
struct Window {
    queue: DispatcherQueue,
    root: Rc<ContentRoot>,
}

impl Window {
    fn new() -> Window {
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
        root.set_size(SizeF { width: 800.0, height: 600.0 });
        root.set_rasterization_scale(1.0);
        Window { queue, root }
    }

    /// `WindowContent = content`, then `WaitForLoaded`/`WaitForIdle`.
    fn load(&self, content: &Strong<DependencyObject>) {
        self.root.set_root_visual(Some(content.clone())).expect("root visual");
        self.idle();
    }

    fn idle(&self) {
        for _ in 0..3 {
            update_layout(&self.root).expect("layout");
            self.queue.pump(0).expect("pump");
        }
    }
}

const DARK: i64 = 2;

fn set_requested_theme(element: &DependencyObject, theme: i64) {
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(theme)).expect("RequestedTheme");
}

fn sized(element: Strong<DependencyObject>, width: f64, height: f64) -> Strong<DependencyObject> {
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width)).expect("Width");
    element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(height)).expect("Height");
    element
}

fn add_child(panel: &DependencyObject, child: &Strong<DependencyObject>) {
    let children = uno_element::Panel::children(panel).expect("Children");
    uno_element::UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
}

/// `new Button { Content = text }`.
fn button(text: &str) -> Strong<DependencyObject> {
    let button = uno_element::Button::create();
    ContentControl::set_content(&button, Value::Str(text.into())).expect("Content");
    button
}

/// `button.FindVisualChildByName("ContentPresenter") as ContentPresenter`.
fn content_presenter(control: &DependencyObject) -> Strong<DependencyObject> {
    Control::get_template_child(control, "ContentPresenter").expect("Button should have a ContentPresenter template child")
}

/// `(element.<property> as SolidColorBrush)?.Color`.
fn brush_color(element: &DependencyObject, property: u32) -> Option<Color> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => uno_props::SolidColorBrush::color(&brush),
        _ => None,
    }
}

/// Uno `When_Theme_Changes_Button_Normal_Foreground_Updates`: a Fluent Button's Normal
/// ContentPresenter foreground follows its parent's RequestedTheme change.
#[test]
fn when_theme_changes_button_normal_foreground_updates() {
    let window = Window::new();
    let root = sized(uno_element::StackPanel::create(), 200.0, 200.0);
    let button = button("Test");
    add_child(&root, &button);
    window.load(&root);

    let presenter = content_presenter(&button);
    let default_fg = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND);
    set_requested_theme(&root, DARK);
    window.idle();
    let dark_fg = brush_color(&presenter, PROP_CONTENTPRESENTER_FOREGROUND);

    assert!(default_fg.is_some(), "Should have foreground in Default theme");
    assert!(dark_fg.is_some(), "Should have foreground in Dark theme");
    assert_ne!(default_fg, dark_fg, "Button normal foreground should change. Default={default_fg:?}, Dark={dark_fg:?}");
}

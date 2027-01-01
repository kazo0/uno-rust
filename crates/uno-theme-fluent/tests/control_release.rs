//! Controls under the real Fluent styles are released once they leave the tree and the app drops
//! them (CTRL-02), and a thread that ends while it still holds controls ends without an abort.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/VisualStateGroup.cpp
//!   (`OnBeginTransitionToState`/`OnCompleteTransitionToState`: the event arguments live for one
//!   raise only)
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp:667-740 (a Self or
//!     TemplatedParent source is held weakly, also by a binding on a keyframe or a Setter)

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_anim::time_manager::has_active_timelines;
use uno_base::{Strong, Weak, live_objects};
use uno_dispatch::DispatcherQueue;
use uno_element::activation::activate_type;
use uno_element::range::ProgressBar;
use uno_element::{ContentRoot, Grid, ItemCollection, ItemsControl, Panel, TextBlock, UIElementCollection, prepare_frame, update_layout};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::{PropertyIndex, type_by_name};
use uno_meta::tables::{
    PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN, PROP_COMBOBOX_ISDROPDOWNOPEN, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ORIENTEDVIRTUALIZINGPANEL_SCROLLOWNER,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_types::SizeF;

extern "C" fn noop(_: *mut c_void) {}

/// A live headless window with the Fluent theme merged into the application resources and an
/// empty Grid as its content.
struct Window {
    queue: DispatcherQueue,
    root: Rc<ContentRoot>,
    grid: Strong<DependencyObject>,
    frame: u64,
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
        let grid = Grid::create();
        root.set_root_visual(Some(grid.clone())).expect("root visual");
        Window { queue, root, grid, frame: 0 }
    }

    fn children(&self) -> Strong<DependencyObject> {
        Panel::children(&self.grid).expect("Children")
    }

    fn append(&self, element: &Strong<DependencyObject>) {
        UIElementCollection::append(&self.children(), Value::Object(element.clone())).expect("append");
    }

    fn layout(&self) {
        update_layout(&self.root).expect("layout");
    }

    /// Runs `count` 60 Hz frames.
    fn frames(&mut self, count: u32) {
        for _ in 0..count {
            self.frame += 1;
            let now_ns = self.frame * 16_666_667;
            self.queue.pump(now_ns).expect("pump");
            prepare_frame(&self.root, now_ns).expect("frame");
        }
    }
}

/// Activates `name`, which is relative to `Microsoft.UI.Xaml.Controls`, 200 px wide.
fn activate(name: &str) -> Strong<DependencyObject> {
    let full_name = format!("Microsoft.UI.Xaml.Controls.{name}");
    let ty = type_by_name(&full_name).unwrap_or_else(|| panic!("no type {full_name}"));
    let control = activate_type(ty).unwrap_or_else(|error| panic!("activate {name}: {error:?}"));
    control.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    control
}

/// Puts a new control in the window's Grid, runs one layout or `frames` frames, takes it out and
/// drops it; the weak reference is what is left after the window settled.
fn show_and_drop(window: &mut Window, frames: u32, create: &dyn Fn() -> Strong<DependencyObject>) -> Weak<DependencyObject> {
    let control = create();
    window.append(&control);
    window.layout();
    window.frames(frames);
    assert!(UIElementCollection::remove(&window.children(), &Value::Object(control.clone())), "removed");
    let weak = control.downgrade();
    drop(control);
    window.layout();
    window.frames(40);
    weak
}

/// Every type that has no visual states to enter, then every type that enters one, then the types
/// whose templates bind a keyframe or a Setter to the control, then the ones with a template Popup.
const RELEASED: [&str; 39] = [
    "Border", "Grid", "TextBlock", "Image", "ContentControl", "ItemsControl", "ItemsRepeater", "ScrollViewer",
    "ListBox", "ListView", "GridView", "FlipView", "ListViewItem", "Frame", "Page",
    "ProgressRing", "Slider", "Button", "Primitives.RepeatButton", "HyperlinkButton", "Primitives.ToggleButton",
    "CheckBox", "RadioButton", "ToggleSwitch", "PasswordBox", "NumberBox", "Primitives.ScrollBar", "TabView",
    "AppBarButton", "InfoBar", "ListBoxItem", "ComboBoxItem",
    "ProgressBar", "TextBox", "NavigationView", "CommandBar", "Expander",
    "ComboBox", "AutoSuggestBox",
];

fn indeterminate_progress_bar() -> Strong<DependencyObject> {
    let bar = activate("ProgressBar");
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    bar
}

#[test]
fn controls_are_released_after_they_leave_the_tree() {
    let mut window = Window::new();
    let mut kept = Vec::new();
    for frames in [0, 40] {
        for name in RELEASED {
            if show_and_drop(&mut window, frames, &|| activate(name)).upgrade().is_some() {
                kept.push(format!("{name} after {frames} frames"));
            }
        }
        if show_and_drop(&mut window, frames, &indeterminate_progress_bar).upgrade().is_some() {
            kept.push(format!("indeterminate ProgressBar after {frames} frames"));
        }
    }
    assert!(kept.is_empty(), "still alive: {kept:#?}");
}

fn text_block(text: &str) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    TextBlock::set_text(&block, Value::Str(text.into())).expect("Text");
    block
}

/// A control takes along what its templates made: the second one of a kind leaves no more objects
/// behind than the first one did. A template in the resources of an element captures the
/// dictionary that holds it, weakly as the saved parser stack of WinUI does
/// (`ObjectWriterRuntime::RemoveObjectReferencesFromStack`, ObjectWriterRuntime.cpp:793-813).
#[test]
fn a_control_leaves_no_template_and_no_dictionary_behind() {
    let mut window = Window::new();
    let mut kept = Vec::new();
    for name in RELEASED {
        show_and_drop(&mut window, 3, &|| activate(name));
        let first = live_objects();
        show_and_drop(&mut window, 3, &|| activate(name));
        if live_objects() != first {
            kept.push(format!("{name}: {first} -> {}", live_objects()));
        }
    }
    assert!(kept.is_empty(), "more objects: {kept:#?}");
}

/// A shown ListBox lets go of its item containers and of their content: the panel that hosts the
/// items holds its scroll owner weakly (`ScrollData.cpp:40-49`, `m_wrScrollOwner`). The owner
/// reaches the panel through its template, so a strong pointer back keeps the whole list.
#[test]
fn a_list_box_that_is_dropped_frees_its_items() {
    let mut window = Window::new();
    let list = activate("ListBox");
    let contents: Vec<_> = ["one", "two", "three"].map(text_block).into();
    for content in &contents {
        ItemCollection::append(&ItemsControl::items(&list), Value::Object(content.clone()));
    }
    window.append(&list);
    window.frames(3);
    let panel = ItemsControl::items_panel_root(&list).expect("the list is realized");
    let owner = PropertyIndex(PROP_ORIENTEDVIRTUALIZINGPANEL_SCROLLOWNER);
    assert!(matches!(panel.get_value(owner), Value::Object(_)), "ScrollOwner answers the scroll viewer");
    panel.set_value(owner, panel.get_value(owner)).expect("an app writes the same owner");
    let mut watched = vec![list.downgrade(), panel.downgrade()];
    for index in 0..3 {
        watched.push(ItemsControl::container_from_index(&list, index).expect("container").downgrade());
    }
    watched.extend(contents.iter().map(Strong::downgrade));

    assert!(UIElementCollection::remove(&window.children(), &Value::Object(list.clone())), "removed");
    drop((list, panel, contents));
    window.frames(40);
    let kept: Vec<_> = watched.iter().map(|object| object.upgrade().is_some()).collect();
    assert_eq!(kept, vec![false; 8], "list, panel, three containers, three contents");
}

/// A drop-down is placed against its control and does not keep it, also when the control goes while
/// the list is open.
#[test]
fn an_open_drop_down_goes_with_its_control() {
    let mut window = Window::new();
    for (name, open) in [
        ("ComboBox", PROP_COMBOBOX_ISDROPDOWNOPEN),
        ("AutoSuggestBox", PROP_AUTOSUGGESTBOX_ISSUGGESTIONLISTOPEN),
    ] {
        let control = activate(name);
        let content = text_block("one");
        ItemCollection::append(&ItemsControl::items(&control), Value::Object(content.clone()));
        window.append(&control);
        window.layout();
        control.set_value(PropertyIndex(open), Value::Bool(true)).expect("open");
        window.frames(3);
        assert!(content.parent().is_some(), "{name}: the list shows its item");
        let (weak, item) = (control.downgrade(), content.downgrade());
        assert!(UIElementCollection::remove(&window.children(), &Value::Object(control.clone())), "removed");
        drop((control, content));
        window.layout();
        window.frames(40);
        assert!(weak.upgrade().is_none(), "{name}");
        // The table of this kind of control lets go of the parts when the next one uses it.
        show_and_drop(&mut window, 0, &|| activate(name));
        assert!(item.upgrade().is_none(), "the item of {name}");
    }
}

/// The endless storyboard of an indeterminate bar leaves the time manager with the bar.
#[test]
fn an_indeterminate_bar_takes_its_storyboard_along() {
    let mut window = Window::new();
    let bar = indeterminate_progress_bar();
    window.append(&bar);
    window.layout();
    window.frames(3);
    assert!(has_active_timelines(), "the bar animates");
    drop(bar);
    UIElementCollection::clear(&window.children()).expect("clear");
    window.layout();
    window.frames(40);
    assert!(!has_active_timelines(), "nothing animates once the bar is gone");
}

thread_local! {
    static HELD: RefCell<Vec<Strong<DependencyObject>>> = const { RefCell::new(Vec::new()) };
}

/// A thread-local that is touched first is destroyed last: the controls it holds are freed when
/// every table their cleanup uses is already gone. A failure aborts this whole test binary.
#[test]
fn a_thread_that_holds_controls_ends_normally() {
    std::thread::spawn(|| {
        HELD.with(|held| held.borrow_mut().clear());
        let mut window = Window::new();
        let others = ["ContentDialog", "AnimatedIcon"];
        for name in RELEASED.into_iter().chain(others) {
            let control = activate(name);
            if name == "ListView" {
                let items = ItemsControl::items(&control);
                for item in ["one", "two"] {
                    ItemCollection::append(&items, Value::Str(item.into()));
                }
            }
            window.append(&control);
            HELD.with(|held| held.borrow_mut().push(control));
        }
        window.layout();
        window.frames(3);
    })
    .join()
    .expect("the thread ends without a panic");
}

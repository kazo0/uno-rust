//! NumberBox under the real Fluent styles (CTRL-02): the ported Uno rows that load a NumberBox
//! with its default template (and its `NumberBoxTextBoxStyle` InputBox) from the embedded corpus.
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NumberBox/NumberBox.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/TextFormatting.cpp

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::text_editing::{NumberBox, TextBox};
use uno_element::{ContentRoot, Control, FocusState, UIElement, VisualTreeHelper, update_layout};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_CHILD, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_NUMBERBOX_PLACEHOLDERTEXT, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_TEXT,
    TYPE_TEXTBLOCK,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_types::SizeF;

extern "C" fn noop(_: *mut c_void) {}

/// A live headless window with the Fluent theme merged into the application resources.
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
        root.set_size(SizeF { width: 400.0, height: 300.0 });
        root.set_rasterization_scale(1.0);
        Window { queue, root }
    }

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

/// A Border with an explicit `RequestedTheme` (1 Light) hosting `child`.
fn themed_host(child: &Strong<DependencyObject>, theme: i64) -> Strong<DependencyObject> {
    let host = uno_element::Border::create();
    host.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(theme)).expect("RequestedTheme");
    host.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(300.0)).expect("Width");
    host.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(100.0)).expect("Height");
    host.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(child.clone())).expect("Child");
    host
}

fn find_text_block(root: &DependencyObject, matches: &dyn Fn(&DependencyObject) -> bool) -> Option<Strong<DependencyObject>> {
    for index in 0..VisualTreeHelper::get_children_count(root) as i32 {
        let child = VisualTreeHelper::get_child(root, index)?;
        if child.type_index() == TypeIndex(TYPE_TEXTBLOCK) && matches(&child) {
            return Some(child);
        }
        if let Some(found) = find_text_block(&child, matches) {
            return Some(found);
        }
    }
    None
}

fn foreground_argb(element: &DependencyObject) -> (u8, u8, u8, u8) {
    let Value::Object(brush) = element.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)) else {
        panic!("Foreground should be a brush");
    };
    let color = uno_props::SolidColorBrush::color(&brush).expect("SolidColorBrush");
    (color.a, color.r, color.g, color.b)
}

/// The Fluent NumberBox template end to end: the `InputBox` TextBox (with the nested
/// `NumberBoxTextBoxStyle`) is found, its placeholder takes the Light
/// `TextControlPlaceholderForeground` (#9E000000, as `When_NB_Fluent_And_Theme_Changed` asserts),
/// and `Value` reaches the display text block. The Dark half of that row and
/// `When_NumberBox_Focused_In_Dark_Theme_Text_Is_Light` wait on the theme walk (a TextBox
/// template part does not re-resolve its ThemeResources under a Dark `RequestedTheme`
/// ancestor), tracked as `awaiting:08-21`.
#[test]
fn number_box_fluent_template_shows_value_and_light_placeholder() {
    let window = Window::new();
    let number_box = NumberBox::create();
    number_box
        .set_value(PropertyIndex(PROP_NUMBERBOX_PLACEHOLDERTEXT), Value::Str("Enter...".into()))
        .expect("PlaceholderText");
    window.load(&themed_host(&number_box, 1));
    let input = NumberBox::text_box(&number_box).expect("InputBox");
    let placeholder = Control::get_template_child(&input, "PlaceholderTextContentPresenter").expect("placeholder");
    assert_eq!(foreground_argb(&placeholder), (0x9E, 0x00, 0x00, 0x00), "Light placeholder");
    NumberBox::set_value(&number_box, 888.0).expect("Value");
    assert!(UIElement::focus(&input, FocusState::Programmatic));
    window.idle();
    assert_eq!(TextBox::text(&input), "888");
    let display = find_text_block(&input, &|block| {
        matches!(block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str(text) if &*text == "888")
    });
    assert!(display.is_some(), "the display text block shows the value");
}

fn text_is(block: &DependencyObject, text: &str) -> bool {
    matches!(block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str(value) if &*value == text)
}

/// Default text under the Fluent theme is 14px (`TextFormatting::CreateDefault`): a bare
/// TextBlock and the text block a Fluent Button's ContentPresenter creates for string content
/// both read FontSize 14, not the 11px metadata default.
#[test]
fn fluent_button_and_bare_text_block_text_is_14px() {
    let window = Window::new();
    let panel = uno_xaml::XamlReader::load(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
            <Button Content="Standard"/>
            <TextBlock Text="Bare"/>
        </StackPanel>"#,
        None,
    )
    .expect("XamlReader.Load");
    let host = themed_host(&panel, 1);
    window.load(&host);

    let label = find_text_block(&host, &|block| text_is(block, "Standard")).expect("the Button's label");
    assert_eq!(label.get_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE)), Value::F64(14.0), "Button label");
    let bare = find_text_block(&host, &|block| text_is(block, "Bare")).expect("the bare TextBlock");
    assert_eq!(bare.get_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE)), Value::F64(14.0), "bare TextBlock");
}

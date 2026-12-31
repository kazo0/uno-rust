//! Fluent text-input rendering (G2, CTRL-02): the TextBox template's `ContentElement`
//! ScrollViewer hosts the text view, which wraps to the box width when `TextWrapping=Wrap` and is
//! drawn with the `Disabled` state's `TextControlForegroundDisabled`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.Input.cs (OnTextWrappingChangedPartial)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextBoxView.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NumberBox.cs

use uno_base::Strong;
use uno_element::UIElement;
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND, PROP_TEXTBOX_TEXT,
    PROP_TEXTBOX_TEXTWRAPPING,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_types::Color;

fn install_fluent() -> Strong<DependencyObject> {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    dictionary
}

fn set(object: &DependencyObject, property: u32, value: Value) {
    object.set_value(PropertyIndex(property), value).expect("set");
}

fn solid(color: Color) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    set(&brush, uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color)));
    brush
}

fn text_box(text: &str) -> Strong<DependencyObject> {
    let text_box = uno_element::text_editing::text_box::TextBox::create();
    set(&text_box, PROP_TEXTBOX_TEXT, Value::Str(text.into()));
    set(&text_box, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(240.0));
    text_box
}

const WIDTH: usize = 300;
const HEIGHT: usize = 300;

/// A rendered frame: RGBA8, `WIDTH` px wide, on an opaque white panel.
struct Frame {
    _host: HeadlessHost,
    pixels: Vec<u8>,
}

impl Frame {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * WIDTH + x) * 4;
        self.pixels[i..i + 4].try_into().expect("pixel")
    }

    /// The darkest channel value inside `(x, y, w, h)` (lower is darker ink).
    fn darkest(&self, (x, y, w, h): (usize, usize, usize, usize)) -> u8 {
        let mut darkest = 255;
        for py in y..(y + h).min(HEIGHT) {
            for px in x..(x + w).min(WIDTH) {
                let [r, g, b, _] = self.at(px, py);
                darkest = darkest.min(r).min(g).min(b);
            }
        }
        darkest
    }

    /// The rows inside `(x, y, w, h)` that hold ink (any channel below 128).
    fn ink_rows(&self, (x, y, w, h): (usize, usize, usize, usize)) -> Vec<usize> {
        (y..(y + h).min(HEIGHT))
            .filter(|&py| (x..(x + w).min(WIDTH)).any(|px| self.at(px, py)[..3].iter().any(|&c| c < 128)))
            .collect()
    }
}

/// Renders `children` in a white StackPanel in a headless Light window and waits for idle.
fn render(children: &[Strong<DependencyObject>]) -> Frame {
    let mut host = HeadlessHost::new(WIDTH as f32, HEIGHT as f32, 1.0).expect("headless host");
    install_fluent();
    let panel = uno_element::StackPanel::create();
    set(&panel, PROP_PANEL_BACKGROUND, Value::Object(solid(Color { a: 255, r: 255, g: 255, b: 255 })));
    let collection = uno_element::Panel::children(&panel).expect("Children");
    for child in children {
        uno_element::UIElementCollection::append(&collection, Value::Object(child.clone())).expect("append");
    }
    host.set_content(panel).expect("content");
    host.run_until_idle().expect("settles");
    let pixels = host.pixels();
    Frame { _host: host, pixels }
}

/// The element's integer bounds in the window: (x, y, width, height).
fn bounds(element: &Strong<DependencyObject>) -> (usize, usize, usize, usize) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x.round() as usize,
        matrix.offset_y.round() as usize,
        size.width.round() as usize,
        size.height.round() as usize,
    )
}

/// The inside of a TextBox, clear of its border and corners.
fn inside((x, y, w, h): (usize, usize, usize, usize)) -> (usize, usize, usize, usize) {
    (x + 4, y + 3, w.saturating_sub(8), h.saturating_sub(6))
}

const LONG_TEXT: &str = "A long paragraph of text that wraps across several lines inside the box, \
    so the template's scroll host and the text layout both have work to do.";

/// `TextWrapping=Wrap` disables the ContentElement ScrollViewer's horizontal scrolling (Uno
/// `TextBoxCore.OnTextWrappingChangedPartial`), so the text view is measured at the box width and
/// wraps: the box grows to several lines and ink is drawn on several separate line bands. The
/// same text without wrapping stays one line high.
#[test]
fn wrapped_text_box_renders_multiple_lines() {
    let single = text_box(LONG_TEXT);
    let wrapped = text_box(LONG_TEXT);
    set(&wrapped, PROP_TEXTBOX_TEXTWRAPPING, Value::Enum(2));
    let frame = render(&[single.clone(), wrapped.clone()]);

    let (_, _, _, single_height) = bounds(&single);
    let wrapped_bounds = bounds(&wrapped);
    assert!(
        wrapped_bounds.3 >= single_height + 2 * 16,
        "the wrapped TextBox is at least three lines high: {} vs one line {single_height}",
        wrapped_bounds.3
    );

    let rows = frame.ink_rows(inside(wrapped_bounds));
    let bands = rows.windows(2).filter(|pair| pair[1] > pair[0] + 1).count() + usize::from(!rows.is_empty());
    assert!(bands >= 3, "ink on at least three separate line bands, got {bands} ({rows:?})");
}

/// An `IsEnabled=False` TextBox goes to the template's `Disabled` state, which sets
/// `ContentElement.Foreground` to `TextControlForegroundDisabled`; the text view inherits it, so
/// the text is drawn dimmed while an enabled TextBox draws `TextControlForeground`.
#[test]
fn disabled_text_box_text_is_dimmed() {
    let enabled = text_box("Read only");
    let disabled = text_box("Read only");
    set(&disabled, PROP_CONTROL_ISENABLED, Value::Bool(false));
    let frame = render(&[enabled.clone(), disabled.clone()]);

    let enabled_ink = frame.darkest(inside(bounds(&enabled)));
    let disabled_ink = frame.darkest(inside(bounds(&disabled)));
    // TextFillColorPrimary #E4000000 over white is about 27; TextFillColorDisabled #5C000000
    // over the disabled fill is about 160.
    assert!(enabled_ink < 80, "enabled text is drawn dark: {enabled_ink}");
    assert!(disabled_ink > 120, "disabled text is dimmed: {disabled_ink} (enabled {enabled_ink})");
}

fn delete_button_visible(text_box: &Strong<DependencyObject>) -> bool {
    let button = uno_element::Control::get_template_child(text_box, "DeleteButton").expect("DeleteButton part");
    matches!(button.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)), Value::Enum(0))
}

/// Uno `TextBoxCore.UpdateButtonStatesCore` (`CanShowButton`): the Fluent template's delete
/// button is collapsed on an unfocused TextBox with text and on a wrapping one, and shows once a
/// single-line TextBox with text has focus.
#[test]
fn delete_button_shows_only_on_a_focused_single_line_text_box() {
    let single = text_box("Hello, Uno");
    let wrapped = text_box("Hello, Uno");
    set(&wrapped, PROP_TEXTBOX_TEXTWRAPPING, Value::Enum(2));
    let mut frame = render(&[single.clone(), wrapped.clone()]);
    assert!(!delete_button_visible(&single), "unfocused: no delete button");

    UIElement::focus(&single, uno_element::FocusState::Keyboard);
    frame._host.pump_frames(2).expect("renders");
    assert!(delete_button_visible(&single), "focused with text: delete button shown");
    UIElement::focus(&wrapped, uno_element::FocusState::Keyboard);
    frame._host.pump_frames(2).expect("renders");
    assert!(!delete_button_visible(&single), "focus moved away: delete button collapsed");
    assert!(!delete_button_visible(&wrapped), "a wrapping TextBox never shows the delete button");
}

/// Ported from WinUI `AutoSuggestBox::SetTextBoxQueryButtonIcon`
/// (winui@14364e6c src/dxaml/xcp/dxaml/lib/AutoSuggestBox_Partial.cpp:801-832): a XAML
/// `QueryIcon="Find"` becomes the embedded TextBox's `QueryButton` content, so the Fluent query
/// button draws the Find glyph (ink inside the button's bounds).
#[test]
fn auto_suggest_box_query_button_shows_the_query_icon() {
    let root = uno_xaml::XamlReader::load(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <AutoSuggestBox x:Name="Query" PlaceholderText="Search" Width="200" QueryIcon="Find" />
        </StackPanel>"#,
        None,
    )
    .expect("XamlReader.Load");
    let query = uno_element::FrameworkElement::find_name(&root, "Query").expect("Query");
    let mut host = HeadlessHost::new(WIDTH as f32, HEIGHT as f32, 1.0).expect("headless host");
    install_fluent();
    set(&root, PROP_PANEL_BACKGROUND, Value::Object(solid(Color { a: 255, r: 255, g: 255, b: 255 })));
    host.set_content(root).expect("content");
    host.run_until_idle().expect("settles");

    let text_box = uno_element::Control::get_template_child(&query, "TextBox").expect("TextBox part");
    let button = uno_element::Control::get_template_child(&text_box, "QueryButton").expect("QueryButton part");
    let content = button.get_value(PropertyIndex(uno_meta::tables::PROP_CONTENTCONTROL_CONTENT));
    let Value::Object(icon) = content else { panic!("QueryButton.Content is the QueryIcon: {content:?}") };
    assert_eq!(
        icon.type_index(),
        uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_SYMBOLICON),
        "QueryIcon=\"Find\" is a SymbolIcon"
    );
    let frame = Frame { pixels: host.pixels(), _host: host };
    let ink = frame.darkest(bounds(&button));
    assert!(ink < 160, "the Find glyph is drawn in the query button: darkest {ink}");
}

#[test]
fn auto_suggest_box_query_button_uses_helper_padding() {
    let query = uno_xaml::XamlReader::load(
        r#"<AutoSuggestBox xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                Width="200" QueryIcon="Find" />"#,
        None,
    ).expect("AutoSuggestBox");
    let _frame = render(std::slice::from_ref(&query));
    let button = find_named_descendant(&query, "QueryButton").expect("QueryButton");
    let padding = button.get_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_PADDING));
    let Value::Struct(StructValue::Thickness(padding)) = padding else { panic!("{padding:?}") };
    assert_eq!((padding.left, padding.top, padding.right, padding.bottom), (0.0, 0.0, -2.0, 0.0));
}

/// 08-39 H6: the AutoSuggestBox TextBox template's last column is
/// `Width="{ThemeResource AutoSuggestBoxRightButtonMargin}"`, an x:Double 4. WinUI
/// `ValueBuffer::RepackageValue_Double` makes it a 4 px column, so the QueryButton (column 2)
/// sits against it at the right edge of the box rather than splitting the free width with
/// column 0.
#[test]
fn auto_suggest_box_query_button_at_right_edge() {
    let root = uno_xaml::XamlReader::load(
        r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <AutoSuggestBox x:Name="Query" PlaceholderText="Search" Width="260" QueryIcon="Find" HorizontalAlignment="Left" />
        </StackPanel>"#,
        None,
    )
    .expect("XamlReader.Load");
    let query = uno_element::FrameworkElement::find_name(&root, "Query").expect("Query");
    let mut host = HeadlessHost::new(WIDTH as f32, HEIGHT as f32, 1.0).expect("headless host");
    install_fluent();
    host.set_content(root).expect("content");
    host.run_until_idle().expect("settles");

    let text_box = uno_element::Control::get_template_child(&query, "TextBox").expect("TextBox part");
    let grid = uno_element::Control::template_root(&text_box).expect("TextBox template root");
    let columns = uno_element::Grid::column_definitions(&grid);
    let widths: Vec<f64> = (0..uno_element::ColumnDefinitionCollection::size(&columns))
        .map(|index| {
            let column = uno_element::ColumnDefinitionCollection::get(&columns, index).expect("column");
            uno_element::ColumnDefinition::actual_width(&column)
        })
        .collect();
    assert_eq!(widths.len(), 4);
    assert_eq!(widths[3], 4.0, "AutoSuggestBoxRightButtonMargin is a 4 px column: {widths:?}");

    let border = uno_element::Control::get_template_child(&text_box, "BorderElement").expect("BorderElement part");
    let button = uno_element::Control::get_template_child(&text_box, "QueryButton").expect("QueryButton part");
    let (bx, _, bw, _) = bounds(&border);
    let (qx, _, qw, _) = bounds(&button);
    let button_right = (qx + qw) as f64;
    let expected = (bx + bw) as f64 - widths[3];
    assert!(
        (button_right - expected).abs() <= 1.0,
        "QueryButton right edge {button_right}, expected {expected} (box {bx}+{bw})"
    );
}

// ---- Given_NumberBox ---------------------------------------------------------------------------

fn find_named_descendant(root: &DependencyObject, name: &str) -> Option<Strong<DependencyObject>> {
    for index in 0..uno_element::VisualTreeHelper::get_children_count(root) as i32 {
        let child = uno_element::VisualTreeHelper::get_child(root, index)?;
        if matches!(
            child.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_NAME)),
            Value::Str(ref found) if &**found == name
        ) {
            return Some(child);
        }
        if let Some(found) = find_named_descendant(&child, name) {
            return Some(found);
        }
    }
    None
}

fn control_brush(element: &DependencyObject, property: u32) -> Color {
    let value = element.get_value(PropertyIndex(property));
    let Value::Object(brush) = value else { panic!("expected a brush, got {value:?}") };
    SolidColorBrush::color(&brush).expect("SolidColorBrush")
}

#[test]
fn number_box_spin_buttons_use_template_scope_brushes() {
    use uno_meta::tables::{PROP_CONTROL_BACKGROUND, PROP_CONTROL_BORDERBRUSH};
    let number = uno_xaml::XamlReader::load(
        r#"<NumberBox xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                Value="42" SpinButtonPlacementMode="Inline" />"#,
        None,
    ).expect("NumberBox");
    let _frame = render(std::slice::from_ref(&number));
    for name in ["UpSpinButton", "DownSpinButton"] {
        let spin = find_named_descendant(&number, name).expect(name);
        for property in [PROP_CONTROL_BACKGROUND, PROP_CONTROL_BORDERBRUSH] {
            let color = control_brush(&spin, property);
            assert_eq!(color.a, 0, "{name} property {property}: {color:?}");
        }
    }
}

#[test]
fn setter_theme_resource_prefers_ancestor_scope() {
    use uno_meta::tables::{PROP_CONTROL_BACKGROUND, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME};
    let mut host = HeadlessHost::new(WIDTH as f32, HEIGHT as f32, 1.0).expect("headless host");
    install_fluent();
    let app_fill = solid(Color { a: 255, r: 0, g: 255, b: 0 });
    ResourceDictionary::insert(&Application::resources(), "ScopedFill".into(), Value::Object(app_fill));
    let root = uno_xaml::XamlReader::load(
        r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <Grid.Resources>
                <ResourceDictionary>
                    <ResourceDictionary.ThemeDictionaries>
                        <ResourceDictionary x:Key="Light"><Color x:Key="ScopedFill">Red</Color></ResourceDictionary>
                        <ResourceDictionary x:Key="Dark"><Color x:Key="ScopedFill">Blue</Color></ResourceDictionary>
                    </ResourceDictionary.ThemeDictionaries>
                    <Style x:Key="ScopedStyle" TargetType="Button">
                        <Setter Property="Background" Value="{ThemeResource ScopedFill}" />
                    </Style>
                </ResourceDictionary>
            </Grid.Resources>
            <ContentControl>
                <ContentControl.Template>
                    <ControlTemplate TargetType="ContentControl">
                        <Button x:Name="Target" Style="{StaticResource ScopedStyle}" />
                    </ControlTemplate>
                </ContentControl.Template>
            </ContentControl>
        </Grid>"#,
        None,
    ).expect("Grid");
    host.set_content(root.clone()).expect("content");
    host.run_until_idle().expect("settles");
    let target = find_named_descendant(&root, "Target").expect("Target");
    assert_eq!(control_brush(&target, PROP_CONTROL_BACKGROUND), Color { a: 255, r: 255, g: 0, b: 0 });
    set(&root, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, Value::Enum(2));
    host.run_until_idle().expect("settles");
    assert_eq!(control_brush(&target, PROP_CONTROL_BACKGROUND), Color { a: 255, r: 0, g: 0, b: 255 });
}

fn foreground_color(element: &DependencyObject) -> Option<Color> {
    match element.get_value(PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_FOREGROUND)) {
        Value::Object(brush) => SolidColorBrush::color(&brush),
        _ => None,
    }
}

/// Ported from uno@2644c82a6f Given_NumberBox.cs `When_NB_Fluent_And_Theme_Changed`: the NumberBox
/// InputBox's `PlaceholderTextContentPresenter` takes `TextControlPlaceholderForeground` of the
/// current theme: #9E000000 in Light, #C5FFFFFF once the harness root (`ThemeHelper.UseDarkTheme`
/// sets `RequestedTheme = Dark` on it) switches to Dark, and #9E000000 again after.
#[test]
fn when_nb_fluent_and_theme_changed() {
    use uno_meta::tables::{PROP_BORDER_CHILD, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_NUMBERBOX_PLACEHOLDERTEXT};
    let mut host = HeadlessHost::new(WIDTH as f32, HEIGHT as f32, 1.0).expect("headless host");
    install_fluent();
    let harness = uno_element::Border::create();
    let number_box = uno_element::text_editing::number_box::NumberBox::create();
    set(&number_box, PROP_NUMBERBOX_PLACEHOLDERTEXT, Value::Str("Enter...".into()));
    set(&harness, PROP_BORDER_CHILD, Value::Object(number_box.clone()));
    host.set_content(harness.clone()).expect("content");
    host.run_until_idle().expect("settles");

    let placeholder = find_named_descendant(&number_box, "PlaceholderTextContentPresenter")
        .expect("PlaceholderTextContentPresenter");
    let light = Some(Color { a: 0x9E, r: 0, g: 0, b: 0 });
    let dark = Some(Color { a: 0xC5, r: 0xFF, g: 0xFF, b: 0xFF });
    assert_eq!(foreground_color(&placeholder), light);

    set(&harness, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, Value::Enum(2));
    host.run_until_idle().expect("settles");
    assert_eq!(foreground_color(&placeholder), dark);

    set(&harness, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, Value::Enum(0));
    host.run_until_idle().expect("settles");
    assert_eq!(foreground_color(&placeholder), light);
}

/// The editable ComboBox of the real template, whose `EditableText` part loads late and is bound
/// to `ComboBox.Text`: a committed text stays after another opening and a theme change.
#[test]
fn an_editable_combo_box_keeps_its_text() {
    use uno_element::dropdowns::combo_box::ComboBox;
    use uno_element::selectors::selector;
    use uno_element::text_editing::text_box::TextBox;
    use uno_element::{Button, Control, FocusState, ItemCollection, ItemsControl};
    use uno_host::input_event::{InputEvent, InputKind};
    use uno_meta::tables::PROP_FRAMEWORKELEMENT_REQUESTEDTHEME;

    let combo = ComboBox::create();
    for item in ["Red", "Green"] {
        ItemCollection::append(&ItemsControl::items(&combo), Value::Str(item.into()));
    }
    ComboBox::set_is_editable(&combo, true).expect("IsEditable");
    set(&combo, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    let button = Button::create();
    let mut frame = render(&[combo.clone(), button.clone()]);
    let host = &mut frame._host;
    let part = Control::get_template_child(&combo, "EditableText").expect("EditableText");
    // The caret blinks, so the window never gets idle.
    let shown = |host: &mut HeadlessHost, text: &str| {
        host.pump_frames(4).expect("renders");
        assert_eq!(TextBox::text(&part), text, "the text box");
        assert_eq!(ComboBox::text(&combo), text, "ComboBox.Text");
    };

    UIElement::focus(&combo, FocusState::Keyboard);
    host.pump_frames(4).expect("renders");
    assert!(UIElement::render_size(&part).width > 100.0, "the text box shows when it has the focus");
    host.input(&InputEvent::new(InputKind::Character, 1).with_text("Teal")).expect("text");
    shown(host, "Teal");
    host.input(&InputEvent::new(InputKind::KeyDown, 2).with_key(13, 0, 1)).expect("Enter");
    shown(host, "Teal");
    assert_eq!(selector::selected_item(&combo), Value::Str("Teal".into()));

    for open in [true, false] {
        ComboBox::set_is_drop_down_open(&combo, open).expect("IsDropDownOpen");
        shown(host, "Teal");
    }
    UIElement::focus(&button, FocusState::Keyboard);
    shown(host, "Teal");
    set(&combo, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, Value::Enum(2));
    shown(host, "Teal");
    assert_eq!(selector::selected_item(&combo), Value::Str("Teal".into()));

    let presenter = Control::get_template_child(&combo, "ContentPresenter").expect("ContentPresenter");
    assert_eq!(uno_element::ContentPresenter::content(&presenter), Value::Str("Teal".into()));
    assert!(UIElement::render_size(&presenter).width > 0.0, "the closed box draws the custom value");
}

/// The arrow of an editable ComboBox in the real template: clicks of a mouse through the hit test
/// open and close the list, and the arrow shows its pointer-over background.
#[test]
fn the_arrow_of_an_editable_combo_box_opens_and_closes_its_list() {
    use uno_element::dropdowns::combo_box::ComboBox;
    use uno_element::selectors::selector;
    use uno_element::{Control, ItemCollection, ItemsControl};
    use uno_host::input_event::{
        InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
        UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
    };
    use uno_meta::tables::PROP_BORDER_BACKGROUND;

    let combo = ComboBox::create();
    for item in ["Red", "Green"] {
        ItemCollection::append(&ItemsControl::items(&combo), Value::Str(item.into()));
    }
    ComboBox::set_is_editable(&combo, true).expect("IsEditable");
    set(&combo, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    let mut frame = render(std::slice::from_ref(&combo));
    let host = &mut frame._host;
    let overlay = Control::get_template_child(&combo, "DropDownOverlay").expect("DropDownOverlay");
    let (x, y, width, height) = bounds(&overlay);
    assert!(width > 0 && height > 0, "the arrow has a size");
    let send = |host: &mut HeadlessHost, kind: InputKind, x: f64| {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if kind == InputKind::PointerDown {
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        let event = InputEvent::new(kind, 1)
            .with_pointer(1, PointerDeviceKind::Mouse, x, (y + height / 2) as f64)
            .with_flags(flags);
        host.input(&event).expect("pointer");
        host.pump_frames(4).expect("renders");
    };

    let arrow = (x + width / 2) as f64;
    let at_rest = control_brush(&overlay, PROP_BORDER_BACKGROUND);
    send(host, InputKind::PointerMove, arrow);
    assert_ne!(control_brush(&overlay, PROP_BORDER_BACKGROUND), at_rest, "the pointer-over background");
    for open in [true, false, true, false] {
        send(host, InputKind::PointerDown, arrow);
        send(host, InputKind::PointerUp, arrow);
        assert_eq!(ComboBox::is_drop_down_open(&combo), open);
    }
    send(host, InputKind::PointerMove, 50.0);
    assert_eq!(control_brush(&overlay, PROP_BORDER_BACKGROUND), at_rest);
    send(host, InputKind::PointerDown, 50.0);
    send(host, InputKind::PointerUp, 50.0);
    assert!(!ComboBox::is_drop_down_open(&combo), "a click beside the arrow");

    // A press in the text box closes the list and keeps the text that is not committed.
    send(host, InputKind::PointerDown, arrow);
    send(host, InputKind::PointerUp, arrow);
    host.input(&InputEvent::new(InputKind::Character, 1).with_text("Teal")).expect("text");
    host.pump_frames(4).expect("renders");
    assert!(ComboBox::is_drop_down_open(&combo));
    send(host, InputKind::PointerDown, 50.0);
    send(host, InputKind::PointerUp, 50.0);
    assert!(!ComboBox::is_drop_down_open(&combo));
    assert_eq!((ComboBox::text(&combo), selector::selected_index(&combo)), ("Teal".to_string(), -1));
    assert_eq!(selector::selected_item(&combo), Value::Null);
    // The arrow closes the list with a commit.
    for open in [true, false] {
        send(host, InputKind::PointerDown, arrow);
        send(host, InputKind::PointerUp, arrow);
        assert_eq!(ComboBox::is_drop_down_open(&combo), open);
    }
    assert_eq!(selector::selected_item(&combo), Value::Str("Teal".into()));
}

/// `ComboBox::SetupEditableMode` (ComboBox_Partial.cpp:315-335) keeps the text box of a closed
/// editable ComboBox 0 by 0 and selects nothing in it, so the value shows once.
#[test]
fn a_closed_editable_combo_box_shows_its_value_once() {
    use uno_element::dropdowns::combo_box::ComboBox;
    use uno_element::focus_properties::is_visible;
    use uno_element::selectors::selector::Selector;
    use uno_element::text_editing::text_box::TextBox;
    use uno_element::{Control, FrameworkElement};

    let page = uno_xaml::XamlReader::load(
        r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <StackPanel>
                <Button x:Name="Other" Content="Other" />
                <ComboBox x:Name="Editable" IsEditable="True" SelectedIndex="1" Width="200">
                    <ComboBoxItem Content="One" /><ComboBoxItem Content="Two" /><ComboBoxItem Content="Three" />
                </ComboBox>
                <ComboBox x:Name="Plain" SelectedIndex="1" Width="200">
                    <ComboBoxItem Content="One" /><ComboBoxItem Content="Two" />
                </ComboBox>
            </StackPanel>
        </Page>"#,
        None,
    )
    .expect("XamlReader.Load");
    let named = |name: &str| FrameworkElement::find_name(&page, name).expect(name);
    let (other, combo, plain) = (named("Other"), named("Editable"), named("Plain"));
    let mut frame = render(std::slice::from_ref(&page));
    let host = &mut frame._host;
    let part = Control::get_template_child(&combo, "EditableText").expect("EditableText");
    let presenter = Control::get_template_child(&combo, "ContentPresenter").expect("ContentPresenter");
    let size = |element: &DependencyObject| {
        let size = UIElement::render_size(element);
        (size.width, size.height)
    };
    let center = |element: &Strong<DependencyObject>| {
        let (x, y, width, height) = bounds(element);
        ((x + width / 2) as f64, (y + height / 2) as f64)
    };

    assert!(is_visible(&part), "UI Automation finds the text box");
    assert_eq!(TextBox::text(&part), "Two");
    assert_eq!(size(&part), (0.0, 0.0), "the text box of the closed ComboBox");
    assert_eq!(TextBox::selected_text(&part), "", "the setup selects nothing");
    assert!(is_visible(&presenter), "the ContentPresenter shows the value");
    assert_eq!((size(&plain).1, size(&combo).1), (32.0, 32.0), "the height of a closed ComboBox");

    let mut mouse = host.mouse();
    let (x, y) = center(&combo);
    mouse.tap(host, x, y).expect("click");
    host.pump_frames(60).expect("renders");
    assert!(!ComboBox::is_drop_down_open(&combo), "a click beside the arrow does not open the list");
    assert_eq!(size(&part).0, 200.0, "the text box covers the ComboBox");
    assert_eq!(size(&combo).1, 33.0, "the height with the text box shown");

    let (x, y) = center(&other);
    mouse.tap(host, x, y).expect("click the Button");
    mouse.move_to(host, 290.0, 290.0).expect("the pointer leaves");
    host.pump_frames(60).expect("renders");
    assert_eq!(size(&part), (0.0, 0.0), "the text box after the focus left");
    assert!(host.pixels() == frame.pixels, "the ComboBox looks as in the first frame");

    // ComboBox_Partial.cpp:1345.
    Selector::set_selected_index(&combo, 2).expect("SelectedIndex");
    host.pump_frames(4).expect("renders");
    assert_eq!(TextBox::selected_text(&part), "Three", "a new selection selects its text in the hidden box");
}

/// 14-07: Ctrl with a key of the text box, inside the controls that have one. With an accelerator of
/// the app neither the text box nor the control around it acts.
#[test]
fn an_accelerator_runs_in_place_of_a_control_with_a_text_box() {
    use std::cell::Cell;
    use uno_element::selectors::selector;
    use uno_element::text_editing::{NumberBox, TextBox};
    use uno_element::{Control, FocusState, FrameworkElement, KeyboardAccelerator, KeyboardAcceleratorCollection};
    use uno_host::input_event::{InputEvent, InputKind};

    thread_local! {
        static INVOKED: Cell<u32> = const { Cell::new(0) };
        static QUERIES: Cell<u32> = const { Cell::new(0) };
    }
    extern "C" fn invoked(_: *mut std::ffi::c_void, _: &DependencyObject, _: &mut uno_element::RoutedEventArgs) {
        INVOKED.set(INVOKED.get() + 1);
    }
    extern "C" fn query(_: *mut std::ffi::c_void, _: &DependencyObject, _: &mut uno_element::RoutedEventArgs) {
        QUERIES.set(QUERIES.get() + 1);
    }

    let page = uno_xaml::XamlReader::load(
        r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
            <StackPanel>
                <StackPanel x:Name="Owner" />
                <NumberBox x:Name="Number" Value="7" />
                <AutoSuggestBox x:Name="Suggest" />
                <ComboBox x:Name="Combo" IsEditable="True" SelectedIndex="1" Width="200">
                    <ComboBoxItem Content="One" /><ComboBoxItem Content="Two" />
                </ComboBox>
            </StackPanel>
        </Page>"#,
        None,
    )
    .expect("XamlReader.Load");
    let named = |name: &str| FrameworkElement::find_name(&page, name).expect(name);
    let mut frame = render(std::slice::from_ref(&page));
    let host = &mut frame._host;
    let (number, suggest, combo) = (named("Number"), named("Suggest"), named("Combo"));
    let submitted = uno_element::EventIndex(uno_meta::tables::EVENT_AUTOSUGGESTBOX_QUERYSUBMITTED);
    UIElement::add_handler(&suggest, submitted, query, std::ptr::null_mut(), None, false);

    const CTRL: u32 = 1;
    const UP: u32 = 38;
    const DOWN: u32 = 40;
    let keys = [8, 13, 35, 36, 37, UP, 39, DOWN, 46];
    for (control, part) in [(&number, "InputBox"), (&suggest, "TextBox"), (&combo, "EditableText")] {
        let text_box = Control::get_template_child(control, part).expect(part);
        assert!(UIElement::focus(&text_box, FocusState::Keyboard), "{part}");
        host.pump_frames(4).expect("renders");
        let mut press = |key: u32| {
            INVOKED.set(0);
            let event = InputEvent::new(InputKind::KeyDown, 1).with_key(key, 0, 1).with_modifiers(CTRL);
            host.input(&event).expect("key");
            host.pump_frames(2).expect("renders");
            INVOKED.get()
        };
        let put = || {
            TextBox::set_text(&text_box, "1 23").expect("Text");
            TextBox::select(&text_box, 4, 0).expect("Select");
        };
        put();
        assert_eq!(press(37), 0, "{part}");
        assert_eq!(TextBox::selection_start(&text_box), 2, "{part}: without an accelerator the caret moves");

        let collection = UIElement::keyboard_accelerators(&named("Owner"));
        for key in keys {
            let accelerator = KeyboardAccelerator::create();
            KeyboardAccelerator::set_key(&accelerator, key).expect("Key");
            KeyboardAccelerator::set_modifiers(&accelerator, CTRL).expect("Modifiers");
            KeyboardAccelerator::add_invoked_handler(&accelerator, invoked, std::ptr::null_mut(), None);
            KeyboardAcceleratorCollection::add(&collection, &accelerator).expect("add");
        }
        put();
        let state = || (TextBox::selection_start(&text_box), NumberBox::value(&number), QUERIES.get(), selector::selected_index(&combo));
        let before = state();
        for key in keys {
            // Up and Down of an editable ComboBox go to its list before any accelerator, as in WinUI
            // (`ComboBox::OnTextBoxPreviewKeyDown`).
            if part == "EditableText" && [UP, DOWN].contains(&key) {
                continue;
            }
            assert_eq!(press(key), 1, "{part}: Ctrl+{key}");
            assert_eq!(TextBox::text(&text_box), "1 23", "{part}: Ctrl+{key}");
            assert_eq!(state(), before, "{part}: Ctrl+{key}");
        }
        KeyboardAcceleratorCollection::clear(&collection);
    }
}

//! Fluent Button chrome pixels (G2, CTRL-02): the Button template's root `ContentPresenter`
//! draws its TemplateBound `Background`, `BorderBrush`, `BorderThickness` and `CornerRadius`
//! (Uno `ContentPresenter.OnBackgroundChanged` -> `BorderHelper` -> `BorderVisual`).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentPresenter/ContentPresenter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/BorderHelper.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_LayoutSlot.cs

use uno_base::Strong;
use uno_element::{StackPanel, UIElement};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENT, PROP_FRAMEWORKELEMENT_STYLE};
use uno_props::{DependencyObject, SolidColorBrush, Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_types::Color;

fn install_fluent() -> Strong<DependencyObject> {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    dictionary
}

fn resource(key: &str) -> Strong<DependencyObject> {
    let dictionary = install_fluent();
    match ResourceDictionary::lookup(&dictionary, &ResourceKey::string(key), Theme::Light, false) {
        Some(Value::Object(object)) => object,
        other => panic!("{key}: {other:?}"),
    }
}

fn brush_color(key: &str) -> Color {
    SolidColorBrush::color(&resource(key)).unwrap_or_else(|| panic!("{key} is a SolidColorBrush"))
}

fn button(kind: &str, label: &str) -> Strong<DependencyObject> {
    let button = match kind {
        "Button" => uno_element::Button::create(),
        "RepeatButton" => uno_element::scrolling::repeat_button::RepeatButton::create(),
        "ToggleButton" => uno_element::buttons::toggle_button::ToggleButton::create(),
        other => panic!("{other}"),
    };
    button.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Str(label.into())).expect("Content");
    button
}

fn with_style(button: Strong<DependencyObject>, style: &str) -> Strong<DependencyObject> {
    button.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(resource(style))).expect("Style");
    button
}

/// A rendered frame: RGBA8, unpremultiplied, 300 px wide.
struct Frame {
    _host: HeadlessHost,
    pixels: Vec<u8>,
}

const WIDTH: usize = 300;

impl Frame {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * WIDTH + x) * 4;
        self.pixels[i..i + 4].try_into().expect("pixel")
    }
}

/// Renders `children` in a StackPanel in a 300x200 headless window (transparent clear) and
/// waits for idle, which includes the template's BrushTransition fade-in.
fn render(children: &[Strong<DependencyObject>]) -> Frame {
    let mut host = HeadlessHost::new(WIDTH as f32, 200.0, 1.0).expect("headless host");
    install_fluent();
    let panel = StackPanel::create();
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

fn rgba(color: Color) -> [u8; 4] {
    [color.r, color.g, color.b, color.a]
}

fn close(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tolerance)
}

#[test]
fn headless_accent_fill_is_system_resources_dark1() {
    let mut host = HeadlessHost::new(WIDTH as f32, 200.0, 1.0).expect("headless host");
    let accent = with_style(button("Button", "Accent"), "AccentButtonStyle");
    host.set_content(accent.clone()).expect("content");
    host.run_until_idle().expect("settles");
    let frame = Frame { pixels: host.pixels(), _host: host };
    let (x, y, _, h) = bounds(&accent);
    let dark1 = [0, 0x5A, 0x9E, 0xFF];
    assert_eq!(rgba(brush_color("AccentFillColorDefaultBrush")), dark1);
    assert_eq!(frame.at(x + 4, y + h / 2), dark1);
}

/// The Fluent Standard Button draws its chrome: `ButtonBackground` fills the inside, the
/// `ButtonBorderBrush` ring is drawn on its edges, and the 4 px `ControlCornerRadius` leaves the
/// very corner pixel (nearly) empty. The AccentButtonStyle Button shows its accent fill right
/// after load, not a fade captured mid-way (the template's BrushTransition belongs to the
/// element's visual and never animates the shared theme brush).
#[test]
fn fluent_standard_button_draws_background_border_and_corners() {
    let standard = button("Button", "Standard");
    let accent = with_style(button("Button", "Accent"), "AccentButtonStyle");
    let frame = render(&[standard.clone(), accent.clone()]);

    let (x, y, w, h) = bounds(&standard);
    assert!(w > 20 && h > 20, "the Button is laid out: {w}x{h}");
    let inside = frame.at(x + 4, y + h / 2);
    assert!(
        close(inside, rgba(brush_color("ButtonBackground")), 2),
        "inside the Button is ButtonBackground: {inside:?} vs {:?}",
        brush_color("ButtonBackground")
    );
    let top_edge = frame.at(x + w / 2, y);
    let bottom_edge = frame.at(x + w / 2, y + h - 1);
    assert!(top_edge[3] > 0 && !close(top_edge, inside, 2), "the top border is drawn: {top_edge:?}");
    assert!(bottom_edge[3] > 0 && !close(bottom_edge, inside, 2), "the bottom border is drawn: {bottom_edge:?}");
    let corner = frame.at(x, y);
    let left_edge = frame.at(x, y + h / 2);
    assert!(
        corner[3] < left_edge[3] / 2,
        "the CornerRadius rounds the corner: corner {corner:?}, left edge {left_edge:?}"
    );

    // The accent fill is at its resource colour once idle.
    let (ax, ay, _, ah) = bounds(&accent);
    let accent_fill = brush_color("AccentButtonBackground");
    let accent_inside = frame.at(ax + 4, ay + ah / 2);
    assert!(
        close(accent_inside, rgba(accent_fill), 2),
        "inside the Accent Button is AccentButtonBackground: {accent_inside:?} vs {accent_fill:?}"
    );
}

fn solid(color: Color) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(uno_props::StructValue::Color(color)),
        )
        .expect("Color");
    brush
}

/// Renders the upstream scene: a 120x120 yellow Grid holding a 100x100 `kind` button with empty
/// content, a transparent Background and `BorderThickness = border` (the Fluent BorderBrush
/// stays). Returns the frame with the button visible and with it collapsed.
fn border_thickness_scene(kind: &str, border: f64) -> (Vec<u8>, Vec<u8>) {
    use uno_meta::tables::{
        PROP_CONTROL_BACKGROUND, PROP_CONTROL_BORDERTHICKNESS, PROP_FRAMEWORKELEMENT_HEIGHT,
        PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND, PROP_UIELEMENT_VISIBILITY,
    };
    let set = |o: &DependencyObject, p: u32, v: Value| o.set_value(PropertyIndex(p), v).expect("set");
    let grid = uno_element::Grid::create();
    set(&grid, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(120.0));
    set(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(120.0));
    set(&grid, PROP_PANEL_BACKGROUND, Value::Object(solid(Color { a: 255, r: 255, g: 255, b: 0 })));
    let control = button(kind, "");
    set(&control, PROP_CONTROL_BACKGROUND, Value::Object(solid(Color { a: 0, r: 255, g: 255, b: 255 })));
    let thickness = uno_types::Thickness { left: border, top: border, right: border, bottom: border };
    set(&control, PROP_CONTROL_BORDERTHICKNESS, Value::Struct(uno_props::StructValue::Thickness(thickness)));
    set(&control, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
    set(&control, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(100.0));
    let collection = uno_element::Panel::children(&grid).expect("Children");
    uno_element::UIElementCollection::append(&collection, Value::Object(control.clone())).expect("append");

    let mut host = HeadlessHost::new(WIDTH as f32, 200.0, 1.0).expect("headless host");
    install_fluent();
    host.set_content(grid).expect("content");
    host.run_until_idle().expect("settles");
    let visible = host.pixels();
    set(&control, PROP_UIELEMENT_VISIBILITY, Value::Enum(1));
    host.run_until_idle().expect("settles");
    (visible, host.pixels())
}

/// Ported from uno@2644c82a6f Given_Button.cs `When_BorderThickness_Zero` (DataRow Button,
/// ToggleButton, RepeatButton): a button with `BorderThickness = 0`, a transparent Background
/// and empty content renders exactly like the collapsed button, so no border pixel is drawn.
/// The same scene with `BorderThickness = 1` differs, which shows the comparison sees borders.
#[test]
fn when_border_thickness_zero() {
    for kind in ["Button", "ToggleButton", "RepeatButton"] {
        let (border_thickness_zero, collapsed) = border_thickness_scene(kind, 0.0);
        assert!(
            border_thickness_zero == collapsed,
            "{kind}: BorderThickness=0 draws no border pixels"
        );
        let (border_thickness_one, collapsed) = border_thickness_scene(kind, 1.0);
        assert!(
            border_thickness_one != collapsed,
            "{kind}: BorderThickness=1 draws the border (control for the comparison)"
        );
    }
}

// Given_FrameworkElement_LayoutSlot.cs

/// The upstream scene: a red 100x100 Border as the content of a top-aligned Button with a blue
/// 50 px `BorderThickness` and zero Padding/Margin. The thickness reaches the Fluent template's
/// root ContentPresenter through its TemplateBinding, which insets the content.
fn bordered_button_with_border_content() -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    use uno_meta::tables::{
        PROP_BORDER_BACKGROUND, PROP_CONTROL_BORDERBRUSH, PROP_CONTROL_BORDERTHICKNESS, PROP_CONTROL_PADDING,
        PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
        PROP_FRAMEWORKELEMENT_WIDTH,
    };
    let set = |o: &DependencyObject, p: u32, v: Value| o.set_value(PropertyIndex(p), v).expect("set");
    let thickness = |v: f64| {
        Value::Struct(uno_props::StructValue::Thickness(uno_types::Thickness { left: v, top: v, right: v, bottom: v }))
    };
    let sut = uno_element::Border::create();
    set(&sut, PROP_BORDER_BACKGROUND, Value::Object(solid(Color { a: 255, r: 255, g: 0, b: 0 })));
    set(&sut, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
    set(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(100.0));
    let button = uno_element::Button::create();
    set(&button, PROP_CONTROL_BORDERBRUSH, Value::Object(solid(Color { a: 255, r: 0, g: 0, b: 255 })));
    set(&button, PROP_CONTROL_BORDERTHICKNESS, thickness(50.0));
    set(&button, PROP_CONTENTCONTROL_CONTENT, Value::Object(sut.clone()));
    set(&button, PROP_CONTROL_PADDING, thickness(0.0));
    set(&button, PROP_FRAMEWORKELEMENT_MARGIN, thickness(0.0));
    set(&button, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    (sut, button)
}

/// `TransformToVisual(null).TransformPoint((0, 0))` of `element`, once `content` has loaded.
fn window_origin(content: Strong<DependencyObject>, element: &Strong<DependencyObject>) -> (f64, f64) {
    let mut host = HeadlessHost::new(WIDTH as f32, 200.0, 1.0).expect("headless host");
    install_fluent();
    host.set_content(content).expect("content");
    host.run_until_idle().expect("settles");
    let matrix = UIElement::transform_to_visual(element, None);
    (matrix.offset_x, matrix.offset_y)
}

/// Ported from uno@2644c82a6f Given_FrameworkElement_LayoutSlot.cs
/// `When_Border_Applied_In_Templated_Control`: the Button's 50 px BorderThickness, applied by
/// its Fluent template, puts the content Border at (50, 50) in the window.
#[test]
fn when_border_applied_in_templated_control() {
    let (sut, button) = bordered_button_with_border_content();
    assert_eq!(window_origin(button, &sut), (50.0, 50.0));
}

/// Ported from uno@2644c82a6f Given_FrameworkElement_LayoutSlot.cs
/// `When_Border_Applied_In_Templated_Control_And_Page`: the same Button as the content of a Page
/// with a pink 50 px BorderThickness. A Page (UserControl) has no template that applies its
/// border, so the content Border is still at (50, 50).
#[test]
fn when_border_applied_in_templated_control_and_page() {
    use uno_meta::tables::{PROP_CONTROL_BORDERBRUSH, PROP_CONTROL_BORDERTHICKNESS};
    let (sut, button) = bordered_button_with_border_content();
    let page = uno_element::page::Page::create();
    page.set_value(PropertyIndex(PROP_CONTROL_BORDERBRUSH), Value::Object(solid(Color { a: 255, r: 255, g: 192, b: 203 })))
        .expect("BorderBrush");
    page.set_value(
        PropertyIndex(PROP_CONTROL_BORDERTHICKNESS),
        Value::Struct(uno_props::StructValue::Thickness(uno_types::Thickness { left: 50.0, top: 50.0, right: 50.0, bottom: 50.0 })),
    )
    .expect("BorderThickness");
    uno_element::UserControl::set_content(&page, Value::Object(button)).expect("Page.Content");
    assert_eq!(window_origin(page, &sut), (50.0, 50.0));
}

// G2 toggle-family chrome (08-42).

/// A checked Fluent ToggleButton (`ToggleButton.IsChecked = true`, the catalog's "On") goes to
/// the `Checked` CommonState (ToggleButton_Partial.cpp ChangeVisualState) and draws
/// `ToggleButtonBackgroundChecked` with its label in `ToggleButtonForegroundChecked`, so the
/// button is visible and its label readable on the accent fill.
#[test]
fn checked_toggle_button_is_visible() {
    use uno_element::buttons::toggle_button::ToggleButton;
    let checked = button("ToggleButton", "On");
    ToggleButton::set_is_checked(&checked, Some(true)).expect("IsChecked");
    let frame = render(std::slice::from_ref(&checked));

    let (x, y, w, h) = bounds(&checked);
    assert!(w > 20 && h > 20, "the ToggleButton is laid out: {w}x{h}");
    let background = brush_color("ToggleButtonBackgroundChecked");
    let inside = frame.at(x + 4, y + h / 2);
    assert!(
        close(inside, rgba(background), 2),
        "inside the checked ToggleButton is ToggleButtonBackgroundChecked: {inside:?} vs {background:?}"
    );
    // The label is drawn in the checked foreground: some pixel of the content area is close to
    // ToggleButtonForegroundChecked, which differs from the accent fill.
    let foreground = rgba(brush_color("ToggleButtonForegroundChecked"));
    assert!(!close(foreground, rgba(background), 32), "the checked foreground contrasts with the fill");
    let label = (x + 6..x + w - 6)
        .flat_map(|px| (y + 6..y + h - 6).map(move |py| (px, py)))
        .any(|(px, py)| close(frame.at(px, py), foreground, 24));
    assert!(label, "the checked ToggleButton's label is drawn in ToggleButtonForegroundChecked");
}

/// An unchecked Fluent CheckBox is in `UncheckedNormal` (CheckBox_Partial.cpp ChangeVisualState
/// combined state): its `NormalRectangle` box is `CheckBoxCheckBackgroundFillUnchecked` inside a
/// `CheckBoxCheckBackgroundStrokeUnchecked` ring, and no accent (checked) fill is drawn anywhere
/// in the box. The CheckBox next to it, checked, draws the accent fill, so the check states differ.
///
/// The `CheckGlyph` is the static v1 AnimatedIcon (REND-05): with no animated `Source` it shows
/// its `FallbackIconSource` in `CheckBoxCheckGlyphForegroundUnchecked`, which WinUI renders the
/// same way when the visual source is unavailable; that ink is not accent and is excluded from
/// the fill sample (tracking/deviations/08-02-checkbox-fluent-style-animated-icon.md).
#[test]
fn unchecked_check_box_box_is_empty() {
    use uno_element::buttons::check_box::CheckBox;
    use uno_element::buttons::toggle_button::ToggleButton;
    let unchecked = CheckBox::create();
    unchecked.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Str("Unchecked".into())).expect("Content");
    let checked = CheckBox::create();
    checked.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Str("Checked".into())).expect("Content");
    ToggleButton::set_is_checked(&checked, Some(true)).expect("IsChecked");
    let frame = render(&[unchecked.clone(), checked.clone()]);

    let accent = rgba(brush_color("CheckBoxCheckBackgroundFillChecked"));
    let fill = rgba(brush_color("CheckBoxCheckBackgroundFillUnchecked"));
    let stroke = rgba(brush_color("CheckBoxCheckBackgroundStrokeUnchecked"));
    assert!(!close(accent, fill, 32), "the checked and unchecked fills differ");

    let rectangle = uno_element::Control::get_template_child(&unchecked, "NormalRectangle").expect("NormalRectangle");
    let (x, y, w, h) = bounds(&rectangle);
    assert!(w >= 16 && h >= 16, "the check box is laid out: {w}x{h}");
    // Inside the 1 px ring, next to the edges (the glyph is centred and does not reach there).
    for (px, py) in [(x + 2, y + h / 2), (x + w / 2, y + 2), (x + w - 3, y + h / 2), (x + w / 2, y + h - 3)] {
        let pixel = frame.at(px, py);
        assert!(close(pixel, fill, 2), "the unchecked box at ({px},{py}) is the Unchecked fill: {pixel:?} vs {fill:?}");
    }
    let ring = frame.at(x, y + h / 2);
    assert!(close(ring, stroke, 8), "the unchecked box ring is the Unchecked stroke: {ring:?} vs {stroke:?}");
    let accent_ink = (x..x + w).flat_map(|px| (y..y + h).map(move |py| (px, py))).any(|(px, py)| close(frame.at(px, py), accent, 24));
    assert!(!accent_ink, "no accent fill is drawn in the unchecked box");

    let checked_rectangle = uno_element::Control::get_template_child(&checked, "NormalRectangle").expect("NormalRectangle");
    let (cx, cy, _, ch) = bounds(&checked_rectangle);
    let checked_fill = frame.at(cx + 2, cy + ch / 2);
    assert!(close(checked_fill, accent, 2), "the checked box is the accent fill: {checked_fill:?} vs {accent:?}");
}

/// The Fluent CheckBox's `NormalRectangle` binds `RadiusX`/`RadiusY` to the templated parent's
/// `CornerRadius` (`ControlCornerRadius` 4) through `TopLeftCornerRadiusDoubleValueConverter` /
/// `BottomRightCornerRadiusDoubleValueConverter` (08-42 T1).
#[test]
fn check_box_box_has_rounded_corners() {
    use uno_element::buttons::check_box::CheckBox;
    use uno_meta::tables::{PROP_RECTANGLE_RADIUSX, PROP_RECTANGLE_RADIUSY};

    fn radius_of(element: &DependencyObject, property: u32) -> f64 {
        match element.get_value(PropertyIndex(property)) {
            Value::F64(value) => value,
            other => panic!("RadiusX/Y: {other:?}"),
        }
    }

    let unchecked = CheckBox::create();
    let _frame = render(std::slice::from_ref(&unchecked));

    let rectangle = uno_element::Control::get_template_child(&unchecked, "NormalRectangle").expect("NormalRectangle");
    assert_eq!(radius_of(&rectangle, PROP_RECTANGLE_RADIUSX), 4.0);
    assert_eq!(radius_of(&rectangle, PROP_RECTANGLE_RADIUSY), 4.0);
}

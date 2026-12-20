//! Fluent Button chrome pixels (G2, CTRL-02): the Button template's root `ContentPresenter`
//! draws its TemplateBound `Background`, `BorderBrush`, `BorderThickness` and `CornerRadius`
//! (Uno `ContentPresenter.OnBackgroundChanged` -> `BorderHelper` -> `BorderVisual`).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentPresenter/ContentPresenter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/BorderHelper.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs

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

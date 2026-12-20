//! Deferred (`x:DeferLoadStrategy="Lazy"`) template parts under the real Fluent styles (G1,
//! CTRL-02): the parts a control asks for and the parts a visual state targets are realized and
//! drawn, as WinUI realizes a `CDeferredElement` on name lookup.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextBox_Partial.cpp (UpdateHeaderPresenterVisibility)
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/DeferredElement.cpp

use uno_base::Strong;
use uno_element::text_editing::TextBox;
use uno_element::{Control, StackPanel, UIElement};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_WIDTH, PROP_TEXTBOX_HEADER, PROP_UIELEMENT_VISIBILITY};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};

fn install_fluent() {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
}

/// Renders `content` alone in a 300x200 headless window under the Fluent theme.
fn render(content: &Strong<DependencyObject>) -> (HeadlessHost, Vec<u8>) {
    let mut host = HeadlessHost::new(300.0, 200.0, 1.0).expect("headless host");
    install_fluent();
    host.set_content(content.clone()).expect("content");
    host.run_until_idle().expect("settles");
    let pixels = host.pixels();
    (host, pixels)
}

fn in_panel(child: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let panel = StackPanel::create();
    uno_element::Panel::children(&panel)
        .map(|children| uno_element::UIElementCollection::append(&children, Value::Object(child.clone())))
        .expect("Children")
        .expect("append");
    panel
}

fn text_box(header: Option<&str>) -> Strong<DependencyObject> {
    let text_box = TextBox::create();
    text_box.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    if let Some(header) = header {
        text_box.set_value(PropertyIndex(PROP_TEXTBOX_HEADER), Value::Str(header.into())).expect("Header");
    }
    text_box
}

/// The Fluent TextBox's lazy `HeaderContentPresenter` is realized for `Header="Empty"`
/// (TextBox_Partial.cpp UpdateHeaderPresenterVisibility -> GetTemplateChild), takes space and
/// draws: the rendered frame differs from the same TextBox without a header.
#[test]
fn fluent_text_box_header_is_realized_and_drawn() {
    let with_header = text_box(Some("Empty"));
    let (_host, header_pixels) = render(&in_panel(&with_header));

    let presenter = uno_props::namescope::find_template_name(&with_header, "HeaderContentPresenter")
        .expect("the template declares the header part");
    assert!(
        !uno_element::element_stub::ElementStub::is_element_stub(&presenter),
        "the deferred header presenter is realized"
    );
    assert_eq!(presenter.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(0), "visible");
    let desired = UIElement::desired_size(&presenter);
    assert!(desired.width > 0.0 && desired.height > 0.0, "the header takes space: {desired:?}");

    let without_header = text_box(None);
    let (_host, plain_pixels) = render(&in_panel(&without_header));
    let hidden = uno_props::namescope::find_template_name(&without_header, "HeaderContentPresenter").expect("part");
    assert!(
        uno_element::element_stub::ElementStub::is_element_stub(&hidden),
        "without a header the part stays deferred"
    );
    assert!(Control::template_root(&without_header).is_some());
    assert_ne!(header_pixels, plain_pixels, "the header text is drawn");
}

fn slider(header: Option<&str>, enabled: bool) -> Strong<DependencyObject> {
    use uno_meta::tables::{PROP_CONTROL_ISENABLED, PROP_SLIDER_HEADER};
    let slider = uno_element::range::Slider::create();
    uno_element::scrolling::RangeBase::set_value(&slider, 50.0).expect("Value");
    slider.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(200.0)).expect("Width");
    if let Some(header) = header {
        slider.set_value(PropertyIndex(PROP_SLIDER_HEADER), Value::Str(header.into())).expect("Header");
    }
    slider.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(enabled)).expect("IsEnabled");
    slider
}

fn foreground_color(element: &DependencyObject) -> Option<uno_types::Color> {
    match element.get_value(PropertyIndex(uno_meta::tables::PROP_CONTENTPRESENTER_FOREGROUND)) {
        Value::Object(brush) => uno_props::SolidColorBrush::color(&brush),
        _ => None,
    }
}

/// The Fluent Slider `Disabled` storyboard's first animation targets the lazy
/// `HeaderContentPresenter`; WinUI realizes it and runs every animation (deferred-items.md 08-03).
/// The disabled header takes `SliderHeaderForegroundDisabled` and the track its disabled fills, so
/// the disabled Slider renders different pixels from the enabled one. Without a header, the
/// storyboard still realizes the presenter, which stays collapsed.
#[test]
fn fluent_slider_disabled_state_changes_pixels() {
    let enabled = slider(Some("Disabled"), true);
    let (_host, enabled_pixels) = render(&in_panel(&enabled));
    let enabled_header = Control::get_template_child(&enabled, "HeaderContentPresenter").expect("header");

    let disabled = slider(Some("Disabled"), false);
    let (_host, disabled_pixels) = render(&in_panel(&disabled));
    let disabled_header = Control::get_template_child(&disabled, "HeaderContentPresenter").expect("header");
    assert_ne!(
        foreground_color(&disabled_header),
        foreground_color(&enabled_header),
        "the Disabled storyboard animates the header foreground"
    );
    assert_ne!(disabled_pixels, enabled_pixels, "Disabled is visible");

    let headerless = slider(None, false);
    let (_host, _) = render(&in_panel(&headerless));
    let presenter = uno_props::namescope::find_template_name(&headerless, "HeaderContentPresenter").expect("part");
    assert!(
        !uno_element::element_stub::ElementStub::is_element_stub(&presenter),
        "the Disabled storyboard realized its lazy target"
    );
    assert_eq!(presenter.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1), "still collapsed");
}

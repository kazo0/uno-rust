//! Storyboards of a loaded page, and the animated brushes in it (ANIM-02, TMPL-04, RES-05). The
//! value and the pixels are checked together: 11-VERIFICATION.md, Defect 3, saw both stay as if
//! no state had been entered. No upstream test covers the first part of this file.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/Timeline.cpp
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:2299-2354

mod support;

use uno_anim::Storyboard;
use uno_base::Strong;
use uno_element::{FrameworkElement, UIElement, VisualStateManager};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_RESOURCES, PROP_PANEL_BACKGROUND, PROP_SHAPE_FILL,
    PROP_UIELEMENT_OPACITY,
};
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
use uno_types::Color;

type Element = Strong<DependencyObject>;

const RED: Color = Color { a: 255, r: 255, g: 0, b: 0 };
const GREEN: Color = Color { a: 255, r: 0, g: 128, b: 0 };
const BLUE: Color = Color { a: 255, r: 0, g: 0, b: 255 };
const SIZE: (f32, f32) = (400.0, 300.0);

const FILL: &str = "(Shape.Fill).(SolidColorBrush.Color)";
const RECTANGLE: &str = r#"<Rectangle x:Name="R" Fill="Red" Width="40" Height="40"/>"#;

fn key_frames(target: &str, path: &str, key_time: &str, color: &str) -> String {
    format!(
        r#"<ColorAnimationUsingKeyFrames Storyboard.TargetName="{target}" Storyboard.TargetProperty="{path}">
            <LinearColorKeyFrame KeyTime="{key_time}" Value="{color}"/></ColorAnimationUsingKeyFrames>"#
    )
}

/// A mounted page. Strict mode is on while it lives, and it fails its test when a storyboard
/// target did not resolve.
struct Page {
    host: HeadlessHost,
    root: Element,
}

impl Page {
    /// `content` in a StackPanel; the state `On` runs `animations`, the state `Off` is empty.
    fn new(resources: &str, content: &str, animations: &str) -> Page {
        Page::with_transitions(resources, content, animations, "")
    }

    fn with_transitions(resources: &str, content: &str, animations: &str, transitions: &str) -> Page {
        diagnostics::take_records();
        diagnostics::set_strict(true);
        let (host, root) = support::load_page(
            &format!(
                r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    <Page.Resources>{resources}</Page.Resources>
    <StackPanel>
        <VisualStateManager.VisualStateGroups><VisualStateGroup x:Name="States">
            <VisualStateGroup.Transitions>{transitions}</VisualStateGroup.Transitions>
            <VisualState x:Name="On"><Storyboard>{animations}</Storyboard></VisualState>
            <VisualState x:Name="Off"/>
        </VisualStateGroup></VisualStateManager.VisualStateGroups>
        {content}
    </StackPanel></Page>"#
            ),
            SIZE,
        );
        Page { host, root }
    }

    fn named(&self, name: &str) -> Element {
        FrameworkElement::find_name(&self.root, name).unwrap_or_else(|| panic!("no {name}"))
    }

    /// Enters `state` and lets half a second pass.
    fn go(&mut self, state: &str) {
        assert!(VisualStateManager::go_to_state(&self.root, state, true), "{state}");
        self.wait();
    }

    fn wait(&mut self) {
        self.host.pump_frames(30).expect("frames");
    }

    fn resource(&self, key: &str) -> Element {
        let Value::Object(resources) = self.root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)) else {
            panic!("Page.Resources");
        };
        match ResourceDictionary::lookup_own(&resources, &ResourceKey::string(key)) {
            Some(Value::Object(object)) => object,
            other => panic!("{key}: {other:?}"),
        }
    }

    /// `element` has `expected` as the color of its brush `property` and in its middle pixel.
    #[track_caller]
    fn expect(&self, element: &Element, property: u32, expected: Color) {
        let seen = (color(element, property), pixel(&self.host, element));
        assert_eq!(seen, (expected, expected), "the value and the pixel");
    }

    #[track_caller]
    fn expect_fill(&self, name: &str, expected: Color) {
        self.expect(&self.named(name), PROP_SHAPE_FILL, expected);
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        diagnostics::set_strict(false);
        let mut records = diagnostics::take_records();
        records.retain(|record| record.kind == DiagnosticKind::StoryboardTargetUnresolved);
        if !std::thread::panicking() {
            assert!(records.is_empty(), "{records:?}");
        }
    }
}

fn color(element: &DependencyObject, property: u32) -> Color {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => SolidColorBrush::color(&brush).expect("a SolidColorBrush"),
        other => panic!("expected a brush, got {other:?}"),
    }
}

/// The pixel in the middle of `element`.
fn pixel(host: &HeadlessHost, element: &Element) -> Color {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    assert!(size.width > 0.0 && size.height > 0.0, "the element has a size: {size:?}");
    let x = (matrix.offset_x + f64::from(size.width) / 2.0) as usize;
    let y = (matrix.offset_y + f64::from(size.height) / 2.0) as usize;
    let at = (y * SIZE.0 as usize + x) * 4;
    let pixels = host.pixels();
    Color { r: pixels[at], g: pixels[at + 1], b: pixels[at + 2], a: pixels[at + 3] }
}

// ---- A visual state on a loaded page ----

/// The page of 11-VERIFICATION.md, Defect 3.
#[test]
fn a_state_animates_the_fill_by_key_frames() {
    let mut page = Page::new("", RECTANGLE, &key_frames("R", FILL, "0", "Blue"));
    page.expect_fill("R", RED);
    page.go("On");
    page.expect_fill("R", BLUE);
}

#[test]
fn a_state_animates_the_fill_by_a_key_frame_after_the_start() {
    let mut page = Page::new("", RECTANGLE, &key_frames("R", FILL, "0:0:0.1", "Blue"));
    page.go("On");
    page.expect_fill("R", BLUE);
}

#[test]
fn a_state_animates_the_fill_by_a_color_animation() {
    let mut page = Page::new(
        "",
        RECTANGLE,
        &format!(
            r#"<ColorAnimation Storyboard.TargetName="R" Storyboard.TargetProperty="{FILL}" To="Blue" Duration="0:0:0.1"/>"#
        ),
    );
    page.go("On");
    page.expect_fill("R", BLUE);
}

#[test]
fn a_state_animates_a_border_and_a_panel_background() {
    let mut page = Page::new(
        "",
        r#"<Border x:Name="B" Background="Red" Width="40" Height="40"/>
           <Grid x:Name="P" Background="Red" Width="40" Height="40"/>"#,
        &(key_frames("B", "(Border.Background).(SolidColorBrush.Color)", "0", "Blue")
            + &key_frames("P", "(Panel.Background).(SolidColorBrush.Color)", "0", "Green")),
    );
    page.go("On");
    page.expect(&page.named("B"), PROP_BORDER_BACKGROUND, BLUE);
    page.expect(&page.named("P"), PROP_PANEL_BACKGROUND, GREEN);
}

#[test]
fn a_state_runs_a_double_animation() {
    let mut page = Page::new(
        "",
        RECTANGLE,
        r#"<DoubleAnimation Storyboard.TargetName="R" Storyboard.TargetProperty="Opacity" To="0" Duration="0:0:0.1"/>"#,
    );
    page.go("On");
    let rectangle = page.named("R");
    assert_eq!(rectangle.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)), Value::F64(0.0));
    assert_eq!(pixel(&page.host, &rectangle).a, 0, "nothing is drawn");
}

#[test]
fn a_state_runs_an_object_animation() {
    let mut page = Page::new(
        "",
        RECTANGLE,
        r#"<ObjectAnimationUsingKeyFrames Storyboard.TargetName="R" Storyboard.TargetProperty="Fill">
            <DiscreteObjectKeyFrame KeyTime="0"><DiscreteObjectKeyFrame.Value><SolidColorBrush Color="Blue"/>
            </DiscreteObjectKeyFrame.Value></DiscreteObjectKeyFrame></ObjectAnimationUsingKeyFrames>"#,
    );
    page.go("On");
    page.expect_fill("R", BLUE);
}

#[test]
fn a_generated_transition_blends_the_fill() {
    let mut page = Page::with_transitions(
        "",
        RECTANGLE,
        &key_frames("R", FILL, "0", "Blue"),
        r#"<VisualTransition GeneratedDuration="0:0:1"/>"#,
    );
    page.go("On");
    let half = color(&page.named("R"), PROP_SHAPE_FILL);
    assert!((64..192).contains(&half.r) && (64..192).contains(&half.b), "half way: {half:?}");
    page.expect_fill("R", half);
    page.wait();
    page.wait();
    page.expect_fill("R", BLUE);
}

// ---- The brush belongs to others too ----

#[test]
fn the_other_users_of_a_resource_brush_keep_its_color() {
    let mut page = Page::new(
        r#"<SolidColorBrush x:Key="Shared" Color="Red"/>"#,
        r#"<Rectangle x:Name="R" Fill="{StaticResource Shared}" Width="40" Height="40"/>
           <Rectangle x:Name="Other" Fill="{StaticResource Shared}" Width="40" Height="40"/>"#,
        &key_frames("R", FILL, "0", "Blue"),
    );
    page.go("On");
    page.expect_fill("R", BLUE);
    page.expect_fill("Other", RED);
}

#[test]
fn the_other_users_of_a_style_brush_keep_its_color() {
    let mut page = Page::new(
        r#"<Style x:Key="Shared" TargetType="Rectangle"><Setter Property="Fill" Value="Red"/></Style>"#,
        r#"<Rectangle x:Name="R" Style="{StaticResource Shared}" Width="40" Height="40"/>
           <Rectangle x:Name="Other" Style="{StaticResource Shared}" Width="40" Height="40"/>"#,
        &key_frames("R", FILL, "0", "Blue"),
    );
    page.go("On");
    page.expect_fill("R", BLUE);
    page.expect_fill("Other", RED);
}

#[test]
fn leaving_the_state_restores_the_fill_and_entering_it_again_animates_again() {
    let mut page = Page::new("", RECTANGLE, &key_frames("R", FILL, "0", "Blue"));
    for _ in 0..2 {
        page.go("On");
        page.expect_fill("R", BLUE);
        page.go("Off");
        page.expect_fill("R", RED);
    }
}

#[test]
fn a_brush_set_by_the_app_during_the_animation_stays() {
    let mut page = Page::new("", RECTANGLE, &key_frames("R", FILL, "0", "Blue"));
    page.go("On");
    page.expect_fill("R", BLUE);
    let brush = SolidColorBrush::from_string("Green").expect("Green");
    page.named("R").set_value(PropertyIndex(PROP_SHAPE_FILL), Value::Object(brush)).expect("Fill");
    page.wait();
    page.expect_fill("R", GREEN);
    page.go("Off");
    page.expect_fill("R", GREEN);
}

// ---- A storyboard in the resources of the page ----

#[test]
fn a_storyboard_in_the_page_resources_runs() {
    let storyboard = format!(r#"<Storyboard x:Key="Run">{}</Storyboard>"#, key_frames("R", FILL, "0", "Blue"));
    let mut page = Page::new(&storyboard, RECTANGLE, "");
    Storyboard::begin(&page.resource("Run")).expect("begin");
    page.wait();
    page.expect_fill("R", BLUE);
}

/// The names in the storyboard stay out of the page's namescope, where the second copy of an
/// unshared entry would repeat them.
#[test]
fn an_unshared_storyboard_with_a_named_key_frame_runs_twice() {
    let storyboard = format!(
        r#"<Storyboard x:Key="Run" x:Shared="False"><ColorAnimationUsingKeyFrames Storyboard.TargetName="R"
            Storyboard.TargetProperty="{FILL}"><LinearColorKeyFrame x:Name="Frame" KeyTime="0" Value="Blue"/>
            </ColorAnimationUsingKeyFrames></Storyboard>"#
    );
    let mut page = Page::new(&storyboard, RECTANGLE, "");
    let (first, second) = (page.resource("Run"), page.resource("Run"));
    assert!(!first.ptr_eq(&second), "each lookup makes a storyboard");
    for storyboard in [first, second] {
        Storyboard::begin(&storyboard).expect("begin");
        page.wait();
        page.expect_fill("R", BLUE);
        Storyboard::stop(&storyboard).expect("stop");
        page.wait();
        page.expect_fill("R", RED);
    }
}

// ---- Guard: templates worked before ----

#[test]
fn a_state_in_a_control_template_animates() {
    let mut page = Page::new(
        "",
        &format!(
            r#"<ContentControl x:Name="C" Width="40" Height="40"><ContentControl.Template>
                <ControlTemplate TargetType="ContentControl"><Grid>
                    <VisualStateManager.VisualStateGroups><VisualStateGroup x:Name="Inner">
                        <VisualState x:Name="Lit"><Storyboard>{}</Storyboard></VisualState>
                    </VisualStateGroup></VisualStateManager.VisualStateGroups>
                    <Rectangle x:Name="Part" Fill="Red"/>
                </Grid></ControlTemplate></ContentControl.Template></ContentControl>"#,
            key_frames("Part", FILL, "0", "Blue")
        ),
        "",
    );
    let control = page.named("C");
    assert!(VisualStateManager::go_to_state(&control, "Lit", true));
    page.wait();
    let part = uno_element::Control::get_template_child(&control, "Part").expect("Part");
    page.expect(&part, PROP_SHAPE_FILL, BLUE);
}

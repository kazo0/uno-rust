//! The theme animations of the Fluent templates (ANIM-03): each control that has some moves from
//! where it was, without a jump, and ends where it belongs, with the loader and with the compiler.
//!
//! The tests read the visual of a template part (place, opacity, clip), because the layer that a
//! theme animation moves is no property of the public model. The tooltip has its test in
//! `popup_theme_pages.rs`. `GridViewItem_themeresources.xaml` has no theme animation, and the
//! ones of a list item stand in the keyed style `ListViewItemExpanded`, not in the default one.

use uno_base::Strong;
use uno_element::buttons::ToggleSwitch;
use uno_element::range::ProgressBar;
use uno_element::scrolling::{RangeBase, ScrollBar};
use uno_element::selectors::list_view_item::ListViewItem;
use uno_element::tabs::TabView;
use uno_element::{ContentControl, Control, UIElement, VisualStateManager, theme_layer};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_STYLE, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_TOGGLESWITCH_ISON, PROP_UIELEMENT_RENDERTRANSFORM,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_xaml::XamlReader;

type Element = Strong<DependencyObject>;

/// 400 ms: every theme animation of these templates is over by then.
const FRAMES: usize = 24;
/// The frame at 100 ms, in the middle of all of them.
const MIDDLE: usize = 6;

fn loaded_theme() -> Element {
    uno_theme_fluent::install().expect("Fluent theme install")
}

#[cfg(feature = "compiled")]
fn compiled_theme() -> Element {
    uno_theme_fluent::install_compiled(uno_theme_fluent::compiled::ALL)
}

/// Runs each check with the theme of the loader and with the compiled one.
macro_rules! with_both_themes {
    ($($check:ident),* $(,)?) => {
        mod loaded {
            $(#[test] fn $check() { super::$check(&super::loaded_theme()); })*
        }
        #[cfg(feature = "compiled")]
        mod compiled {
            $(#[test] fn $check() { super::$check(&super::compiled_theme()); })*
        }
    };
}

with_both_themes!(
    the_knob_of_a_toggle_switch_slides,
    a_toggle_switch_that_is_loaded_on_has_its_knob_at_the_end,
    the_indicator_of_a_progress_bar_grows,
    a_progress_bar_is_determinate_at_once_after_indeterminate,
    the_drag_states_of_a_list_item_move,
    the_drag_states_of_a_tab_move,
    without_animations_everything_is_at_its_end_at_once,
    odd_sizes_and_values_stay_finite,
);

// ---- helpers ----

fn set(object: &DependencyObject, property: u32, value: Value) {
    object.set_value(PropertyIndex(property), value).expect("set");
}

fn show(theme: &Element, content: &Element) -> HeadlessHost {
    let mut host = HeadlessHost::new(400.0, 300.0, 1.0).expect("headless host");
    ResourceDictionary::merge(&Application::resources(), theme).expect("XamlControlsResources");
    host.set_content(content.clone()).expect("content");
    host.run_until_idle().expect("the page settles");
    host.pump_frames(60).expect("what moves at the load is over");
    host
}

fn part(control: &Element, name: &str) -> Element {
    Control::get_template_child(control, name).unwrap_or_else(|| panic!("no {name}"))
}

/// Where the visual of `part` is in its parent, and its scale: `(x, y, scale)`.
fn place(part: &Element) -> (f32, f32, f32) {
    let visual = UIElement::visual(part);
    let (offset, matrix) = (visual.arrange_offset(), visual.transform_matrix());
    let of_layout = UIElement::visual(part).size();
    // The middle of the element, so that a scale about the middle does not count as a move.
    let middle = |axis: usize| {
        of_layout[axis] / 2.0 * matrix[axis * 5] + matrix[12 + axis] + offset[axis]
            - of_layout[axis] / 2.0
    };
    (middle(0), middle(1), matrix[0])
}

fn opacity(part: &Element) -> f32 {
    UIElement::visual(part).opacity()
}

/// The hidden opacity that `FadeInThemeAnimation` moves.
fn layer_opacity(part: &Element) -> f32 {
    let property = theme_layer::opacity_property(part).expect("the property of the layer");
    match part.get_value(property) {
        Value::F64(value) => value as f32,
        other => panic!("{other:?}"),
    }
}

/// `read` in the next [`FRAMES`] frames.
fn film(host: &mut HeadlessHost, read: impl Fn() -> f32) -> Vec<f32> {
    (0..FRAMES)
        .map(|_| {
            host.pump_frames(1).expect("a frame");
            read()
        })
        .collect()
}

fn near(left: f32, right: f32) -> bool {
    (left - right).abs() < 0.005
}

/// `film` goes from `start` to `end`: never back, on the way at 100 ms, at the end after 400 ms.
fn assert_moves(what: &str, film: &[f32], start: f32, end: f32) {
    let done = |value: f32| (value - start) / (end - start);
    let mut last = 0.0;
    for (frame, value) in film.iter().enumerate() {
        assert!(done(*value) >= last - 0.001, "{what}: frame {frame} goes back: {film:?}");
        last = done(*value);
    }
    let middle = done(film[MIDDLE]);
    assert!(middle > 0.01 && middle < 0.999, "{what}: not on the way at 100 ms: {film:?}");
    assert!(near(film[FRAMES - 1], end), "{what}: ends at {end}: {film:?}");
}

/// `film` is at `end` in every frame.
fn assert_rests(what: &str, film: &[f32], end: f32) {
    assert!(film.iter().all(|value| near(*value, end)), "{what}: rests at {end}: {film:?}");
}

fn go(control: &Element, state: &str) {
    assert!(VisualStateManager::go_to_state(control, state, true), "no state {state}");
}

// ---- ToggleSwitch ----

/// ToggleSwitch_themeresources.xaml:377-426: the state sets the `KnobTranslateTransform` and the
/// transition moves the layer from the old place.
fn the_knob_of_a_toggle_switch_slides(theme: &Element) {
    let switch = ToggleSwitch::create();
    let mut host = show(theme, &switch);
    let knob = part(&switch, "SwitchKnob");
    let own_transform = part(&switch, "KnobTranslateTransform");
    let thumb = part(&switch, "SwitchThumb");
    let to_window = UIElement::transform_to_visual(&thumb, None);
    let size = UIElement::render_size(&thumb);
    let x = to_window.offset_x + f64::from(size.width) / 2.0;
    let y = to_window.offset_y + f64::from(size.height) / 2.0;
    let rest = place(&knob).0;
    let knob_x = || place(&knob).0 - rest;
    // Before the next frame, when the visual does not know it yet.
    let layout_x = |knob: &Element| UIElement::transform_to_visual(knob, None).offset_x as f32;
    let at_rest = layout_x(&knob);
    let mut mouse = host.mouse();

    for (what, start, end) in [("tap on", 0.0, 20.0), ("tap off", 20.0, 0.0), ("tap on again", 0.0, 20.0)] {
        mouse.move_to(&mut host, x, y).expect("move");
        host.pump_frames(1).expect("a frame");
        mouse.tap(&mut host, x, y).expect("tap");
        assert_eq!(layout_x(&knob) - at_rest, start, "{what}: no jump");
        assert_moves(what, &film(&mut host, knob_x), start, end);
        host.pump_frames(12).expect("the next tap makes no double tap");
    }

    // A drag that ends in the middle: the knob goes on from there.
    mouse.press(&mut host, x, y).expect("press");
    mouse.move_to(&mut host, x - 6.0, y).expect("drag");
    mouse.move_to(&mut host, x - 12.0, y).expect("drag");
    assert!(ToggleSwitch::is_dragging(&switch));
    host.pump_frames(1).expect("a frame");
    assert_eq!(knob_x(), 8.0, "the knob follows the mouse");
    mouse.release(&mut host).expect("release");
    assert!(!ToggleSwitch::is_on(&switch), "past the half");
    assert_eq!(layout_x(&knob) - at_rest, 8.0, "drag: no jump");
    assert_moves("drag off", &film(&mut host, knob_x), 8.0, 0.0);

    assert_eq!(
        knob.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)),
        Value::Object(own_transform.clone()),
        "the transform of the template stays"
    );
    assert!(part(&switch, "KnobTranslateTransform").ptr_eq(&own_transform));
}

fn a_toggle_switch_that_is_loaded_on_has_its_knob_at_the_end(theme: &Element) {
    let switch = ToggleSwitch::create();
    set(&switch, PROP_TOGGLESWITCH_ISON, Value::Bool(true));
    let mut host = HeadlessHost::new(400.0, 300.0, 1.0).expect("headless host");
    ResourceDictionary::merge(&Application::resources(), theme).expect("XamlControlsResources");
    host.set_content(switch.clone()).expect("content");
    host.pump_frames(1).expect("the first frame");
    let knob = part(&switch, "SwitchKnob");
    let first = place(&knob).0;
    assert_eq!(UIElement::visual(&knob).transform_matrix()[12], 20.0, "the first frame");
    assert_rests("loaded on", &film(&mut host, || place(&knob).0), first);
}

// ---- ProgressBar ----

fn progress_bar(value: f64) -> Element {
    let bar = ProgressBar::create();
    set(&bar, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    RangeBase::set_value(&bar, value).expect("Value");
    bar
}

/// The right end of the indicator, which is as long as its value and slides in from the left.
fn indicator_end(bar: &Element) -> f32 {
    let indicator = part(bar, "DeterminateProgressBarIndicator");
    place(&indicator).0 + UIElement::visual(&indicator).size()[0]
}

/// ProgressBar.xaml:20-31, by way of the states Updating and UpdatingError.
fn the_indicator_of_a_progress_bar_grows(theme: &Element) {
    for error in [false, true] {
        let bar = progress_bar(20.0);
        ProgressBar::set_show_error(&bar, error).expect("ShowError");
        let mut host = show(theme, &bar);
        host.pump_frames(60).expect("the color is there");
        for (value, start, end) in [(80.0, 40.0, 160.0), (30.0, 160.0, 60.0), (30.5, 60.0, 61.0)] {
            assert!(near(indicator_end(&bar), start), "error {error}: starts at {start}");
            RangeBase::set_value(&bar, value).expect("Value");
            let film = film(&mut host, || indicator_end(&bar));
            assert_moves(&format!("error {error}, to {value}"), &film, start, end);
            assert_eq!(UIElement::visual(&part(&bar, "DeterminateProgressBarIndicator")).size()[0], end);
        }
    }
}

/// ProgressBar.xaml:41-47 has a transition with three `FadeInThemeAnimation`. It is not seen, in
/// WinUI neither: a change of `IsIndeterminate` goes by way of Updating (ProgressBar.cpp:63-68,
/// :160-169), and a fade in starts at the opacity that the layer has, which is 1 already.
fn a_progress_bar_is_determinate_at_once_after_indeterminate(theme: &Element) {
    let bar = progress_bar(50.0);
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    let mut host = show(theme, &bar);
    let parts = ["IndeterminateProgressBarIndicator", "IndeterminateProgressBarIndicator2", "ProgressBarTrack"]
        .map(|name| part(&bar, name));
    assert_eq!(parts.each_ref().map(opacity), [1.0, 1.0, 0.0], "indeterminate");

    ProgressBar::set_is_indeterminate(&bar, false).expect("IsIndeterminate");
    let track = film(&mut host, || opacity(&parts[2]));
    assert_rests("by way of Updating", &track, 1.0);
    assert_eq!(parts.each_ref().map(opacity), [0.0, 0.0, 1.0], "determinate");

    // The transition does play: with a layer that is hidden it can be seen.
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    host.pump_frames(24).expect("frames");
    for part in &parts {
        let property = theme_layer::opacity_property(part);
        set(part, property.expect("the property of the layer").0, Value::F64(0.0));
    }
    go(&bar, "Determinate");
    let track = film(&mut host, || layer_opacity(&parts[2]));
    assert_moves("the transition", &track, 0.0, 1.0);
    assert_eq!(parts.each_ref().map(layer_opacity), [1.0; 3], "all three");
}

// ---- ListViewItem and TabViewItem ----

/// The states with a theme animation: name, where to go back to, what moves and how far.
/// `Dragging` ends at 0.8 of the plain `Opacity` times 0.65 of the layer.
type DragState = (&'static str, &'static str, fn(&Element) -> f32, f32);
const DRAG_STATES: [DragState; 8] = [
    ("Dragging", "NotDragging", opacity, 0.52 - 1.0),
    ("Dragging", "NotDragging", |part| place(part).2, 0.05),
    ("ReorderedPlaceholder", "NotDragging", opacity, -1.0),
    ("DragOver", "NotDragging", |part| place(part).2, -0.05),
    ("BottomReorderHint", "NoReorderHint", |part| place(part).1, 10.0),
    ("TopReorderHint", "NoReorderHint", |part| place(part).1, -10.0),
    ("RightReorderHint", "NoReorderHint", |part| place(part).0, 10.0),
    ("LeftReorderHint", "NoReorderHint", |part| place(part).0, -10.0),
];

/// ListViewItem_themeresources.xaml:449-528 and TabView.xaml:416-468 have the same states.
fn check_drag_states(host: &mut HeadlessHost, item: &Element, part: &Element) {
    for (index, (state, back, read, way)) in DRAG_STATES.into_iter().enumerate() {
        let start = read(part);
        go(item, state);
        assert_moves(state, &film(host, || read(part) - start), 0.0, way);
        go(item, back);
        let film = film(host, || read(part) - start);
        if index == 0 {
            // The layer is at rest at once, the plain `Opacity` takes the 0.2 s of the transition.
            assert_moves("back to NotDragging", &film, 0.8 - 1.0, 0.0);
            assert!(film[9] < -0.01 && near(film[14], 0.0), "it takes 200 ms: {film:?}");
        } else {
            assert_rests(back, &film, 0.0);
        }
    }
}

/// A list item of the only style whose template has the animations.
fn list_item(theme: &Element) -> Element {
    let key = ResourceKey::string("ListViewItemExpanded");
    let style = ResourceDictionary::lookup(theme, &key, uno_props::Theme::Light, false);
    let item = ListViewItem::create();
    set(&item, PROP_FRAMEWORKELEMENT_STYLE, style.expect("the style"));
    ContentControl::set_content(&item, Value::Str("item".into())).expect("Content");
    item
}

fn the_drag_states_of_a_list_item_move(theme: &Element) {
    let item = list_item(theme);
    let mut host = show(theme, &item);
    check_drag_states(&mut host, &item, &part(&item, "ContentBorder"));
}

fn tab_view(theme: &Element) -> (HeadlessHost, Element) {
    ResourceDictionary::merge(&Application::resources(), theme).expect("XamlControlsResources");
    let tab_view = XamlReader::load(
        r#"<TabView xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Height="200" CanDragTabs="True" CanReorderTabs="True">
            <TabViewItem Header="One" /><TabViewItem Header="Two" /><TabViewItem Header="Three" />
        </TabView>"#,
        None,
    )
    .expect("the markup");
    (show(theme, &tab_view), tab_view)
}

fn the_drag_states_of_a_tab_move(theme: &Element) {
    let (mut host, tab_view) = tab_view(theme);
    for index in [0, 1] {
        let tab = TabView::container_from_index(&tab_view, index).expect("a tab");
        check_drag_states(&mut host, &tab, &part(&tab, "LayoutRoot"));
    }
}

// ---- all of them ----

fn without_animations_everything_is_at_its_end_at_once(theme: &Element) {
    ScrollBar::set_animations_enabled(false);

    let switch = ToggleSwitch::create();
    let mut host = show(theme, &switch);
    let knob = part(&switch, "SwitchKnob");
    let rest = place(&knob).0;
    for (on, end) in [(true, 20.0), (false, 0.0)] {
        set(&switch, PROP_TOGGLESWITCH_ISON, Value::Bool(on));
        assert_rests("knob", &film(&mut host, || place(&knob).0 - rest), end);
    }

    let bar = progress_bar(20.0);
    let mut host = show(theme, &bar);
    RangeBase::set_value(&bar, 80.0).expect("Value");
    assert_rests("indicator", &film(&mut host, || indicator_end(&bar)), 160.0);
    ProgressBar::set_is_indeterminate(&bar, true).expect("IsIndeterminate");
    host.pump_frames(5).expect("frames");
    ProgressBar::set_is_indeterminate(&bar, false).expect("IsIndeterminate");
    let track = part(&bar, "ProgressBarTrack");
    assert_rests("track", &film(&mut host, || opacity(&track)), 1.0);

    let check = |mut host: HeadlessHost, item: Element, name: &str| {
        let part = part(&item, name);
        for (state, back, read, way) in DRAG_STATES {
            let start = read(&part);
            go(&item, state);
            assert_rests(state, &film(&mut host, || read(&part) - start), way);
            go(&item, back);
            assert_rests(back, &film(&mut host, || read(&part) - start), 0.0);
        }
    };
    let item = list_item(theme);
    check(show(theme, &item), item, "ContentBorder");
    let (host, tab_view) = tab_view(theme);
    check(host, TabView::container_from_index(&tab_view, 1).expect("a tab"), "LayoutRoot");

    ScrollBar::set_animations_enabled(true);
}

/// A size of zero, no size at all and an offset that is no number: nothing panics and every value
/// that reaches a visual is finite.
fn odd_sizes_and_values_stay_finite(theme: &Element) {
    let is_finite = |part: &Element| {
        let visual = UIElement::visual(part);
        visual.opacity().is_finite()
            && visual.transform_matrix().iter().chain(&visual.arrange_offset()).all(|v| v.is_finite())
    };
    let check = |host: &mut HeadlessHost, control: &Element, names: &[&str], what: &str| {
        for frame in 0..FRAMES {
            host.pump_frames(1).expect("a frame");
            for name in names {
                assert!(is_finite(&part(control, name)), "{what}, {name}, frame {frame}");
            }
        }
    };

    for size in [Some(0.0), None] {
        let sized = |element: Element| {
            let size = size.unwrap_or(f64::NAN);
            set(&element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(size));
            set(&element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(size));
            element
        };
        let switch = sized(ToggleSwitch::create());
        let mut host = show(theme, &switch);
        for on in [true, false] {
            set(&switch, PROP_TOGGLESWITCH_ISON, Value::Bool(on));
            check(&mut host, &switch, &["SwitchKnob"], &format!("size {size:?}"));
        }
        let bar = sized(ProgressBar::create());
        let mut host = show(theme, &bar);
        for step in [80.0, 0.0] {
            RangeBase::set_value(&bar, step).expect("Value");
            check(&mut host, &bar, &["DeterminateProgressBarIndicator"], &format!("size {size:?}"));
        }
        // No range at all.
        RangeBase::set_maximum(&bar, 0.0).expect("Maximum");
        check(&mut host, &bar, &["DeterminateProgressBarIndicator"], "no range");
    }

    for offset in [f64::NAN, f64::INFINITY, 1e300] {
        let key = ResourceKey::string("ListViewItemReorderHintThemeOffset");
        ResourceDictionary::insert(&Application::resources(), key, Value::F64(offset));
        let item = list_item(theme);
        let mut host = show(theme, &item);
        for (state, back, ..) in DRAG_STATES {
            for state in [state, back] {
                go(&item, state);
                check(&mut host, &item, &["ContentBorder"], &format!("offset {offset}, {state}"));
            }
        }
    }
}

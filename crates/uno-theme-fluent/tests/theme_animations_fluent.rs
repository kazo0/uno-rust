//! The theme animations of the Fluent templates (ANIM-03): each control that has some moves from
//! where it was, without a jump, and ends where it belongs, with the loader and with the compiler.
//!
//! The tests read the visual of a template part (place, opacity, clip), because the layer that a
//! theme animation moves is no property of the public model. The tooltip has its test in
//! `popup_theme_pages.rs`. `GridViewItem_themeresources.xaml` has no theme animation, and the
//! ones of a list item stand in the keyed style `ListViewItemExpanded`, not in the default one.

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::buttons::ToggleSwitch;
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::range::ProgressBar;
use uno_element::scrolling::{RangeBase, ScrollBar};
use uno_element::selectors::list_view_item::ListViewItem;
use uno_element::selectors::selector;
use uno_element::tabs::{TabView, TabViewItem};
use uno_element::{
    Border, Canvas, ContentControl, Control, EventIndex, ItemCollection, ItemsControl, Panel, Popup, RoutedEventArgs,
    TranslateTransform, UIElement, UIElementCollection, VisualStateGroup, VisualStateManager, theme_layer,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_COMBOBOX_DROPDOWNCLOSED, EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED,
    EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGING, PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_COMBOBOX_ISDROPDOWNOPEN,
    PROP_COMBOBOX_TEMPLATESETTINGS, PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNCLOSEDHEIGHT,
    PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOFFSET, PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOPENEDHEIGHT,
    PROP_COMBOBOXTEMPLATESETTINGS_SELECTEDITEMDIRECTION,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_STYLE, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_TOGGLESWITCH_ISON, PROP_UIELEMENT_RENDERTRANSFORM,
};
use uno_props::events::add_handler_record;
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
    the_list_of_a_combo_box_grows_out_of_the_box,
    a_click_beside_the_open_part_of_the_list_misses,
    a_combo_box_closes_at_once,
    a_combo_box_that_opens_again_at_once_shows_its_list,
    an_open_list_that_changes_its_length_stays_whole,
    an_open_list_inside_of_another_element_stays_whole,
    a_list_that_moves_while_it_opens_opens_on,
    without_animations_a_combo_box_opens_and_closes_at_once,
    a_combo_box_that_closes_or_leaves_before_its_list_was_placed,
    a_handler_may_close_the_list_while_the_layout_opens_it,
    a_tab_fades_while_it_is_dragged,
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
        let combo = sized(ComboBox::create());
        let mut host = show(theme, &combo);
        for open in [true, false, true] {
            ComboBox::set_is_drop_down_open(&combo, open).expect("IsDropDownOpen");
            check(&mut host, &combo, &["PopupBorder", "ContentPresenter"], &format!("size {size:?}, open {open}"));
        }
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

// ---- ComboBox ----

const ESCAPE: u32 = 27;

/// A ComboBox at (50, `top`) of a page of 400 x 300, with the parts that the animations move.
struct Combo {
    host: HeadlessHost,
    combo: Element,
    border: Element,
    presenter: Element,
}

impl Combo {
    fn new(theme: &Element, top: f64, items: usize) -> Self {
        let canvas = Canvas::create();
        let combo = ComboBox::create();
        set(&combo, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
        set(&combo, PROP_CANVAS_LEFT, Value::F64(50.0));
        set(&combo, PROP_CANVAS_TOP, Value::F64(top));
        let children = Panel::children(&canvas).expect("Children");
        UIElementCollection::append(&children, Value::Object(combo.clone())).expect("the page");
        let mut this = Combo {
            host: show(theme, &canvas),
            border: part(&combo, "PopupBorder"),
            presenter: part(&combo, "ContentPresenter"),
            combo,
        };
        this.add_items(items);
        this.host.pump_frames(2).expect("frames");
        this
    }

    fn add_items(&self, count: usize) {
        for index in 0..count {
            ItemCollection::append(&ItemsControl::items(&self.combo), Value::Str(format!("Item {index}").into()));
        }
    }

    fn set_open(&self, open: bool) {
        ComboBox::set_is_drop_down_open(&self.combo, open).expect("IsDropDownOpen");
    }

    fn is_open(&self) -> bool {
        Popup::is_open(&part(&self.combo, "Popup"))
    }

    fn list_height(&self) -> f32 {
        UIElement::render_size(&self.border).height
    }

    /// The top and the bottom of what is seen of the list.
    fn seen(&self) -> (f32, f32) {
        let visual = UIElement::visual(&self.border);
        assert_eq!(visual.opacity(), 1.0, "the list itself does not fade in");
        let height = visual.size()[1];
        visual.layout_clip().map_or((0.0, height), |clip| {
            (clip.rect.y.max(0.0), (clip.rect.y + clip.rect.height).min(height))
        })
    }

    fn is_whole(&self) -> bool {
        self.list_height() > 0.0 && self.seen() == (0.0, self.list_height())
    }

    /// A point of the list in the window, `y` below its top.
    fn point(&self, y: f32) -> (f64, f64) {
        let to_window = UIElement::transform_to_visual(&self.border, None);
        (to_window.offset_x + 60.0, to_window.offset_y + f64::from(y))
    }

    /// `DropDownOpenedHeight`, `DropDownClosedHeight`, `DropDownOffset`, `SelectedItemDirection`.
    fn settings(&self) -> (f64, f64, f64, i64) {
        let Value::Object(settings) = self.combo.get_value(PropertyIndex(PROP_COMBOBOX_TEMPLATESETTINGS)) else {
            panic!("no TemplateSettings");
        };
        let number = |property| match settings.get_value(PropertyIndex(property)) {
            Value::F64(value) => value,
            other => panic!("{other:?}"),
        };
        let direction = PropertyIndex(PROP_COMBOBOXTEMPLATESETTINGS_SELECTEDITEMDIRECTION);
        let Value::Enum(direction) = settings.get_value(direction) else { panic!("no direction") };
        (
            number(PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOPENEDHEIGHT),
            number(PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNCLOSEDHEIGHT),
            number(PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOFFSET),
            direction,
        )
    }

    /// The settings by the formula of ComboBox_Partial.cpp:5494-5505, from where the parts are.
    fn expected_settings(&self) -> (f64, f64, f64, i64) {
        let place = |element: &Element| {
            let top = UIElement::transform_to_visual(element, None).offset_y;
            (top, f64::from(UIElement::render_size(element).height))
        };
        let ((box_top, box_height), (list_top, height)) =
            (place(&part(&self.combo, "Background")), place(&self.border));
        let offset = (box_top + box_height / 2.0) - list_top - height / 2.0;
        (height, box_height, offset, if offset > 0.0 { DIRECTION_BOTTOM } else { DIRECTION_TOP })
    }

    /// Opens the list and gives what is seen of it and the opacity of the text in the box, for
    /// each frame. The list grows from the side of the box to its whole height.
    fn open(&mut self, what: &str) -> Vec<(f32, f32, f32)> {
        self.set_open(true);
        let mut film = Vec::new();
        let mut settings = Vec::new();
        for _ in 0..FRAMES {
            self.host.pump_frames(1).expect("a frame");
            let ((top, bottom), text) = (self.seen(), opacity(&self.presenter));
            film.push((top, bottom, text));
            settings.push(self.settings());
        }
        let height = self.list_height();
        let is_below = self.settings().2 < 0.0;
        let first = film[0];
        assert!(first.1 - first.0 < height * 0.7, "{what}: the list is whole in the first frame: {film:?}, {:?}", settings[0]);
        assert_eq!(settings, [self.expected_settings(); FRAMES], "{what}");
        for (frame, pair) in film.windows(2).enumerate() {
            assert!(pair[1].0 <= pair[0].0 && pair[1].1 >= pair[0].1, "{what}: frame {frame} goes back: {film:?}");
        }
        for (top, bottom, _) in &film {
            assert!(if is_below { *top == 0.0 } else { *bottom == height }, "{what}: from the box: {film:?}");
        }
        assert!(film[3].2 > 0.51 && film[3].2 < 0.99, "{what}: the text fades: {film:?}");
        assert_eq!(film[FRAMES - 1], (0.0, height, 0.5), "{what}: {film:?}");
        assert!(self.is_whole());
        film
    }
}

const DIRECTION_TOP: i64 = 1;
const DIRECTION_BOTTOM: i64 = 3;

fn the_list_of_a_combo_box_grows_out_of_the_box(theme: &Element) {
    for (top, below) in [(20.0, true), (250.0, false)] {
        let mut page = Combo::new(theme, top, 4);
        let first = page.open("the first time");
        assert_eq!(page.settings().2 < 0.0, below, "{:?}", page.settings());
        page.set_open(false);
        page.host.pump_frames(1).expect("a frame");
        assert_eq!(opacity(&page.presenter), 1.0);
        assert_eq!(page.open("the second time"), first);
        page.set_open(false);
        page.host.pump_frames(1).expect("a frame");

        page.add_items(1);
        set(&page.combo, PROP_CANVAS_TOP, Value::F64(270.0 - top));
        page.host.pump_frames(1).expect("a frame");
        page.open("from another place, with another length");
        assert_eq!(page.settings().2 > 0.0, below, "{:?}", page.settings());
    }
}

/// A click on the part of the list that is not there yet is a click outside of the list.
fn a_click_beside_the_open_part_of_the_list_misses(theme: &Element) {
    let mut page = Combo::new(theme, 20.0, 4);
    page.set_open(true);
    page.host.pump_frames(1).expect("a frame");
    let (x, y) = page.point(page.list_height() - 12.0);
    page.host.mouse().tap(&mut page.host, x, y).expect("tap");
    assert!(!page.is_open(), "the click is outside");
    assert_eq!(selector::selected_index(&page.combo), -1, "nothing chosen");

    page.set_open(true);
    page.host.pump_frames(30).expect("frames");
    page.host.mouse().tap(&mut page.host, x, y).expect("tap");
    assert!(!page.is_open());
    assert_eq!(selector::selected_index(&page.combo), 3, "the same place in the open list");
}

thread_local! {
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    static OPEN_AGAIN: Cell<bool> = const { Cell::new(false) };
    static CLOSE_IN_HANDLER: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn on_closed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLOSED.set(CLOSED.get() + 1);
    if OPEN_AGAIN.take() {
        set(sender, PROP_COMBOBOX_ISDROPDOWNOPEN, Value::Bool(true));
    }
}

fn count_closed(combo: &Element) {
    CLOSED.set(0);
    add_handler_record(combo, EventIndex(EVENT_COMBOBOX_DROPDOWNCLOSED), on_closed, std::ptr::null_mut(), None, false);
}

/// The list is gone in the frame of the close, whichever way it closes
/// (`tracking/deviations/14-08-combo-box-close.md`: WinUI waits for one frame more).
fn a_combo_box_closes_at_once(theme: &Element) {
    let mut page = Combo::new(theme, 20.0, 4);
    count_closed(&page.combo);
    type Close = fn(&mut Combo);
    let ways: [(&str, Close, i32); 4] = [
        ("IsDropDownOpen", |page| page.set_open(false), -1),
        ("Escape", |page| {
            page.host.keyboard().press_key(&mut page.host, ESCAPE).expect("Escape");
        }, -1),
        ("a click outside", |page| {
            page.host.mouse().tap(&mut page.host, 390.0, 290.0).expect("tap");
        }, -1),
        ("a choice", |page| {
            let (x, y) = page.point(page.list_height() - 12.0);
            page.host.mouse().tap(&mut page.host, x, y).expect("tap");
        }, 3),
    ];
    for (index, (what, close, selected)) in ways.into_iter().enumerate() {
        for frames in [30, 5] {
            page.set_open(true);
            page.host.pump_frames(frames).expect("frames");
            assert!(page.is_open(), "{what}");
            CLOSED.set(0);
            if frames == 5 && index == 3 {
                // Half open, the last item is not there yet.
                page.set_open(false);
            } else {
                close(&mut page);
            }
            assert!(!page.is_open(), "{what}: closed in the call");
            page.host.pump_frames(1).expect("a frame");
            assert_eq!(opacity(&page.presenter), 1.0, "{what}");
            page.host.pump_frames(30).expect("frames");
            assert_eq!(CLOSED.get(), 1, "{what}: DropDownClosed");
            assert_eq!(opacity(&page.presenter), 1.0, "{what}");
            assert_eq!(selector::selected_index(&page.combo), selected, "{what}");
        }
    }
}

/// `SplitCloseThemeAnimation` ends with a hidden list, so the list has to come back from there.
fn a_combo_box_that_opens_again_at_once_shows_its_list(theme: &Element) {
    let mut page = Combo::new(theme, 20.0, 4);
    count_closed(&page.combo);
    for frames in [30, 5, 0] {
        for in_handler in [true, false] {
            let what = format!("closed after {frames} frames, in the handler: {in_handler}");
            page.set_open(true);
            page.host.pump_frames(frames).expect("frames");
            OPEN_AGAIN.set(in_handler);
            page.set_open(false);
            if !in_handler {
                page.set_open(true);
            }
            assert!(page.is_open(), "{what}");
            page.host.pump_frames(24).expect("frames");
            assert!(page.is_whole(), "{what}: {:?}", page.seen());
            assert_eq!(opacity(&page.presenter), 0.5, "{what}");
            page.set_open(false);
            page.host.pump_frames(1).expect("a frame");
        }
    }
}

/// The end of the animation keeps a clip, and the offset in it is the one of the opening.
fn an_open_list_that_changes_its_length_stays_whole(theme: &Element) {
    for top in [20.0, 250.0] {
        for (before, after) in [(4, 1), (1, 4)] {
            for frames in [30, 4] {
                let mut page = Combo::new(theme, top, before);
                page.set_open(true);
                page.host.pump_frames(frames).expect("frames");
                let height = page.list_height();
                if after > before {
                    page.add_items(after - before);
                } else {
                    let items = ItemsControl::items(&page.combo);
                    for _ in after..before {
                        ItemCollection::remove_at_end(&items).expect("an item");
                    }
                }
                page.host.pump_frames(24).expect("frames");
                let what = format!("at {top}, {before} to {after} items after {frames} frames");
                assert_ne!(page.list_height(), height, "{what}");
                assert!(page.is_whole(), "{what}: {:?} of {}", page.seen(), page.list_height());
                assert_eq!(page.settings(), page.expected_settings(), "{what}");
            }
        }
    }
}

/// A template of an app can have an element around `PopupBorder`, which the animation clips.
fn an_open_list_inside_of_another_element_stays_whole(theme: &Element) {
    for (before, after) in [(4, 1), (1, 4)] {
        let mut page = Combo::new(theme, 20.0, before);
        let popup = part(&page.combo, "Popup");
        let around = Border::create();
        Popup::set_child(&popup, None).expect("Child");
        Border::set_child(&around, Some(&page.border)).expect("Child");
        Popup::set_child(&popup, Some(&around)).expect("Child");
        page.set_open(true);
        page.host.pump_frames(24).expect("frames");
        let items = ItemsControl::items(&page.combo);
        page.add_items(after.max(before) - before);
        for _ in after..before {
            ItemCollection::remove_at_end(&items).expect("an item");
        }
        page.host.pump_frames(24).expect("frames");
        assert!(page.is_whole(), "{before} to {after}: {:?} of {}", page.seen(), page.list_height());
    }
}

/// The list follows its box, and the place of the box in the list is the same but for the rounding.
fn a_list_that_moves_while_it_opens_opens_on(theme: &Element) {
    let mut page = Combo::new(theme, 20.0, 4);
    let shift = TranslateTransform::create();
    set(&page.combo, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(shift.clone()));
    page.set_open(true);
    for frame in 1..12_u8 {
        TranslateTransform::set_y(&shift, f64::from(frame) * 0.7).expect("Y");
        set(&page.combo, PROP_CANVAS_TOP, Value::F64(20.0 + f64::from(frame)));
        page.host.pump_frames(1).expect("a frame");
        assert!(!page.is_whole(), "frame {frame}: {:?} of {}", page.seen(), page.list_height());
    }
    page.host.pump_frames(24).expect("frames");
    assert!(page.is_whole(), "{:?} of {}", page.seen(), page.list_height());
}

fn without_animations_a_combo_box_opens_and_closes_at_once(theme: &Element) {
    ScrollBar::set_animations_enabled(false);
    for top in [20.0, 250.0] {
        let mut page = Combo::new(theme, top, 4);
        for _ in 0..2 {
            page.set_open(true);
            page.host.pump_frames(1).expect("the first frame");
            assert!(page.is_whole(), "{:?} of {}", page.seen(), page.list_height());
            assert_eq!(opacity(&page.presenter), 0.5);
            page.set_open(false);
            page.host.pump_frames(1).expect("a frame");
            assert_eq!(opacity(&page.presenter), 1.0);
        }
    }
    ScrollBar::set_animations_enabled(true);
}

/// A list that was never placed gets no animation and leaves nothing behind.
fn a_combo_box_that_closes_or_leaves_before_its_list_was_placed(theme: &Element) {
    let mut page = Combo::new(theme, 20.0, 4);
    page.set_open(true);
    page.set_open(false);
    page.host.pump_frames(FRAMES as u32).expect("frames");
    assert!(!page.is_open());
    assert_eq!(opacity(&page.presenter), 1.0);

    page.set_open(true);
    page.host.set_content(Canvas::create()).expect("another page");
    page.host.pump_frames(FRAMES as u32).expect("frames");
    assert!(!page.is_open(), "the ComboBox left the tree");
}

/// The layout enters the state, so a handler of the state runs in there.
fn a_handler_may_close_the_list_while_the_layout_opens_it(theme: &Element) {
    let mut page = Combo::new(theme, 20.0, 4);
    count_closed(&page.combo);
    let template = Control::template_root(&page.combo).expect("the template");
    let group = VisualStateManager::visual_state_groups(&template)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some("DropDownStates"))
        .expect("DropDownStates");
    for event in [EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGING, EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED] {
        extern "C" fn close(ctx: *mut c_void, _group: &DependencyObject, _args: &mut RoutedEventArgs) {
            if CLOSE_IN_HANDLER.take() {
                // SAFETY: the ComboBox is alive as long as the group in its template.
                let combo = unsafe { &*ctx.cast::<DependencyObject>() };
                set(combo, PROP_COMBOBOX_ISDROPDOWNOPEN, Value::Bool(false));
            }
        }
        let combo = std::ptr::from_ref::<DependencyObject>(&page.combo).cast_mut().cast();
        add_handler_record(&group, EventIndex(event), close, combo, None, false);

        CLOSED.set(0);
        CLOSE_IN_HANDLER.set(true);
        page.set_open(true);
        page.host.pump_frames(FRAMES as u32).expect("frames");
        assert!(!CLOSE_IN_HANDLER.get(), "event {event} was raised");
        assert!(!page.is_open(), "event {event}");
        assert_eq!(CLOSED.get(), 1, "event {event}");
        assert_eq!(opacity(&page.presenter), 1.0, "event {event}");

        page.open("after a handler closed it");
        page.set_open(false);
        page.host.pump_frames(1).expect("a frame");
    }
}

// ---- a real drag of a tab ----

fn a_tab_fades_while_it_is_dragged(theme: &Element) {
    let (mut host, tab_view) = tab_view(theme);
    let tab = TabView::container_from_index(&tab_view, 1).expect("a tab");
    let root = part(&tab, "LayoutRoot");
    let to_window = UIElement::transform_to_visual(&root, None);
    let (x, y) = (to_window.offset_x + 20.0, to_window.offset_y + 12.0);
    let mut mouse = host.mouse();
    mouse.press(&mut host, x, y).expect("press");
    for step in 1..=4 {
        mouse.move_to(&mut host, x + 4.0 * f64::from(step), y).expect("move");
    }
    assert!(TabViewItem::is_being_dragged(&tab), "the drag started");
    assert_moves("dragged", &film(&mut host, || opacity(&root)), 1.0, 0.52);
    mouse.release(&mut host).expect("release");
    assert!(!TabViewItem::is_being_dragged(&tab), "the drag is over");
    let film = film(&mut host, || opacity(&root));
    assert_moves("dropped", &film, 0.8, 1.0);

    // Dropped on the next tab: all three are at rest in the end.
    mouse.press(&mut host, x, y).expect("press");
    mouse.move_to(&mut host, x + 8.0, y).expect("move");
    mouse.move_to(&mut host, x + 130.0, y).expect("move");
    mouse.release(&mut host).expect("release");
    host.pump_frames(24).expect("frames");
    let tabs = [0, 1, 2].map(|index| TabView::container_from_index(&tab_view, index).expect("a tab"));
    assert_eq!(tabs.map(|tab| opacity(&part(&tab, "LayoutRoot"))), [1.0; 3]);
}

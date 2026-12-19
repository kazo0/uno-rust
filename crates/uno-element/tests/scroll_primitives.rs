//! Scroll primitives (CTRL-01, CTRL-04): `Thumb`, `RepeatButton`, `RangeBase` and their peers,
//! driven through `window_input` and the pump clock, with the ported Uno `RangeBaseTests`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Thumb_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/RangeBase/RangeBaseTests.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::scrolling::{DragCompletedEventArgs, DragDeltaEventArgs, DragStartedEventArgs, Thumb};
use uno_element::{
    Control, EventIndex, Grid, RoutedEventArgs, UIElement, VisualState, VisualStateGroup, VisualStateManager,
    activate, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_THUMB_DRAGCOMPLETED, EVENT_THUMB_DRAGDELTA, EVENT_THUMB_DRAGSTARTED, PROP_CONTROL_BACKGROUND, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_THUMB,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;

fn mouse(kind: InputKind, x: f64, y: f64, pressed: bool) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags)
}

fn send(root: &support::TestRoot, event: InputEvent<'_>) {
    window_input(&root.content_root(), &event).expect("valid input event");
}

/// The current state of `group_name` on the control's template root.
fn current_state(control: &DependencyObject, group_name: &str) -> Option<String> {
    let root = Control::template_root(control)?;
    let group = VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))?;
    VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
}

/// A 200x200 root with `control` (100x40) at (20, 20), laid out with its default style.
fn laid_out(control: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let grid = Grid::create();
    support::set_f64(control, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(control, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    support::set_enum(control, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(control, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        control,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness { left: 20.0, top: 20.0, right: 0.0, bottom: 0.0 },
    );
    support::append_child(&grid, control);
    root.set_content(&grid);
    root.layout().expect("layout");
    root
}

// ---------------------------------------------------------------------------------------------
// Thumb

#[derive(Debug, PartialEq)]
enum Drag {
    Started(DragStartedEventArgs),
    Delta(DragDeltaEventArgs),
    Completed(DragCompletedEventArgs),
}

thread_local! {
    static DRAGS: RefCell<Vec<Drag>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_drag(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let drag = if let Some(started) = args.payload::<DragStartedEventArgs>() {
        Drag::Started(*started)
    } else if let Some(delta) = args.payload::<DragDeltaEventArgs>() {
        Drag::Delta(*delta)
    } else if let Some(completed) = args.payload::<DragCompletedEventArgs>() {
        Drag::Completed(*completed)
    } else {
        return;
    };
    DRAGS.with(|drags| drags.borrow_mut().push(drag));
}

fn take_drags() -> Vec<Drag> {
    DRAGS.with(|drags| std::mem::take(&mut *drags.borrow_mut()))
}

fn laid_out_thumb() -> (support::TestRoot, Strong<DependencyObject>) {
    let thumb = Thumb::create();
    // The generic.xaml `ThumbBackground` brush is not vendored; a local Background makes the
    // template's `Background` border hit-testable as the real brush would.
    thumb
        .set_value(
            PropertyIndex(PROP_CONTROL_BACKGROUND),
            Value::Object(SolidColorBrush::from_string("#FF808080").expect("brush")),
        )
        .expect("Background");
    let root = laid_out(&thumb);
    for event in [EVENT_THUMB_DRAGSTARTED, EVENT_THUMB_DRAGDELTA, EVENT_THUMB_DRAGCOMPLETED] {
        UIElement::add_handler(&thumb, EventIndex(event), record_drag, std::ptr::null_mut(), None, false);
    }
    take_drags();
    (root, thumb)
}

#[test]
fn tracer_dragging_a_templated_thumb_raises_drag_events_and_visits_pressed() {
    let (root, thumb) = laid_out_thumb();
    assert!(Control::template_root(&thumb).is_some(), "the generic.xaml default style applied a template");
    assert_eq!(current_state(&thumb, "CommonStates").as_deref(), Some("Normal"));

    let mut states = Vec::new();
    send(&root, mouse(InputKind::PointerMove, 30.0, 30.0, false));
    states.extend(current_state(&thumb, "CommonStates"));
    send(&root, mouse(InputKind::PointerDown, 30.0, 30.0, true));
    assert!(Thumb::is_dragging(&thumb));
    states.extend(current_state(&thumb, "CommonStates"));
    send(&root, mouse(InputKind::PointerMove, 60.0, 30.0, true));
    send(&root, mouse(InputKind::PointerUp, 60.0, 30.0, false));
    states.extend(current_state(&thumb, "CommonStates"));
    assert!(!Thumb::is_dragging(&thumb));

    assert_eq!(states, ["PointerOver", "Pressed", "PointerOver"]);
    assert_eq!(
        take_drags(),
        [
            // The press point in the parent (Grid at the origin) coordinates.
            Drag::Started(DragStartedEventArgs { horizontal_offset: 30.0, vertical_offset: 30.0 }),
            Drag::Delta(DragDeltaEventArgs { horizontal_change: 30.0, vertical_change: 0.0 }),
            Drag::Completed(DragCompletedEventArgs { horizontal_change: 30.0, vertical_change: 0.0, canceled: false }),
        ]
    );
}

#[test]
fn thumb_is_activatable_and_reports_no_delta_for_an_unmoved_pointer() {
    let thumb = activate("Microsoft.UI.Xaml.Controls.Primitives.Thumb").expect("Thumb activates");
    assert_eq!(thumb.type_index(), TypeIndex(TYPE_THUMB));
    let (root, thumb) = laid_out_thumb();
    send(&root, mouse(InputKind::PointerDown, 30.0, 30.0, true));
    send(&root, mouse(InputKind::PointerMove, 30.0, 30.0, true));
    send(&root, mouse(InputKind::PointerMove, 30.0, 35.0, true));
    send(&root, mouse(InputKind::PointerUp, 30.0, 35.0, false));
    assert_eq!(
        take_drags(),
        [
            Drag::Started(DragStartedEventArgs { horizontal_offset: 30.0, vertical_offset: 30.0 }),
            Drag::Delta(DragDeltaEventArgs { horizontal_change: 0.0, vertical_change: 5.0 }),
            Drag::Completed(DragCompletedEventArgs { horizontal_change: 0.0, vertical_change: 5.0, canceled: false }),
        ],
        "a move to the same position raises no DragDelta (Thumb_Partial.cpp:285)"
    );
    assert!(!Thumb::is_dragging(&thumb));
}

#[test]
fn cancel_drag_completes_with_canceled_and_later_moves_raise_nothing() {
    let (root, thumb) = laid_out_thumb();
    send(&root, mouse(InputKind::PointerDown, 30.0, 30.0, true));
    send(&root, mouse(InputKind::PointerMove, 40.0, 30.0, true));
    Thumb::cancel_drag(&thumb);
    assert!(!Thumb::is_dragging(&thumb));
    send(&root, mouse(InputKind::PointerMove, 50.0, 30.0, true));
    send(&root, mouse(InputKind::PointerUp, 50.0, 30.0, false));
    assert_eq!(
        take_drags(),
        [
            Drag::Started(DragStartedEventArgs { horizontal_offset: 30.0, vertical_offset: 30.0 }),
            Drag::Delta(DragDeltaEventArgs { horizontal_change: 10.0, vertical_change: 0.0 }),
            Drag::Completed(DragCompletedEventArgs { horizontal_change: 10.0, vertical_change: 0.0, canceled: true }),
        ]
    );
    Thumb::cancel_drag(&thumb);
    assert!(take_drags().is_empty(), "CancelDrag outside a drag raises nothing");
}

#[test]
fn disabling_a_dragging_thumb_completes_the_drag_and_goes_to_disabled() {
    let (root, thumb) = laid_out_thumb();
    send(&root, mouse(InputKind::PointerDown, 30.0, 30.0, true));
    thumb.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    assert!(!Thumb::is_dragging(&thumb));
    assert!(!Thumb::is_pointer_over(&thumb));
    assert_eq!(current_state(&thumb, "CommonStates").as_deref(), Some("Disabled"));
    assert_eq!(
        take_drags(),
        [
            Drag::Started(DragStartedEventArgs { horizontal_offset: 30.0, vertical_offset: 30.0 }),
            Drag::Completed(DragCompletedEventArgs { horizontal_change: 0.0, vertical_change: 0.0, canceled: false }),
        ]
    );
}

#[test]
fn ignore_touch_input_skips_touch_presses() {
    let (root, thumb) = laid_out_thumb();
    Thumb::set_ignore_touch_input(&thumb, true);
    let touch = support::pointer_event(InputKind::PointerDown, 7, PointerDeviceKind::Touch, 30.0, 30.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON);
    send(&root, touch);
    assert!(!Thumb::is_dragging(&thumb));
    assert!(take_drags().is_empty());
}

//! KeyTip tests (TREE-06): code-built trees driven through `window_input` and the
//! `AccessKeyManager` API (D-02, D-11, D-17).
//!
//! No upstream KeyTip test file exists at the pinned commits, so these tests are written from
//! WinUI's C++ and say so: `KeyTipManager.cpp` (`ShowAutoKeyTipForElement` :396,
//! `HideAutoKeyTipForElement` :615, `CreatePopup` :785, `Execute` :458), `KeyTip.cpp`,
//! `KeytipAutomaticPlacementAlgorithm.cpp` (`GetKeyTipPosition` :176, `PositionKeyTips` :478)
//! and `generic.xaml`'s `KeyTip*` theme keys.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::access_key_manager;
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_MENU;
use uno_element::{
    AccessKeyDisplayDismissedEventArgs, AccessKeyDisplayRequestedEventArgs, Border, ContentControl,
    EventIndex, FocusState, FrameworkElement, Grid, Panel, Popup, RoutedEventArgs,
    TextBlock, UIElement, UIElementCollection, VisualTreeHelper, prepare_frame, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_KEY_MENU,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_ACCESSKEYDISPLAYDISMISSED, EVENT_UIELEMENT_ACCESSKEYDISPLAYREQUESTED,
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_PADDING,
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBLOCK_FONTFAMILY,
    PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND, PROP_UIELEMENT_ACCESSKEY,
    PROP_UIELEMENT_ISACCESSKEYSCOPE, PROP_UIELEMENT_KEYTIPHORIZONTALOFFSET,
    PROP_UIELEMENT_KEYTIPPLACEMENTMODE, PROP_UIELEMENT_KEYTIPTARGET,
    PROP_UIELEMENT_KEYTIPVERTICALOFFSET, TYPE_BORDER, TYPE_TEXTBLOCK,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;
const VK_MENU: u32 = 18;

const MODE_AUTO: i64 = 0;
const MODE_BOTTOM: i64 = 1;
const MODE_TOP: i64 = 2;
const MODE_LEFT: i64 = 3;
const MODE_RIGHT: i64 = 4;
const MODE_CENTER: i64 = 5;
const MODE_HIDDEN: i64 = 6;

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    element
        .set_value(PropertyIndex(property), Value::F64(value))
        .expect("f64 property");
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

fn set_thickness(element: &DependencyObject, property: u32, thickness: Thickness) {
    element
        .set_value(
            PropertyIndex(property),
            Value::Struct(StructValue::Thickness(thickness)),
        )
        .expect("thickness property");
}

fn set_access_key(element: &DependencyObject, key: &str) {
    element
        .set_value(PropertyIndex(PROP_UIELEMENT_ACCESSKEY), Value::Str(Rc::from(key)))
        .expect("AccessKey");
}

/// A root with the committed fonts installed (KeyTip text is measured through `TextBlock`).
fn key_tip_root(width: f32, height: f32) -> support::TestRoot {
    support::install_committed_fonts();
    support::TestRoot::new(SizeF { width, height }, 1.0)
}

/// Places `element` at a fixed rectangle in its parent's coordinates.
fn place(element: &DependencyObject, x: f64, y: f64, width: f64, height: f64) {
    set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_thickness(
        element,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: x,
            top: y,
            right: 0.0,
            bottom: 0.0,
        },
    );
}

/// A ContentControl with a fixed root-space rectangle and an access key.
fn fixed_control(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    key: &str,
) -> Strong<DependencyObject> {
    let control = ContentControl::create();
    place(&control, x, y, width, height);
    set_access_key(&control, key);
    control
}

/// A Border with a Background (so it is hit-testable) at a fixed rectangle.
fn fixed_border(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::create()),
        )
        .expect("Background");
    place(&border, x, y, width, height);
    border
}

fn key_event(kind: InputKind, key: u32, modifiers: u32, flags: u32) -> InputEvent<'static> {
    InputEvent::new(kind, TS)
        .with_key(key, 0x1E, 1)
        .with_modifiers(modifiers)
        .with_flags(flags)
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) {
    window_input(&root.content_root(), event).expect("valid input event");
}

fn enter_display_mode_with_alt(root: &support::TestRoot) {
    send(
        root,
        &key_event(InputKind::KeyDown, VK_MENU, VIRTUAL_KEY_MODIFIER_MENU, UNO_INPUT_FLAG_KEY_MENU),
    );
    send(root, &key_event(InputKind::KeyUp, VK_MENU, 0, 0));
}

fn prepare(root: &support::TestRoot) {
    prepare_frame(&root.content_root(), 0).expect("prepare frame");
}

fn open_popups(root: &support::TestRoot) -> Vec<Strong<DependencyObject>> {
    VisualTreeHelper::get_open_popups(&root.content_root())
}

/// The KeyTip text shown by a popup: its child `Border`'s child `TextBlock`.
fn key_tip_text(popup: &DependencyObject) -> String {
    let border = Popup::child(popup).expect("KeyTip popup child");
    assert_eq!(border.type_index().0, TYPE_BORDER, "the KeyTip child is a Border");
    let block = Border::child(&border).expect("KeyTip Border child");
    assert_eq!(block.type_index().0, TYPE_TEXTBLOCK, "the KeyTip content is a TextBlock");
    match TextBlock::text(&block) {
        Value::Str(text) => text.to_string(),
        other => panic!("TextBlock.Text = {other:?}"),
    }
}

fn key_tip_popup(root: &support::TestRoot, text: &str) -> Strong<DependencyObject> {
    open_popups(root)
        .into_iter()
        .find(|popup| key_tip_text(popup) == text)
        .unwrap_or_else(|| panic!("no open KeyTip popup showing `{text}`"))
}

fn popup_offset(popup: &DependencyObject) -> (f64, f64) {
    (
        Popup::horizontal_offset(popup),
        Popup::vertical_offset(popup),
    )
}

/// The KeyTip's measured size (`Border.DesiredSize` after the popup root's layout).
fn key_tip_size(popup: &DependencyObject) -> (f64, f64) {
    let border = Popup::child(popup).expect("KeyTip popup child");
    let size = UIElement::desired_size(&border);
    (f64::from(size.width), f64::from(size.height))
}

/// The element's root-space rectangle `(x, y, width, height)`.
fn root_rect(element: &Strong<DependencyObject>) -> (f64, f64, f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x,
        matrix.offset_y,
        f64::from(size.width),
        f64::from(size.height),
    )
}

fn border_color(border: &DependencyObject, property: u32) -> (u8, u8, u8, u8) {
    let brush = match border.get_value(PropertyIndex(property)) {
        Value::Object(brush) => brush,
        other => panic!("brush property = {other:?}"),
    };
    match brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) {
        Value::Struct(StructValue::Color(color)) => (color.a, color.r, color.g, color.b),
        other => panic!("SolidColorBrush.Color = {other:?}"),
    }
}

// ---- Task 1 tracer ----

#[test]
fn tracer_display_mode_shows_key_tip_popup_beside_each_owner_and_exit_removes_them() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let control_a = fixed_control(40.0, 40.0, 80.0, 40.0, "A");
    let control_b = fixed_control(200.0, 40.0, 80.0, 40.0, "B");
    for control in [&control_a, &control_b] {
        set_enum(control, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
        support::append_child(&grid, control);
    }
    root.set_content(&grid);
    assert!(UIElement::focus(&control_a, FocusState::Programmatic));

    enter_display_mode_with_alt(&root);
    assert!(access_key_manager::is_display_mode_enabled());
    prepare(&root);

    let popups = open_popups(&root);
    assert_eq!(popups.len(), 2, "one KeyTip popup per access-key owner");
    let mut texts: Vec<String> = popups.iter().map(|popup| key_tip_text(popup)).collect();
    texts.sort();
    assert_eq!(texts, vec!["A".to_owned(), "B".to_owned()]);

    for (key, owner) in [("A", &control_a), ("B", &control_b)] {
        let popup = key_tip_popup(&root, key);
        let border = Popup::child(&popup).expect("KeyTip Border");
        // The Light dictionary KeyTipBackground constant (#FF767676, generic.xaml:4937).
        assert_eq!(
            border_color(&border, PROP_BORDER_BACKGROUND),
            (0xFF, 0x76, 0x76, 0x76),
            "the Light theme KeyTip background"
        );
        let (owner_x, owner_y, owner_w, owner_h) = root_rect(owner);
        let (keytip_w, keytip_h) = key_tip_size(&popup);
        assert!(
            keytip_w > 0.0 && keytip_h > 0.0,
            "the KeyTip Border/TextBlock measured its text"
        );
        let (left, top) = popup_offset(&popup);
        assert!(
            (left - (owner_x + owner_w / 2.0 - keytip_w / 2.0)).abs() < 1e-3,
            "the KeyTip is centred under its owner: left {left}, owner {owner_x}..{}",
            owner_x + owner_w
        );
        assert!(
            (top - (owner_y + owner_h)).abs() < 1e-3,
            "the KeyTip is below its owner: top {top}, owner bottom {}",
            owner_y + owner_h
        );
        assert!(
            left >= 0.0
                && left + keytip_w <= 400.0 + 1e-3
                && top >= 0.0
                && top + keytip_h <= 300.0 + 1e-3,
            "the KeyTip is inside the root"
        );
    }

    access_key_manager::exit_display_mode();
    assert!(!access_key_manager::is_display_mode_enabled());
    assert!(
        open_popups(&root).is_empty(),
        "no KeyTip popup remains after display mode ends"
    );
}

// ---- Task 2 helpers ----

thread_local! {
    static REQUESTED: RefCell<Vec<(usize, String)>> = const { RefCell::new(Vec::new()) };
    static DISMISSED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static PRESSED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn take_requested() -> Vec<(usize, String)> {
    REQUESTED.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn take_dismissed() -> Vec<usize> {
    DISMISSED.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn take_pressed() -> Vec<usize> {
    PRESSED.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn record_requested(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let pressed_keys = args
        .payload::<AccessKeyDisplayRequestedEventArgs>()
        .expect("AccessKeyDisplayRequestedEventArgs payload")
        .pressed_keys()
        .to_owned();
    REQUESTED.with(|log| log.borrow_mut().push((addr(sender), pressed_keys)));
}

extern "C" fn record_dismissed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    assert!(args.payload::<AccessKeyDisplayDismissedEventArgs>().is_some());
    DISMISSED.with(|log| log.borrow_mut().push(addr(sender)));
}

extern "C" fn record_pressed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    PRESSED.with(|log| log.borrow_mut().push(addr(sender)));
}

fn watch_access_key(element: &Strong<DependencyObject>) {
    UIElement::add_handler(
        element,
        EventIndex(EVENT_UIELEMENT_ACCESSKEYDISPLAYREQUESTED),
        record_requested,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        element,
        EventIndex(EVENT_UIELEMENT_ACCESSKEYDISPLAYDISMISSED),
        record_dismissed,
        std::ptr::null_mut(),
        None,
        false,
    );
}

fn character(text: &str) -> InputEvent<'_> {
    InputEvent::new(InputKind::Character, TS).with_text(text)
}

fn pointer_down(root: &support::TestRoot, x: f64, y: f64) {
    let event = support::pointer_event(
        InputKind::PointerDown,
        1,
        PointerDeviceKind::Mouse,
        x,
        y,
        TS,
    )
    .with_flags(UNO_INPUT_FLAG_LEFT_BUTTON | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_CONTACT);
    send(root, &event);
}

fn popup_rect(popup: &DependencyObject) -> (f64, f64, f64, f64) {
    let (left, top) = popup_offset(popup);
    let (width, height) = key_tip_size(popup);
    (left, top, width, height)
}

fn rects_intersect(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

fn assert_inside_root(rect: (f64, f64, f64, f64), width: f64, height: f64) {
    assert!(
        rect.0 >= -1e-3
            && rect.1 >= -1e-3
            && rect.0 + rect.2 <= width + 1e-3
            && rect.1 + rect.3 <= height + 1e-3,
        "KeyTip rect {rect:?} is inside the {width}x{height} root"
    );
}

fn thickness_prop(element: &DependencyObject, property: u32) -> Thickness {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        other => panic!("Thickness property = {other:?}"),
    }
}

// ---- Task 2 behaviours ----

#[test]
fn explicit_modes_place_keytip_top_bottom_left_right_center() {
    for (mode, name) in [
        (MODE_BOTTOM, "Bottom"),
        (MODE_TOP, "Top"),
        (MODE_LEFT, "Left"),
        (MODE_RIGHT, "Right"),
        (MODE_CENTER, "Center"),
    ] {
        let root = key_tip_root(400.0, 300.0);
        let grid = Grid::create();
        let owner = fixed_control(100.0, 100.0, 80.0, 40.0, "A");
        set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, mode);
        support::append_child(&grid, &owner);
        root.set_content(&grid);
        assert!(UIElement::focus(&owner, FocusState::Programmatic));

        enter_display_mode_with_alt(&root);
        prepare(&root);
        let popup = key_tip_popup(&root, "A");
        let (width, height) = key_tip_size(&popup);
        assert!(width > 0.0 && height > 0.0, "the KeyTip measured its text");
        let (left, top) = popup_offset(&popup);
        let (owner_x, owner_y, owner_w, owner_h) = root_rect(&owner);
        let (expected_left, expected_top) = match mode {
            MODE_BOTTOM => (owner_x + owner_w / 2.0 - width / 2.0, owner_y + owner_h),
            MODE_TOP => (owner_x + owner_w / 2.0 - width / 2.0, owner_y - height),
            MODE_LEFT => (owner_x - width, owner_y + owner_h / 2.0 - height / 2.0),
            MODE_RIGHT => (owner_x + owner_w, owner_y + owner_h / 2.0 - height / 2.0),
            MODE_CENTER => (
                owner_x + owner_w / 2.0 - width / 2.0,
                owner_y + owner_h / 2.0 - height / 2.0,
            ),
            _ => unreachable!(),
        };
        assert!(
            (left - expected_left).abs() < 1e-3 && (top - expected_top).abs() < 1e-3,
            "{name} placement: got ({left}, {top}), expected ({expected_left}, {expected_top})"
        );
        assert_inside_root((left, top, width, height), 400.0, 300.0);
        access_key_manager::exit_display_mode();
    }
}

#[test]
fn offsets_shift_keytip_for_each_mode() {
    // Bottom with horizontal +5 and vertical -2.
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(100.0, 100.0, 80.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
    set_f64(&owner, PROP_UIELEMENT_KEYTIPHORIZONTALOFFSET, 5.0);
    set_f64(&owner, PROP_UIELEMENT_KEYTIPVERTICALOFFSET, -2.0);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (width, _height) = key_tip_size(&popup);
    let (left, top) = popup_offset(&popup);
    assert!((left - (140.0 - width / 2.0 + 5.0)).abs() < 1e-3, "bottom horizontal offset");
    assert!((top - 138.0).abs() < 1e-3, "bottom vertical offset");
    access_key_manager::exit_display_mode();

    // Right with horizontal +7 and vertical -3.
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(100.0, 100.0, 80.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_RIGHT);
    set_f64(&owner, PROP_UIELEMENT_KEYTIPHORIZONTALOFFSET, 7.0);
    set_f64(&owner, PROP_UIELEMENT_KEYTIPVERTICALOFFSET, -3.0);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (_width, height) = key_tip_size(&popup);
    let (left, top) = popup_offset(&popup);
    assert!((left - 187.0).abs() < 1e-3, "right horizontal offset");
    assert!((top - (120.0 - height / 2.0 - 3.0)).abs() < 1e-3, "right vertical offset");
    access_key_manager::exit_display_mode();
}

#[test]
fn key_tip_target_places_keytip_relative_to_target() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(10.0, 10.0, 20.0, 20.0, "A");
    let target = fixed_border(200.0, 150.0, 60.0, 30.0);
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
    owner
        .set_value(
            PropertyIndex(PROP_UIELEMENT_KEYTIPTARGET),
            Value::Object(target.clone()),
        )
        .expect("KeyTipTarget");
    support::append_child(&grid, &owner);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (width, _height) = key_tip_size(&popup);
    let (left, top) = popup_offset(&popup);
    assert!(
        (left - (230.0 - width / 2.0)).abs() < 1e-3,
        "centred under the KeyTipTarget: left {left}"
    );
    assert!((top - 180.0).abs() < 1e-3, "below the KeyTipTarget: top {top}");
    access_key_manager::exit_display_mode();
}

#[test]
fn hidden_placement_mode_shows_no_popup_and_events_still_fire() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(100.0, 100.0, 80.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_HIDDEN);
    watch_access_key(&owner);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    assert!(UIElement::focus(&owner, FocusState::Programmatic));

    enter_display_mode_with_alt(&root);
    assert_eq!(
        take_requested(),
        vec![(addr(&owner), String::new())],
        "AccessKeyDisplayRequested still fires for a Hidden KeyTip"
    );
    prepare(&root);
    assert!(open_popups(&root).is_empty(), "Hidden shows no KeyTip popup");
    assert!(access_key_manager::is_display_mode_enabled());
    access_key_manager::exit_display_mode();
    assert_eq!(take_dismissed(), vec![addr(&owner)]);
}

#[test]
fn keytip_stays_inside_root_near_each_edge() {
    // Right edge: Bottom placement is clamped to the root's right bound.
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(390.0, 100.0, 10.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (width, height) = key_tip_size(&popup);
    let (left, top) = popup_offset(&popup);
    assert!((left + width - 400.0).abs() < 1e-3, "clamped to the right edge: {left} + {width}");
    assert_inside_root((left, top, width, height), 400.0, 300.0);
    access_key_manager::exit_display_mode();

    // Top edge.
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(100.0, 0.0, 80.0, 10.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_TOP);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (width, height) = key_tip_size(&popup);
    let (left, top) = popup_offset(&popup);
    assert_eq!(top, 0.0, "clamped to the top edge");
    assert_inside_root((left, top, width, height), 400.0, 300.0);
    access_key_manager::exit_display_mode();

    // Bottom edge.
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(100.0, 290.0, 80.0, 10.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (width, height) = key_tip_size(&popup);
    let (left, top) = popup_offset(&popup);
    assert!((top + height - 300.0).abs() < 1e-3, "clamped to the bottom edge");
    assert_inside_root((left, top, width, height), 400.0, 300.0);
    access_key_manager::exit_display_mode();

    // Left edge.
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(5.0, 100.0, 80.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_LEFT);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (width, height) = key_tip_size(&popup);
    let (left, top) = popup_offset(&popup);
    assert_eq!(left, 0.0, "clamped to the left edge");
    assert_inside_root((left, top, width, height), 400.0, 300.0);
    access_key_manager::exit_display_mode();
}

#[test]
fn multi_char_keys_narrow_and_trim_pressed_prefix() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let ab = fixed_control(40.0, 40.0, 60.0, 24.0, "AB");
    let ac = fixed_control(140.0, 40.0, 60.0, 24.0, "AC");
    let d = fixed_control(240.0, 40.0, 60.0, 24.0, "D");
    for control in [&ab, &ac, &d] {
        set_enum(control, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
        support::append_child(&grid, control);
    }
    root.set_content(&grid);
    assert!(UIElement::focus(&d, FocusState::Programmatic));

    enter_display_mode_with_alt(&root);
    prepare(&root);
    let mut texts: Vec<String> = open_popups(&root).iter().map(|popup| key_tip_text(popup)).collect();
    texts.sort();
    assert_eq!(texts, vec!["AB".to_owned(), "AC".to_owned(), "D".to_owned()]);

    // Typing "a" narrows: AB and AC keep a KeyTip showing the unpressed remainder, D's is gone.
    send(&root, &character("a"));
    prepare(&root);
    let mut texts: Vec<String> = open_popups(&root).iter().map(|popup| key_tip_text(popup)).collect();
    texts.sort();
    assert_eq!(texts, vec!["B".to_owned(), "C".to_owned()]);
    assert!(access_key_manager::is_display_mode_enabled());

    // Typing "b" completes AB and exits display mode: no KeyTip remains.
    send(&root, &character("b"));
    prepare(&root);
    assert!(open_popups(&root).is_empty());
    assert!(!access_key_manager::is_display_mode_enabled());
}

#[test]
fn entering_scope_closes_old_keytips_and_shows_new() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let panel = Grid::create();
    place(&panel, 20.0, 20.0, 200.0, 100.0);
    panel
        .set_value(PropertyIndex(PROP_UIELEMENT_ISACCESSKEYSCOPE), Value::Bool(true))
        .expect("IsAccessKeyScope");
    set_access_key(&panel, "F");
    let child_n = fixed_control(10.0, 10.0, 60.0, 24.0, "N");
    let child_o = fixed_control(100.0, 10.0, 60.0, 24.0, "O");
    support::append_child(&panel, &child_n);
    support::append_child(&panel, &child_o);
    let sibling_e = fixed_control(40.0, 200.0, 60.0, 24.0, "E");
    for control in [&panel, &child_n, &child_o, &sibling_e] {
        set_enum(control, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
    }
    support::append_child(&grid, &panel);
    support::append_child(&grid, &sibling_e);
    root.set_content(&grid);
    assert!(UIElement::focus(&sibling_e, FocusState::Programmatic));

    enter_display_mode_with_alt(&root);
    prepare(&root);
    let mut texts: Vec<String> = open_popups(&root).iter().map(|popup| key_tip_text(popup)).collect();
    texts.sort();
    assert_eq!(texts, vec!["E".to_owned(), "F".to_owned()], "the root scope's KeyTips");

    // Typing "f" enters the panel scope: the old KeyTips close and N/O show.
    send(&root, &character("f"));
    prepare(&root);
    let mut texts: Vec<String> = open_popups(&root).iter().map(|popup| key_tip_text(popup)).collect();
    texts.sort();
    assert_eq!(texts, vec!["N".to_owned(), "O".to_owned()], "the new scope's KeyTips");
    assert!(access_key_manager::is_display_mode_enabled());
    access_key_manager::exit_display_mode();
    assert!(open_popups(&root).is_empty());
}

#[test]
fn disabled_key_tips_show_none_and_events_unchanged() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let control_a = fixed_control(40.0, 40.0, 80.0, 40.0, "A");
    let control_b = fixed_control(200.0, 40.0, 80.0, 40.0, "B");
    for control in [&control_a, &control_b] {
        set_enum(control, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
        watch_access_key(control);
        support::append_child(&grid, control);
    }
    root.set_content(&grid);
    assert!(UIElement::focus(&control_a, FocusState::Programmatic));

    access_key_manager::set_are_key_tips_enabled(false);
    enter_display_mode_with_alt(&root);
    assert!(access_key_manager::is_display_mode_enabled());
    let mut requested = take_requested();
    requested.sort();
    let mut expected = vec![
        (addr(&control_a), String::new()),
        (addr(&control_b), String::new()),
    ];
    expected.sort();
    assert_eq!(requested, expected, "the access-key events are unchanged");
    prepare(&root);
    assert!(open_popups(&root).is_empty(), "no KeyTip is shown when disabled");
    access_key_manager::exit_display_mode();

    // Turning the flag back on shows KeyTips again; turning it off while shown closes them.
    access_key_manager::set_are_key_tips_enabled(true);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    assert_eq!(open_popups(&root).len(), 2);
    access_key_manager::set_are_key_tips_enabled(false);
    assert!(open_popups(&root).is_empty(), "disabling clears the shown KeyTips");
    assert!(access_key_manager::is_display_mode_enabled());
    access_key_manager::exit_display_mode();
}

#[test]
fn press_over_keytip_exits_display_mode_and_reaches_element_under() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let under = fixed_border(0.0, 0.0, 400.0, 300.0);
    UIElement::add_handler(
        &under,
        EventIndex(uno_meta::tables::EVENT_UIELEMENT_POINTERPRESSED),
        record_pressed,
        std::ptr::null_mut(),
        None,
        false,
    );
    let owner = fixed_control(100.0, 60.0, 80.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
    support::append_child(&grid, &under);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    assert!(UIElement::focus(&owner, FocusState::Programmatic));

    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (left, top, width, height) = popup_rect(&popup);
    let point = (left + width / 2.0, top + height / 2.0);
    assert!(
        point.1 > 100.0,
        "the press point is covered by the KeyTip popup (below the owner)"
    );

    pointer_down(&root, point.0, point.1);
    assert!(!access_key_manager::is_display_mode_enabled(), "the press exits display mode");
    assert!(open_popups(&root).is_empty(), "the KeyTip popup is closed");
    assert_eq!(
        take_pressed(),
        vec![addr(&under)],
        "the press reaches the element under the KeyTip"
    );
}

#[test]
fn owner_removed_from_tree_closes_keytip_without_leak() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let control_a = fixed_control(40.0, 40.0, 80.0, 40.0, "A");
    let control_b = fixed_control(200.0, 40.0, 80.0, 40.0, "B");
    for control in [&control_a, &control_b] {
        set_enum(control, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
        support::append_child(&grid, control);
    }
    root.set_content(&grid);
    assert!(UIElement::focus(&control_a, FocusState::Programmatic));

    enter_display_mode_with_alt(&root);
    prepare(&root);
    assert_eq!(open_popups(&root).len(), 2);
    let popup_a = key_tip_popup(&root, "A");
    let weak_popup = popup_a.downgrade();
    drop(popup_a);
    let weak_owner = control_a.downgrade();

    let children = Panel::children(&grid).expect("grid children");
    assert!(UIElementCollection::remove(&children, &Value::Object(control_a.clone())));
    drop(control_a);
    prepare(&root);

    let popups = open_popups(&root);
    assert_eq!(popups.len(), 1, "only B's KeyTip remains");
    assert_eq!(key_tip_text(&popups[0]), "B");
    assert!(
        weak_popup.upgrade().is_none(),
        "the removed owner's KeyTip popup is freed"
    );
    assert!(
        weak_owner.upgrade().is_none(),
        "the KeyTip manager holds no strong reference to the removed owner"
    );
    access_key_manager::exit_display_mode();
    assert!(open_popups(&root).is_empty());
}

#[test]
fn content_root_dropped_during_display_mode_closes_keytip_without_leak() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let control_a = fixed_control(40.0, 40.0, 80.0, 40.0, "A");
    let control_b = fixed_control(200.0, 40.0, 80.0, 40.0, "B");
    for control in [&control_a, &control_b] {
        set_enum(control, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
        support::append_child(&grid, control);
    }
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popups = open_popups(&root);
    assert_eq!(popups.len(), 2);
    let weak_popups: Vec<_> = popups.iter().map(|popup| popup.downgrade()).collect();
    let held = popups[0].clone();
    drop(popups);
    let weak_owners = [control_a.downgrade(), control_b.downgrade()];

    drop(control_a);
    drop(control_b);
    drop(grid);
    drop(root);

    assert!(!Popup::is_open(&held), "the dropped root closes its KeyTip popups");
    drop(held);
    for weak in weak_popups {
        assert!(weak.upgrade().is_none(), "no KeyTip popup outlives the content root");
    }
    for weak in weak_owners {
        assert!(weak.upgrade().is_none(), "no KeyTip entry outlives the content root");
    }
}

#[test]
fn owner_moved_by_layout_moves_keytip_on_next_pass() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(40.0, 40.0, 80.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (width, _height) = key_tip_size(&popup);
    let (old_left, old_top) = popup_offset(&popup);
    assert!((old_left - (80.0 - width / 2.0)).abs() < 1e-3);
    assert!((old_top - 80.0).abs() < 1e-3);

    set_thickness(
        &owner,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 160.0,
            top: 120.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (new_left, new_top) = popup_offset(&popup);
    assert!((new_left - (200.0 - width / 2.0)).abs() < 1e-3, "follows the moved owner horizontally");
    assert!((new_top - 160.0).abs() < 1e-3, "follows the moved owner vertically");
    access_key_manager::exit_display_mode();
}

#[test]
fn dark_theme_owner_uses_default_dictionary_constants() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    set_enum(&grid, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    let owner = fixed_control(40.0, 40.0, 80.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_BOTTOM);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    assert_eq!(FrameworkElement::actual_theme(&owner), 2, "the owner is in the Dark theme");

    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let border = Popup::child(&popup).expect("KeyTip Border");
    let block = Border::child(&border).expect("KeyTip TextBlock");
    // Default dictionary constants (generic.xaml:1010-1012 -> :244/:273/:276 -> :223/:224).
    assert_eq!(border_color(&border, PROP_BORDER_BACKGROUND), (0xFF, 0x76, 0x76, 0x76));
    assert_eq!(border_color(&border, PROP_BORDER_BORDERBRUSH), (0x00, 0x00, 0x00, 0x00));
    assert_eq!(border_color(&block, PROP_TEXTBLOCK_FOREGROUND), (0xFF, 0xFF, 0xFF, 0xFF));
    assert_eq!(
        thickness_prop(&border, PROP_BORDER_BORDERTHICKNESS),
        Thickness { left: 1.0, top: 1.0, right: 1.0, bottom: 1.0 }
    );
    assert_eq!(
        thickness_prop(&border, PROP_BORDER_PADDING),
        Thickness { left: 4.0, top: 4.0, right: 4.0, bottom: 4.0 }
    );
    match block.get_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE)) {
        Value::F64(size) => assert_eq!(size, 12.0),
        other => panic!("FontSize = {other:?}"),
    }
    match block.get_value(PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY)) {
        Value::Object(family) => {
            assert_eq!(uno_element::FontFamily::source(&family).as_deref(), Some("XamlAutoFontFamily"))
        }
        other => panic!("FontFamily = {other:?}"),
    }
    access_key_manager::exit_display_mode();
}

#[test]
fn auto_placement_avoids_focusable_and_keytip_occlusion() {
    let root = key_tip_root(600.0, 400.0);
    let grid = Grid::create();
    let owner_a = fixed_control(100.0, 100.0, 80.0, 40.0, "A");
    let owner_b = fixed_control(300.0, 100.0, 80.0, 40.0, "B");
    let focusable_c = fixed_control(100.0, 150.0, 80.0, 40.0, "");
    for control in [&owner_a, &owner_b, &focusable_c] {
        set_enum(control, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_AUTO);
        support::append_child(&grid, control);
    }
    root.set_content(&grid);
    assert!(UIElement::focus(&owner_a, FocusState::Programmatic));

    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup_a = key_tip_popup(&root, "A");
    let popup_b = key_tip_popup(&root, "B");
    let rect_a = popup_rect(&popup_a);
    let rect_b = popup_rect(&popup_b);
    let rect_c = root_rect(&focusable_c);
    let rect_owner_a = root_rect(&owner_a);
    let rect_owner_b = root_rect(&owner_b);

    assert!(
        rect_a.1 + rect_a.3 <= 100.0 + 1e-3,
        "A's KeyTip is above A (its Bottom is occupied by the focusable C): {rect_a:?}"
    );
    assert!(
        rect_b.1 >= 140.0 - 1e-3,
        "B's KeyTip is below B (nothing occupies its Bottom): {rect_b:?}"
    );
    assert!(!rects_intersect(rect_a, rect_c), "A's KeyTip does not occlude the focusable element");
    assert!(!rects_intersect(rect_b, rect_c), "B's KeyTip does not occlude the focusable element");
    assert!(!rects_intersect(rect_a, rect_owner_a) && !rects_intersect(rect_b, rect_owner_b));
    assert!(!rects_intersect(rect_a, rect_b), "the two KeyTips do not overlap");
    access_key_manager::exit_display_mode();
}

#[test]
fn right_to_left_mirrors_left_right_and_horizontal_offset() {
    let root = key_tip_root(400.0, 300.0);
    let grid = Grid::create();
    let owner = fixed_control(100.0, 100.0, 80.0, 40.0, "A");
    set_enum(&owner, PROP_UIELEMENT_KEYTIPPLACEMENTMODE, MODE_RIGHT);
    set_enum(&owner, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    set_f64(&owner, PROP_UIELEMENT_KEYTIPHORIZONTALOFFSET, 5.0);
    support::append_child(&grid, &owner);
    root.set_content(&grid);

    enter_display_mode_with_alt(&root);
    prepare(&root);
    let popup = key_tip_popup(&root, "A");
    let (width, height) = key_tip_size(&popup);
    let (left, top) = popup_offset(&popup);
    assert!(
        (left - (100.0 - width - 5.0)).abs() < 1e-3,
        "Right in RTL places the KeyTip on the visual left and negates the offset: left {left}"
    );
    assert!((top - (120.0 - height / 2.0)).abs() < 1e-3);
    access_key_manager::exit_display_mode();
}

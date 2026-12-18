//! KeyTip tests (TREE-06): code-built trees driven through `window_input` and the
//! `AccessKeyManager` API (D-02, D-11, D-17).
//!
//! No upstream KeyTip test file exists at the pinned commits, so these tests are written from
//! WinUI's C++ and say so: `KeyTipManager.cpp` (`ShowAutoKeyTipForElement` :396,
//! `HideAutoKeyTipForElement` :615, `CreatePopup` :785, `Execute` :458), `KeyTip.cpp`,
//! `KeytipAutomaticPlacementAlgorithm.cpp` (`GetKeyTipPosition` :176, `PositionKeyTips` :478)
//! and `generic.xaml`'s `KeyTip*` theme keys.

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::access_key_manager;
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_MENU;
use uno_element::{
    Border, ContentControl, FocusState, Grid, Popup, TextBlock, UIElement, VisualTreeHelper,
    prepare_frame, window_input,
};
use uno_host::input_event::{InputEvent, InputKind, UNO_INPUT_FLAG_KEY_MENU};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SOLIDCOLORBRUSH_COLOR, PROP_UIELEMENT_ACCESSKEY,
    PROP_UIELEMENT_KEYTIPPLACEMENTMODE, TYPE_BORDER, TYPE_TEXTBLOCK,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;
const VK_MENU: u32 = 18;

const MODE_BOTTOM: i64 = 1;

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

/// A ContentControl with a fixed root-space rectangle and an access key.
fn fixed_control(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    key: &str,
) -> Strong<DependencyObject> {
    let control = ContentControl::create();
    set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, width);
    set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    set_enum(&control, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&control, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_thickness(
        &control,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: x,
            top: y,
            right: 0.0,
            bottom: 0.0,
        },
    );
    set_access_key(&control, key);
    control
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

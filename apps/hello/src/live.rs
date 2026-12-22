//! What only the live Win32 window adds to the combined scene.

use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, Canvas, ContentControl, EventIndex, FocusState, PointerDeviceType, PointerRoutedEventArgs,
    RoutedEventArgs, SampleEdit, TextBlock, UIElement,
};
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
    PROP_BORDER_BACKGROUND, PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND,
    PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND, PROP_UIELEMENT_ISTABSTOP,
    PROP_UIELEMENT_TABINDEX, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::Thickness;

use crate::scene::{append, border, image, place, set, size, solid};

/// The color the recolor check switches the shared brush to.
pub const RECOLOR: u32 = 0xFFD8_1B60;

/// The live window's animated GIF (G-03-2): a 56x40 multi-frame GIF arranged in the free
/// bottom-left corner of the root Grid. Kept out of `combined_scene` because that scene is the
/// Uno-oracle golden and the recolor check counts re-recorded elements.
pub fn add_animated_gif(root: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let image = image("ms-appx:///Assets/Formats/animated.gif", 2);
    set(&image, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&image, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(2));
    append(root, &image);
    image
}

const POINTER_MOVED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERMOVED);
const POINTER_PRESSED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERPRESSED);
const POINTER_RELEASED: EventIndex = EventIndex(EVENT_UIELEMENT_POINTERRELEASED);

/// The live pointer inspector's state, reached from the `extern "C"` handlers through their ctx.
struct PointerInspector {
    text: Strong<DependencyObject>,
    borders: [Strong<DependencyObject>; 3],
    normal: Strong<DependencyObject>,
    highlights: [Strong<DependencyObject>; 3],
}

impl PointerInspector {
    fn index_of(&self, sender: &DependencyObject) -> Option<usize> {
        let sender = sender as *const DependencyObject as usize;
        self.borders
            .iter()
            .position(|border| &**border as *const DependencyObject as usize == sender)
    }

    fn highlight(&self, index: usize) {
        set(
            &self.borders[index],
            PROP_BORDER_BACKGROUND,
            Value::Object(self.highlights[index].clone()),
        );
    }

    fn restore(&self, index: usize) {
        set(
            &self.borders[index],
            PROP_BORDER_BACKGROUND,
            Value::Object(self.normal.clone()),
        );
    }

    fn update_text(&self, args: &RoutedEventArgs) {
        let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>() else {
            return;
        };
        let pointer = pointer_args.pointer();
        let point = pointer_args.get_current_point(None);
        let properties = point.properties;
        let device = match pointer.device_type {
            PointerDeviceType::Touch => "Touch",
            PointerDeviceType::Pen => "Pen",
            PointerDeviceType::Mouse => "Mouse",
        };
        let text = format!(
            "{device} id={} ({:.1},{:.1}) p={:.2} tilt=({:.0},{:.0}) L={} R={} M={} barrel={} eraser={}",
            pointer.pointer_id,
            point.position.x,
            point.position.y,
            properties.pressure,
            properties.x_tilt,
            properties.y_tilt,
            properties.is_left_button_pressed,
            properties.is_right_button_pressed,
            properties.is_middle_button_pressed,
            properties.is_barrel_button_pressed,
            properties.is_eraser,
        );
        let _ = TextBlock::set_text(&self.text, Value::Str(std::rc::Rc::from(text.as_str())));
    }
}

extern "C" fn on_inspector_pressed(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    // SAFETY: ctx is the leaked Box<PointerInspector> created by add_pointer_inspector.
    let inspector = unsafe { &*(ctx as *const PointerInspector) };
    if let Some(index) = inspector.index_of(sender) {
        inspector.highlight(index);
    }
    inspector.update_text(args);
}

extern "C" fn on_inspector_released(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    // SAFETY: ctx is the leaked Box<PointerInspector> created by add_pointer_inspector.
    let inspector = unsafe { &*(ctx as *const PointerInspector) };
    if let Some(index) = inspector.index_of(sender) {
        inspector.restore(index);
    }
    inspector.update_text(args);
}

extern "C" fn on_inspector_moved(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    // SAFETY: ctx is the leaked Box<PointerInspector> created by add_pointer_inspector.
    let inspector = unsafe { &*(ctx as *const PointerInspector) };
    inspector.update_text(args);
}

/// The live window's pointer inspector (D-03, plan 05-09): three Borders that change Background
/// while a pointer is pressed on them, and a TextBlock showing the last pointer's device type,
/// id, position, pressure, tilt and button state. Kept out of `combined_scene` so the golden
/// and recolor checks are untouched.
pub fn add_pointer_inspector(root: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let panel = Canvas::create();
    size(&panel, 216.0, 60.0);
    set(&panel, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&panel, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    set(
        &panel,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Value::Struct(StructValue::Thickness(Thickness {
            left: 100.0,
            top: 176.0,
            right: 0.0,
            bottom: 0.0,
        })),
    );
    set(&panel, PROP_PANEL_BACKGROUND, Value::Object(solid(0xE6FF_FFFF)));

    let normal = solid(0xFF80_8080);
    let mut borders = Vec::with_capacity(3);
    let mut highlights = Vec::with_capacity(3);
    for index in 0..3 {
        let border = border(60.0, 24.0, normal.clone());
        place(&panel, &border, 4.0 + index as f64 * 68.0, 4.0);
        borders.push(border);
        highlights.push(solid(0xFF1E_88E5));
    }
    let text = TextBlock::create();
    TextBlock::set_text(&text, Value::Str(std::rc::Rc::from("pointer: none"))).expect("Text");
    set(&text, PROP_TEXTBLOCK_FONTSIZE, Value::F64(9.0));
    set(&text, PROP_TEXTBLOCK_FOREGROUND, Value::Object(solid(0xFF1A_1A1A)));
    set(&text, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(208.0));
    place(&panel, &text, 4.0, 32.0);

    append(root, &panel);

    let inspector = Box::leak(Box::new(PointerInspector {
        text,
        borders: match borders.try_into() {
            Ok(array) => array,
            Err(_) => unreachable!("three borders were pushed"),
        },
        normal,
        highlights: match highlights.try_into() {
            Ok(array) => array,
            Err(_) => unreachable!("three highlights were pushed"),
        },
    }));
    let ctx = inspector as *mut PointerInspector as *mut c_void;
    for border in &inspector.borders {
        UIElement::add_handler(border, POINTER_PRESSED, on_inspector_pressed, ctx, None, false);
        UIElement::add_handler(border, POINTER_RELEASED, on_inspector_released, ctx, None, false);
        UIElement::add_handler(border, POINTER_MOVED, on_inspector_moved, ctx, None, false);
    }
    UIElement::add_handler(root, POINTER_MOVED, on_inspector_moved, ctx, None, false);
    panel
}

/// Pointer-press handler that focuses the element its `ctx` points at (a leaked
/// `Strong<DependencyObject>` created by [`add_ime_sample`]): controls call
/// `Focus(FocusState::Pointer)` themselves on interaction (`ButtonBase.mux.cs:575`).
extern "C" fn on_focus_on_press(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // SAFETY: ctx is the leaked Strong<DependencyObject> for the focusable element, which lives
    // for the process lifetime.
    let element = unsafe { &*(ctx as *const Strong<DependencyObject>) };
    let _ = UIElement::focus(element, FocusState::Pointer);
}

fn label(text: &str, font_size: f64) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    TextBlock::set_text(&block, Value::Str(std::rc::Rc::from(text))).expect("Text");
    set(&block, PROP_TEXTBLOCK_FONTSIZE, Value::F64(font_size));
    set(&block, PROP_TEXTBLOCK_FOREGROUND, Value::Object(solid(0xFF1A_1A1A)));
    block
}

fn focusable(control: &Strong<DependencyObject>, tab_index: i32, left: f64, top: f64) {
    set(control, PROP_UIELEMENT_ISTABSTOP, Value::Bool(true));
    set(control, PROP_UIELEMENT_TABINDEX, Value::I32(tab_index));
    set(control, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, Value::Bool(true));
    set(control, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    set(control, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(24.0));
    set(control, PROP_CANVAS_LEFT, Value::F64(left));
    set(control, PROP_CANVAS_TOP, Value::F64(top));
}

/// The live window's IME sample (D-06, D-07, plan 05-16): a `SampleEdit` below the pointer
/// inspector, a short label, and a second focusable control so Tab can move focus away and
/// back. Both focusable controls enable the system focus rectangle and focus on click. Kept out
/// of `combined_scene` so the golden and recolor checks are untouched.
pub fn add_ime_sample(root: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let panel = Canvas::create();
    size(&panel, 216.0, 72.0);
    set(&panel, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&panel, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    set(
        &panel,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Value::Struct(StructValue::Thickness(Thickness {
            left: 100.0,
            top: 244.0,
            right: 0.0,
            bottom: 0.0,
        })),
    );
    set(&panel, PROP_PANEL_BACKGROUND, Value::Object(solid(0xE6FF_FFFF)));
    place(&panel, &label("IME sample edit (click or Tab):", 9.0), 4.0, 4.0);

    let edit = SampleEdit::new();
    let edit_element = edit.element();
    focusable(&edit_element, 0, 4.0, 20.0);
    append(&panel, &edit_element);
    let edit_ctx = Box::leak(Box::new(edit_element.clone())) as *mut Strong<DependencyObject>;
    UIElement::add_handler(
        &edit_element,
        POINTER_PRESSED,
        on_focus_on_press,
        edit_ctx.cast(),
        None,
        false,
    );

    let other = ContentControl::create();
    let other_border = Border::create();
    let other_label = label("other focusable control", 9.0);
    let _ = Border::set_child(&other_border, Some(&other_label));
    let _ = ContentControl::set_content(&other, Value::Object(other_border));
    focusable(&other, 1, 4.0, 48.0);
    append(&panel, &other);
    let other_ctx = Box::leak(Box::new(other.clone())) as *mut Strong<DependencyObject>;
    UIElement::add_handler(
        &other,
        POINTER_PRESSED,
        on_focus_on_press,
        other_ctx.cast(),
        None,
        false,
    );

    append(root, &panel);
    panel
}

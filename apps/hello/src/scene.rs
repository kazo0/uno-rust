//! The combined criterion-3 scene (plan 03-23): the Rust counterpart of
//! `tools/oracles/uno-capture/Scenes/CombinedScene.cs`, shared by the app (Win32 window and
//! `--headless`) and `tests/combined.rs`.
//!
//! A 320x240 white Grid holding a Canvas with: a rotated Border with a LinearGradientBrush whose
//! CornerRadius clips an overflowing child; an Ellipse with a RadialGradientBrush stroke; a dashed
//! Path; PNG, JPEG, WebP and GIF (single frame) Images; a rounded Border with an ImageBrush; a
//! RectangleGeometry-clipped panel at Opacity 0.6; a TextBlock; and two Borders sharing one
//! SolidColorBrush (the recolor check). Images come from the `ms-appx:///` package
//! (`tests/assets/package` in the repository). The live window adds an animated GIF in the
//! free bottom-left corner via [`add_animated_gif`], kept out of [`combined_scene`] so the
//! golden and recolor checks are untouched.

use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    Border, Canvas, ContentControl, DoubleCollection, Ellipse, EventIndex, FocusState, FontFamily,
    GradientBrush, GradientStop, GradientStopCollection, Grid, Image, ImageBrush,
    LinearGradientBrush, Panel, Path, PointerDeviceType, PointerRoutedEventArgs,
    RadialGradientBrush, RectangleGeometry, RotateTransform, RoutedEventArgs, SampleEdit,
    TextBlock, UIElement, UIElementCollection,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, PROP_BORDER_BACKGROUND, PROP_BORDER_CORNERRADIUS,
    PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_IMAGEBRUSH_IMAGESOURCE, PROP_IMAGE_SOURCE, PROP_IMAGE_STRETCH, PROP_PANEL_BACKGROUND,
    PROP_SHAPE_FILL, PROP_SHAPE_STROKE, PROP_SHAPE_STROKEDASHARRAY, PROP_SHAPE_STROKETHICKNESS,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE,
    PROP_TEXTBLOCK_FOREGROUND, PROP_TILEBRUSH_STRETCH, PROP_UIELEMENT_CLIP,
    PROP_UIELEMENT_ISTABSTOP, PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_RENDERTRANSFORM,
    PROP_UIELEMENT_RENDERTRANSFORMORIGIN, PROP_UIELEMENT_TABINDEX,
    PROP_UIELEMENT_USESYSTEMFOCUSVISUALS,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, Point, Rect, Thickness};

/// Logical window size of the combined scene (DIPs).
pub const WINDOW: (f32, f32) = (320.0, 240.0);

/// The shared SolidColorBrush and its two owners (the live recolor check).
pub struct SharedBrush {
    pub brush: Strong<DependencyObject>,
    pub owners: [Strong<DependencyObject>; 2],
}

impl SharedBrush {
    /// Sets the shared brush's Color to `argb`.
    pub fn recolor(&self, argb: u32) {
        self.brush
            .set_value(
                PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
                Value::Struct(StructValue::Color(color(argb))),
            )
            .expect("SolidColorBrush.Color");
    }
}

/// The shared brush's initial color and the color the recolor check switches to.
pub const SHARED_COLOR: u32 = 0xFF00_897B;
pub const RECOLOR: u32 = 0xFFD8_1B60;

/// Logical bounds (x, y, width, height) of the two shared-brush owners in the window.
pub const OWNER_BOUNDS: [(f64, f64, f64, f64); 2] = [(120.0, 176.0, 80.0, 40.0), (212.0, 176.0, 80.0, 40.0)];

fn color(argb: u32) -> Color {
    Color {
        a: (argb >> 24) as u8,
        r: (argb >> 16) as u8,
        g: (argb >> 8) as u8,
        b: argb as u8,
    }
}

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color(argb))),
        )
        .expect("SolidColorBrush.Color");
    brush
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    element
        .set_value(PropertyIndex(property), value)
        .expect("scene property");
}

fn size(element: &DependencyObject, width: f64, height: f64) {
    set(element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
}

fn append(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn place(canvas: &Strong<DependencyObject>, element: &Strong<DependencyObject>, left: f64, top: f64) {
    set(element, PROP_CANVAS_LEFT, Value::F64(left));
    set(element, PROP_CANVAS_TOP, Value::F64(top));
    append(canvas, element);
}

fn corner_radius(all: f64) -> Value {
    Value::Struct(StructValue::CornerRadius(CornerRadius {
        top_left: all,
        top_right: all,
        bottom_right: all,
        bottom_left: all,
    }))
}

fn stops(stops: &DependencyObject, from: u32, to: u32) {
    for (offset, argb) in [(0.0, from), (1.0, to)] {
        GradientStopCollection::append(stops, Value::Object(GradientStop::with(offset, color(argb))))
            .expect("stop");
    }
}

fn border(width: f64, height: f64, background: Strong<DependencyObject>) -> Strong<DependencyObject> {
    let border = Border::create();
    size(&border, width, height);
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(background));
    border
}

fn bitmap(uri: &str) -> Strong<DependencyObject> {
    let source = uno_imaging::BitmapImage::create();
    uno_imaging::BitmapImage::set_uri_source_from_string(&source, Some(uri));
    source
}

fn image(uri: &str, stretch: i64) -> Strong<DependencyObject> {
    let image = Image::create();
    size(&image, 56.0, 40.0);
    set(&image, PROP_IMAGE_STRETCH, Value::Enum(stretch));
    set(&image, PROP_IMAGE_SOURCE, Value::Object(bitmap(uri)));
    image
}

/// Builds the combined scene; returns its root and the shared brush with its two owners.
pub fn combined_scene() -> (Strong<DependencyObject>, SharedBrush) {
    let canvas = Canvas::create();

    // A rotated Border with a LinearGradientBrush whose CornerRadius clips an overflowing child.
    let linear = LinearGradientBrush::create();
    LinearGradientBrush::set_start_point(&linear, Point { x: 0.0, y: 0.0 }).expect("StartPoint");
    LinearGradientBrush::set_end_point(&linear, Point { x: 1.0, y: 1.0 }).expect("EndPoint");
    stops(&GradientBrush::gradient_stops(&linear).expect("GradientStops"), 0xFF1E_88E5, 0xFF8E_24AA);
    let card = border(80.0, 50.0, linear);
    set(&card, PROP_BORDER_CORNERRADIUS, corner_radius(10.0));
    set(
        &card,
        PROP_UIELEMENT_RENDERTRANSFORMORIGIN,
        Value::Struct(StructValue::Point(Point { x: 0.5, y: 0.5 })),
    );
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 12.0).expect("Angle");
    set(&card, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(rotate));
    let overflow = border(100.0, 70.0, solid(0xC0FF_C107));
    set(&overflow, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&overflow, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    Border::set_child(&card, Some(&overflow)).expect("Child");
    place(&canvas, &card, 16.0, 14.0);

    // An Ellipse with a RadialGradientBrush stroke.
    let radial = RadialGradientBrush::create();
    stops(&RadialGradientBrush::gradient_stops(&radial), 0xFFE5_3935, 0xFF1E_88E5);
    let ellipse = Ellipse::create();
    size(&ellipse, 64.0, 52.0);
    set(&ellipse, PROP_SHAPE_FILL, Value::Object(solid(0xFFFF_F3E0)));
    set(&ellipse, PROP_SHAPE_STROKE, Value::Object(radial));
    set(&ellipse, PROP_SHAPE_STROKETHICKNESS, Value::F64(6.0));
    place(&canvas, &ellipse, 112.0, 10.0);

    // A dashed Path.
    let dashed = Path::create();
    Path::set_data_markup(&dashed, "M0,24 L30,0 L60,24 L90,0 L120,24").expect("markup");
    set(&dashed, PROP_SHAPE_STROKE, Value::Object(solid(0xFF21_2121)));
    set(&dashed, PROP_SHAPE_STROKETHICKNESS, Value::F64(3.0));
    set(
        &dashed,
        PROP_SHAPE_STROKEDASHARRAY,
        Value::Object(DoubleCollection::from_values(&[3.0, 2.0])),
    );
    place(&canvas, &dashed, 190.0, 16.0);

    // PNG (the scale-qualified asset), JPEG, WebP (Uniform) and GIF (single frame) Images.
    // Stretch: Uniform 2, UniformToFill 3.
    place(&canvas, &image("ms-appx:///Assets/uno-overalls.png", 2), 8.0, 80.0);
    place(&canvas, &image("ms-appx:///Assets/Formats/uno-overalls.jpg", 2), 72.0, 80.0);
    place(&canvas, &image("ms-appx:///Assets/Formats/uno-overalls.webp", 2), 136.0, 80.0);
    place(&canvas, &image("ms-appx:///Assets/Formats/uno-overalls.gif", 2), 200.0, 80.0);

    // A rounded Border with an UniformToFill ImageBrush.
    let image_brush = ImageBrush::create();
    set(&image_brush, PROP_TILEBRUSH_STRETCH, Value::Enum(3));
    set(
        &image_brush,
        PROP_IMAGEBRUSH_IMAGESOURCE,
        Value::Object(bitmap("ms-appx:///Assets/colored-ellipse.jpg")),
    );
    let brush_border = border(48.0, 52.0, image_brush);
    set(&brush_border, PROP_BORDER_CORNERRADIUS, corner_radius(6.0));
    place(&canvas, &brush_border, 264.0, 74.0);

    // A RectangleGeometry-clipped panel at Opacity 0.6 over two overlapping children.
    let panel = Canvas::create();
    size(&panel, 100.0, 64.0);
    set(&panel, PROP_UIELEMENT_OPACITY, Value::F64(0.6));
    let clip = RectangleGeometry::create();
    RectangleGeometry::set_rect(
        &clip,
        Rect {
            x: 6.0,
            y: 6.0,
            width: 84.0,
            height: 48.0,
        },
    )
    .expect("Rect");
    set(&panel, PROP_UIELEMENT_CLIP, Value::Object(clip));
    place(&panel, &border(60.0, 44.0, solid(0xFFE5_3935)), 0.0, 0.0);
    place(&panel, &border(60.0, 44.0, solid(0xFF1E_88E5)), 36.0, 18.0);
    place(&canvas, &panel, 8.0, 136.0);

    // A TextBlock.
    let text = TextBlock::create();
    TextBlock::set_text(&text, Value::Str(std::rc::Rc::from("Combined scene"))).expect("Text");
    set(&text, PROP_TEXTBLOCK_FONTFAMILY, Value::Object(FontFamily::create("Noto Sans")));
    set(&text, PROP_TEXTBLOCK_FONTSIZE, Value::F64(18.0));
    set(&text, PROP_TEXTBLOCK_FOREGROUND, Value::Object(solid(0xFF1A_1A1A)));
    place(&canvas, &text, 120.0, 136.0);

    // Two Borders sharing one SolidColorBrush.
    let shared = solid(SHARED_COLOR);
    let owners = OWNER_BOUNDS.map(|(left, top, width, height)| {
        let owner = border(width, height, shared.clone());
        place(&canvas, &owner, left, top);
        owner
    });

    let root = Grid::create();
    set(&root, PROP_PANEL_BACKGROUND, Value::Object(solid(0xFFFF_FFFF)));
    append(&root, &canvas);
    (root, SharedBrush { brush: shared, owners })
}

/// The live window's animated GIF (G-03-2): a 56x40 multi-frame GIF arranged in the free
/// bottom-left corner of the root Grid. Kept out of [`combined_scene`] because that scene is the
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
/// id, position, pressure, tilt and button state. Kept out of [`combined_scene`] so the golden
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
/// of [`combined_scene`] so the golden and recolor checks are untouched.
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

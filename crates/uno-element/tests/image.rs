//! Image and ImageBrush tests (LAYT-09, LAYT-08, plan 03-22): Image layout against the Uno oracle
//! at four scales, asynchronous opening through a host loader, formats, host-time GIF animation,
//! the DPI-qualified asset, ImageBrush painting and release, and the translated Uno image tests.
//!
//! Ported upstream tests cite their Uno source; trees built from XAML in Uno are built in Rust
//! code with the same asserts (D-12).

mod support;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_element::automation::automation_properties as ap;
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer, window_root_children};
use uno_element::{
    Border, GeometryCollections, Grid, Image, ImageBrush, Panel, Path, PathFigure, PathGeometry,
    PathSegments, Rectangle, RenderTargetBitmap, UIElement, UIElementCollection, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::{
    AssetLoader, BitmapImage, LoadError, complete_load, install_asset_loader, install_image_decoder,
    set_display_scale,
};
use uno_meta::metadata_api::{
    PropertyIndex, TypeIndex, declaring_type, is_assignable_from, property_by_name, type_info,
};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_GRID_BORDERBRUSH, PROP_GRID_BORDERTHICKNESS, PROP_PANEL_BACKGROUND,
    PROP_IMAGEBRUSH_IMAGESOURCE, PROP_IMAGE_NINEGRID, PROP_IMAGE_SOURCE, PROP_IMAGE_STRETCH,
    PROP_SHAPE_FILL, PROP_SHAPE_STROKE, PROP_SHAPE_STROKETHICKNESS, PROP_SOLIDCOLORBRUSH_COLOR,
    PROP_TILEBRUSH_ALIGNMENTX, PROP_TILEBRUSH_ALIGNMENTY, PROP_TILEBRUSH_STRETCH, TYPE_IMAGEAUTOMATIONPEER, TYPE_IMAGEBRUSH, TYPE_TILEBRUSH,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, Point, RectF, SizeF, Thickness};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 1.75];

/// `image-stretch` (tools/oracles/layout-oracle/Scenes/ImageScenes.cs).
const STRETCHES: [(&str, i64); 4] = [("none", 0), ("fill", 1), ("uniform", 2), ("uniformtofill", 3)];

const OVERALLS: &str = "ms-appx:///Assets/uno-overalls.png";

/// The test package (`tests/assets/package`).
fn package_root() -> PathBuf {
    support::repo_root().join("tests/assets/package")
}

type Completion = (u64, Result<Arc<[u8]>, LoadError>);

/// A WinUI-value override of a node's desired size and/or offset.
type Override = (Option<(f32, f32)>, Option<(f32, f32)>);

thread_local! {
    static SERVE_ROOT: RefCell<PathBuf> = const { RefCell::new(PathBuf::new()) };
    static REQUESTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COMPLETIONS: RefCell<Vec<Completion>> = const { RefCell::new(Vec::new()) };
}

/// A host loader like the headless one: reads the requested package file and completes the
/// request on the next pump of the test dispatcher (asynchronous, deterministic).
extern "C" fn deferred_loader(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let Some(path) = uno_imaging::request_path(request_id) else {
        return;
    };
    REQUESTED.with(|requested| requested.borrow_mut().push(path.as_str().to_string()));
    let file = SERVE_ROOT.with(|root| root.borrow().join(path.as_str()));
    let result = match std::fs::read(&file) {
        Ok(bytes) => Ok(Arc::from(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    };
    COMPLETIONS.with(|completions| completions.borrow_mut().push((request_id, result)));
    let queue = DispatcherQueue::get_for_current_thread().expect("test dispatcher");
    queue.try_enqueue(DispatcherQueuePriority::Normal, complete_deferred, std::ptr::null_mut());
}

extern "C" fn complete_deferred(_ctx: *mut c_void) {
    let completed = COMPLETIONS.with(|completions| std::mem::take(&mut *completions.borrow_mut()));
    for (request_id, result) in completed {
        complete_load(request_id, result);
    }
}

/// Installs the deferred package loader, the Skia decoder and the display scale on this thread.
fn install_host(scale: f32) -> SkiaDrawingFactory {
    SERVE_ROOT.with(|root| *root.borrow_mut() = package_root());
    REQUESTED.with(|requested| requested.borrow_mut().clear());
    COMPLETIONS.with(|completions| completions.borrow_mut().clear());
    let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    install_image_decoder(factory.create_image_decoder());
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), deferred_loader));
    set_display_scale(f64::from(scale));
    factory
}

fn requested() -> Vec<String> {
    REQUESTED.with(|requested| requested.borrow().clone())
}

fn bitmap(uri: &str) -> Strong<DependencyObject> {
    let source = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&source, Some(uri));
    source
}

fn image_with(uri: &str, stretch: i64) -> Strong<DependencyObject> {
    let image = Image::create();
    image
        .set_value(PropertyIndex(PROP_IMAGE_STRETCH), Value::Enum(stretch))
        .expect("Stretch");
    image
        .set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(bitmap(uri)))
        .expect("Source");
    image
}

/// Pumps posted work and lays out until no load completion is waiting (the headless host's
/// `run_until_idle` without the frame clock).
fn settle(root: &support::TestRoot) {
    root.layout().expect("layout");
    // One pump per scale-candidate probe (up to 34 for an unqualified asset).
    for _ in 0..256 {
        if !root.has_posted_work() {
            break;
        }
        root.pump();
        root.layout().expect("layout");
    }
}

/// Builds the `image-stretch` scene the way `ImageStretchScene.Build` does.
fn build_stretch_scene(scale: f32) -> (support::TestRoot, HashMap<String, Strong<DependencyObject>>) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 120.0,
        },
        scale,
    );
    let panel = support::slot_panel::create();
    let mut nodes = HashMap::new();
    let infinite = SizeF {
        width: f32::INFINITY,
        height: f32::INFINITY,
    };
    let fixed = SizeF {
        width: 60.0,
        height: 30.0,
    };
    for (s, (name, stretch)) in STRETCHES.iter().enumerate() {
        for mode in 0..2 {
            let auto = mode == 1;
            let image = image_with(OVERALLS, *stretch);
            let slot = RectF {
                x: ((s * 2 + mode) * 50) as f32,
                y: 0.0,
                width: 60.0,
                height: 30.0,
            };
            nodes.insert(
                format!("image_{name}_{}", if auto { "auto" } else { "fixed" }),
                image.clone(),
            );
            support::slot_panel::add(&panel, image, if auto { infinite } else { fixed }, slot);
        }
    }
    let width30 = image_with(OVERALLS, 2);
    support::set_f64(&width30, PROP_FRAMEWORKELEMENT_WIDTH, 30.0);
    nodes.insert("image_width30".into(), width30.clone());
    support::slot_panel::add(
        &panel,
        width30,
        infinite,
        RectF {
            x: 0.0,
            y: 60.0,
            width: 60.0,
            height: 30.0,
        },
    );
    let height20 = image_with(OVERALLS, 1);
    support::set_f64(&height20, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    nodes.insert("image_height20_fill".into(), height20.clone());
    support::slot_panel::add(
        &panel,
        height20,
        fixed,
        RectF {
            x: 100.0,
            y: 60.0,
            width: 60.0,
            height: 30.0,
        },
    );
    root.set_content(&panel);
    (root, nodes)
}

/// Renders the root's current frame into a fresh software target and returns RGBA pixels.
fn render(root: &support::TestRoot, factory: &SkiaDrawingFactory, width: u32, height: u32) -> Vec<u8> {
    let snapshot = composition_target::frame(&root.content_root(), factory, 0).expect("frame");
    let mut target = factory
        .create_software_target(width, height)
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * width + x) * 4) as usize;
    [pixels[index], pixels[index + 1], pixels[index + 2], pixels[index + 3]]
}

/// D-02 (tracking/deviations/03-22-images.md): where WinUI's `f32` layout and Uno's `f64` layout
/// disagree by a device pixel the test asserts the WinUI value, as the 03-21 shape tests do.
///
/// - Desired heights at 125%/175% for images measured in the fixed 60x30 slot: WinUI's
///   `CFrameworkElement::MeasureCore` floors the available size to device pixels before
///   `MeasureOverride` (framework.cpp:1544-1567: `30 * 1.25 = 37.5 -> 37 -> 29.6`); Uno's
///   `FrameworkElement.MeasureCore` does not, so Uno's image fills the unfloored 30 and rounds up.
/// - The Uniform auto image at 175%: its centring offset `250 + 6` lands on a half device pixel
///   (`256 * 1.75 = 448`); WinUI rounds the arranged offset once, Uno rounds the slot then the offset.
fn winui_override(scale: f32, name: &str) -> Override {
    match (scale, name) {
        (1.25, "image_none_fixed") => (Some((48.0, 29.6)), None),
        (1.25, "image_fill_fixed" | "image_uniformtofill_fixed") => (Some((60.0, 29.6)), None),
        (1.25, "image_uniform_fixed") => (Some((39.2, 29.6)), None),
        (1.75, "image_none_fixed") => (Some((48.0, 29.714_285)), None),
        (1.75, "image_fill_fixed" | "image_uniformtofill_fixed") => (Some((60.0, 29.714_285)), None),
        (1.75, "image_uniform_fixed") => (Some((39.428_57, 29.714_285)), None),
        (1.75, "image_uniform_auto") => (None, Some((256.0, 0.0))),
        _ => (None, None),
    }
}

/// The tracer: an `ms-appx` PNG Image measures 0x0 before the asynchronous load completes, opens,
/// re-measures to the Uno oracle at 100/125/150/175% and draws the image's pixels.
#[test]
fn image_png_opens_and_matches_oracle() {
    for scale in SCALES {
        let factory = install_host(scale);
        let oracle = support::oracle("image-stretch", scale);
        let (root, nodes) = build_stretch_scene(scale);
        root.layout().expect("first layout");
        for (name, image) in &nodes {
            // Before the source opens the image measures 0x0; MeasureCore still applies an
            // explicit Width/Height (WinUI `MeasureArrangeHelper` E_UNEXPECTED path).
            let rounded = |v: f32| (v * scale).round() / scale;
            let expected = match name.as_str() {
                "image_width30" => SizeF { width: rounded(30.0), height: 0.0 },
                "image_height20_fill" => SizeF { width: 0.0, height: rounded(20.0) },
                _ => SizeF::default(),
            };
            assert_eq!(
                UIElement::desired_size(image),
                expected,
                "{name} measures before the load completes at scale {scale}"
            );
        }
        settle(&root);
        for (name, image) in &nodes {
            let (desired, offset) = winui_override(scale, name);
            support::assert_node_override(image, &oracle, name, scale, desired, None, offset);
        }
        let (width, height) = ((400.0 * scale).round() as u32, (120.0 * scale).round() as u32);
        let pixels = render(&root, &factory, width, height);
        // Inside image_none_fixed (offset 6,0; 48x36 green scale-150 asset).
        let [r, g, b, a] = pixel(&pixels, width, (20.0 * scale) as u32, (10.0 * scale) as u32);
        assert_eq!((r, g, b, a), (0x33, 0xCC, 0x33, 0xFF), "image content at scale {scale}");
    }
}

/// Image_Partial.cpp:22-46 + ImageAutomationPeer_Partial.cpp:42-54: the window-root peer walk
/// reaches the Image's `ImageAutomationPeer` (class name "Image", control type Image).
#[test]
fn image_peer_is_reached_from_the_window_root() {
    let root = window(100.0, 100.0, 1.0);
    let border = Border::create();
    let image = Image::create();
    Border::set_child(&border, Some(&image)).expect("Child");
    root.set_content(&border);
    root.layout().expect("layout");

    let peers = window_root_children(&root.content_root());
    assert_eq!(peers.len(), 1, "the Border has no peer, so the walk descends to the Image");
    let peer = &peers[0];
    assert!(FrameworkElementAutomationPeer::owner(peer).expect("owner").ptr_eq(&image));
    assert!(is_assignable_from(TypeIndex(TYPE_IMAGEAUTOMATIONPEER), peer.type_index()));
    assert_eq!(AutomationPeer::get_class_name(peer), Ok("Image".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(peer), Ok(6), "Image");
    assert_eq!(AutomationPeer::get_localized_control_type(peer), Ok("image".to_owned()));
    // Name falls back to the source's title, which no bitmap source has (imagesource.h:157).
    assert_eq!(AutomationPeer::get_name(peer), Ok(String::new()));
    ap::set_name(&image, "logo").expect("Name");
    assert_eq!(AutomationPeer::get_name(peer), Ok("logo".to_owned()));
}

// ---------------------------------------------------------------------------------------------
// Shared helpers for the behaviour and ported tests.
// ---------------------------------------------------------------------------------------------

fn window(width: f32, height: f32, scale: f32) -> support::TestRoot {
    support::TestRoot::new(SizeF { width, height }, scale)
}

fn set_size(element: &DependencyObject, width: f64, height: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
}

fn set_object(element: &DependencyObject, property: u32, value: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(value.clone()))
        .expect("object property");
}

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(Color {
                a: (argb >> 24) as u8,
                r: (argb >> 16) as u8,
                g: (argb >> 8) as u8,
                b: argb as u8,
            })),
        )
        .expect("Color");
    brush
}

#[test]
fn render_target_bitmap_captures_border_pixels() {
    use uno_element::AsyncStatus;
    use uno_element::render_target_bitmap::CaptureError;

    let factory = install_host(1.5);
    let root = window(40.0, 40.0, 1.5);
    let parent = Border::create();
    set_object(&parent, PROP_BORDER_BACKGROUND, &solid(WHITE));
    let border = Border::create();
    set_size(&border, 12.0, 8.0);
    set_object(&border, PROP_BORDER_BACKGROUND, &solid(0xffff_0000));
    Border::set_child(&parent, Some(&border)).expect("Child");
    let mut bitmap = RenderTargetBitmap::new(&factory);
    assert!(matches!(bitmap.render_async(&border), Err(CaptureError::DetachedElement)));
    root.set_content(&parent);
    settle(&root);
    assert!(UIElement::layout_offset(&border).x > 0.0);
    let empty = bitmap.get_pixels_async().expect("initial pixels");
    let action = bitmap.render_async(&border).expect("render");
    assert_eq!(action.status(), AsyncStatus::Started);
    root.pump();
    assert!(empty.get_results().expect("empty buffer").is_empty());
    assert_eq!(action.status(), AsyncStatus::Completed);
    assert_eq!((bitmap.pixel_width(), bitmap.pixel_height()), (18, 12));
    let red = bitmap.get_pixels_async().expect("pixels");
    assert!(red.get_results().is_none());
    root.pump();
    assert_eq!(red.get_results().unwrap().as_ref(), [0, 0, 255, 255].repeat(18 * 12));
    let frame = composition_target::frame(&root.content_root(), &factory, 0).expect("window frame");
    assert!(!frame.damage.is_empty());

    // The white parent must not composite behind the translucent child.
    set_object(&border, PROP_BORDER_BACKGROUND, &solid(0x80ff_0000));
    let scaled = bitmap.render_to_size_async(&border, 7, 3).expect("scaled render");
    root.pump();
    assert!(scaled.get_results().is_some());
    assert_eq!((bitmap.pixel_width(), bitmap.pixel_height()), (7, 3));
    let pixels = bitmap.get_pixels_async().expect("pixels");
    root.pump();
    assert_eq!(pixels.get_results().unwrap().as_ref(), [0, 0, 128, 128].repeat(7 * 3));
    let frame = composition_target::frame(&root.content_root(), &factory, 0).expect("window frame");
    assert!(!frame.damage.is_empty(), "capture must not consume window damage");
    assert_eq!(red.get_results().unwrap().as_ref(), [0, 0, 255, 255].repeat(18 * 12));
    for (width, height) in [(0, 1), (1, 0), (4097, 1), (1, u32::MAX)] {
        assert!(matches!(
            bitmap.render_to_size_async(&border, width, height),
            Err(CaptureError::InvalidSize)
        ));
    }
    assert_eq!((bitmap.pixel_width(), bitmap.pixel_height()), (7, 3));
}

#[test]
fn render_target_bitmap_limits_natural_size_proportionally() {
    let factory = install_host(1.0);
    let root = window(8192.0, 8.0, 1.0);
    let border = Border::create();
    root.set_content(&border);
    settle(&root);
    let mut bitmap = RenderTargetBitmap::new(&factory);
    let action = bitmap.render_async(&border).expect("render");
    root.pump();
    assert!(action.get_results().is_some());
    assert_eq!((bitmap.pixel_width(), bitmap.pixel_height()), (4096, 4));
}

/// A rendered frame (`UITestHelper.ScreenShot` of a root-sized element).
struct Shot {
    pixels: Vec<u8>,
    width: u32,
}

impl Shot {
    fn take(root: &support::TestRoot, factory: &SkiaDrawingFactory, width: u32, height: u32) -> Shot {
        Shot {
            pixels: render(root, factory, width, height),
            width,
        }
    }

    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        pixel(&self.pixels, self.width, x, y)
    }

    /// `ImageAssert.HasColorAt`: every channel within `tolerance` of `argb`.
    fn has(&self, x: u32, y: u32, argb: u32, tolerance: i32) -> bool {
        let [r, g, b, a] = self.at(x, y);
        let expected = [(argb >> 16) as u8, (argb >> 8) as u8, argb as u8, (argb >> 24) as u8];
        [r, g, b, a]
            .iter()
            .zip(expected.iter())
            .all(|(actual, wanted)| (i32::from(*actual) - i32::from(*wanted)).abs() <= tolerance)
    }
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log() -> Vec<String> {
    LOG.with(|log| log.borrow().clone())
}

fn clear_log() {
    LOG.with(|log| log.borrow_mut().clear());
}

extern "C" fn log_image_opened(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut uno_element::RoutedEventArgs) {
    LOG.with(|log| log.borrow_mut().push("Image_ImageOpened".into()));
}

extern "C" fn log_image_failed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut uno_element::RoutedEventArgs) {
    LOG.with(|log| log.borrow_mut().push("Image_ImageFailed".into()));
}

extern "C" fn log_brush_opened(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut uno_element::RoutedEventArgs) {
    LOG.with(|log| log.borrow_mut().push("ImageBrush_ImageOpened".into()));
}

extern "C" fn log_bitmap_opened(_ctx: *mut c_void, sender: &DependencyObject) {
    let line = format!(
        "BitmapImage_ImageOpened. {}x{}",
        BitmapImage::pixel_width(sender),
        BitmapImage::pixel_height(sender)
    );
    LOG.with(|log| log.borrow_mut().push(line));
}

extern "C" fn log_bitmap_failed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &uno_imaging::ImageFailedEventArgs) {
    LOG.with(|log| log.borrow_mut().push("BitmapImage_ImageFailed".into()));
}

fn track_image(image: &Strong<DependencyObject>) {
    UIElement::add_handler(image, Image::IMAGE_OPENED, log_image_opened, std::ptr::null_mut(), None, false);
    UIElement::add_handler(image, Image::IMAGE_FAILED, log_image_failed, std::ptr::null_mut(), None, false);
}

const BLUE: u32 = 0xFF00_00FF;
const WHITE: u32 = 0xFFFF_FFFF;
const GREEN_150: u32 = 0xFF33_CC33;

// ---------------------------------------------------------------------------------------------
// Plan behaviours (03-22 Task 2).
// ---------------------------------------------------------------------------------------------

/// Each Stretch mode draws the image at the layout-rounded container size Uno's `MeasureSource`
/// gives (`_imageSprite.Size`): None at the pixel size, Fill at the slot, Uniform fitted,
/// UniformToFill covering the slot.
#[test]
fn stretch_modes_draw_at_the_arranged_size() {
    install_host(1.0);
    let (root, nodes) = build_stretch_scene(1.0);
    settle(&root);
    let drawn = |name: &str| Image::drawn_size(&nodes[name]);
    assert_eq!(drawn("image_none_fixed"), SizeF { width: 48.0, height: 36.0 });
    assert_eq!(drawn("image_fill_fixed"), SizeF { width: 60.0, height: 30.0 });
    assert_eq!(drawn("image_uniform_fixed"), SizeF { width: 40.0, height: 30.0 });
    assert_eq!(drawn("image_uniformtofill_fixed"), SizeF { width: 60.0, height: 45.0 });
}

fn opens_and_draws(uri: &str) {
    let factory = install_host(1.0);
    let root = window(200.0, 200.0, 1.0);
    let image = image_with(uri, 0);
    track_image(&image);
    clear_log();
    root.set_content(&image);
    settle(&root);
    assert_eq!(log(), vec!["Image_ImageOpened".to_string()], "{uri} opens");
    let frames = Image::frames(&image).expect("decoded frames");
    let frame = frames.first_picture().expect("first picture");
    let desired = UIElement::desired_size(&image);
    assert_eq!(
        (desired.width, desired.height),
        (frame.width().min(200) as f32, frame.height().min(200) as f32),
        "{uri} measures to its pixel size"
    );
    let shot = Shot::take(&root, &factory, 200, 200);
    let offset = UIElement::layout_offset(&image);
    let [_, _, _, alpha] = shot.at(offset.x as u32 + 10, offset.y as u32 + 10);
    assert!(alpha > 0, "{uri} draws pixels");
}

#[test]
fn jpeg_opens_and_draws() {
    opens_and_draws("ms-appx:///Assets/Formats/uno-overalls.jpg");
}

#[test]
fn webp_opens_and_draws() {
    opens_and_draws("ms-appx:///Assets/Formats/uno-overalls.webp");
}

#[test]
fn gif_opens_and_draws() {
    opens_and_draws("ms-appx:///Assets/Formats/uno-overalls.gif");
}

/// A source that cannot be found raises `ImageFailed` on the image and measures 0x0.
#[test]
fn image_failed_raises_and_measures_zero() {
    install_host(1.0);
    let root = window(200.0, 200.0, 1.0);
    let image = image_with("ms-appx:///Assets/missing.png", 2);
    track_image(&image);
    clear_log();
    root.set_content(&image);
    settle(&root);
    assert_eq!(log(), vec!["Image_ImageFailed".to_string()]);
    assert_eq!(UIElement::desired_size(&image), SizeF::default());
    assert!(Image::frames(&image).is_none());
}

/// An animated GIF advances frames only when the host clock advances: the frame timer reads the
/// pump time (`DispatcherQueue::now_ns`), never a clock (D-18).
#[test]
fn gif_advances_with_clock() {
    install_host(1.0);
    let root = window(300.0, 300.0, 1.0);
    let image = image_with("ms-appx:///Assets/Formats/animated.gif", 0);
    root.set_content(&image);
    settle(&root);
    let frames = Image::frames(&image).expect("animated frames");
    assert!(frames.len() > 1, "animated.gif has several frames");
    let first_ns = uno_imaging::AnimatedFrames::from_image_frames(&frames).durations_ns()[0];
    assert_eq!(Image::frame_index(&image), 0);
    // Pumping again at the same host time changes nothing.
    root.pump_at(0);
    root.pump_at(first_ns - 1);
    assert_eq!(Image::frame_index(&image), 0, "no frame change before the first frame's duration");
    root.pump_at(first_ns);
    assert_eq!(Image::frame_index(&image), 1, "frame 1 once the clock passes the first duration");
    root.pump_at(first_ns);
    assert_eq!(Image::frame_index(&image), 1, "no frame change without a clock advance");
}

/// At 150% the `ms-appx:///Assets/uno-overalls.png` source resolves to the `scale-150` asset
/// (DPI qualifier walk), whose green pixels are drawn.
#[test]
fn scale_150_asset_is_requested_and_drawn() {
    let factory = install_host(1.5);
    let root = window(100.0, 100.0, 1.5);
    let image = image_with(OVERALLS, 0);
    root.set_content(&image);
    settle(&root);
    assert!(
        requested().iter().any(|path| path == "Assets/uno-overalls.scale-150.png"),
        "requested {:?}",
        requested()
    );
    assert_eq!(
        requested().iter().filter(|path| path.ends_with(".scale-150.png")).count(),
        1,
        "the walk stops at the matching qualifier"
    );
    let shot = Shot::take(&root, &factory, 150, 150);
    let offset = UIElement::layout_offset(&image);
    assert!(shot.has(((offset.x + 24.0) * 1.5) as u32, ((offset.y + 18.0) * 1.5) as u32, GREEN_150, 0));
}

/// An ImageBrush with AlignmentX Left and Stretch Uniform on a Border background places the
/// square image at the left (Uno `GetArrangedImageRect`), and the Border repaints when the image
/// opens after the first frame.
#[test]
fn image_brush_on_border_aligns_left_and_repaints_on_open() {
    let factory = install_host(1.0);
    let root = window(100.0, 60.0, 1.0);
    let border = Border::create();
    set_size(&border, 100.0, 60.0);
    let brush = ImageBrush::create();
    brush
        .set_value(PropertyIndex(PROP_TILEBRUSH_STRETCH), Value::Enum(2))
        .expect("Stretch");
    brush
        .set_value(PropertyIndex(PROP_TILEBRUSH_ALIGNMENTX), Value::Enum(0))
        .expect("AlignmentX");
    UIElement::add_handler(&brush, ImageBrush::IMAGE_OPENED, log_brush_opened, std::ptr::null_mut(), None, false);
    clear_log();
    set_object(&brush, PROP_IMAGEBRUSH_IMAGESOURCE, &bitmap("ms-appx:///Assets/square100.png"));
    set_object(&border, PROP_BORDER_BACKGROUND, &brush);
    root.set_content(&border);
    // First frame: the source has not opened, the brush paints nothing.
    let before = Shot::take(&root, &factory, 100, 60);
    assert_eq!(before.at(30, 30)[3], 0, "nothing painted before the image opens");
    // The load completes: the brush raises ImageOpened and repaints its owner.
    while root.has_posted_work() {
        root.pump();
    }
    assert_eq!(log(), vec!["ImageBrush_ImageOpened".to_string()]);
    let after = Shot::take(&root, &factory, 100, 60);
    assert!(after.has(30, 30, BLUE, 0), "the 60x60 image sits at the left");
    assert_eq!(after.at(80, 30)[3], 0, "right of the uniform image is unpainted");
}

/// Leaving the live tree ends the Image's subscription (Uno `Image.OnUnloaded`) but keeps the
/// surface it draws; back in the tree it subscribes again and shows the image without a second
/// `ImageOpened` (once per source).
#[test]
fn release_on_unload_keeps_the_drawn_surface_and_opens_once() {
    install_host(1.0);
    let root = window(200.0, 200.0, 1.0);
    let panel = support::slot_panel::create();
    let image = image_with("ms-appx:///Assets/square100.png", 0);
    track_image(&image);
    clear_log();
    support::slot_panel::add(
        &panel,
        image.clone(),
        SizeF { width: 100.0, height: 100.0 },
        RectF { x: 0.0, y: 0.0, width: 100.0, height: 100.0 },
    );
    root.set_content(&panel);
    settle(&root);
    let shown = Image::current_surface(&image).expect("shown");
    let children = Panel::children(&panel).expect("children");
    UIElementCollection::remove_at(&children, 0).expect("remove image");
    root.pump();
    let kept = Image::current_surface(&image).expect("the unloaded image keeps the surface it draws");
    assert!(std::rc::Rc::ptr_eq(&shown, &kept));
    UIElementCollection::append(&children, Value::Object(image.clone())).expect("re-add");
    settle(&root);
    assert!(Image::frames(&image).is_some(), "shown again");
    assert_eq!(log(), vec!["Image_ImageOpened".to_string()], "ImageOpened once per source");
}

/// Given_Image.When_Image_Is_Monochromatic is ignored on Uno Skia. The Rust Image
/// renderer supports the tint, so check all five samples on the actual Skia surface.
#[test]
fn when_image_is_monochromatic() {
    let factory = install_host(1.0);
    let root = window(100.0, 150.0, 1.0);
    let parent = Border::create();
    set_size(&parent, 100.0, 150.0);
    set_object(&parent, PROP_BORDER_BACKGROUND, &solid(0xFF00_00FF));
    let image = image_with("ms-appx:///Assets/test_image_100_150.png", 3); // UniformToFill
    set_size(&image, 100.0, 150.0);
    Image::set_monochrome_color(&image, Some(0xFFFF_0000));
    Border::set_child(&parent, Some(&image)).unwrap();
    root.set_content(&parent);
    settle(&root);

    let shot = Shot::take(&root, &factory, 100, 150);
    for (x, y) in [(50, 75), (0, 0), (99, 0), (0, 149), (99, 149)] {
        assert_eq!(shot.at(x, y), [255, 0, 0, 255], "pixel ({x}, {y})");
    }
}

/// `NineGrid` draws a nine-slice (WinUI): the 10px corners keep their pixel size when the image
/// is stretched (Uno's Skia Image ignores NineGrid, `tracking/deviations/03-22-images.md`).
#[test]
fn image_nine_grid_keeps_corners() {
    let factory = install_host(1.0);
    let root = window(200.0, 100.0, 1.0);
    let image = image_with("ms-appx:///Assets/test_image_100_150.png", 1);
    image
        .set_value(
            PropertyIndex(PROP_IMAGE_NINEGRID),
            Value::Struct(StructValue::Thickness(Thickness { left: 10.0, top: 10.0, right: 10.0, bottom: 10.0 })),
        )
        .expect("NineGrid");
    set_size(&image, 200.0, 100.0);
    root.set_content(&image);
    settle(&root);
    let frames = Image::frames(&image).expect("opened");
    let source = frames.first_picture().expect("first picture").read_pixels();
    let shot = Shot::take(&root, &factory, 200, 100);
    // The top-left corner is drawn 1:1: destination (2,2) shows source pixel (2,2).
    let [b, g, r, _] = [source[(2 * 100 + 2) * 4], source[(2 * 100 + 2) * 4 + 1], source[(2 * 100 + 2) * 4 + 2], source[(2 * 100 + 2) * 4 + 3]];
    let [dr, dg, db, _] = shot.at(2, 2);
    assert!(
        (i32::from(dr) - i32::from(r)).abs() <= 2
            && (i32::from(dg) - i32::from(g)).abs() <= 2
            && (i32::from(db) - i32::from(b)).abs() <= 2,
        "corner pixel kept: {:?} vs {:?}",
        (dr, dg, db),
        (r, g, b)
    );
}

// ---------------------------------------------------------------------------------------------
// Translated Uno tests.
// ---------------------------------------------------------------------------------------------

fn uri_of(source: &str) -> String {
    let bitmap = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&bitmap, Some(source));
    BitmapImage::absolute_uri(&bitmap).expect("UriSource")
}

/// Given_ImageSource.cs:24-30.
#[test]
fn when_image_source_is_ms_appx() {
    assert_eq!(uri_of("ms-appx:///Assets/File.png"), "ms-appx:///Assets/File.png");
}

/// Given_ImageSource.cs:32-37.
#[test]
fn when_image_source_is_prefixed_with_slash() {
    assert_eq!(uri_of("/Assets/File.png"), "ms-appx:///Assets/File.png");
}

/// Given_ImageSource.cs:39-44.
#[test]
fn when_image_source_is_not_prefixed() {
    assert_eq!(uri_of("Assets/File.png"), "ms-appx:///Assets/File.png");
}

/// Given_ImageSource.cs:46-51.
#[test]
fn when_image_source_is_custom_scheme() {
    assert_eq!(uri_of("mysceheme:///Assets/File.png"), "mysceheme:///Assets/File.png");
}

/// Given_ImageSource.cs:53-64: a relative `Uri` becomes an `ms-appx:///` source.
#[test]
fn when_image_source_from_relative_uri() {
    let bitmap = BitmapImage::create();
    let relative = uno_types::Uri::parse("/Assets/File.png").expect("relative uri parses");
    BitmapImage::set_uri_source(&bitmap, Some(relative));
    assert_eq!(BitmapImage::absolute_uri(&bitmap).as_deref(), Some("ms-appx:///Assets/File.png"));
}

/// Given_ImageBrush.cs:22-34: Brush -> TileBrush -> ImageBrush, and TileBrush owns AlignmentX,
/// AlignmentY and Stretch.
#[test]
fn when_reparented_to_tile_brush() {
    let base = type_info(TypeIndex(TYPE_IMAGEBRUSH)).and_then(|info| info.base());
    assert_eq!(base, Some(TypeIndex(TYPE_TILEBRUSH)));
    assert!(is_assignable_from(TypeIndex(TYPE_TILEBRUSH), ImageBrush::create().type_index()));
    for name in ["AlignmentX", "AlignmentY", "Stretch"] {
        let property = property_by_name(TypeIndex(TYPE_IMAGEBRUSH), name).expect(name);
        assert_eq!(declaring_type(property), Some(TypeIndex(TYPE_TILEBRUSH)), "{name} owner");
    }
}

/// Given_ImageBrush.cs:36-44.
#[test]
fn when_tile_brush_defaults_preserved() {
    let brush = ImageBrush::create();
    assert_eq!(brush.get_value(PropertyIndex(PROP_TILEBRUSH_STRETCH)), Value::Enum(1), "Fill");
    assert_eq!(brush.get_value(PropertyIndex(PROP_TILEBRUSH_ALIGNMENTX)), Value::Enum(1), "Center");
    assert_eq!(brush.get_value(PropertyIndex(PROP_TILEBRUSH_ALIGNMENTY)), Value::Enum(1), "Center");
}

/// Given_ImageBrush.cs:46-127, every DataRow: a 100x100 Border or Rectangle with a 2px red
/// border/stroke and `colored-ellipse.jpg` as an ImageBrush in each Stretch mode.
#[test]
fn when_stretch() {
    const REDISH: u32 = 0xFFEB_1C24;
    const YELLOWISH: u32 = 0xFFFE_F200;
    const GREENISH: u32 = 0xFF0E_D145;
    const TRANSPARENT: u32 = 0x0000_0000;
    let rows = [(1, false), (1, true), (3, false), (3, true), (0, false), (0, true), (2, false), (2, true)];
    for (stretch, use_rectangle) in rows {
        let factory = install_host(1.0);
        let root = window(100.0, 100.0, 1.0);
        let brush = ImageBrush::create();
        brush
            .set_value(PropertyIndex(PROP_TILEBRUSH_STRETCH), Value::Enum(stretch))
            .expect("Stretch");
        set_object(&brush, PROP_IMAGEBRUSH_IMAGESOURCE, &bitmap("ms-appx:///Assets/colored-ellipse.jpg"));
        let sut = if use_rectangle {
            let rectangle = Rectangle::create();
            support::set_f64(&rectangle, PROP_SHAPE_STROKETHICKNESS, 2.0);
            set_object(&rectangle, PROP_SHAPE_STROKE, &solid(0xFFFF_0000));
            set_object(&rectangle, PROP_SHAPE_FILL, &brush);
            rectangle
        } else {
            let border = Border::create();
            support::set_thickness(&border, PROP_BORDER_BORDERTHICKNESS, Thickness { left: 2.0, top: 2.0, right: 2.0, bottom: 2.0 });
            set_object(&border, PROP_BORDER_BORDERBRUSH, &solid(0xFFFF_0000));
            set_object(&border, PROP_BORDER_BACKGROUND, &brush);
            border
        };
        set_size(&sut, 100.0, 100.0);
        root.set_content(&sut);
        let _ = Shot::take(&root, &factory, 100, 100);
        settle(&root);
        let shot = Shot::take(&root, &factory, 100, 100);
        // Uno's Skia offset from the edge (`BorderOffset = 6`).
        let (top, bottom, left, right) = match stretch {
            1 => (REDISH, REDISH, REDISH, REDISH),
            3 => (REDISH, REDISH, YELLOWISH, YELLOWISH),
            2 => (TRANSPARENT, TRANSPARENT, REDISH, REDISH),
            _ => (GREENISH, GREENISH, GREENISH, GREENISH),
        };
        let row = format!("stretch {stretch}, rectangle {use_rectangle}");
        assert!(shot.has(50, 6, top, 28), "{row}: top {:?}", shot.at(50, 6));
        assert!(shot.has(50, 94, bottom, 28), "{row}: bottom {:?}", shot.at(50, 94));
        assert!(shot.has(6, 50, left, 28), "{row}: left {:?}", shot.at(6, 50));
        assert!(shot.has(94, 50, right, 28), "{row}: right {:?}", shot.at(94, 50));
    }
}

/// Given_Path.cs (When_PathGeometry_Figures_Not_Filled_ImageBrush): the unfilled figure does not
/// count toward the fill bounds, so the ImageBrush fills the filled 100x100 figure with the whole
/// image.
#[test]
fn when_path_geometry_figures_not_filled_image_brush() {
    let factory = install_host(1.0);
    let root = window(200.0, 100.0, 1.0);
    let brush = ImageBrush::create();
    set_object(&brush, PROP_IMAGEBRUSH_IMAGESOURCE, &bitmap("ms-appx:///Assets/rect.png"));
    let figure = |start: (f64, f64), points: &[(f64, f64)], filled: bool| {
        let figure = PathFigure::with(Point { x: start.0, y: start.1 }, false, filled).expect("figure");
        let segments = PathFigure::segments(&figure).expect("segments");
        for &(x, y) in points {
            GeometryCollections::append(&segments, Value::Object(PathSegments::line(Point { x, y }).expect("line")))
                .expect("append segment");
        }
        figure
    };
    let geometry = PathGeometry::create();
    let figures = PathGeometry::figures(&geometry).expect("figures");
    for f in [
        figure((0.0, 0.0), &[(100.0, 0.0), (100.0, 100.0), (0.0, 100.0)], true),
        figure((100.0, 0.0), &[(200.0, 0.0), (200.0, 100.0), (100.0, 100.0)], false),
    ] {
        GeometryCollections::append(&figures, Value::Object(f)).expect("append figure");
    }
    let path = Path::create();
    set_object(&path, PROP_SHAPE_FILL, &brush);
    Path::set_data(&path, &geometry).expect("Data");
    root.set_content(&path);
    let _ = Shot::take(&root, &factory, 200, 100);
    settle(&root);
    let shot = Shot::take(&root, &factory, 200, 100);
    assert!(shot.has(90, 50, 0xFF38_FF52, 0), "{:?}", shot.at(90, 50));
}

/// Given_Image.cs:94-148 (`StoreLogo.png` is square; `square100.png` stands in).
#[test]
fn when_fixed_height_and_stretch_uniform() {
    install_host(1.0);
    let root = window(1000.0, 1000.0, 1.0);
    let image = image_with("ms-appx:///Assets/square100.png", 2);
    support::set_f64(&image, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    let inner = Grid::create();
    support::set_enum(&inner, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&inner, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
    let outer = Grid::create();
    set_size(&outer, 430.0, 750.0);
    support::append_child(&inner, &image);
    support::append_child(&outer, &inner);
    root.set_content(&outer);
    settle(&root);
    UIElement::invalidate_measure(&image);
    UIElement::measure(&outer, SizeF { width: 1000.0, height: 1000.0 });
    let desired = UIElement::desired_size(&inner);
    assert_eq!((desired.width.round(), desired.height.round()), (30.0, 30.0));
}

/// Given_Image.cs:209-232.
#[test]
fn when_path_contains_space() {
    let factory = install_host(1.0);
    let root = window(100.0, 100.0, 1.0);
    let image = Image::create();
    set_object(&image, PROP_IMAGE_SOURCE, &bitmap("ms-appx:///Assets/image with space in path.png"));
    track_image(&image);
    clear_log();
    root.set_content(&image);
    settle(&root);
    assert_eq!(log(), vec!["Image_ImageOpened".to_string()]);
    assert!(UIElement::render_size(&image).height > 0.0);
    let shot = Shot::take(&root, &factory, 100, 100);
    assert!(shot.has(50, 50, BLUE, 0));
}

/// Given_Image.cs:339-389.
#[test]
fn when_image_source_nullify() {
    let factory = install_host(1.0);
    let root = window(100.0, 100.0, 1.0);
    let parent = Border::create();
    set_size(&parent, 100.0, 100.0);
    set_object(&parent, PROP_BORDER_BACKGROUND, &solid(WHITE));
    let image = image_with("ms-appx:///Assets/square100.png", 1);
    set_size(&image, 100.0, 100.0);
    Border::set_child(&parent, Some(&image)).expect("Child");
    root.set_content(&parent);
    settle(&root);
    let shot = Shot::take(&root, &factory, 100, 100);
    assert!(shot.has(50, 50, BLUE, 0), "center with image");
    image
        .set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Null)
        .expect("Source = null");
    settle(&root);
    let shot = Shot::take(&root, &factory, 100, 100);
    assert!(shot.has(50, 50, WHITE, 0), "center without image");
}

/// Given_Image.cs:467-503.
#[test]
fn when_bitmap_image_should_have_correct_event_sequence() {
    install_host(1.0);
    let root = window(200.0, 200.0, 1.0);
    clear_log();
    let bitmap_image = bitmap("ms-appx:///Assets/test_image_100_150.png");
    BitmapImage::add_image_failed_handler(&bitmap_image, log_bitmap_failed, std::ptr::null_mut(), None);
    BitmapImage::add_image_opened_handler(&bitmap_image, log_bitmap_opened, std::ptr::null_mut(), None);
    let image = Image::create();
    track_image(&image);
    set_object(&image, PROP_IMAGE_SOURCE, &bitmap_image);
    root.set_content(&image);
    settle(&root);
    assert_eq!(
        log(),
        vec!["BitmapImage_ImageOpened. 100x150".to_string(), "Image_ImageOpened".to_string()]
    );
}

/// Given_Image.cs:1026-1040.
#[test]
fn when_image_failed() {
    install_host(1.0);
    let root = window(100.0, 100.0, 1.0);
    let image = Image::create();
    set_size(&image, 100.0, 100.0);
    root.set_content(&image);
    settle(&root);
    track_image(&image);
    clear_log();
    set_object(&image, PROP_IMAGE_SOURCE, &bitmap("ms-appx:///image/definitely/does/not/exist.png"));
    settle(&root);
    assert_eq!(log(), vec!["Image_ImageFailed".to_string()]);
}

/// Given_Image.cs:1152-1194.
#[test]
fn when_alpha_blending() {
    let factory = install_host(1.0);
    let root = window(100.0, 100.0, 1.0);
    let border = Border::create();
    set_size(&border, 100.0, 100.0);
    set_object(&border, PROP_BORDER_BACKGROUND, &solid(WHITE));
    let image = image_with("ms-appx:///Assets/when_alpha_blending.png", 2);
    Border::set_child(&border, Some(&image)).expect("Child");
    root.set_content(&border);
    settle(&root);
    let shot = Shot::take(&root, &factory, 100, 100);
    assert!(shot.has(50, 50, 0xFF80_BF80, 1), "{:?}", shot.at(50, 50));
}

impl Shot {
    /// `ImageAssert.GetColorBounds`: the bounding box `(left, top, right, bottom)` of the pixels
    /// within `tolerance` of `argb` (right/bottom inclusive, as `Rect(x, y, w - 1, h - 1)` reads).
    fn color_bounds(&self, height: u32, argb: u32, tolerance: i32) -> Option<(u32, u32, u32, u32)> {
        let mut bounds: Option<(u32, u32, u32, u32)> = None;
        for y in 0..height {
            for x in 0..self.width {
                if self.has(x, y, argb, tolerance) {
                    bounds = Some(match bounds {
                        None => (x, y, x, y),
                        Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
                    });
                }
            }
        }
        bounds
    }
}

/// Given_Image.cs:38-92: an image in a Grid with a 20px border paints inside the border, over
/// the Grid's background, each colour band of `my500x200.jpg` where WinUI puts it (each edge
/// within 1px, as upstream allows for the filtered downscale).
#[test]
fn when_parent_has_border_thickness() {
    let factory = install_host(1.0);
    let root = window(100.0, 100.0, 1.0);
    let image = image_with("ms-appx:///Assets/my500x200.jpg", 2);
    set_size(&image, 100.0, 100.0);
    track_image(&image);
    let grid = Grid::create();
    set_size(&grid, 100.0, 100.0);
    set_object(&grid, PROP_PANEL_BACKGROUND, &solid(0xFFFF_A500)); // Colors.Orange
    set_object(&grid, PROP_GRID_BORDERBRUSH, &solid(0xFF80_8080)); // Colors.Gray
    grid.set_value(
        PropertyIndex(PROP_GRID_BORDERTHICKNESS),
        Value::Struct(StructValue::Thickness(Thickness {
            left: 20.0,
            top: 20.0,
            right: 20.0,
            bottom: 20.0,
        })),
    )
    .expect("BorderThickness");
    support::append_child(&grid, &image);
    clear_log();
    root.set_content(&grid);
    settle(&root);
    assert_eq!(log(), vec!["Image_ImageOpened".to_string()]);

    let shot = Shot::take(&root, &factory, 100, 100);
    let band = |argb: u32| shot.color_bounds(100, argb, 10).unwrap_or_else(|| panic!("no {argb:08X} pixels"));
    let assert_band = |expected: (u32, u32, u32, u32), argb: u32| {
        let (x, y, w, h) = expected;
        let (l, t, r, b) = band(argb);
        let off = [l.abs_diff(x), t.abs_diff(y), r.abs_diff(x + w), b.abs_diff(y + h)]
            .into_iter()
            .max()
            .unwrap_or(0);
        assert!(off <= 1, "{argb:08X}: expected {expected:?} (each edge within 1px), got ({l}, {t})-({r}, {b})");
    };
    assert_band((20, 20, 59, 59), 0xFFFF_A500); // orange: the Grid background inside the border
    assert_band((20, 30, 59, 19), 0xFFFF_0000); // red
    assert_band((20, 40, 19, 19), 0xFF4B_FF00); // green
    assert_band((44, 40, 19, 19), 0xFFFF_F94B); // yellow
    assert_band((68, 40, 11, 19), 0xFFFF_23E9); // pink
    // The border itself is gray.
    assert!(shot.has(5, 50, 0xFF80_8080, 2), "{:?}", shot.at(5, 50));
}

const EXIF_GREEN: u32 = 0xFF23_B14D;
const EXIF_RED: u32 = 0xFFED_1B24;

/// The image in the window (top-left aligned, so the screenshot of the image is the top-left
/// `RenderSize` of the frame), opened and drawn; returns the shot and the image's pixel size.
fn exif_image(
    source: impl FnOnce() -> Strong<DependencyObject>,
    factory: &SkiaDrawingFactory,
) -> (Shot, u32, u32, Strong<DependencyObject>) {
    let root = window(200.0, 200.0, 1.0);
    let source = source();
    let image = Image::create();
    support::set_enum(&image, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&image, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    track_image(&image);
    clear_log();
    set_object(&image, PROP_IMAGE_SOURCE, &source);
    root.set_content(&image);
    settle(&root);
    assert_eq!(log(), vec!["Image_ImageOpened".to_string()], "ImageOpened");
    let size = UIElement::render_size(&image);
    assert!(size.width > 10.0 && size.height > 10.0, "{size:?}");
    let shot = Shot::take(&root, factory, 200, 200);
    (shot, size.width as u32, size.height as u32, source)
}

/// `When_Exif_Rotated_Common` (Given_Image.cs:1222-1235): green at the top, red at the bottom.
fn assert_exif_upright(shot: &Shot, width: u32, height: u32) {
    assert!(shot.has(width / 2, 5, EXIF_GREEN, 5), "top {:?}", shot.at(width / 2, 5));
    assert!(
        shot.has(width / 2, height - 5, EXIF_RED, 5),
        "bottom {:?}",
        shot.at(width / 2, height - 5)
    );
}

/// Given_Image.cs:1095-1106.
#[test]
fn when_exif_rotated_ms_appx() {
    let factory = install_host(1.0);
    let (shot, width, height, _) = exif_image(|| bitmap("ms-appx:///Assets/testimage_exif_rotated.jpg"), &factory);
    assert_exif_upright(&shot, width, height);
}

/// Given_Image.cs:1108-1133: the oriented image is wider than tall again (the stored pixels are
/// transposed), red on the left half and green on the right half.
#[test]
fn when_exif_rotated_ms_appx_unequal_dimensions() {
    let factory = install_host(1.0);
    let (shot, width, height, source) = exif_image(
        || bitmap("ms-appx:///Assets/testimage_exif_rotated_different_dimensions.jpg"),
        &factory,
    );
    assert!(
        BitmapImage::pixel_width(&source) > BitmapImage::pixel_height(&source),
        "natural size is the upright one: {}x{}",
        BitmapImage::pixel_width(&source),
        BitmapImage::pixel_height(&source)
    );
    let mid = height / 2;
    let at = |x: f32| x as u32;
    assert!(shot.has(5, mid, EXIF_RED, 5), "{:?}", shot.at(5, mid));
    assert!(shot.has(at(width as f32 / 2.2), mid, EXIF_RED, 5));
    assert!(shot.has(at(width as f32 / 1.8), mid, EXIF_GREEN, 5));
    assert!(shot.has(width - 5, mid, EXIF_GREEN, 5), "{:?}", shot.at(width - 5, mid));
}

thread_local! {
    static APPDATA_ROOT: RefCell<String> = const { RefCell::new(String::new()) };
}

extern "C" fn appdata_root(_ctx: *mut c_void, sink_ctx: *mut c_void, sink: uno_host::services::StrSink) -> u32 {
    let root = APPDATA_ROOT.with(|root| root.borrow().clone());
    sink(sink_ctx, root.as_ptr(), root.len());
    1
}

/// The test plays the host: it reads the requested file from disk.
extern "C" fn appdata_read(
    _ctx: *mut c_void,
    ptr: *const u8,
    len: usize,
    sink_ctx: *mut c_void,
    sink: uno_host::services::BytesSink,
) -> u32 {
    // SAFETY: the core passes a UTF-8 path valid for `len` bytes during the call.
    let path = unsafe { std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) }.unwrap_or_default();
    match std::fs::read(path) {
        Ok(bytes) => {
            sink(sink_ctx, bytes.as_ptr(), bytes.len());
            1
        }
        Err(_) => 0,
    }
}

/// Given_Image.cs:1135-1150: the package JPEG copied into `ApplicationData.LocalFolder` and
/// loaded through `ms-appdata:///Local/`. The core has no file-write API (D-18), so the test, as
/// the host, writes the copy (as `when_loaded_from_app_data_local_folder` in uno-appmodel).
#[test]
fn when_exif_rotated_ms_app_data() {
    let factory = install_host(1.0);
    let scratch = std::env::temp_dir().join(format!("uno-element-exif-appdata-{}", std::process::id()));
    APPDATA_ROOT.with(|root| *root.borrow_mut() = scratch.to_string_lossy().replace('\\', "/"));
    uno_host::services::install(uno_host::services::HostServices {
        application_data_root: Some(appdata_root),
        read_file: Some(appdata_read),
        ..uno_host::services::HostServices::EMPTY
    })
    .expect("install the disk host");
    let local = scratch.join("LocalState");
    std::fs::create_dir_all(&local).expect("LocalState");
    let file_name = "exif-rotated-copy.jpg";
    std::fs::copy(package_root().join("Assets/testimage_exif_rotated.jpg"), local.join(file_name))
        .expect("copy into LocalFolder");

    let (shot, width, height, _) = exif_image(|| bitmap(&format!("ms-appdata:///Local/{file_name}")), &factory);
    uno_host::services::uninstall();
    let _ = std::fs::remove_dir_all(&scratch);
    assert_exif_upright(&shot, width, height);
}

/// Given_Image.cs:1196-1220: `BitmapImage.SetSourceAsync` over the file's stream (the host reads
/// the stream; the core takes its bytes).
#[test]
fn when_exif_rotated_from_stream() {
    let factory = install_host(1.0);
    let bytes = std::fs::read(package_root().join("Assets/testimage_exif_rotated.jpg")).expect("asset");
    let (shot, width, height, _) = exif_image(
        || {
            let source = BitmapImage::create();
            // The decode is posted: SetSourceAsync completes on a later pump, which the scene's
            // settle runs.
            BitmapImage::set_source(&source, &bytes);
            source
        },
        &factory,
    );
    assert_exif_upright(&shot, width, height);
}

fn webp_image(uri: &str) -> (support::TestRoot, Strong<DependencyObject>) {
    install_host(1.0);
    let root = window(100.0, 100.0, 1.0);
    let image = image_with(uri, 2);
    set_size(&image, 100.0, 100.0);
    track_image(&image);
    clear_log();
    root.set_content(&image);
    settle(&root);
    (root, image)
}

/// Given_Image.cs:1241-1258.
#[test]
fn when_static_web_p_loads() {
    let _ = webp_image("ms-appx:///Assets/Formats/uno-overalls.webp");
    assert_eq!(log(), vec!["Image_ImageOpened".to_string()]);
}

/// Given_Image.cs:1260-1277.
#[test]
fn when_animated_web_p_loads() {
    let _ = webp_image("ms-appx:///Assets/Formats/animated.webp");
    assert_eq!(log(), vec!["Image_ImageOpened".to_string()]);
}

/// Given_Image.cs:1279-1320: the centre pixel changes as the (host) clock advances.
#[test]
fn when_animated_web_p_changes_frames() {
    let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    let (root, _image) = webp_image("ms-appx:///Assets/Formats/animated.webp");
    let first = Shot::take(&root, &factory, 100, 100).at(50, 50);
    let mut changed = false;
    for step in 1..=50u64 {
        root.pump_at(step * 100_000_000);
        if Shot::take(&root, &factory, 100, 100).at(50, 50) != first {
            changed = true;
            break;
        }
    }
    assert!(changed, "Animated WebP should show different frames over time");
}

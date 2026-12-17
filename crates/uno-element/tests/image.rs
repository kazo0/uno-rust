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
use uno_element::{Image, UIElement, composition_target};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::{
    AssetLoader, BitmapImage, LoadError, complete_load, install_asset_loader, install_image_decoder,
    set_display_scale,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGE_SOURCE, PROP_IMAGE_STRETCH};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 1.75];

/// `image-stretch` (tools/oracles/layout-oracle/Scenes/ImageScenes.cs).
const STRETCHES: [(&str, i64); 4] = [("none", 0), ("fill", 1), ("uniform", 2), ("uniformtofill", 3)];

const OVERALLS: &str = "ms-appx:///Assets/uno-overalls.png";

/// The test package (`tests/assets/package`).
fn package_root() -> PathBuf {
    support::repo_root().join("tests/assets/package")
}

thread_local! {
    static SERVE_ROOT: RefCell<PathBuf> = RefCell::new(PathBuf::new());
    static REQUESTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COMPLETIONS: RefCell<Vec<(u64, Result<Arc<[u8]>, LoadError>)>> = const { RefCell::new(Vec::new()) };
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

#[allow(dead_code)]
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
    for _ in 0..32 {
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
fn winui_override(scale: f32, name: &str) -> (Option<(f32, f32)>, Option<(f32, f32)>) {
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

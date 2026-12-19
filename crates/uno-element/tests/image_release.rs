//! Image surface release (CTRL-01 Image, plan 07-23): a source releases the pixels it decoded
//! once nothing displays them and their wait ends, keeps what a subscriber still draws until it
//! draws the replacement, and shares cached loads without releasing them (Uno #25114, #25596).
//!
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image_Release.cs
//!
//! The Uno tests run against a window, a loopback HTTP server and a decoder that records every
//! image it produces. Here the window is a `TestRoot` driven by `settle` (frame pipeline plus
//! dispatcher pumps at a test clock), the "server" is a gated host loader (requests for
//! `Gated/*.png` are held until released, then served the 100x100 square, as Uno's
//! `GatedImageServer` holds its responses), and the tracking decoder keeps a weak reference to
//! every decoded frame: a frame is released once nothing holds it. `GetSurface(source)` is
//! `BitmapImage::image_data(source)`, the data the probe subscription would be given.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::{Rc, Weak as RcWeak};
use std::sync::{Arc, Weak};

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_element::{Image, ImageBrush, Panel, StackPanel, UIElement, UIElementCollection};
use uno_gfx::{DrawingFactory, GfxError, Image as GfxImage, ImageEncoderDecoder, ImageFrames};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::pending_image_releases;
use uno_imaging::{
    AssetLoader, BitmapImage, ImageData, ImageSurface, LoadError, complete_load, install_asset_loader,
    install_image_decoder, set_enable_bitmap_image_cache,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BITMAPIMAGE_CREATEOPTIONS, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGEBRUSH_IMAGESOURCE, PROP_IMAGE_SOURCE, PROP_IMAGE_STRETCH,
    PROP_STACKPANEL_ORIENTATION, TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

const ASSET: &str = "ms-appx:///Assets/my500x200.jpg";
const SQUARE: &str = "ms-appx:///Assets/square100.png";
const TALL: &str = "ms-appx:///Assets/test_image_100_150.png";
const MISSING: &str = "ms-appx:///Assets/does-not-exist.png";
/// `server.Uri`: held while the gate is closed, then served the 100x100 square.
const SERVER: &str = "ms-appx:///Gated/server.png";
/// `new Uri(server.Uri, "?second")`: another URL of the same server.
const SERVER_SECOND: &str = "ms-appx:///Gated/second.png";

const MS: u64 = 1_000_000;
const UNLIMITED: u64 = u64::MAX;

// ---------------------------------------------------------------------------------------------
// Host: a deferred package loader with a gate, and a decoder that tracks what it decodes.
// ---------------------------------------------------------------------------------------------

type Completion = (u64, Result<Arc<[u8]>, LoadError>);

thread_local! {
    static COMPLETIONS: RefCell<Vec<Completion>> = const { RefCell::new(Vec::new()) };
    static GATE_CLOSED: Cell<bool> = const { Cell::new(true) };
    static HELD: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static SERVER_REQUESTS: Cell<u32> = const { Cell::new(0) };
    static REQUESTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static TRACKED: RefCell<Vec<(u32, u32, Weak<dyn GfxImage>)>> = const { RefCell::new(Vec::new()) };
    static NOW: Cell<u64> = const { Cell::new(0) };
}

fn package_root() -> PathBuf {
    support::repo_root().join("tests/assets/package")
}

/// Answers a request on the next pump, as the headless host does; a `Gated/` request is held
/// while the gate is closed.
extern "C" fn gated_loader(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let Some(path) = uno_imaging::request_path(request_id) else {
        return;
    };
    let path = path.as_str().to_string();
    REQUESTS.with(|requests| requests.borrow_mut().push(path.clone()));
    let result = if let Some(name) = path.strip_prefix("Gated/") {
        if name.contains(".scale-") {
            Err(LoadError::NotFound)
        } else {
            SERVER_REQUESTS.with(|count| count.set(count.get() + 1));
            if GATE_CLOSED.with(Cell::get) {
                HELD.with(|held| held.borrow_mut().push(request_id));
                return;
            }
            Ok(square_bytes())
        }
    } else {
        match std::fs::read(package_root().join(&path)) {
            Ok(bytes) => Ok(Arc::from(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
            Err(error) => Err(LoadError::Io(error.to_string())),
        }
    };
    defer(request_id, result);
}

fn square_bytes() -> Arc<[u8]> {
    Arc::from(std::fs::read(package_root().join("Assets/square100.png")).expect("square100.png"))
}

fn defer(request_id: u64, result: Result<Arc<[u8]>, LoadError>) {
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

/// `server.ReleaseResponses()`: serves the held requests and opens the gate.
fn release_responses() {
    GATE_CLOSED.with(|gate| gate.set(false));
    for request_id in HELD.with(|held| std::mem::take(&mut *held.borrow_mut())) {
        defer(request_id, Ok(square_bytes()));
    }
}

/// `server.HoldResponses()`.
fn hold_responses() {
    GATE_CLOSED.with(|gate| gate.set(true));
}

/// `server.RequestCount`.
fn server_requests() -> u32 {
    SERVER_REQUESTS.with(Cell::get)
}

/// How many times the loader was asked for `path`.
fn requests_for(path: &str) -> usize {
    REQUESTS.with(|requests| requests.borrow().iter().filter(|p| *p == path).count())
}

/// Uno's `TrackingDecoder`: records a weak reference to every frame it decodes.
struct TrackingDecoder(Box<dyn ImageEncoderDecoder>);

impl ImageEncoderDecoder for TrackingDecoder {
    fn decode(&self, bytes: &[u8]) -> Result<ImageFrames, GfxError> {
        let frames = self.0.decode(bytes)?;
        TRACKED.with(|tracked| {
            let mut tracked = tracked.borrow_mut();
            for frame in frames.frames() {
                tracked.push((frame.width(), frame.height(), Arc::downgrade(frame)));
            }
        });
        Ok(frames)
    }

    fn decode_header(&self, bytes: &[u8]) -> Result<(u32, u32, u32), GfxError> {
        self.0.decode_header(bytes)
    }

    fn encode_png(&self, image: &dyn GfxImage) -> Result<Vec<u8>, GfxError> {
        self.0.encode_png(image)
    }
}

/// `decoder.Count(width, height)`.
fn decodes(width: u32, height: u32) -> usize {
    TRACKED.with(|tracked| tracked.borrow().iter().filter(|(w, h, _)| *w == width && *h == height).count())
}

/// Decodes of that size whose frames are still alive.
fn kept(width: u32, height: u32) -> usize {
    TRACKED.with(|tracked| {
        tracked
            .borrow()
            .iter()
            .filter(|(w, h, frame)| *w == width && *h == height && frame.strong_count() > 0)
            .count()
    })
}

/// Decoded frames of any size still alive (`decoder.All.Count(d => !d.IsReleased)`).
fn kept_all() -> usize {
    TRACKED.with(|tracked| tracked.borrow().iter().filter(|(_, _, frame)| frame.strong_count() > 0).count())
}

/// The test window: a content root, the gated loader, the tracking decoder, a test clock.
struct Window {
    root: support::TestRoot,
}

impl Window {
    fn new() -> Window {
        let root = support::TestRoot::new(SizeF { width: 2000.0, height: 400.0 }, 1.0);
        let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
        install_image_decoder(Box::new(TrackingDecoder(factory.create_image_decoder())));
        install_asset_loader(AssetLoader::new(std::ptr::null_mut(), gated_loader));
        Window { root }
    }

    /// `WindowHelper.WindowContent = content`.
    fn set_content(&self, content: Option<&Strong<DependencyObject>>) {
        self.root
            .content_root()
            .set_root_visual(content.cloned())
            .expect("root visual");
    }

    /// `WindowHelper.WaitForIdle`: frames and pumps at the test clock until nothing is posted.
    fn settle(&self) {
        for _ in 0..512 {
            self.frame();
            if !self.root.has_posted_work() {
                break;
            }
            self.root.pump_at(NOW.with(Cell::get));
        }
        self.frame();
    }

    fn frame(&self) {
        uno_element::prepare_frame(&self.root.content_root(), NOW.with(Cell::get)).expect("frame");
    }

    /// Advances the test clock by `ns` and runs what is due.
    fn advance(&self, ns: u64) {
        NOW.with(|now| now.set(now.get() + ns));
        self.root.pump_at(NOW.with(Cell::get));
        self.settle();
    }

    /// `UITestHelper.Load(content)`.
    fn load(&self, content: &Strong<DependencyObject>) {
        self.set_content(Some(content));
        self.settle();
    }
}

// ---------------------------------------------------------------------------------------------
// Elements and handlers.
// ---------------------------------------------------------------------------------------------

fn bitmap(uri: &str) -> Strong<DependencyObject> {
    let source = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&source, Some(uri));
    source
}

fn set_uri(source: &Strong<DependencyObject>, uri: Option<&str>) {
    BitmapImage::set_uri_source_from_string(source, uri);
}

/// `new Image { Width, Height, Source }` (a `None` size is auto).
fn image(source: &Strong<DependencyObject>, size: Option<(f64, f64)>) -> Strong<DependencyObject> {
    let image = Image::create();
    if let Some((width, height)) = size {
        support::set_f64(&image, PROP_FRAMEWORKELEMENT_WIDTH, width);
        support::set_f64(&image, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    }
    set_source(&image, Some(source));
    image
}

fn sized_image(source: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    image(source, Some((100.0, 40.0)))
}

fn set_source(image: &Strong<DependencyObject>, source: Option<&Strong<DependencyObject>>) {
    let value = source.map_or(Value::Null, |source| Value::Object(source.clone()));
    image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), value).expect("Source");
}

fn brush(source: Option<&Strong<DependencyObject>>) -> Strong<DependencyObject> {
    let brush = ImageBrush::create();
    if let Some(source) = source {
        set_brush_source(&brush, Some(source));
    }
    brush
}

fn set_brush_source(brush: &Strong<DependencyObject>, source: Option<&Strong<DependencyObject>>) {
    let value = source.map_or(Value::Null, |source| Value::Object(source.clone()));
    brush.set_value(PropertyIndex(PROP_IMAGEBRUSH_IMAGESOURCE), value).expect("ImageSource");
}

fn border(brush: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let border = uno_element::Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    border
        .set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(brush.clone()))
        .expect("Background");
    border
}

fn panel() -> Strong<DependencyObject> {
    StackPanel::create()
}

/// `new StackPanel { Orientation = Horizontal, Height = 40 }`.
fn row() -> Strong<DependencyObject> {
    let panel = StackPanel::create();
    support::set_enum(&panel, PROP_STACKPANEL_ORIENTATION, 1);
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    panel
}

fn add(panel: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    support::append_child(panel, child);
}

fn remove(panel: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(panel).expect("children");
    let index = UIElementCollection::index_of(&children, &Value::Object(child.clone()));
    assert!(index >= 0, "the child is in the panel");
    UIElementCollection::remove_at(&children, index as u32).expect("remove");
}

fn surface_of(source: &DependencyObject) -> Option<Rc<ImageSurface>> {
    BitmapImage::image_data(source).surface().cloned()
}

fn actual_width(element: &DependencyObject) -> f32 {
    UIElement::render_size(element).width
}

thread_local! {
    static ACTIONS: RefCell<Vec<Rc<dyn Fn()>>> = const { RefCell::new(Vec::new()) };
}

/// Registers `f` and returns the handler context that runs it (re-entrantly).
fn action(f: impl Fn() + 'static) -> *mut c_void {
    ACTIONS.with(|actions| {
        let mut actions = actions.borrow_mut();
        actions.push(Rc::new(f));
        std::ptr::without_provenance_mut(actions.len())
    })
}

fn run_action(ctx: *mut c_void) {
    let f = ACTIONS.with(|actions| actions.borrow().get(ctx.addr() - 1).cloned());
    if let Some(f) = f {
        f();
    }
}

extern "C" fn routed_action(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut uno_element::RoutedEventArgs) {
    run_action(ctx);
}

extern "C" fn bitmap_action(ctx: *mut c_void, _sender: &DependencyObject) {
    run_action(ctx);
}

extern "C" fn bitmap_failed_action(ctx: *mut c_void, _sender: &DependencyObject, _args: &uno_imaging::ImageFailedEventArgs) {
    run_action(ctx);
}

fn on_image_opened(image: &Strong<DependencyObject>, f: impl Fn() + 'static) {
    UIElement::add_handler(image, Image::IMAGE_OPENED, routed_action, action(f), None, false);
}

fn on_image_failed(image: &Strong<DependencyObject>, f: impl Fn() + 'static) {
    UIElement::add_handler(image, Image::IMAGE_FAILED, routed_action, action(f), None, false);
}

fn on_brush_opened(brush: &Strong<DependencyObject>, f: impl Fn() + 'static) {
    UIElement::add_handler(brush, ImageBrush::IMAGE_OPENED, routed_action, action(f), None, false);
}

fn on_bitmap_opened(bitmap: &Strong<DependencyObject>, f: impl Fn() + 'static) {
    BitmapImage::add_image_opened_handler(bitmap, bitmap_action, action(f), None);
}

fn on_bitmap_failed(bitmap: &Strong<DependencyObject>, f: impl Fn() + 'static) {
    BitmapImage::add_image_failed_handler(bitmap, bitmap_failed_action, action(f), None);
}

/// A counter incremented by a handler.
fn counter() -> (Rc<Cell<u32>>, impl Fn() + 'static) {
    let count = Rc::new(Cell::new(0));
    let increment = {
        let count = Rc::clone(&count);
        move || count.set(count.get() + 1)
    };
    (count, increment)
}

fn count_image_opened(image: &Strong<DependencyObject>) -> Rc<Cell<u32>> {
    let (count, increment) = counter();
    on_image_opened(image, increment);
    count
}

fn count_bitmap_opened(bitmap: &Strong<DependencyObject>) -> Rc<Cell<u32>> {
    let (count, increment) = counter();
    on_bitmap_opened(bitmap, increment);
    count
}

/// `LoadAndWaitForOpened(image)`.
fn load_and_wait_for_opened(window: &Window, image: &Strong<DependencyObject>) {
    let opened = count_image_opened(image);
    window.load(image);
    assert!(opened.get() >= 1, "the Image opens");
}

/// `AddAndWaitForOpened(panel, image)`.
fn add_and_wait_for_opened(window: &Window, panel: &Strong<DependencyObject>, image: &Strong<DependencyObject>) {
    let opened = count_image_opened(image);
    add(panel, image);
    window.settle();
    assert!(opened.get() >= 1, "the Image opens");
}

/// `ReleaseAfterLayoutPass()`: a limit of 0 releases what nothing displays after the layout pass.
fn release_after_layout_pass() {
    pending_image_releases::set_max_undisplayed_image_bytes(0);
}

// ---------------------------------------------------------------------------------------------
// Given_Image_Release.
// ---------------------------------------------------------------------------------------------

#[test]
fn when_unloaded_then_decoded_image_released() {
    // The source owns its decoded data only when the cache does not share it between sources.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    load_and_wait_for_opened(&window, &image);
    let surface = surface_of(&bitmap).expect("Pre-condition: the bitmap is decoded while an Image shows it");
    assert!(!surface.is_released());

    window.set_content(None);
    window.settle();
    assert!(
        surface.is_released(),
        "Nothing displays the bitmap once its only Image is unloaded, so its decoded pixels must be released"
    );
    assert!(!BitmapImage::is_opened(&bitmap), "The source must not keep data it released");
    assert_eq!(kept(500, 200), 0, "the decoded frames are freed");

    // Showing it again decodes it again.
    window.load(&image);
    assert!(BitmapImage::is_opened(&bitmap), "An Image that is loaded again must decode its source again");
    assert!(surface_of(&bitmap).is_some_and(|surface| !surface.is_released()));
}

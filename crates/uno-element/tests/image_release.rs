//! Image surface release (CTRL-01 Image, plan 07-23): a source releases the pixels it decoded
//! once nothing displays them and their wait ends, keeps what a subscriber still draws until it
//! draws the replacement, and shares cached loads without releasing them (Uno #25114, #25596).
//!
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image_Release.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs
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
use std::rc::Rc;
use std::sync::{Arc, Weak};

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_element::{Image, ImageBrush, Panel, StackPanel, UIElement, UIElementCollection};
use uno_gfx::{DrawingFactory, FrameDecoder, GfxError, Image as GfxImage, ImageEncoderDecoder, ImageFrames};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::pending_image_releases;
use uno_imaging::{
    AssetLoader, BitmapImage, ImageData, ImageSurface, LoadError, complete_load, install_asset_loader,
    install_image_decoder, set_enable_bitmap_image_cache,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BITMAPIMAGE_CREATEOPTIONS, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGEBRUSH_IMAGESOURCE, PROP_IMAGE_SOURCE,
    PROP_STACKPANEL_ORIENTATION, TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

const ASSET: &str = "ms-appx:///Assets/my500x200.jpg";
const SQUARE: &str = "ms-appx:///Assets/square100.png";
const TALL: &str = "ms-appx:///Assets/test_image_100_150.png";
/// 480 x 480; the first eight frames are shown for 60 or 70 ms each.
const ANIMATED: &str = "ms-appx:///Assets/Formats/animated.gif";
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

/// A decoded frame: its size and a weak reference that dies once the frame is released.
type Tracked = (u32, u32, Weak<dyn GfxImage>);

thread_local! {
    static COMPLETIONS: RefCell<Vec<Completion>> = const { RefCell::new(Vec::new()) };
    static GATE_CLOSED: Cell<bool> = const { Cell::new(true) };
    static HELD: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static SERVER_REQUESTS: Cell<u32> = const { Cell::new(0) };
    static REQUESTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static TRACKED: RefCell<Vec<Tracked>> = const { RefCell::new(Vec::new()) };
    /// Animated files whose decoder object lives.
    static OPEN_FILES: Cell<u32> = const { Cell::new(0) };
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

fn track(picture: &Arc<dyn GfxImage>) {
    let tracked = (picture.width(), picture.height(), Arc::downgrade(picture));
    TRACKED.with(|pictures| pictures.borrow_mut().push(tracked));
}

/// Records the frames that are decoded while an animated image plays.
struct TrackingFrames(ImageFrames);

impl Drop for TrackingFrames {
    fn drop(&mut self) {
        OPEN_FILES.with(|count| count.set(count.get() - 1));
    }
}

impl FrameDecoder for TrackingFrames {
    fn decode_frame(&self, index: u32, base: Option<(u32, &dyn GfxImage)>) -> Result<Arc<dyn GfxImage>, GfxError> {
        let picture = self.0.decode_frame(index, base)?;
        track(&picture);
        Ok(picture)
    }
}

/// Uno's `TrackingDecoder`: records a weak reference to every frame it decodes.
struct TrackingDecoder(Box<dyn ImageEncoderDecoder>);

impl ImageEncoderDecoder for TrackingDecoder {
    fn decode(&self, bytes: &[u8]) -> Result<ImageFrames, GfxError> {
        let frames = self.0.decode(bytes)?;
        let first = frames.take_first_picture()?;
        track(&first);
        if frames.len() < 2 {
            return Ok(frames);
        }
        let rules = (0..frames.len() as u32).map(|index| frames.rule(index).expect("a rule for each frame")).collect();
        let (durations, loop_count) = (frames.durations_ms().to_vec(), frames.loop_count());
        OPEN_FILES.with(|count| count.set(count.get() + 1));
        ImageFrames::animated(first, durations, loop_count, rules, Box::new(TrackingFrames(frames)))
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
    factory: SkiaDrawingFactory,
}

impl Window {
    fn new() -> Window {
        let root = support::TestRoot::new(SizeF { width: 2000.0, height: 400.0 }, 1.0);
        let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
        install_image_decoder(Box::new(TrackingDecoder(factory.create_image_decoder())));
        install_asset_loader(AssetLoader::new(std::ptr::null_mut(), gated_loader));
        Window { root, factory }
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

    /// Runs a full frame (record and commit) and returns how many elements it re-recorded.
    fn render(&self) -> u64 {
        let root = self.root.content_root();
        uno_element::frame(&root, &self.factory, NOW.with(Cell::get)).expect("frame");
        root.recorded_element_count()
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

/// Animated files that are open.
fn open_files() -> u32 {
    OPEN_FILES.with(Cell::get)
}

/// An `Image` of the 480 x 480 animated.gif that has played some frames in `window`.
fn playing_image(window: &Window, source: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let image = sized_image(source);
    load_and_wait_for_opened(window, &image);
    for _ in 0..3 {
        window.advance(70 * MS);
        window.render();
    }
    assert!(Image::frame_index(&image) > 1, "Pre-condition: the Image plays");
    assert_eq!((kept(480, 480), open_files()), (1, 1), "Pre-condition: one picture of one open file");
    image
}

/// The pictures belong to the `Image`, so they go when it leaves. The file belongs to the source and
/// waits as a still image does.
#[test]
fn when_animated_image_unloaded_then_its_pictures_go_and_later_the_file() {
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(1_000 * MS);
    let bitmap = bitmap(ANIMATED);
    let _image = playing_image(&window, &bitmap);
    let surface = surface_of(&bitmap).expect("a surface");
    let decoded = decodes(480, 480);

    window.set_content(None);
    assert_eq!(kept(480, 480), 0, "the pictures go at once");
    window.settle();
    window.advance(999 * MS);
    assert_eq!((kept(480, 480), open_files()), (0, 1), "the source waits before it lets go of the file");
    assert!(!surface.is_released());

    window.advance(MS);
    assert!(surface.is_released());
    assert_eq!((kept(480, 480), open_files()), (0, 0), "the decoder object is dropped with the file");
    assert_eq!(decodes(480, 480), decoded, "nothing was decoded outside the tree");
}

/// The bitmap cache keeps the file for the next source, and no picture of the `Image`.
#[test]
fn when_cached_animated_image_unloaded_then_only_the_file_stays() {
    let window = Window::new();
    pending_image_releases::set_release_delay_ns(1_000 * MS);
    let bitmap = bitmap(ANIMATED);
    let _image = playing_image(&window, &bitmap);

    window.set_content(None);
    assert_eq!(kept(480, 480), 0, "the pictures go at once");
    window.settle();
    window.advance(2_000 * MS);
    assert_eq!((kept(480, 480), open_files()), (0, 1), "the cache keeps the file");
}

/// The first picture that a brush paints belongs to the surface: it goes with the file, or stays in
/// the bitmap cache.
#[test]
fn when_brush_of_animated_image_replaced_then_its_picture_goes_with_the_file() {
    for cached in [false, true] {
        let window = Window::new();
        set_enable_bitmap_image_cache(cached);
        pending_image_releases::set_release_delay_ns(1_000 * MS);
        let bitmap = bitmap(ANIMATED);
        let brush = brush(Some(&bitmap));
        window.load(&border(&brush));
        window.render();
        assert_eq!((kept(480, 480), open_files()), (1, 1), "the brush paints the picture of the load");
        assert_eq!(decodes(480, 480), 1);
        // Held here, as an Image outside the tree holds what it drew.
        let surface = surface_of(&bitmap).expect("a surface");

        set_brush_source(&brush, None);
        window.settle();
        window.advance(2_000 * MS);
        let left = if cached { (1, 1) } else { (0, 0) };
        assert_eq!((kept(480, 480), open_files()), left, "cached: {cached}");
        assert_eq!(surface.is_released(), !cached);
        TRACKED.with(|tracked| tracked.borrow_mut().clear());
    }
}

// ---------------------------------------------------------------------------------------------
// More helpers: subscriptions, a measure hook, property observers.
// ---------------------------------------------------------------------------------------------

extern "C" fn data_action(ctx: *mut c_void, _source: &DependencyObject, _data: &ImageData) {
    run_action(ctx);
}

/// `source.Subscribe(data => f())` (a subscriber that draws what it is given at once).
fn subscribe(source: &Strong<DependencyObject>, f: impl Fn() + 'static) -> uno_imaging::Subscription {
    uno_imaging::subscribe(source, data_action, action(f), None, None, true)
}

extern "C" fn property_action(ctx: *mut c_void, _sender: *const DependencyObject, _change: *const uno_props::PropertyChange) {
    run_action(ctx);
}

/// `RegisterPropertyChangedCallback(BitmapSource.PixelWidthProperty, ...)`.
fn on_pixel_width_changed(bitmap: &Strong<DependencyObject>, f: impl Fn() + 'static) {
    bitmap.register_property_changed_callback(
        PropertyIndex(uno_meta::tables::PROP_BITMAPSOURCE_PIXELWIDTH),
        property_action,
        action(f),
    );
}

fn on_loaded(element: &Strong<DependencyObject>, f: impl Fn() + 'static) {
    UIElement::add_handler(element, uno_element::FrameworkElement::LOADED, routed_action, action(f), None, false);
}

thread_local! {
    static MEASURING: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static RENDERING: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

static MEASURE_HOOK_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(Panel::class_vtable()),
    measure_override: Some(measure_hook_measure),
    ..ClassVTable::EMPTY
};

fn measure_hook_measure(_element: &DependencyObject, _available: SizeF) -> SizeF {
    if let Some(measuring) = MEASURING.with(|hook| hook.borrow().clone()) {
        measuring();
    }
    SizeF::default()
}

/// Uno's `MeasureHook`: runs `Measuring` from its measure.
fn measure_hook() -> Strong<DependencyObject> {
    Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &MEASURE_HOOK_VTABLE)
}

fn set_measuring(f: impl Fn() + 'static) {
    MEASURING.with(|hook| *hook.borrow_mut() = Some(Rc::new(f)));
}

fn rendering_handler(_ctx: usize, _time: u64) {
    if let Some(rendering) = RENDERING.with(|hook| hook.borrow().clone()) {
        rendering();
    }
}

fn is_same(value: Value, object: &Strong<DependencyObject>) -> bool {
    matches!(value, Value::Object(current) if std::ptr::eq(&*current, &**object))
}

fn image_source_is(image: &DependencyObject, source: &Strong<DependencyObject>) -> bool {
    is_same(image.get_value(PropertyIndex(PROP_IMAGE_SOURCE)), source)
}

fn brush_source_is(brush: &DependencyObject, source: &Strong<DependencyObject>) -> bool {
    is_same(brush.get_value(PropertyIndex(PROP_IMAGEBRUSH_IMAGESOURCE)), source)
}

fn read_asset(uri: &str) -> Vec<u8> {
    std::fs::read(package_root().join(uri.trim_start_matches("ms-appx:///"))).expect("asset")
}

fn same(a: &Option<Rc<ImageSurface>>, b: &Option<Rc<ImageSurface>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

fn released(surface: &Option<Rc<ImageSurface>>) -> bool {
    surface.as_ref().is_some_and(|surface| surface.is_released())
}

fn alive(surface: &Option<Rc<ImageSurface>>) -> bool {
    surface.as_ref().is_some_and(|surface| !surface.is_released())
}

/// Completes the cache entry for the server's image (Uno's warm-up `AddAndWaitForOpened`).
fn complete_server_cache_entry(window: &Window, panel: &Strong<DependencyObject>) {
    add_and_wait_for_opened(window, panel, &sized_image(&bitmap(SERVER)));
}

fn image_with_source(source: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    image(source, None)
}

fn ignore_release(_ctx: usize) {}

// ---------------------------------------------------------------------------------------------
// Given_Image_Release (continued).
// ---------------------------------------------------------------------------------------------

#[test]
fn when_failed_image_reloaded_then_source_not_retried() {
    // A source that failed stays failed until it changes, as on WinUI: its only Image, unloaded
    // and loaded again, is not given a retry, so nothing is requested or raised again.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    let panel = panel();
    window.load(&panel);

    let bitmap = bitmap(MISSING);
    let image = sized_image(&bitmap);
    let (bitmap_failed, increment) = counter();
    on_bitmap_failed(&bitmap, increment);
    let (image_failed, increment) = counter();
    on_image_failed(&image, increment);

    add(&panel, &image);
    window.settle();
    assert_eq!(image_failed.get(), 1, "Pre-condition: the source fails");

    remove(&panel, &image);
    window.settle();
    add(&panel, &image);
    window.settle();
    window.advance(1000 * MS);

    assert_eq!(requests_for("Assets/does-not-exist.png"), 1, "The failed source must not be requested again");
    assert_eq!(bitmap_failed.get(), 1, "BitmapImage.ImageFailed must not be raised again");
    assert_eq!(image_failed.get(), 1, "Image.ImageFailed must not be raised again");
}

#[test]
fn when_decoded_again_after_release_then_image_opened_raised_once() {
    // WinUI raises ImageOpened once per source; decoding the same source again after its release
    // is not a new open.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    let bitmap_opened = count_bitmap_opened(&bitmap);
    let image_opened = count_image_opened(&image);
    window.load(&image);

    window.set_content(None);
    window.settle();
    assert!(!BitmapImage::is_opened(&bitmap), "Pre-condition: the decoded data is released while nothing displays it");

    window.load(&image);
    assert!(BitmapImage::is_opened(&bitmap), "Pre-condition: the bitmap is decoded again");
    assert_eq!(decodes(500, 200), 2, "Pre-condition: decoded twice");
    assert_eq!(bitmap_opened.get(), 1, "BitmapImage.ImageOpened is raised once per source");
    assert_eq!(image_opened.get(), 1, "Image.ImageOpened is raised once per source");

    // A new source is a new open.
    set_uri(&bitmap, Some(SQUARE));
    window.settle();
    assert_eq!(bitmap_opened.get(), 2, "A new UriSource raises BitmapImage.ImageOpened again");
    assert_eq!(image_opened.get(), 2, "A new UriSource raises Image.ImageOpened again");
}

#[test]
fn when_moved_before_next_layout_pass_then_decoded_image_kept() {
    // Moving an Image to another parent unloads it and loads it again: even with a limit of 0,
    // which releases what nothing displays after the pass, it keeps its pixels rather than
    // releasing them and decoding them again.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();
    let first = panel();
    let second = panel();
    let root = panel();
    add(&root, &first);
    add(&root, &second);
    window.load(&root);

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    let bitmap_opened = count_bitmap_opened(&bitmap);
    let image_opened = count_image_opened(&image);
    add_and_wait_for_opened(&window, &first, &image);
    let surface = surface_of(&bitmap);
    let decoded = decodes(500, 200);

    remove(&first, &image);
    add(&second, &image);
    window.settle();

    assert!(uno_element::live_tree::is_live(&image));
    assert!(alive(&surface), "An Image that re-enters the tree within the pass keeps its decoded pixels");
    assert!(same(&surface, &surface_of(&bitmap)), "The source must deliver the data it kept");
    assert_eq!(decodes(500, 200), decoded, "Nothing must be decoded again");
    assert_eq!(bitmap_opened.get(), 1);
    assert_eq!(image_opened.get(), 1);

    remove(&second, &image);
    window.settle();
    assert!(released(&surface), "Once the Image stays away, its pixels are released at the end of the pass");
}

#[test]
fn when_cached_image_unloaded_then_shown_again_without_reopen() {
    // A result shared through the bitmap cache is the cache's, so its source keeps it: an Image
    // that leaves the tree and comes back is shown again at once, without opening it again.
    let window = Window::new();
    set_enable_bitmap_image_cache(true);
    release_after_layout_pass();

    let bitmap = bitmap(TALL);
    let image = sized_image(&bitmap);
    let bitmap_opened = count_bitmap_opened(&bitmap);
    let image_opened = count_image_opened(&image);
    window.load(&image);
    let surface = surface_of(&bitmap);
    let decoded = decodes(100, 150);

    window.set_content(None);
    window.settle();
    assert!(BitmapImage::is_opened(&bitmap), "A source keeps the data it shares through the cache");
    assert!(alive(&surface), "A shared surface is the cache's to release");

    window.load(&image);
    assert!(same(&surface, &surface_of(&bitmap)));
    assert_eq!(decodes(100, 150), decoded, "Nothing must be decoded again");
    assert_eq!(bitmap_opened.get(), 1, "The source must not be opened again");
    assert_eq!(image_opened.get(), 1);
}

#[test]
fn when_source_replaced_then_previous_decoded_image_released() {
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();

    let first = bitmap(ASSET);
    let image = sized_image(&first);
    load_and_wait_for_opened(&window, &image);
    let surface = surface_of(&first);

    let opened = count_image_opened(&image);
    let second = bitmap(SQUARE);
    set_source(&image, Some(&second));
    window.settle();
    assert_eq!(opened.get(), 1);

    assert!(released(&surface), "The replaced bitmap is shown by nothing, so its decoded pixels must be released");
    assert!(alive(&surface_of(&second)));
}

#[test]
fn when_requester_cancelled_after_decode_then_abandoned_surface_released() {
    // Without the cache the load belongs to this source alone; a source change that lands before
    // the result is applied (a user clicking through images quickly) must leave nothing decoded
    // behind and raise nothing. The port decodes on the UI thread when the response is applied,
    // so the change lands while the response is in flight and the superseded response is dropped
    // without a decode (Uno decodes it off the UI thread and releases the abandoned surface).
    let window = Window::new();
    set_enable_bitmap_image_cache(false);

    let bitmap = bitmap(SERVER);
    let (raised, increment) = counter();
    let increment = Rc::new(increment);
    on_bitmap_opened(&bitmap, {
        let increment = Rc::clone(&increment);
        move || increment()
    });
    on_bitmap_failed(&bitmap, {
        let increment = Rc::clone(&increment);
        move || increment()
    });
    let image = sized_image(&bitmap);
    window.load(&image);
    assert!(server_requests() >= 1, "the download never started");

    set_uri(&bitmap, None);
    release_responses();
    window.settle();

    assert_eq!(kept(100, 100), 0, "The decoded surface nobody will show must be released");
    assert_eq!(raised.get(), 0, "The cancelled BitmapImage should raise neither ImageOpened nor ImageFailed");
}

#[test]
fn when_uri_source_changed_then_previous_decoded_image_released() {
    let window = Window::new();
    set_enable_bitmap_image_cache(false);

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    load_and_wait_for_opened(&window, &image);
    let surface = surface_of(&bitmap);

    let opened = count_image_opened(&image);
    set_uri(&bitmap, Some(SQUARE));
    assert!(alive(&surface), "The Image keeps showing the previous image until the new one is decoded");

    window.settle();
    assert_eq!(opened.get(), 1);
    assert!(
        released(&surface),
        "The surface decoded for the previous UriSource is shown by nothing once the new one is, so it must be released"
    );
    assert!(BitmapImage::is_opened(&bitmap), "The bitmap must open its new UriSource");
    assert_eq!(BitmapImage::pixel_width(&bitmap), 100);
}

#[test]
fn when_source_changed_while_unloaded_then_decoded_on_load() {
    let window = Window::new();
    set_enable_bitmap_image_cache(false);

    let image = sized_image(&bitmap(ASSET));
    load_and_wait_for_opened(&window, &image);
    window.set_content(None);
    window.settle();

    // A recycled container gets its new source while it is off the tree: nothing decodes until
    // it is loaded again.
    let bitmap = bitmap(SQUARE);
    set_source(&image, Some(&bitmap));
    window.advance(200 * MS);

    assert!(!BitmapImage::is_opened(&bitmap), "An unloaded Image must not decode its source");
    assert_eq!(decodes(100, 100), 0, "An unloaded Image must not decode its source");

    load_and_wait_for_opened(&window, &image);
    assert!(BitmapImage::is_opened(&bitmap), "The Image decodes its source once it is loaded");
    assert_eq!(decodes(100, 100), 1, "The Image decodes its source once it is loaded");
}

#[test]
fn when_open_handler_switches_brush_source_then_brush_told_of_replacement_changes() {
    // A cached open raises ImageOpened while the brush subscribes, and its handler switches the
    // brush to another source: the brush must then be told when that source changes, not the one
    // it was switched from.
    let window = Window::new();
    set_enable_bitmap_image_cache(true);
    release_responses();
    let panel = panel();
    window.load(&panel);
    complete_server_cache_entry(&window, &panel);

    let cached = bitmap(SERVER);
    let other = bitmap(TALL);
    let brush = brush(None);
    on_bitmap_opened(&cached, {
        let (brush, cached, other) = (brush.downgrade(), cached.downgrade(), other.clone());
        move || {
            if let (Some(brush), Some(cached)) = (brush.upgrade(), cached.upgrade())
                && brush_source_is(&brush, &cached)
            {
                set_brush_source(&brush, Some(&other));
            }
        }
    });
    let border = border(&brush);
    add(&panel, &border);
    window.settle();

    let other_opened = count_bitmap_opened(&other);
    set_brush_source(&brush, Some(&cached));
    assert!(brush_source_is(&brush, &other), "Pre-condition: the cached open raises ImageOpened while the brush subscribes");
    window.settle();
    assert_eq!(other_opened.get(), 1, "Pre-condition: the other source opens");

    // The new download is held: only the source's invalidation reaches the brush now.
    hold_responses();
    window.render();
    assert_eq!(window.render(), 0, "Pre-condition: nothing is left to draw");
    set_uri(&other, Some(SERVER_SECOND));
    assert!(window.render() > 0, "The brush must be told when the source it shows changes");
}

#[test]
fn when_brush_open_handler_throws_then_its_subscription_still_ends() {
    // A brush whose subscription the source still had when the brush went away must not keep the
    // source's pixels: once nothing displays them, they are released. Uno's handler throws while
    // the brush subscribes and the brush is then collected; a Rust handler cannot throw, and a
    // dropped brush ends its subscription as it goes.
    let window = Window::new();
    pending_image_releases::set_release_delay_ns(200 * MS);
    let bitmap = BitmapImage::create();
    let keeper = subscribe(&bitmap, || {});
    BitmapImage::set_source(&bitmap, &read_asset(SQUARE));
    window.settle();
    assert!(decodes(100, 100) > 0, "Pre-condition: the bitmap is opened");

    {
        let brush = brush(None);
        on_brush_opened(&brush, || {});
        set_brush_source(&brush, Some(&bitmap));
    }
    window.settle();

    drop(keeper);
    window.advance(300 * MS);
    assert_eq!(kept(100, 100), 0, "The pixels must be released once nothing displays them");
}

#[test]
fn when_stream_load_superseded_after_decode_then_abandoned_surface_released() {
    // A stream load is never cached, so its result is the source's alone. A second SetSourceAsync
    // that lands before the first is applied must leave nothing of the first, which must not
    // raise ImageOpened for a stream the source no longer has. The port decodes a posted stream
    // open on the UI thread, so the superseded one decodes nothing (Uno decodes it off the UI
    // thread and releases the abandoned surface).
    let window = Window::new();
    let square = read_asset(SQUARE);
    let tall = read_asset(TALL);
    let bitmap = BitmapImage::create();
    let image = sized_image(&bitmap);
    window.load(&image);

    let opened = count_bitmap_opened(&bitmap);
    let (failed, increment) = counter();
    on_bitmap_failed(&bitmap, increment);

    BitmapImage::set_source(&bitmap, &square);
    BitmapImage::set_source(&bitmap, &tall);
    window.settle();

    assert_eq!(kept(100, 100), 0, "The surface of the superseded stream is shown by nothing, so it must not stay");
    assert!(kept(100, 150) > 0, "The surface of the stream the source has must be kept");
    assert_eq!(opened.get(), 1, "Only the stream the source still has may raise ImageOpened");
    assert_eq!(failed.get(), 0, "The superseded load must not raise ImageFailed");
    assert_eq!(BitmapImage::pixel_height(&bitmap), 150);
}

#[test]
fn when_stream_disposed_after_set_source_async_then_decoded_again_on_reload() {
    // The source keeps the bytes it is given, so decoding it again after a release does not need
    // the app's stream.
    let window = Window::new();
    release_after_layout_pass();
    let bitmap = BitmapImage::create();
    {
        let stream = read_asset(SQUARE);
        BitmapImage::set_source(&bitmap, &stream);
        window.settle();
    }

    let image = sized_image(&bitmap);
    load_and_wait_for_opened(&window, &image);
    let surface = surface_of(&bitmap);

    window.set_content(None);
    window.settle();
    assert!(released(&surface), "Pre-condition: the decoded pixels are released while nothing displays them");

    window.load(&image);
    assert!(BitmapImage::is_opened(&bitmap), "The stream must be decoded again once an Image shows it");
    assert!(alive(&surface_of(&bitmap)));
    assert_eq!(BitmapImage::pixel_width(&bitmap), 100);
}

#[test]
fn when_cache_disabled_then_cached_surface_not_released() {
    let window = Window::new();
    release_after_layout_pass();
    let panel = panel();
    window.load(&panel);

    // A cache-on requester fills the cache and a second one shares the entry: unloading both must
    // not release the shared surface, which is the cache's.
    set_enable_bitmap_image_cache(true);
    let first_bitmap = bitmap(TALL);
    let first = sized_image(&first_bitmap);
    add_and_wait_for_opened(&window, &panel, &first);
    let cached_surface = surface_of(&first_bitmap);

    let decoded = decodes(100, 150);
    let sharing_bitmap = bitmap(TALL);
    let sharing = sized_image(&sharing_bitmap);
    add_and_wait_for_opened(&window, &panel, &sharing);
    assert_eq!(decodes(100, 150), decoded, "A cache-on requester is served from the cache");
    assert!(same(&cached_surface, &surface_of(&sharing_bitmap)));

    remove(&panel, &sharing);
    remove(&panel, &first);
    window.settle();
    assert!(alive(&cached_surface), "A shared surface is the cache's to release, not a requester's");

    // With the cache off a source decodes for itself even when an entry exists, and releases
    // only its own surface.
    set_enable_bitmap_image_cache(false);
    let own_bitmap = bitmap(TALL);
    let own = sized_image(&own_bitmap);
    add_and_wait_for_opened(&window, &panel, &own);
    let own_surface = surface_of(&own_bitmap);
    assert!(!same(&cached_surface, &own_surface), "A cache-off source must not be served from the cache");
    assert_eq!(decodes(100, 150), decoded + 1, "A cache-off source decodes for itself");

    remove(&panel, &own);
    window.settle();
    assert!(released(&own_surface), "A cache-off source owns its surface and releases it when unloaded");
    assert!(alive(&cached_surface), "Releasing an owned surface must leave the cached one alone");

    // The cached surface is intact: a later cache-on requester opens without decoding again.
    set_enable_bitmap_image_cache(true);
    let cached = bitmap(TALL);
    add_and_wait_for_opened(&window, &panel, &sized_image(&cached));
    assert_eq!(decodes(100, 150), decoded + 1, "The cached surface must still serve a later requester");
    assert!(same(&cached_surface, &surface_of(&cached)));
    assert_eq!(BitmapImage::pixel_height(&cached), 150);
}

#[test]
fn when_disposed_while_displayed_then_opened_again() {
    // Dispose drops what the source decoded, but an Image still showing it must not be left
    // without an image: it keeps the previous pixels until the source is opened again for it.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    load_and_wait_for_opened(&window, &image);
    let surface = surface_of(&bitmap);

    BitmapImage::dispose(&bitmap);
    assert!(alive(&surface), "The Image keeps showing the previous pixels until the source is opened again");

    window.settle();
    assert!(BitmapImage::is_opened(&bitmap), "The source must be opened again for the Image that still shows it");
    let reopened = surface_of(&bitmap);
    assert!(!same(&surface, &reopened));
    assert!(alive(&reopened));
    assert!(released(&surface), "The previous pixels are released once the Image shows the new ones");
}

#[test]
fn when_reentered_within_release_delay_then_decoded_image_kept() {
    // Within the limit, an Image that comes back before the release delay ends keeps its pixels.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(10_000 * MS);

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    let bitmap_opened = count_bitmap_opened(&bitmap);
    let image_opened = count_image_opened(&image);
    window.load(&image);
    let surface = surface_of(&bitmap);
    let decoded = decodes(500, 200);

    window.set_content(None);
    window.settle();
    assert!(BitmapImage::is_opened(&bitmap), "The source keeps its data within the release delay");
    assert!(alive(&surface), "The source keeps its pixels within the release delay");

    window.load(&image);
    assert!(same(&surface, &surface_of(&bitmap)));
    assert_eq!(decodes(500, 200), decoded, "Nothing must be decoded again");
    assert_eq!(bitmap_opened.get(), 1);
    assert_eq!(image_opened.get(), 1);
}

#[test]
fn when_unused_past_release_delay_then_released() {
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(200 * MS);

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    load_and_wait_for_opened(&window, &image);
    let surface = surface_of(&bitmap);

    window.set_content(None);
    assert!(alive(&surface), "Nothing is released before the delay");
    window.advance(190 * MS);
    assert!(alive(&surface), "Nothing is released before the delay");

    window.advance(20 * MS);
    assert!(released(&surface), "The decoded pixels must be released once nothing has displayed them for the delay");
    assert!(!BitmapImage::is_opened(&bitmap));
}

#[test]
fn when_undisplayed_images_exceed_limit_then_oldest_released_first() {
    // The limit is set just under what the three images hold, so that releasing the oldest is
    // enough.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(10_000 * MS);
    let panel = panel();
    window.load(&panel);

    let bitmaps: Vec<_> = (0..3).map(|_| bitmap(ASSET)).collect();
    let images: Vec<_> = bitmaps.iter().map(sized_image).collect();
    for image in &images {
        add_and_wait_for_opened(&window, &panel, image);
    }

    let surfaces: Vec<_> = bitmaps.iter().map(|bitmap| surface_of(bitmap)).collect();
    assert!(
        surfaces
            .iter()
            .all(|surface| surface.as_ref().is_some_and(|s| s.decoded_byte_count() >= 500 * 200 * 4)),
        "Pre-condition: a decode counts its pixels"
    );

    let total: u64 = surfaces.iter().flatten().map(|surface| surface.decoded_byte_count()).sum();
    pending_image_releases::set_max_undisplayed_image_bytes(total - 1);
    for image in &images {
        remove(&panel, image);
    }

    assert!(alive(&surfaces[0]), "Nothing is released before the layout pass");
    window.settle();

    assert!(
        released(&surfaces[0]),
        "The image that waits the longest is released first once the waiting images exceed the limit"
    );
    assert!(alive(&surfaces[1]), "Images within the limit keep their pixels");
    assert!(alive(&surfaces[2]), "Images within the limit keep their pixels");
}

#[test]
fn when_many_images_wait_then_each_starts_its_wait_at_once() {
    // Starting a wait must not walk the waits already under way: unloading thousands of small
    // images at once would otherwise take quadratic time on the UI thread.
    let _window = Window::new();
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(10_000 * MS);

    let started = std::time::Instant::now();
    let entries: Vec<_> = (0..40_000)
        .map(|_| pending_image_releases::add_callback(1, ignore_release, 0))
        .collect();
    let elapsed = started.elapsed();
    assert!(elapsed < std::time::Duration::from_millis(500), "Starting 40,000 waits took {elapsed:?}");
    assert_eq!(pending_image_releases::pending_bytes(), 40_000);

    for entry in entries {
        pending_image_releases::remove(entry);
    }
    assert_eq!(pending_image_releases::pending_bytes(), 0);
}

#[test]
fn when_images_leave_with_the_same_pixels_then_each_can_come_back_with_them() {
    // Two Images leave drawing the first image while a third draws its replacement. The first one
    // back takes the image and moves on to the replacement; the other, back while the next
    // download is held, must still find the image.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(10_000 * MS);
    let panel = row();
    window.load(&panel);

    let bitmap = bitmap(ASSET);
    let staying = image_with_source(&bitmap);
    let first_back = image_with_source(&bitmap);
    let second_back = image_with_source(&bitmap);
    for image in [&staying, &first_back, &second_back] {
        add(&panel, image);
    }
    window.settle();
    assert!(actual_width(&second_back) > 99.0, "Pre-condition: the Images draw the first image");
    let previous = surface_of(&bitmap);

    remove(&panel, &first_back);
    remove(&panel, &second_back);
    set_uri(&bitmap, Some(TALL));
    window.settle();
    let width = actual_width(&staying);
    assert!(width > 0.0 && width < 99.0, "Pre-condition: the staying Image draws the second image");

    add(&panel, &first_back);
    window.settle();
    let width = actual_width(&first_back);
    assert!(width > 0.0 && width < 99.0, "Pre-condition: the first Image back draws the second image");

    set_uri(&bitmap, Some(SERVER));
    window.settle();
    assert!(server_requests() >= 1, "Pre-condition: the third image is downloading");
    add(&panel, &second_back);
    window.settle();

    assert!(alive(&previous), "The other Image, still away, keeps the first image");
    assert!(
        (actual_width(&second_back) - 100.0).abs() <= 1.0,
        "Back while the download is held, it draws the first image"
    );
}

#[test]
fn when_replaced_image_released_after_pass_then_older_waiting_image_kept() {
    // An image waits within the limit when another source's displayed image is replaced. The
    // replaced image goes after the pass that draws its replacement, and must not count toward
    // the limit meanwhile, which would release the waiting image with it.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(10_000 * MS);
    let panel = panel();
    window.load(&panel);

    let waiting_bitmap = bitmap(ASSET);
    let shown_bitmap = bitmap(ASSET);
    let waiting_image = sized_image(&waiting_bitmap);
    let shown_image = sized_image(&shown_bitmap);
    add_and_wait_for_opened(&window, &panel, &waiting_image);
    add_and_wait_for_opened(&window, &panel, &shown_image);
    let waiting = surface_of(&waiting_bitmap);
    let replaced = surface_of(&shown_bitmap);

    // Set in the same turn as the removal, so the waiting image alone fits the limit exactly.
    pending_image_releases::set_max_undisplayed_image_bytes(waiting.as_ref().map_or(0, |s| s.decoded_byte_count()));
    remove(&panel, &waiting_image);
    window.settle();
    assert!(
        alive(&waiting),
        "An Image that leaves with the current image has it wait once, so it fits a limit of its own size"
    );

    let opened = count_image_opened(&shown_image);
    set_uri(&shown_bitmap, Some(SQUARE));
    window.settle();
    assert_eq!(opened.get(), 1);

    assert!(released(&replaced), "The replaced image goes after the pass that draws its replacement");
    assert!(alive(&waiting), "The waiting image must not be released for the replaced one");
}

#[test]
fn when_moved_during_layout_after_loaded_then_decoded_image_kept() {
    // An Image moved by the layout that follows Loaded keeps its pixels, even with a limit of 0.
    // A Rendering handler adds an element; that element's Loaded invalidates a control whose
    // measure moves the Image.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();
    let first = panel();
    let second = panel();
    let hook = measure_hook();
    let root = panel();
    for child in [&first, &second, &hook] {
        add(&root, child);
    }
    window.load(&root);

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    add_and_wait_for_opened(&window, &first, &image);
    let surface = surface_of(&bitmap);
    let decoded = decodes(500, 200);

    let armed = Rc::new(Cell::new(false));
    let moved = Rc::new(Cell::new(false));
    set_measuring({
        let (armed, moved, first, second, image) =
            (Rc::clone(&armed), Rc::clone(&moved), first.clone(), second.clone(), image.clone());
        move || {
            if armed.get() && !moved.get() {
                moved.set(true);
                remove(&first, &image);
                add(&second, &image);
            }
        }
    });

    let marker = uno_element::Border::create();
    support::set_f64(&marker, PROP_FRAMEWORKELEMENT_WIDTH, 1.0);
    support::set_f64(&marker, PROP_FRAMEWORKELEMENT_HEIGHT, 1.0);
    on_loaded(&marker, {
        let (armed, hook) = (Rc::clone(&armed), hook.clone());
        move || {
            armed.set(true);
            UIElement::invalidate_measure(&hook);
        }
    });
    let done = Rc::new(Cell::new(false));
    RENDERING.with(|rendering| {
        let (root, marker, done) = (root.clone(), marker.clone(), Rc::clone(&done));
        *rendering.borrow_mut() = Some(Rc::new(move || {
            if !done.get() {
                done.set(true);
                add(&root, &marker);
            }
        }));
    });
    let token = uno_element::composition_target::add_rendering_handler(rendering_handler, 0);

    window.settle();
    uno_element::composition_target::remove_rendering_handler(token);
    window.settle();
    assert!(moved.get(), "Pre-condition: the Image must be moved by the layout after Loaded");
    assert!(uno_element::live_tree::is_live(&image));

    assert!(alive(&surface), "An Image moved during the pass keeps its decoded pixels");
    assert!(same(&surface, &surface_of(&bitmap)));
    assert_eq!(decodes(500, 200), decoded, "Nothing must be decoded again");
}

#[test]
fn when_source_fails_then_previous_image_not_shown() {
    // WinUI drops the surfaces of a source that failed to open, so the Image shows nothing rather
    // than its previous image, whether that image was shared through the cache (and stays alive)
    // or owned (and released).
    let window = Window::new();
    release_after_layout_pass();
    for cache_enabled in [true, false] {
        set_enable_bitmap_image_cache(cache_enabled);
        let bitmap = bitmap(ASSET);
        let image = image_with_source(&bitmap);
        let panel = row();
        window.load(&panel);
        add_and_wait_for_opened(&window, &panel, &image);
        let surface = surface_of(&bitmap);
        assert!(actual_width(&image) > 0.0, "Pre-condition: the Image shows its source");

        let (failed, increment) = counter();
        on_image_failed(&image, increment);
        set_uri(&bitmap, Some(MISSING));
        window.settle();
        assert_eq!(failed.get(), 1);

        assert_eq!(
            actual_width(&image),
            0.0,
            "The Image must not show its previous image once its source failed (cache {cache_enabled})"
        );
        if !cache_enabled {
            assert!(released(&surface), "The source releases the image it owned");
        }
        window.set_content(None);
        window.settle();
    }
}

#[test]
fn when_source_changed_during_notification_then_skipped_subscriber_keeps_its_pixels() {
    // An ImageBrush notified before an Image changes the source again from its ImageOpened, to
    // one that is still downloading: the notification stops before the Image, which still shows
    // the first image, so that one must stay until the third arrives.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();
    let square = read_asset(SQUARE);
    let tall = read_asset(TALL);

    let bitmap = BitmapImage::create();
    let brush = brush(Some(&bitmap));
    let image = sized_image(&bitmap);
    window.load(&image);

    let opened = count_image_opened(&image);
    BitmapImage::set_source(&bitmap, &square);
    window.settle();
    assert_eq!(opened.get(), 1);
    let first = surface_of(&bitmap);

    let armed = Rc::new(Cell::new(true));
    on_brush_opened(&brush, {
        let (armed, bitmap) = (Rc::clone(&armed), bitmap.clone());
        move || {
            if armed.get() {
                armed.set(false);
                set_uri(&bitmap, Some(SERVER));
            }
        }
    });

    BitmapImage::set_source(&bitmap, &tall);
    window.settle();
    assert!(!armed.get(), "Pre-condition: the brush gets the second image and changes the source");
    assert!(server_requests() >= 1, "Pre-condition: the third image is downloading");

    assert!(alive(&first), "The Image the notification skipped still shows the first image, which must stay");

    let opened = count_image_opened(&image);
    release_responses();
    window.settle();
    assert_eq!(opened.get(), 1);

    assert!(released(&first), "Once every subscriber has the third image, the first is released");
    drop(brush);
}

#[test]
fn when_source_changed_during_successive_notifications_then_only_shown_pixels_kept() {
    // A brush notified before an Image sets the next stream from each ImageOpened, so every
    // notification stops before the Image: the Image keeps showing the first image throughout,
    // while the brush moves through the others, and each image the brush moved past must go.
    let window = Window::new();
    release_after_layout_pass();
    let square = Rc::new(read_asset(SQUARE));
    let tall = Rc::new(read_asset(TALL));

    let bitmap = BitmapImage::create();
    let brush = brush(Some(&bitmap));
    let image = sized_image(&bitmap);
    window.load(&image);

    let opened = count_image_opened(&image);
    BitmapImage::set_source(&bitmap, &square);
    window.settle();
    assert_eq!(opened.get(), 1);
    let first = surface_of(&bitmap);

    let remaining = Rc::new(Cell::new(6));
    let most_kept = Rc::new(Cell::new(0));
    let first_kept = Rc::new(Cell::new(true));
    let done = Rc::new(Cell::new(false));
    on_brush_opened(&brush, {
        let (remaining, most_kept, first_kept, done, first) = (
            Rc::clone(&remaining),
            Rc::clone(&most_kept),
            Rc::clone(&first_kept),
            Rc::clone(&done),
            first.clone(),
        );
        let (bitmap, square, tall) = (bitmap.clone(), Rc::clone(&square), Rc::clone(&tall));
        move || {
            most_kept.set(most_kept.get().max(kept_all()));
            first_kept.set(first_kept.get() && alive(&first));
            let left = remaining.get();
            remaining.set(left - 1);
            if left > 0 {
                let next = if (left - 1) % 2 == 0 { &square } else { &tall };
                BitmapImage::set_source(&bitmap, next);
            } else {
                done.set(true);
            }
        }
    });

    BitmapImage::set_source(&bitmap, &tall);
    window.settle();
    assert!(done.get(), "Pre-condition: the brush went through every stream");

    assert!(
        first_kept.get(),
        "The Image, skipped by every notification, still shows the first image, which must stay"
    );
    assert!(
        most_kept.get() <= 4,
        "Only the images still shown (and one being replaced) may be kept, not {}",
        most_kept.get()
    );
    assert!(released(&first), "Once the Image has the last image, the first is released");
    assert!(kept_all() <= 1, "Only the image shown is kept at the end");
    drop(brush);
}

#[test]
fn when_pixel_width_handler_changes_source_then_replacement_raises_image_opened() {
    // Taking the pixel size of a decode runs property-changed handlers; one that sets a new
    // UriSource supersedes the open, which must then raise nothing and release its decode.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);

    let bitmap = BitmapImage::create();
    let widths = Rc::new(RefCell::new(Vec::new()));
    on_bitmap_opened(&bitmap, {
        let (widths, bitmap) = (Rc::clone(&widths), bitmap.downgrade());
        move || {
            if let Some(bitmap) = bitmap.upgrade() {
                widths.borrow_mut().push(BitmapImage::pixel_width(&bitmap));
            }
        }
    });
    let armed = Rc::new(Cell::new(true));
    on_pixel_width_changed(&bitmap, {
        let (armed, bitmap) = (Rc::clone(&armed), bitmap.downgrade());
        move || {
            if let Some(bitmap) = bitmap.upgrade()
                && armed.get()
                && BitmapImage::pixel_width(&bitmap) == 500
            {
                armed.set(false);
                set_uri(&bitmap, Some(SQUARE));
            }
        }
    });

    set_uri(&bitmap, Some(ASSET));
    let image = sized_image(&bitmap);
    window.load(&image);

    assert!(
        !armed.get() && BitmapImage::is_opened(&bitmap) && BitmapImage::pixel_width(&bitmap) == 100,
        "Pre-condition: the replacement is decoded"
    );
    assert_eq!(*widths.borrow(), vec![100], "Only the replacement raises ImageOpened");
    assert_eq!(decodes(500, 200), 1, "Pre-condition: the superseded open decoded");
    assert_eq!(kept(500, 200), 0, "The superseded decode is released");
}

#[test]
fn when_pixel_width_handler_switches_to_cached_source_then_size_is_the_replacement() {
    // A PixelWidth handler switches the bitmap to a URI whose cached load already completed, so
    // the replacement sets its size before the first open sets its height, which must not
    // overwrite it. Only a brush displays the bitmap, so no Image measure sets the size again.
    let window = Window::new();
    set_enable_bitmap_image_cache(true);
    release_responses();

    let warm = bitmap(SERVER);
    let warmed = count_bitmap_opened(&warm);
    let warm_brush = brush(Some(&warm));
    window.settle();
    assert_eq!(warmed.get(), 1, "Pre-condition: the cache entry completes");

    let bitmap = BitmapImage::create();
    let switched = Rc::new(Cell::new(false));
    on_pixel_width_changed(&bitmap, {
        let (switched, bitmap) = (Rc::clone(&switched), bitmap.downgrade());
        move || {
            if let Some(bitmap) = bitmap.upgrade()
                && !switched.get()
                && BitmapImage::pixel_width(&bitmap) == 500
            {
                switched.set(true);
                set_uri(&bitmap, Some(SERVER));
            }
        }
    });

    let opened = count_bitmap_opened(&bitmap);
    let brush = brush(Some(&bitmap));
    set_uri(&bitmap, Some(ASSET));
    window.settle();
    assert_eq!(opened.get(), 1, "Pre-condition: the replacement opens");

    assert!(switched.get(), "Pre-condition: the handler switched the source");
    assert_eq!(BitmapImage::pixel_width(&bitmap), 100, "The size is the replacement's");
    assert_eq!(
        BitmapImage::pixel_height(&bitmap),
        100,
        "The superseded open must not overwrite the replacement's height"
    );
    drop((brush, warm_brush));
}

#[test]
fn when_source_changed_by_last_subscriber_then_previous_pixels_released() {
    // The same change made by the last subscriber skips nobody: every subscriber shows the second
    // image, so the first goes after the layout pass, without waiting for the third.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    load_and_wait_for_opened(&window, &image);
    let first = surface_of(&bitmap);
    let brush = brush(Some(&bitmap));

    let armed = Rc::new(Cell::new(true));
    on_brush_opened(&brush, {
        let (armed, bitmap) = (Rc::clone(&armed), bitmap.clone());
        move || {
            if armed.get() {
                armed.set(false);
                set_uri(&bitmap, Some(SERVER));
            }
        }
    });

    set_uri(&bitmap, Some(TALL));
    window.settle();
    assert!(!armed.get(), "Pre-condition: the brush gets the second image and changes the source");
    assert!(server_requests() >= 1, "Pre-condition: the third image is downloading");

    assert!(released(&first), "No subscriber shows the first image anymore, so it must not wait for the third");
    drop(brush);
}

#[test]
fn when_rendered_brush_changes_uri_source_then_it_keeps_drawing_until_replaced() {
    // A drawn ImageBrush whose ImageOpened sets a UriSource that is still downloading keeps
    // drawing the image it has, as an Image does, so that image must stay until the download
    // arrives.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();

    let bitmap = bitmap(ASSET);
    let brush = brush(Some(&bitmap));
    let opened = Rc::new(Cell::new(0));
    let armed = Rc::new(Cell::new(false));
    on_brush_opened(&brush, {
        let (opened, armed, bitmap) = (Rc::clone(&opened), Rc::clone(&armed), bitmap.clone());
        move || {
            opened.set(opened.get() + 1);
            if armed.get() {
                armed.set(false);
                set_uri(&bitmap, Some(SERVER));
            }
        }
    });

    let border = border(&brush);
    window.load(&border);
    assert_eq!(opened.get(), 1, "Pre-condition: the brush gets the first image");

    armed.set(true);
    set_uri(&bitmap, Some(SQUARE));
    window.settle();
    assert!(!armed.get(), "Pre-condition: the brush gets the second image and changes the source");
    assert!(server_requests() >= 1, "Pre-condition: the third image is downloading");

    let drawn = ImageBrush::drawn_surface(&brush);
    assert!(drawn.is_some(), "Pre-condition: the brush draws an image");
    assert!(alive(&drawn), "The brush still draws the second image, which must stay until the third arrives");

    release_responses();
    window.settle();
    assert_eq!(opened.get(), 3, "Pre-condition: the brush gets the third image");

    assert!(!same(&drawn, &ImageBrush::drawn_surface(&brush)), "The brush draws the third image");
    assert!(released(&drawn), "Once the brush draws the third image, the second is released");
}

#[test]
fn when_rendered_brush_image_source_replaced_then_previous_image_not_drawn() {
    // A drawn ImageBrush given another bitmap, still downloading, draws nothing until it arrives,
    // as on WinUI, where a brush draws its source's surface. It must not keep drawing the first
    // image, released once nothing subscribes to it.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();

    // Kept alive, as Uno's bitmap is until collected: it releases its pixels as an unused source.
    let first = bitmap(ASSET);
    let brush = brush(Some(&first));
    let opened = Rc::new(Cell::new(0));
    on_brush_opened(&brush, {
        let opened = Rc::clone(&opened);
        move || opened.set(opened.get() + 1)
    });

    let border = border(&brush);
    window.load(&border);
    assert_eq!(opened.get(), 1, "Pre-condition: the brush gets the first image");
    let previous = ImageBrush::drawn_surface(&brush);
    assert!(alive(&previous), "Pre-condition: the brush draws the first image");

    set_brush_source(&brush, Some(&bitmap(SERVER)));
    window.settle();
    assert!(server_requests() >= 1, "Pre-condition: the second image is downloading");

    assert!(
        ImageBrush::drawn_surface(&brush).is_none(),
        "Until the second image arrives, the brush draws nothing, not the first image"
    );
    assert!(released(&previous), "Nothing subscribes to the first image anymore, so it is released");

    release_responses();
    window.settle();
    assert_eq!(opened.get(), 2, "Pre-condition: the brush gets the second image");
    assert!(alive(&ImageBrush::drawn_surface(&brush)), "The brush draws the second image");
}

#[test]
fn when_cached_open_handler_changes_source_then_image_releases_replacement_on_unload() {
    // Opening a completed cache entry raises BitmapImage.ImageOpened while the Image subscribes.
    // A handler that switches the Image to an uncached source has the Image subscribe to that one
    // first: it is the subscription the Image must keep, and let go of when unloaded, so the
    // pixels it owns are released.
    let window = Window::new();
    set_enable_bitmap_image_cache(true);
    release_after_layout_pass();
    release_responses();
    let panel = panel();
    window.load(&panel);
    complete_server_cache_entry(&window, &panel);

    let cached = bitmap(SERVER);
    let uncached = BitmapImage::create();
    uncached
        .set_value(PropertyIndex(PROP_BITMAPIMAGE_CREATEOPTIONS), Value::Enum(8))
        .expect("CreateOptions = IgnoreImageCache");
    set_uri(&uncached, Some(ASSET));
    let image = sized_image(&cached);
    let loaded_raised = Rc::new(Cell::new(false));
    let switched_while_subscribing = Rc::new(Cell::new(false));
    on_loaded(&image, {
        let loaded_raised = Rc::clone(&loaded_raised);
        move || loaded_raised.set(true)
    });
    on_bitmap_opened(&cached, {
        let (image, cached, uncached) = (image.downgrade(), cached.downgrade(), uncached.clone());
        let (loaded_raised, switched) = (Rc::clone(&loaded_raised), Rc::clone(&switched_while_subscribing));
        move || {
            if let (Some(image), Some(cached)) = (image.upgrade(), cached.upgrade())
                && image_source_is(&image, &cached)
            {
                switched.set(uno_element::live_tree::is_live(&image) && !loaded_raised.get());
                set_source(&image, Some(&uncached));
            }
        }
    });

    let opened = count_bitmap_opened(&uncached);
    add(&panel, &image);
    window.settle();
    assert_eq!(opened.get(), 1, "Pre-condition: the uncached source opens");
    assert!(
        switched_while_subscribing.get(),
        "Pre-condition: the cached open raises ImageOpened while the Image subscribes"
    );
    let surface = surface_of(&uncached);

    remove(&panel, &image);
    window.settle();
    assert!(
        released(&surface),
        "Unloaded, the Image lets go of the source it switched to, so its pixels are released"
    );
}

#[test]
fn when_cached_open_handler_unloads_and_disposes_then_image_opens_on_reload() {
    // A displayed bitmap switches to a URI whose cached load completed, so its ImageOpened is
    // raised before the open returns. A handler that unloads the Image and disposes the bitmap
    // ends that open: it must not leave the source as opening, which would have the Image back in
    // the tree wait forever.
    let window = Window::new();
    set_enable_bitmap_image_cache(true);
    release_responses();
    let panel = panel();
    window.load(&panel);
    complete_server_cache_entry(&window, &panel);

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    add_and_wait_for_opened(&window, &panel, &image);

    let handled = Rc::new(Cell::new(false));
    on_bitmap_opened(&bitmap, {
        let (handled, panel, image, bitmap) =
            (Rc::clone(&handled), panel.clone(), image.clone(), bitmap.downgrade());
        move || {
            if !handled.get() {
                handled.set(true);
                remove(&panel, &image);
                if let Some(bitmap) = bitmap.upgrade() {
                    BitmapImage::dispose(&bitmap);
                }
            }
        }
    });

    set_uri(&bitmap, Some(SERVER));
    assert!(handled.get(), "Pre-condition: the cached open raises ImageOpened before it returns");
    window.settle();

    add_and_wait_for_opened(&window, &panel, &image);
    assert!(BitmapImage::is_opened(&bitmap), "The Image back in the tree has its source opened again");
}

#[test]
fn when_cached_open_handler_changes_brush_source_then_brush_draws_replacement() {
    // The same for a brush: the source its ImageOpened handler switched it to, while it
    // subscribed, is the one it draws.
    let window = Window::new();
    set_enable_bitmap_image_cache(true);
    release_responses();
    let panel = panel();
    window.load(&panel);
    complete_server_cache_entry(&window, &panel);

    let cached = bitmap(SERVER);
    let other = bitmap(TALL);
    let brush = brush(None);
    let switched = Rc::new(Cell::new(false));
    on_bitmap_opened(&cached, {
        let (brush, cached, other, switched) =
            (brush.downgrade(), cached.downgrade(), other.clone(), Rc::clone(&switched));
        move || {
            if let (Some(brush), Some(cached)) = (brush.upgrade(), cached.upgrade())
                && brush_source_is(&brush, &cached)
            {
                switched.set(true);
                set_brush_source(&brush, Some(&other));
            }
        }
    });

    let border = border(&brush);
    add(&panel, &border);
    window.settle();

    let opened = count_bitmap_opened(&other);
    set_brush_source(&brush, Some(&cached));
    assert!(switched.get(), "Pre-condition: the cached open raises ImageOpened while the brush subscribes");
    window.settle();
    assert_eq!(opened.get(), 1, "Pre-condition: the other source opens");

    assert!(
        same(&surface_of(&other), &ImageBrush::drawn_surface(&brush)),
        "The brush draws the source it was switched to"
    );
}

#[test]
fn when_image_showing_replaced_pixels_leaves_then_they_wait_like_undisplayed_ones() {
    // While the replacement downloads, a second Image subscribes and shows nothing yet. The first
    // Image, the only one showing the previous image, keeps it when moved; once it leaves, the
    // previous image waits like any image nothing displays (here, over the limit by itself: until
    // the end of the next pass), not for the download.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(100_000);
    pending_image_releases::set_release_delay_ns(10_000 * MS);
    let first = panel();
    let second = panel();
    let root = panel();
    add(&root, &first);
    add(&root, &second);
    window.load(&root);

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    add_and_wait_for_opened(&window, &first, &image);
    let previous = surface_of(&bitmap);

    set_uri(&bitmap, Some(SERVER));
    window.settle();
    assert!(server_requests() >= 1, "Pre-condition: the replacement is downloading");
    let other = sized_image(&bitmap);
    add(&second, &other);
    window.settle();

    remove(&first, &image);
    add(&second, &image);
    window.settle();
    assert!(alive(&previous), "An Image moved within the pass still shows the previous image, which must stay");

    remove(&second, &image);
    window.settle();
    assert!(released(&previous), "Once nothing shows the previous image, it must not wait for the download");

    let opened = count_image_opened(&other);
    release_responses();
    window.settle();
    assert_eq!(opened.get(), 1);
}

#[test]
fn when_image_returns_after_replacement_arrived_then_replaced_pixels_released() {
    // An Image that left while the replacement downloaded comes back once it has arrived, still
    // drawing the previous image, and is given the replacement at once: the previous image goes
    // after that pass, not when its wait ends.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(10_000 * MS);
    let panel = panel();
    window.load(&panel);

    let bitmap = bitmap(ASSET);
    let image = sized_image(&bitmap);
    add_and_wait_for_opened(&window, &panel, &image);
    let previous = surface_of(&bitmap);

    set_uri(&bitmap, Some(SERVER));
    window.settle();
    assert!(server_requests() >= 1, "Pre-condition: the replacement is downloading");
    remove(&panel, &image);
    window.settle();

    release_responses();
    window.settle();
    assert!(BitmapImage::is_opened(&bitmap), "Pre-condition: the replacement arrives while nothing subscribes");
    assert!(alive(&previous), "Pre-condition: the previous image waits within the delay");

    let opened = count_image_opened(&image);
    add(&panel, &image);
    window.settle();
    assert_eq!(opened.get(), 1);

    assert!(
        released(&previous),
        "Once the Image is given the replacement, the previous image must not wait for the delay"
    );
}

#[test]
fn when_image_returns_after_source_cleared_then_replaced_pixels_not_kept() {
    // An Image that left while the replacement downloaded comes back, still drawing the previous
    // image, after the source was cleared: nothing will replace that image for it, so it must not
    // keep it, nor show it. The image keeps waiting like any undisplayed one, so lowering the limit
    // to 0 releases it after the next pass.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(10_000 * MS);
    let panel = row();
    window.load(&panel);

    let bitmap = bitmap(ASSET);
    let image = image_with_source(&bitmap);
    add_and_wait_for_opened(&window, &panel, &image);
    let previous = surface_of(&bitmap);

    set_uri(&bitmap, Some(SERVER));
    window.settle();
    assert!(server_requests() >= 1, "Pre-condition: the replacement is downloading");
    let other = image_with_source(&bitmap);
    add(&panel, &other);
    window.settle();

    remove(&panel, &image);
    window.settle();
    set_uri(&bitmap, None);
    window.settle();

    add(&panel, &image);
    window.settle();
    assert!(alive(&previous), "Pre-condition: the previous image waits within the delay");
    assert_eq!(
        actual_width(&image),
        0.0,
        "The Image back after the source was cleared must not show the previous image"
    );

    pending_image_releases::set_max_undisplayed_image_bytes(0);
    let border = uno_element::Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    add(&panel, &border);
    window.settle();

    assert!(released(&previous), "The Image back after the source was cleared must not keep the previous image");
}

#[test]
fn when_cached_image_returns_after_source_settled_then_shows_nothing() {
    // Two Images share a cached bitmap, and the source is cleared or fails while one of them is
    // away. The cache keeps the shared pixels alive, so the Image that comes back must stop
    // drawing them, as the other one did. It raises nothing: as on WinUI, an element that
    // attaches to a source that already failed is not told about it.
    let window = Window::new();
    set_enable_bitmap_image_cache(true);
    for fails in [false, true] {
        let panel = row();
        window.load(&panel);

        let bitmap = bitmap(ASSET);
        let image = image_with_source(&bitmap);
        let other = image_with_source(&bitmap);
        add_and_wait_for_opened(&window, &panel, &image);
        add_and_wait_for_opened(&window, &panel, &other);

        remove(&panel, &image);
        window.settle();

        let (other_failed, increment) = counter();
        on_image_failed(&other, increment);
        set_uri(&bitmap, if fails { Some(MISSING) } else { None });
        window.settle();
        assert_eq!(actual_width(&other), 0.0, "Pre-condition: the other Image shows nothing");

        let (raised, increment) = counter();
        let increment = Rc::new(increment);
        on_image_opened(&image, {
            let increment = Rc::clone(&increment);
            move || increment()
        });
        on_image_failed(&image, {
            let increment = Rc::clone(&increment);
            move || increment()
        });
        add(&panel, &image);
        window.settle();

        assert_eq!(
            actual_width(&image),
            0.0,
            "The Image back in the tree must not show the image its source no longer has"
        );
        assert_eq!(raised.get(), 0, "The Image back in the tree raises nothing for the settled source");
        assert_eq!(
            other_failed.get(),
            u32::from(fails),
            "The other Image raised ImageFailed once, when the source failed"
        );
        window.set_content(None);
        window.settle();
    }
}

#[test]
fn when_moved_between_delivery_and_measure_then_image_keeps_drawing_its_pixels() {
    // Two Images draw a bitmap given a second image. In the next pass, before they are measured,
    // a slow third one is started and the first Image moved, so that Image drops the second image
    // and still draws the first, which must stay for it until the third arrives.
    let window = Window::new();
    release_after_layout_pass();
    for cache_enabled in [false, true] {
        set_enable_bitmap_image_cache(cache_enabled);
        hold_responses();
        let hook = measure_hook();
        let first = row();
        let second = row();
        let root = panel();
        for child in [&hook, &first, &second] {
            add(&root, child);
        }
        window.load(&root);

        // A distinct URI per pass, so the cached pass does not reuse the first pass's entry.
        let server = if cache_enabled { SERVER_SECOND } else { SERVER };
        let requests = server_requests();
        let bitmap = bitmap(ASSET);
        let image = image_with_source(&bitmap);
        let other = image_with_source(&bitmap);
        add_and_wait_for_opened(&window, &first, &image);
        add_and_wait_for_opened(&window, &second, &other);
        let previous = surface_of(&bitmap);
        assert!((actual_width(&image) - 100.0).abs() <= 1.0, "Pre-condition: the Image draws the first image");

        // The brush, notified after the Images, has the hook measured first in the next pass.
        let brush = brush(Some(&bitmap));
        let armed = Rc::new(Cell::new(false));
        let moved = Rc::new(Cell::new(false));
        on_brush_opened(&brush, {
            let (armed, hook) = (Rc::clone(&armed), hook.clone());
            move || {
                armed.set(true);
                UIElement::invalidate_measure(&hook);
            }
        });
        set_measuring({
            let (armed, moved, bitmap, first, second, image) =
                (Rc::clone(&armed), Rc::clone(&moved), bitmap.clone(), first.clone(), second.clone(), image.clone());
            move || {
                if armed.get() && !moved.get() {
                    moved.set(true);
                    set_uri(&bitmap, Some(server));
                    remove(&first, &image);
                    add(&second, &image);
                }
            }
        });

        set_uri(&bitmap, Some(SQUARE));
        window.settle();
        assert!(moved.get(), "Pre-condition: the second image is given and the Image moved before it is measured");
        assert!(server_requests() > requests, "Pre-condition: the third image is downloading");

        assert!((actual_width(&other) - 40.0).abs() <= 1.0, "Pre-condition: the other Image draws the second image");
        assert!(
            (actual_width(&image) - 100.0).abs() <= 1.0,
            "The moved Image still draws the first image, which must stay until the third arrives"
        );
        assert!(alive(&previous), "The first image stays while the moved Image draws it");

        let opened = count_image_opened(&image);
        release_responses();
        window.settle();
        assert_eq!(opened.get(), 1);

        assert!((actual_width(&image) - 40.0).abs() <= 1.0, "The moved Image draws the third image");
        if !cache_enabled {
            assert!(released(&previous), "Once the moved Image draws the third image, the first is released");
        }
        set_measuring(|| {});
        drop(brush);
        window.set_content(None);
        window.settle();
    }
}

#[test]
fn when_unloaded_between_delivery_and_measure_then_drawn_pixels_wait_for_it() {
    // As above, but the first Image leaves for a while: it never drew the second image, so the
    // first one, which it still draws off the tree, waits like any undisplayed image once the
    // other Image draws the second, and the Image back in the tree before the third arrives draws
    // it again.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    pending_image_releases::set_max_undisplayed_image_bytes(UNLIMITED);
    pending_image_releases::set_release_delay_ns(10_000 * MS);
    let hook = measure_hook();
    let panel = row();
    let root = self::panel();
    add(&root, &hook);
    add(&root, &panel);
    window.load(&root);

    let bitmap = bitmap(ASSET);
    let image = image_with_source(&bitmap);
    let other = image_with_source(&bitmap);
    add_and_wait_for_opened(&window, &panel, &image);
    add_and_wait_for_opened(&window, &panel, &other);
    let previous = surface_of(&bitmap);

    let brush = brush(Some(&bitmap));
    let armed = Rc::new(Cell::new(false));
    let left = Rc::new(Cell::new(false));
    on_brush_opened(&brush, {
        let (armed, hook) = (Rc::clone(&armed), hook.clone());
        move || {
            armed.set(true);
            UIElement::invalidate_measure(&hook);
        }
    });
    set_measuring({
        let (armed, left, bitmap, panel, image) =
            (Rc::clone(&armed), Rc::clone(&left), bitmap.clone(), panel.clone(), image.clone());
        move || {
            if armed.get() && !left.get() {
                left.set(true);
                set_uri(&bitmap, Some(SERVER));
                remove(&panel, &image);
            }
        }
    });

    set_uri(&bitmap, Some(SQUARE));
    window.settle();
    assert!(left.get(), "Pre-condition: the second image is given and the Image left before it is measured");
    assert!(server_requests() >= 1, "Pre-condition: the third image is downloading");
    assert!((actual_width(&other) - 40.0).abs() <= 1.0, "Pre-condition: the other Image draws the second image");
    assert!(alive(&previous), "The Image left drawing the first image, which waits for it within the delay");

    add(&panel, &image);
    window.settle();
    assert!((actual_width(&image) - 100.0).abs() <= 1.0, "Back in the tree, the Image still draws the first image");

    let opened = count_image_opened(&image);
    release_responses();
    window.settle();
    assert_eq!(opened.get(), 1);

    assert!((actual_width(&image) - 40.0).abs() <= 1.0, "The Image draws the third image");
    assert!(released(&previous), "Once the Image draws the third image, the first is released after the pass");
    drop(brush);
}

#[test]
fn when_many_images_share_a_replaced_source_then_previous_image_kept_until_last_draws_replacement() {
    // Fifty Images and a collapsed one draw a bitmap whose UriSource changes, and one more Image
    // leaves while the replacement loads. The previous image stays while any of them still draws
    // it: the collapsed Image, not measured, keeps it, and once it is shown and draws the
    // replacement, the previous image is released after the pass.
    let window = Window::new();
    set_enable_bitmap_image_cache(false);
    release_after_layout_pass();
    let panel = row();
    window.load(&panel);

    let bitmap = bitmap(ASSET);
    let images: Vec<_> = (0..50).map(|_| image_with_source(&bitmap)).collect();
    let collapsed = image_with_source(&bitmap);
    let leaving = image_with_source(&bitmap);
    for image in images.iter().chain([&collapsed, &leaving]) {
        add(&panel, image);
    }
    window.settle();
    assert!(
        images.iter().chain([&collapsed, &leaving]).all(|image| actual_width(image) > 99.0),
        "Pre-condition: every Image draws the first image"
    );
    let previous = surface_of(&bitmap);
    support::set_visibility(&collapsed, false);
    window.settle();

    set_uri(&bitmap, Some(TALL));
    remove(&panel, &leaving);
    window.settle();
    assert!(
        images.iter().all(|image| actual_width(image) > 0.0 && actual_width(image) < 99.0),
        "Pre-condition: the shown Images draw the second image"
    );

    assert!(alive(&previous), "The collapsed Image still draws the first image, which must stay");

    support::set_visibility(&collapsed, true);
    window.settle();
    assert!(
        actual_width(&collapsed) > 0.0 && actual_width(&collapsed) < 99.0,
        "Pre-condition: the collapsed Image, shown, draws the second image"
    );

    assert!(released(&previous), "Once the last Image draws the second image, the first is released");
}

#[test]
fn when_stream_set_again_from_its_completion_then_previous_frames_released() {
    // A preview that sets the next frame as soon as SetSourceAsync completes: the frames shown
    // before must still go.
    let window = Window::new();
    release_after_layout_pass();
    let square = read_asset(SQUARE);
    let tall = read_asset(TALL);

    let bitmap = BitmapImage::create();
    let image = sized_image(&bitmap);
    window.load(&image);

    let mut most_kept = 0;
    for i in 0..20 {
        BitmapImage::set_source(&bitmap, if i % 2 == 0 { &square } else { &tall });
        window.settle();
        most_kept = most_kept.max(kept_all());
    }

    assert!(BitmapImage::is_opened(&bitmap), "Pre-condition: the last frame is decoded");
    assert!(most_kept <= 4, "Only the frames being shown and replaced may be kept, not {most_kept}");
    assert!(kept_all() <= 2, "Once the frames stop, only the last one is kept");
}

#[test]
fn when_source_changed_while_displayed_then_previous_pixels_kept_until_new_shown() {
    // A source that changes while displayed keeps showing its previous pixels until the new ones
    // are decoded, as on WinUI, so a live source (camera frames, a refreshed preview) does not
    // flicker.
    let window = Window::new();
    let square = read_asset(SQUARE);
    let tall = read_asset(TALL);

    let bitmap = BitmapImage::create();
    let image = sized_image(&bitmap);
    window.load(&image);

    let opened = count_image_opened(&image);
    BitmapImage::set_source(&bitmap, &square);
    window.settle();
    assert_eq!(opened.get(), 1);
    let first = surface_of(&bitmap);

    let opened = count_image_opened(&image);
    BitmapImage::set_source(&bitmap, &tall);
    assert!(alive(&first), "The Image keeps showing the previous pixels while the new ones are decoded");

    window.settle();
    assert_eq!(opened.get(), 1);
    assert_eq!(surface_of(&bitmap).map(|surface| surface.size().1), Some(150));
    assert!(released(&first), "The previous pixels are released once the Image shows the new ones");
}

#[test]
fn when_listener_unsubscribes_another_during_notification_then_it_is_not_called() {
    // A listener unsubscribed by an earlier one during the notification must not be called. Uno
    // notifies a WriteableBitmap's subscribers inside Invalidate; here a stream set again opens
    // the source for its subscribers.
    let window = Window::new();
    let square = read_asset(SQUARE);
    let bitmap = BitmapImage::create();
    BitmapImage::set_source(&bitmap, &square);
    window.settle();

    let armed = Rc::new(Cell::new(false));
    let second: Rc<RefCell<Option<uno_imaging::Subscription>>> = Rc::new(RefCell::new(None));
    let second_calls = Rc::new(Cell::new(0));
    let _first = subscribe(&bitmap, {
        let (armed, second) = (Rc::clone(&armed), Rc::clone(&second));
        move || {
            if armed.get() {
                armed.set(false);
                let ended = second.borrow_mut().take();
                drop(ended);
            }
        }
    });
    *second.borrow_mut() = Some(subscribe(&bitmap, {
        let second_calls = Rc::clone(&second_calls);
        move || second_calls.set(second_calls.get() + 1)
    }));
    second_calls.set(0);

    armed.set(true);
    BitmapImage::set_source(&bitmap, &square);
    window.settle();

    assert_eq!(
        second_calls.get(),
        0,
        "A listener unsubscribed by an earlier one during the notification must not be called"
    );
}

#[test]
fn when_listener_changes_source_during_notification_then_stale_data_not_delivered() {
    // The first listener changes the source while it is notified: the new data reaches every
    // listener, and the data it replaced must not be delivered after it.
    let window = Window::new();
    let square = Rc::new(read_asset(SQUARE));
    let bitmap = BitmapImage::create();
    BitmapImage::set_source(&bitmap, &square);
    window.settle();

    let armed = Rc::new(Cell::new(false));
    let second_calls = Rc::new(Cell::new(0));
    let _first = subscribe(&bitmap, {
        let (armed, bitmap, square) = (Rc::clone(&armed), bitmap.downgrade(), Rc::clone(&square));
        move || {
            if armed.get() {
                armed.set(false);
                if let Some(bitmap) = bitmap.upgrade() {
                    BitmapImage::set_source(&bitmap, &square);
                }
            }
        }
    });
    let _second = subscribe(&bitmap, {
        let second_calls = Rc::clone(&second_calls);
        move || second_calls.set(second_calls.get() + 1)
    });
    second_calls.set(0);

    armed.set(true);
    BitmapImage::set_source(&bitmap, &square);
    window.settle();

    assert_eq!(
        second_calls.get(),
        1,
        "The second listener must get the new data once, and not the replaced data after it"
    );
}

// ---------------------------------------------------------------------------------------------
// Given_Image release rows.
// ---------------------------------------------------------------------------------------------

/// `new Image { Stretch = None, HorizontalAlignment = Left, VerticalAlignment = Top, Source }`.
fn auto_sized_image(source: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let image = image_with_source(source);
    support::set_enum(&image, uno_meta::tables::PROP_IMAGE_STRETCH, 0);
    support::set_enum(&image, uno_meta::tables::PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&image, uno_meta::tables::PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    image
}

fn actual_size(element: &DependencyObject) -> (f32, f32) {
    let size = UIElement::render_size(element);
    (size.width, size.height)
}

#[test]
fn when_source_shown_again_while_it_opens_again_then_auto_sized_image_keeps_its_size() {
    // A source nothing displayed for more than the release delay may have released its pixels:
    // with the bitmap cache off, its URI downloads again once it is shown again. An auto-sized
    // Image showing it then, the one that showed it before or another one (a recycled item), must
    // have the image's size meanwhile, not lay out at 0x0.
    let window = Window::new();
    for another_image in [false, true] {
        SERVER_REQUESTS.with(|count| count.set(0));
        release_responses();
        set_enable_bitmap_image_cache(false);
        // Released once the pass after it left ends.
        release_after_layout_pass();

        let bitmap = bitmap(SERVER);
        let image = auto_sized_image(&bitmap);
        let opened = count_image_opened(&image);
        let panel = panel();
        add(&panel, &image);
        window.load(&panel);
        assert_eq!(opened.get(), 1, "Pre-condition: the image opens");
        let size = actual_size(&image);
        assert!(size.0 > 0.0 && size.1 > 0.0, "Pre-condition: the Image takes the size of its image");

        hold_responses();
        remove(&panel, &image);
        window.settle();
        window.advance(1500 * MS);

        // The layout changed meanwhile, so a returning Image is measured again.
        support::set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
        let shown = if another_image { auto_sized_image(&bitmap) } else { image.clone() };
        add(&panel, &shown);
        window.settle();
        assert_eq!(server_requests(), 2, "Pre-condition: the released image downloads again");
        assert_eq!(actual_size(&shown), size, "The Image has the image's size while its source opens again");

        release_responses();
        window.settle();
        assert!(BitmapImage::is_opened(&bitmap), "Pre-condition: the source opens again");
        assert_eq!(actual_size(&shown), size, "The Image keeps that size once its source opened again");
        window.set_content(None);
        window.settle();
    }
}

#[test]
fn when_image_never_in_tree_then_source_not_opened() {
    // As on WinUI, an Image opens its source once it is in the live tree.
    let window = Window::new();
    let bitmap = BitmapImage::create();
    let opened = count_bitmap_opened(&bitmap);
    let (failed, increment) = counter();
    on_bitmap_failed(&bitmap, increment);
    set_uri(&bitmap, Some(SQUARE));
    let image = image_with_source(&bitmap);

    window.advance(1000 * MS);
    assert_eq!(opened.get(), 0, "An Image outside the tree must not open its source");
    assert_eq!(failed.get(), 0, "An Image outside the tree must not open its source");

    window.load(&image);
    assert_eq!(opened.get(), 1, "The Image opens its source once in the tree");
    window.set_content(None);
}

// ---------------------------------------------------------------------------------------------
// Given_BitmapImage release row.
// ---------------------------------------------------------------------------------------------

/// Uno's `LoadAsync`: a bitmap with `CreateOptions` and `DecodePixelWidth`, shown by a 50x50
/// Image, until it opens.
fn load_with_options(window: &Window, panel: &Strong<DependencyObject>, uri: &str, decode_pixel_width: i32, options: i64) {
    let bitmap = BitmapImage::create();
    bitmap
        .set_value(PropertyIndex(PROP_BITMAPIMAGE_CREATEOPTIONS), Value::Enum(options))
        .expect("CreateOptions");
    bitmap
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_BITMAPIMAGE_DECODEPIXELWIDTH),
            Value::I32(decode_pixel_width),
        )
        .expect("DecodePixelWidth");
    let opened = count_bitmap_opened(&bitmap);
    set_uri(&bitmap, Some(uri));
    add(panel, &image(&bitmap, Some((50.0, 50.0))));
    window.settle();
    assert_eq!(opened.get(), 1, "{uri} opens");
}

#[test]
fn when_ignore_image_cache_then_not_added_to_cache() {
    // Distinct decode widths give each load its own cache key, independent of other tests.
    const IGNORED_WIDTH: i32 = 41;
    const CACHED_WIDTH: i32 = 42;
    const IGNORE_IMAGE_CACHE: i64 = 8;
    let window = Window::new();
    set_enable_bitmap_image_cache(true);
    let panel = panel();
    window.load(&panel);

    load_with_options(&window, &panel, SQUARE, IGNORED_WIDTH, IGNORE_IMAGE_CACHE);
    assert!(BitmapImage::cached_entry_for_testing(SQUARE, Some(IGNORED_WIDTH), None).is_none());

    load_with_options(&window, &panel, SQUARE, CACHED_WIDTH, 0);
    let cached = BitmapImage::cached_entry_for_testing(SQUARE, Some(CACHED_WIDTH), None);
    assert!(cached.is_some());

    // Ignoring the cache must not replace an entry other consumers already share.
    load_with_options(&window, &panel, SQUARE, CACHED_WIDTH, IGNORE_IMAGE_CACHE);
    assert_eq!(cached, BitmapImage::cached_entry_for_testing(SQUARE, Some(CACHED_WIDTH), None));
    window.set_content(None);
}

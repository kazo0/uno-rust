//! An `Image` plays an animated file one frame at a time (LAYT-14, phase 12.1): it holds the current
//! picture and at most one saved one, however long the file is, and each frame change costs one
//! decode. Two `Image`s play apart, also with one source.
//!
//! The pictures that are expected come from a second player over a decoder that counts nothing;
//! `animated_player.rs` in uno-imaging checks the player against the loop over all frames.

mod support;
#[path = "../../uno-imaging/tests/support/animated_files.rs"]
mod animated_files;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use animated_files::{DISPOSE_NONE, DISPOSE_PREVIOUS, GifFrame};
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Border, ContentControl, ContentRoot, Control, ControlTemplate, Image, ImageBrush, Panel, RoutedEventArgs,
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, UIElement, UIElementCollection,
    composition_target,
};
use uno_element::scrolling::ScrollViewer;
use uno_gfx::{
    DrawingFactory, FrameDecoder, GfxError, Image as GfxImage, ImageEncoderDecoder, ImageFrames, ImageSampling,
};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_imaging::{
    AnimatedFrames, AssetLoader, BitmapImage, ImageFailedEventArgs, LoadError, WicAnimatedGifDecoder, complete_load,
    install_asset_loader, install_image_decoder, set_display_scale, set_enable_bitmap_image_cache,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BITMAPIMAGE_DECODEPIXELWIDTH, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_IMAGEBRUSH_IMAGESOURCE, PROP_IMAGE_SOURCE, PROP_IMAGE_STRETCH, PROP_STACKPANEL_ORIENTATION,
    PROP_UIELEMENT_OPACITY, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF, Thickness};

/// 480 x 480, 33 frames. Each frame is drawn onto the one before.
const ANIMATED_GIF: &str = "Assets/Formats/animated.gif";
/// `animated_files::gif_with_rows_of_restore_previous`: 26 x 22, 12 frames.
const RESTORE_PREVIOUS_GIF: &str = "Generated/restore-previous.gif";
/// The same file, played twice and then no more.
const TWICE_GIF: &str = "Generated/twice.gif";
/// `ANIMATED_GIF` under another name.
const OTHER_GIF: &str = "Generated/other.gif";
/// The first 32 frames of `ANIMATED_GIF`: the file ends inside the last of them.
const CUT_GIF: &str = "Generated/cut.gif";
/// `ANIMATED_GIF`, but the load waits for `complete_held_load`.
const HELD_GIF: &str = "Held/animated.gif";
/// `long_large_gif`: 1920 x 1080, 100 frames.
const LONG_GIF: &str = "Generated/long.gif";
/// 3000 x 2000 with four frames of 20 ms, each of them 1 x 1 pixel.
const LARGE_CANVAS_GIF: &str = "Generated/large-canvas.gif";
/// The size of the window: room for two images side by side.
const SIZE: (u32, u32) = (970, 490);

/// Who raises the event, and what its handler does then.
type Action = (&'static str, Box<dyn FnOnce()>);

thread_local! {
    /// Frames decoded one at a time on this test thread. The decode at load is not one of them.
    static DECODES: Cell<usize> = const { Cell::new(0) };
    /// Every picture at the size of the file that the decoder gave.
    static PICTURES: RefCell<Vec<Weak<dyn GfxImage>>> = const { RefCell::new(Vec::new()) };
    /// Animated files that were opened, and those that are still open.
    static OPENED: Cell<usize> = const { Cell::new(0) };
    static OPEN: Cell<usize> = const { Cell::new(0) };
    /// The frame that cannot be decoded.
    static BAD_FRAME: Cell<Option<u32>> = const { Cell::new(None) };
    static HELD_LOAD: Cell<Option<u64>> = const { Cell::new(None) };
    /// The `ImageFailed` events: who raised it, and the number that `watch` gave to it.
    static FAILED: RefCell<Vec<(&'static str, usize)>> = const { RefCell::new(Vec::new()) };
    /// Runs once, in the handler of the next `ImageFailed` of this kind.
    static ON_FAILED: RefCell<Option<Action>> = const { RefCell::new(None) };
}

fn add(count: &'static std::thread::LocalKey<Cell<usize>>, change: isize) {
    count.with(|count| count.set(count.get().strict_add_signed(change)));
}

fn track(picture: &Arc<dyn GfxImage>) {
    PICTURES.with(|pictures| pictures.borrow_mut().push(Arc::downgrade(picture)));
}

fn decodes() -> usize {
    DECODES.with(Cell::get)
}

/// How many pictures at the size of the file live.
fn living() -> usize {
    PICTURES.with(|pictures| pictures.borrow().iter().filter(|picture| picture.strong_count() > 0).count())
}

/// Passes each call on to the frames of the Skia decoder and counts those that gave a picture. The bad
/// frame gives an error.
struct CountingFrames(ImageFrames);

impl FrameDecoder for CountingFrames {
    fn decode_frame(&self, index: u32, base: Option<(u32, &dyn GfxImage)>) -> Result<Arc<dyn GfxImage>, GfxError> {
        if BAD_FRAME.get() == Some(index) {
            return Err(GfxError::Decode);
        }
        let picture = self.0.decode_frame(index, base)?;
        add(&DECODES, 1);
        track(&picture);
        Ok(picture)
    }
}

impl Drop for CountingFrames {
    fn drop(&mut self) {
        add(&OPEN, -1);
    }
}

/// `frames` of an animated image with the counter around them.
fn counted(frames: ImageFrames) -> Result<ImageFrames, GfxError> {
    let rules = (0..frames.len() as u32).map(|index| frames.rule(index).expect("a rule for each frame")).collect();
    add(&OPENED, 1);
    add(&OPEN, 1);
    let first = frames.take_first_picture()?;
    track(&first);
    let durations = frames.durations_ms().to_vec();
    ImageFrames::animated(first, durations, frames.loop_count(), rules, Box::new(CountingFrames(frames)))
}

/// The Skia decoder with a counter around the frames of an animated image.
struct CountingDecoder(Box<dyn ImageEncoderDecoder>);

impl ImageEncoderDecoder for CountingDecoder {
    fn decode(&self, bytes: &[u8]) -> Result<ImageFrames, GfxError> {
        if BAD_FRAME.get() == Some(0) {
            return Err(GfxError::Decode); // the load decodes the first frame
        }
        let frames = self.0.decode(bytes)?;
        if frames.len() > 1 { counted(frames) } else { Ok(frames) }
    }

    fn decode_header(&self, bytes: &[u8]) -> Result<(u32, u32, u32), GfxError> {
        self.0.decode_header(bytes)
    }

    fn encode_png(&self, image: &dyn GfxImage) -> Result<Vec<u8>, GfxError> {
        self.0.encode_png(image)
    }
}

/// 1920 x 1080, 100 frames of 20 ms: one that covers the picture, then small ones at different places.
/// Each tenth one is "restore previous".
fn long_large_gif() -> Vec<u8> {
    let frames: Vec<GifFrame> = (0..100u16)
        .map(|index| {
            let rect = if index == 0 { [0, 0, 1920, 1080] } else { [index * 61 % 1856, index * 37 % 1016, 64, 64] };
            GifFrame {
                rect,
                disposal: if index % 10 == 5 { DISPOSE_PREVIOUS } else { DISPOSE_NONE },
                delay: 2,
                transparent: None,
                pixels: vec![index as u8; usize::from(rect[2]) * usize::from(rect[3])],
            }
        })
        .collect();
    animated_files::gif(1920, 1080, &frames)
}

/// A file of `tests/assets/package`, or a generated one.
fn file(path: &str) -> std::io::Result<Vec<u8>> {
    let restore_previous = animated_files::gif_with_rows_of_restore_previous;
    let asset = |path| std::fs::read(support::repo_root().join("tests/assets/package").join(path));
    match path {
        RESTORE_PREVIOUS_GIF => Ok(restore_previous()),
        TWICE_GIF => {
            let mut bytes = restore_previous();
            let name = b"NETSCAPE2.0";
            let after = bytes.windows(name.len()).position(|part| part == name).expect("a loop count") + name.len();
            // The block has 3 bytes: 1, and how often the file repeats after the first play.
            bytes[after + 2..after + 4].copy_from_slice(&[1, 0]);
            Ok(bytes)
        }
        LONG_GIF => Ok(long_large_gif()),
        LARGE_CANVAS_GIF => {
            let frame = |x| GifFrame {
                rect: [x, 0, 1, 1],
                disposal: DISPOSE_NONE,
                delay: 2,
                transparent: None,
                pixels: vec![1],
            };
            Ok(animated_files::gif(3_000, 2_000, &[0, 1, 2, 3].map(frame)))
        }
        OTHER_GIF | HELD_GIF => asset(ANIMATED_GIF),
        CUT_GIF => asset(ANIMATED_GIF).map(|mut bytes| {
            bytes.truncate(bytes.len() - 4_000);
            bytes
        }),
        _ => asset(path),
    }
}

extern "C" fn package_loader(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let Some(path) = uno_imaging::request_path(request_id) else {
        return;
    };
    if path.as_str().starts_with("Held/") {
        HELD_LOAD.set(Some(request_id));
        return;
    }
    let result = match file(path.as_str()) {
        Ok(bytes) => Ok(Arc::from(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    };
    complete_load(request_id, result);
}

fn complete_held_load() {
    let request = HELD_LOAD.take().expect("a load that waits");
    complete_load(request, Ok(Arc::from(file(HELD_GIF).expect("the file"))));
}

/// Installs the package loader and the counting decoder on this thread.
fn install_host() -> SkiaDrawingFactory {
    let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    install_image_decoder(Box::new(CountingDecoder(factory.create_image_decoder())));
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), package_loader));
    set_display_scale(1.0);
    factory
}

fn bitmap(path: &str, decode_width: Option<u32>) -> Strong<DependencyObject> {
    let source = BitmapImage::create();
    if let Some(width) = decode_width {
        let width = Value::I32(width as i32);
        source.set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), width).expect("DecodePixelWidth");
    }
    BitmapImage::set_uri_source_from_string(&source, Some(&format!("ms-appx:///{path}")));
    source
}

/// An `Image` of `source` that is drawn at the size of its pictures.
fn image_of(source: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let image = Image::create();
    image.set_value(PropertyIndex(PROP_IMAGE_STRETCH), Value::Enum(0)).expect("Stretch");
    image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source.clone())).expect("Source");
    image
}

/// An `Image` in the window and the time it began to play.
struct Player {
    image: Strong<DependencyObject>,
    start: u64,
}

/// A window that shows one animated file in one or more `Image`s, with a clock.
struct Window {
    factory: SkiaDrawingFactory,
    root: support::TestRoot,
    row: Strong<DependencyObject>,
    now: u64,
    timing: AnimatedFrames,
    /// What each frame of the file looks like, at the drawn size.
    expected: Vec<Arc<dyn GfxImage>>,
    players: Vec<Player>,
    /// Elements that have a brush of the file, at the size of its pictures.
    brushed: Vec<Strong<DependencyObject>>,
}

impl Window {
    /// A window for the file at `path`, scaled to `target`, that shows nothing yet.
    fn new(path: &str, target: Option<(u32, u32)>) -> Window {
        let factory = install_host();
        let root = support::TestRoot::new(SizeF { width: SIZE.0 as f32, height: SIZE.1 as f32 }, 1.0);
        let row = StackPanel::create();
        support::set_enum(&row, PROP_STACKPANEL_ORIENTATION, 1);
        root.set_content(&row);

        let frames = factory.create_image_decoder().decode(&file(path).expect("the file")).expect("it decodes");
        let mut player = WicAnimatedGifDecoder::new(target);
        let expected = (0..frames.len() as u32).map(|index| player.decode_frame(&frames, index).expect("a frame"));
        Window {
            expected: expected.collect(),
            timing: AnimatedFrames::from_image_frames(&frames),
            factory,
            root,
            row,
            now: 0,
            players: Vec::new(),
            brushed: Vec::new(),
        }
    }

    /// Runs layout and what is posted until nothing is, at the present time.
    fn settle(&self) {
        self.root.pump_at(self.now);
        self.root.layout().expect("layout");
        for _ in 0..256 {
            if !self.root.has_posted_work() {
                return;
            }
            self.root.pump_at(self.now);
            self.root.layout().expect("layout");
        }
        panic!("the window does not become idle");
    }

    /// Puts an `Image` of `source` into the window; it begins to play now.
    fn show(&mut self, source: &Strong<DependencyObject>) {
        let image = image_of(source);
        support::append_child(&self.row, &image);
        self.settle();
        self.players.push(Player { image, start: self.now });
        self.check();
    }

    /// Puts an element with an `ImageBrush` of `source` into the window.
    fn show_brush(&mut self, source: &Strong<DependencyObject>) {
        let brush = ImageBrush::create();
        brush.set_value(PropertyIndex(PROP_IMAGEBRUSH_IMAGESOURCE), Value::Object(source.clone())).expect("ImageSource");
        let border = Border::create();
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, f64::from(self.expected[0].width()));
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, f64::from(self.expected[0].height()));
        support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
        border.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(brush)).expect("Background");
        support::append_child(&self.row, &border);
        self.settle();
        self.brushed.push(border);
        self.check();
    }

    /// Takes the first `Image` out of the window.
    fn remove_first(&mut self) -> Strong<DependencyObject> {
        let children = Panel::children(&self.row).expect("children");
        UIElementCollection::remove_at(&children, 0).expect("remove");
        self.settle();
        let player = self.players.remove(0);
        self.check();
        player.image
    }

    /// Puts an `Image` into the window again; it begins to play from the first frame.
    fn show_again(&mut self, image: Strong<DependencyObject>) {
        support::append_child(&self.row, &image);
        self.settle();
        self.players.push(Player { image, start: self.now });
        self.check();
    }

    /// Whether nothing is drawn in the window.
    fn is_blank(&self) -> bool {
        let blank = self.factory.create_software_target(SIZE.0, SIZE.1).expect("software target");
        self.render() == blank.read_pixels()
    }

    /// Lets the `Image`s play until the first one is to change to its frame `index`, and gives the time
    /// of that change.
    fn play_until(&mut self, index: usize) -> u64 {
        for _ in 0..200 {
            let time = self.change_of(&self.players[0], self.now);
            if self.due(&self.players[0], time) == index {
                return time;
            }
            self.advance_to(self.next_change());
        }
        panic!("frame {index} does not come");
    }

    /// The frame that is due for `player` at `time`.
    fn due(&self, player: &Player, time: u64) -> usize {
        self.timing.frame_at(time - player.start)
    }

    /// The next time at which an `Image` has another frame.
    fn next_change(&self) -> u64 {
        self.change_after(self.now)
    }

    fn change_after(&self, time: u64) -> u64 {
        self.players.iter().map(|player| self.change_of(player, time)).min().expect("an Image")
    }

    /// When the frame that `player` has at `time` ends.
    fn change_of(&self, player: &Player, time: u64) -> u64 {
        let durations = self.timing.durations_ns();
        let mut left = (time - player.start) % durations.iter().sum::<u64>();
        for &duration in durations {
            if left < duration {
                return time + duration - left;
            }
            left -= duration;
        }
        unreachable!("the time is inside one of the frames")
    }

    /// Moves the clock to `time` after a pause in which each `Image` missed more than four frames: its
    /// next frame begins now, and `check` expects the frames that follow from there.
    fn resume_at(&mut self, time: u64) -> usize {
        let later: Vec<u64> = self
            .players
            .iter()
            .map(|player| {
                let fifth = (0..5).fold(self.now, |change, _| self.change_of(player, change));
                assert!(fifth <= time, "five frames were missed at least");
                time - self.change_of(player, self.now)
            })
            .collect();
        for (player, later) in self.players.iter_mut().zip(later) {
            player.start += later;
        }
        self.advance_to(time)
    }

    /// Moves the clock to `time`, records the window again and checks what it shows. Returns the
    /// number of frames that were decoded.
    fn advance_to(&mut self, time: u64) -> usize {
        let before = decodes();
        self.now = time;
        self.root.pump_at(time);
        self.check();
        decodes() - before
    }

    /// Each `Image` has the frame that is due, each brush has the first one, and the window has the
    /// pixels of these frames.
    fn check(&self) {
        let mut target = self.factory.create_software_target(SIZE.0, SIZE.1).expect("software target");
        let session = target.session();
        let players = self.players.iter().enumerate().map(|(number, player)| {
            let index = self.due(player, self.now);
            assert_eq!(Image::frame_index(&player.image), index, "Image {number} at {} ns", self.now);
            (&player.image, index)
        });
        for (element, index) in players.chain(self.brushed.iter().map(|element| (element, 0))) {
            let picture = self.expected[index].as_ref();
            let full = RectF { x: 0.0, y: 0.0, width: picture.width() as f32, height: picture.height() as f32 };
            let offset = UIElement::layout_offset(element);
            session.save();
            session.translate(offset.x, offset.y);
            session.draw_image(picture, full, full, ImageSampling::Linear, 1.0);
            session.restore();
        }
        assert!(self.render() == target.read_pixels(), "the window has other pixels at {} ns", self.now);
    }

    /// Records the window and gives its pixels.
    fn render(&self) -> Vec<u8> {
        let snapshot = composition_target::frame(&self.root.content_root(), &self.factory, 0).expect("frame");
        let mut target = self.factory.create_software_target(SIZE.0, SIZE.1).expect("software target");
        uno_composition::frame_snapshot::replay(&snapshot, target.session());
        target.read_pixels()
    }
}

/// Plays the file twice and a bit more in one `Image`. At most `most` pictures of the size of the file
/// live at any time, and each frame change costs one decode, also at the loop.
fn plays_with(path: &str, target: Option<(u32, u32)>, most: usize) {
    let mut window = Window::new(path, target);
    window.show(&bitmap(path, target.map(|(width, _)| width)));
    let count = window.expected.len();
    let mut held = living();
    assert!(held <= 2, "{held} pictures live after the load of {count} frames");
    assert_eq!(decodes(), 0, "the Image starts with the picture of the load");
    let mut before = window.render();
    for step in 1..2 * count + 3 {
        let time = window.next_change();
        assert_eq!(window.advance_to(time - 1), 0, "nothing is decoded before frame {step} is due");
        assert_eq!(window.advance_to(time), 1, "one decode for the change to frame {step}");
        assert_eq!(window.due(&window.players[0], time), step % count);
        assert!(living() <= 2, "{} pictures live at frame {step}", living());
        held = held.max(living());
        assert_eq!(window.advance_to(time), 0, "a tick without a frame change decodes nothing");
        // Scaled, some frames of the GIF look like the one before.
        let drawn = window.render();
        assert!(target.is_some() || drawn != before, "frame {step} differs from the one before");
        before = drawn;
    }
    assert_eq!(held, most, "the most pictures that lived");
}

#[test]
fn an_animated_gif_plays_one_frame_at_a_time() {
    plays_with(ANIMATED_GIF, None, 1);
}

#[test]
fn restore_previous_frames_need_one_saved_picture() {
    plays_with(RESTORE_PREVIOUS_GIF, None, 2);
}

/// The scaled copies are made inside uno-imaging; `animated_player.rs` counts them.
#[test]
fn a_scaled_animated_gif_plays_one_frame_at_a_time() {
    plays_with(ANIMATED_GIF, Some((60, 60)), 1);
    let source = bitmap(ANIMATED_GIF, Some(60));
    let mut window = Window::new(ANIMATED_GIF, Some((60, 60)));
    window.show(&source);
    assert_eq!(UIElement::render_size(&window.players[0].image), SizeF { width: 60.0, height: 60.0 });
    assert_eq!((BitmapImage::pixel_width(&source), BitmapImage::pixel_height(&source)), (60, 60));
}

#[test]
fn scaled_restore_previous_frames_need_one_saved_picture() {
    plays_with(RESTORE_PREVIOUS_GIF, Some((13, 11)), 2);
}

/// The length of the file does not matter (success criterion 1 of phase 12.1): 100 frames of 1920 x 1080
/// play through and three frames past the loop. `Window` would keep all these pictures, so here a second
/// player goes along and gives the one that is expected.
#[test]
fn a_long_large_animation_plays() {
    let factory = install_host();
    let bytes = file(LONG_GIF).expect("the file");
    let decoder = factory.create_image_decoder();
    assert_eq!(decoder.decode_header(&bytes), Ok((1920, 1080, 100)));
    let frames = decoder.decode(&bytes).expect("it decodes");
    let mut player = WicAnimatedGifDecoder::new(None);

    let root = support::TestRoot::new(SizeF { width: 1920.0, height: 1080.0 }, 1.0);
    let source = bitmap(LONG_GIF, None);
    let image = image_of(&source);
    root.set_content(&image);
    root.layout().expect("layout");
    assert_eq!((BitmapImage::pixel_width(&source), BitmapImage::pixel_height(&source)), (1920, 1080));
    let full = RectF { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0 };
    let mut most = 0;
    for step in 0..103 {
        let before = decodes();
        root.pump_at(step * 20_000_000);
        let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
        let mut drawn = factory.create_software_target(1920, 1080).expect("software target");
        uno_composition::frame_snapshot::replay(&snapshot, drawn.session());
        drop(snapshot);
        let index = step as usize % 100;
        assert_eq!(Image::frame_index(&image), index, "step {step}");
        // The Image starts with the picture of the load.
        assert_eq!(decodes() - before, usize::from(step > 0), "one decode for the change of step {step}");
        assert!(living() <= 2, "{} pictures live at step {step}", living());
        most = most.max(living());

        let expected = player.decode_frame(&frames, index as u32).expect("a frame");
        let mut wanted = factory.create_software_target(1920, 1080).expect("software target");
        wanted.session().draw_image(expected.as_ref(), full, full, ImageSampling::Linear, 1.0);
        assert!(drawn.read_pixels() == wanted.read_pixels(), "the window has other pixels at step {step}");
    }
    assert_eq!(most, 2, "a picture was saved below the frames that are \"restore previous\"");
}

/// Each change costs the time for the whole canvas, however small the file and its frames are. So these
/// frames of 20 ms stay for 4 ns for each of the 6,000,000 pixels, and a late one is not made up for by
/// a shorter one.
#[test]
fn a_large_canvas_changes_less_often() {
    install_host();
    let root = support::TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let image = image_of(&bitmap(LARGE_CANVAS_GIF, None));
    root.set_content(&image);
    root.layout().expect("layout");
    root.pump();
    for step in 1..=5 {
        assert_eq!(next_wake(), Some(step * 24_000_000), "the end of step {step}");
        root.pump_at(step * 24_000_000);
        assert_eq!(Image::frame_index(&image), step as usize % 4);
    }
    root.pump_at(6 * 24_000_000 + 10_000_000);
    assert_eq!((Image::frame_index(&image), next_wake()), (2, Some(7 * 24_000_000)), "10 ms late");
}

/// Shows `first`, and `second` in the middle of a later frame of the first.
fn window_with_two(path: &str, first: &Strong<DependencyObject>, second: &Strong<DependencyObject>) -> Window {
    let mut window = Window::new(path, None);
    window.show(first);
    assert!(living() <= 2, "{} pictures live for one Image", living());
    assert_eq!(decodes(), 0, "the first Image starts with the picture of the load");
    for _ in 0..5 {
        window.advance_to(window.next_change());
    }
    window.advance_to((window.now + window.next_change()) / 2);
    let before = decodes();
    window.show(second);
    assert_eq!(decodes() - before, 1, "the second Image decodes frame 0 again");
    window
}

/// Both `Image`s of `window` change their frame at their own times, over two loops, with one decode
/// for each change.
fn both_play(mut window: Window) {
    let changes = 2 * 2 * window.expected.len() + 6;
    let mut done = [0, 0];
    for _ in 0..changes {
        let time = window.next_change();
        let changed: Vec<bool> = window
            .players
            .iter()
            .map(|player| window.due(player, time) != window.due(player, window.now))
            .collect();
        let expected = changed.iter().filter(|&&changed| changed).count();
        assert_eq!(window.advance_to(time), expected, "one decode for each change, at {time} ns");
        assert!(living() <= 4, "{} pictures live for two Images", living());
        for (done, changed) in done.iter_mut().zip(changed) {
            *done += usize::from(changed);
        }
    }
    assert!(done.iter().all(|&done| done > window.expected.len()), "both went over the loop: {done:?}");
}

#[test]
fn two_images_with_one_source_play_apart() {
    let source = |path| {
        let source = bitmap(path, None);
        (source.clone(), source)
    };
    for path in [ANIMATED_GIF, RESTORE_PREVIOUS_GIF] {
        DECODES.with(|decodes| decodes.set(0));
        let (first, second) = source(path);
        both_play(window_with_two(path, &first, &second));
    }
}

/// Two sources of one URI: the bitmap cache gives both the same opened file.
#[test]
fn two_sources_with_one_cached_file_play_apart() {
    let (first, second) = (bitmap(ANIMATED_GIF, None), bitmap(ANIMATED_GIF, None));
    let window = window_with_two(ANIMATED_GIF, &first, &second);
    assert_eq!(OPENED.with(Cell::get), 1, "one opened file");
    assert_eq!(OPEN.with(Cell::get), 1, "one opened file");
    let surface = |image| Image::current_surface(image).expect("a surface");
    assert!(Rc::ptr_eq(&surface(&window.players[0].image), &surface(&window.players[1].image)));
    both_play(window);
}

/// Lets both `Image`s play until one tick can be late by exactly three frames for each of them, while
/// those in `over_the_loop` go over the loop. Gives the decodes of that tick.
fn late_by_three_frames(window: &mut Window, over_the_loop: [bool; 2]) -> usize {
    let count = window.expected.len();
    for _ in 0..2 * 2 * count {
        let mut late = window.now;
        for _ in 0..6 {
            late = window.change_after(late);
            let is_right = window.players.iter().zip(over_the_loop).all(|(player, over)| {
                let (from, to) = (window.due(player, window.now), window.due(player, late));
                (from + 3) % count == to && (to < from) == over
            });
            if is_right {
                return window.advance_to(late);
            }
        }
        window.advance_to(window.next_change());
    }
    panic!("no such moment in two loops");
}

/// A late tick costs each `Image` one decode for each missed frame in the middle of the file, where
/// each frame needs the one before, and fewer over the loop.
#[test]
fn a_late_tick_decodes_at_most_the_missed_frames() {
    let source = bitmap(ANIMATED_GIF, None);
    let mut window = window_with_two(ANIMATED_GIF, &source, &source);
    assert_eq!(late_by_three_frames(&mut window, [false, false]), 6, "three for each Image");
    // The missed frames before the loop are not needed.
    for over_the_loop in [[true, false], [false, true]] {
        let decodes = late_by_three_frames(&mut window, over_the_loop);
        assert!((4..=6).contains(&decodes), "{decodes} decodes, over the loop: {over_the_loop:?}");
    }
    assert_eq!(late_by_three_frames(&mut window, [false, false]), 6, "three for each Image");
    assert!(living() <= 4);
}

const HOUR: u64 = 3_600_000_000_000;

/// After a long pause each `Image` goes on with its next frame, for one decode, however long it was.
#[test]
fn after_a_long_pause_the_next_frame_is_shown() {
    let source = bitmap(ANIMATED_GIF, None);
    let mut window = window_with_two(ANIMATED_GIF, &source, &source);
    let ten_frames = (0..20).fold(window.now, |time, _| window.change_after(time)) - window.now;
    for pause in [ten_frames, HOUR] {
        window.advance_to(window.next_change());
        assert_eq!(window.resume_at(window.now + pause), 2, "one decode for each Image");
        // The frame is shown as long as any other time.
        assert_eq!(window.advance_to(window.next_change() - 1), 0);
        for _ in 0..3 {
            window.advance_to(window.next_change());
        }
    }
    both_play(window);
}

/// The border between the two rules: four missed frames are caught up, five are not.
#[test]
fn four_missed_frames_are_caught_up_and_five_are_not() {
    let mut window = Window::new(ANIMATED_GIF, None);
    window.show(&bitmap(ANIMATED_GIF, None));
    for _ in 0..20 {
        let fifth = |window: &Window| (0..5).fold(window.now, |time, _| window.change_after(time));
        let decodes = window.advance_to(fifth(&window) - 1);
        assert!((1..=4).contains(&decodes), "{decodes} decodes to catch up");
        assert_eq!(window.resume_at(fifth(&window)), 1);
    }
}

/// The file has 24 frames to show. A pause that goes far past its end, with `left` frame changes left.
#[test]
fn a_finite_animation_ends_on_its_last_frame_after_a_pause() {
    for left in [23, 5, 4, 1, 0] {
        let mut window = Window::new(TWICE_GIF, None);
        assert_eq!((window.expected.len(), window.timing.loop_count()), (12, Some(1)));
        window.show(&bitmap(TWICE_GIF, None));
        for _ in left..23 {
            window.advance_to(window.next_change());
        }
        let later = window.now + HOUR;
        if left > 4 {
            assert_eq!(window.resume_at(later), 1, "{left} changes left");
            for _ in 1..left {
                assert_eq!(window.advance_to(window.next_change()), 1, "{left} changes left");
            }
            assert_eq!(window.advance_to(window.next_change()), 0, "the last frame ends");
        } else {
            window.advance_to(later);
        }
        assert_eq!(Image::frame_index(&window.players[0].image), 11, "{left} changes left");
        let queue = DispatcherQueue::get_for_current_thread().expect("the queue of the window");
        assert_eq!(queue.next_wake(), None, "no timer is left, {left} changes left");
    }
}

fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    presenter
}

/// A way to take the `Image` of a window out of sight.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hide {
    Collapse,
    CollapseTheParent,
    Transparent,
    /// 5000 px to the right of a window of 970 px; nothing clips it.
    OutsideTheWindow,
    /// Below the visible part of a `ScrollViewer`, but inside the window.
    ScrollAway,
}

/// The `Image` of a window that is hidden and shown again in one way.
struct Hideable {
    window: Window,
    way: Hide,
    scroll_viewer: Strong<DependencyObject>,
}

impl Hideable {
    /// An `Image` that has played for three frame changes.
    fn new(way: Hide) -> Hideable {
        let mut window = Window::new(RESTORE_PREVIOUS_GIF, None);
        let source = bitmap(RESTORE_PREVIOUS_GIF, None);
        let scroll_viewer = ScrollViewer::create();
        let mut hideable = if way == Hide::ScrollAway {
            let template = ControlTemplate::create_for_target(
                TypeIndex(TYPE_SCROLLVIEWER),
                TemplateFactory::new(scroll_viewer_template),
            );
            Control::set_template(&scroll_viewer, Some(&template)).expect("template");
            let (content, above, image) = (StackPanel::create(), Border::create(), image_of(&source));
            support::set_f64(&above, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
            support::append_child(&content, &above);
            support::append_child(&content, &image);
            ContentControl::set_content(&scroll_viewer, Value::Object(content)).expect("content");
            support::set_f64(&scroll_viewer, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
            support::set_enum(&scroll_viewer, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
            support::append_child(&window.row, &scroll_viewer);
            window.settle();
            window.players.push(Player { image, start: 0 });
            Hideable { window, way, scroll_viewer }
        } else {
            window.show(&source);
            Hideable { window, way, scroll_viewer }
        };
        hideable.set_seen(true);
        for _ in 0..3 {
            let next = hideable.window.next_change();
            assert_eq!(hideable.tick(next), 1, "{way:?}: it plays while it is seen");
        }
        hideable
    }

    /// Hides or shows the `Image` and draws the window.
    fn set_seen(&self, seen: bool) {
        let image = &self.window.players[0].image;
        match self.way {
            Hide::Collapse => support::set_visibility(image, seen),
            Hide::CollapseTheParent => support::set_visibility(&self.window.row, seen),
            Hide::Transparent => support::set_f64(image, PROP_UIELEMENT_OPACITY, if seen { 1.0 } else { 0.0 }),
            Hide::OutsideTheWindow => {
                let left = if seen { 0.0 } else { 5_000.0 };
                support::set_thickness(image, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left, ..Thickness::default() });
            }
            Hide::ScrollAway => {
                let offset = if seen { 100.0 } else { 0.0 };
                let _ = ScrollViewer::change_view_with_animation(&self.scroll_viewer, None, Some(offset), None, true);
            }
        }
        self.window.settle();
        self.window.render();
    }

    /// Runs what is due at `time` and draws the window. Returns the number of frames that were decoded.
    fn tick(&mut self, time: u64) -> usize {
        let before = decodes();
        self.window.now = time;
        self.window.root.pump_at(time);
        self.window.render();
        decodes() - before
    }

    fn frame_index(&self) -> usize {
        Image::frame_index(&self.window.players[0].image)
    }
}

fn next_wake() -> Option<u64> {
    DispatcherQueue::get_for_current_thread().expect("the queue of the window").next_wake()
}

/// An `Image` that the drawn window does not show decodes nothing and has no timer. When it is seen again
/// it goes on by itself with its next frame, for one decode, after a short time as after a long one.
#[test]
fn an_image_that_nobody_sees_does_not_play() {
    use Hide::{Collapse, CollapseTheParent, OutsideTheWindow, ScrollAway, Transparent};
    for way in [Collapse, CollapseTheParent, Transparent, OutsideTheWindow, ScrollAway] {
        for missed in [40, 2, 0] {
            let mut hideable = Hideable::new(way);
            let shown = hideable.frame_index();
            hideable.set_seen(false);
            let mut decoded = 0;
            for _ in 0..missed {
                let next = hideable.window.next_change();
                decoded += hideable.tick(next);
            }
            assert_eq!(decoded, 0, "{way:?}: decodes in {missed} frame changes that nobody sees");
            assert_eq!((hideable.frame_index(), next_wake()), (shown, None), "{way:?}: the frame, the next timer");

            // Hidden and shown inside one frame, that frame keeps its end.
            let player = &hideable.window.players[0];
            let end = if missed == 0 { hideable.window.next_change() } else { hideable.window.now };
            let played: u64 = hideable.window.timing.durations_ns()[..=shown].iter().sum();
            assert!(missed > 0 || end == player.start + played);
            hideable.set_seen(true);
            assert_eq!(hideable.frame_index(), shown, "{way:?}: the picture it had");
            hideable.window.players[0].start = end - played;
            // The timer needs an interval, so an overdue frame comes 100 ns later.
            assert_eq!(hideable.tick(end.max(hideable.window.now + 100)), 1, "{way:?}: one decode, {missed} missed");
            assert_eq!(hideable.frame_index(), shown + 1, "{way:?}: the next frame, {missed} missed");
            for step in 2..6 {
                let next = hideable.window.next_change();
                assert_eq!(hideable.tick(next - 1), 0, "{way:?}: step {step} is not due");
                assert_eq!(hideable.tick(next), 1, "{way:?}: step {step}");
                assert_eq!(hideable.frame_index(), (shown + step) % 12, "{way:?}: step {step}");
            }
        }
    }
}

/// The Windows host goes on to pump while its window is minimized, and draws nothing.
#[test]
fn an_image_in_a_window_that_the_host_does_not_draw_does_not_play() {
    let mut hideable = Hideable::new(Hide::Collapse);
    let shown = hideable.frame_index();
    composition_target::window_hidden();
    let before = decodes();
    for _ in 0..40 {
        hideable.window.now = hideable.window.next_change();
        hideable.window.root.pump_at(hideable.window.now);
    }
    assert_eq!((decodes() - before, next_wake()), (0, None), "decodes while it is minimized, the next timer");
    hideable.window.render();
    assert_eq!(hideable.tick(hideable.window.now + 100), 1, "one decode when the window is back");
    assert_eq!(hideable.frame_index(), shown + 1, "the next frame");
    assert!(next_wake().is_some(), "it plays");
}

/// A slow PC ticks more than once for one drawing, and some hosts never draw. That is not out of sight.
#[test]
fn an_image_plays_between_two_drawings() {
    let mut hideable = Hideable::new(Hide::Collapse);
    for ticks in [2, 3, 30] {
        for _ in 0..ticks {
            let window = &mut hideable.window;
            window.now = window.next_change();
            let before = decodes();
            window.root.pump_at(window.now);
            assert_eq!(decodes() - before, 1, "it goes on");
        }
        hideable.window.check();
    }
}

/// A brush shows frame 0, which the playing `Image` has taken: it is decoded once more and kept.
#[test]
fn a_brush_paints_the_first_frame_while_an_image_plays() {
    for target in [None, Some((60, 60))] {
        DECODES.with(|decodes| decodes.set(0));
        let source = bitmap(ANIMATED_GIF, target.map(|(width, _)| width));
        let mut window = Window::new(ANIMATED_GIF, target);
        window.show(&source);
        window.advance_to(window.next_change());
        let before = decodes();
        window.show_brush(&source);
        assert_eq!(decodes() - before, 1, "the brush needs frame 0 again");
        for _ in 0..40 {
            UIElement::invalidate_render(&window.brushed[0]);
            assert_eq!(window.advance_to(window.next_change()), 1, "the brush decodes nothing when it is painted again");
            assert!(living() <= 2, "{} pictures live for an Image and a brush", living());
        }
        PICTURES.with(|pictures| pictures.borrow_mut().clear());
    }
}

/// Without an `Image` the brush has the picture of the load.
#[test]
fn a_brush_alone_decodes_nothing() {
    for (path, target) in [(ANIMATED_GIF, None), (ANIMATED_GIF, Some((60, 60))), (RESTORE_PREVIOUS_GIF, None)] {
        let mut window = Window::new(path, target);
        window.show_brush(&bitmap(path, target.map(|(width, _)| width)));
        UIElement::invalidate_render(&window.brushed[0]);
        window.check();
        assert_eq!(decodes(), 0);
    }
}

/// An `Image` that comes back plays from the first frame, before the source let go of the file and
/// after that. It has a picture as soon as the window is drawn: `check` compares the pixels.
#[test]
fn an_image_that_comes_back_plays_again() {
    set_enable_bitmap_image_cache(false);
    let mut window = Window::new(ANIMATED_GIF, None);
    let source = bitmap(ANIMATED_GIF, None);
    window.show(&source);
    for (opened, away_ms) in [(1, 500), (2, 1_500)] {
        window.advance_to(window.next_change());
        window.advance_to(window.next_change());
        assert_eq!(living(), 1);

        let image = window.remove_first();
        assert_eq!(living(), 0, "the pictures go with the Image");
        assert_eq!(window.advance_to(window.now + away_ms * 1_000_000), 0, "nothing plays outside the window");
        window.settle();
        assert_eq!(OPEN.with(Cell::get), usize::from(away_ms < 1_000), "open files after {away_ms} ms");

        window.show_again(image);
        assert_eq!(OPENED.with(Cell::get), opened, "files opened so far");
        for _ in 0..3 {
            assert_eq!(window.advance_to(window.next_change()), 1);
            assert_eq!(living(), 1);
        }
    }
}

fn failed(who: &'static str, ctx: *mut c_void) {
    FAILED.with(|failed| failed.borrow_mut().push((who, ctx.addr())));
    let action = ON_FAILED.with(|on_failed| on_failed.borrow_mut().take_if(|(whose, _)| *whose == who));
    if let Some((_, action)) = action {
        action();
    }
}

extern "C" fn source_failed(ctx: *mut c_void, _: &DependencyObject, _: &ImageFailedEventArgs) {
    failed("source", ctx);
}

extern "C" fn image_failed(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    failed("Image", ctx);
}

/// Forgets what other files of the same test left, and logs `ImageFailed` of the sources and of the
/// `Image`s of the window.
fn watch(sources: &[&Strong<DependencyObject>], window: &Window) {
    FAILED.with(|failed| failed.borrow_mut().clear());
    for (number, source) in sources.iter().enumerate() {
        let number = std::ptr::without_provenance_mut(number);
        BitmapImage::add_image_failed_handler(source, source_failed, number, None);
    }
    for (number, player) in window.players.iter().enumerate() {
        let number = std::ptr::without_provenance_mut(number);
        UIElement::add_handler(&player.image, Image::IMAGE_FAILED, image_failed, number, None, false);
    }
}

fn on_failed(who: &'static str, action: impl FnOnce() + 'static) {
    ON_FAILED.with(|on_failed| *on_failed.borrow_mut() = Some((who, Box::new(action))));
}

fn failures() -> Vec<(&'static str, usize)> {
    FAILED.with(|failed| failed.borrow().clone())
}

/// After the failure: the `Image`s show nothing, no picture and no file is left, and nothing more
/// happens.
fn ends_with(window: &mut Window, sources: &[&Strong<DependencyObject>], expected: &[(&'static str, usize)]) {
    assert_eq!(failures(), expected);
    assert!(window.is_blank(), "nothing is drawn");
    assert!(window.players.iter().all(|player| Image::current_surface(&player.image).is_none()));
    for source in sources {
        assert_eq!((BitmapImage::pixel_width(source), BitmapImage::pixel_height(source)), (0, 0));
    }
    assert_eq!((living(), decodes()), (0, 0), "living pictures, decodes since the failure");
    window.now += HOUR;
    window.settle();
    assert_eq!((OPEN.get(), decodes()), (0, 0), "open files, decodes since the failure");
    assert_eq!(failures(), expected, "no event comes later");
    let queue = DispatcherQueue::get_for_current_thread().expect("the queue of the window");
    assert_eq!(queue.next_wake(), None, "no timer is left");
}

/// Both `Image`s are to show frame 3 in one pass of the dispatcher.
#[test]
fn a_bad_frame_raises_image_failed_once() {
    for cached in [true, false] {
        set_enable_bitmap_image_cache(cached);
        BAD_FRAME.set(Some(3));
        let source = bitmap(ANIMATED_GIF, None);
        let mut window = Window::new(ANIMATED_GIF, None);
        window.show(&source);
        window.show(&source);
        watch(&[&source], &window);
        window.now = window.play_until(3);
        DECODES.set(0);
        window.root.pump_at(window.now);
        assert_eq!(failures(), [("source", 0)], "after the tick");
        window.settle();
        ends_with(&mut window, &[&source], &[("source", 0), ("Image", 0), ("Image", 1)]);
    }
}

/// The second `Image` has its own bad tick before the error reached it.
#[test]
fn an_image_that_fails_after_another_one_raises_nothing_more() {
    BAD_FRAME.set(Some(3));
    let source = bitmap(ANIMATED_GIF, None);
    let mut window = Window::new(ANIMATED_GIF, None);
    window.show(&source);
    window.advance_to(window.next_change() / 2);
    window.show(&source);
    watch(&[&source], &window);
    window.now = window.play_until(3);
    window.root.pump_at(window.now);
    assert_eq!(failures(), [("source", 0)]);
    window.now = window.change_of(&window.players[1], window.now);
    assert_eq!(window.due(&window.players[1], window.now), 3);
    DECODES.set(0);
    window.root.pump_at(window.now);
    assert_eq!(failures(), [("source", 0)], "the source has failed already");
    window.settle();
    ends_with(&mut window, &[&source], &[("source", 0), ("Image", 0), ("Image", 1)]);
}

/// Two sources of one URI share the opened file, and each of them fails. After that the bitmap cache
/// does not have the file any longer.
#[test]
fn a_bad_frame_takes_the_file_out_of_the_cache() {
    BAD_FRAME.set(Some(3));
    let (first, second) = (bitmap(ANIMATED_GIF, None), bitmap(ANIMATED_GIF, None));
    let mut window = Window::new(ANIMATED_GIF, None);
    window.show(&first);
    window.show(&second);
    assert_eq!(OPENED.get(), 1, "one opened file");
    watch(&[&first, &second], &window);
    window.now = window.play_until(3);
    DECODES.set(0);
    window.root.pump_at(window.now);
    window.settle();
    ends_with(&mut window, &[&first, &second], &[("source", 0), ("source", 1), ("Image", 0), ("Image", 1)]);

    BAD_FRAME.set(None);
    window.players.clear();
    window.show(&bitmap(ANIMATED_GIF, None));
    assert_eq!(OPENED.get(), 2, "the file is loaded again");
    for _ in 0..5 {
        assert_eq!(window.advance_to(window.next_change()), 1);
    }
}

/// A handler can give another image to the source that failed, or to the `Image`. The `Image` raises its
/// event while it is measured, so the file it gets there arrives later, as from the hosts.
#[test]
fn a_handler_of_image_failed_can_set_a_new_source() {
    for (cached, way) in [true, false].into_iter().flat_map(|cached| (0..3).map(move |way| (cached, way))) {
        set_enable_bitmap_image_cache(cached);
        BAD_FRAME.set(Some(3));
        let source = bitmap(OTHER_GIF, None);
        let mut window = Window::new(ANIMATED_GIF, None);
        window.show(&source);
        watch(&[&source], &window);
        let image = window.players[0].image.clone();
        let same_source = source.clone();
        on_failed(if way == 2 { "Image" } else { "source" }, move || {
            BAD_FRAME.set(None);
            if way == 0 {
                BitmapImage::set_uri_source_from_string(&same_source, Some(&format!("ms-appx:///{ANIMATED_GIF}")));
            } else {
                let source = Value::Object(bitmap(if way == 1 { ANIMATED_GIF } else { HELD_GIF }, None));
                image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), source).expect("Source");
            }
        });
        window.now = window.play_until(3);
        window.root.pump_at(window.now);
        window.settle();
        if way == 2 {
            assert!(window.is_blank(), "the new file is on the way");
            complete_held_load();
            window.settle();
        }
        window.players[0].start = window.now;
        window.check();
        for _ in 0..5 {
            assert_eq!(window.advance_to(window.next_change()), 1, "the new image plays, way {way}");
        }
        let expected: &[_] = if way == 2 { &[("source", 0), ("Image", 0)] } else { &[("source", 0)] };
        assert_eq!(failures(), expected, "way {way}");
    }
}

/// The source counts as opening until it has the error: an `Image` that comes back in the handler does
/// not make it load the file again, and gets the error.
#[test]
fn a_handler_of_image_failed_can_put_the_image_back() {
    for cached in [true, false] {
        set_enable_bitmap_image_cache(cached);
        BAD_FRAME.set(Some(3));
        let source = bitmap(ANIMATED_GIF, None);
        let mut window = Window::new(ANIMATED_GIF, None);
        window.show(&source);
        watch(&[&source], &window);
        let opened = OPENED.get();
        let children = Panel::children(&window.row).expect("children");
        let image = Value::Object(window.players[0].image.clone());
        on_failed("source", move || {
            UIElementCollection::remove_at(&children, 0).expect("remove");
            UIElementCollection::append(&children, image).expect("append");
        });
        window.now = window.play_until(3);
        DECODES.set(0);
        window.root.pump_at(window.now);
        window.settle();
        assert_eq!(OPENED.get(), opened, "the file is not opened again");
        ends_with(&mut window, &[&source], &[("source", 0), ("Image", 0)]);
    }
}

/// The source got another URI and its load is on the way: the bad frame of the old file is nobody's
/// failure. The `Image` keeps the last picture until the new one comes.
#[test]
fn a_bad_frame_of_a_replaced_file_raises_nothing() {
    for cached in [true, false] {
        set_enable_bitmap_image_cache(cached);
        BAD_FRAME.set(Some(3));
        let source = bitmap(ANIMATED_GIF, None);
        let mut window = Window::new(ANIMATED_GIF, None);
        window.show(&source);
        watch(&[&source], &window);
        let time = window.play_until(3);
        BitmapImage::set_uri_source_from_string(&source, Some(&format!("ms-appx:///{HELD_GIF}")));
        window.settle();
        window.check();
        let shown = window.render();
        for later in [0, HOUR] {
            window.now = time + later;
            window.root.pump_at(window.now);
            UIElement::invalidate_render(&window.players[0].image);
            window.settle();
            assert!(window.render() == shown, "the last picture stays");
        }

        BAD_FRAME.set(None);
        complete_held_load();
        window.settle();
        window.players[0].start = window.now;
        window.check();
        assert_eq!(window.advance_to(window.next_change()), 1, "the new image plays");
        assert_eq!(failures(), []);
    }
}

/// The first frame is decoded at load, and again at the loop.
#[test]
fn a_bad_first_frame_raises_image_failed() {
    set_enable_bitmap_image_cache(false);
    let source = bitmap(ANIMATED_GIF, None);
    let mut window = Window::new(ANIMATED_GIF, None);
    window.players.push(Player { image: image_of(&source), start: 0 });
    watch(&[&source], &window);
    BAD_FRAME.set(Some(0));
    support::append_child(&window.row, &window.players[0].image);
    window.settle();
    ends_with(&mut window, &[&source], &[("source", 0), ("Image", 0)]);

    BAD_FRAME.set(None);
    window.players.clear();
    let source = bitmap(ANIMATED_GIF, None);
    window.show(&source);
    watch(&[&source], &window);
    BAD_FRAME.set(Some(0));
    window.now = window.play_until(0);
    DECODES.set(0);
    window.root.pump_at(window.now);
    window.settle();
    ends_with(&mut window, &[&source], &[("source", 0), ("Image", 0)]);
}

/// A file that ends inside a frame is not a failure: the frame has what is there.
#[test]
fn a_cut_file_plays_without_an_event() {
    let source = bitmap(CUT_GIF, None);
    let mut window = Window::new(CUT_GIF, None);
    assert_eq!(window.expected.len(), 32, "the cut frame counts");
    window.show(&source);
    watch(&[&source], &window);
    for _ in 0..70 {
        assert_eq!(window.advance_to(window.next_change()), 1);
    }
    assert_eq!(failures(), []);
}

extern "C" fn no_wake(_: *mut c_void) {}

/// Without a dispatcher queue there is no timer: the `Image` shows the first frame.
#[test]
fn an_image_without_a_dispatcher_queue_shows_the_first_frame() {
    for target in [None, Some((60, 60))] {
        let factory = install_host();
        // The root needs a queue; it is gone when the source is opened.
        let callbacks = HostCallbacks { ctx: std::ptr::null_mut(), wake: no_wake, request_frame: no_wake };
        let queue = DispatcherQueue::create_on_current_thread(callbacks);
        let root = ContentRoot::new();
        root.set_size(SizeF { width: 480.0, height: 480.0 });
        root.set_rasterization_scale(1.0);
        let image = Image::create();
        root.set_root_visual(Some(image.clone())).expect("root visual");
        drop(queue);
        assert!(DispatcherQueue::get_for_current_thread().is_none());

        image.set_value(PropertyIndex(PROP_IMAGE_STRETCH), Value::Enum(0)).expect("Stretch");
        let source = bitmap(ANIMATED_GIF, target.map(|(width, _)| width));
        image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source)).expect("Source");
        let draw = || {
            UIElement::invalidate_render(&image);
            let snapshot = composition_target::frame(&root, &factory, 0).expect("frame");
            let mut drawn = factory.create_software_target(480, 480).expect("software target");
            uno_composition::frame_snapshot::replay(&snapshot, drawn.session());
            drawn.read_pixels()
        };

        let frames = factory.create_image_decoder().decode(&file(ANIMATED_GIF).expect("the file")).expect("it decodes");
        let expected = WicAnimatedGifDecoder::new(target).decode_frame(&frames, 0).expect("frame 0");
        let first = draw();
        let mut wanted = factory.create_software_target(480, 480).expect("software target");
        let (width, height) = (expected.width() as f32, expected.height() as f32);
        let full = RectF { x: 0.0, y: 0.0, width, height };
        let offset = UIElement::layout_offset(&image);
        wanted.session().translate(offset.x, offset.y);
        wanted.session().draw_image(expected.as_ref(), full, full, ImageSampling::Linear, 1.0);
        assert!(first == wanted.read_pixels(), "the first frame, target {target:?}");
        assert!(draw() == first, "the same when it is drawn again");
        assert_eq!(decodes(), 0, "it is the picture of the load");
    }
}

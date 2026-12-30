//! An `Image` plays an animated file one frame at a time (LAYT-14, plan 12.1-01): it draws the
//! pictures of the list of all frames, with one decode for each frame change.

mod support;

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Arc;

use uno_base::Strong;
use uno_element::{Image, UIElement, composition_target};
use uno_gfx::{
    DrawingFactory, FrameDecoder, GfxError, Image as GfxImage, ImageEncoderDecoder, ImageFrames, ImageSampling,
};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::{
    AnimatedFrames, AssetLoader, BitmapImage, LoadError, WicAnimatedGifDecoder, complete_load, install_asset_loader, install_image_decoder,
    set_display_scale,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_BITMAPIMAGE_DECODEPIXELWIDTH, PROP_IMAGE_SOURCE, PROP_IMAGE_STRETCH};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF};

const ANIMATED_GIF: &str = "ms-appx:///Assets/Formats/animated.gif";
/// The size of the window. animated.gif is 480 x 480.
const SIZE: u32 = 500;

thread_local! {
    /// Frames decoded one at a time on this test thread.
    static DECODES: Cell<usize> = const { Cell::new(0) };
}

/// Passes each call on to the frames of the Skia decoder and counts those that gave a picture.
struct CountingFrames(ImageFrames);

impl FrameDecoder for CountingFrames {
    fn decode_frame(&self, index: u32, base: Option<(u32, &dyn GfxImage)>) -> Result<Arc<dyn GfxImage>, GfxError> {
        let picture = self.0.decode_frame(index, base)?;
        DECODES.with(|count| count.set(count.get() + 1));
        Ok(picture)
    }
}

/// The Skia decoder with a counter around the frames of an animated image.
struct CountingDecoder(Box<dyn ImageEncoderDecoder>);

impl ImageEncoderDecoder for CountingDecoder {
    fn decode(&self, bytes: &[u8]) -> Result<ImageFrames, GfxError> {
        let frames = self.0.decode(bytes)?;
        if frames.len() < 2 {
            return Ok(frames);
        }
        let rules = (0..frames.len() as u32).map(|index| frames.rule(index).expect("a rule for each frame")).collect();
        ImageFrames::new(frames.frames().to_vec(), frames.durations_ms().to_vec(), frames.loop_count())
            .with_decoder(rules, Box::new(CountingFrames(frames)))
    }

    fn decode_header(&self, bytes: &[u8]) -> Result<(u32, u32, u32), GfxError> {
        self.0.decode_header(bytes)
    }

    fn encode_png(&self, image: &dyn GfxImage) -> Result<Vec<u8>, GfxError> {
        self.0.encode_png(image)
    }
}

/// Serves `tests/assets/package`.
extern "C" fn package_loader(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let Some(path) = uno_imaging::request_path(request_id) else {
        return;
    };
    let result = match std::fs::read(support::repo_root().join("tests/assets/package").join(path.as_str())) {
        Ok(bytes) => Ok(Arc::from(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    };
    complete_load(request_id, result);
}

/// Installs the package loader and the counting decoder on this thread.
fn install_host() -> SkiaDrawingFactory {
    let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    install_image_decoder(Box::new(CountingDecoder(factory.create_image_decoder())));
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), package_loader));
    set_display_scale(1.0);
    factory
}

fn decodes() -> usize {
    DECODES.with(Cell::get)
}

/// A window whose content is an `Image` of `uri` with `Stretch` None, loaded at host time 0.
fn window_with(uri: &str, decode_width: Option<i32>) -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(SizeF { width: SIZE as f32, height: SIZE as f32 }, 1.0);
    let source = BitmapImage::create();
    if let Some(width) = decode_width {
        source.set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), Value::I32(width)).expect("DecodePixelWidth");
    }
    BitmapImage::set_uri_source_from_string(&source, Some(uri));
    let image = Image::create();
    image.set_value(PropertyIndex(PROP_IMAGE_STRETCH), Value::Enum(0)).expect("Stretch");
    image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source)).expect("Source");
    root.set_content(&image);
    root.layout().expect("layout");
    for _ in 0..256 {
        if !root.has_posted_work() {
            break;
        }
        root.pump();
        root.layout().expect("layout");
    }
    (root, image)
}

/// The pixels of the window.
fn render(root: &support::TestRoot, factory: &SkiaDrawingFactory) -> Vec<u8> {
    let snapshot = composition_target::frame(&root.content_root(), factory, 0).expect("frame");
    let mut target = factory.create_software_target(SIZE, SIZE).expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

/// The pixels of a window with `picture` at the place of `image`.
fn render_picture(picture: &dyn GfxImage, image: &DependencyObject, factory: &SkiaDrawingFactory) -> Vec<u8> {
    let offset = UIElement::layout_offset(image);
    let full = RectF { x: 0.0, y: 0.0, width: picture.width() as f32, height: picture.height() as f32 };
    let mut target = factory.create_software_target(SIZE, SIZE).expect("software target");
    let session = target.session();
    session.translate(offset.x, offset.y);
    session.draw_image(picture, full, full, ImageSampling::Linear, 1.0);
    target.read_pixels()
}

/// Each frame of animated.gif, and the first three after the loop, is drawn as the list of all
/// frames has it, and each frame change costs one decode, also at the loop.
#[test]
fn an_animated_gif_plays_one_frame_at_a_time() {
    let factory = install_host();
    let (root, image) = window_with(ANIMATED_GIF, None);
    let frames = Image::frames(&image).expect("animated frames");
    let durations = AnimatedFrames::from_image_frames(&frames).durations_ns().to_vec();
    assert_eq!(durations.len(), 33);
    assert_eq!(decodes(), 1, "the image starts with frame 0");
    let mut now = 0;
    let mut before = Vec::new();
    for step in 0..33 + 3 {
        let index = step % 33;
        let count = decodes();
        if step > 0 {
            root.pump_at(now - 1);
            assert_eq!(decodes(), count, "nothing is decoded before frame {step} is due");
            root.pump_at(now);
            assert_eq!(decodes(), count + 1, "one decode for the change to frame {step}");
            root.pump_at(now);
            assert_eq!(decodes(), count + 1, "a tick without a frame change decodes nothing");
        }
        assert_eq!(Image::frame_index(&image), index);
        let drawn = render(&root, &factory);
        assert!(
            drawn == render_picture(frames.frames()[index].as_ref(), &image, &factory),
            "frame {step} is drawn with other pixels than the list has"
        );
        assert!(drawn != before, "frame {step} differs from the one before");
        before = drawn;
        now += durations[index];
    }
}

/// With `DecodePixelWidth` the size is the scaled one, each frame that is drawn is the one of a fresh
/// player with the same target size, and each frame change costs one decode.
#[test]
fn a_scaled_animated_gif_plays_one_frame_at_a_time() {
    let factory = install_host();
    let bytes = std::fs::read(support::repo_root().join("tests/assets/package/Assets/Formats/animated.gif")).expect("GIF");
    let expected = factory.create_image_decoder().decode(&bytes).expect("animated.gif decodes");
    let durations = AnimatedFrames::from_image_frames(&expected).durations_ns().to_vec();

    let (root, image) = window_with(ANIMATED_GIF, Some(60));
    assert_eq!(UIElement::render_size(&image), SizeF { width: 60.0, height: 60.0 });
    assert_eq!(Image::current_surface(&image).expect("a surface").size(), (60, 60));
    let mut now = 0;
    for step in 0..33 + 3 {
        let index = step % 33;
        if step > 0 {
            let count = decodes();
            root.pump_at(now);
            assert_eq!(decodes(), count + 1, "one decode for the change to frame {step}");
        }
        assert_eq!(Image::frame_index(&image), index);
        let picture = WicAnimatedGifDecoder::new(Some((60, 60)))
            .decode_frame(&expected, index as u32)
            .expect("the frame of a fresh player");
        assert!(
            render(&root, &factory) == render_picture(picture.as_ref(), &image, &factory),
            "frame {step} is drawn with other pixels than a fresh player gives"
        );
        now += durations[index];
    }
}

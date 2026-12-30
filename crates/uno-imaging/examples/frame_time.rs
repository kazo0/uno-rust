//! Measures what one frame of an animated image costs on the UI thread (phase 12.1, D-01): the time
//! of the player that `Image` uses, for two files of 1920 x 1080, without and with scaling.
//!
//! `cargo run --release -p uno-imaging --example frame_time`, with nothing else running.
//!
//! It also writes the two files to `target/animated-bench`, for `animated_image` of uno-host-win32 and
//! for the browser: `worst.gif`, random pixels that do not compress, and `photo.webp`, lossy pictures
//! of a photo. The GIF is the same one each time.

#[path = "../tests/support/animated_files.rs"]
mod animated_files;

use std::path::Path;
use std::time::Instant;

use animated_files::{DISPOSE_NONE, GifFrame, Random, WebpFrame};
use uno_gfx::{DrawingFactory, GfxError, ImageEncoderDecoder, ImageFrames, ImageSampling, RectF};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::WicAnimatedGifDecoder;
use uno_skia_sys as sys;

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const FRAMES: u32 = 10;
const FRAME_MS: u32 = 20;
/// Frames that are played before the measurement, and those that count.
const WARM_UP: u32 = 10;
const MEASURED: u32 = 100;
/// One frame at 60 Hz.
const LIMIT_MS: f64 = 16.7;

const PHOTO: &[u8] = include_bytes!("../../../tests/assets/images/uno-overalls.jpg");

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Random pixels. Colour 0 is transparent after the first frame, so each frame needs the one before.
fn worst_gif() -> Vec<u8> {
    let mut random = Random::new(1);
    let frames: Vec<GifFrame> = (0..FRAMES)
        .map(|index| GifFrame {
            rect: [0, 0, WIDTH as u16, HEIGHT as u16],
            disposal: DISPOSE_NONE,
            delay: (FRAME_MS / 10) as u16,
            transparent: (index > 0).then_some(0),
            pixels: (0..WIDTH * HEIGHT).map(|_| random.below(128) as u8).collect(),
        })
        .collect();
    animated_files::gif(WIDTH as u16, HEIGHT as u16, &frames)
}

/// The photo over the whole picture, a little further to the left in each frame.
fn photo_webp(factory: &SkiaDrawingFactory, decoder: &dyn ImageEncoderDecoder) -> Result<Vec<u8>> {
    let photo = decoder.decode(PHOTO)?.first_picture()?;
    let from = RectF { x: 0.0, y: 0.0, width: photo.width() as f32, height: photo.height() as f32 };
    let skia = sys::load(sys::locate_library()?)?;
    let mut target = factory.create_software_target(WIDTH, HEIGHT)?;
    let mut pictures = Vec::new();
    for index in 0..FRAMES {
        let to = RectF {
            x: -8.0 * index as f32,
            y: 0.0,
            width: (WIDTH + 8 * FRAMES) as f32,
            height: HEIGHT as f32,
        };
        target.session().draw_image(photo.as_ref(), from, to, ImageSampling::Linear, 1.0);
        pictures.push(lossy(&skia, &target.read_pixels()).ok_or("the WebP encoder refuses the photo")?);
    }
    let frame = |_| WebpFrame {
        rect: [0, 0, WIDTH, HEIGHT],
        duration_ms: FRAME_MS,
        blend: false,
        dispose: false,
        argb: 0,
    };
    Ok(animated_files::webp_of_pictures(WIDTH, HEIGHT, &(0..FRAMES).map(frame).collect::<Vec<_>>(), &pictures))
}

/// The `VP8 ` chunk of an opaque RGBA picture of the full size.
fn lossy(skia: &sys::SkiaSharp, rgba: &[u8]) -> Option<Vec<u8>> {
    let info = sys::sk_imageinfo_t {
        colorspace: std::ptr::null_mut(),
        width: WIDTH as i32,
        height: HEIGHT as i32,
        colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
        alphaType: sys::sk_alphatype_t_OPAQUE_SK_ALPHATYPE,
    };
    let row_bytes = WIDTH as usize * 4;
    assert_eq!(rgba.len(), row_bytes * HEIGHT as usize);
    let options = sys::sk_webpencoder_options_t {
        fCompression: sys::sk_webpencoder_compression_t_LOSSY_SK_WEBPENCODER_COMPTRESSION,
        // High, because the photo is stretched from 800 x 600 and has little detail at this size.
        fQuality: 95.0,
    };
    // SAFETY: rgba has the size of info and lives longer than the pixmap that points to it. The data
    // is copied before it is released, and each object is released once.
    let file = unsafe {
        let pixmap = skia.sk_pixmap_new_with_params(&info, rgba.as_ptr().cast(), row_bytes);
        let stream = skia.sk_dynamicmemorywstream_new();
        let encoded = skia.sk_webpencoder_encode(stream.cast(), pixmap, &options);
        let data = skia.sk_dynamicmemorywstream_detach_as_data(stream);
        let bytes = encoded.then(|| {
            std::slice::from_raw_parts(skia.sk_data_get_bytes(data), skia.sk_data_get_size(data)).to_vec()
        });
        skia.sk_data_unref(data);
        skia.sk_dynamicmemorywstream_destroy(stream);
        skia.sk_pixmap_destructor(pixmap);
        bytes
    }?;
    // "RIFF", the size, "WEBP", then the one chunk of a picture without alpha.
    let picture = file.get(12..)?;
    picture.starts_with(b"VP8 ").then(|| picture.to_vec())
}

/// The median and the highest time of one frame in ms.
fn frame_times(frames: &ImageFrames, target: Option<(u32, u32)>) -> std::result::Result<(f64, f64), GfxError> {
    let mut player = WicAnimatedGifDecoder::new(target);
    let mut times = Vec::new();
    for step in 0..WARM_UP + MEASURED {
        let start = Instant::now();
        let picture = player.decode_frame(frames, step % FRAMES)?;
        let time = start.elapsed();
        std::hint::black_box(picture);
        if step >= WARM_UP {
            times.push(time.as_secs_f64() * 1_000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    Ok((times[times.len() / 2], times[times.len() - 1]))
}

fn main() -> Result<()> {
    if cfg!(debug_assertions) {
        println!("A DEBUG BUILD: these times say nothing. Use `cargo run --release`.");
    } else {
        println!("release build");
    }
    let factory = SkiaDrawingFactory::load_default()?;
    let decoder = factory.create_image_decoder();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/animated-bench");
    std::fs::create_dir_all(&folder)?;
    let files = [("worst.gif", worst_gif()), ("photo.webp", photo_webp(&factory, decoder.as_ref())?)];
    let mut opened = Vec::new();
    for (name, bytes) in &files {
        std::fs::write(folder.join(name), bytes)?;
        let frames = decoder.decode(bytes)?;
        if (decoder.decode_header(bytes)?, frames.len()) != ((WIDTH, HEIGHT, FRAMES), FRAMES as usize) {
            return Err(format!("{name} is not the file that was to be made").into());
        }
        opened.push((name, frames));
    }
    // Without this the copy of the picture below is not in the time.
    let needs_the_one_before =
        |index| opened[0].1.rule(index).is_some_and(|rule| rule.required == index.checked_sub(1) && !rule.restore_previous);
    if !(0..FRAMES).all(needs_the_one_before) {
        return Err("a frame of worst.gif does not need the one before".into());
    }

    println!("{MEASURED} frames of {WIDTH} x {HEIGHT} after {WARM_UP}; the limit is {LIMIT_MS} ms for the median\n");
    println!("| File | Shown at | Median ms | Highest ms | Limit |");
    println!("|---|---|---|---|---|");
    for (name, frames) in &opened {
        for target in [None, Some((960, 540)), Some((1280, 720))] {
            let (median, highest) = frame_times(frames, target)?;
            let (width, height) = target.unwrap_or((WIDTH, HEIGHT));
            let verdict = if median > LIMIT_MS { "OVER" } else { "UNDER" };
            println!("| {name} | {width} x {height} | {median:.1} | {highest:.1} | {verdict} |");
        }
    }
    Ok(())
}

//! The player of animated images gives the pixels that the loop over all frames gave (phase 12.1,
//! D-06), with one decode for each frame change and at most two pictures (D-02, D-10).

#[path = "support/all_frames.rs"]
mod all_frames;
#[path = "support/animated_files.rs"]
mod animated_files;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Weak};

use all_frames::AllFrames;
use animated_files::Random;
use uno_gfx::{DrawingFactory, FrameDecoder, FrameRule, GfxError, Image, ImageFrames};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::WicAnimatedGifDecoder;

const ANIMATED_GIF: &[u8] = include_bytes!("../../../tests/assets/package/Assets/Formats/animated.gif");
const ANIMATED_WEBP: &[u8] = include_bytes!("../../../tests/assets/package/Assets/Formats/animated.webp");

/// What the player asked the decoder for.
#[derive(Default)]
struct Log {
    decodes: Cell<usize>,
    pictures: RefCell<Vec<Weak<dyn Image>>>,
}

/// Passes each call on to the frames of the Skia decoder and logs those that gave a picture.
struct CountingFrames {
    frames: ImageFrames,
    log: Rc<Log>,
}

impl FrameDecoder for CountingFrames {
    fn decode_frame(&self, index: u32, base: Option<(u32, &dyn Image)>) -> Result<Arc<dyn Image>, GfxError> {
        let picture = self.frames.decode_frame(index, base)?;
        self.log.decodes.set(self.log.decodes.get() + 1);
        self.log.pictures.borrow_mut().push(Arc::downgrade(&picture));
        Ok(picture)
    }
}

/// How many of the pictures still live. The dead ones are forgotten.
fn living(pictures: &mut Vec<Weak<dyn Image>>) -> usize {
    pictures.retain(|picture| picture.strong_count() > 0);
    pictures.len()
}

/// An opened file and the pictures that its frames must have.
struct File {
    name: String,
    frames: ImageFrames,
    log: Rc<Log>,
    reference: AllFrames,
}

/// Opens files with the Skia decoder and with the reference.
struct Opener {
    factory: SkiaDrawingFactory,
    skia: uno_skia_sys::SkiaSharp,
}

impl Opener {
    fn new() -> Self {
        Self {
            factory: SkiaDrawingFactory::load_default().expect("libSkiaSharp loads"),
            skia: all_frames::load_skia(),
        }
    }

    /// Opens `bytes` with the frames that the reference has.
    fn open(&self, name: String, bytes: &[u8]) -> File {
        let frames = self.factory.create_image_decoder().decode(bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
        let reference = all_frames::all_frames(&self.skia, bytes).unwrap_or_else(|| panic!("{name}: no reference"));
        assert!(frames.len() > 1, "{name} is animated");
        assert_eq!(frames.durations_ms(), reference.durations_ms, "{name}: the durations");
        assert_eq!(frames.len(), reference.frames.len(), "{name}: the number of frames");
        let first = frames.take_first_picture().unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!((first.width(), first.height()), (reference.width, reference.height), "{name}");
        assert!(first.read_pixels() == reference.frames[0], "{name}: the picture of the load");

        let log = Rc::new(Log::default());
        let rules: Vec<FrameRule> = (0..frames.len() as u32).filter_map(|index| frames.rule(index)).collect();
        let (durations, loop_count) = (frames.durations_ms().to_vec(), frames.loop_count());
        let counting = CountingFrames { frames, log: Rc::clone(&log) };
        let frames = ImageFrames::animated(first, durations, loop_count, rules, Box::new(counting))
            .expect("the rules of the file");
        File { name, frames, log, reference }
    }
}

/// Shows all frames of `file` three times in order, then jumps 300 times. Each picture must be the
/// one of the reference, scaled to `target`.
fn play(file: &File, target: Option<(u32, u32)>) {
    let (name, reference) = (&file.name, &file.reference);
    let scaled: Option<Vec<Vec<u8>>> = target.map(|(width, height)| {
        let scale = |frame: &Vec<u8>| all_frames::scale_image(frame, reference.width, reference.height, width, height);
        reference.frames.iter().map(scale).collect()
    });
    let expected = scaled.as_ref().unwrap_or(&reference.frames);
    let size = target.unwrap_or((reference.width, reference.height));

    // Somebody else took the picture of the load, so each frame that is shown has to be decoded.
    drop(file.frames.take_first_picture());
    let count = expected.len();
    let mut random = Random::new(12);
    let in_order = (0..3 * count).map(|step| step % count);
    let jumps = (0..300).map(|_| random.below(count as u32) as usize);

    let mut player = WicAnimatedGifDecoder::new(target);
    let mut copies: Vec<Weak<dyn Image>> = Vec::new();
    let mut before = count - 1;
    for (step, index) in in_order.chain(jumps).enumerate() {
        let decodes = file.log.decodes.get();
        let picture = player
            .decode_frame(&file.frames, index as u32)
            .unwrap_or_else(|error| panic!("{name}, step {step}: frame {index} after {before}: {error}"));
        let decodes = file.log.decodes.get() - decodes;
        assert_eq!((picture.width(), picture.height()), size, "{name}");
        assert!(
            picture.read_pixels() == expected[index],
            "{name}, step {step}: frame {index} after {before} has other pixels, target {target:?}"
        );
        if target.is_some() && !copies.iter().any(|copy| std::ptr::addr_eq(copy.as_ptr(), Arc::as_ptr(&picture))) {
            copies.push(Arc::downgrade(&picture));
        }
        drop(picture);

        let missed = (index + count - before) % count;
        if step < 3 * count {
            assert_eq!(decodes, 1, "{name}, step {step}: decodes for frame {index} after {before}");
        } else {
            assert!(decodes <= missed, "{name}, step {step}: {decodes} decodes for frame {index} after {before}");
        }
        assert!(living(&mut file.log.pictures.borrow_mut()) <= 2, "{name}, step {step}: a current and a saved picture");
        assert!(living(&mut copies) <= 1, "{name}, step {step}: one scaled copy");
        before = index;
    }
}

/// Plays `file` as it is, smaller and larger.
fn play_scaled_too(file: &File) {
    let (width, height) = (file.reference.width, file.reference.height);
    for target in [None, Some((width / 2, height / 3)), Some((width + 5, height + 3))] {
        play(file, target);
    }
}

#[test]
fn animated_gif_has_the_same_pixels() {
    play_scaled_too(&Opener::new().open("animated.gif".into(), ANIMATED_GIF));
}

#[test]
fn animated_webp_has_the_same_pixels() {
    play_scaled_too(&Opener::new().open("animated.webp".into(), ANIMATED_WEBP));
}

#[test]
fn each_disposal_has_the_same_pixels() {
    let opener = Opener::new();
    for disposal in 0..4 {
        let file = opener.open(format!("GIF with disposal {disposal}"), &animated_files::gif_with_disposal(disposal));
        assert!(file.frames.rule(1).is_some_and(|rule| rule.required == Some(0)), "disposal {disposal}");
        play_scaled_too(&file);
    }
}

/// Here a lost saved picture costs decodes: after a row of "restore previous" frames the next one is
/// drawn onto the picture from before the row.
#[test]
fn rows_of_restore_previous_frames_have_the_same_pixels() {
    let file = Opener::new().open("restore previous".into(), &animated_files::gif_with_rows_of_restore_previous());
    let required: Vec<Option<u32>> =
        (0..12).map(|index| file.frames.rule(index).and_then(|rule| rule.required)).collect();
    let (two, six, nine) = (Some(2), Some(6), Some(9));
    assert_eq!(required, [None, None, None, two, two, two, two, six, six, six, nine, nine]);
    for index in 0..12 {
        let restore = animated_files::RESTORE_PREVIOUS_FRAMES.contains(&index);
        assert_eq!(file.frames.rule(index).map(|rule| rule.restore_previous), Some(restore), "frame {index}");
    }
    play_scaled_too(&file);
}

#[test]
fn a_webp_with_an_older_base_has_the_same_pixels() {
    let file = Opener::new().open("WebP".into(), &animated_files::webp_with_an_older_base());
    let required: Vec<Option<u32>> = (0..5).map(|index| file.frames.rule(index).and_then(|rule| rule.required)).collect();
    assert_eq!(required, [None, Some(0), Some(0), Some(2), Some(3)]);
    play_scaled_too(&file);
}

fn play_random_gifs(seeds: std::ops::Range<u64>) {
    let opener = Opener::new();
    for seed in seeds {
        play_scaled_too(&opener.open(format!("random GIF {seed}"), &animated_files::random_gif(seed)));
    }
}

// The 200 random GIFs are four tests, so that they run at the same time.
#[test]
fn random_gifs_have_the_same_pixels_1() {
    play_random_gifs(0..50);
}

#[test]
fn random_gifs_have_the_same_pixels_2() {
    play_random_gifs(50..100);
}

#[test]
fn random_gifs_have_the_same_pixels_3() {
    play_random_gifs(100..150);
}

#[test]
fn random_gifs_have_the_same_pixels_4() {
    play_random_gifs(150..200);
}

#[test]
fn random_webps_have_the_same_pixels() {
    let opener = Opener::new();
    for seed in 0..50 {
        play_scaled_too(&opener.open(format!("random WebP {seed}"), &animated_files::random_webp(seed)));
    }
}

/// A file that ends inside its last frame: the frames before it are as in the whole file.
#[test]
fn a_file_that_ends_inside_its_last_frame_plays_the_others() {
    let opener = Opener::new();
    for (name, bytes, cut) in [
        ("GIF", animated_files::gif_with_disposal(animated_files::DISPOSE_NONE), 40),
        ("restore previous", animated_files::gif_with_rows_of_restore_previous(), 100),
        ("WebP", animated_files::webp_with_an_older_base(), 6),
    ] {
        let whole = opener.open(name.into(), &bytes);
        let file = opener.open(format!("cut {name}"), &bytes[..bytes.len() - cut]);
        let last = whole.reference.frames.len() - 1;
        assert!(file.frames.len() >= last, "{name}: {} frames", file.frames.len());
        let mut player = WicAnimatedGifDecoder::new(None);
        for step in 0..3 * file.frames.len() {
            let index = step % file.frames.len();
            let picture = player.decode_frame(&file.frames, index as u32);
            if index < last {
                let picture = picture.unwrap_or_else(|error| panic!("{name}, step {step}: {error}"));
                assert!(picture.read_pixels() == whole.reference.frames[index], "{name}: frame {index}");
            }
        }
    }
}

/// The third frame covers the second one, so Skia asks for the first one below it, and the file ends
/// inside it. In order, the part that is missing shows the picture before, which is not the frame Skia
/// asks for. After a jump the player has only that one (tracking/deviations/12.1-03-damaged-frame.md).
#[test]
fn the_missing_part_of_a_damaged_frame_shows_the_picture_before() {
    let frame = |rect: [u16; 4], color| animated_files::GifFrame {
        rect,
        disposal: animated_files::DISPOSE_NONE,
        delay: 4,
        transparent: None,
        pixels: vec![color; usize::from(rect[2]) * usize::from(rect[3])],
    };
    let whole = [frame([0, 0, 40, 40], 10), frame([10, 10, 10, 10], 20), frame([5, 5, 30, 30], 30)];
    let bytes = animated_files::gif(40, 40, &whole);
    let file = Opener::new().open("damaged".into(), &bytes[..bytes.len() - 600]);
    assert_eq!(file.frames.rule(2).and_then(|rule| rule.required), Some(0));

    // Inside the second frame, in the lower part of the third.
    let at = (18 * 40 + 15) * 4;
    let pixel = |pixels: &[u8]| pixels[at..at + 4].to_vec();
    let [first, second, asked_for] = [0, 1, 2].map(|index| pixel(&file.reference.frames[index]));
    assert_ne!(first, second);
    assert_eq!(asked_for, first, "the loop over all frames");

    let shown = |player: &mut WicAnimatedGifDecoder, index| {
        pixel(&player.decode_frame(&file.frames, index).expect("a frame").read_pixels())
    };
    let mut player = WicAnimatedGifDecoder::new(None);
    assert_eq!([0, 1, 2].map(|index| shown(&mut player, index)), [first.clone(), second.clone(), second]);
    assert_eq!(shown(&mut WicAnimatedGifDecoder::new(None), 2), first, "after a jump");
}

/// A picture made of random bytes.
struct Noise {
    size: (u32, u32),
    pixels: Vec<u8>,
}

impl Image for Noise {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn width(&self) -> u32 {
        self.size.0
    }

    fn height(&self) -> u32 {
        self.size.1
    }

    fn copy_pixels(&self, destination: &mut [u8]) {
        destination.copy_from_slice(&self.pixels);
    }
}

/// The player scales as before, byte for byte: down, up, and to sizes that are far from the ratio of
/// the picture.
#[test]
fn scaling_has_the_same_pixels() {
    struct NoFrames;
    impl FrameDecoder for NoFrames {
        fn decode_frame(&self, _: u32, _: Option<(u32, &dyn Image)>) -> Result<Arc<dyn Image>, GfxError> {
            Err(GfxError::Decode)
        }
    }
    let mut random = Random::new(3);
    for case in 0..=300 {
        let mut size = |most| (1 + random.below(most), 1 + random.below(most));
        let (from, to) = match case % 10 {
            // Wider than the strips that the picture is scaled in.
            _ if case == 300 => ((64, 5), (5_000, 7)),
            0 => ((1, size(64).0), (size(96).0, 1)),
            1 => ((size(64).0, 1), (1, size(96).0)),
            // To half the size, where many values lie in the middle between two whole numbers.
            2 => {
                let (width, height) = size(32);
                ((2 * width, 2 * height), (width, height))
            }
            _ => (size(64), size(96)),
        };
        let pixels: Vec<u8> = (0..from.0 * from.1 * 4).map(|_| random.below(256) as u8).collect();
        let expected = all_frames::scale_image(&pixels, from.0, from.1, to.0, to.1);
        let rule = FrameRule { required: None, restore_previous: false };
        let first = Arc::new(Noise { size: from, pixels });
        let frames =
            ImageFrames::animated(first, vec![100; 2], None, vec![rule; 2], Box::new(NoFrames)).expect("the rules");
        let picture = WicAnimatedGifDecoder::new(Some(to)).decode_frame(&frames, 0).expect("the first frame");
        assert_eq!((picture.width(), picture.height()), to);
        assert!(picture.read_pixels() == expected, "case {case}: {from:?} to {to:?} has other pixels");
    }
}

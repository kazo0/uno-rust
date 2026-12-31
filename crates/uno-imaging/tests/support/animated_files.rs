//! Animated GIF and WebP files made in memory, without a compressor. Only `std`: test files of other
//! crates include this one with `#[path]`.
#![allow(dead_code)]

/// Xorshift: the same numbers for the same seed on every system.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// A number from 0 to `end` - 1.
    pub fn below(&mut self, end: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) % u64::from(end)) as u32
    }
}

pub const DISPOSE_NONE: u8 = 1;
pub const DISPOSE_BACKGROUND: u8 = 2;
pub const DISPOSE_PREVIOUS: u8 = 3;

/// One frame of a GIF.
pub struct GifFrame {
    /// x, y, width, height.
    pub rect: [u16; 4],
    /// 0 to 3.
    pub disposal: u8,
    /// In 1/100 s.
    pub delay: u16,
    pub transparent: Option<u8>,
    /// A colour index below 128 for each pixel.
    pub pixels: Vec<u8>,
}

/// A GIF89a that repeats for ever, with one table of 128 colours.
pub fn gif(width: u16, height: u16, frames: &[GifFrame]) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&[0xF6, 0, 0]); // a global table of 2^(6 + 1) colours
    for color in 0..128u8 {
        out.extend_from_slice(&[color * 2, 255 - color, color.wrapping_mul(37)]);
    }
    out.extend_from_slice(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");
    for frame in frames {
        assert_eq!(frame.pixels.len(), usize::from(frame.rect[2]) * usize::from(frame.rect[3]));
        out.extend_from_slice(&[0x21, 0xF9, 4, frame.disposal << 2 | u8::from(frame.transparent.is_some())]);
        out.extend_from_slice(&frame.delay.to_le_bytes());
        out.extend_from_slice(&[frame.transparent.unwrap_or(0), 0, 0x2C]);
        for value in frame.rect {
            out.extend_from_slice(&value.to_le_bytes());
        }
        // LZW whose codes stay 8 bits wide: a clear code comes before the table has 256 entries. So
        // each code is one byte, and a colour index is its own code.
        out.extend_from_slice(&[0, 7]);
        let mut codes = Vec::new();
        for pixels in frame.pixels.chunks(100) {
            codes.push(128);
            codes.extend_from_slice(pixels);
        }
        codes.push(129);
        for block in codes.chunks(255) {
            out.push(block.len() as u8);
            out.extend_from_slice(block);
        }
        out.push(0);
    }
    out.push(0x3B);
    out
}

/// One frame of a WebP, in one colour.
pub struct WebpFrame {
    /// x and y (even), width, height.
    pub rect: [u32; 4],
    pub duration_ms: u32,
    /// Blend with the picture below, or replace it.
    pub blend: bool,
    /// Clear the rectangle after the frame was shown.
    pub dispose: bool,
    /// Not premultiplied.
    pub argb: u32,
}

/// An animated WebP that repeats for ever.
pub fn webp(width: u32, height: u32, frames: &[WebpFrame]) -> Vec<u8> {
    let picture = |frame: &WebpFrame| {
        let mut picture = Vec::new();
        chunk(&mut picture, b"VP8L", &lossless(frame.rect[2], frame.rect[3], frame.argb));
        picture
    };
    webp_of_pictures(width, height, frames, &frames.iter().map(picture).collect::<Vec<_>>())
}

/// The same with a picture for each frame, a `VP8 ` or `VP8L` chunk, in place of its colour.
pub fn webp_of_pictures(width: u32, height: u32, frames: &[WebpFrame], pictures: &[Vec<u8>]) -> Vec<u8> {
    assert_eq!(frames.len(), pictures.len());
    let u24 = |out: &mut Vec<u8>, value: u32| out.extend_from_slice(&value.to_le_bytes()[..3]);
    let mut body = b"WEBP".to_vec();
    let mut header = vec![0x12, 0, 0, 0]; // animation and alpha
    u24(&mut header, width - 1);
    u24(&mut header, height - 1);
    chunk(&mut body, b"VP8X", &header);
    chunk(&mut body, b"ANIM", &[0; 6]);
    for (frame, picture) in frames.iter().zip(pictures) {
        let [x, y, width, height] = frame.rect;
        assert!(x % 2 == 0 && y % 2 == 0, "the file has half the offset");
        let mut data = Vec::new();
        for value in [x / 2, y / 2, width - 1, height - 1, frame.duration_ms] {
            u24(&mut data, value);
        }
        data.push(u8::from(!frame.blend) << 1 | u8::from(frame.dispose));
        data.extend_from_slice(picture);
        chunk(&mut body, b"ANMF", &data);
    }
    let mut out = Vec::new();
    chunk(&mut out, b"RIFF", &body);
    out
}

fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(name);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

/// A lossless picture of one colour. Each prefix code has one symbol, so a pixel takes no bits.
fn lossless(width: u32, height: u32, argb: u32) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::new();
    let mut put = |value: u32, count: u32| bits.extend((0..count).map(|bit| value >> bit & 1 == 1));
    put(0x2F, 8);
    put(width - 1, 14);
    put(height - 1, 14);
    put(1, 1); // alpha is used
    put(0, 3); // version
    put(0, 3); // no transform, no colour cache, no meta codes
    let [blue, green, red, alpha] = argb.to_le_bytes();
    for symbol in [green, red, blue, alpha] {
        put(0b101, 3); // a simple code with one symbol of 8 bits
        put(u32::from(symbol), 8);
    }
    put(0b0001, 4); // distance: a simple code with the symbol 0 of 1 bit
    bits.chunks(8)
        .map(|byte| byte.iter().rev().fold(0, |value, &bit| value << 1 | u8::from(bit)))
        .collect()
}

/// Random colours, about every fourth pixel in colour 0, which the frames use as the transparent one.
fn noise(random: &mut Random, rect: [u16; 4]) -> Vec<u8> {
    (0..usize::from(rect[2]) * usize::from(rect[3]))
        .map(|_| random.below(170).saturating_sub(42) as u8)
        .collect()
}

fn gif_frame(random: &mut Random, rect: [u16; 4], disposal: u8, transparent: bool) -> GifFrame {
    GifFrame {
        rect,
        disposal,
        delay: random.below(20) as u16,
        transparent: transparent.then_some(0),
        pixels: noise(random, rect),
    }
}

/// 24 x 20: a full frame that stays, then small ones that all have the same disposal, half of them
/// with transparent pixels.
pub fn gif_with_disposal(disposal: u8) -> Vec<u8> {
    let mut random = Random::new(u64::from(disposal));
    let rects = [[0, 0, 24, 20], [2, 3, 10, 9], [8, 6, 12, 10], [0, 0, 5, 20], [6, 5, 9, 9], [15, 0, 9, 8]];
    let frames: Vec<GifFrame> = rects
        .into_iter()
        .enumerate()
        .map(|(index, rect)| {
            let disposal = if index == 0 { DISPOSE_NONE } else { disposal };
            gif_frame(&mut random, rect, disposal, index % 2 == 0)
        })
        .collect();
    gif(24, 20, &frames)
}

/// The frames of [`gif_with_rows_of_restore_previous`] that are "restore previous".
pub const RESTORE_PREVIOUS_FRAMES: [u32; 8] = [0, 1, 3, 4, 5, 7, 8, 10];

/// 26 x 22, 12 frames: rows of "restore previous" frames, one of them at the start. After each row
/// comes a small frame that is drawn onto the picture from before the row.
pub fn gif_with_rows_of_restore_previous() -> Vec<u8> {
    let mut random = Random::new(77);
    let frames: Vec<GifFrame> = (0..12u16)
        .map(|index| {
            let restore = RESTORE_PREVIOUS_FRAMES.contains(&u32::from(index));
            let disposal = if restore { DISPOSE_PREVIOUS } else { DISPOSE_NONE };
            gif_frame(&mut random, [index, index / 2, 14, 15], disposal, index % 3 != 0)
        })
        .collect();
    gif(26, 22, &frames)
}

/// 20 x 16, 5 frames: a full one, a small one, one that covers the small one without blending and so
/// is drawn onto frame 0, a half transparent one that is cleared afterwards, and a last one.
pub fn webp_with_an_older_base() -> Vec<u8> {
    let frame = |rect, blend, dispose, argb| WebpFrame {
        rect,
        duration_ms: 40,
        blend,
        dispose,
        argb,
    };
    webp(
        20,
        16,
        &[
            frame([0, 0, 20, 16], false, false, 0xFF20_60C0),
            frame([4, 4, 5, 6], true, false, 0xFFE0_2010),
            frame([2, 2, 9, 10], false, false, 0xFF10_D040),
            frame([6, 0, 12, 11], true, true, 0x80FF_F000),
            frame([0, 8, 7, 7], true, false, 0xFF80_00FF),
        ],
    )
}

/// A rectangle in a picture of `width` x `height`; each fifth one is the whole picture.
fn random_rect(random: &mut Random, width: u32, height: u32) -> [u32; 4] {
    if random.below(5) == 0 {
        return [0, 0, width, height];
    }
    let (x, y) = (random.below(width / 2) * 2, random.below(height / 2) * 2);
    [x, y, 1 + random.below(width - x), 1 + random.below(height - y)]
}

/// 16 to 48 pixels wide and high, 2 to 12 frames, all disposals.
pub fn random_gif(seed: u64) -> Vec<u8> {
    let mut random = Random::new(seed);
    let (width, height) = (16 + random.below(33), 16 + random.below(33));
    let frames: Vec<GifFrame> = (0..2 + random.below(11))
        .map(|_| {
            let rect = random_rect(&mut random, width, height).map(|value| value as u16);
            let (disposal, transparent) = (random.below(4) as u8, random.below(2) == 0);
            gif_frame(&mut random, rect, disposal, transparent)
        })
        .collect();
    gif(width as u16, height as u16, &frames)
}

/// 16 to 48 pixels wide and high, 2 to 12 frames, opaque and half transparent.
pub fn random_webp(seed: u64) -> Vec<u8> {
    let mut random = Random::new(seed);
    let (width, height) = (16 + random.below(33), 16 + random.below(33));
    let frames: Vec<WebpFrame> = (0..2 + random.below(11))
        .map(|_| {
            let alpha = [0xFF00_0000, 0x8000_0000][random.below(2) as usize];
            WebpFrame {
                rect: random_rect(&mut random, width, height),
                duration_ms: random.below(200),
                blend: random.below(2) == 0,
                dispose: random.below(3) == 0,
                argb: alpha | random.below(0x100_0000),
            }
        })
        .collect();
    webp(width, height, &frames)
}

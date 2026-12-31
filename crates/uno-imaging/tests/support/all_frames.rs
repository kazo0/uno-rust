//! The reference for the pixels of an animated image (phase 12.1, D-06): the loop that composed all
//! frames at load, as it stood in uno-gfx-skia's `skia_image_decoder.rs` at be953e5f, and the scaler
//! of uno-imaging's `bitmap_image.rs` at the same commit.
//!
//! This is a copy that stays as it is. It must not be repaired, made faster or brought in line with
//! the decoder: what it gives is what an animated image has to look like.
#![allow(dead_code)]

use uno_skia_sys as sys;

/// Every frame of an animated image, BGRA8888 premultiplied and tightly packed.
pub struct AllFrames {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<Vec<u8>>,
    pub durations_ms: Vec<u32>,
}

/// Loads libSkiaSharp for [`all_frames`].
pub fn load_skia() -> sys::SkiaSharp {
    let path = sys::locate_library().expect("libSkiaSharp must be fetchable");
    sys::load(&path).expect("libSkiaSharp loads")
}

/// Decodes every frame; `None` where the loop gave `GfxError::Decode`.
pub fn all_frames(sk: &sys::SkiaSharp, bytes: &[u8]) -> Option<AllFrames> {
    // SAFETY: bytes is live for the call that copies it; the codec has its own reference to the data.
    let codec = unsafe {
        let data = sk.sk_data_new_with_copy(bytes.as_ptr().cast(), bytes.len());
        let codec = sk.sk_codec_new_from_data(data);
        sk.sk_data_unref(data);
        codec
    };
    if codec.is_null() {
        return None;
    }
    let all = compose(sk, codec);
    // SAFETY: the codec is live and not used after this.
    unsafe { sk.sk_codec_destroy(codec) };
    all
}

fn compose(sk: &sys::SkiaSharp, codec: *mut sys::sk_codec_t) -> Option<AllFrames> {
    // SAFETY: the codec is live, info is a valid output struct.
    let (width, height, frames) = unsafe {
        let mut info: sys::sk_imageinfo_t = std::mem::zeroed();
        sk.sk_codec_get_info(codec, &mut info);
        (info.width as u32, info.height as u32, sk.sk_codec_get_frame_count(codec))
    };
    let info = sys::sk_imageinfo_t {
        colorspace: std::ptr::null_mut(),
        width: width as i32,
        height: height as i32,
        colorType: sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE,
        alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
    };
    let row_bytes = width as usize * 4;

    let mut buffer = vec![0u8; row_bytes * height as usize];
    let mut images: Vec<Vec<u8>> = Vec::with_capacity(frames as usize);
    let mut durations = Vec::with_capacity(frames as usize);
    for index in 0..frames {
        // SAFETY: the codec is live, frame_info is a valid output struct.
        let frame_info = unsafe {
            let mut frame_info: sys::sk_codec_frameinfo_t = std::mem::zeroed();
            sk.sk_codec_get_frame_info_for_index(codec, index, &mut frame_info).then_some(frame_info)
        }?;
        let required_frame = frame_info.fRequiredFrame;
        if required_frame == -1 {
            buffer.fill(0);
        } else if required_frame != index - 1 {
            // The required frame is not the immediately preceding one: restore its pixels.
            buffer.fill(0);
            let previous = images.get(required_frame as usize)?;
            buffer.copy_from_slice(previous);
        }

        let options = sys::sk_codec_options_t {
            fZeroInitialized: sys::sk_codec_zero_initialized_t_NO_SK_CODEC_ZERO_INITIALIZED,
            fSubset: std::ptr::null_mut(),
            fFrameIndex: index,
            fPriorFrame: required_frame,
            fMaxDecodeMemory: 0,
        };
        // SAFETY: codec, info, buffer and options are live for the call.
        let result = unsafe { sk.sk_codec_get_pixels(codec, &info, buffer.as_mut_ptr().cast(), row_bytes, &options) };
        if result != sys::sk_codec_result_t_SUCCESS_SK_CODEC_RESULT
            && result != sys::sk_codec_result_t_INCOMPLETE_INPUT_SK_CODEC_RESULT
        {
            return None;
        }

        images.push(buffer.clone());

        // Clamp zero-duration frames to 100 ms (Uno SkiaImageDecoder.cs:94).
        let duration = frame_info.fDuration;
        durations.push(if duration > 0 { duration as u32 } else { 100 });
    }
    Some(AllFrames {
        width,
        height,
        frames: images,
        durations_ms: durations,
    })
}

/// Scales a frame as `DecodePixelWidth` and `DecodePixelHeight` did.
pub fn scale_image(src: &[u8], src_width: u32, src_height: u32, dst_width: u32, dst_height: u32) -> Vec<u8> {
    let src_width = src_width as usize;
    let src_height = src_height as usize;
    let mut pixels = vec![0u8; dst_width as usize * dst_height as usize * 4];
    let x_ratio = src_width as f64 / dst_width as f64;
    let y_ratio = src_height as f64 / dst_height as f64;
    for y in 0..dst_height as usize {
        let sy = ((y as f64 + 0.5) * y_ratio - 0.5).clamp(0.0, (src_height - 1) as f64);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(src_height - 1);
        let fy = sy - y0 as f64;
        for x in 0..dst_width as usize {
            let sx = ((x as f64 + 0.5) * x_ratio - 0.5).clamp(0.0, (src_width - 1) as f64);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(src_width - 1);
            let fx = sx - x0 as f64;
            let index = (y * dst_width as usize + x) * 4;
            for channel in 0..4 {
                let p00 = f64::from(src[(y0 * src_width + x0) * 4 + channel]);
                let p10 = f64::from(src[(y0 * src_width + x1) * 4 + channel]);
                let p01 = f64::from(src[(y1 * src_width + x0) * 4 + channel]);
                let p11 = f64::from(src[(y1 * src_width + x1) * 4 + channel]);
                let top = p00 + (p10 - p00) * fx;
                let bottom = p01 + (p11 - p01) * fx;
                pixels[index + channel] = (top + (bottom - top) * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    pixels
}

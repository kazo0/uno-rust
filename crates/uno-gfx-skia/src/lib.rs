//! Skia implementation of the `uno-gfx` drawing seam through libSkiaSharp's C API (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/
//!
//! The only non-host crate allowed to depend on `uno-skia-sys`.

#![deny(unsafe_op_in_unsafe_fn)]
// Shared resource handles use `Arc` even though the trait objects are `!Send` in this
// single-threaded core (D-18); `Arc` is the published handle shape and backends may be `Send`.
#![allow(clippy::arc_with_non_send_sync)]

mod skia_color_filter;
mod skia_command_recorder;
mod skia_drawing_factory;
mod skia_drawing_session;
mod skia_effect_filter;
mod skia_font;
mod skia_font_face;
mod skia_font_provider;
mod skia_geometry_factory;
mod skia_gl_target;
mod skia_handles;
mod skia_image;
mod skia_image_decoder;
mod skia_path_builder;
mod skia_render_record;
mod skia_shader;
mod skia_software_target;

pub use skia_drawing_factory::SkiaDrawingFactory;
pub use skia_font_provider::SkiaFontProvider;
pub use skia_gl_target::SkiaGlTarget;
pub use skia_image_decoder::SkiaImageDecoder;
pub use uno_gfx::GfxError;

impl SkiaDrawingFactory {
    /// Desktop: loads libSkiaSharp from `UNO_SKIA_LIB` or the workspace cache written by
    /// `tools/fetch-skia.ps1`.
    #[cfg(not(target_os = "emscripten"))]
    pub fn load_default() -> Result<Self, GfxError> {
        let path = uno_skia_sys::locate_library().map_err(GfxError::LibraryLoad)?;
        Self::load(path)
    }

    /// Emscripten: builds the factory over the statically linked libSkiaSharp through the
    /// reserved empty selector in `SkiaLibrary::load`.
    #[cfg(target_os = "emscripten")]
    pub fn load_default() -> Result<Self, GfxError> {
        Self::load("")
    }
}

#[cfg(all(test, not(target_os = "emscripten")))]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use uno_gfx::{
        ByteArrayFontFile, DrawingFactory, Font, FontFile, FontStretch, FontStyle, FontWeight,
        PointF, RectF,
    };

    use crate::{SkiaDrawingFactory, SkiaFontProvider};

    const OPEN_SANS: &[u8] =
        include_bytes!("../../../spikes/s01-skia-capi/assets/OpenSans-Regular.ttf");
    const BUTTONS_WIDTH: u32 = 1024;
    const BUTTONS_HEIGHT: u32 = 720;
    const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
        RectF {
            x,
            y,
            width,
            height,
        }
    }

    /// The specific rejection the Buttons pixel probe makes for a uniform image (T-10-23).
    #[derive(Debug, PartialEq, Eq)]
    enum UniformRejection {
        Blank,
        Uniform,
    }

    /// Requires visible pixels (alpha != 0) and at least two distinct BGRA tuples.
    fn check_nonuniform(pixels: &[u8]) -> Result<(), UniformRejection> {
        let mut first: Option<[u8; 4]> = None;
        let mut visible = false;
        let mut distinct = false;
        for px in pixels.as_chunks::<4>().0 {
            let tuple = *px;
            if tuple[3] != 0 {
                visible = true;
            }
            match first {
                None => first = Some(tuple),
                Some(seen) if seen != tuple => distinct = true,
                Some(_) => {}
            }
        }
        if !visible {
            return Err(UniformRejection::Blank);
        }
        if !distinct {
            return Err(UniformRejection::Uniform);
        }
        Ok(())
    }

    /// Decodes a one-frame PNG through the factory's decoder and copies its BGRA pixels, as
    /// `tests/images.rs` does.
    fn decode_png(factory: &SkiaDrawingFactory, bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        let decoder = factory.create_image_decoder();
        let frames = decoder.decode(bytes).expect("PNG decodes");
        assert_eq!(frames.len(), 1, "the PNG has one frame");
        let frame = frames.first_picture().expect("first picture");
        let (width, height) = (frame.width(), frame.height());
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        frame.copy_pixels(&mut pixels);
        (width, height, pixels)
    }

    /// Desktop smoke: both default constructors load, and the default provider and factory draw
    /// a committed font's glyph run.
    #[test]
    fn desktop_default_constructors_smoke() {
        let factory = SkiaDrawingFactory::load_default().expect("default drawing factory loads");
        let provider =
            Arc::new(SkiaFontProvider::load_default().expect("default font provider loads"));
        let file = ByteArrayFontFile::new(provider, Arc::from(OPEN_SANS));
        let font: Arc<dyn Font> = file
            .create_font(
                None,
                FontWeight::NORMAL,
                FontStretch::Normal,
                FontStyle::Normal,
                32.0,
            )
            .expect("OpenSans-Regular.ttf builds a font");
        let glyphs: Vec<u16> = "Buttons".chars().map(|c| font.glyph_id(c as u32)).collect();
        assert!(
            glyphs.iter().all(|&glyph| glyph != 0),
            "the committed font covers the glyphs"
        );
        let advances = font.glyph_advances(&glyphs);
        let mut x = 4.0;
        let positions: Vec<PointF> = advances
            .iter()
            .map(|advance| {
                let position = PointF { x, y: 0.0 };
                x += advance;
                position
            })
            .collect();

        let mut target = factory.create_software_target(256, 64).expect("target");
        target
            .session()
            .draw_glyph_run(font.as_ref(), &glyphs, &positions, 44.0, 0xFF00_0000);
        let pixels = target.read_pixels();
        assert!(pixels.iter().any(|&b| b != 0), "the glyph run drew ink");
    }

    /// Decodes a generated multicolor PNG in ordinary runs. With `UNO_BUTTONS_PNG` set it also
    /// requires that exact fresh 1024 x 720 capture to decode to nonuniform pixels, and requires
    /// a valid same-size solid PNG to fail with the specific uniform-image rejection.
    #[test]
    fn desktop_buttons_pixels() {
        let factory = SkiaDrawingFactory::load_default().expect("default drawing factory loads");

        let mut generated = factory.create_software_target(4, 4).expect("target");
        {
            let session = generated.session();
            session.draw_rect_color(&rect(0.0, 0.0, 2.0, 2.0), 0xFFFF_0000);
            session.draw_rect_color(&rect(2.0, 0.0, 2.0, 2.0), 0xFF00_FF00);
            session.draw_rect_color(&rect(0.0, 2.0, 2.0, 2.0), 0xFF00_00FF);
            session.draw_rect_color(&rect(2.0, 2.0, 2.0, 2.0), 0xFFFF_FFFF);
        }
        let generated_png = generated.encode_png().expect("generated target encodes PNG");
        let (width, height, pixels) = decode_png(&factory, &generated_png);
        assert_eq!((width, height), (4, 4));
        assert_eq!(
            check_nonuniform(&pixels),
            Ok(()),
            "a generated multicolor PNG is nonuniform"
        );

        // Valid same-size solid PNG encoded from a cleared raster target: decode succeeds and
        // the uniform-image rejection is specific (not a blank or decode failure).
        let mut solid = factory
            .create_software_target(BUTTONS_WIDTH, BUTTONS_HEIGHT)
            .expect("solid target");
        solid.session().clear(0xFF20_4070);
        let solid_png = solid.encode_png().expect("solid target encodes PNG");
        let (width, height, solid_pixels) = decode_png(&factory, &solid_png);
        assert_eq!((width, height), (BUTTONS_WIDTH, BUTTONS_HEIGHT));
        assert_eq!(
            check_nonuniform(&solid_pixels),
            Err(UniformRejection::Uniform),
            "the valid solid PNG is rejected as a uniform image"
        );

        let Some(path) = std::env::var_os("UNO_BUTTONS_PNG") else {
            return;
        };
        let path = PathBuf::from(path);
        assert!(
            path.is_file(),
            "UNO_BUTTONS_PNG must name the fresh capture file: {}",
            path.display()
        );
        let bytes = std::fs::read(&path).expect("UNO_BUTTONS_PNG is readable");
        assert!(
            bytes.starts_with(&PNG_SIGNATURE),
            "UNO_BUTTONS_PNG has the PNG signature"
        );
        let (width, height, pixels) = decode_png(&factory, &bytes);
        assert_eq!(
            (width, height),
            (BUTTONS_WIDTH, BUTTONS_HEIGHT),
            "one 1024 x 720 frame at scale 1"
        );
        assert_eq!(check_nonuniform(&pixels), Ok(()), "the Buttons capture is nonuniform");
        println!("BUTTONS_NONUNIFORM_BLANK_REJECTED");
    }
}

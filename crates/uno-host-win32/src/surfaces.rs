//! Window surfaces for the Win32 host: softbuffer software presentation on the UI thread and
//! the Skia raster target the render thread replays into (APP-03, D-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32GraphicsContext.cs

use std::num::NonZeroU32;
use std::rc::Rc;

use uno_composition::FrameSnapshot;
use uno_composition::frame_snapshot::replay as replay_snapshot;
use uno_gfx::{DrawingFactory, SoftwareRenderTarget};
use uno_gfx_skia::SkiaDrawingFactory;
use winit::window::Window;

use crate::render_thread::{FramePixels, RenderTarget};

/// softbuffer surface used on the UI thread. softbuffer's `Surface` and `Buffer` are `!Send`,
/// so the render thread produces pixels and the UI thread copies them into the window buffer
/// (RESEARCH assumption A4, recorded in the README).
pub struct SoftwareSurface {
    _context: softbuffer::Context<Rc<Window>>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    size: (u32, u32),
}

impl SoftwareSurface {
    pub fn new(window: Rc<Window>) -> Result<Self, String> {
        let context = softbuffer::Context::new(window.clone())
            .map_err(|e| format!("softbuffer context: {e}"))?;
        let surface = softbuffer::Surface::new(&context, window)
            .map_err(|e| format!("softbuffer surface: {e}"))?;
        Ok(Self {
            _context: context,
            surface,
            size: (0, 0),
        })
    }

    /// Resizes the softbuffer surface; zero dimensions (minimized) are remembered but not applied.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if self.size == (width, height) {
            return Ok(());
        }
        let (Some(width_nz), Some(height_nz)) = (NonZeroU32::new(width), NonZeroU32::new(height))
        else {
            self.size = (0, 0);
            return Ok(());
        };
        self.surface
            .resize(width_nz, height_nz)
            .map_err(|e| format!("softbuffer resize: {e}"))?;
        self.size = (width, height);
        Ok(())
    }

    /// Copies RGBA8 pixels into the softbuffer window buffer as 0RGB `u32` and presents them.
    pub fn present_rgba(&mut self, pixels: &FramePixels) -> Result<(), String> {
        if self.size != (pixels.width, pixels.height) {
            self.resize(pixels.width, pixels.height)?;
        }
        let mut buffer = self
            .surface
            .buffer_mut()
            .map_err(|e| format!("softbuffer buffer: {e}"))?;
        let count = buffer
            .len()
            .min(pixels.width as usize * pixels.height as usize);
        for (dst, src) in buffer
            .iter_mut()
            .take(count)
            .zip(pixels.rgba.chunks_exact(4))
        {
            *dst = ((src[0] as u32) << 16) | ((src[1] as u32) << 8) | (src[2] as u32);
        }
        buffer.present().map_err(|e| format!("softbuffer present: {e}"))?;
        Ok(())
    }
}

/// Skia raster target owned by the render thread for the software context.
pub struct RasterTarget {
    factory: SkiaDrawingFactory,
    target: Option<Box<dyn SoftwareRenderTarget>>,
    width: u32,
    height: u32,
}

impl RasterTarget {
    pub fn new() -> Result<Self, String> {
        let factory = SkiaDrawingFactory::load_default().map_err(|e| e.to_string())?;
        Ok(Self {
            factory,
            target: None,
            width: 0,
            height: 0,
        })
    }
}

impl RenderTarget for RasterTarget {
    fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if self.target.is_some() && (self.width, self.height) == (width, height) {
            return Ok(());
        }
        let target = self
            .factory
            .create_software_target(width, height)
            .map_err(|e| e.to_string())?;
        self.target = Some(target);
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn replay(&mut self, snapshot: &FrameSnapshot) -> Result<(), String> {
        let target = self.target.as_mut().ok_or("raster target not resized")?;
        target.session().clear(0);
        replay_snapshot(snapshot, target.session());
        Ok(())
    }

    fn present(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn encode_png(&self) -> Result<Vec<u8>, String> {
        let target = self.target.as_ref().ok_or("raster target not resized")?;
        target.encode_png().map_err(|e| e.to_string())
    }

    fn take_pixels(&mut self) -> Option<FramePixels> {
        let target = self.target.as_ref()?;
        Some(FramePixels {
            width: self.width,
            height: self.height,
            rgba: target.read_pixels(),
        })
    }
}

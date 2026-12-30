//! `ElementHost`: embeds an element tree in the Win32 host (APP-03, D-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Window/Win32WindowWrapper.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/CompositionTarget.RenderScheduling.cs
//!
//! The host owns the `ContentRoot` on the UI thread. Each frame forwards the window's physical
//! size and DPI scale to the root (`set_rasterization_scale` / `set_size`, which raise
//! `XamlRoot.Changed`), runs posted work until the tree settles and commits through
//! `composition_target::frame`; the 03-11 render thread replays the snapshot. Fonts come from
//! the system through `fontique` (D-09) unless committed fonts are asked for (captures that are
//! diffed against goldens, D-08); then the Windows theme, high contrast, accent colour and
//! text size are ignored too. `ms-appx:///` assets load from a package root (the executable's
//! directory by default), and each load completes through the thread's `DispatcherQueue`.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use uno_base::Strong;
use uno_composition::FrameSnapshot;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, InputResult, composition_target, window_input};
use uno_gfx::DrawingFactory;
use uno_host::input_event::{InputEvent, InputKind};
use uno_gfx_skia::{SkiaDrawingFactory, SkiaFontProvider};
use uno_imaging::install_image_decoder;
use uno_props::DependencyObject;
use uno_text::{FontSource, install_font_provider, install_font_source, reset_font_cache};
use uno_types::SizeF;

use crate::host::{FrameInfo, ignore_platform_settings};

/// Upper bound on pump + layout passes inside one frame (posted loader completions re-measure
/// images, which may post more work). A tree that never settles still presents every frame.
const SETTLE_PASSES: u32 = 8;

/// How an [`ElementHost`] sets up fonts and package assets.
#[derive(Clone, Debug, Default)]
pub struct ElementHostOptions {
    /// Use the committed font files (D-08) instead of system fonts, and ignore the Windows theme,
    /// high contrast, accent colour and text size, at the start and when they change; for captures
    /// that are diffed against goldens. The host starts light, with the default accent and 100 %
    /// text, as the headless host does. An app can still set its own values after
    /// [`ElementHost::new`], with `uno_host_headless::apply_system_settings`; they stay. A later
    /// host with system fonts on the same thread follows Windows from the next change of a setting.
    pub committed_fonts: bool,
    /// Root of the `ms-appx:///` package; `None` = the executable's directory.
    pub package_root: Option<PathBuf>,
}

/// An element tree hosted in the Win32 window.
pub struct ElementHost {
    root: Rc<ContentRoot>,
    factory: SkiaDrawingFactory,
    host_window: Cell<u64>,
}

impl ElementHost {
    /// Installs fonts, the Skia image decoder and the package asset loader on the current (UI)
    /// thread and creates an empty content root. Call inside `run`'s app factory: the thread's
    /// `DispatcherQueue` must exist.
    pub fn new(options: &ElementHostOptions) -> Result<ElementHost, String> {
        ignore_platform_settings(options.committed_fonts);
        if options.committed_fonts {
            uno_host_headless::install_committed_fonts().map_err(|e| e.to_string())?;
        } else {
            let provider = SkiaFontProvider::load_default().map_err(|e| e.to_string())?;
            reset_font_cache();
            install_font_provider(Arc::new(provider));
            install_font_source(FontSource::system());
        }
        let factory = SkiaDrawingFactory::load_default().map_err(|e| e.to_string())?;
        install_image_decoder(factory.create_image_decoder());
        let package_root = match &options.package_root {
            Some(root) => root.clone(),
            None => executable_dir()?,
        };
        install_package_root(&package_root)?;
        if let Err(error) = uno_imaging::ms_appx::resolve_package_asset(uno_text::SYMBOLS_FONT, None) {
            eprintln!(
                "warning: missing symbol font {} in package root {}: {error}",
                uno_text::SYMBOLS_FONT,
                package_root.display()
            );
        }
        Ok(ElementHost {
            root: Rc::new(ContentRoot::new()),
            factory,
            host_window: Cell::new(0),
        })
    }

    /// The hosted content root.
    pub fn root(&self) -> &ContentRoot {
        &self.root
    }

    /// A shared handle to the content root, for binding a core `Window` (APP-01, D-06).
    pub fn content_root(&self) -> Rc<ContentRoot> {
        Rc::clone(&self.root)
    }

    /// Records the host window token (the `HWND` value) the content root belongs to.
    pub fn set_host_window(&self, window: u64) {
        self.host_window.set(window);
    }

    /// Delivers one host input event to the content root through `window_input` (TREE-04),
    /// stamping the root's host window token first. `Resize` and `ScaleChanged` also update the
    /// imaging display scale the DPI qualifier walk uses.
    pub fn input(&self, event: &InputEvent<'_>) -> Result<InputResult, String> {
        let window = self.host_window.get();
        if window != 0 {
            self.root.set_host_window(window);
        }
        let result = window_input(&self.root, event).map_err(|e| e.to_string())?;
        if matches!(event.kind, InputKind::Resize | InputKind::ScaleChanged)
            && event.scale.is_finite()
            && event.scale > 0.0
        {
            uno_imaging::set_display_scale(event.scale);
        }
        Ok(result)
    }

    /// Sets the window content (the content root's root visual).
    pub fn set_content(&self, content: Strong<DependencyObject>) -> Result<(), String> {
        self.root
            .set_root_visual(Some(content))
            .map_err(|e| e.to_string())
    }

    /// Forwards the window's physical size and DPI scale to the content root. A changed scale or
    /// logical size invalidates layout and raises `XamlRoot.Changed`; a non-finite or
    /// non-positive scale is ignored (T-03-52, `set_rasterization_scale`).
    pub fn apply_window_metrics(&self, size_px: (u32, u32), scale: f32) {
        if !scale.is_finite() || scale <= 0.0 {
            return;
        }
        self.root.set_rasterization_scale(scale);
        uno_imaging::set_display_scale(f64::from(scale));
        self.root.set_size(SizeF {
            width: size_px.0 as f32 / scale,
            height: size_px.1 as f32 / scale,
        });
    }

    /// One frame: sync the window metrics, run posted work until the tree settles (bounded by
    /// [`SETTLE_PASSES`]) and commit the visual tree. The metrics also arrive through
    /// [`Self::input`] as `Resize` and `ScaleChanged` events; this sync is a no-op when the
    /// event path already set the same values (`set_size` and `set_rasterization_scale` ignore
    /// unchanged values), and keeps direct `ElementHost` callers without an input callback sized.
    pub fn frame(&self, info: FrameInfo) -> Result<FrameSnapshot, String> {
        self.apply_window_metrics(info.size_px, info.scale);
        let queue = DispatcherQueue::get_for_current_thread();
        let mut snapshot = self.commit(info.now_ns)?;
        for _ in 0..SETTLE_PASSES {
            let pending_work = queue.as_ref().is_some_and(|q| q.next_wake() == Some(0));
            if !pending_work && composition_target::layout_is_clean(&self.root) {
                break;
            }
            if let Some(queue) = &queue {
                queue.pump(info.now_ns).map_err(|e| format!("pump: {e:?}"))?;
            }
            snapshot = self.commit(info.now_ns)?;
        }
        Ok(snapshot)
    }

    fn commit(&self, now_ns: u64) -> Result<FrameSnapshot, String> {
        composition_target::frame(&self.root, &self.factory, now_ns).map_err(|e| e.to_string())
    }
}

fn executable_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "the executable has no directory".to_string())
}

/// The package loader reads only canonical paths under the canonical root (T-03-50, the same
/// loader as the headless host's T-03-48).
fn install_package_root(root: &Path) -> Result<(), String> {
    uno_host_headless::install_package_loader(root)
        .map_err(|e| format!("package root {}: {e}", root.display()))
}

//! Microsoft.UI.Xaml.Media.Imaging.RenderTargetBitmap (CTRL-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/RenderTargetBitmap.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/RenderTargetBitmap.UnmanagedArrayOfBytes.cs
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RenderTargetBitmap_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/RenderTargetElement.cpp
//! Implements: Microsoft.UI.Xaml.Media.Imaging.RenderTargetBitmap
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CheckBox.cs

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_gfx::{DrawingFactory, GfxError};
use uno_props::DependencyObject;

use crate::{AsyncStatus, UIElement, composition_target, content_root, live_tree};

// CRenderTargetElement limits both axes even on devices supporting larger textures.
const MAX_DIMENSION: u32 = 4096;

#[derive(Debug, PartialEq, Eq)]
pub enum CaptureError {
    DetachedElement,
    InvalidSize,
    NoDispatcher,
    Graphics(GfxError),
    Readback,
}

type CompletionHandler = (fn(usize), usize);

#[derive(Default)]
struct Completion {
    completed: Cell<bool>,
    handler: Cell<Option<CompletionHandler>>,
}

thread_local! {
    // WorkFn's opaque context identifies the operation, never a dereferenced raw pointer.
    static PENDING: RefCell<BTreeMap<usize, Rc<Completion>>> = const { RefCell::new(BTreeMap::new()) };
}

extern "C" fn complete(ctx: *mut c_void) {
    let pending = PENDING.with(|map| map.borrow_mut().remove(&(ctx as usize)));
    if let Some(operation) = pending {
        operation.completed.set(true);
        if let Some((handler, context)) = operation.handler.take() {
            handler(context);
        }
    }
}

/// CPU rendering and readback are synchronous. Like WinUI, deliver completion on
/// the XAML dispatcher and allow a handler registered after completion to run at once.
pub struct BitmapOperation<T> {
    completion: Rc<Completion>,
    result: T,
}

impl<T> BitmapOperation<T> {
    fn post(result: T) -> Result<Self, CaptureError> {
        let queue = DispatcherQueue::get_for_current_thread().ok_or(CaptureError::NoDispatcher)?;
        let completion = Rc::new(Completion::default());
        let id = Rc::as_ptr(&completion) as usize;
        PENDING.with(|map| map.borrow_mut().insert(id, completion.clone()));
        if !queue.try_enqueue(DispatcherQueuePriority::Normal, complete, id as *mut c_void) {
            PENDING.with(|map| map.borrow_mut().remove(&id));
            return Err(CaptureError::NoDispatcher);
        }
        Ok(Self { completion, result })
    }

    pub fn status(&self) -> AsyncStatus {
        if self.completion.completed.get() {
            AsyncStatus::Completed
        } else {
            AsyncStatus::Started
        }
    }

    pub fn get_results(&self) -> Option<&T> {
        self.completion.completed.get().then_some(&self.result)
    }

    pub fn set_completed(&self, handler: fn(usize), ctx: usize) {
        if self.completion.completed.get() {
            handler(ctx);
        } else {
            self.completion.handler.set(Some((handler, ctx)));
        }
    }
}

/// A capture of a laid-out element. The host supplies its composition backend.
pub struct RenderTargetBitmap<'a> {
    factory: &'a dyn DrawingFactory,
    width: u32,
    height: u32,
    pixels: Rc<[u8]>,
}

impl<'a> RenderTargetBitmap<'a> {
    pub fn new(factory: &'a dyn DrawingFactory) -> Self {
        Self {
            factory,
            width: 0,
            height: 0,
            pixels: Rc::default(),
        }
    }

    pub fn pixel_width(&self) -> u32 {
        self.width
    }

    pub fn pixel_height(&self) -> u32 {
        self.height
    }

    /// Natural size at the element's DPI, scaled down uniformly at the texture limit.
    pub fn render_async(
        &mut self,
        element: &Strong<DependencyObject>,
    ) -> Result<BitmapOperation<()>, CaptureError> {
        self.capture(element, None)
    }

    /// Explicit dimensions are target pixels, as in Uno's PrepareRender.
    pub fn render_to_size_async(
        &mut self,
        element: &Strong<DependencyObject>,
        width: u32,
        height: u32,
    ) -> Result<BitmapOperation<()>, CaptureError> {
        self.capture(element, Some((width, height)))
    }

    fn capture(
        &mut self,
        element: &Strong<DependencyObject>,
        dimensions: Option<(u32, u32)>,
    ) -> Result<BitmapOperation<()>, CaptureError> {
        // WinUI queues RequestRender for a frame. Our synchronous snapshot also
        // needs the first arrange of an element that just entered the tree.
        if live_tree::is_live(element) && UIElement::layout_slot(element).is_none() {
            crate::layout_manager::update_layout_of(element);
        }
        if !live_tree::is_live(element) {
            return Err(CaptureError::DetachedElement);
        }
        let size = UIElement::render_size(element);
        let (width, height) = dimensions.unwrap_or_else(|| {
            let scale = content_root::rasterization_scale_for(element)
                .min(MAX_DIMENSION as f32 / size.width.max(size.height));
            (
                ((size.width * scale).ceil() as u32).min(MAX_DIMENSION),
                ((size.height * scale).ceil() as u32).min(MAX_DIMENSION),
            )
        });
        if !(1..=MAX_DIMENSION).contains(&width)
            || !(1..=MAX_DIMENSION).contains(&height)
            || !size.width.is_finite()
            || !size.height.is_finite()
            || size.width <= 0.0
            || size.height <= 0.0
        {
            return Err(CaptureError::InvalidSize);
        }
        let mut target = self
            .factory
            .create_software_target(width, height)
            .map_err(CaptureError::Graphics)?;
        let snapshot = composition_target::snapshot_subtree(element, self.factory, (width, height));
        let session = target.session();
        session.scale(width as f32 / size.width, height as f32 / size.height);
        uno_composition::frame_snapshot::replay(&snapshot, session);
        let pixels = target.read_pixels_bgra_premul();
        if pixels.len() != (width * height * 4) as usize {
            return Err(CaptureError::Readback);
        }
        let action = BitmapOperation::post(())?;
        self.width = width;
        self.height = height;
        self.pixels = pixels.into();
        Ok(action)
    }

    /// Tightly packed BGRA8 premultiplied bytes. A later render cannot overwrite
    /// a previously returned buffer.
    pub fn get_pixels_async(&self) -> Result<BitmapOperation<Rc<[u8]>>, CaptureError> {
        BitmapOperation::post(self.pixels.clone())
    }
}

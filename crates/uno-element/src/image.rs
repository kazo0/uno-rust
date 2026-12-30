//! `Microsoft.UI.Xaml.Controls.Image`: shows an `ImageSource` with `Stretch` and `NineGrid`, raises
//! `ImageOpened`/`ImageFailed`, and animates multi-frame sources from host time (LAYT-09).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagebase.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/mediabase.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Image/Image.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Image/Image.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Image/ImageSizeHelper.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/AnimatedImageFrameProvider.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionSurfaceBrush.skia.cs
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Image_Partial.cpp
//! Implements: Microsoft.UI.Xaml.Controls.Image
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ImageSource.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image_Release.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs
//!
//! Layout follows Uno's `Image` (the oracle and pixel reference): the natural size is the decoded
//! pixel size (`CompositionImageSurface.Size`), measure is `AdjustSize` (0x0 before the source
//! opens, as WinUI's `MeasureArrangeHelper` on `E_UNEXPECTED`), arrange is `MeasureSource` and
//! the drawn size is the layout-rounded container (`_imageSprite.Size`). WinUI divides the natural
//! size by the asset's scale qualifier (`GetLayoutWidth`); Uno does not, and this port follows
//! Uno (`tracking/deviations/03-22-images.md`).
//!
//! An `Image` subscribes to its source while it is in the live tree (Uno `OnLoaded`; WinUI decodes
//! an image once its element is live), so an `Image` outside the tree never opens its source.
//! What the source delivers is pending until the next measure, which draws it, tells the source
//! it is applied (so what the image drew before can be released) and raises `ImageOpened` once
//! per source version (Uno `TryProcessPendingSource`). Leaving the live tree ends the
//! subscription (Uno `OnUnloaded`) but keeps the surface the image draws: back in the tree, it
//! passes that surface to its new subscription, which keeps it until the replacement is drawn.
//!
//! A multi-frame source animates on a `DispatcherQueueTimer`: each tick reads the host time of the
//! current pump (`DispatcherQueue::now_ns`), maps the elapsed time to a frame
//! (`AnimatedFrames::frame_at`) and re-arms the timer for the next frame boundary. No clock is
//! read here (D-18); the headless host advances a fake clock. The tick decodes the frame it shows
//! (`WicAnimatedGifDecoder`) with the frames of the surface, which it asks for each time: the image
//! holds pictures, never the file. The pictures go when the image leaves the live tree. An image that
//! does not play, for want of a dispatcher queue, draws the first picture of its surface.
//!
//! `NineGrid` draws a nine-slice (WinUI `CImageBase` nine-grid rendering); Uno's Skia `Image`
//! does not implement it (`[NotImplemented("__SKIA__")]`).
//!
//! `OnCreateAutomationPeer` returns an `ImageAutomationPeer` (`image_automation_peer`).

mod image_automation_peer;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueueTimer};
use uno_gfx::{DrawingFactory, DrawingSession, GfxError, ImageFrames, ImageSampling, PointF, RectF};
use uno_imaging::{AnimatedFrames, BitmapImage, ImageData, ImageSurface, Subscription, WicAnimatedGifDecoder};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_IMAGE_IMAGEFAILED, EVENT_IMAGE_IMAGEOPENED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGE_NINEGRID, PROP_IMAGE_SOURCE, PROP_IMAGE_STRETCH,
    TYPE_BITMAPIMAGE, TYPE_IMAGE,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, StructValue, Value};
use uno_types::{SizeF, Thickness};

use crate::event_manager::raise_direct_event;
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::routed_event::EventIndex;
use crate::routed_event_args::RoutedEventArgs;
use crate::ui_element::UIElement;

/// `Microsoft.UI.Xaml.Media.Stretch`.
pub(crate) const STRETCH_NONE: i64 = 0;
pub(crate) const STRETCH_FILL: i64 = 1;
pub(crate) const STRETCH_UNIFORM: i64 = 2;
pub(crate) const STRETCH_UNIFORM_TO_FILL: i64 = 3;

/// 1 `TimeSpan` tick is 100 ns.
const NS_PER_TICK: u64 = 100;

static IMAGE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_IMAGE),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_image),
    default_value: Some(image_default_value),
    on_property_changed: Some(image_property_changed),
    measure_override: Some(image_measure),
    arrange_override: Some(image_arrange),
    record: Some(image_record),
    hit_test_local: Some(image_hit_test_local),
    on_create_automation_peer: Some(image_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `CImageBase` content hit test: the arranged box when a `Source` is set.
fn image_hit_test_local(element: &DependencyObject, point: PointF) -> bool {
    let size = UIElement::render_size(element);
    if !(size.width > 0.0 && size.height > 0.0) {
        return false;
    }
    if !matches!(
        element.get_value(PropertyIndex(PROP_IMAGE_SOURCE)),
        Value::Object(_)
    ) {
        return false;
    }
    point.x >= 0.0 && point.y >= 0.0 && point.x < size.width && point.y < size.height
}

/// A running multi-frame animation (Uno `AnimatedImageFrameProvider`).
struct Animation {
    timing: AnimatedFrames,
    /// Host time the animation started at (the pump time when the frames were taken).
    start_ns: u64,
    timer: DispatcherQueueTimer,
    /// The tick handler's link id, released with the animation.
    link: u64,
    player: WicAnimatedGifDecoder,
    /// The picture that is shown.
    picture: Arc<dyn uno_gfx::Image>,
}

impl Drop for Animation {
    fn drop(&mut self) {
        release_link(link_ctx(self.link));
    }
}

/// Class data of an `Image`.
struct ImageState {
    self_weak: Weak<DependencyObject>,
    /// The subscription to `Source` while the image is live (Uno `_subscription`).
    subscription: Option<Subscription>,
    /// Changes whenever `subscription` is set or released (Uno `_subscriptionVersion`).
    subscription_version: u64,
    /// What the source delivered since the last measure, with its source version (Uno
    /// `_pendingImageData`, `_pendingImageVersion`).
    pending: Option<(ImageData, u64)>,
    /// The surface the image draws (Uno `_currentSurface`), kept off the tree.
    current: Option<Rc<ImageSurface>>,
    /// The source version `ImageOpened` was raised for (Uno `_imageOpenedVersion`).
    image_opened_version: Option<u64>,
    frame_index: usize,
    /// The layout-rounded drawn size (`_imageSprite.Size`).
    sprite: SizeF,
    animation: Option<Animation>,
    /// Uno `Image.MonochromeColor` (used by `BitmapIcon.ShowAsMonochrome`): the image is drawn
    /// through a tint colour filter.
    monochrome: Option<uno_gfx::Color>,
}

thread_local! {
    /// Link id -> image, for the `extern "C"` source handlers and timer ticks (no closures, no
    /// pointer round-trips: `uno-element` is `forbid(unsafe_code)`).
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn new_link(image: &Weak<DependencyObject>) -> u64 {
    let id = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    LINKS.with(|links| links.borrow_mut().push((id, image.clone())));
    id
}

fn image_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, image)| image.upgrade())
    })
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

extern "C" fn release_link(ctx: *mut c_void) {
    let id = ctx.addr() as u64;
    // A source may be freed during thread-local teardown, after this table is gone.
    let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(link, _)| *link != id));
}

fn create_image(type_index: TypeIndex) -> Strong<DependencyObject> {
    let image = DependencyObject::with_type(type_index, &IMAGE_VTABLE);
    image.set_class_data(ImageState {
        self_weak: image.downgrade(),
        subscription: None,
        subscription_version: 0,
        pending: None,
        current: None,
        image_opened_version: None,
        frame_index: 0,
        sprite: SizeF::default(),
        animation: None,
        monochrome: None,
    });
    image
}

/// `Image.Stretch` defaults to `Uniform` (Uno `Image.Properties.cs`, WinUI `CImageBase`).
fn image_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_IMAGE_STRETCH) {
        return Some(Value::Enum(STRETCH_UNIFORM));
    }
    IMAGE_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

fn image_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = IMAGE_VTABLE.base.and_then(|base| base.find_property_changed()) {
        base(object, change);
    }
    match change.property.0 {
        PROP_IMAGE_SOURCE => on_source_changed(object, &change.new_value),
        PROP_IMAGE_STRETCH => {
            UIElement::invalidate_measure(object);
            UIElement::invalidate_render(object);
        }
        PROP_IMAGE_NINEGRID => UIElement::invalidate_render(object),
        _ => {}
    }
}

/// Uno `OnSourceChanged`: the old image is cleared at once (WinUI does not wait for the new one)
/// and its subscription released; a live image subscribes to the new source.
fn on_source_changed(image: &DependencyObject, _new_value: &Value) {
    let old = image
        .class_data_mut::<ImageState, _>(|data| {
            data.current = None;
            data.pending = None;
            data.image_opened_version = None;
            data.frame_index = 0;
            data.animation = None;
            data.subscription_version += 1;
            data.subscription.take()
        })
        .flatten();
    if let Some(subscription) = old {
        // The sprite let go of the surface before the subscription can release it.
        subscription.applied(&ImageData::Empty);
        drop(subscription);
    }
    UIElement::invalidate_measure(image);
    UIElement::invalidate_render(image);
    if crate::live_tree::is_live_object(image)
        && let Some(source) = source_of(image)
    {
        initialize_image_source(image, &source);
    }
}

/// Uno `InitializeImageSource`: subscribes, passing the surface the image still draws.
/// Subscribing may run app code (a completed cache entry raises `BitmapImage.ImageOpened` at
/// once) that changed the source or took the image out of the tree, which by then has the
/// subscription it needs, if any.
fn initialize_image_source(image: &DependencyObject, source: &Strong<DependencyObject>) {
    let Some((version, shown, weak)) = image.class_data_mut::<ImageState, _>(|data| {
        data.subscription_version += 1;
        (data.subscription_version, data.current.clone(), data.self_weak.clone())
    }) else {
        return;
    };
    let link = new_link(&weak);
    let subscription = uno_imaging::subscribe(
        source,
        source_delivered,
        link_ctx(link),
        Some(release_link),
        shown.as_ref(),
        false,
    );
    let (current, current_version) = image
        .class_data::<ImageState, _>(|data| (data.current.clone(), data.subscription_version))
        .unwrap_or((None, 0));
    if current_version == version {
        let old = image
            .class_data_mut::<ImageState, _>(|data| data.subscription.replace(subscription))
            .flatten();
        drop(old);
        return;
    }
    if !same_surface(current.as_ref(), shown.as_ref()) {
        subscription.applied(&ImageData::Empty);
    }
    drop(subscription);
}

fn same_surface(a: Option<&Rc<ImageSurface>>, b: Option<&Rc<ImageSurface>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// The source delivered data: it is drawn at the next measure.
extern "C" fn source_delivered(ctx: *mut c_void, source: &DependencyObject, data: &ImageData) {
    if let Some(image) = image_for(ctx) {
        let version = BitmapImage::source_version(source);
        image.class_data_mut::<ImageState, _>(|state| state.pending = Some((data.clone(), version)));
        UIElement::invalidate_measure(&image);
        UIElement::invalidate_render(&image);
    }
}

fn source_of(image: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match image.get_value(PropertyIndex(PROP_IMAGE_SOURCE)) {
        Value::Object(source) if is_assignable_from(TypeIndex(TYPE_BITMAPIMAGE), source.type_index()) => {
            Some(source)
        }
        _ => None,
    }
}

fn enum_of(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

fn stretch(image: &DependencyObject) -> i64 {
    enum_of(image, PROP_IMAGE_STRETCH)
}

/// Uno `TryProcessPendingSource`: draws what the source delivered, tells the source it is
/// applied, and raises `ImageOpened` (once per source version) or `ImageFailed`.
fn process_pending(image: &DependencyObject) {
    let Some((data, version)) = image
        .class_data_mut::<ImageState, _>(|state| state.pending.take())
        .flatten()
    else {
        return;
    };
    // The sprite draws this from now on: what it drew before can go once nothing else draws it.
    let subscription = image
        .class_data_mut::<ImageState, _>(|state| state.subscription.take())
        .flatten();
    if let Some(subscription) = subscription {
        subscription.applied(&data);
        let displaced = image
            .class_data_mut::<ImageState, _>(|state| match &state.subscription {
                // Re-subscribed meanwhile (cannot happen from `applied`, which runs no app code).
                Some(_) => Some(subscription),
                None => {
                    state.subscription = Some(subscription);
                    None
                }
            })
            .flatten();
        drop(displaced);
    }
    match &data {
        ImageData::Surface { surface, .. } => {
            set_current(image, Some(Rc::clone(surface)));
            let first = image
                .class_data_mut::<ImageState, _>(|state| {
                    let first = state.image_opened_version != Some(version);
                    state.image_opened_version = Some(version);
                    first
                })
                .unwrap_or(false);
            if first {
                raise(image, EVENT_IMAGE_IMAGEOPENED);
            }
        }
        ImageData::Empty => set_current(image, None),
        ImageData::Error(_) => {
            // A source that failed shows nothing, not the image it had before (WinUI
            // CImageSource::FireImageFailed drops its surfaces).
            set_current(image, None);
            raise(image, EVENT_IMAGE_IMAGEFAILED);
        }
    }
}

/// Installs `surface` as what the image draws, starting the frame timer for an animated source.
fn set_current(image: &DependencyObject, surface: Option<Rc<ImageSurface>>) {
    let animation = surface
        .as_ref()
        .and_then(|surface| Some((surface.target(), surface.frames()?)))
        .filter(|(_, frames)| frames.len() > 1)
        .and_then(|(target, frames)| start_animation(image, &frames, target));
    image.class_data_mut::<ImageState, _>(|data| {
        data.current = surface;
        data.frame_index = 0;
        data.animation = animation;
    });
    UIElement::invalidate_render(image);
}

/// Starts to play `frames`, scaled to `target`. `None` without a dispatcher queue: the image then
/// shows the first picture of its surface.
fn start_animation(
    image: &DependencyObject,
    frames: &ImageFrames,
    target: Option<(u32, u32)>,
) -> Option<Animation> {
    let queue = DispatcherQueue::get_for_current_thread()?;
    let start_ns = queue.now_ns()?;
    let timing = AnimatedFrames::from_image_frames(frames);
    let weak = image.class_data::<ImageState, _>(|data| data.self_weak.clone())?;
    let timer = DispatcherQueueTimer::new();
    let first = timing.durations_ns().first().copied().unwrap_or(0);
    timer.set_interval(ticks(first)).ok()?;
    timer.start().ok()?;
    let mut player = WicAnimatedGifDecoder::new(target);
    let picture = player.decode_frame(frames, 0).ok()?;
    let id = new_link(&weak);
    timer.add_tick(animation_tick, link_ctx(id));
    Some(Animation {
        timing,
        start_ns,
        timer,
        link: id,
        player,
        picture,
    })
}

/// Makes frame `index` the shown one and returns whether that changed something. When it cannot be
/// decoded, the image keeps the frame it shows.
fn show_frame(state: &mut ImageState, index: usize) -> Result<bool, GfxError> {
    if state.frame_index == index {
        return Ok(false);
    }
    if let Some(animation) = &mut state.animation {
        let frames = state.current.as_ref().and_then(|surface| surface.frames()).ok_or(GfxError::Decode)?;
        let frame = u32::try_from(index).map_err(|_| GfxError::Decode)?;
        animation.picture = animation.player.decode_frame(&frames, frame)?;
    }
    state.frame_index = index;
    Ok(true)
}

fn ticks(ns: u64) -> i64 {
    i64::try_from(ns.div_ceil(NS_PER_TICK).max(1)).unwrap_or(i64::MAX)
}

/// Uno `AnimatedImageFrameProvider.OnTimerCallback`: show the frame for the current host time and
/// re-arm the timer for the next frame boundary (or stop once a finite loop count is played out).
extern "C" fn animation_tick(ctx: *mut c_void) {
    let Some(image) = image_for(ctx) else {
        return;
    };
    let Some(now) = DispatcherQueue::get_for_current_thread().and_then(|queue| queue.now_ns()) else {
        return;
    };
    let step = image
        .class_data_mut::<ImageState, _>(|data| {
            // A released surface has no file to decode from: the animation ends, with its pictures.
            if data.current.as_ref().is_none_or(|surface| surface.is_released()) {
                data.animation = None;
            }
            data.animation.as_ref().map(|animation| {
                let elapsed = now.saturating_sub(animation.start_ns);
                let frame = animation.timing.frame_at(elapsed);
                (frame, next_boundary(&animation.timing, elapsed))
            })
        })
        .flatten();
    let Some((frame, next)) = step else {
        return;
    };
    let shown = image
        .class_data_mut::<ImageState, _>(|data| show_frame(data, frame))
        .unwrap_or(Ok(false));
    if shown == Ok(true) {
        UIElement::invalidate_render(&image);
    }
    // A frame that cannot be decoded ends the animation.
    let next = next.filter(|_| shown.is_ok());
    image.class_data::<ImageState, _>(|data| {
        if let Some(animation) = &data.animation {
            match next {
                Some(due) => {
                    let _ = animation.timer.set_interval(ticks(due));
                }
                None => {
                    let _ = animation.timer.stop();
                }
            }
        }
    });
}

/// Time from `elapsed_ns` to the next frame change, or `None` when the animation has ended.
fn next_boundary(timing: &AnimatedFrames, elapsed_ns: u64) -> Option<u64> {
    let durations = timing.durations_ns();
    let total: u64 = durations.iter().sum();
    if total == 0 {
        return None;
    }
    if let Some(repeats) = timing.loop_count() {
        let plays = u64::from(repeats) + 1;
        if elapsed_ns >= total.saturating_mul(plays) {
            return None;
        }
    }
    let in_loop = elapsed_ns % total;
    let mut boundary = 0u64;
    for duration in durations {
        boundary += duration;
        if in_loop < boundary {
            return Some(boundary - in_loop);
        }
    }
    Some(total - in_loop)
}

fn raise(image: &DependencyObject, event: u32) {
    let mut args = RoutedEventArgs::new();
    let strong = image
        .class_data::<ImageState, _>(|data| data.self_weak.upgrade())
        .flatten();
    args.set_original_source(strong);
    raise_direct_event(image, EventIndex(event), &mut args);
}

/// The natural size (Uno `GetSourceSize`): the current surface's pixel size, or the size of what
/// the source released while nothing displayed it (so an auto-sized image does not collapse while
/// its source opens again); `None` before open.
fn natural_size(image: &DependencyObject) -> Option<(f64, f64)> {
    let current = image
        .class_data::<ImageState, _>(|data| data.current.as_ref().map(|surface| surface.size()))
        .flatten();
    let size = current.or_else(|| source_of(image).and_then(|source| BitmapImage::released_pixel_size(&source)))?;
    Some((f64::from(size.0), f64::from(size.1)))
}

/// Uno `SizeExtensions.AspectRatio`.
fn aspect_ratio(width: f64, height: f64) -> f64 {
    if width == f64::NEG_INFINITY {
        return -1.0;
    }
    if width == f64::INFINITY || width.is_nan() || width == 0.0 {
        return 1.0;
    }
    if height == f64::NEG_INFINITY {
        return -1.0;
    }
    if height == f64::INFINITY || height.is_nan() || height == 0.0 {
        return 1.0;
    }
    if height == 1.0 {
        return width;
    }
    width / height
}

/// Uno `ImageSizeHelper.BuildScale`.
pub(crate) fn build_scale(stretch: i64, destination: (f64, f64), source: (f64, f64)) -> (f64, f64) {
    if stretch == STRETCH_NONE {
        return (1.0, 1.0);
    }
    let mut scale = (destination.0 / source.0, destination.1 / source.1);
    if scale.0.is_infinite() {
        if scale.1.is_infinite() {
            return (1.0, 1.0);
        }
        scale.0 = scale.1;
    } else if scale.1.is_infinite() {
        scale.1 = scale.0;
    }
    match stretch {
        STRETCH_UNIFORM_TO_FILL => {
            let max = scale.0.max(scale.1);
            scale = (max, max);
        }
        STRETCH_UNIFORM => {
            let min = scale.0.min(scale.1);
            scale = (min, min);
        }
        _ => {}
    }
    (
        if scale.0.is_nan() { 1.0 } else { scale.0 },
        if scale.1.is_nan() { 1.0 } else { scale.1 },
    )
}

/// `MeasureOverride` (Uno `Image.MeasureOverride` + `ImageSizeHelper.AdjustSize`).
fn image_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    process_pending(element);
    let Some(natural) = natural_size(element) else {
        return SizeF::default();
    };
    let available_w = f64::from(available.width);
    let available_h = f64::from(available.height);
    let (mut width, mut height) = if available_w.is_infinite() && available_h.is_infinite() {
        natural
    } else {
        let scale = build_scale(stretch(element), (available_w, available_h), natural);
        (
            (natural.0 * scale.0).min(available_w),
            (natural.1 * scale.1).min(available_h),
        )
    };
    // "Always making sure the ret size isn't bigger than the available size for an image with a
    // fixed width or height."
    let set = |property: u32| matches!(element.get_value(PropertyIndex(property)), Value::F64(v) if !v.is_nan());
    if set(PROP_FRAMEWORKELEMENT_WIDTH) && width > available_w {
        width = available_w;
    }
    if set(PROP_FRAMEWORKELEMENT_HEIGHT) && height > available_h {
        height = available_h;
    }
    SizeF {
        width: width as f32,
        height: height as f32,
    }
}

/// Uno `ImageSizeHelper.MeasureSource`: the container size the image fills inside `final_size`.
fn measure_source(stretch: i64, final_size: (f64, f64), image: (f64, f64)) -> (f64, f64) {
    match stretch {
        STRETCH_UNIFORM_TO_FILL => {
            let child = aspect_ratio(image.0, image.1);
            let target = aspect_ratio(final_size.0, final_size.1);
            if child <= target {
                (final_size.0, final_size.0 / child)
            } else {
                (final_size.1 * child, final_size.1)
            }
        }
        STRETCH_UNIFORM => {
            let child = aspect_ratio(image.0, image.1);
            let target = aspect_ratio(final_size.0, final_size.1);
            if child <= target {
                (final_size.1 * child, final_size.1)
            } else {
                (final_size.0, final_size.0 / child)
            }
        }
        STRETCH_FILL => final_size,
        _ => image,
    }
}

/// `ArrangeOverride` (Uno `Image.ArrangeOverride`): the image fills `MeasureSource`'s container,
/// drawn at its layout-rounded size.
fn image_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let final_size = SizeF {
        width: final_rect.width,
        height: final_rect.height,
    };
    let Some(natural) = natural_size(element) else {
        set_sprite(element, SizeF::default());
        return final_size;
    };
    let (width, height) = measure_source(
        stretch(element),
        (f64::from(final_size.width), f64::from(final_size.height)),
        natural,
    );
    let container = SizeF {
        width: width as f32,
        height: height as f32,
    };
    set_sprite(
        element,
        SizeF {
            width: UIElement::layout_round(element, container.width),
            height: UIElement::layout_round(element, container.height),
        },
    );
    container
}

fn set_sprite(element: &DependencyObject, sprite: SizeF) {
    let changed = element
        .class_data_mut::<ImageState, _>(|data| {
            let changed = data.sprite != sprite;
            data.sprite = sprite;
            changed
        })
        .unwrap_or(false);
    if changed {
        UIElement::invalidate_render(element);
    }
}

fn nine_grid(image: &DependencyObject) -> Thickness {
    match image.get_value(PropertyIndex(PROP_IMAGE_NINEGRID)) {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        _ => Thickness::default(),
    }
}

/// Draws the current frame stretched to the sprite size (Uno `CompositionSurfaceBrush.TryPaint`
/// with the `Image`'s scale `TransformMatrix`: a linear-sampled `DrawImage` under a scale), or a
/// nine-slice when `NineGrid` is set.
fn image_record(element: &DependencyObject, session: &mut dyn DrawingSession, factory: &dyn DrawingFactory) {
    let Some((frame, sprite)) = element
        .class_data::<ImageState, _>(|data| {
            let surface = data.current.as_ref().filter(|surface| !surface.is_released())?;
            let frame = match &data.animation {
                Some(animation) => Arc::clone(&animation.picture),
                None => surface.first_picture()?,
            };
            Some((frame, data.sprite))
        })
        .flatten()
    else {
        return;
    };
    let (pixel_w, pixel_h) = (frame.width() as f32, frame.height() as f32);
    if !(sprite.width > 0.0 && sprite.height > 0.0 && pixel_w > 0.0 && pixel_h > 0.0) {
        return;
    }
    let monochrome = element
        .class_data::<ImageState, _>(|data| data.monochrome)
        .flatten();
    let tint = monochrome.and_then(|color| factory.create_tint_color_filter(color).ok());
    if let Some(filter) = &tint {
        session.save_layer_color_filter(filter.as_ref());
    }
    let grid = nine_grid(element);
    if grid != Thickness::default() {
        let center = RectF {
            x: grid.left as f32,
            y: grid.top as f32,
            width: (pixel_w - (grid.left + grid.right) as f32).max(0.0),
            height: (pixel_h - (grid.top + grid.bottom) as f32).max(0.0),
        };
        let dst = RectF {
            x: 0.0,
            y: 0.0,
            width: sprite.width,
            height: sprite.height,
        };
        session.draw_image_nine_slice(frame.as_ref(), center, dst, false);
    } else {
        let full = RectF {
            x: 0.0,
            y: 0.0,
            width: pixel_w,
            height: pixel_h,
        };
        session.save();
        session.scale(sprite.width / pixel_w, sprite.height / pixel_h);
        session.draw_image(frame.as_ref(), full, full, ImageSampling::Linear, 1.0);
        session.restore();
    }
    if tint.is_some() {
        session.restore();
    }
}

/// Uno `Image.OnLoaded`: an image entering the live tree subscribes to its source again. A source
/// that kept its data delivers it at once; one that released it decodes it again.
pub(crate) fn on_enter_live_tree(element: &DependencyObject) {
    if !is_assignable_from(TypeIndex(TYPE_IMAGE), element.type_index()) {
        return;
    }
    let subscribed = element
        .class_data::<ImageState, _>(|data| data.subscription.is_some())
        .unwrap_or(true);
    if !subscribed && let Some(source) = source_of(element) {
        initialize_image_source(element, &source);
    }
}

/// Uno `Image.OnUnloaded`: the subscription is released so the source can let go of its pixels
/// once they have waited; the image keeps the surface it draws (it is not drawn off the tree, and
/// an image back in time still has it). Data not yet drawn is dropped.
pub(crate) fn on_leave_live_tree(element: &DependencyObject) {
    if !is_assignable_from(TypeIndex(TYPE_IMAGE), element.type_index()) {
        return;
    }
    let subscription = element
        .class_data_mut::<ImageState, _>(|data| {
            data.pending = None;
            data.animation = None;
            data.frame_index = 0;
            data.subscription_version += 1;
            data.subscription.take()
        })
        .flatten();
    drop(subscription);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Image`.
pub struct Image;

impl Image {
    /// `Image.ImageOpened` (direct event).
    pub const IMAGE_OPENED: EventIndex = EventIndex(EVENT_IMAGE_IMAGEOPENED);
    /// `Image.ImageFailed` (direct event).
    pub const IMAGE_FAILED: EventIndex = EventIndex(EVENT_IMAGE_IMAGEFAILED);

    /// The class vtable, for base chaining and activation.
    pub const fn class_vtable() -> &'static ClassVTable {
        &IMAGE_VTABLE
    }

    /// Creates an `Image`.
    pub fn create() -> Strong<DependencyObject> {
        create_image(TypeIndex(TYPE_IMAGE))
    }

    /// The still picture or the opened animated file that the image draws (`None` before open, after a
    /// failure, or once its source released it).
    pub fn frames(image: &DependencyObject) -> Option<Rc<ImageFrames>> {
        image
            .class_data::<ImageState, _>(|data| data.current.as_ref().and_then(|surface| surface.frames()))
            .flatten()
    }

    /// The surface the image draws (Uno `_currentSurface`), kept while it is off the tree.
    pub fn current_surface(image: &DependencyObject) -> Option<Rc<ImageSurface>> {
        image.class_data::<ImageState, _>(|data| data.current.clone()).flatten()
    }

    /// The index of the frame the image draws (0 for a still image).
    pub fn frame_index(image: &DependencyObject) -> usize {
        image.class_data::<ImageState, _>(|data| data.frame_index).unwrap_or(0)
    }

    /// The layout-rounded size the image is drawn at.
    pub fn drawn_size(image: &DependencyObject) -> SizeF {
        image.class_data::<ImageState, _>(|data| data.sprite).unwrap_or_default()
    }

    /// Uno `Image.MonochromeColor`: tints the drawn image with `color` (ARGB), or `None` to draw
    /// the image untinted. Not an API-model property (Uno's internal surface tint).
    pub fn set_monochrome_color(image: &DependencyObject, color: Option<uno_gfx::Color>) {
        let changed = image
            .class_data_mut::<ImageState, _>(|data| {
                let changed = data.monochrome != color;
                data.monochrome = color;
                changed
            })
            .unwrap_or(false);
        if changed {
            UIElement::invalidate_render(image);
        }
    }

    /// The current `MonochromeColor`, if set.
    pub fn monochrome_color(image: &DependencyObject) -> Option<uno_gfx::Color> {
        image.class_data::<ImageState, _>(|data| data.monochrome).flatten()
    }
}

#[cfg(test)]
mod tests {
    use std::any::Any;

    use uno_gfx::{FrameDecoder, FrameRule, ImageEncoderDecoder};
    use uno_host::HostCallbacks;

    use super::*;

    thread_local! {
        static DECODES: Cell<u32> = const { Cell::new(0) };
        static CLOSED: Cell<bool> = const { Cell::new(false) };
    }

    struct Pixel;

    impl uno_gfx::Image for Pixel {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn width(&self) -> u32 {
            1
        }
        fn height(&self) -> u32 {
            1
        }
        fn copy_pixels(&self, destination: &mut [u8]) {
            destination.fill(0xFF);
        }
    }

    struct Frames;

    impl FrameDecoder for Frames {
        fn decode_frame(
            &self,
            _: u32,
            _: Option<(u32, &dyn uno_gfx::Image)>,
        ) -> Result<Arc<dyn uno_gfx::Image>, GfxError> {
            DECODES.set(DECODES.get() + 1);
            Ok(Arc::new(Pixel))
        }
    }

    impl Drop for Frames {
        fn drop(&mut self) {
            CLOSED.set(true);
        }
    }

    /// Any bytes are an image with three frames of 100 ms.
    struct Decoder;

    impl ImageEncoderDecoder for Decoder {
        fn decode(&self, _: &[u8]) -> Result<ImageFrames, GfxError> {
            let rule = FrameRule { required: None, restore_previous: false };
            ImageFrames::animated(Arc::new(Pixel), vec![100; 3], None, vec![rule; 3], Box::new(Frames))
        }
        fn decode_header(&self, _: &[u8]) -> Result<(u32, u32, u32), GfxError> {
            Ok((1, 1, 3))
        }
        fn encode_png(&self, _: &dyn uno_gfx::Image) -> Result<Vec<u8>, GfxError> {
            Err(GfxError::PngEncode)
        }
    }

    extern "C" fn no_wake(_: *mut c_void) {}

    /// The subscription of an `Image` keeps its surface from being released, so the surface is given
    /// to the `Image` without one here.
    #[test]
    fn a_tick_that_finds_a_released_surface_ends_the_animation() {
        const MS: u64 = 1_000_000;
        let callbacks = HostCallbacks { ctx: std::ptr::null_mut(), wake: no_wake, request_frame: no_wake };
        let queue = DispatcherQueue::create_on_current_thread(callbacks);
        uno_imaging::install_image_decoder(Box::new(Decoder));
        let source = BitmapImage::create();
        BitmapImage::set_source(&source, b"any");
        queue.pump(0).expect("pump");
        let surface = BitmapImage::image_data(&source).surface().cloned().expect("a surface");

        let image = Image::create();
        set_current(&image, Some(Rc::clone(&surface)));
        queue.pump(100 * MS).expect("pump");
        assert_eq!((Image::frame_index(&image), DECODES.get()), (1, 1), "it plays");

        drop(source);
        assert!(surface.is_released() && CLOSED.get(), "the source releases what it owns when it is dropped");
        queue.pump(200 * MS).expect("pump");
        assert_eq!((Image::frame_index(&image), DECODES.get()), (1, 1), "nothing is decoded");
        assert!(image.class_data::<ImageState, _>(|data| data.animation.is_none()).unwrap_or(false), "it has ended");
        assert_eq!(queue.next_wake(), Some(1_000 * MS), "only the wait that the source began is left");
        uno_imaging::uninstall_image_decoder();
    }
}

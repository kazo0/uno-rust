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
//! A source's `ImageOpened` marks the image pending and re-measures it; the next measure takes
//! the decoded frames and raises the element's `ImageOpened` (Uno `TryProcessPendingSource`).
//! Leaving the live tree releases the frames the image holds (Uno `OnUnloaded`); measuring again
//! takes them back from the source without a second `ImageOpened`.
//!
//! A multi-frame source animates on a `DispatcherQueueTimer`: each tick reads the host time of the
//! current pump (`DispatcherQueue::now_ns`), maps the elapsed time to a frame
//! (`AnimatedFrames::frame_at`) and re-arms the timer for the next frame boundary. No clock is
//! read here (D-18); the headless host advances a fake clock.
//!
//! `NineGrid` draws a nine-slice (WinUI `CImageBase` nine-grid rendering); Uno's Skia `Image`
//! does not implement it (`[NotImplemented("__SKIA__")]`).
//!
//! `OnCreateAutomationPeer` returns an `ImageAutomationPeer` (`image_automation_peer`).

mod image_automation_peer;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueueTimer};
use uno_gfx::{DrawingFactory, DrawingSession, ImageFrames, ImageSampling, PointF, RectF};
use uno_imaging::{AnimatedFrames, BitmapImage, ImageFailedEventArgs, ImageHandlerToken};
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

/// What the source reported since the last measure (Uno `_pendingImageData`).
#[derive(Clone, Debug, PartialEq)]
enum Pending {
    Opened,
    Failed(String),
}

/// A running multi-frame animation (Uno `AnimatedImageFrameProvider`).
struct Animation {
    timing: AnimatedFrames,
    /// Host time the animation started at (the pump time when the frames were taken).
    start_ns: u64,
    timer: DispatcherQueueTimer,
    /// The tick handler's link id, released with the animation.
    link: u64,
}

impl Drop for Animation {
    fn drop(&mut self) {
        release_link(link_ctx(self.link));
    }
}

/// Class data of an `Image`.
struct ImageData {
    self_weak: Weak<DependencyObject>,
    /// The source the handlers are registered on, with the link id they carry.
    source: Option<SourceLink>,
    pending: Option<Pending>,
    /// The decoded frames the image draws (Uno `_currentSurface`).
    frames: Option<Rc<ImageFrames>>,
    frame_index: usize,
    /// The layout-rounded drawn size (`_imageSprite.Size`).
    sprite: SizeF,
    animation: Option<Animation>,
    /// Uno `Image.MonochromeColor` (used by `BitmapIcon.ShowAsMonochrome`): the image is drawn
    /// through a tint colour filter.
    monochrome: Option<uno_gfx::Color>,
}

struct SourceLink {
    source: Weak<DependencyObject>,
    opened: ImageHandlerToken,
    failed: ImageHandlerToken,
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
    image.set_class_data(ImageData {
        self_weak: image.downgrade(),
        source: None,
        pending: None,
        frames: None,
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

/// Uno `OnSourceChanged`: the old image is cleared at once (WinUI does not wait for the new one),
/// the old source's handlers are removed and the new source is subscribed. A source that already
/// opened is delivered on the next measure.
fn on_source_changed(image: &DependencyObject, new_value: &Value) {
    let old = image
        .class_data_mut::<ImageData, _>(|data| {
            data.pending = None;
            data.frames = None;
            data.frame_index = 0;
            data.animation = None;
            data.source.take()
        })
        .flatten();
    if let Some(link) = old
        && let Some(source) = link.source.upgrade()
    {
        BitmapImage::remove_image_handler(&source, link.opened);
        BitmapImage::remove_image_handler(&source, link.failed);
    }
    if let Value::Object(source) = new_value
        && is_assignable_from(TypeIndex(TYPE_BITMAPIMAGE), source.type_index())
        && let Some(weak) = image.class_data::<ImageData, _>(|data| data.self_weak.clone())
    {
        let opened_id = new_link(&weak);
        let failed_id = new_link(&weak);
        let opened = BitmapImage::add_image_opened_handler(
            source,
            source_opened,
            link_ctx(opened_id),
            Some(release_link),
        );
        let failed = BitmapImage::add_image_failed_handler(
            source,
            source_failed,
            link_ctx(failed_id),
            Some(release_link),
        );
        let already_open = BitmapImage::image_frames(source).is_some();
        image.class_data_mut::<ImageData, _>(|data| {
            data.source = Some(SourceLink {
                source: source.downgrade(),
                opened,
                failed,
            });
            if already_open {
                data.pending = Some(Pending::Opened);
            }
        });
    }
    UIElement::invalidate_measure(image);
    UIElement::invalidate_render(image);
}

extern "C" fn source_opened(ctx: *mut c_void, _sender: &DependencyObject) {
    if let Some(image) = image_for(ctx) {
        set_pending(&image, Pending::Opened);
    }
}

extern "C" fn source_failed(ctx: *mut c_void, _sender: &DependencyObject, args: &ImageFailedEventArgs) {
    if let Some(image) = image_for(ctx) {
        set_pending(&image, Pending::Failed(args.error_message().to_string()));
    }
}

fn set_pending(image: &DependencyObject, pending: Pending) {
    image.class_data_mut::<ImageData, _>(|data| data.pending = Some(pending));
    UIElement::invalidate_measure(image);
    UIElement::invalidate_render(image);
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

/// Uno `TryProcessPendingSource`: takes the frames the source delivered and raises `ImageOpened`,
/// or drops the image and raises `ImageFailed`. An image that released its frames (it left the
/// live tree) takes them back silently.
fn process_pending(image: &DependencyObject) {
    let pending = image
        .class_data_mut::<ImageData, _>(|data| data.pending.take())
        .flatten();
    let source = source_of(image);
    match pending {
        Some(Pending::Opened) => {
            let frames = source.as_ref().and_then(|source| BitmapImage::image_frames(source));
            let opened = frames.is_some();
            set_frames(image, frames);
            if opened {
                raise(image, EVENT_IMAGE_IMAGEOPENED);
            }
        }
        Some(Pending::Failed(_message)) => {
            set_frames(image, None);
            raise(image, EVENT_IMAGE_IMAGEFAILED);
        }
        None => {
            let holds = image
                .class_data::<ImageData, _>(|data| data.frames.is_some())
                .unwrap_or(false);
            if !holds
                && let Some(frames) = source.as_ref().and_then(|source| BitmapImage::image_frames(source))
            {
                set_frames(image, Some(frames));
            }
        }
    }
}

/// Installs `frames` as what the image draws, starting the frame timer for an animated source.
fn set_frames(image: &DependencyObject, frames: Option<Rc<ImageFrames>>) {
    let animation = frames
        .as_ref()
        .filter(|frames| frames.frames().len() > 1)
        .and_then(|frames| start_animation(image, frames));
    image.class_data_mut::<ImageData, _>(|data| {
        data.frames = frames;
        data.frame_index = 0;
        data.animation = animation;
    });
    UIElement::invalidate_render(image);
}

fn start_animation(image: &DependencyObject, frames: &ImageFrames) -> Option<Animation> {
    let queue = DispatcherQueue::get_for_current_thread()?;
    let start_ns = queue.now_ns()?;
    let timing = AnimatedFrames::from_image_frames(frames);
    let weak = image.class_data::<ImageData, _>(|data| data.self_weak.clone())?;
    let timer = DispatcherQueueTimer::new();
    let first = timing.durations_ns().first().copied().unwrap_or(0);
    timer.set_interval(ticks(first)).ok()?;
    timer.start().ok()?;
    let id = new_link(&weak);
    timer.add_tick(animation_tick, link_ctx(id));
    Some(Animation {
        timing,
        start_ns,
        timer,
        link: id,
    })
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
        .class_data::<ImageData, _>(|data| {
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
    let changed = image
        .class_data_mut::<ImageData, _>(|data| {
            let changed = data.frame_index != frame;
            data.frame_index = frame;
            changed
        })
        .unwrap_or(false);
    if changed {
        UIElement::invalidate_render(&image);
    }
    image.class_data::<ImageData, _>(|data| {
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
        .class_data::<ImageData, _>(|data| data.self_weak.upgrade())
        .flatten();
    args.set_original_source(strong);
    raise_direct_event(image, EventIndex(event), &mut args);
}

/// The natural size: the current frames' pixel size (Uno `GetSourceSize`), `None` before open.
fn natural_size(image: &DependencyObject) -> Option<(f64, f64)> {
    image
        .class_data::<ImageData, _>(|data| {
            data.frames.as_ref().map(|frames| {
                let frame = &frames.frames()[0];
                (f64::from(frame.width()), f64::from(frame.height()))
            })
        })
        .flatten()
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
        .class_data_mut::<ImageData, _>(|data| {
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
    let Some((frames, index, sprite)) = element
        .class_data::<ImageData, _>(|data| data.frames.clone().map(|frames| (frames, data.frame_index, data.sprite)))
        .flatten()
    else {
        return;
    };
    let Some(frame) = frames.frames().get(index).or_else(|| frames.frames().first()) else {
        return;
    };
    let (pixel_w, pixel_h) = (frame.width() as f32, frame.height() as f32);
    if !(sprite.width > 0.0 && sprite.height > 0.0 && pixel_w > 0.0 && pixel_h > 0.0) {
        return;
    }
    let monochrome = element
        .class_data::<ImageData, _>(|data| data.monochrome)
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

/// Uno `Image.OnUnloaded`: an image leaving the live tree releases the frames it holds and stops
/// animating; it takes them back from its source when measured again.
pub(crate) fn on_leave_live_tree(element: &DependencyObject) {
    if !is_assignable_from(TypeIndex(TYPE_IMAGE), element.type_index()) {
        return;
    }
    let released = element
        .class_data_mut::<ImageData, _>(|data| {
            data.animation = None;
            data.frame_index = 0;
            data.frames.take().is_some()
        })
        .unwrap_or(false);
    if released {
        UIElement::invalidate_measure(element);
    }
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

    /// The decoded frames the image currently draws (`None` before open, after a failure, or
    /// once it left the live tree).
    pub fn frames(image: &DependencyObject) -> Option<Rc<ImageFrames>> {
        image.class_data::<ImageData, _>(|data| data.frames.clone()).flatten()
    }

    /// The index of the frame the image draws (0 for a still image).
    pub fn frame_index(image: &DependencyObject) -> usize {
        image.class_data::<ImageData, _>(|data| data.frame_index).unwrap_or(0)
    }

    /// The layout-rounded size the image is drawn at.
    pub fn drawn_size(image: &DependencyObject) -> SizeF {
        image.class_data::<ImageData, _>(|data| data.sprite).unwrap_or_default()
    }

    /// Uno `Image.MonochromeColor`: tints the drawn image with `color` (ARGB), or `None` to draw
    /// the image untinted. Not an API-model property (Uno's internal surface tint).
    pub fn set_monochrome_color(image: &DependencyObject, color: Option<uno_gfx::Color>) {
        let changed = image
            .class_data_mut::<ImageData, _>(|data| {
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
        image.class_data::<ImageData, _>(|data| data.monochrome).flatten()
    }
}

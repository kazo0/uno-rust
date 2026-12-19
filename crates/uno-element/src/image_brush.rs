//! `Microsoft.UI.Xaml.Media.ImageBrush` (and its abstract base `TileBrush`): paints an
//! `ImageSource` over an element's area with `Stretch` and `AlignmentX`/`AlignmentY` (LAYT-08,
//! LAYT-09).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagebrush.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/tilebrush.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageBrush.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageBrush.crossruntime.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionSurfaceBrush.skia.cs
//! Implements: Microsoft.UI.Xaml.Media.ImageBrush, Microsoft.UI.Xaml.Media.TileBrush
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_ImageBrush.cs
//!
//! `TileBrush` defaults are `Stretch.Fill` and `AlignmentX/Y.Center`. The brush subscribes to its
//! source as soon as it is set (Uno `SubscribeWeakly`; the source never keeps the brush alive and
//! dropping the brush ends the subscription): each delivery is what the brush draws (Uno
//! `ImageDataCache`), raises the brush's `ImageOpened` or `ImageFailed` and repaints every owner
//! (`brush_paint::notify_brush_changed`, Uno `OnSourceOpened` -> `OnInvalidateRender`). A new
//! source draws nothing until it delivers, as on WinUI where a brush draws its source's surface.
//! The source's invalidation (a new `UriSource`) also repaints the owners (Uno
//! `RegisterInvalidated`). Painting is Uno's `CompositionSurfaceBrush.TryPaint`: the image
//! is placed in the painted bounds by `GetArrangedImageRect` (stretch, then alignment), the
//! `RelativeTransform` is applied in bounds-relative units, and the image is drawn with linear
//! sampling and `Brush.Opacity`. Uno ignores `Brush.Transform` for an `ImageBrush`
//! (`SynchronizeCompositionBrush` sets only `RelativeTransform`), and so does this port.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;

use uno_base::{Strong, Weak};
use uno_gfx::RectF;
use uno_imaging::{ImageData, Subscription};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_IMAGEBRUSH_IMAGEFAILED, EVENT_IMAGEBRUSH_IMAGEOPENED, PROP_BRUSH_RELATIVETRANSFORM,
    PROP_IMAGEBRUSH_IMAGESOURCE, PROP_TILEBRUSH_ALIGNMENTX, PROP_TILEBRUSH_ALIGNMENTY,
    PROP_TILEBRUSH_STRETCH, TYPE_BITMAPIMAGE, TYPE_IMAGEBRUSH, TYPE_TILEBRUSH,
};
use uno_props::{Brush, ClassVTable, DependencyObject, PropertyChange, Value};

use crate::brush_paint::{
    BrushClassData, ImagePaint, Paint, brush_property_changed, drain_brush_data,
    install_brush_data, notify_brush_changed,
};
use crate::event_manager::raise_direct_event;
use crate::image::{STRETCH_FILL, STRETCH_UNIFORM, STRETCH_UNIFORM_TO_FILL};
use crate::routed_event::EventIndex;
use crate::routed_event_args::RoutedEventArgs;
use crate::transform::{Transform, mat3x2_mul};

/// `AlignmentX.Center` / `AlignmentY.Center` (enum value 1).
const ALIGNMENT_CENTER: i64 = 1;

static TILE_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TILEBRUSH),
    base: Some(Brush::class_vtable()),
    default_value: Some(tile_brush_default_value),
    on_property_changed: Some(brush_property_changed),
    drain_class_data: Some(drain_brush_data),
    ..ClassVTable::EMPTY
};

static IMAGE_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_IMAGEBRUSH),
    base: Some(&TILE_BRUSH_VTABLE),
    create: Some(create_image_brush),
    default_value: Some(tile_brush_default_value),
    on_property_changed: Some(image_brush_property_changed),
    drain_class_data: Some(drain_brush_data),
    ..ClassVTable::EMPTY
};

/// The source an `ImageBrush` listens to.
pub(crate) struct ImageBrushLink {
    source: Weak<DependencyObject>,
    /// Ends on drop, with the brush.
    subscription: Option<Subscription>,
    invalidated: u64,
    /// What the source delivered last: what the brush draws (Uno `ImageDataCache`).
    delivered: ImageData,
}

impl Drop for ImageBrushLink {
    fn drop(&mut self) {
        if let Some(source) = self.source.upgrade() {
            uno_imaging::remove_invalidated_handler(&source, self.invalidated);
        }
    }
}

thread_local! {
    /// Link id -> brush, for the `extern "C"` source handlers.
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn new_link(brush: &Weak<DependencyObject>) -> *mut c_void {
    let id = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    LINKS.with(|links| links.borrow_mut().push((id, brush.clone())));
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn brush_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, brush)| brush.upgrade())
    })
}

extern "C" fn release_link(ctx: *mut c_void) {
    let id = ctx.addr() as u64;
    let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(link, _)| *link != id));
}

fn create_image_brush(type_index: TypeIndex) -> Strong<DependencyObject> {
    let brush = DependencyObject::with_type(type_index, &IMAGE_BRUSH_VTABLE);
    install_brush_data(&brush);
    brush
}

/// `TileBrush` defaults (Uno `TileBrush` metadata, `When_TileBrush_Defaults_Preserved`).
fn tile_brush_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_TILEBRUSH_STRETCH => Some(Value::Enum(STRETCH_FILL)),
        PROP_TILEBRUSH_ALIGNMENTX | PROP_TILEBRUSH_ALIGNMENTY => Some(Value::Enum(ALIGNMENT_CENTER)),
        _ => Brush::class_vtable()
            .default_value
            .and_then(|hook| hook(object, property)),
    }
}

/// Uno `OnSourceChangedPartial`: the new source draws nothing until it delivers; the brush
/// subscribes to it. Subscribing may run app code (a cached open raises `ImageOpened` at once)
/// that set another `ImageSource`, subscribed to by then.
fn image_brush_property_changed(object: &DependencyObject, change: &PropertyChange) {
    brush_property_changed(object, change);
    if change.property.0 != PROP_IMAGEBRUSH_IMAGESOURCE {
        return;
    }
    let old = object
        .class_data_mut::<BrushClassData, _>(|data| {
            data.image_version += 1;
            data.image_link.take()
        })
        .flatten();
    drop(old);
    let Value::Object(source) = &change.new_value else {
        return;
    };
    if !is_assignable_from(TypeIndex(TYPE_BITMAPIMAGE), source.type_index()) {
        return;
    }
    let Some((weak, version)) =
        object.class_data::<BrushClassData, _>(|data| (data.self_weak.clone(), data.image_version))
    else {
        return;
    };
    let invalidated =
        uno_imaging::add_invalidated_handler(source, source_invalidated, new_link(&weak), Some(release_link));
    object.class_data_mut::<BrushClassData, _>(|data| {
        data.image_link = Some(ImageBrushLink {
            source: source.downgrade(),
            subscription: None,
            invalidated,
            delivered: ImageData::Empty,
        });
    });
    let subscription =
        uno_imaging::subscribe(source, source_delivered, new_link(&weak), Some(release_link), None, true);
    let unused = object
        .class_data_mut::<BrushClassData, _>(|data| match &mut data.image_link {
            Some(link) if data.image_version == version => {
                link.subscription = Some(subscription);
                None
            }
            _ => Some(subscription),
        })
        .flatten();
    drop(unused);
}

/// Uno `OnSourceOpened`: what the source delivered is what the brush draws.
extern "C" fn source_delivered(ctx: *mut c_void, source: &DependencyObject, data: &ImageData) {
    let Some(brush) = brush_for(ctx) else {
        return;
    };
    let current = brush
        .class_data_mut::<BrushClassData, _>(|state| match &mut state.image_link {
            Some(link) if link.source.upgrade().is_some_and(|linked| std::ptr::eq(&*linked, source)) => {
                link.delivered = data.clone();
                true
            }
            _ => false,
        })
        .unwrap_or(false);
    if !current {
        return;
    }
    if data.is_error() {
        raise(&brush, EVENT_IMAGEBRUSH_IMAGEFAILED);
    } else {
        raise(&brush, EVENT_IMAGEBRUSH_IMAGEOPENED);
    }
    notify_brush_changed(&brush);
}

/// Uno `RegisterInvalidated(OnInvalidateRender)`.
extern "C" fn source_invalidated(ctx: *mut c_void) {
    if let Some(brush) = brush_for(ctx) {
        notify_brush_changed(&brush);
    }
}

fn raise(brush: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(brush.clone()));
    raise_direct_event(brush, EventIndex(event), &mut args);
}

fn enum_of(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

/// Uno `ImageBrush.GetArrangedImageSize` (the stretch, in `f64` as Uno computes it).
fn arranged_size(stretch: i64, source: (f64, f64), target: (f64, f64)) -> (f64, f64) {
    let source_ratio = aspect(source);
    let target_ratio = aspect(target);
    match stretch {
        STRETCH_FILL => target,
        STRETCH_UNIFORM => {
            if target_ratio > source_ratio {
                (source.0 * target.1 / source.1, target.1)
            } else {
                (target.0, source.1 * target.0 / source.0)
            }
        }
        STRETCH_UNIFORM_TO_FILL => {
            if target_ratio < source_ratio {
                (source.0 * target.1 / source.1, target.1)
            } else {
                (target.0, source.1 * target.0 / source.0)
            }
        }
        _ => source,
    }
}

/// Uno `SizeExtensions.AspectRatio` for the finite sizes a paint sees.
fn aspect((width, height): (f64, f64)) -> f64 {
    if width == 0.0 || height == 0.0 {
        return 1.0;
    }
    width / height
}

/// `Left`/`Top` = 0, `Center` = 0.5, `Right`/`Bottom` = 1 (Uno `GetArrangedImageLocation`).
fn alignment_ratio(alignment: i64) -> f64 {
    match alignment {
        0 => 0.0,
        2 => 1.0,
        _ => 0.5,
    }
}

/// What the brush paints over `bounds`: its source's first frame, placed by stretch and alignment
/// (Uno `CompositionSurfaceBrush.TryPaint`), or nothing before the source opens.
pub(crate) fn paint(brush: &DependencyObject, bounds: RectF) -> Option<Paint> {
    let frames = drawn_surface(brush)?.frames()?;
    let image = Arc::clone(frames.frames().first()?);
    let source_size = (f64::from(image.width()), f64::from(image.height()));
    if bounds.width <= 0.0 || bounds.height <= 0.0 || source_size.0 <= 0.0 || source_size.1 <= 0.0 {
        return None;
    }
    let target = (f64::from(bounds.width), f64::from(bounds.height));
    let size = arranged_size(enum_of(brush, PROP_TILEBRUSH_STRETCH), source_size, target);
    if size.0 <= 0.0 || size.1 <= 0.0 {
        return None;
    }
    let x = f64::from(bounds.x) + (target.0 - size.0) * alignment_ratio(enum_of(brush, PROP_TILEBRUSH_ALIGNMENTX));
    let y = f64::from(bounds.y) + (target.1 - size.1) * alignment_ratio(enum_of(brush, PROP_TILEBRUSH_ALIGNMENTY));
    // scale(area / source) * translate(area origin) [* scale(bounds)^-1 * RelativeTransform *
    // scale(bounds)], row-vector order as Uno builds it.
    let mut matrix = [
        (size.0 / source_size.0) as f32,
        0.0,
        0.0,
        (size.1 / source_size.1) as f32,
        x as f32,
        y as f32,
    ];
    if let Value::Object(relative) = brush.get_value(PropertyIndex(PROP_BRUSH_RELATIVETRANSFORM))
        && Transform::is_transform(&relative)
    {
        let (w, h) = (bounds.width, bounds.height);
        let to_unit = [1.0 / w, 0.0, 0.0, 1.0 / h, 0.0, 0.0];
        let from_unit = [w, 0.0, 0.0, h, 0.0, 0.0];
        matrix = mat3x2_mul(&mat3x2_mul(&mat3x2_mul(&matrix, &to_unit), &Transform::matrix(&relative)), &from_unit);
    }
    Some(Paint::Image(ImagePaint {
        image,
        matrix,
        opacity: Brush::opacity(brush) as f32,
    }))
}

/// The surface the brush draws (Uno `CompositionSurfaceBrush.Surface`).
fn drawn_surface(brush: &DependencyObject) -> Option<std::rc::Rc<uno_imaging::ImageSurface>> {
    brush
        .class_data::<BrushClassData, _>(|data| {
            data.image_link
                .as_ref()
                .and_then(|link| link.delivered.surface().cloned())
        })
        .flatten()
}

/// Entry points for `Microsoft.UI.Xaml.Media.ImageBrush`.
pub struct ImageBrush;

impl ImageBrush {
    /// `ImageBrush.ImageOpened` (direct event on the brush).
    pub const IMAGE_OPENED: EventIndex = EventIndex(EVENT_IMAGEBRUSH_IMAGEOPENED);
    /// `ImageBrush.ImageFailed` (direct event on the brush).
    pub const IMAGE_FAILED: EventIndex = EventIndex(EVENT_IMAGEBRUSH_IMAGEFAILED);

    /// The class vtable, for activation.
    pub const fn class_vtable() -> &'static ClassVTable {
        &IMAGE_BRUSH_VTABLE
    }

    /// The abstract `TileBrush` base vtable.
    pub const fn tile_brush_class_vtable() -> &'static ClassVTable {
        &TILE_BRUSH_VTABLE
    }

    /// Creates an `ImageBrush`.
    pub fn create() -> Strong<DependencyObject> {
        create_image_brush(TypeIndex(TYPE_IMAGEBRUSH))
    }

    /// The surface the brush draws (Uno `CompositionSurfaceBrush.Surface`): what its source
    /// delivered last, `None` before the source delivers a surface.
    pub fn drawn_surface(brush: &DependencyObject) -> Option<std::rc::Rc<uno_imaging::ImageSurface>> {
        drawn_surface(brush)
    }
}

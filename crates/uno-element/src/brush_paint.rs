//! Brush painting and live brush invalidation (LAYT-08): the record-time conversion from a XAML
//! brush to a `uno-gfx` color or shader, and the brush -> owner link that repaints every element
//! using a shared brush when the brush changes.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/brushes/Brush.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Brush.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_SolidColorBrush_UITest.cs
//!
//! Uno's `Brush.RegisterInvalidateRender` keeps a weak handler list per brush and calls it from
//! `OnPropertyChanged2`; WinUI's `CBrush::NWPropagateDirtyFlag` marks the brush's owners render
//! dirty. Here each (owner, brush) pair registers ONE observer on the brush through the existing
//! type-erased `register_property_changed_callback` list (`ANY_PROPERTY`, an `extern "C"` function
//! and a context id, no closures). The id names a link in a thread-local table that holds the owner
//! weakly, so a shared brush never keeps an element alive (T-03-44). A brush change only marks the
//! owner render-dirty (no borrow held across the observer call, ADR 0003, T-03-43): the next frame
//! re-records that element alone, with no layout pass and no element or visual recreated.
//!
//! Owners register from the frame's visual sync (live elements only) and unregister when the brush
//! property is replaced or the element leaves the live tree. The first owner of a brush connects
//! it and the last one disconnects it (`XamlCompositionBrushBase.OnConnected`/`OnDisconnected`).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;

use uno_base::{Strong, Weak};
use uno_composition::CompositionBrush;
use uno_gfx::{
    ClipOp, DrawingFactory, DrawingSession, GradientTileMode, Image, ImageSampling, RectF, RoundRect,
    Shader,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BRUSH_RELATIVETRANSFORM,
    PROP_CONTROL_BACKGROUND, PROP_GRID_BORDERBRUSH, PROP_PANEL_BACKGROUND, PROP_RELATIVEPANEL_BORDERBRUSH,
    PROP_STACKPANEL_BORDERBRUSH,
    PROP_SHAPE_FILL, PROP_SHAPE_STROKE, TYPE_SHAPE,
    PROP_CONTENTPRESENTER_BACKGROUND, PROP_CONTENTPRESENTER_BORDERBRUSH, TYPE_CONTENTPRESENTER,
    PROP_BRUSH_TRANSFORM, PROP_GRADIENTBRUSH_GRADIENTSTOPS, PROP_TEXTBLOCK_FOREGROUND,
    PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR, TYPE_BORDER, TYPE_GRADIENTBRUSH,
    TYPE_GRID, TYPE_IMAGEBRUSH, TYPE_LINEARGRADIENTBRUSH, TYPE_PAGE, TYPE_PANEL,
    TYPE_RADIALGRADIENTBRUSH, TYPE_RELATIVEPANEL, TYPE_SOLIDCOLORBRUSH, TYPE_STACKPANEL,
    TYPE_TEXTBLOCK, TYPE_XAMLCOMPOSITIONBRUSHBASE,
};
use uno_props::{
    ANY_PROPERTY, DependencyObject, PropertyChange, SolidColorBrush, StructValue, Value,
};

use crate::gradient_stop::GradientStop;
use crate::gradient_stop_collection::GradientStopCollection;
use crate::transform::{
    IDENTITY_3X2, Transform, mat3x2_mul, register_transform_owner, unregister_transform_owner,
};
use crate::ui_element::{ElementRenderState, UIElement};

/// What a brush paints over a given bounds: a solid `#AARRGGBB` colour (opacity baked in), a
/// shader (Uno `CompositionBrush.TryPaint`'s two paths), or an image placed by a matrix (Uno
/// `CompositionSurfaceBrush.TryPaint`).
#[derive(Clone)]
pub enum Paint {
    Color(u32),
    Shader(Arc<dyn Shader>),
    Image(ImagePaint),
    /// A composition brush that is neither a solid colour nor a gradient (a nine-grid brush, an
    /// `AcrylicBrush`'s acrylic material), painted through
    /// `uno_composition::composition_brush::paint_brush_over_rect`.
    Composition(CompositionBrush),
}

/// An image drawn through `matrix` (image pixels -> element coordinates, row-vector 3x2) with
/// linear sampling and `opacity` (an `ImageBrush`).
#[derive(Clone)]
pub struct ImagePaint {
    pub image: Arc<dyn Image>,
    pub matrix: [f32; 6],
    pub opacity: f32,
}

/// Class data of the brush classes `uno-element` implements (gradient and composition brushes):
/// a weak self reference (to own transforms and stop collections), the composition brush a
/// `XamlCompositionBrushBase` paints with, and a `RadialGradientBrush`'s own stop collection.
pub(crate) struct BrushClassData {
    pub(crate) self_weak: Weak<DependencyObject>,
    pub(crate) composition_brush: Option<CompositionBrush>,
    pub(crate) gradient_stops: Option<Strong<DependencyObject>>,
    /// The source an `ImageBrush` listens to.
    pub(crate) image_link: Option<crate::image_brush::ImageBrushLink>,
    /// Changes on every `ImageBrush.ImageSource` change (Uno `_subscriptionVersion`).
    pub(crate) image_version: u64,
}

/// Installs [`BrushClassData`] on a freshly created brush.
pub(crate) fn install_brush_data(object: &Strong<DependencyObject>) {
    object.set_class_data(BrushClassData {
        self_weak: object.downgrade(),
        composition_brush: None,
        gradient_stops: None,
        image_link: None,
        image_version: 0,
    });
}

/// Releases a brush's owned stop collection with the brush.
pub(crate) fn drain_brush_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let stops = object
        .class_data_mut::<BrushClassData, _>(|data| data.gradient_stops.take())
        .flatten();
    if let Some(stops) = stops {
        out.push(stops);
    }
}

fn self_weak(object: &DependencyObject) -> Option<Weak<DependencyObject>> {
    object.class_data::<BrushClassData, _>(|data| data.self_weak.clone())
}

/// The shared `OnPropertyChanged2` of the gradient and composition brush classes (Uno
/// `Brush.OnPropertyChanged2` / `GradientBrush.OnGradientStopsChanged`): the brush registers as a
/// weak owner of its `Transform`/`RelativeTransform` (so a transform change repaints the brush's
/// owners) and claims its `GradientStops` collection. The property change itself reaches the
/// owners through their `ANY_PROPERTY` observers.
pub(crate) fn brush_property_changed(object: &DependencyObject, change: &PropertyChange) {
    let property = change.property.0;
    if property == PROP_BRUSH_TRANSFORM || property == PROP_BRUSH_RELATIVETRANSFORM {
        if let Value::Object(old) = &change.old_value
            && Transform::is_transform(old)
        {
            unregister_transform_owner(old, object);
        }
        if let Value::Object(new) = &change.new_value
            && Transform::is_transform(new)
            && let Some(weak) = self_weak(object)
        {
            register_transform_owner(new, weak);
        }
    }
    if property == PROP_GRADIENTBRUSH_GRADIENTSTOPS {
        if let Value::Object(old) = &change.old_value {
            crate::gradient_stop_collection::set_owner(old, None);
        }
        if let Value::Object(new) = &change.new_value {
            crate::gradient_stop_collection::set_owner(new, self_weak(object));
        }
    }
}

/// `CBrushTypeUtils::GetBrushTransform` (BrushTypeUtils.cpp:26-88): the `RelativeTransform`
/// converted to absolute space over `bounds` (`ConvertRelativeTransformToAbsolute`, skipped for a
/// degenerate box), then the absolute `Transform` appended. Identity when neither is set.
pub(crate) fn brush_transform(brush: &DependencyObject, bounds: RectF) -> [f32; 6] {
    let transform_of = |property: u32| match brush.get_value(PropertyIndex(property)) {
        Value::Object(transform) if Transform::is_transform(&transform) => {
            Some(Transform::matrix(&transform))
        }
        _ => None,
    };
    let mut result: Option<[f32; 6]> = None;
    if let Some(r) = transform_of(PROP_BRUSH_RELATIVETRANSFORM)
        && bounds.width != 0.0
        && bounds.height != 0.0
    {
        let (x, y, w, h) = (bounds.x, bounds.y, bounds.width, bounds.height);
        let h_over_w = h / w;
        let w_over_h = w / h;
        result = Some([
            r[0],
            r[1] * h_over_w,
            r[2] * w_over_h,
            r[3],
            r[4] * w - r[0] * x - r[2] * y * w_over_h + x,
            r[5] * h - r[1] * x * h_over_w - r[3] * y + y,
        ]);
    }
    if let Some(absolute) = transform_of(PROP_BRUSH_TRANSFORM) {
        result = Some(match result {
            Some(relative) => mat3x2_mul(&relative, &absolute),
            None => absolute,
        });
    }
    result.unwrap_or(IDENTITY_3X2)
}

/// The stops of `collection` as Skia-ready colours (with `opacity` baked into each alpha, Uno
/// `ConvertGradientColorStops` -> `Color.WithOpacity`) and positions, in collection order.
pub(crate) fn stop_arrays(collection: &DependencyObject, opacity: f64) -> (Vec<u32>, Vec<f32>) {
    let stops = GradientStopCollection::items(collection);
    let colors = stops
        .iter()
        .map(|stop| color_with_opacity(GradientStop::color(stop), opacity))
        .collect();
    let positions = stops
        .iter()
        .map(|stop| GradientStop::offset(stop) as f32)
        .collect();
    (colors, positions)
}

/// `Brush.ConvertGradientExtendMode`: Pad -> Clamp, Reflect -> Mirror, Repeat -> Wrap.
pub(crate) fn tile_mode(spread_method: i64) -> GradientTileMode {
    match spread_method {
        1 => GradientTileMode::Mirror,
        2 => GradientTileMode::Repeat,
        _ => GradientTileMode::Clamp,
    }
}

/// One (owner, brush) link: the observer token on the brush and how many brush properties of the
/// owner reference the brush (the same brush may be Background and BorderBrush).
struct OwnerLink {
    id: u64,
    brush: Weak<DependencyObject>,
    owner: Weak<DependencyObject>,
    token: u64,
    uses: u32,
}

thread_local! {
    static LINKS: RefCell<Vec<OwnerLink>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
}

/// The live tree consults this table on leave, even for an element with no entry.
pub(crate) fn can_leave_tree() -> bool {
    LINKS.try_with(|_| ()).is_ok()
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn is(weak: &Weak<DependencyObject>, object: &DependencyObject) -> bool {
    weak.upgrade()
        .is_some_and(|strong| address(&strong) == address(object))
}

/// The brush-valued properties an element class paints with.
fn brush_properties(element: &DependencyObject) -> &'static [u32] {
    let type_index = element.type_index();
    if is_assignable_from(TypeIndex(TYPE_BORDER), type_index) {
        &[PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH]
    } else if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), type_index) {
        &[PROP_TEXTBLOCK_FOREGROUND]
    } else if is_assignable_from(TypeIndex(TYPE_GRID), type_index) {
        &[PROP_PANEL_BACKGROUND, PROP_GRID_BORDERBRUSH]
    } else if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        &[PROP_PANEL_BACKGROUND, PROP_STACKPANEL_BORDERBRUSH]
    } else if is_assignable_from(TypeIndex(TYPE_RELATIVEPANEL), type_index) {
        &[PROP_PANEL_BACKGROUND, PROP_RELATIVEPANEL_BORDERBRUSH]
    } else if is_assignable_from(TypeIndex(TYPE_PANEL), type_index) {
        &[PROP_PANEL_BACKGROUND]
    } else if is_assignable_from(TypeIndex(TYPE_SHAPE), type_index) {
        &[PROP_SHAPE_FILL, PROP_SHAPE_STROKE]
    } else if is_assignable_from(TypeIndex(TYPE_CONTENTPRESENTER), type_index) {
        &[PROP_CONTENTPRESENTER_BACKGROUND, PROP_CONTENTPRESENTER_BORDERBRUSH]
    } else if is_assignable_from(TypeIndex(TYPE_PAGE), type_index) {
        &[PROP_CONTROL_BACKGROUND]
    } else {
        &[]
    }
}

/// The observer every link registers on its brush: any brush property change marks the linked
/// owner render-dirty.
extern "C" fn brush_changed(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    let id = ctx.addr() as u64;
    let owner = LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|link| link.id == id)
            .and_then(|link| link.owner.upgrade())
    });
    if let Some(owner) = owner {
        invalidate_owner(&owner);
    }
}

/// Marks `owner` for a re-record with the brush's current values.
fn invalidate_owner(owner: &DependencyObject) {
    if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), owner.type_index()) {
        crate::text_block::mark_foreground_stale(owner);
    }
    UIElement::invalidate_render(owner);
}

/// Repaints every live owner of `brush` (a change the brush's own property observers do not see:
/// a gradient stop, the stop collection, a brush transform or a composition brush).
pub(crate) fn notify_brush_changed(brush: &DependencyObject) {
    let owners: Vec<Strong<DependencyObject>> = LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .filter(|link| is(&link.brush, brush))
            .filter_map(|link| link.owner.upgrade())
            .collect()
    });
    for owner in owners {
        invalidate_owner(&owner);
    }
}

/// Drops links whose owner or brush is gone, unregistering their observers.
fn prune() {
    let dead: Vec<OwnerLink> = LINKS.with(|links| {
        let mut links = links.borrow_mut();
        let mut dead = Vec::new();
        let mut index = 0;
        while index < links.len() {
            let link = &links[index];
            if link.owner.upgrade().is_none() || link.brush.upgrade().is_none() {
                dead.push(links.remove(index));
            } else {
                index += 1;
            }
        }
        dead
    });
    for link in dead {
        if let Some(brush) = link.brush.upgrade() {
            brush.unregister_property_changed_callback(ANY_PROPERTY, link.token);
            disconnect_if_unused(&brush);
        }
    }
}

/// Whether any link references `brush`.
fn has_owner(brush: &DependencyObject) -> bool {
    LINKS.with(|links| links.borrow().iter().any(|link| is(&link.brush, brush)))
}

/// Calls the brush class's `OnDisconnected` when no live owner references it any more.
fn disconnect_if_unused(brush: &DependencyObject) {
    if !has_owner(brush) {
        crate::xaml_composition_brush_base::XamlCompositionBrushBase::on_disconnected(brush);
    }
}

/// Links `owner` to `brush`: the brush's changes now mark `owner` render-dirty. The first owner of
/// a brush connects it (`OnConnected`). Registering the same pair again counts one more use.
pub fn register_brush_owner(owner: &Strong<DependencyObject>, brush: &Strong<DependencyObject>) {
    prune();
    let existing = LINKS.with(|links| {
        let mut links = links.borrow_mut();
        match links
            .iter_mut()
            .find(|link| is(&link.owner, owner) && is(&link.brush, brush))
        {
            Some(link) => {
                link.uses += 1;
                true
            }
            None => false,
        }
    });
    if existing {
        return;
    }
    let first = !has_owner(brush);
    let id = NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    let ctx = std::ptr::without_provenance_mut::<c_void>(id as usize);
    let token = brush.register_property_changed_callback(ANY_PROPERTY, brush_changed, ctx);
    LINKS.with(|links| {
        links.borrow_mut().push(OwnerLink {
            id,
            brush: brush.downgrade(),
            owner: owner.downgrade(),
            token,
            uses: 1,
        });
    });
    // `XamlCompositionBrushBase.OnConnected` runs with no borrow held: it may set the composition
    // brush, which notifies the owner just linked.
    if first {
        crate::xaml_composition_brush_base::XamlCompositionBrushBase::on_connected(brush);
    }
}

/// Removes one use of the (`owner`, `brush`) link; the last use unregisters the observer, and the
/// brush's last owner disconnects it (`OnDisconnected`).
pub fn unregister_brush_owner(owner: &DependencyObject, brush: &DependencyObject) {
    let removed = LINKS.with(|links| {
        let mut links = links.borrow_mut();
        let index = links
            .iter()
            .position(|link| is(&link.owner, owner) && is(&link.brush, brush))?;
        links[index].uses -= 1;
        (links[index].uses == 0).then(|| links.remove(index))
    });
    if let Some(link) = removed {
        brush.unregister_property_changed_callback(ANY_PROPERTY, link.token);
        disconnect_if_unused(brush);
    }
}

/// Unlinks `owner` from every brush (the element left the live tree) and forgets which brushes the
/// visual sync registered, so re-entering the tree registers them again.
pub(crate) fn release_owner(owner: &DependencyObject) {
    let removed: Vec<OwnerLink> = LINKS.with(|links| {
        let mut links = links.borrow_mut();
        let mut removed = Vec::new();
        let mut index = 0;
        while index < links.len() {
            if is(&links[index].owner, owner) {
                removed.push(links.remove(index));
            } else {
                index += 1;
            }
        }
        removed
    });
    owner.render_state_mut::<ElementRenderState, _>(|state| state.registered_brushes.clear());
    // The next visual sync that reaches the element registers its brushes again.
    uno_props::visual_sync::mark_self(owner);
    for link in removed {
        if let Some(brush) = link.brush.upgrade() {
            brush.unregister_property_changed_callback(ANY_PROPERTY, link.token);
            disconnect_if_unused(&brush);
        }
    }
}

/// How many live (owner, brush) links exist on this thread (diagnostics for leak tests).
pub fn owner_link_count() -> usize {
    prune();
    LINKS.with(|links| links.borrow().len())
}

/// Registers `element` as an owner of each brush its brush properties hold, once per brush value
/// (called by the visual sync, where the element is live and its `Strong` is at hand).
pub(crate) fn sync_brush_owners(element: &Strong<DependencyObject>) {
    for &property in brush_properties(element) {
        let brush = match element.get_value(PropertyIndex(property)) {
            Value::Object(brush) if uno_props::Brush::is_brush(&brush) => Some(brush),
            _ => None,
        };
        let current = brush.as_ref().map(|brush| address(brush));
        let registered = element
            .render_state::<ElementRenderState, _>(|state| {
                state
                    .registered_brushes
                    .iter()
                    .find(|(p, _)| *p == property)
                    .map(|(_, ptr)| *ptr)
            })
            .flatten();
        if registered == current {
            continue;
        }
        if let Some(brush) = &brush {
            register_brush_owner(element, brush);
        }
        element.with_render_state::<ElementRenderState, _>(|state| {
            state.registered_brushes.retain(|(p, _)| *p != property);
            if let Some(ptr) = current {
                state.registered_brushes.push((property, ptr));
            }
        });
    }
}

/// The first brush property whose registered owner link is not the current brush, with both
/// addresses (the read-only counterpart of [`sync_brush_owners`]).
#[cfg(debug_assertions)]
pub(crate) fn stale_brush_owner(
    element: &DependencyObject,
) -> Option<(u32, Option<usize>, Option<usize>)> {
    brush_properties(element).iter().find_map(|&property| {
        let current = match element.get_value(PropertyIndex(property)) {
            Value::Object(brush) if uno_props::Brush::is_brush(&brush) => Some(address(&brush)),
            _ => None,
        };
        let registered = element
            .render_state::<ElementRenderState, _>(|state| {
                let link = state.registered_brushes.iter().find(|(p, _)| *p == property);
                link.map(|(_, ptr)| *ptr)
            })
            .flatten();
        (registered != current).then_some((property, current, registered))
    })
}

/// A brush property of `object` changed: the old brush loses this owner (the new one is linked by
/// the next visual sync).
pub(crate) fn on_brush_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if !brush_properties(object).contains(&change.property.0) {
        return;
    }
    UIElement::invalidate_render(object);
    let was_registered = object
        .render_state_mut::<ElementRenderState, _>(|state| {
            let before = state.registered_brushes.len();
            state
                .registered_brushes
                .retain(|(p, _)| *p != change.property.0);
            before != state.registered_brushes.len()
        })
        .unwrap_or(false);
    if was_registered && let Value::Object(old) = &change.old_value {
        unregister_brush_owner(object, old);
    }
}

/// `#AARRGGBB` with `opacity` applied to the alpha (`Brush.GetColorWithOpacity`:
/// `(byte)(Opacity * A)`).
pub(crate) fn color_with_opacity(color: uno_types::Color, opacity: f64) -> u32 {
    let alpha = (opacity * f64::from(color.a)) as u8;
    (u32::from(alpha) << 24) | (u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b)
}

/// The single colour text glyphs paint with for `brush` (`UnicodeText.BrushToColor`,
/// UnicodeText.cs:2175-2206): a `SolidColorBrush` colour with its opacity; a `GradientBrush` or
/// `XamlCompositionBrushBase` uses its `FallbackColorWithOpacity` (Uno paints glyphs with one
/// colour; WinUI's `GradientBrush` has no `FallbackColor`, so a gradient foreground is
/// transparent there); any other brush is black.
pub(crate) fn text_color(brush: &DependencyObject) -> u32 {
    let type_index = brush.type_index();
    if is_assignable_from(TypeIndex(TYPE_SOLIDCOLORBRUSH), type_index) {
        let color = SolidColorBrush::color(brush).unwrap_or_default();
        return color_with_opacity(color, uno_props::Brush::opacity(brush));
    }
    if is_assignable_from(TypeIndex(TYPE_GRADIENTBRUSH), type_index) {
        return 0;
    }
    if is_assignable_from(TypeIndex(TYPE_XAMLCOMPOSITIONBRUSHBASE), type_index) {
        let fallback = match brush.get_value(PropertyIndex(PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR)) {
            Value::Struct(StructValue::Color(color)) => color,
            _ => uno_types::Color::default(),
        };
        return color_with_opacity(fallback, uno_props::Brush::opacity(brush));
    }
    0xFF00_0000
}

/// What `brush` paints over `bounds` (Uno `GetOrCreateCompositionBrush` + `TryPaint`), or `None`
/// when it paints nothing (`CanPaint` false).
pub fn paint_for(
    brush: &DependencyObject,
    bounds: RectF,
    factory: &dyn DrawingFactory,
) -> Option<Paint> {
    let type_index = brush.type_index();
    if is_assignable_from(TypeIndex(TYPE_SOLIDCOLORBRUSH), type_index) {
        let color = SolidColorBrush::color(brush)?;
        let argb = color_with_opacity(color, uno_props::Brush::opacity(brush));
        // `CompositionColorBrush.CanPaint`: a fully transparent colour paints nothing.
        return (argb >> 24 != 0).then_some(Paint::Color(argb));
    }
    if is_assignable_from(TypeIndex(TYPE_LINEARGRADIENTBRUSH), type_index) {
        return crate::linear_gradient_brush::paint(brush, bounds, factory);
    }
    if is_assignable_from(TypeIndex(TYPE_RADIALGRADIENTBRUSH), type_index) {
        return crate::radial_gradient_brush::paint(brush, bounds, factory);
    }
    if is_assignable_from(TypeIndex(TYPE_XAMLCOMPOSITIONBRUSHBASE), type_index) {
        return crate::xaml_composition_brush_base::paint(brush, bounds, factory);
    }
    if is_assignable_from(TypeIndex(TYPE_IMAGEBRUSH), type_index) {
        return crate::image_brush::paint(brush, bounds);
    }
    None
}

/// Fills `rect` (already clipped to the painted shape) with a non-solid `paint`: a shader fills
/// the rect, an image is drawn through its matrix (Uno `CompositionSurfaceBrush.TryPaint`:
/// `Concat(matrix)` then a linear-sampled `DrawImage`).
pub(crate) fn fill_bounds(
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
    rect: &RectF,
    paint: &Paint,
) {
    match paint {
        Paint::Color(color) => session.draw_rect_color(rect, *color),
        Paint::Shader(shader) => session.draw_rect_shader(rect, shader.as_ref()),
        Paint::Composition(brush) => {
            uno_composition::composition_brush::paint_brush_over_rect(
                &brush.composition_object(),
                factory,
                session,
                *rect,
                1.0,
            );
        }
        Paint::Image(image) => {
            let m = image.matrix;
            let full = RectF {
                x: 0.0,
                y: 0.0,
                width: image.image.width() as f32,
                height: image.image.height() as f32,
            };
            session.save();
            session.concat(&[
                m[0], m[1], 0.0, 0.0, //
                m[2], m[3], 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, //
                m[4], m[5], 0.0, 1.0,
            ]);
            session.draw_image(image.image.as_ref(), full, full, ImageSampling::Linear, image.opacity);
            session.restore();
        }
    }
}

/// The brush held by `element`'s `property`, painted over `bounds`.
pub(crate) fn property_paint(
    element: &DependencyObject,
    property: u32,
    bounds: RectF,
    factory: &dyn DrawingFactory,
) -> Option<Paint> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => paint_for(&brush, bounds, factory),
        _ => None,
    }
}

/// Fills `round_rect` with `paint`: a solid colour draws the rounded rect directly; a shader is
/// clipped to it and fills its bounds (Uno `CompositionSpriteShape.Paint`, non-solid fill).
pub(crate) fn fill_round_rect(
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
    round_rect: &RoundRect,
    paint: &Paint,
) {
    match paint {
        Paint::Color(color) => session.draw_rounded_rect(round_rect, *color),
        Paint::Shader(_) | Paint::Image(_) | Paint::Composition(_) => {
            session.save();
            session.clip_round_rect(round_rect, ClipOp::Intersect);
            fill_bounds(session, factory, &round_rect.rect, paint);
            session.restore();
        }
    }
}

/// Fills the ring between `outer` and `inner` with `paint` (Uno `CompositionSpriteShape.Paint`'s
/// rounded border ring: clip the outer rrect, exclude the inner one, fill the outer bounds).
pub(crate) fn fill_ring(
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
    outer: &RoundRect,
    inner: &RoundRect,
    paint: &Paint,
) {
    match paint {
        Paint::Color(color) => session.draw_rounded_rect_border(outer, inner, *color),
        Paint::Shader(_) | Paint::Image(_) | Paint::Composition(_) => {
            session.save();
            session.clip_round_rect(outer, ClipOp::Intersect);
            if inner.rect.width > 0.0 && inner.rect.height > 0.0 {
                session.clip_round_rect(inner, ClipOp::Difference);
            }
            fill_bounds(session, factory, &outer.rect, paint);
            session.restore();
        }
    }
}

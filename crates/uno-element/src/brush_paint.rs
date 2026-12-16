//! Brush painting and live brush invalidation (LAYT-08): the record-time conversion from a XAML
//! brush to a `uno-gfx` color or shader, and the brush -> owner link that repaints every element
//! using a shared brush when the brush changes.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/brushes/Brush.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Brush.cs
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
use uno_gfx::{ClipOp, DrawingFactory, DrawingSession, RectF, RoundRect, Shader};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_TEXTBLOCK_FOREGROUND,
    PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR, TYPE_BORDER, TYPE_GRADIENTBRUSH,
    TYPE_SOLIDCOLORBRUSH, TYPE_TEXTBLOCK, TYPE_XAMLCOMPOSITIONBRUSHBASE,
};
use uno_props::{
    ANY_PROPERTY, DependencyObject, PropertyChange, SolidColorBrush, StructValue, Value,
};

use crate::ui_element::{ElementRenderState, UIElement};

/// What a brush paints over a given bounds: a solid `#AARRGGBB` colour (opacity baked in) or a
/// shader (Uno `CompositionBrush.TryPaint`'s two paths).
#[derive(Clone)]
pub enum Paint {
    Color(u32),
    Shader(Arc<dyn Shader>),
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
    if !has_owner(brush)
        && let Some(hook) = brush.class().find_on_disconnected()
    {
        hook(brush);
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
    if first && let Some(hook) = brush.class().find_on_connected() {
        hook(brush);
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

/// A brush property of `object` changed: the old brush loses this owner (the new one is linked by
/// the next visual sync).
pub(crate) fn on_brush_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if !brush_properties(object).contains(&change.property.0) {
        return;
    }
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
    let _ = (bounds, factory);
    if is_assignable_from(TypeIndex(TYPE_SOLIDCOLORBRUSH), brush.type_index()) {
        let color = SolidColorBrush::color(brush)?;
        let argb = color_with_opacity(color, uno_props::Brush::opacity(brush));
        // `CompositionColorBrush.CanPaint`: a fully transparent colour paints nothing.
        return (argb >> 24 != 0).then_some(Paint::Color(argb));
    }
    None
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
pub(crate) fn fill_round_rect(session: &mut dyn DrawingSession, round_rect: &RoundRect, paint: &Paint) {
    match paint {
        Paint::Color(color) => session.draw_rounded_rect(round_rect, *color),
        Paint::Shader(shader) => {
            session.save();
            session.clip_round_rect(round_rect, ClipOp::Intersect);
            session.draw_rect_shader(&round_rect.rect, shader.as_ref());
            session.restore();
        }
    }
}

/// Fills the ring between `outer` and `inner` with `paint` (Uno `CompositionSpriteShape.Paint`'s
/// rounded border ring: clip the outer rrect, exclude the inner one, fill the outer bounds).
pub(crate) fn fill_ring(
    session: &mut dyn DrawingSession,
    outer: &RoundRect,
    inner: &RoundRect,
    paint: &Paint,
) {
    match paint {
        Paint::Color(color) => session.draw_rounded_rect_border(outer, inner, *color),
        Paint::Shader(shader) => {
            session.save();
            session.clip_round_rect(outer, ClipOp::Intersect);
            if inner.rect.width > 0.0 && inner.rect.height > 0.0 {
                session.clip_round_rect(inner, ClipOp::Difference);
            }
            session.draw_rect_shader(&outer.rect, shader.as_ref());
            session.restore();
        }
    }
}

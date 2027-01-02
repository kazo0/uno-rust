//! `Microsoft.UI.Xaml.Controls.ItemsRepeaterScrollHost`: the public element that hosts a
//! `ScrollViewer` and acts as an `IScrollAnchorProvider` for the repeaters inside it (LAYT-04,
//! D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemsRepeaterScrollHost.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ItemsRepeaterScrollHost.h
//! Implements: Microsoft.UI.Xaml.Controls.ItemsRepeaterScrollHost
//!
//! - `ScrollViewer` is the content property (the single child): `MeasureOverride` measures it
//!   and returns its desired size, `ArrangeOverride` arranges it at the final size.
//! - `IScrollAnchorProvider`: `RegisterAnchorCandidate`/`UnregisterAnchorCandidate` keep the
//!   candidate list; `CurrentAnchor` picks the candidate whose anchor edge is closest to the
//!   viewport edge (`GetAnchorElement`, `:338-390`). `HorizontalAnchorRatio` and
//!   `VerticalAnchorRatio` default to 0.0 (`m_horizontalEdge{}` / `m_verticalEdge{}`).
//!   Upstream uses `HorizontalAnchorRatio` for the vertical edge throughout
//!   (`TrackElement`, `GetAnchorElement`); the port keeps that quirk.
//! - `StartBringIntoView`, `ApplyPendingChangeView`, `TrackElement`, `GetRelativeViewport`
//!   and the `ViewChanged`/`SizeChanged` subscriptions are ported; as upstream, nothing calls
//!   `ApplyPendingChangeView` or `TrackElement` yet (`IRepeaterScrollingSurface` has no
//!   consumer in the port: `ViewportManagerWithPlatformFeatures` uses `IScrollAnchorProvider`
//!   and `EffectiveViewportChanged`).
//!
//! Deviations: candidates are held weakly and pruned (`scroll_viewer_anchoring.rs`, T-07-31);
//! `ViewportChanged`/`PostArrange` event sources are not exposed (the API model has no such
//! members and nothing subscribes).

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_SIZECHANGED, EVENT_SCROLLVIEWER_VIEWCHANGED,
    PROP_ITEMSREPEATERSCROLLHOST_CURRENTANCHOR,
    PROP_ITEMSREPEATERSCROLLHOST_HORIZONTALANCHORRATIO,
    PROP_ITEMSREPEATERSCROLLHOST_SCROLLVIEWER,
    PROP_ITEMSREPEATERSCROLLHOST_VERTICALANCHORRATIO, PROP_SCROLLVIEWER_EXTENTHEIGHT,
    PROP_SCROLLVIEWER_EXTENTWIDTH, PROP_SCROLLVIEWER_VERTICALOFFSET,
    PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTWIDTH,
    PROP_SCROLLVIEWER_ZOOMFACTOR, TYPE_ITEMSREPEATERSCROLLHOST, TYPE_SCROLLVIEWER,
};
use uno_props::events::{HandlerToken, RoutedEventArgs};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{PointF, Rect, RectF, SizeF};

use crate::content_control::{sync_content_parent, validate_content};
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::scrolling::scroll_viewer::{self, ScrollViewerViewChangedEventArgs};
use crate::scrolling::scroll_viewer_focus::transform_bounds;
use crate::ui_element::{UIElement, is_ui_element};

/// `CandidateInfo::InvalidBounds` (`ItemsRepeaterScrollHost.h:112`).
const INVALID_BOUNDS: RectF = RectF {
    x: -1.0,
    y: -1.0,
    width: -1.0,
    height: -1.0,
};

struct CandidateInfo {
    element: Weak<DependencyObject>,
    relative_bounds: RectF,
}

/// `BringIntoViewState` (`ItemsRepeaterScrollHost.h:118-165`).
#[derive(Default)]
struct BringIntoViewState {
    target_element: Option<Weak<DependencyObject>>,
    alignment_x: f64,
    alignment_y: f64,
    offset_x: f64,
    offset_y: f64,
    animate: bool,
    change_view_called: bool,
    change_view_offset: PointF,
}

impl BringIntoViewState {
    fn is_set(&self) -> bool {
        self.target_element.as_ref().and_then(Weak::upgrade).is_some()
    }

    fn reset(&mut self) {
        *self = BringIntoViewState::default();
    }
}

struct HostData {
    link: u64,
    candidates: Vec<CandidateInfo>,
    anchor_element: Option<Weak<DependencyObject>>,
    anchor_element_relative_bounds: RectF,
    is_anchor_element_dirty: bool,
    horizontal_edge: f64,
    vertical_edge: f64,
    pending_bring_into_view: BringIntoViewState,
    pending_viewport_shift: f64,
    view_changed_token: Option<HandlerToken>,
    size_changed_token: Option<HandlerToken>,
}

impl Default for HostData {
    fn default() -> Self {
        HostData {
            link: 0,
            candidates: Vec::new(),
            anchor_element: None,
            anchor_element_relative_bounds: RectF::default(),
            is_anchor_element_dirty: true,
            horizontal_edge: 0.0,
            vertical_edge: 0.0,
            pending_bring_into_view: BringIntoViewState::default(),
            pending_viewport_shift: 0.0,
            view_changed_token: None,
            size_changed_token: None,
        }
    }
}

thread_local! {
    static HOST_LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

fn host_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    HOST_LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, host)| host.upgrade())
    })
}

fn with_data<R>(host: &DependencyObject, f: impl FnOnce(&mut HostData) -> R) -> Option<R> {
    host.class_data_mut::<HostData, _>(f)
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// `ScrollViewer()` (`ItemsRepeaterScrollHost.cpp:24-34`): the content property's value when
/// it is a ScrollViewer.
fn scroll_viewer(host: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match host.get_value(PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_SCROLLVIEWER)) {
        Value::Object(value) if is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), value.type_index()) => {
            Some(value)
        }
        _ => None,
    }
}

/// The space the candidates' bounds are expressed in: the scroll viewer's content root
/// (`scrollViewer.ContentTemplateRoot()`). The managed presenter arranges the content at the
/// negative offset, so this space does not include the scroll offset.
fn content_root(scroll_viewer: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    match crate::content_control::ContentControl::content(scroll_viewer) {
        Value::Object(content) if is_ui_element(&content) => content,
        _ => scroll_viewer.clone(),
    }
}

fn transform_bounds_to(
    element: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    bounds: RectF,
) -> RectF {
    let matrix = UIElement::transform_to_visual(element, Some(target));
    let transformed = transform_bounds(
        &matrix,
        Rect {
            x: 0.0,
            y: 0.0,
            width: f64::from(bounds.width),
            height: f64::from(bounds.height),
        },
    );
    RectF {
        x: transformed.x as f32,
        y: transformed.y as f32,
        width: transformed.width as f32,
        height: transformed.height as f32,
    }
}

fn create_host(type_index: TypeIndex) -> Strong<DependencyObject> {
    let host = DependencyObject::with_type(type_index, &ITEMS_REPEATER_SCROLL_HOST_VTABLE);
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    HOST_LINKS.with(|links| links.borrow_mut().push((link, host.downgrade())));
    host.set_class_data(HostData {
        link,
        ..HostData::default()
    });
    host
}

/// The host's class vtable, for `repeater::vtables()`.
pub(crate) const fn class_vtable() -> &'static ClassVTable {
    &ITEMS_REPEATER_SCROLL_HOST_VTABLE
}

pub(crate) static ITEMS_REPEATER_SCROLL_HOST_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSREPEATERSCROLLHOST),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_host),
    validate_set: Some(host_validate_set),
    on_property_changed: Some(host_property_changed),
    drain_class_data: Some(host_drain_class_data),
    for_each_child: Some(host_for_each_child),
    measure_override: Some(host_measure),
    arrange_override: Some(host_arrange),
    ..ClassVTable::EMPTY
};

fn host_validate_set(
    host: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(host, property, value)?;
    if property == PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_SCROLLVIEWER)
        && let Value::Object(scroll_viewer) = value
        && !is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), scroll_viewer.type_index())
    {
        return Err(PropertyError::InvalidValue);
    }
    validate_content(
        host,
        property,
        PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_SCROLLVIEWER),
        value,
    )
}

fn host_property_changed(host: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ITEMS_REPEATER_SCROLL_HOST_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(host, change);
    }
    sync_content_parent(
        host,
        change,
        PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_SCROLLVIEWER),
    );
    match change.property.0 {
        PROP_ITEMSREPEATERSCROLLHOST_SCROLLVIEWER => {
            if let Some(scroll_viewer) = Weak::from_ref(host).upgrade() {
                attach_scroll_viewer(&scroll_viewer);
            }
        }
        PROP_ITEMSREPEATERSCROLLHOST_HORIZONTALANCHORRATIO => {
            if let Value::F64(value) = change.new_value {
                with_data(host, |data| data.horizontal_edge = value);
            }
        }
        PROP_ITEMSREPEATERSCROLLHOST_VERTICALANCHORRATIO => {
            if let Value::F64(value) = change.new_value {
                with_data(host, |data| data.vertical_edge = value);
            }
        }
        _ => {}
    }
}

fn host_drain_class_data(host: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let (link, view_changed, size_changed, anchor) = with_data(host, |data| {
        data.candidates.clear();
        data.pending_bring_into_view.reset();
        (
            data.link,
            data.view_changed_token.take(),
            data.size_changed_token.take(),
            data.anchor_element.take().and_then(|anchor| anchor.upgrade()),
        )
    })
    .unwrap_or((0, None, None, None));
    if let Some(anchor) = anchor {
        out.push(anchor);
    }
    if let Some(scroll_viewer) = scroll_viewer(host) {
        if let Some(token) = view_changed {
            UIElement::remove_handler(&scroll_viewer, token);
        }
        if let Some(token) = size_changed {
            UIElement::remove_handler(&scroll_viewer, token);
        }
    }
    let _ = HOST_LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != link));
    if let Some(base) = ITEMS_REPEATER_SCROLL_HOST_VTABLE
        .base
        .and_then(|base| base.drain_class_data)
    {
        base(host, out);
    }
}

fn host_for_each_child(host: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
    if let Some(scroll_viewer) = scroll_viewer(host) {
        f(&scroll_viewer);
    }
}

/// `ItemsRepeaterScrollHost::MeasureOverride` (`:47-57`).
fn host_measure(host: &DependencyObject, available: SizeF) -> SizeF {
    match scroll_viewer(host) {
        Some(scroll_viewer) => {
            UIElement::measure(&scroll_viewer, available);
            UIElement::desired_size(&scroll_viewer)
        }
        None => SizeF::default(),
    }
}

/// `ItemsRepeaterScrollHost::ArrangeOverride` (`:59-67`).
fn host_arrange(host: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(scroll_viewer) = scroll_viewer(host) {
        UIElement::arrange(
            &scroll_viewer,
            RectF {
                x: 0.0,
                y: 0.0,
                width: final_size.width,
                height: final_size.height,
            },
        );
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// `ScrollViewer(value)` setter's subscription swap (`:36-45`): revoke the old handlers and
/// subscribe the new scroll viewer's `ViewChanged` and `SizeChanged`.
fn attach_scroll_viewer(host: &Strong<DependencyObject>) {
    let (old_view_changed, old_size_changed, link) = with_data(host, |data| {
        data.is_anchor_element_dirty = true;
        data.pending_viewport_shift = 0.0;
        (
            data.view_changed_token.take(),
            data.size_changed_token.take(),
            data.link,
        )
    })
    .unwrap_or((None, None, 0));
    if let Some(old) = old_scroll_viewer_for_tokens(host, old_view_changed, old_size_changed) {
        if let Some(token) = old_view_changed {
            UIElement::remove_handler(&old, token);
        }
        if let Some(token) = old_size_changed {
            UIElement::remove_handler(&old, token);
        }
    }
    let Some(scroll_viewer) = scroll_viewer(host) else {
        return;
    };
    let ctx = std::ptr::without_provenance_mut::<c_void>(link as usize);
    let view_changed = UIElement::add_framework_handler(
        &scroll_viewer,
        EventIndex(EVENT_SCROLLVIEWER_VIEWCHANGED),
        on_scroll_viewer_view_changed,
        ctx,
        None,
        false,
    );
    let size_changed = UIElement::add_framework_handler(
        &scroll_viewer,
        EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
        on_scroll_viewer_size_changed,
        ctx,
        None,
        false,
    );
    with_data(host, |data| {
        data.view_changed_token = Some(view_changed);
        data.size_changed_token = Some(size_changed);
    });
}

use crate::routed_event::EventIndex;

/// The scroll viewer the old tokens were registered on (the property's old value is gone by
/// the time the hook runs, so this walks the single child). Tokens on a different scroll
/// viewer than the current one are simply left to its own lifetime.
fn old_scroll_viewer_for_tokens(
    host: &DependencyObject,
    view_changed: Option<HandlerToken>,
    size_changed: Option<HandlerToken>,
) -> Option<Strong<DependencyObject>> {
    if view_changed.is_none() && size_changed.is_none() {
        return None;
    }
    scroll_viewer(host)
}

/// `OnScrollViewerViewChanged` (`:415-428`).
extern "C" fn on_scroll_viewer_view_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(host) = host_for(ctx) else {
        return;
    };
    let is_final = !args
        .payload::<ScrollViewerViewChangedEventArgs>()
        .is_some_and(|args| args.is_intermediate);
    if is_final {
        with_data(&host, |data| {
            data.pending_viewport_shift = 0.0;
            if data.pending_bring_into_view.is_set() && data.pending_bring_into_view.change_view_called
            {
                data.pending_bring_into_view.reset();
            }
        });
    }
    // `m_viewportChanged(*this, isFinal)`: no subscriber in the port.
}

/// `OnScrollViewerSizeChanged` (`:430-435`).
extern "C" fn on_scroll_viewer_size_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(host) = host_for(ctx) else {
        return;
    };
    with_data(&host, |data| data.is_anchor_element_dirty = true);
}

/// `GetAnchorElement` (`:338-392`).
fn get_anchor_element(host: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let dirty = with_data(host, |data| data.is_anchor_element_dirty).unwrap_or(false);
    if dirty {
        if let Some(scroll_viewer) = scroll_viewer(host) {
            let horizontal_edge = with_data(host, |data| data.horizontal_edge).unwrap_or(0.0);
            let (vertical_offset, pending_shift) = with_data(host, |data| {
                let vertical_offset = if data.pending_bring_into_view.is_set()
                    && !data.pending_bring_into_view.animate
                {
                    f64::from(data.pending_bring_into_view.change_view_offset.y)
                } else {
                    get_f64(&scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET)
                };
                (vertical_offset, data.pending_viewport_shift)
            })
            .unwrap_or((0.0, 0.0));
            let viewport_edge_offset = vertical_offset
                + horizontal_edge * get_f64(&scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT)
                + pending_shift;
            let root = content_root(&scroll_viewer);

            let mut best: Option<(f64, Strong<DependencyObject>, RectF)> = None;
            let mut candidates = with_data(host, |data| std::mem::take(&mut data.candidates))
                .unwrap_or_default();
            candidates.retain(|candidate| candidate.element.upgrade().is_some());
            for candidate in &mut candidates {
                let Some(element) = candidate.element.upgrade() else {
                    continue;
                };
                if candidate.relative_bounds == INVALID_BOUNDS {
                    let slot = UIElement::layout_slot(&element).unwrap_or_default();
                    candidate.relative_bounds = transform_bounds_to(&element, &root, slot);
                }
                let bounds = candidate.relative_bounds;
                let element_edge_offset =
                    f64::from(bounds.y) + horizontal_edge * f64::from(bounds.height);
                let distance = (element_edge_offset - viewport_edge_offset).abs();
                if best.as_ref().is_none_or(|(best_distance, _, _)| distance < *best_distance) {
                    best = Some((distance, element, bounds));
                }
            }
            match best {
                Some((_, element, bounds)) => {
                    with_data(host, |data| {
                        data.candidates = candidates;
                        data.anchor_element = Some(element.downgrade());
                        data.anchor_element_relative_bounds = bounds;
                        let _ = data;
                    });
                    let _ = host.set_value_internal(
                        PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_CURRENTANCHOR),
                        Value::Object(element),
                    );
                }
                None => {
                    with_data(host, |data| {
                        data.candidates = candidates;
                        data.anchor_element = None;
                        data.anchor_element_relative_bounds = INVALID_BOUNDS;
                    });
                    let _ = host.set_value_internal(
                        PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_CURRENTANCHOR),
                        Value::Null,
                    );
                }
            }
        }
        with_data(host, |data| data.is_anchor_element_dirty = false);
    }
    with_data(host, |data| data.anchor_element.as_ref().and_then(Weak::upgrade)).flatten()
}

/// `ItemsRepeaterScrollHost.CurrentAnchor` (`:18-21`).
pub(crate) fn current_anchor(host: &DependencyObject) -> Option<Strong<DependencyObject>> {
    get_anchor_element(host)
}

/// `RegisterAnchorCandidate` (`:158-180`).
pub(crate) fn register_anchor_candidate(
    host: &DependencyObject,
    element: &Strong<DependencyObject>,
) {
    let (horizontal, vertical) = with_data(host, |data| (data.horizontal_edge, data.vertical_edge))
        .unwrap_or((0.0, 0.0));
    if horizontal.is_nan() && vertical.is_nan() {
        return;
    }
    if scroll_viewer(host).is_none() {
        return;
    }
    with_data(host, |data| {
        data.candidates
            .retain(|candidate| candidate.element.upgrade().is_some());
        data.candidates.push(CandidateInfo {
            element: element.downgrade(),
            relative_bounds: INVALID_BOUNDS,
        });
        data.is_anchor_element_dirty = true;
    });
}

/// `UnregisterAnchorCandidate` (`:182-195`).
pub(crate) fn unregister_anchor_candidate(host: &DependencyObject, element: &DependencyObject) {
    with_data(host, |data| {
        if let Some(position) = data
            .candidates
            .iter()
            .position(|candidate| candidate.element.upgrade().is_some_and(|e| std::ptr::eq(&*e, element)))
        {
            data.candidates.remove(position);
            data.is_anchor_element_dirty = true;
        }
    });
}

/// `IRepeaterScrollingSurface::IsHorizontallyScrollable` / `IsVerticallyScrollable`.
pub fn is_horizontally_scrollable(_host: &DependencyObject) -> bool {
    true
}
pub fn is_vertically_scrollable(_host: &DependencyObject) -> bool {
    true
}

/// `IRepeaterScrollingSurface::AnchorElement`.
pub fn anchor_element(host: &DependencyObject) -> Option<Strong<DependencyObject>> {
    get_anchor_element(host)
}

/// `GetRelativeViewport` (`:197-230`).
pub fn get_relative_viewport(host: &DependencyObject, element: &Strong<DependencyObject>) -> RectF {
    let Some(scroll_viewer) = scroll_viewer(host) else {
        return RectF::default();
    };
    let (has_locked_viewport, pending_shift, pending_offset) = with_data(host, |data| {
        (
            data.pending_bring_into_view.is_set(),
            data.pending_viewport_shift,
            data.pending_bring_into_view.change_view_offset,
        )
    })
    .unwrap_or((false, 0.0, PointF::default()));
    let target = content_root(&scroll_viewer);
    let zoom_factor = get_f64(&scroll_viewer, PROP_SCROLLVIEWER_ZOOMFACTOR);
    let viewport_width = get_f64(&scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH) / zoom_factor;
    let viewport_height = get_f64(&scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT) / zoom_factor;
    let slot = UIElement::layout_slot(element).unwrap_or_default();
    let bounds = transform_bounds_to(element, &target, slot);
    let mut x = -f64::from(bounds.x);
    let mut y = -f64::from(bounds.y) + pending_shift;
    if has_locked_viewport {
        x += f64::from(pending_offset.x);
        y += f64::from(pending_offset.y);
    }
    RectF {
        x: x as f32,
        y: y as f32,
        width: viewport_width as f32,
        height: viewport_height as f32,
    }
}

/// `StartBringIntoView` (`:99-114`).
pub fn start_bring_into_view(
    host: &DependencyObject,
    element: &Strong<DependencyObject>,
    alignment_x: f64,
    alignment_y: f64,
    offset_x: f64,
    offset_y: f64,
    animate: bool,
) {
    with_data(host, |data| {
        data.pending_bring_into_view = BringIntoViewState {
            target_element: Some(element.downgrade()),
            alignment_x,
            alignment_y,
            offset_x,
            offset_y,
            animate,
            change_view_called: false,
            change_view_offset: PointF::default(),
        };
    });
}

/// `ApplyPendingChangeView` (`:233-273`).
pub fn apply_pending_change_view(host: &DependencyObject, scroll_viewer: &Strong<DependencyObject>) {
    let Some(target_element) = with_data(host, |data| {
        if !data.pending_bring_into_view.is_set() {
            return None;
        }
        data.pending_bring_into_view.change_view_called = true;
        data.pending_bring_into_view.target_element.as_ref().and_then(Weak::upgrade)
    })
    .flatten() else {
        return;
    };
    let target = content_root(scroll_viewer);
    let slot = UIElement::layout_slot(&target_element).unwrap_or_default();
    let arrange_bounds = transform_bounds_to(&target_element, &target, slot);
    let scrollable_area = (
        f64::from(get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH) as f32 - arrange_bounds.width),
        f64::from(get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT) as f32 - arrange_bounds.height),
    );
    let (alignment_x, alignment_y, offset_x, offset_y, animate) = with_data(host, |data| {
        (
            data.pending_bring_into_view.alignment_x,
            data.pending_bring_into_view.alignment_y,
            data.pending_bring_into_view.offset_x,
            data.pending_bring_into_view.offset_y,
            data.pending_bring_into_view.animate,
        )
    })
    .unwrap_or_default();
    let change_view_offset = PointF {
        x: (f64::from(arrange_bounds.x) + offset_x - scrollable_area.0 * alignment_x)
            .min(
                get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTWIDTH)
                    - get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTWIDTH),
            )
            .max(0.0) as f32,
        y: (f64::from(arrange_bounds.y) + offset_y - scrollable_area.1 * alignment_y)
            .min(
                get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT)
                    - get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT),
            )
            .max(0.0) as f32,
    };
    with_data(host, |data| {
        data.pending_bring_into_view.change_view_offset = change_view_offset;
    });
    let _ = scroll_viewer::ScrollViewer::change_view_with_animation(
        scroll_viewer,
        Some(f64::from(change_view_offset.x)),
        Some(f64::from(change_view_offset.y)),
        None,
        !animate,
    );
}

/// `TrackElement` (`:275-336`): the pending viewport shift that keeps `element` in place.
pub fn track_element(
    host: &DependencyObject,
    element: &Strong<DependencyObject>,
    previous_bounds: RectF,
    scroll_viewer: &Strong<DependencyObject>,
) -> f64 {
    let target = content_root(scroll_viewer);
    let slot = UIElement::layout_slot(element).unwrap_or_default();
    let new_bounds = transform_bounds_to(element, &target, slot);
    let horizontal_edge = with_data(host, |data| data.horizontal_edge).unwrap_or(0.0);
    let old_edge_offset = f64::from(previous_bounds.y) + horizontal_edge * f64::from(previous_bounds.height);
    let new_edge_offset = f64::from(new_bounds.y) + horizontal_edge * f64::from(new_bounds.height);
    let unconstrained_pending_viewport_shift = new_edge_offset - old_edge_offset;
    let mut pending_viewport_shift = unconstrained_pending_viewport_shift;
    let vertical_offset = with_data(host, |data| {
        if data.pending_bring_into_view.is_set() && !data.pending_bring_into_view.animate {
            f64::from(data.pending_bring_into_view.change_view_offset.y)
        } else {
            get_f64(scroll_viewer, PROP_SCROLLVIEWER_VERTICALOFFSET)
        }
    })
    .unwrap_or(0.0);
    if vertical_offset + pending_viewport_shift < 0.0 {
        pending_viewport_shift = -vertical_offset;
    } else if vertical_offset
        + get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT)
        + pending_viewport_shift
        > get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT)
    {
        pending_viewport_shift = get_f64(scroll_viewer, PROP_SCROLLVIEWER_EXTENTHEIGHT)
            - get_f64(scroll_viewer, PROP_SCROLLVIEWER_VIEWPORTHEIGHT)
            - vertical_offset;
    }
    if pending_viewport_shift.abs() > 1.0 {
        let _ = scroll_viewer::ScrollViewer::change_view_with_animation(
            scroll_viewer,
            None,
            Some(vertical_offset + pending_viewport_shift),
            None,
            true,
        );
    } else {
        pending_viewport_shift = 0.0;
    }
    pending_viewport_shift
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsRepeaterScrollHost`.
pub struct ItemsRepeaterScrollHost;

impl ItemsRepeaterScrollHost {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_REPEATER_SCROLL_HOST_VTABLE
    }

    /// Creates an empty `ItemsRepeaterScrollHost`.
    pub fn create() -> Strong<DependencyObject> {
        create_host(TypeIndex(TYPE_ITEMSREPEATERSCROLLHOST))
    }

    /// `ScrollViewer`: the hosted scroll viewer, if any.
    pub fn scroll_viewer(host: &DependencyObject) -> Option<Strong<DependencyObject>> {
        scroll_viewer(host)
    }

    /// Sets `ScrollViewer`.
    pub fn set_scroll_viewer(
        host: &DependencyObject,
        scroll_viewer: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        host.set_value(
            PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_SCROLLVIEWER),
            scroll_viewer.map_or(Value::Null, |sv| Value::Object(sv.clone())),
        )
    }

    /// `CurrentAnchor`: the current scroll anchor element.
    pub fn current_anchor(host: &DependencyObject) -> Option<Strong<DependencyObject>> {
        current_anchor(host)
    }

    /// `HorizontalAnchorRatio`.
    pub fn horizontal_anchor_ratio(host: &DependencyObject) -> f64 {
        get_f64(host, PROP_ITEMSREPEATERSCROLLHOST_HORIZONTALANCHORRATIO)
    }

    /// Sets `HorizontalAnchorRatio`.
    pub fn set_horizontal_anchor_ratio(host: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        host.set_value(
            PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_HORIZONTALANCHORRATIO),
            Value::F64(value),
        )
    }

    /// `VerticalAnchorRatio`.
    pub fn vertical_anchor_ratio(host: &DependencyObject) -> f64 {
        get_f64(host, PROP_ITEMSREPEATERSCROLLHOST_VERTICALANCHORRATIO)
    }

    /// Sets `VerticalAnchorRatio`.
    pub fn set_vertical_anchor_ratio(host: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        host.set_value(
            PropertyIndex(PROP_ITEMSREPEATERSCROLLHOST_VERTICALANCHORRATIO),
            Value::F64(value),
        )
    }
}


//! `ModernCollectionBasePanel` sticky group headers (Phase 7 D-23 carry-over, CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_StickyHeaders.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/StickyHeaderWrapper.cpp (the header translation curve)
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.cs
//!
//! Ported:
//! - `ConfigureStickyHeader` (:28-126): a group header is registered with its desired
//!   (unstuck) bounds and the bottom of its group; the bottom is the next header's top when
//!   that header is configured, otherwise the header's top plus `(1 + cacheLength)` visible
//!   windows (the same estimate, corrected when the next header arrives).
//! - `UpdateStickyHeaders` (:128-249) and `GetStickyHeaderPositionY` (:502-520): while its
//!   group's top is above the visible window's top the header sticks to the visible top, and
//!   it is pushed up by the next group (it never goes past `groupBottom - headerHeight`); a
//!   group below the visible top leaves its header in place. WinUI drives the same curve on the
//!   compositor through a secondary-content relationship; the port applies the offset as a
//!   `TranslateTransform` the module owns on the header's `RenderTransform`.
//! - `CoerceStickyHeaderOffsets` (:565-597): the same curve for layout-transition offsets.
//! - `RemoveStickyHeader(s)` (:464-500).
//! - `m_bUseStickyHeaders` (`ReevaluateGroupHeaderStrategy`, ModernCollectionBasePanel_Partial.cpp
//!   :409-414): sticky only when `AreStickyGroupHeadersEnabled`, the panel is vertical and the
//!   header placement is `Top`.
//!
//! The panel's ArrangeElements configures each realized header via ListViewBase.
//! A removed or recycled header must lose its transform, even if the caller holds it.
//!
//! No borrow of the registry is held while a transform is written (ADR 0003).

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_TRANSLATETRANSFORM_Y, PROP_UIELEMENT_RENDERTRANSFORM, TYPE_TRANSLATETRANSFORM};
use uno_props::{DependencyObject, Value};
use uno_types::RectF;

use crate::transform::TranslateTransform;
use crate::virtualization::modern_collection_base_panel::{direction, with_state};
use crate::virtualization::layout_strategy_base::Orientation;

/// `GroupHeaderPlacement.Top`.
const GROUP_HEADER_PLACEMENT_TOP: i64 = 0;

/// One configured sticky header (`StickyHeaderWrapper`).
struct StickyHeader {
    panel: Weak<DependencyObject>,
    header: Weak<DependencyObject>,
    group_index: i32,
    desired_bounds: RectF,
    group_bottom: f64,
    group_bottom_estimated: bool,
    offset: f64,
}

thread_local! {
    static HEADERS: RefCell<Vec<StickyHeader>> = const { RefCell::new(Vec::new()) };
}

fn same(a: &Weak<DependencyObject>, b: &DependencyObject) -> bool {
    a.upgrade().is_some_and(|object| std::ptr::eq(&*object, b))
}

/// `GetStickyHeaderPositionY` (:502-520): the header's top for a group whose top is
/// `group_top`, whose items take `group_inner_height`, with the visible window's top at
/// `visible_top`.
pub fn get_sticky_header_position_y(group_top: f64, group_inner_height: f64, visible_top: f64) -> f64 {
    if group_top > visible_top {
        group_top
    } else {
        visible_top.min(group_top + group_inner_height)
    }
}

/// `m_bUseStickyHeaders`: sticky headers are enabled, the panel is vertical and the headers
/// sit on top of their groups.
pub fn uses_sticky_headers(panel: &DependencyObject) -> bool {
    with_state(panel, |state| {
        state.are_sticky_group_headers_enabled && state.group_header_placement == GROUP_HEADER_PLACEMENT_TOP
    })
    .unwrap_or(false)
        && direction(panel) == Orientation::Vertical
}

/// The height of the tallest group header of `panel`, which can cover an item at the top of the view;
/// 0 when the headers do not stick (`m_lastVisibleWindowClippingHeight`,
/// ModernCollectionBasePanel_Partial.cpp:2486).
pub(crate) fn tallest_sticky_header(panel: &DependencyObject) -> f64 {
    if !uses_sticky_headers(panel) {
        return 0.0;
    }
    HEADERS.with(|headers| {
        let headers = headers.borrow();
        headers
            .iter()
            .filter(|entry| same(&entry.panel, panel) && entry.header.upgrade().is_some())
            .fold(0.0, |height, entry| f64::from(entry.desired_bounds.height).max(height))
    })
}

/// `ConfigureStickyHeader` (:28-126): registers `header` for group `group_index` at
/// `desired_bounds` (panel coordinates). `group_bottom` is the group's bottom when known
/// (`None` estimates it from the visible window and the cache length).
pub fn configure_sticky_header(
    panel: &Strong<DependencyObject>,
    header: &Strong<DependencyObject>,
    group_index: i32,
    desired_bounds: RectF,
    group_bottom: Option<f64>,
) {
    let (visible_height, cache_length) = with_state(panel, |state| {
        (state.window_state.get_visible_window().height, state.cache_length)
    })
    .unwrap_or((0.0, 0.0));
    let estimated = f64::from(desired_bounds.y) + (1.0 + cache_length) * f64::from(visible_height);
    HEADERS.with(|headers| {
        let mut headers = headers.borrow_mut();
        headers.retain(|entry| entry.panel.upgrade().is_some() && entry.header.upgrade().is_some());
        let entry = StickyHeader {
            panel: panel.downgrade(),
            header: header.downgrade(),
            group_index,
            desired_bounds,
            group_bottom: group_bottom.unwrap_or(estimated),
            group_bottom_estimated: group_bottom.is_none(),
            offset: 0.0,
        };
        match headers.iter_mut().find(|existing| same(&existing.header, header)) {
            Some(existing) => {
                let offset = existing.offset;
                *existing = entry;
                existing.offset = offset;
            }
            None => headers.push(entry),
        }
        // The next group's header bounds a group whose bottom was estimated, and this
        // header's own bottom is the next configured header's top.
        let tops: Vec<(i32, f64)> = headers
            .iter()
            .filter(|entry| same(&entry.panel, panel))
            .map(|entry| (entry.group_index, f64::from(entry.desired_bounds.y)))
            .collect();
        for entry in headers.iter_mut().filter(|entry| same(&entry.panel, panel) && entry.group_bottom_estimated) {
            if let Some((_, top)) = tops.iter().find(|(group, _)| *group == entry.group_index + 1) {
                entry.group_bottom = *top;
                entry.group_bottom_estimated = false;
            }
        }
    });
}

/// `RemoveStickyHeader` (:464-468): `header` no longer sticks; its offset is cleared.
pub fn remove_sticky_header(header: &DependencyObject) {
    let removed = HEADERS.with(|headers| {
        let mut headers = headers.borrow_mut();
        let before = headers.len();
        headers.retain(|entry| !same(&entry.header, header));
        before != headers.len()
    });
    if removed {
        apply_offset(header, 0.0);
    }
}

/// `RemoveStickyHeaders` (:470-500): every header of `panel`.
pub fn remove_sticky_headers(panel: &DependencyObject) {
    let headers: Vec<Strong<DependencyObject>> = HEADERS.with(|headers| {
        headers
            .borrow()
            .iter()
            .filter(|entry| same(&entry.panel, panel))
            .filter_map(|entry| entry.header.upgrade())
            .collect()
    });
    for header in headers {
        remove_sticky_header(&header);
    }
}

fn apply_offset(header: &DependencyObject, offset: f64) {
    let transform = match header.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) {
        Value::Object(transform) if transform.type_index() == TypeIndex(TYPE_TRANSLATETRANSFORM) => transform,
        _ if offset == 0.0 => return,
        _ => {
            let transform = TranslateTransform::create();
            let _ = header.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(transform.clone()));
            transform
        }
    };
    if transform.get_value(PropertyIndex(PROP_TRANSLATETRANSFORM_Y)) != Value::F64(offset) {
        let _ = TranslateTransform::set_y(&transform, offset);
    }
}

/// `UpdateStickyHeaders` (:128-249): moves every configured header of `panel` to its sticky
/// position for a visible window whose top is `visible_top` (panel coordinates).
pub fn update_sticky_headers(panel: &DependencyObject, visible_top: f64) {
    let sticky = uses_sticky_headers(panel);
    let updates: Vec<(Strong<DependencyObject>, f64)> = HEADERS.with(|headers| {
        headers
            .borrow_mut()
            .iter_mut()
            .filter(|entry| same(&entry.panel, panel))
            .filter_map(|entry| {
                let header = entry.header.upgrade()?;
                let top = f64::from(entry.desired_bounds.y);
                let height = f64::from(entry.desired_bounds.height);
                let offset = if sticky {
                    get_sticky_header_position_y(top, entry.group_bottom - top - height, visible_top) - top
                } else {
                    0.0
                };
                entry.offset = offset;
                Some((header, offset))
            })
            .collect()
    });
    for (header, offset) in updates {
        apply_offset(&header, offset);
    }
}

/// Updates `panel`'s headers from its current visible window (called after each arrange).
pub(crate) fn update_sticky_headers_from_window(panel: &DependencyObject) {
    let has_headers = HEADERS.with(|headers| headers.borrow().iter().any(|entry| same(&entry.panel, panel)));
    if !has_headers {
        return;
    }
    let top = with_state(panel, |state| state.window_state.get_visible_window().y).unwrap_or(0.0);
    update_sticky_headers(panel, f64::from(top));
}

/// The sticky offset currently applied to `header` (0 when it is not stuck).
pub fn sticky_offset(header: &DependencyObject) -> f64 {
    HEADERS.with(|headers| {
        headers
            .borrow()
            .iter()
            .find(|entry| same(&entry.header, header))
            .map_or(0.0, |entry| entry.offset)
    })
}

/// `CoerceStickyHeaderOffsets` (:565-597): `offsets` (layout-transition offsets of `header`)
/// coerced by the sticky curve for a visible top at `visible_top`.
pub fn coerce_sticky_header_offsets(header: &DependencyObject, visible_top: f64, offsets: &mut [f64]) {
    let entry = HEADERS.with(|headers| {
        headers
            .borrow()
            .iter()
            .find(|entry| same(&entry.header, header))
            .map(|entry| (entry.panel.clone(), entry.desired_bounds, entry.group_bottom))
    });
    let Some((panel, bounds, bottom)) = entry else {
        return;
    };
    if !panel.upgrade().is_some_and(|panel| uses_sticky_headers(&panel)) {
        return;
    }
    let top = f64::from(bounds.y);
    let inner = bottom - top - f64::from(bounds.height);
    for offset in offsets.iter_mut() {
        *offset = get_sticky_header_position_y(top + *offset, inner, visible_top) - top;
    }
}

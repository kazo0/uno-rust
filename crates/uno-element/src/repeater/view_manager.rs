//! `ViewManager`: the `ItemsRepeater`'s element realisation, pinning and clearing path
//! (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ViewManager.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ViewManager.cs
//!
//! What is ported from `ViewManager.cpp`:
//!
//! - `GetElement(index, forceCreate, suppressAutoRecycle)` (`ViewManager.cpp:936-1010`): return
//!   the element already held by the layout for `index` unless `forceCreate`, else an element
//!   from the pinned pool for `index`, else a new one from the element factory. The spine's
//!   element factory is the no-template UIElement case (`ViewManager.cpp:738`): a `UIElement`
//!   item is its own element. A non-`UIElement` item without an `ItemTemplate` needs the
//!   default binding template (`DataTemplate` / `ItemTemplateWrapper`, 07-34) and returns
//!   `None` until then. `AutoRecycleCandidate`/`KeepAlive` follow lines 987-998: a requested
//!   element is a recycle candidate with `KeepAlive(true)` unless `SuppressAutoRecycle`.
//! - `ClearElement` (`ViewManager.cpp:1012-1051`): a pinned element moves to the pinned pool
//!   (`ClearElementToPinnedPool`, :1828-1855) and stays a child, arranged off-screen by the
//!   repeater; any other element leaves the children collection (the no-`ItemTemplate` branch of
//!   `ClearElementToElementFactory`, :1095-1107).
//! - `PrunePinnedElements` (`:1233-1268`), `UpdatePin` (`:1270-1301`), `GetElementIndex`
//!   (`:1222-1231`), `GetElementIfAlreadyHeldByLayout` (`:1514-1556`) and
//!   `GetElementFromPinnedElements` (`:1588-1626`).
//!
//! Deferred: `ElementManager`/`VirtualizationInfo` and the stable-id reset pool (07-33),
//! `ElementFactory`/`ItemTemplateWrapper` recycling (07-34), transitions (`TransitionManager`,
//! 07-39), the viewport manager's prepared/anchor tracking (07-31) and focus-based pinning
//! (`UpdateFocusedElement`, :1859-1912 — focus pinning lands with the scroll anchor provider).
//! No class-data borrow is held across the children-collection mutations or the item reads
//! (ADR 0003): every state read is a short `with_repeater_data` call.

use uno_base::Strong;
use uno_props::{DependencyObject, Value};
use uno_types::RectF;

use crate::repeater::items_repeater::with_repeater_data;
use crate::repeater::items_source_view::ItemsSourceView;
use crate::ui_element::{UIElement, is_ui_element};
use crate::ui_element_collection::UIElementCollection;

/// One element the `ViewManager` tracks (`VirtualizationInfo`'s role until 07-33).
pub(crate) struct RealizedRecord {
    pub(crate) index: i32,
    pub(crate) element: Strong<DependencyObject>,
    pub(crate) pinned: u32,
    pub(crate) auto_recycle_candidate: bool,
    pub(crate) keep_alive: bool,
    /// The element is in the pinned pool (`ElementOwner::PinnedPool`): kept alive by a pin,
    /// still a child, arranged off-screen.
    pub(crate) in_pinned_pool: bool,
}

/// The `ViewManager` state carried in the repeater's class data.
#[derive(Default)]
pub(crate) struct ViewManagerState {
    pub(crate) records: Vec<RealizedRecord>,
}

/// `ViewManager.cpp:936-1010`: the element for `index`, realising it when needed.
pub(crate) fn get_element(
    repeater: &Strong<DependencyObject>,
    index: i32,
    force_create: bool,
    suppress_auto_recycle: bool,
) -> Option<Strong<DependencyObject>> {
    if index < 0 {
        return None;
    }
    let view = with_repeater_data(repeater, |data| data.items_source_view.clone()).flatten()?;
    if index >= ItemsSourceView::count(&view) {
        return None;
    }

    if !force_create
        && let Some(element) = with_repeater_data(repeater, |data| {
            data.view
                .records
                .iter_mut()
                .find(|record| record.index == index && !record.in_pinned_pool)
                .map(|record| {
                    set_recycle_flags(record, suppress_auto_recycle);
                    record.element.clone()
                })
        })
        .flatten()
    {
        return Some(element);
    }

    if let Some(element) = with_repeater_data(repeater, |data| {
        let record = data
            .view
            .records
            .iter_mut()
            .find(|record| record.index == index && record.in_pinned_pool)?;
        record.in_pinned_pool = false;
        set_recycle_flags(record, suppress_auto_recycle);
        Some(record.element.clone())
    })
    .flatten()
    {
        return Some(element);
    }

    // `GetElementFromElementFactory`: the spine has no ItemTemplate yet (07-34), so only the
    // no-template UIElement case exists (`ViewManager.cpp:738`).
    let item = ItemsSourceView::get_at(&view, index);
    let Value::Object(object) = item else {
        return None;
    };
    if !is_ui_element(&object) {
        return None;
    }
    let children = with_repeater_data(repeater, |data| data.children.clone())?;
    if !object.parent().is_some_and(|parent| parent.ptr_eq(repeater)) {
        let _ = UIElementCollection::append(&children, Value::Object(object.clone()));
    }
    with_repeater_data(repeater, |data| {
        data.view.records.push(RealizedRecord {
            index,
            element: object.clone(),
            pinned: 0,
            auto_recycle_candidate: !suppress_auto_recycle,
            keep_alive: !suppress_auto_recycle,
            in_pinned_pool: false,
        });
    });
    Some(object)
}

fn set_recycle_flags(record: &mut RealizedRecord, suppress_auto_recycle: bool) {
    if suppress_auto_recycle {
        record.auto_recycle_candidate = false;
    } else {
        record.auto_recycle_candidate = true;
        record.keep_alive = true;
    }
}

/// `ViewManager.cpp:1012-1051`: clear `element`, moving a pinned element to the pinned pool.
pub(crate) fn clear_element(
    repeater: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) {
    let removed = with_repeater_data(repeater, |data| {
        let position = data
            .view
            .records
            .iter()
            .position(|record| record.element.ptr_eq(element))?;
        Some(data.view.records.remove(position))
    })
    .flatten();
    let Some(mut record) = removed else {
        return;
    };
    if record.pinned > 0 || record.in_pinned_pool {
        // `ClearElementToPinnedPool`: keep it alive in the pinned pool, still a child.
        record.in_pinned_pool = true;
        record.keep_alive = false;
        with_repeater_data(repeater, |data| data.view.records.push(record));
        return;
    }
    remove_from_children(repeater, &record.element);
}

/// Removes `element` from the repeater's children collection when the repeater is its parent.
fn remove_from_children(repeater: &Strong<DependencyObject>, element: &Strong<DependencyObject>) {
    if !element.parent().is_some_and(|parent| parent.ptr_eq(repeater)) {
        return;
    }
    let Some(children) = with_repeater_data(repeater, |data| data.children.clone()) else {
        return;
    };
    let _ = UIElementCollection::remove(&children, &Value::Object(element.clone()));
}

/// `ViewManager.cpp:1233-1268`: drop pinned elements that no longer have a pin.
pub(crate) fn prune_pinned_elements(repeater: &Strong<DependencyObject>) {
    let to_clear = with_repeater_data(repeater, |data| {
        let mut to_clear = Vec::new();
        data.view.records.retain(|record| {
            if record.in_pinned_pool && record.pinned == 0 {
                to_clear.push(record.element.clone());
                false
            } else {
                true
            }
        });
        to_clear
    })
    .unwrap_or_default();
    for element in to_clear {
        remove_from_children(repeater, &element);
    }
}

/// `ViewManager.cpp:1270-1301`: add or remove a pin; the last pin removed invalidates measure
/// so the next measure pass clears the element.
pub(crate) fn update_pin(
    repeater: &Strong<DependencyObject>,
    element: &DependencyObject,
    add_pin: bool,
) {
    let invalidate = with_repeater_data(repeater, |data| {
        let Some(record) = data
            .view
            .records
            .iter_mut()
            .find(|record| std::ptr::eq(&*record.element, element))
        else {
            return false;
        };
        if add_pin {
            record.pinned += 1;
            false
        } else if record.pinned > 0 {
            record.pinned -= 1;
            record.pinned == 0
        } else {
            false
        }
    })
    .unwrap_or(false);
    if invalidate {
        UIElement::invalidate_measure(repeater);
    }
}

/// `ViewManager.cpp:1222-1231`: the data index of `element` when it is a child of `repeater`.
pub(crate) fn get_element_index(repeater: &Strong<DependencyObject>, element: &DependencyObject) -> i32 {
    if !element.parent().is_some_and(|parent| parent.ptr_eq(repeater)) {
        return -1;
    }
    with_repeater_data(repeater, |data| {
        data.view
            .records
            .iter()
            .find(|record| std::ptr::eq(&*record.element, element))
            .map_or(-1, |record| record.index)
    })
    .unwrap_or(-1)
}

/// `TryGetElement(index)`: the element held by the layout for `index`.
pub(crate) fn try_get_element(
    repeater: &Strong<DependencyObject>,
    index: i32,
) -> Option<Strong<DependencyObject>> {
    with_repeater_data(repeater, |data| {
        data.view
            .records
            .iter()
            .find(|record| record.index == index && !record.in_pinned_pool)
            .map(|record| record.element.clone())
    })
    .flatten()
}

/// The auto-recycle sweep after measure (`ItemsRepeater.cpp:135-150`): elements the layout did
/// not request this pass (not kept alive and not pinned) are cleared.
pub(crate) fn auto_recycle_unkept(repeater: &Strong<DependencyObject>) {
    let to_clear = with_repeater_data(repeater, |data| {
        data.view
            .records
            .iter()
            .filter(|record| {
                !record.in_pinned_pool
                    && record.auto_recycle_candidate
                    && !record.keep_alive
                    && record.pinned == 0
            })
            .map(|record| record.element.clone())
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    for element in to_clear {
        clear_element(repeater, &element);
    }
}

/// `ItemsRepeater.cpp:190-219`'s per-child arrange pass: layout-held elements stop being kept
/// alive; pinned-pool elements are arranged off-screen at size 0 (`ClearedElementsArrangePosition`).
pub(crate) fn on_owner_arranged(repeater: &Strong<DependencyObject>) {
    let pinned = with_repeater_data(repeater, |data| {
        let mut pinned = Vec::new();
        for record in &mut data.view.records {
            if record.in_pinned_pool {
                pinned.push(record.element.clone());
            } else {
                record.keep_alive = false;
            }
        }
        pinned
    })
    .unwrap_or_default();
    for element in pinned {
        let desired = UIElement::desired_size(&element);
        let rect = RectF {
            x: -10000.0 - desired.width,
            y: -10000.0 - desired.height,
            width: 0.0,
            height: 0.0,
        };
        UIElement::arrange(&element, rect);
    }
}

/// Clears every realised element and empties the children collection (the non-virtualizing
/// layout's data-source-change path, ItemsRepeater.cpp:572-585).
pub(crate) fn clear_all(repeater: &Strong<DependencyObject>) {
    with_repeater_data(repeater, |data| data.view.records.clear());
    if let Some(children) = with_repeater_data(repeater, |data| data.children.clone()) {
        let _ = UIElementCollection::clear(&children);
    }
}

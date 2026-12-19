//! `Phaser`: x:Phase-style phased element preparation for `ItemsRepeater` (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/Phaser.cpp
//!   winui@14364e6c src/controls/dev/Repeater/Phaser.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/Phaser.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/PhasingTests.mux.cs
//!
//! A template root that uses x:Phase carries an `IDataTemplateComponent` (the compiled
//! `ProcessBindings`/`Recycle` connector, `Microsoft.UI.Xaml.Markup.IDataTemplateComponent`).
//! `PhaseElement` runs phase 0 when the element was not bootstrapped by the factory, then
//! queues the element in the per-repeater [`PhaserState`] while a later phase remains.
//! `DoPhasedWorkCallback` drains the queue one phase step at a time on
//! [`build_tree_scheduler`], visible-window elements first, within the scheduler's per-frame
//! budget. `StopPhasing` drops a cleared element and clears its phase.
//!
//! The XAML compiler that generates `IDataTemplateComponent` is Phase 9; until then the
//! component is a Rust trait attached to an element with [`set_data_template_component`]
//! (WinUI's `XamlBindingHelper.SetDataTemplateComponent` attached property). The attachment
//! table is keyed weakly by the element and, like the recycle-pool table, is not dropped at
//! thread exit. The phasing fields WinUI keeps in `VirtualizationInfo` (`Data` and the weak
//! component) are read from that table and from `ItemsSourceView` instead, so
//! `VirtualizationInfo` only carries the phase number.

use std::cell::RefCell;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF};

use crate::layout_storage::LayoutStorage;
use crate::repeater::build_tree_scheduler;
use crate::repeater::items_repeater::{ItemsRepeater, link_ctx, repeater_for, with_repeater_data};
use crate::repeater::items_source_view::ItemsSourceView;
use crate::repeater::view_manager;
use crate::repeater::viewport_manager_with_platform_features as viewport_manager;
use crate::repeater::virtualization_info::VirtualizationInfo;

pub use crate::repeater::virtualization_info::{PHASE_NOT_SPECIFIED, PHASE_REACHED_END};
use crate::ui_element::UIElement;


/// `Microsoft.UI.Xaml.Markup.IDataTemplateComponent`: the x:Bind / x:Phase connector a
/// template root carries. The XAML compiler generates the C#/C++ implementation; Rust code
/// supplies one through [`set_data_template_component`].
pub trait DataTemplateComponent {
    /// `ProcessBindings(item, itemIndex, phase, nextPhase)`: runs `phase` and returns the next
    /// phase, or [`PHASE_REACHED_END`] when no later phase remains.
    fn process_bindings(&self, item: &Value, item_index: i32, phase: i32) -> i32;
    /// `Recycle()`: clears the bindings before the element is reused.
    fn recycle(&self);
}

struct ComponentEntry {
    addr: usize,
    element: Weak<DependencyObject>,
    component: Rc<dyn DataTemplateComponent>,
}

thread_local! {
    /// `XamlBindingHelper.DataTemplateComponent` attached to each element (WinUI stores it on
    /// the element). Never dropped at thread exit: a component may own app state that touches
    /// thread-locals, and the table is pruned on every write and read during the thread's life.
    static COMPONENTS: std::mem::ManuallyDrop<RefCell<Vec<ComponentEntry>>> =
        const { std::mem::ManuallyDrop::new(RefCell::new(Vec::new())) };
}

fn addr(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object).addr()
}

/// `XamlBindingHelper.SetDataTemplateComponent(element, component)`.
pub fn set_data_template_component(
    element: &Strong<DependencyObject>,
    component: Option<Rc<dyn DataTemplateComponent>>,
) {
    let address = addr(element);
    let removed: Vec<ComponentEntry> = COMPONENTS.with(|table| {
        let mut table = table.borrow_mut();
        let (removed, kept): (Vec<ComponentEntry>, Vec<ComponentEntry>) = std::mem::take(&mut *table)
            .into_iter()
            .partition(|entry| entry.addr == address || entry.element.upgrade().is_none());
        *table = kept;
        if let Some(component) = component {
            table.push(ComponentEntry {
                addr: address,
                element: element.downgrade(),
                component,
            });
        }
        removed
    });
    drop(removed);
}

/// `XamlBindingHelper.GetDataTemplateComponent(element)`.
pub fn get_data_template_component(
    element: &DependencyObject,
) -> Option<Rc<dyn DataTemplateComponent>> {
    let address = addr(element);
    COMPONENTS.with(|table| {
        let mut table = table.borrow_mut();
        table.retain(|entry| entry.element.upgrade().is_some());
        table
            .iter()
            .find(|entry| entry.addr == address)
            .map(|entry| Rc::clone(&entry.component))
    })
}

/// The per-repeater phasing state carried in `ItemsRepeaterData` (`ViewManager::m_phaser`).
#[derive(Default)]
pub(crate) struct PhaserState {
    /// `m_pendingElements`, newest first (`insert(begin, ...)`).
    pub(crate) pending: Vec<Weak<DependencyObject>>,
    /// `m_registeredForCallback`.
    pub(crate) registered_for_callback: bool,
}

/// `Phaser::PhaseElement(element, virtInfo)` (`Phaser.cpp:25-76`).
pub(crate) fn phase_element(repeater: &Strong<DependencyObject>, element: &Strong<DependencyObject>) {
    let Some(info) = ItemsRepeater::virtualization_info(repeater, element) else {
        return;
    };
    let mut next_phase = info.phase();
    let mut should_phase = false;

    if next_phase > 0 {
        if get_data_template_component(element).is_some() {
            // Perf optimization: RecyclingElementFactory sets up the virtualization info so we
            // don't need to update it here.
            should_phase = true;
        }
        // WinUI throws E_FAIL when a phase is set but no component exists; the port leaves the
        // element unphased.
    } else if next_phase == PHASE_NOT_SPECIFIED {
        // The element was not bootstrapped (a custom element factory): query for the
        // component and run phase 0 now.
        if let Some(component) = get_data_template_component(element) {
            component.recycle();
            let index = info.index();
            let data = ItemsRepeater::items_source_view(repeater)
                .map(|view| ItemsSourceView::get_at(&view, index))
                .unwrap_or(Value::Null);
            next_phase = component.process_bindings(&data, index, 0);
            view_manager::update_phase(repeater, element, next_phase);
            should_phase = next_phase > 0;
        }
    }

    if should_phase {
        with_repeater_data(repeater, |data| {
            data.phaser
                .pending
                .retain(|pending| !pending.upgrade().is_some_and(|e| e.ptr_eq(element)));
            // Insert at the top since work removes from the bottom, keeping the realization
            // order.
            data.phaser.pending.insert(0, element.downgrade());
        });
        register_for_callback(repeater);
    }
}

/// `Phaser::StopPhasing(element, virtInfo)` (`Phaser.cpp:78-95`).
pub(crate) fn stop_phasing(repeater: &DependencyObject, element: &Strong<DependencyObject>) {
    if get_data_template_component(element).is_some() {
        with_repeater_data(repeater, |data| {
            data.phaser
                .pending
                .retain(|pending| !pending.upgrade().is_some_and(|e| e.ptr_eq(element)));
        });
    }
    // Clean phasing information for this item.
    view_manager::update_phase(repeater, element, PHASE_NOT_SPECIFIED);
}

/// `Phaser::RegisterForCallback` (`Phaser.cpp:174-186`).
fn register_for_callback(repeater: &Strong<DependencyObject>) {
    let (link, last_element, register) = with_repeater_data(repeater, |data| {
        if data.phaser.registered_for_callback || data.phaser.pending.is_empty() {
            return (data.link, None, false);
        }
        data.phaser.registered_for_callback = true;
        (data.link, data.phaser.pending.last().cloned(), true)
    })
    .unwrap_or((0, None, false));
    if register {
        // Use the phase of the last one in the sorted list.
        let priority = last_element
            .and_then(|element| element.upgrade())
            .and_then(|element| ItemsRepeater::virtualization_info(repeater, &element))
            .map_or(0, |info| info.phase());
        build_tree_scheduler::register_work(priority, on_phased_work, link as usize);
    }
}

/// `Phaser::MarkCallbackRecieved` (`Phaser.cpp:188-191`).
fn mark_callback_received(repeater: &DependencyObject) {
    with_repeater_data(repeater, |data| data.phaser.registered_for_callback = false);
}

fn on_phased_work(ctx: usize) {
    let Some(repeater) = repeater_for(link_ctx(ctx as u64)) else {
        return;
    };
    do_phased_work_callback(&repeater);
}

fn rects_intersect(a: RectF, b: RectF) -> bool {
    !(b.x > a.x + a.width || b.x + b.width < a.x || b.y > a.y + a.height || b.y + b.height < a.y)
}

fn info_of(repeater: &DependencyObject, element: &DependencyObject) -> Option<VirtualizationInfo> {
    ItemsRepeater::virtualization_info(repeater, element)
}

/// `Phaser::ValidatePhaseOrdering` (`Phaser.cpp:193-200`): WinUI throws E_FAIL for a phase that
/// is not monotonically increasing; the port ends the element's phasing instead.
fn valid_phase_ordering(current_phase: i32, next_phase: i32) -> bool {
    !(next_phase > 0 && next_phase <= current_phase)
}

/// `Phaser::SortElements(visibleWindow)` (`Phaser.cpp:202-234`): visible-window elements last
/// (the callback walks from the end), phase ascending within each group.
fn sort_elements(repeater: &DependencyObject, visible_window: RectF, pending: &mut [Strong<DependencyObject>]) {
    pending.sort_by(|lhs, rhs| {
        let lhs_bounds = info_of(repeater, lhs).map(|info| info.arrange_bounds()).unwrap_or_default();
        let rhs_bounds = info_of(repeater, rhs).map(|info| info.arrange_bounds()).unwrap_or_default();
        let lhs_intersects = rects_intersect(lhs_bounds, visible_window);
        let rhs_intersects = rects_intersect(rhs_bounds, visible_window);
        if lhs_intersects == rhs_intersects {
            let lhs_phase = info_of(repeater, lhs).map_or(PHASE_NOT_SPECIFIED, |info| info.phase());
            let rhs_phase = info_of(repeater, rhs).map_or(PHASE_NOT_SPECIFIED, |info| info.phase());
            lhs_phase.cmp(&rhs_phase)
        } else if lhs_intersects {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Less
        }
    });
}

/// Writes the callback's remaining elements back into the repeater's pending list. Merges
/// rather than overwrites: `process_bindings` and `measure` may have phased new elements into
/// `queued` while the callback ran (WinUI mutates `m_pendingElements` in place). Those newly
/// queued entries stay first; an element queued again is not kept twice.
fn merge_pending(queued: &mut Vec<Weak<DependencyObject>>, remaining: &[Strong<DependencyObject>]) {
    let added: Vec<Strong<DependencyObject>> = queued.iter().filter_map(|element| element.upgrade()).collect();
    queued.extend(
        remaining
            .iter()
            .filter(|element| !added.iter().any(|queued| queued.ptr_eq(element)))
            .map(|element| element.downgrade()),
    );
}

/// `Phaser::DoPhasedWorkCallback` (`Phaser.cpp:97-172`).
fn do_phased_work_callback(repeater: &Strong<DependencyObject>) {
    mark_callback_received(repeater);

    let pending: Vec<Strong<DependencyObject>> = with_repeater_data(repeater, |data| {
        std::mem::take(&mut data.phaser.pending)
            .into_iter()
            .filter_map(|pending| pending.upgrade())
            .collect()
    })
    .unwrap_or_default();
    let mut pending = pending;

    if !pending.is_empty() && !build_tree_scheduler::should_yield() {
        let visible_window = viewport_manager::layout_visible_window(repeater);
        sort_elements(repeater, visible_window, &mut pending);
        let mut current_index = pending.len() as isize - 1;
        loop {
            let element = pending[current_index as usize].clone();
            let Some(info) = info_of(repeater, &element) else {
                pending.remove(current_index as usize);
                if pending.is_empty() || build_tree_scheduler::should_yield() {
                    break;
                }
                current_index -= 1;
                if current_index == -1 {
                    current_index = pending.len() as isize - 1;
                }
                continue;
            };
            let current_phase = info.phase();
            if current_phase > 0 {
                let Some(component) = get_data_template_component(&element) else {
                    pending.remove(current_index as usize);
                    if pending.is_empty() || build_tree_scheduler::should_yield() {
                        break;
                    }
                    current_index -= 1;
                    if current_index == -1 {
                        current_index = pending.len() as isize - 1;
                    }
                    continue;
                };
                let data = ItemsRepeater::items_source_view(repeater)
                    .map(|view| ItemsSourceView::get_at(&view, info.index()))
                    .unwrap_or(Value::Null);
                let mut next_phase = component.process_bindings(&data, -1, current_phase);
                if !valid_phase_ordering(current_phase, next_phase) {
                    next_phase = PHASE_REACHED_END;
                }
                let previous_available_size = element
                    .layout_storage::<LayoutStorage, _>(|state| state.previous_available_size)
                    .flatten()
                    .unwrap_or(SizeF {
                        width: f32::INFINITY,
                        height: f32::INFINITY,
                    });
                UIElement::measure(&element, previous_available_size);

                if next_phase > 0 {
                    view_manager::update_phase(repeater, &element, next_phase);
                    // If we are the first item or the current item's phase is higher than the
                    // next item's phase, move to the next item.
                    let previous_phase = if current_index > 0 {
                        info_of(repeater, &pending[(current_index - 1) as usize])
                            .map_or(i32::MAX, |info| info.phase())
                    } else {
                        i32::MAX
                    };
                    if current_index == 0 || next_phase > previous_phase {
                        current_index -= 1;
                    }
                } else {
                    pending.remove(current_index as usize);
                    current_index -= 1;
                }
            } else {
                // WinUI throws E_FAIL for a cleared element in the pending list; drop it.
                pending.remove(current_index as usize);
                current_index -= 1;
            }

            let pending_count = pending.len() as isize;
            if current_index == -1 {
                // Reached the top, start from the bottom again.
                current_index = pending_count - 1;
            } else if current_index > -1 && current_index < pending_count - 1 {
                // If the next element is outside the visible window and there are elements in
                // the visible window, go back to the visible window.
                let next_item_is_visible = info_of(repeater, &pending[current_index as usize])
                    .is_some_and(|info| rects_intersect(visible_window, info.arrange_bounds()));
                if !next_item_is_visible {
                    let have_visible_items = pending.last().is_some_and(|element| {
                        info_of(repeater, element)
                            .is_some_and(|info| rects_intersect(visible_window, info.arrange_bounds()))
                    });
                    if have_visible_items {
                        current_index = pending_count - 1;
                    }
                }
            }
            if pending.is_empty() || build_tree_scheduler::should_yield() {
                break;
            }
        }
    }

    with_repeater_data(repeater, |data| merge_pending(&mut data.phaser.pending, &pending));
    let has_pending = with_repeater_data(repeater, |data| !data.phaser.pending.is_empty()).unwrap_or(false);
    if has_pending {
        register_for_callback(repeater);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::border::Border;

    /// WR-03 regression: elements phased while the callback ran survive the write-back.
    #[test]
    fn merge_pending_keeps_elements_queued_during_the_callback() {
        let (a, b, c) = (Border::create(), Border::create(), Border::create());
        // `c` was phased by `process_bindings`/`measure` mid-callback; `b` was re-phased.
        let mut queued = vec![c.downgrade(), b.downgrade()];
        merge_pending(&mut queued, &[a.clone(), b.clone()]);
        let merged: Vec<Strong<DependencyObject>> = queued.iter().filter_map(|element| element.upgrade()).collect();
        assert_eq!(merged.len(), 3, "nothing lost, nothing duplicated");
        assert!(merged[0].ptr_eq(&c) && merged[1].ptr_eq(&b) && merged[2].ptr_eq(&a));
    }
}

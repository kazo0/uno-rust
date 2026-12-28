//! `Microsoft.UI.Xaml.Controls.VirtualizingStackPanel`: the legacy `ItemContainerGenerator`
//! driven virtualizing stack panel (LAYT-03, D-09).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VirtualizingStackPanel_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/VirtualizingStackPanel_Partial.h
//! Implements: Microsoft.UI.Xaml.Controls.VirtualizingStackPanel
//!
//! This is the separate legacy ICG path — it does not route through
//! `ModernCollectionBasePanel` (D-09). `OrientedVirtualizingPanel` supplies the shared
//! generation loop, `IScrollInfo` and cleanup; this file ports:
//! - `MeasureOverride` (`:675-1117`) and `ArrangeOverride` (`:1122-1405`): the generation loop
//!   starts at the first visible index, generates forward until the viewport is filled plus
//!   WinUI's 200 px precache window, fills the remaining space backwards and, once
//!   `should_measure_buffers` is set after the first arrange, fills the buffer on both sides.
//! - `SetVirtualizationState` (`:1616-1657`): `IsVirtualizing` is on when the panel has a
//!   scroll owner and the `VirtualizationMode` attached property is read from the items control
//!   (default `Recycling`, `GetVirtualizationModePropertyMetadata` `:13-16`).
//! - `OnPropertyChanged2` (`:636-655`), `OnCleanUpVirtualizedItemImpl` (`:657-667`),
//!   `get_LogicalOrientation`/`get_PhysicalOrientation` (`:1773-1804`),
//!   `IsLayoutBoundary`/`ComputeLayoutBoundary` (`:1839-1906`),
//!   `GetClosestElementInfo`/`GetInsertionIndex` (`:1807-1832`, `:1909-2040`),
//!   `ScrollIntoView`/`GetEstimatedOffsetForScrollIntoView`/`CorrectOffsetForScrollIntoView`
//!   (`:2044-2289`), `MeasureChildForItemsChanged` (`:2291-2301`),
//!   `AreScrollSnapPointsRegular` (`:77-88`).
//!
//! Deferred (not needed by this plan, recorded in the header):
//! - DirectManipulation zoom and transitions; the snap-point change events (not in the API
//!   model).
//! - `ComputeLayoutBoundary` cross-check against Uno's
//!   `VirtualizingStackPanel.mux.partial.cs`: identical (horizontal: left = index 0, right =
//!   last, top/bottom true; vertical: top = index 0, bottom = last, left/right true), so no
//!   deviation record is needed.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_VIRTUALIZINGSTACKPANEL_CLEANUPVIRTUALIZEDITEMEVENT,
    PROP_VIRTUALIZINGSTACKPANEL_ARESCROLLSNAPPOINTSREGULAR,
    PROP_VIRTUALIZINGSTACKPANEL_ISVIRTUALIZING, PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION,
    PROP_VIRTUALIZINGSTACKPANEL_VIRTUALIZATIONMODE, TYPE_VIRTUALIZINGSTACKPANEL,
};
use uno_props::events::{EventIndex, raise_direct_event};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, Value};
use uno_types::{PointF, RectF, SizeF};

use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::panel::panel_for_each_child;
use crate::scrolling::scroll_content_presenter_managed::scroller;
use crate::scrolling::ScrollViewer;
use crate::ui_element::UIElement;
use crate::virtualization::item_container_generator::{
    GeneratorDirection, GeneratorPosition, ItemContainerGenerator,
};
use crate::virtualization::layout_strategy_base::Orientation;
use crate::virtualization::oriented_virtualizing_panel::{
    CleanUpVirtualizedItemEventArgs, EXTRA_CONTAINER_ARRANGE_OFFSET, OrientedVirtualizingPanel, OnCleanUpVirtualizedItemOverrideFn,
    OrientedVirtualizingPanelOverrides, SCROLL_INTO_VIEW_DEFAULT, SCROLL_INTO_VIEW_LEADING,
    VIRTUALIZATION_MODE_RECYCLING, add_container_from_generator, arrange_extra_containers,
    can_horizontally_scroll, can_vertically_scroll, cleanup_containers, collect_recycled_containers,
    compute_index_of_first_visible_item, compute_logical_extent, compute_pixel_offset,
    compute_unrealized_children_estimated_dimension, create_oriented_virtualizing_panel_with,
    drain_ovp_class_data, fill_remaining_space, generate_previous_items, get_desired_size,
    get_realized_children, get_zoom_factor, horizontal_offset, in_recycling_mode,
    index_to_generator_position_for_start, is_horizontal, is_scrolling, is_virtualizing,
    measure_child, on_scroll_change, oriented_virtualizing_panel_default_value, physical_orientation,
    put_is_virtualizing, reset_scrolling, scroll_owner, set_virtualization_mode,
    update_logical_scroll_data, vertical_offset, viewport_height, viewport_width, visible_count,
    vsp_state_mut,
};
use crate::virtualization::virtualizing_panel::{VirtualizingPanel, vp_subclass, vp_subclass_mut};
use crate::virtualization::oriented_virtualizing_panel::OvpState;

/// `VirtualizingStackPanelOverrides`: the app-overridable `OnCleanUpVirtualizedItem`.
pub struct VirtualizingStackPanelOverrides {
    /// `OnCleanUpVirtualizedItem(e)`: when `Some`, the app override replaces raising the
    /// `CleanUpVirtualizedItem` event.
    pub on_clean_up_virtualized_item: Option<OnCleanUpVirtualizedItemOverrideFn>,
}

impl VirtualizingStackPanelOverrides {
    /// A table that overrides nothing.
    pub const NONE: VirtualizingStackPanelOverrides = VirtualizingStackPanelOverrides {
        on_clean_up_virtualized_item: None,
    };
}

static VSP_OVP_OVERRIDES: OrientedVirtualizingPanelOverrides = OrientedVirtualizingPanelOverrides {
    on_clean_up_virtualized_item_protected: Some(vsp_on_clean_up_virtualized_item),
    bring_index_into_view: Some(vsp_bring_index_into_view),
};

pub(crate) static VIRTUALIZING_STACK_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGSTACKPANEL),
    base: Some(OrientedVirtualizingPanel::class_vtable()),
    create: Some(create_virtualizing_stack_panel),
    on_property_changed: Some(vsp_property_changed),
    default_value: Some(vsp_default_value),
    drain_class_data: Some(drain_ovp_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(vsp_measure),
    arrange_override: Some(vsp_arrange),
    overrides: Some(&VSP_OVP_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_virtualizing_stack_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_oriented_virtualizing_panel_with(type_index, &VIRTUALIZING_STACK_PANEL_VTABLE)
}

fn enum_value(value: &Value) -> i64 {
    match value {
        Value::Enum(value) => *value,
        _ => 0,
    }
}

fn vsp_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_VIRTUALIZINGSTACKPANEL_ISVIRTUALIZING => Some(Value::Bool(is_virtualizing(object))),
        _ => oriented_virtualizing_panel_default_value(object, property),
    }
}

/// `OnPropertyChanged2` (`:636-655`).
fn vsp_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = VIRTUALIZING_STACK_PANEL_VTABLE.base.and_then(|base| base.find_property_changed()) {
        base(object, change);
    }
    match change.property.0 {
        PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION => {
            let orientation = enum_value(&change.new_value);
            vp_subclass_mut::<OvpState, _>(object, |state| state.orientation = orientation);
            reset_scrolling(object);
        }
        PROP_VIRTUALIZINGSTACKPANEL_ARESCROLLSNAPPOINTSREGULAR => {
            on_are_scroll_snap_points_regular_changed(object);
        }
        _ => {}
    }
}

/// `OnAreScrollSnapPointsRegularChanged` (`OrientedVirtualizingPanel_Partial.cpp:3622-3635`):
/// snap point change notifications are not in the API model, so this only clears cached keys.
fn on_are_scroll_snap_points_regular_changed(panel: &DependencyObject) {
    vp_subclass_mut::<OvpState, _>(panel, |state| {
        state.regular_snap_point_key = -1.0;
        state.irregular_snap_point_keys.clear();
    });
}

fn st<R>(panel: &DependencyObject, f: impl FnOnce(&OvpState) -> R) -> Option<R> {
    vp_subclass::<OvpState, R>(panel, f)
}

fn st_mut<R>(panel: &DependencyObject, f: impl FnOnce(&mut OvpState) -> R) -> Option<R> {
    vp_subclass_mut::<OvpState, R>(panel, f)
}

/// `SetVirtualizationState` (`:1616-1657`).
fn set_virtualization_state(panel: &DependencyObject, items_control: Option<&Strong<DependencyObject>>) {
    let mut mode = crate::virtualization::oriented_virtualizing_panel::VIRTUALIZATION_MODE_STANDARD;
    if let Some(control) = items_control {
        mode = match control.get_value(PropertyIndex(PROP_VIRTUALIZINGSTACKPANEL_VIRTUALIZATIONMODE)) {
            Value::Enum(value) => value,
            _ => VIRTUALIZATION_MODE_RECYCLING,
        };
        if is_scrolling(panel) {
            put_is_virtualizing(panel, true);
        }
    } else {
        put_is_virtualizing(panel, false);
    }
    set_virtualization_mode(panel, mode);
}

/// `MeasureOverride` (`:675-1117`).
fn vsp_measure(panel: &DependencyObject, available_size: SizeF) -> SizeF {
    if Weak::from_ref(panel).upgrade().is_none() {
        return SizeF::default();
    }
    st_mut(panel, |state| {
        state.in_measure = true;
        state.is_generating_new_containers = false;
    });
    let is_horizontal_orientation = is_horizontal(panel);
    let items_control = ItemsControl::get_items_owner(panel);
    let generator = if items_control.is_some() {
        let panel_strong = Weak::from_ref(panel).upgrade();
        panel_strong.and_then(|panel_strong| VirtualizingPanel::item_container_generator(&panel_strong))
    } else {
        None
    };
    let items_count = match &items_control {
        Some(control) => ItemCollection::size(&ItemsControl::items(control)),
        None => 0,
    };
    st_mut(panel, |state| {
        state.items_count = items_count;
        state.line_count = items_count;
    });
    set_virtualization_state(panel, items_control.as_ref());
    let scrolling = is_scrolling(panel);
    let zoom_factor = get_zoom_factor(panel);

    let mut available = available_size;
    let mut layout_slot_size = available_size;
    let mut stack_desired_size = SizeF::default();
    let mut logical_visible_space;
    if is_horizontal_orientation {
        available.width /= zoom_factor;
        layout_slot_size.width = f32::INFINITY;
        if scrolling && can_vertically_scroll(panel) {
            layout_slot_size.height = f32::INFINITY;
        }
        logical_visible_space = f64::from(available.width);
        stack_desired_size.height = if !available.height.is_infinite() { available.height } else { 0.0 };
    } else {
        available.height /= zoom_factor;
        layout_slot_size.height = f32::INFINITY;
        if scrolling && can_horizontally_scroll(panel) {
            layout_slot_size.width = f32::INFINITY;
        }
        logical_visible_space = f64::from(available.height);
        stack_desired_size.width = if !available.width.is_infinite() { available.width } else { 0.0 };
    }
    let last_available = st(panel, |state| state.last_set_available_size).unwrap_or_default();
    if available.height < last_available.height || available.width < last_available.width {
        st_mut(panel, |state| state.scroll.max_desired_size = SizeF::default());
    }
    st_mut(panel, |state| {
        state.last_set_available_size = available;
        state.last_set_child_layout_slot_size = layout_slot_size;
    });

    let (mut visible_start, mut first_item_offset) = compute_index_of_first_visible_item(panel, is_horizontal_orientation);
    st_mut(panel, |state| state.visible_start = visible_start);
    if is_virtualizing(panel) {
        cleanup_containers(panel, available);
    }
    let index_to_ensure = st(panel, |state| state.index_to_ensure_in_view).unwrap_or(-1);
    if index_to_ensure >= 0 {
        let viewport_size = if is_horizontal_orientation { available.width } else { available.height };
        correct_offset_for_scroll_into_view(
            panel,
            &mut first_item_offset,
            f64::from(viewport_size),
            is_horizontal_orientation,
            layout_slot_size,
        );
        // It moves the start with the offset.
        visible_start = st_mut(panel, |state| {
            state.index_to_ensure_in_view = -1;
            state.visible_start
        })
        .unwrap_or(visible_start);
    }
    let max_num_of_items_to_generate = items_count as i32;
    let mut start_pos = GeneratorPosition::new(-1, 0);
    if let Some(generator) = &generator
        && visible_start >= 0
        && ItemContainerGenerator::generator_position_from_index(generator, visible_start).is_some()
    {
        let (child_index, position) = index_to_generator_position_for_start(panel, visible_start);
        st_mut(panel, |state| state.first_visible_child_index = child_index);
        start_pos = position;
    }

    let mut fill_remaining = true;
    let mut last_viewport = -1i32;
    let mut visual_order_changed = false;
    st_mut(panel, |state| {
        state.visible_count = 0;
        state.before_trail = 0;
        state.after_trail = 0;
        state.precache_after_trail_size = 0.0;
    });
    if items_count > 0
        && let Some(generator) = &generator
    {
        ItemContainerGenerator::start_at(generator, start_pos, GeneratorDirection::Forward, true);
        let mut child_index = st(panel, |state| state.first_visible_child_index).unwrap_or(0);
        let mut i = visible_start;
        while i < items_count as i32 {
            let Some((child, newly_realized)) = ItemContainerGenerator::generate_next(generator) else {
                break;
            };
            add_container_from_generator(panel, child_index, &child, newly_realized, &mut visual_order_changed);
            child_index += 1;
            let child_desired_size = measure_child(panel, &child, layout_slot_size);
            let visible = st_mut(panel, |state| {
                state.visible_count += 1;
                state.visible_count
            })
            .unwrap_or(0);
            let raw_logical = f64::from(if is_horizontal_orientation { child_desired_size.width } else { child_desired_size.height });
            let mut child_logical = raw_logical;
            if i == visible_start {
                child_logical = raw_logical * (1.0 - first_item_offset);
                st_mut(panel, |state| state.precache_before_trail_size = raw_logical * first_item_offset);
            }
            if is_horizontal_orientation {
                stack_desired_size.width += child_logical as f32;
                stack_desired_size.height = stack_desired_size.height.max(child_desired_size.height);
            } else {
                stack_desired_size.height += child_logical as f32;
                stack_desired_size.width = stack_desired_size.width.max(child_desired_size.width);
            }
            if scrolling && last_viewport == -1 {
                logical_visible_space -= child_logical;
                if logical_visible_space <= 0.0 {
                    last_viewport = i;
                    st_mut(panel, |state| state.precache_after_trail_size = -logical_visible_space);
                }
            }
            if is_virtualizing(panel) {
                let (viewport_size, total_generated) = if is_horizontal_orientation {
                    (f64::from(available.width), f64::from(stack_desired_size.width))
                } else {
                    (f64::from(available.height), f64::from(stack_desired_size.height))
                };
                let before_trail = st(panel, |state| state.before_trail).unwrap_or(0);
                if visible + before_trail >= max_num_of_items_to_generate {
                    fill_remaining = false;
                    let precache_before = st(panel, |state| state.precache_before_trail_size).unwrap_or(0.0);
                    if precache_before > 0.0 && total_generated < viewport_size {
                        fill_remaining = true;
                    }
                    break;
                }
                if viewport_size <= total_generated {
                    fill_remaining = false;
                    if last_viewport != -1 && last_viewport != i {
                        st_mut(panel, |state| {
                            state.after_trail += 1;
                            state.precache_after_trail_size += child_logical;
                        });
                    }
                    let (after_trail, precache_after, window) = st(panel, |state| {
                        (state.after_trail, state.precache_after_trail_size, state.precache_window_size)
                    })
                    .unwrap_or((0, 0.0, 200.0));
                    if after_trail > 0 && precache_after >= window - logical_visible_space {
                        break;
                    }
                }
            }
            i += 1;
        }
        ItemContainerGenerator::stop(generator);
    }

    if scrolling {
        let extent = compute_logical_extent(panel, stack_desired_size, is_horizontal_orientation);
        if fill_remaining {
            fill_remaining_space(
                panel,
                &mut logical_visible_space,
                &mut stack_desired_size,
                layout_slot_size,
                is_horizontal_orientation,
                max_num_of_items_to_generate,
            );
        }
        let should_measure_buffers = st(panel, |state| state.should_measure_buffers).unwrap_or(false);
        let mut pre_cache_buffer = 0.0;
        if should_measure_buffers {
            let (window, precache_after) =
                st(panel, |state| (state.precache_window_size, state.precache_after_trail_size)).unwrap_or((200.0, 0.0));
            pre_cache_buffer = window + (window - precache_after).max(0.0);
        }
        generate_previous_items(
            panel,
            &mut pre_cache_buffer,
            &mut stack_desired_size,
            layout_slot_size,
            is_horizontal_orientation,
            false,
            max_num_of_items_to_generate,
        );

        let unused_buffer = {
            let (window, precache_before) =
                st(panel, |state| (state.precache_window_size, state.precache_before_trail_size)).unwrap_or((200.0, 0.0));
            (window - precache_before).max(0.0)
        };
        let first_unrealized_container_index =
            (visible_start + visible_count(panel)).max(0);
        let in_range = generator.as_ref().is_some_and(|generator| {
            ItemContainerGenerator::generator_position_from_index(generator, first_unrealized_container_index).is_some()
        });
        if should_measure_buffers
            && unused_buffer > 0.0
            && first_unrealized_container_index < items_count as i32
            && in_range
            && let Some(generator) = &generator
        {
            let (mut child_index, position) =
                index_to_generator_position_for_start(panel, first_unrealized_container_index);
            ItemContainerGenerator::start_at(generator, position, GeneratorDirection::Forward, true);
            let mut current_index = first_unrealized_container_index;
            let mut buffer = unused_buffer;
            loop {
                let (visible, before_trail) = st(panel, |state| (state.visible_count, state.before_trail)).unwrap_or((0, 0));
                if !(buffer > 0.0 && current_index < items_count as i32 && visible + before_trail < max_num_of_items_to_generate) {
                    break;
                }
                current_index += 1;
                let Some((child, newly_realized)) = ItemContainerGenerator::generate_next(generator) else {
                    break;
                };
                add_container_from_generator(panel, child_index, &child, newly_realized, &mut visual_order_changed);
                child_index += 1;
                let child_desired_size = measure_child(panel, &child, layout_slot_size);
                let child_logical =
                    f64::from(if is_horizontal_orientation { child_desired_size.width } else { child_desired_size.height });
                st_mut(panel, |state| {
                    state.visible_count += 1;
                    state.after_trail += 1;
                    state.precache_after_trail_size += child_logical;
                });
                if is_horizontal_orientation {
                    stack_desired_size.width += child_desired_size.width;
                    stack_desired_size.height = stack_desired_size.height.max(child_desired_size.height);
                } else {
                    stack_desired_size.height += child_desired_size.height;
                    stack_desired_size.width = stack_desired_size.width.max(child_desired_size.width);
                }
                buffer -= child_logical;
            }
            ItemContainerGenerator::stop(generator);
        }
        update_logical_scroll_data(
            panel,
            &mut stack_desired_size,
            available,
            logical_visible_space,
            extent,
            last_viewport,
            is_horizontal_orientation,
        );
    }

    let render_size = UIElement::render_size(panel);
    let view_port_size_in_pixels = f64::from(if is_horizontal_orientation { render_size.width } else { render_size.height });
    let viewport_changed = vsp_state_mut(panel, |vsp| {
        if (vsp.viewport_size_in_pixels - view_port_size_in_pixels).abs() > 1e-6 {
            vsp.viewport_size_in_pixels = view_port_size_in_pixels;
            true
        } else {
            false
        }
    })
    .unwrap_or(false);
    if viewport_changed {
        on_scroll_change(panel);
    }

    if is_virtualizing(panel) {
        cleanup_containers(panel, available);
        if in_recycling_mode(panel) {
            collect_recycled_containers(panel);
        }
    }

    if is_horizontal_orientation {
        stack_desired_size.width *= zoom_factor;
    } else {
        stack_desired_size.height *= zoom_factor;
    }
    st_mut(panel, |state| state.in_measure = false);
    stack_desired_size
}

/// `ArrangeOverride` (`:1122-1405`).
fn vsp_arrange(panel: &DependencyObject, arrange_size: RectF) -> SizeF {
    let orientation = physical_orientation(panel);
    let is_horizontal_orientation = orientation == Orientation::Horizontal;
    let zoom_factor = get_zoom_factor(panel);
    let _ = zoom_factor;
    st_mut(panel, |state| {
        state.scroll.arranged_x = state.scroll.computed_x;
        state.scroll.arranged_y = state.scroll.computed_y;
    });
    let estimated_offset = compute_unrealized_children_estimated_dimension(panel);
    let mut rc_child = RectF {
        x: 0.0,
        y: 0.0,
        width: arrange_size.width,
        height: arrange_size.height,
    };
    if is_horizontal_orientation {
        rc_child.x = estimated_offset;
    } else {
        rc_child.y = estimated_offset;
    }
    st_mut(panel, |state| {
        state.arranged_items_rect.x = rc_child.x;
        state.arranged_items_rect.y = rc_child.y;
    });
    let realized = get_realized_children(panel);
    let n_count = realized.len();
    let mut previous_child_size = 0.0f32;
    let (first_visible, before_trail, visible) = st(panel, |state| {
        (state.first_visible_child_index, state.before_trail, state.visible_count)
    })
    .unwrap_or((-1, 0, 0));
    for (index, child) in realized.iter().enumerate() {
        let child_size = UIElement::desired_size(child);
        if is_horizontal_orientation {
            rc_child.x += previous_child_size;
            previous_child_size = child_size.width;
            rc_child.width = previous_child_size;
            rc_child.height = arrange_size.height.max(child_size.height);
        } else {
            rc_child.y += previous_child_size;
            previous_child_size = child_size.height;
            rc_child.height = previous_child_size;
            rc_child.width = arrange_size.width.max(child_size.width);
        }
        let index_i32 = index as i32;
        let is_focus_child = (first_visible - before_trail > index_i32)
            || (visible + first_visible - 1 < index_i32);
        if is_focus_child {
            let focus_child = RectF {
                x: EXTRA_CONTAINER_ARRANGE_OFFSET,
                y: EXTRA_CONTAINER_ARRANGE_OFFSET,
                width: rc_child.width,
                height: rc_child.height,
            };
            previous_child_size = 0.0;
            UIElement::arrange(child, focus_child);
        } else {
            UIElement::arrange(child, rc_child);
            if is_horizontal_orientation {
                st_mut(panel, |state| {
                    state.arranged_items_rect.height = state.arranged_items_rect.height.max(rc_child.height);
                });
            } else {
                st_mut(panel, |state| {
                    state.arranged_items_rect.width = state.arranged_items_rect.width.max(rc_child.width);
                });
            }
        }
    }
    vsp_state_mut(panel, |vsp| {
        vsp.new_items_start_position = if is_horizontal_orientation {
            rc_child.x + rc_child.width
        } else {
            rc_child.y + rc_child.height
        };
    });
    st_mut(panel, |state| {
        if is_horizontal_orientation {
            state.arranged_items_rect.width = rc_child.x + rc_child.width - state.arranged_items_rect.x;
        } else {
            state.arranged_items_rect.height = rc_child.y + rc_child.height - state.arranged_items_rect.y;
        }
    });
    arrange_extra_containers(panel, is_horizontal_orientation);
    // `NotifySnapPointsChanges` (`:1379`): snap point change events are not in the API model.
    let _ = n_count;

    let should_measure_buffers = st(panel, |state| state.should_measure_buffers).unwrap_or(false);
    if !should_measure_buffers {
        set_fill_buffers_timer(panel);
    }
    st_mut(panel, |state| state.ignoring_transitions = false);
    SizeF {
        width: arrange_size.width,
        height: arrange_size.height,
    }
}

thread_local! {
    /// Panels with a queued fill-buffers invalidation, by address.
    static FILL_BUFFER_PANELS: RefCell<Vec<(usize, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
}

/// `SetFillBuffersTimer` (`VirtualizingPanel_Partial.cpp:303-344`): the first arrange sets
/// `should_measure_buffers` and queues a measure so the buffers are filled after layout.
fn set_fill_buffers_timer(panel: &DependencyObject) {
    let changed = st_mut(panel, |state| {
        if state.should_measure_buffers {
            false
        } else {
            state.should_measure_buffers = true;
            true
        }
    })
    .unwrap_or(false);
    if !changed {
        return;
    }
    let key = panel as *const DependencyObject as usize;
    FILL_BUFFER_PANELS.with(|panels| {
        let mut panels = panels.borrow_mut();
        panels.retain(|(existing, weak)| *existing != key && weak.upgrade().is_some());
        panels.push((key, Weak::from_ref(panel)));
    });
    if !uno_dispatch::run_async(uno_dispatch::CoreDispatcherPriority::Normal, invalidate_measure_cb, key as *mut c_void) {
        // No dispatcher on this thread: invalidate now; `should_measure_buffers` is already set
        // so the next measure fills the buffers once.
        UIElement::invalidate_measure(panel);
    }
}

extern "C" fn invalidate_measure_cb(ctx: *mut c_void) {
    let key = ctx as usize;
    let panel = FILL_BUFFER_PANELS.with(|panels| {
        panels
            .borrow()
            .iter()
            .find(|(existing, _)| *existing == key)
            .and_then(|(_, weak)| weak.upgrade())
    });
    if let Some(panel) = panel {
        UIElement::invalidate_measure(&panel);
    }
}

/// `OnCleanUpVirtualizedItemImpl` (`:657-667`): raises `CleanUpVirtualizedItemEvent` unless an
/// app override handles it.
fn vsp_on_clean_up_virtualized_item(panel: &Strong<DependencyObject>, args: &mut CleanUpVirtualizedItemEventArgs) {
    if let Some(hook) = panel
        .class()
        .overrides_chain::<VirtualizingStackPanelOverrides>()
        .find_map(|table| table.on_clean_up_virtualized_item)
    {
        hook(panel, args);
        return;
    }
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(panel.clone()));
    routed.set_payload(CleanUpVirtualizedItemEventArgs {
        value: args.value.clone(),
        ui_element: args.ui_element.clone(),
        cancel: args.cancel,
    });
    raise_direct_event(
        panel,
        EventIndex(EVENT_VIRTUALIZINGSTACKPANEL_CLEANUPVIRTUALIZEDITEMEVENT),
        &mut routed,
    );
    if let Some(payload) = routed.payload::<CleanUpVirtualizedItemEventArgs>() {
        args.cancel = payload.cancel;
    }
}

/// `AreScrollSnapPointsRegular` (`:77-88`): the property value.
pub fn are_scroll_snap_points_regular(panel: &DependencyObject) -> bool {
    matches!(
        panel.get_value(PropertyIndex(PROP_VIRTUALIZINGSTACKPANEL_ARESCROLLSNAPPOINTSREGULAR)),
        Value::Bool(true)
    )
}

/// `get_LogicalOrientation` (`:1773-1787`).
pub fn logical_orientation(panel: &DependencyObject) -> Orientation {
    physical_orientation(panel)
}

/// `get_PhysicalOrientation` (`:1790-1804`).
pub fn physical_orientation_of(panel: &DependencyObject) -> Orientation {
    physical_orientation(panel)
}

/// `ComputeLayoutBoundary` (`:1873-1906`): `(isLeftBoundary, isTopBoundary, isRightBoundary,
/// isBottomBoundary)`.
pub fn compute_layout_boundary(
    index: i32,
    item_count: i32,
    is_horizontal: bool,
) -> (bool, bool, bool, bool) {
    if is_horizontal {
        (index == 0, true, index == item_count - 1, true)
    } else {
        (true, index == 0, true, index == item_count - 1)
    }
}

/// `IsLayoutBoundary` (`:1839-1866`).
pub fn is_layout_boundary(panel: &DependencyObject, index: i32) -> (bool, bool, bool, bool) {
    let is_horizontal = physical_orientation(panel) == Orientation::Horizontal;
    let item_count = st(panel, |state| state.items_count as i32).unwrap_or(0);
    compute_layout_boundary(index, item_count, is_horizontal)
}

/// `GetClosestElementInfo` (`:1807-1818`)'s child index.
pub fn get_closest_element_info(panel: &DependencyObject, position: PointF) -> i32 {
    get_closest_or_insertion_index(panel, position, false)
}

/// `GetInsertionIndex` (`:1822-1832`).
pub fn get_insertion_index(panel: &DependencyObject, position: PointF) -> i32 {
    get_closest_or_insertion_index(panel, position, true)
}

/// `GetClosestOrInsertionIndex` (`:1909-2040`).
fn get_closest_or_insertion_index(panel: &DependencyObject, position: PointF, is_insertion_index: bool) -> i32 {
    let mut position = position;
    let is_horizontal_orientation = physical_orientation(panel) == Orientation::Horizontal;
    let mut total_width = 0.0f32;
    let mut total_height = 0.0f32;
    let offset = compute_pixel_offset(panel, is_horizontal_orientation);
    let zoom_factor = f64::from(get_zoom_factor(panel));
    let offset = if zoom_factor != 0.0 { offset / zoom_factor } else { offset };
    if is_horizontal_orientation {
        position.x -= offset as f32;
    } else {
        position.y -= offset as f32;
    }
    let (first_visible_start, first_item_offset) = compute_index_of_first_visible_item(panel, is_horizontal_orientation);
    let items_per_line = st(panel, |state| state.items_per_line.max(1) as i32).unwrap_or(1);
    let visible_start_index = (-1).max(first_visible_start * items_per_line);
    let realized = get_realized_children(panel);
    let n_count = realized.len() as i32;
    let (first_visible_child_index, visible) =
        st(panel, |state| (state.first_visible_child_index, state.visible_count)).unwrap_or((-1, 0));
    let mut insertion_or_closest_index = 0i32;
    let end = n_count.min(first_visible_child_index + visible);
    let mut child_index = first_visible_child_index;
    while child_index < end {
        let mut child_desired_size = if child_index >= 0 {
            realized
                .get(child_index as usize)
                .map(|child| get_desired_size(child))
                .unwrap_or_default()
        } else {
            SizeF::default()
        };
        if is_horizontal_orientation {
            if child_index == first_visible_child_index {
                child_desired_size.width *= (1.0 - first_item_offset) as f32;
            }
            total_width += child_desired_size.width;
            if position.x <= total_width {
                insertion_or_closest_index = child_index;
                if is_insertion_index && position.x >= total_width - child_desired_size.width / 2.0 {
                    insertion_or_closest_index += 1;
                }
                break;
            }
        } else {
            if child_index == first_visible_child_index {
                child_desired_size.height *= (1.0 - first_item_offset) as f32;
            }
            total_height += child_desired_size.height;
            if position.y <= total_height {
                insertion_or_closest_index = child_index;
                if is_insertion_index && position.y >= total_height - child_desired_size.height / 2.0 {
                    insertion_or_closest_index += 1;
                }
                break;
            }
        }
        child_index += 1;
    }
    if (is_horizontal_orientation && position.x >= total_width)
        || (!is_horizontal_orientation && position.y >= total_height)
    {
        insertion_or_closest_index = if is_insertion_index { n_count } else { n_count - 1 };
    }
    insertion_or_closest_index - first_visible_child_index + visible_start_index
}

/// `ScrollIntoView` (`:2044-2141`).
pub fn scroll_into_view(panel: &DependencyObject, index: u32, is_group_item_index: bool, alignment: i64) {
    let _ = is_group_item_index; // grouping is 08-04
    let group_index = f64::from(index);
    let owner = scroll_owner(panel);
    let scroller = owner.as_ref().and_then(|owner| scroller(owner));
    let is_horizontal_orientation = physical_orientation(panel) == Orientation::Horizontal;
    if !is_horizontal_orientation {
        match alignment {
            SCROLL_INTO_VIEW_LEADING => scroll_to_vertical(panel, scroller.as_ref(), group_index),
            _ => {
                let vertical = vertical_offset(panel);
                let viewport = viewport_height(panel);
                if vertical - group_index > 0.0 || viewport < 1.0 {
                    scroll_to_vertical(panel, scroller.as_ref(), group_index);
                } else if vertical + viewport < group_index + 1.0 {
                    let (scroll_to_offset, index_to_ensure) =
                        get_estimated_offset_for_scroll_into_view(panel, group_index, viewport, false);
                    scroll_to_vertical(panel, scroller.as_ref(), scroll_to_offset);
                    st_mut(panel, |state| state.index_to_ensure_in_view = index_to_ensure);
                }
            }
        }
    } else {
        match alignment {
            SCROLL_INTO_VIEW_LEADING => scroll_to_horizontal(panel, scroller.as_ref(), group_index),
            _ => {
                let horizontal = horizontal_offset(panel);
                let viewport = viewport_width(panel);
                if horizontal - group_index > 0.0 || viewport < 1.0 {
                    scroll_to_horizontal(panel, scroller.as_ref(), group_index);
                } else if horizontal + viewport < group_index + 1.0 {
                    let (scroll_to_offset, index_to_ensure) =
                        get_estimated_offset_for_scroll_into_view(panel, group_index, viewport, true);
                    scroll_to_horizontal(panel, scroller.as_ref(), scroll_to_offset);
                    st_mut(panel, |state| state.index_to_ensure_in_view = index_to_ensure);
                }
            }
        }
    }
}

fn scroll_to_vertical(panel: &DependencyObject, scroller: Option<&Strong<DependencyObject>>, offset: f64) {
    if let Some(scroller) = scroller {
        let _ = ScrollViewer::scroll_to_vertical_offset(scroller, offset);
    } else {
        OrientedVirtualizingPanel::set_vertical_offset(panel, offset);
    }
}

fn scroll_to_horizontal(panel: &DependencyObject, scroller: Option<&Strong<DependencyObject>>, offset: f64) {
    if let Some(scroller) = scroller {
        let _ = ScrollViewer::scroll_to_horizontal_offset(scroller, offset);
    } else {
        OrientedVirtualizingPanel::set_horizontal_offset(panel, offset);
    }
}

/// `GetEstimatedOffsetForScrollIntoView` (`:2146-2205`).
fn get_estimated_offset_for_scroll_into_view(
    panel: &DependencyObject,
    index: f64,
    viewport_size: f64,
    is_horizontal_orientation: bool,
) -> (f64, i32) {
    let available_size = st(panel, |state| {
        if is_horizontal_orientation {
            state.last_set_available_size.width
        } else {
            state.last_set_available_size.height
        }
    })
    .unwrap_or(0.0);
    let mut scroll_to_offset = index - viewport_size + 1.0;
    let mut index_to_ensure_in_view = -1;
    let mut child_size = 0.0f32;
    let mut logical_index = index as i32;
    let generator = Weak::from_ref(panel)
        .upgrade()
        .and_then(|panel| VirtualizingPanel::item_container_generator(&panel));
    if let Some(generator) = generator {
        let realized = get_realized_children(panel);
        let n_count = realized.len() as i32;
        if logical_index < n_count {
            let mut position = ItemContainerGenerator::generator_position_from_index(&generator, logical_index)
                .unwrap_or(GeneratorPosition::new(-1, 0));
            let mut current_realized_index = position.index.max(0) as usize;
            let mut available = available_size;
            while position.offset == 0 && (current_realized_index as i32) < n_count && available > child_size {
                available -= child_size;
                if let Some(child) = realized.get(current_realized_index) {
                    let desired = get_desired_size(child);
                    child_size = if is_horizontal_orientation { desired.width } else { desired.height };
                }
                logical_index -= 1;
                position = ItemContainerGenerator::generator_position_from_index(&generator, logical_index)
                    .unwrap_or(GeneratorPosition::new(-1, 0));
                current_realized_index = position.index.max(0) as usize;
            }
            logical_index += 1;
        }
        if available_size <= child_size && child_size > 0.0 {
            scroll_to_offset = f64::from(logical_index) + f64::from(child_size - available_size) / f64::from(child_size);
        } else {
            index_to_ensure_in_view = index as i32;
        }
    }
    (scroll_to_offset, index_to_ensure_in_view)
}

/// `CorrectOffsetForScrollIntoView` (`:2209-2289`).
fn correct_offset_for_scroll_into_view(
    panel: &DependencyObject,
    first_item_offset: &mut f64,
    viewport_size: f64,
    is_horizontal_orientation: bool,
    layout_slot_size: SizeF,
) {
    let index_to_ensure = st(panel, |state| state.index_to_ensure_in_view).unwrap_or(-1);
    let items_count = st(panel, |state| state.items_count as i32).unwrap_or(0);
    let mut current_index = if index_to_ensure < items_count { index_to_ensure } else { items_count - 1 };
    if current_index == -1 {
        return;
    }
    st_mut(panel, |state| state.index_to_ensure_in_view = -1);
    let Some(generator) = Weak::from_ref(panel)
        .upgrade()
        .and_then(|panel| VirtualizingPanel::item_container_generator(&panel))
    else {
        return;
    };
    let mut used_size = 0.0f64;
    let mut child_desired_size = SizeF::default();
    let mut visual_order_changed = false;
    while used_size < viewport_size && current_index >= 0 {
        let (child_index, position) = index_to_generator_position_for_start(panel, current_index);
        ItemContainerGenerator::start_at(&generator, position, GeneratorDirection::Forward, true);
        let generated = ItemContainerGenerator::generate_next(&generator);
        let Some((child, newly_realized)) = generated else {
            ItemContainerGenerator::stop(&generator);
            break;
        };
        add_container_from_generator(panel, child_index, &child, newly_realized, &mut visual_order_changed);
        child_desired_size = measure_child(panel, &child, layout_slot_size);
        used_size += f64::from(if is_horizontal_orientation { child_desired_size.width } else { child_desired_size.height });
        current_index -= 1;
        ItemContainerGenerator::stop(&generator);
    }
    current_index += 1;
    if used_size >= viewport_size {
        st_mut(panel, |state| state.visible_start = current_index);
        if is_horizontal_orientation && child_desired_size.width > 0.0 {
            let offset = f64::from(current_index) + (used_size - viewport_size) / f64::from(child_desired_size.width);
            st_mut(panel, |state| state.scroll.offset_x = offset);
            *first_item_offset = offset - offset.floor();
        } else if child_desired_size.height > 0.0 {
            let offset = f64::from(current_index) + (used_size - viewport_size) / f64::from(child_desired_size.height);
            st_mut(panel, |state| state.scroll.offset_y = offset);
            *first_item_offset = offset - offset.floor();
        }
    }
}

/// `BringIndexIntoView` through `VirtualizingPanelOverrides` (the `VirtualizingStackPanel` hook).
fn vsp_bring_index_into_view(panel: &Strong<DependencyObject>, index: i32) {
    scroll_into_view(panel, index.max(0) as u32, false, SCROLL_INTO_VIEW_DEFAULT);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.VirtualizingStackPanel`.
pub struct VirtualizingStackPanel;

impl VirtualizingStackPanel {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VIRTUALIZING_STACK_PANEL_VTABLE
    }

    /// Creates a VirtualizingStackPanel.
    pub fn create() -> Strong<DependencyObject> {
        create_virtualizing_stack_panel(TypeIndex(TYPE_VIRTUALIZINGSTACKPANEL))
    }

    /// `GetVirtualizationMode` (attached property on an `ItemsControl`): 0 Standard, 1 Recycling.
    pub fn get_virtualization_mode(control: &DependencyObject) -> i64 {
        match control.get_value(PropertyIndex(PROP_VIRTUALIZINGSTACKPANEL_VIRTUALIZATIONMODE)) {
            Value::Enum(value) => value,
            _ => VIRTUALIZATION_MODE_RECYCLING,
        }
    }

    /// `SetVirtualizationMode` (attached property on an `ItemsControl`).
    pub fn set_virtualization_mode(control: &DependencyObject, mode: i64) {
        let _ = control.set_value(
            PropertyIndex(PROP_VIRTUALIZINGSTACKPANEL_VIRTUALIZATIONMODE),
            Value::Enum(mode),
        );
    }

    /// `Orientation` (0 Vertical, 1 Horizontal).
    pub fn orientation(panel: &DependencyObject) -> Orientation {
        physical_orientation(panel)
    }

    /// `AreScrollSnapPointsRegular`.
    pub fn are_scroll_snap_points_regular(panel: &DependencyObject) -> bool {
        are_scroll_snap_points_regular(panel)
    }

    /// `IsVirtualizing`.
    pub fn is_virtualizing(panel: &DependencyObject) -> bool {
        is_virtualizing(panel)
    }

    /// `IsLayoutBoundary`: `(isLeft, isTop, isRight, isBottom)`.
    pub fn is_layout_boundary(panel: &DependencyObject, index: i32) -> (bool, bool, bool, bool) {
        is_layout_boundary(panel, index)
    }

    /// `ComputeLayoutBoundary`: `(isLeft, isTop, isRight, isBottom)`.
    pub fn compute_layout_boundary(
        index: i32,
        item_count: i32,
        is_horizontal: bool,
    ) -> (bool, bool, bool, bool) {
        compute_layout_boundary(index, item_count, is_horizontal)
    }

    /// `ScrollIntoView(index, isGroupItemIndex, alignment)`.
    pub fn scroll_into_view(panel: &DependencyObject, index: u32, is_group_item_index: bool, alignment: i64) {
        scroll_into_view(panel, index, is_group_item_index, alignment);
    }

    /// `GetInsertionIndex`.
    pub fn get_insertion_index(panel: &DependencyObject, position: PointF) -> i32 {
        get_insertion_index(panel, position)
    }

    /// `GetClosestElementInfo`'s child index.
    pub fn get_closest_element_info(panel: &DependencyObject, position: PointF) -> i32 {
        get_closest_element_info(panel, position)
    }
}

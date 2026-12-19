//! `Microsoft.UI.Xaml.Controls.Primitives.TickBar`: the Panel of 1-pixel tick marks a `Slider`
//! template places along its track (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TickBar_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TickBar_Partial.h
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.TickBar
//!
//! - `ArrangeOverride` (:39-290): inside a Slider template, one Rectangle per visible tick (the
//!   tick count from `(Maximum - Minimum) / TickFrequency`, thinned so ticks stay at least
//!   `MIN_TICKMARK_GAP` = 20 px apart, TickBar_Partial.h:8, plus the first tick), each one device
//!   pixel thick, filled with `Fill`, spread over the track minus the thumb length and starting
//!   under the thumb's centre; reversed and vertical sliders count from the far end. A
//!   `TickFrequency` of 0 or less draws nothing. Children are added or removed to match.
//! - `OnPropertyChanged2`/`PropagateFill` (:293-335): a `Fill` change repaints every tick.
//!
//! The Fluent Slider template declares six TickBars, so the template cannot load without this
//! type.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SHAPE_FILL, PROP_SLIDER_ISDIRECTIONREVERSED,
    PROP_SLIDER_TICKFREQUENCY, PROP_TICKBAR_FILL, TYPE_SLIDER, TYPE_TICKBAR,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};
use uno_types::{RectF, SizeF};

use crate::live_tree::children_of;
use crate::panel::{PANEL_VTABLE, Panel, create_panel_object, drain_panel_class_data, panel_default_value, panel_for_each_child};
use crate::range::slider::{Slider, thumb_length};
use crate::scrolling::RangeBase;
use crate::shapes::Rectangle;
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;

static TICK_BAR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TICKBAR),
    base: Some(&PANEL_VTABLE),
    create: Some(create_tick_bar),
    default_value: Some(panel_default_value),
    drain_class_data: Some(drain_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    on_property_changed: Some(tick_bar_property_changed),
    arrange_override: Some(tick_bar_arrange),
    ..ClassVTable::EMPTY
};

/// `MIN_TICKMARK_GAP` (TickBar_Partial.h:8).
const MIN_TICKMARK_GAP: f64 = 20.0;

fn create_tick_bar(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_panel_object(type_index, &TICK_BAR_VTABLE)
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// `DoubleUtil::AreClose`.
fn are_close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() < (a.abs() + b.abs() + 10.0) * f64::EPSILON
}

/// `TickBar::ArrangeOverride` (:39-290).
fn tick_bar_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let final_size = SizeF { width: final_rect.width, height: final_rect.height };
    let Some(slider) = uno_props::namescope::templated_parent(element)
        .filter(|parent| is_assignable_from(TypeIndex(TYPE_SLIDER), parent.type_index()))
    else {
        return final_size;
    };
    let tick_frequency = get_f64(&slider, PROP_SLIDER_TICKFREQUENCY);
    if tick_frequency < 0.0 || are_close(tick_frequency, 0.0) {
        return final_size;
    }
    let single_pixel = 1.0 / f64::from(crate::content_root::rasterization_scale_for(element));
    let vertical = Slider::orientation(&slider) != 1;
    let (final_length, mut tick) = if vertical {
        (f64::from(final_size.height), RectF { x: 0.0, y: 0.0, width: final_size.width, height: single_pixel as f32 })
    } else {
        (f64::from(final_size.width), RectF { x: 0.0, y: 0.0, width: single_pixel as f32, height: final_size.height })
    };
    // The track length minus the thumb length, in the direction of orientation.
    let thumb = thumb_length(&slider);
    let visual_range = final_length - thumb;
    let (min, max) = (RangeBase::minimum(&slider), RangeBase::maximum(&slider));
    // One tick at the end of each full interval and one more at the start.
    let num_intervals = 1.0_f64.max((max - min) / tick_frequency);
    let mut tick_mark_number = num_intervals.floor() as u32;
    let mut interval = 1.0_f64.max(visual_range / num_intervals);
    if interval < MIN_TICKMARK_GAP && !are_close(interval, MIN_TICKMARK_GAP) {
        // Ticks are never closer than MIN_TICKMARK_GAP: keep every n-th logical tick.
        let ratio = (MIN_TICKMARK_GAP / interval).ceil() as u32;
        interval *= f64::from(ratio);
        tick_mark_number /= ratio;
    }
    tick_mark_number += 1;

    let Some(children) = Panel::children(element) else { return final_size };
    let existing = UIElementCollection::size(&children);
    if existing > tick_mark_number {
        for _ in tick_mark_number..existing {
            let _ = UIElementCollection::remove_at_end(&children);
        }
    } else {
        let fill = element.get_value(PropertyIndex(PROP_TICKBAR_FILL));
        for _ in existing..tick_mark_number {
            let mark = Rectangle::create();
            let (width, height) = if vertical {
                (f64::from(final_size.width), single_pixel)
            } else {
                (single_pixel, f64::from(final_size.height))
            };
            let _ = mark.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width));
            let _ = mark.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(height));
            let _ = mark.set_value(PropertyIndex(PROP_SHAPE_FILL), fill.clone());
            let _ = UIElementCollection::append(&children, Value::Object(mark));
        }
    }

    // The first tick sits under the thumb's centre at its starting position.
    let thumb_offset = 0.0_f64.max((thumb - single_pixel) / 2.0);
    let reversed = matches!(slider.get_value(PropertyIndex(PROP_SLIDER_ISDIRECTIONREVERSED)), Value::Bool(true));
    for (j, child) in children_of(element).into_iter().take(tick_mark_number as usize).enumerate() {
        let j = j as f64;
        let offset = if vertical == reversed {
            thumb_offset + j * interval
        } else {
            final_length - (thumb_offset + single_pixel) - j * interval
        };
        if vertical {
            tick.y = offset as f32;
        } else {
            tick.x = offset as f32;
        }
        UIElement::arrange(&child, tick);
    }
    final_size
}

/// `OnPropertyChanged2` (:293-308) with `PropagateFill` (:310-335).
fn tick_bar_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = PANEL_VTABLE.find_property_changed() {
        base(object, change);
    }
    if change.property.0 == PROP_TICKBAR_FILL {
        for child in children_of(object) {
            let _ = child.set_value(PropertyIndex(PROP_SHAPE_FILL), change.new_value.clone());
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.TickBar`.
pub struct TickBar;

impl TickBar {
    /// The class vtable (`TYPE_TICKBAR`, base `Panel`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &TICK_BAR_VTABLE
    }

    /// `TickBar()`.
    pub fn create() -> Strong<DependencyObject> {
        create_tick_bar(TypeIndex(TYPE_TICKBAR))
    }
}

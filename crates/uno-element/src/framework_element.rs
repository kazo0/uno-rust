//! `Microsoft.UI.Xaml.FrameworkElement`: the layout and naming base of elements (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   winui@14364e6c src/dxaml/xcp/components/elements/FrameworkElement.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElement_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElement_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore_namescope.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/IFrameworkElement.cs
//! Implements: Microsoft.UI.Xaml.FrameworkElement
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs
//!
//! Phase 2 lands the object-model slice: the class vtable in the
//! UIElement -> FrameworkElement -> Panel/Control chain, the `Loaded`/`Unloaded` events and
//! `FindName`. Their timing (Loaded on the next tick in request order, Unloaded queued parent
//! first by `LeaveImpl`, framework.cpp:2433-2443) lives in `event_manager` and `live_tree`;
//! `FindName` (`FindNameImpl` -> `CCoreServices::TryGetElementByName`) lives in `namescope`.
//! Measure/arrange and template application are Phase 3 and Phase 4.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_LOADED, EVENT_FRAMEWORKELEMENT_UNLOADED,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{PointF, RectF, SizeF};

use crate::layout_storage::LayoutStorage;
use crate::routed_event::EventIndex;
use crate::ui_element::{UI_ELEMENT_VTABLE, layout_round_value, use_layout_rounding};

pub(crate) static FRAMEWORK_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(&UI_ELEMENT_VTABLE),
    ..ClassVTable::EMPTY
};

/// Entry points for `Microsoft.UI.Xaml.FrameworkElement`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct FrameworkElement;

impl FrameworkElement {
    /// The class vtable, for base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FRAMEWORK_ELEMENT_VTABLE
    }

    /// `FrameworkElement.Loaded`: raised on the next tick after the element enters a live tree.
    pub const LOADED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_LOADED);

    /// `FrameworkElement.Unloaded`: captured when the element leaves the live tree and raised
    /// on the next tick, parent before children.
    pub const UNLOADED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_UNLOADED);

    /// `FrameworkElement.FindName`: resolves `name` in the namescope that governs `element`
    /// (`FrameworkElement::FindNameImpl` -> `CCoreServices::TryGetElementByName`). A template
    /// member resolves through its templated parent's template namescope; any other element
    /// walks parents to the nearest standard namescope owner (a page root or UserControl).
    /// Returns `None` for an empty or unknown name; names compare as exact, case-sensitive
    /// strings.
    pub fn find_name(element: &DependencyObject, name: &str) -> Option<Strong<DependencyObject>> {
        crate::namescope::find_name(element, name)
    }
}

/// `CFrameworkElement::MeasureCore` (`framework.cpp:1474`): the layout wrapper around the
/// class's `MeasureOverride` slot. Task 1 is the tracer slice; the margin/min/max/clipping
/// constraints land in Task 2.
pub(crate) fn measure_core(element: &DependencyObject, available: SizeF) -> SizeF {
    let mut desired = match element.class().find_measure_override() {
        Some(hook) => hook(element, available),
        None => SizeF::default(),
    };
    if use_layout_rounding(element) {
        desired.width = layout_round_value(desired.width, crate::content_root::rasterization_scale_for(element));
        desired.height = layout_round_value(desired.height, crate::content_root::rasterization_scale_for(element));
    }
    element.with_layout_storage::<LayoutStorage, _>(|state| {
        state.unclipped_desired_size = desired;
    });
    desired
}

/// `CFrameworkElement::ArrangeCore` (`framework.cpp:1728`): the layout wrapper around the
/// class's `ArrangeOverride` slot. Task 1 is the tracer slice; the margin/min/max/clipping
/// constraints land in Task 2.
pub(crate) fn arrange_core(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let unclipped =
        element.with_layout_storage::<LayoutStorage, _>(|state| state.unclipped_desired_size);
    let ha = alignment_horizontal(element);
    let va = alignment_vertical(element);
    let mut arrange_size = SizeF {
        width: final_rect.width,
        height: final_rect.height,
    };
    // Alignment != Stretch arranges at the unclipped desired size (framework.cpp:1786-1795).
    if ha != HORIZONTAL_ALIGNMENT_STRETCH {
        arrange_size.width = unclipped.width;
    }
    if va != VERTICAL_ALIGNMENT_STRETCH {
        arrange_size.height = unclipped.height;
    }
    let arrange_rect = RectF {
        x: 0.0,
        y: 0.0,
        width: arrange_size.width,
        height: arrange_size.height,
    };
    let inner_ink_size = match element.class().find_arrange_override() {
        Some(hook) => hook(element, arrange_rect),
        None => arrange_size,
    };
    let scale = crate::content_root::rasterization_scale_for(element);
    let render_size = if scale != 1.0 && use_layout_rounding(element) {
        SizeF {
            width: layout_round_value(inner_ink_size.width, scale),
            height: layout_round_value(inner_ink_size.height, scale),
        }
    } else {
        inner_ink_size
    };
    let client_size = SizeF {
        width: final_rect.width.max(0.0),
        height: final_rect.height.max(0.0),
    };
    let (mut offset_x, mut offset_y) = compute_alignment_offset(ha, va, client_size, render_size);
    offset_x += final_rect.x;
    offset_y += final_rect.y;
    if use_layout_rounding(element) {
        offset_x = layout_round_value(offset_x, scale);
        offset_y = layout_round_value(offset_y, scale);
    }
    element.with_layout_storage::<LayoutStorage, _>(|state| {
        state.render_size = render_size;
        state.offset = PointF {
            x: offset_x,
            y: offset_y,
        };
    });
    render_size
}

/// `HorizontalAlignment` enum values (`Microsoft.UI.Xaml.HorizontalAlignment`).
const HORIZONTAL_ALIGNMENT_LEFT: i64 = 0;
const HORIZONTAL_ALIGNMENT_CENTER: i64 = 1;
const HORIZONTAL_ALIGNMENT_RIGHT: i64 = 2;
const HORIZONTAL_ALIGNMENT_STRETCH: i64 = 3;

/// `VerticalAlignment` enum values (`Microsoft.UI.Xaml.VerticalAlignment`).
const VERTICAL_ALIGNMENT_TOP: i64 = 0;
const VERTICAL_ALIGNMENT_CENTER: i64 = 1;
const VERTICAL_ALIGNMENT_BOTTOM: i64 = 2;
const VERTICAL_ALIGNMENT_STRETCH: i64 = 3;

fn alignment_horizontal(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT)) {
        Value::Enum(value) => value,
        _ => HORIZONTAL_ALIGNMENT_STRETCH,
    }
}

fn alignment_vertical(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT)) {
        Value::Enum(value) => value,
        _ => VERTICAL_ALIGNMENT_STRETCH,
    }
}

/// `CFrameworkElement::ComputeAlignmentOffset` (`framework.cpp:2096-2131`): degenerate
/// Stretch to Top-Left when the ink is larger than the client area, else Center/Stretch center
/// and Right/Bottom align.
pub(crate) fn compute_alignment_offset(
    mut ha: i64,
    mut va: i64,
    client_size: SizeF,
    ink_size: SizeF,
) -> (f32, f32) {
    if ha == HORIZONTAL_ALIGNMENT_STRETCH && ink_size.width > client_size.width {
        ha = HORIZONTAL_ALIGNMENT_LEFT;
    }
    if va == VERTICAL_ALIGNMENT_STRETCH && ink_size.height > client_size.height {
        va = VERTICAL_ALIGNMENT_TOP;
    }
    let offset_x = if ha == HORIZONTAL_ALIGNMENT_CENTER || ha == HORIZONTAL_ALIGNMENT_STRETCH {
        (client_size.width - ink_size.width) / 2.0
    } else if ha == HORIZONTAL_ALIGNMENT_RIGHT {
        client_size.width - ink_size.width
    } else {
        0.0
    };
    let offset_y = if va == VERTICAL_ALIGNMENT_CENTER || va == VERTICAL_ALIGNMENT_STRETCH {
        (client_size.height - ink_size.height) / 2.0
    } else if va == VERTICAL_ALIGNMENT_BOTTOM {
        client_size.height - ink_size.height
    } else {
        0.0
    };
    (offset_x, offset_y)
}

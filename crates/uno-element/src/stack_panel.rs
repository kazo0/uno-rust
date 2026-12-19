//! `Microsoft.UI.Xaml.Controls.StackPanel`: arranges children in a single line, vertically or
//! horizontally, with `Spacing` and its own border/padding (LAYT-02), and implements
//! `IScrollSnapPointsInfo` over its children (LAYT-05).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/StackPanel.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/StackPanel_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.mux.partial.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.uno.cs
//! Implements: Microsoft.UI.Xaml.Controls.StackPanel
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.Layout.cs
//!
//! `MeasureOverride` (StackPanel.cpp:24-88): each child is measured with infinite space on the
//! stacking axis and the available size minus the combined border/padding on the other axis;
//! the desired size is the sum on the stacking axis plus `Spacing * (visibleChildren - 1)`, the
//! maximum on the cross axis, plus the combined thickness. `ArrangeOverride` (StackPanel.cpp:90-140)
//! starts from `CBorder::HelperGetInnerRect`, gives each child its desired size on the stacking
//! axis (and at least the inner size on the cross axis), and advances by the child's desired
//! size plus spacing after a visible child. A collapsed child measures 0x0 (`UIElement::measure`),
//! so it takes no space and adds no spacing.
//!
//! `IScrollSnapPointsInfo` (WinUI `StackPanel_Partial.cpp` snap-point methods; Uno
//! `StackPanel.mux.cs:121-751` and `StackPanel.mux.partial.cs`): irregular snap points sit at
//! each child's near/center/far edge, offset by the panel's own lower margin (not for the first
//! child when near-aligned) and capped at 254 (WinUI stores the key count in a byte). Regular
//! snap points use the first child's size as the interval and `AreScrollSnapPointsRegular` as
//! the flag. The `*SnapPointsChanged` events are raised after arrange when the cached keys
//! changed and a handler is registered; Uno's handler-count bookkeeping (`HasHandlers`) is
//! replaced by asking the event list (`has_handler`) at arrange time, which gives the same
//! notifications for add/remove. Querying irregular snap points while the panel is regular
//! returns an empty list (WinUI throws `InvalidOperationException`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_ISCROLLSNAPPOINTSINFO_HORIZONTALSNAPPOINTSCHANGED,
    EVENT_ISCROLLSNAPPOINTSINFO_VERTICALSNAPPOINTSCHANGED, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_STACKPANEL_ARESCROLLSNAPPOINTSREGULAR, PROP_STACKPANEL_ORIENTATION, PROP_STACKPANEL_SPACING,
    TYPE_STACKPANEL,
};
use uno_props::events::{has_handler, raise_direct_event};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, StructValue, Value};
use uno_types::{RectF, SizeF, Thickness};

use crate::border::{helper_get_combined_thickness, helper_get_inner_rect};
use crate::live_tree::children_of;
use crate::panel::{
    PANEL_VTABLE, PanelData, create_panel_object, drain_panel_class_data, panel_default_value,
    panel_extra, panel_extra_mut, panel_for_each_child, set_panel_extra,
};
use crate::routed_event::EventIndex;
use crate::ui_element::{UIElement, is_collapsed};

/// `DirectUI::Orientation` enum values (`Microsoft.UI.Xaml.Controls.Orientation`).
const ORIENTATION_VERTICAL: i64 = 0;
const ORIENTATION_HORIZONTAL: i64 = 1;
/// `SnapPointsAlignment` values.
const SNAP_ALIGNMENT_NEAR: i64 = 0;
const SNAP_ALIGNMENT_FAR: i64 = 2;
/// WinUI stores the irregular snap point key count in a `uint8_t` and reserves 255 for
/// "uninitialized", so at most 254 snap points are returned (`StackPanel.mux.cs:162-163`).
const MAX_IRREGULAR_SNAP_POINTS: usize = 254;

/// StackPanel's snap point key cache (`StackPanel.mux.cs` fields). Defaults match WinUI:
/// `m_regularSnapPointKey = -1.0`, `m_cIrregularSnapPointKeys = UINT8_MAX` (invalid).
#[derive(Clone, Debug)]
struct SnapPointsState {
    irregular_keys: Vec<f32>,
    irregular_keys_valid: bool,
    regular_snap_point_key: f64,
    lower_margin_key: f64,
    upper_margin_key: f64,
    keys_horizontal: bool,
    notify_horizontal: bool,
    notify_vertical: bool,
    notified_horizontal: bool,
    notified_vertical: bool,
}

impl Default for SnapPointsState {
    fn default() -> Self {
        Self {
            irregular_keys: Vec::new(),
            irregular_keys_valid: false,
            regular_snap_point_key: -1.0,
            lower_margin_key: 0.0,
            upper_margin_key: 0.0,
            keys_horizontal: false,
            notify_horizontal: false,
            notify_vertical: false,
            notified_horizontal: false,
            notified_vertical: false,
        }
    }
}

/// StackPanel's class-specific state, kept in the Panel's type-erased `extra` slot.
#[derive(Default)]
struct StackPanelData {
    snap: SnapPointsState,
}

fn snap_state<R>(panel: &DependencyObject, f: impl FnOnce(&SnapPointsState) -> R) -> R {
    let mut f = Some(f);
    let result = panel_extra::<StackPanelData, _>(panel, |data| f.take().map(|f| f(&data.snap))).flatten();
    match result {
        Some(result) => result,
        None => f.take().map(|f| f(&SnapPointsState::default())).expect("snap state closure called"),
    }
}

fn snap_state_mut<R>(panel: &DependencyObject, f: impl FnOnce(&mut SnapPointsState) -> R) -> R {
    let mut f = Some(f);
    let mut call = |state: &mut SnapPointsState| -> Option<R> { f.take().map(|f| f(state)) };
    if let Some(result) = panel_extra_mut::<StackPanelData, _>(panel, |data| call(&mut data.snap)).flatten() {
        return result;
    }
    // A subclass vtable created without `create_stack_panel` (tests build counting panels on the
    // StackPanel base) has no extra slot yet: install it on first use.
    let installed = panel
        .class_data_mut::<PanelData, _>(|data| {
            if data.extra.is_none() {
                data.extra = Some(Box::new(StackPanelData::default()));
            }
            data.extra.as_ref().is_some_and(|extra| extra.is::<StackPanelData>())
        })
        .unwrap_or(false);
    if installed
        && let Some(result) = panel_extra_mut::<StackPanelData, _>(panel, |data| call(&mut data.snap)).flatten()
    {
        return result;
    }
    let mut default = SnapPointsState::default();
    f.take().map(|f| f(&mut default)).expect("snap state closure called")
}

pub(crate) static STACK_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STACKPANEL),
    base: Some(&PANEL_VTABLE),
    create: Some(create_stack_panel),
    // StackPanel inherits Panel's `Children` default, class-data release and child walk.
    default_value: Some(panel_default_value),
    on_property_changed: Some(stack_panel_property_changed),
    drain_class_data: Some(drain_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(stack_panel_measure),
    arrange_override: Some(stack_panel_arrange),
    ..ClassVTable::EMPTY
};

fn create_stack_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_panel_object(type_index, &STACK_PANEL_VTABLE);
    set_panel_extra(&object, StackPanelData::default());
    object
}

fn stack_panel_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = PANEL_VTABLE.find_property_changed() {
        base(object, change);
    }
    match change.property.0 {
        PROP_STACKPANEL_ORIENTATION | PROP_STACKPANEL_SPACING => UIElement::invalidate_measure(object),
        PROP_STACKPANEL_ARESCROLLSNAPPOINTSREGULAR => notify_snap_points_changes(object),
        _ => {}
    }
}

fn orientation(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_STACKPANEL_ORIENTATION)) {
        Value::Enum(value) => value,
        _ => ORIENTATION_VERTICAL,
    }
}

fn spacing(element: &DependencyObject) -> f32 {
    match element.get_value(PropertyIndex(PROP_STACKPANEL_SPACING)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

fn are_scroll_snap_points_regular(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_STACKPANEL_ARESCROLLSNAPPOINTSREGULAR)),
        Value::Bool(true)
    )
}

/// `CUIElement::IsVisible` (components/elements/UIElement.cpp:1657): Visibility == Visible.
fn is_visible(element: &DependencyObject) -> bool {
    !is_collapsed(element)
}

/// `CStackPanel::MeasureOverride` (StackPanel.cpp:24-88).
fn stack_panel_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let vertical = orientation(element) == ORIENTATION_VERTICAL;
    let combined = helper_get_combined_thickness(element);
    let child_constraint = if vertical {
        SizeF {
            width: available.width - combined.width,
            height: f32::INFINITY,
        }
    } else {
        SizeF {
            width: f32::INFINITY,
            height: available.height - combined.height,
        }
    };

    let mut stack = SizeF::default();
    let mut visible_children: u32 = 0;
    for child in children_of(element) {
        UIElement::measure(&child, child_constraint);
        let desired = UIElement::desired_size(&child);
        if vertical {
            stack.width = stack.width.max(desired.width);
            stack.height += desired.height;
        } else {
            stack.width += desired.width;
            stack.height = stack.height.max(desired.height);
        }
        if is_visible(&child) {
            visible_children += 1;
        }
    }

    stack.width += combined.width;
    stack.height += combined.height;
    if visible_children > 1 {
        let combined_spacing = spacing(element) * (visible_children - 1) as f32;
        if vertical {
            stack.height += combined_spacing;
        } else {
            stack.width += combined_spacing;
        }
    }
    stack
}

/// `CStackPanel::ArrangeOverride` (StackPanel.cpp:90-140).
fn stack_panel_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let vertical = orientation(element) == ORIENTATION_VERTICAL;
    let spacing = spacing(element);
    let mut arrange_rect = helper_get_inner_rect(
        element,
        SizeF {
            width: final_size.width,
            height: final_size.height,
        },
    );

    for child in children_of(element) {
        let desired = UIElement::desired_size(&child);
        if vertical {
            arrange_rect.height = desired.height;
            arrange_rect.width = arrange_rect.width.max(desired.width);
        } else {
            arrange_rect.width = desired.width;
            arrange_rect.height = arrange_rect.height.max(desired.height);
        }
        UIElement::arrange(&child, arrange_rect);
        if is_visible(&child) {
            if vertical {
                arrange_rect.y += arrange_rect.height + spacing;
            } else {
                arrange_rect.x += arrange_rect.width + spacing;
            }
        }
    }

    // `UIElement_NotifySnapPointsChanged` (`StackPanel.mux.cs:114-116`).
    sync_snap_points_notification_requirements(element);
    notify_snap_points_changes(element);

    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

// ---- IScrollSnapPointsInfo (StackPanel.mux.cs:121-751) ----

/// `GetCommonSnapPointKeys` (`StackPanel.mux.cs:434-454`): the panel's own leading and
/// trailing margins on the stacking axis.
fn margin_keys(panel: &DependencyObject, horizontal: bool) -> (f64, f64) {
    match panel.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(Thickness { left, top, right, bottom })) => {
            if horizontal {
                (f64::from(left), f64::from(right))
            } else {
                (f64::from(top), f64::from(bottom))
            }
        }
        _ => (0.0, 0.0),
    }
}

fn child_dimension(child: &DependencyObject, vertical: bool) -> f64 {
    let desired = UIElement::desired_size(child);
    f64::from(if vertical { desired.height } else { desired.width })
}

fn reset_snap_point_keys(state: &mut SnapPointsState) {
    state.irregular_keys.clear();
    state.irregular_keys_valid = false;
    state.regular_snap_point_key = -1.0;
    state.lower_margin_key = 0.0;
    state.upper_margin_key = 0.0;
}

/// `GetIrregularSnapPointKeys` (`StackPanel.mux.cs:340-386`): the per-child size keys used to
/// detect changes.
fn irregular_snap_point_keys(panel: &DependencyObject) -> (Vec<f32>, f64, f64) {
    let vertical = orientation(panel) == ORIENTATION_VERTICAL;
    let keys: Vec<f32> = children_of(panel)
        .iter()
        .map(|child| child_dimension(child, vertical) as f32)
        .collect();
    let (lower, upper) = margin_keys(panel, !vertical);
    (keys, lower, upper)
}

/// `GetRegularSnapPointKeys` (`StackPanel.mux.cs:395-425`): the first child's size key.
fn regular_snap_point_keys(panel: &DependencyObject) -> (f64, f64, f64) {
    let vertical = orientation(panel) == ORIENTATION_VERTICAL;
    let key = children_of(panel)
        .first()
        .map_or(0.0, |child| child_dimension(child, vertical));
    let (lower, upper) = margin_keys(panel, !vertical);
    (key, lower, upper)
}

/// `RefreshIrregularSnapPointKeys` (`StackPanel.mux.cs:641-668`).
fn refresh_irregular_snap_point_keys(panel: &DependencyObject) {
    let (keys, lower, upper) = irregular_snap_point_keys(panel);
    let horizontal = orientation(panel) == ORIENTATION_HORIZONTAL;
    snap_state_mut(panel, |state| {
        reset_snap_point_keys(state);
        state.irregular_keys = keys;
        state.irregular_keys_valid = true;
        state.lower_margin_key = lower;
        state.upper_margin_key = upper;
        state.keys_horizontal = horizontal;
    });
}

/// `RefreshRegularSnapPointKeys` (`StackPanel.mux.cs:675-695`).
fn refresh_regular_snap_point_keys(panel: &DependencyObject) {
    let (key, lower, upper) = regular_snap_point_keys(panel);
    let horizontal = orientation(panel) == ORIENTATION_HORIZONTAL;
    snap_state_mut(panel, |state| {
        reset_snap_point_keys(state);
        state.keys_horizontal = horizontal;
        state.regular_snap_point_key = key;
        state.lower_margin_key = lower;
        state.upper_margin_key = upper;
    });
}

/// `SetSnapPointsChangeNotificationsRequirement` (`StackPanel.mux.cs:715-751`). Uno adds and
/// removes handlers through `Add*SnapPointsChanged`/`Remove*SnapPointsChanged`; the port reads
/// the event list here, so a handler added or removed since the last arrange takes effect on
/// the next one.
fn sync_snap_points_notification_requirements(panel: &DependencyObject) {
    let horizontal_handlers = has_handler(
        panel,
        EventIndex(EVENT_ISCROLLSNAPPOINTSINFO_HORIZONTALSNAPPOINTSCHANGED),
    );
    let vertical_handlers = has_handler(
        panel,
        EventIndex(EVENT_ISCROLLSNAPPOINTSINFO_VERTICALSNAPPOINTSCHANGED),
    );
    let horizontal_orientation = orientation(panel) == ORIENTATION_HORIZONTAL;

    let refresh_horizontal = snap_state_mut(panel, |state| {
        let mut refresh = false;
        if state.notify_horizontal != horizontal_handlers {
            state.notify_horizontal = horizontal_handlers;
            if horizontal_handlers && horizontal_orientation {
                state.notified_horizontal = false;
                refresh = true;
            }
        }
        refresh
    });
    if refresh_horizontal {
        if are_scroll_snap_points_regular(panel) {
            refresh_regular_snap_point_keys(panel);
        } else {
            refresh_irregular_snap_point_keys(panel);
        }
    }

    let refresh_vertical = snap_state_mut(panel, |state| {
        let mut refresh = false;
        if state.notify_vertical != vertical_handlers {
            state.notify_vertical = vertical_handlers;
            if vertical_handlers && !horizontal_orientation {
                state.notified_vertical = false;
                refresh = true;
            }
        }
        refresh
    });
    if refresh_vertical {
        if are_scroll_snap_points_regular(panel) {
            refresh_regular_snap_point_keys(panel);
        } else {
            refresh_irregular_snap_point_keys(panel);
        }
    }
}

/// `NotifySnapPointsChanged` (`StackPanel.mux.cs:463-479`).
fn notify_snap_points_changed(panel: &DependencyObject, horizontal: bool) {
    let raise = snap_state_mut(panel, |state| {
        let due = if horizontal {
            state.notify_horizontal && !state.notified_horizontal
        } else {
            state.notify_vertical && !state.notified_vertical
        };
        if due {
            if horizontal {
                state.notified_horizontal = true;
            } else {
                state.notified_vertical = true;
            }
        }
        due
    });
    if raise {
        let event = if horizontal {
            EVENT_ISCROLLSNAPPOINTSINFO_HORIZONTALSNAPPOINTSCHANGED
        } else {
            EVENT_ISCROLLSNAPPOINTSINFO_VERTICALSNAPPOINTSCHANGED
        };
        let mut args = RoutedEventArgs::new();
        raise_direct_event(panel, EventIndex(event), &mut args);
    }
}

/// `NotifySnapPointsChanges(children)` (`StackPanel.mux.cs:497-626`).
fn notify_snap_points_changes(panel: &DependencyObject) {
    sync_snap_points_notification_requirements(panel);
    let horizontal_orientation = orientation(panel) == ORIENTATION_HORIZONTAL;
    let regular = are_scroll_snap_points_regular(panel);

    let (notify_h, notify_v) = snap_state(panel, |state| {
        let mut notify_h = false;
        let mut notify_v = false;
        let keys_present = state.regular_snap_point_key != -1.0 || state.irregular_keys_valid;

        if !horizontal_orientation {
            if keys_present && state.keys_horizontal && state.notify_horizontal {
                notify_h = true;
            }
        } else if keys_present && !state.keys_horizontal && state.notify_vertical {
            notify_v = true;
        }

        if (state.notify_horizontal
            && horizontal_orientation
            && state.keys_horizontal
            && !state.notified_horizontal)
            || (state.notify_vertical
                && !horizontal_orientation
                && !state.keys_horizontal
                && !state.notified_vertical)
        {
            if state.regular_snap_point_key != -1.0 {
                if regular {
                    let (key, lower, upper) = regular_snap_point_keys(panel);
                    if state.regular_snap_point_key != key
                        || state.lower_margin_key != lower
                        || state.upper_margin_key != upper
                    {
                        if state.keys_horizontal {
                            notify_h = true;
                        } else {
                            notify_v = true;
                        }
                    }
                } else if state.keys_horizontal {
                    notify_h = true;
                } else {
                    notify_v = true;
                }
            } else if state.irregular_keys_valid {
                if !regular {
                    let (keys, lower, upper) = irregular_snap_point_keys(panel);
                    if state.irregular_keys.len() != keys.len()
                        || state.lower_margin_key != lower
                        || state.upper_margin_key != upper
                    {
                        if state.keys_horizontal {
                            notify_h = true;
                        } else {
                            notify_v = true;
                        }
                    } else if state
                        .irregular_keys
                        .iter()
                        .zip(keys.iter())
                        .any(|(cached, current)| cached != current)
                    {
                        if state.keys_horizontal {
                            notify_h = true;
                        } else {
                            notify_v = true;
                        }
                    }
                } else if state.keys_horizontal {
                    notify_h = true;
                } else {
                    notify_v = true;
                }
            }
        }
        (notify_h, notify_v)
    });

    if notify_h {
        notify_snap_points_changed(panel, true);
    }
    if notify_v {
        notify_snap_points_changed(panel, false);
    }
}

/// `CStackPanel::GetIrregularSnapPoints` (`StackPanel.mux.cs:130-239`).
fn compute_irregular_snap_points(panel: &DependencyObject, horizontal: bool, near: bool, far: bool) -> Vec<f32> {
    let vertical = orientation(panel) == ORIENTATION_VERTICAL;
    if (vertical && horizontal) || (!vertical && !horizontal) {
        return Vec::new();
    }
    if are_scroll_snap_points_regular(panel) {
        return Vec::new();
    }

    let (lower, upper) = margin_keys(panel, horizontal);
    let children = children_of(panel);
    let count = children.len().min(MAX_IRREGULAR_SNAP_POINTS);
    let mut snap_points = Vec::with_capacity(count);
    let mut keys = Vec::with_capacity(count);
    let mut cumulated = 0.0f64;

    for (index, child) in children.iter().take(count).enumerate() {
        let mut snap_point;
        if near {
            snap_point = cumulated;
        } else {
            snap_point = 0.0;
        }
        let child_dim = child_dimension(&child, vertical);
        if !near && !far {
            snap_point = cumulated + child_dim / 2.0;
        }
        cumulated += child_dim;
        if far {
            snap_point = cumulated;
        }
        if !(near && index == 0) {
            snap_point += lower;
        }
        snap_points.push(snap_point as f32);
        keys.push(child_dim as f32);
    }

    snap_state_mut(panel, |state| {
        state.irregular_keys = keys;
        state.irregular_keys_valid = true;
        state.lower_margin_key = lower;
        state.upper_margin_key = upper;
        state.keys_horizontal = horizontal;
        if horizontal {
            state.notified_horizontal = false;
        } else {
            state.notified_vertical = false;
        }
    });
    snap_points
}

/// `CStackPanel::GetRegularSnapPoints` (`StackPanel.mux.cs:250-328`). Returns `(offset, interval)`.
fn compute_regular_snap_points(panel: &DependencyObject, horizontal: bool, near: bool, far: bool) -> (f32, f32) {
    let vertical = orientation(panel) == ORIENTATION_VERTICAL;
    if (vertical && horizontal) || (!vertical && !horizontal) {
        return (0.0, 0.0);
    }
    if !are_scroll_snap_points_regular(panel) {
        return (0.0, 0.0);
    }

    let (lower, upper) = margin_keys(panel, horizontal);
    let mut offset = 0.0f32;
    let mut interval = 0.0f32;
    let mut child_dim = 0.0f64;
    for child in children_of(panel) {
        child_dim = child_dimension(&child, vertical);
        if near {
            offset = lower as f32;
        } else if far {
            offset = upper as f32;
        } else {
            offset = child_dim as f32 / 2.0 + lower as f32;
        }
        interval = child_dim as f32;
        break;
    }

    snap_state_mut(panel, |state| {
        state.regular_snap_point_key = child_dim;
        state.lower_margin_key = lower;
        state.upper_margin_key = upper;
        state.keys_horizontal = horizontal;
        if horizontal {
            state.notified_horizontal = false;
        } else {
            state.notified_vertical = false;
        }
    });
    (offset, interval)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.StackPanel`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct StackPanel;

impl StackPanel {
    /// `IScrollSnapPointsInfo.HorizontalSnapPointsChanged`.
    pub const HORIZONTAL_SNAP_POINTS_CHANGED: EventIndex =
        EventIndex(EVENT_ISCROLLSNAPPOINTSINFO_HORIZONTALSNAPPOINTSCHANGED);
    /// `IScrollSnapPointsInfo.VerticalSnapPointsChanged`.
    pub const VERTICAL_SNAP_POINTS_CHANGED: EventIndex =
        EventIndex(EVENT_ISCROLLSNAPPOINTSINFO_VERTICALSNAPPOINTSCHANGED);

    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STACK_PANEL_VTABLE
    }

    /// Creates an empty StackPanel.
    pub fn create() -> Strong<DependencyObject> {
        create_stack_panel(TypeIndex(TYPE_STACKPANEL))
    }

    /// `IScrollSnapPointsInfo.GetIrregularSnapPoints` (`StackPanel.mux.partial.cs`): the child
    /// edge snap points along `orientation` (`Vertical` 0, `Horizontal` 1) for `alignment`
    /// (`Near` 0, `Center` 1, `Far` 2). Empty when the orientation does not match the panel's,
    /// when the panel's snap points are regular, or when it has no children.
    pub fn get_irregular_snap_points(panel: &DependencyObject, orientation: i64, alignment: i64) -> Vec<f32> {
        compute_irregular_snap_points(
            panel,
            orientation == ORIENTATION_HORIZONTAL,
            alignment == SNAP_ALIGNMENT_NEAR,
            alignment == SNAP_ALIGNMENT_FAR,
        )
    }

    /// `IScrollSnapPointsInfo.GetRegularSnapPoints`: returns `(offset, interval)`; both 0 when
    /// the orientation does not match or the snap points are not regular.
    pub fn get_regular_snap_points(
        panel: &DependencyObject,
        orientation: i64,
        alignment: i64,
    ) -> (f32, f32) {
        compute_regular_snap_points(
            panel,
            orientation == ORIENTATION_HORIZONTAL,
            alignment == SNAP_ALIGNMENT_NEAR,
            alignment == SNAP_ALIGNMENT_FAR,
        )
    }

    /// `IScrollSnapPointsInfo.AreHorizontalSnapPointsRegular`.
    pub fn are_horizontal_snap_points_regular(panel: &DependencyObject) -> bool {
        orientation(panel) == ORIENTATION_HORIZONTAL && are_scroll_snap_points_regular(panel)
    }

    /// `IScrollSnapPointsInfo.AreVerticalSnapPointsRegular`.
    pub fn are_vertical_snap_points_regular(panel: &DependencyObject) -> bool {
        orientation(panel) == ORIENTATION_VERTICAL && are_scroll_snap_points_regular(panel)
    }

    /// `AreScrollSnapPointsRegular` (DP).
    pub fn set_are_scroll_snap_points_regular(panel: &DependencyObject, value: bool) -> Result<(), uno_props::PropertyError> {
        panel.set_value(PropertyIndex(PROP_STACKPANEL_ARESCROLLSNAPPOINTSREGULAR), Value::Bool(value))
    }
}

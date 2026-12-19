//! `Microsoft.UI.Xaml.Controls.ProgressBar`: the determinate/indeterminate linear progress
//! indicator over `RangeBase` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressBar/ProgressBar.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ProgressBar/ProgressBar.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.ProgressBar
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressBar.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressBar.uno.cs
//!
//! - The constructor (:11-28) listens to its own `SizeChanged` and stores a fresh
//!   `ProgressBarTemplateSettings` in the read-only `TemplateSettings`. Its
//!   `RegisterPropertyChangedCallback`s on `Value`/`Minimum`/`Maximum`/`Padding` and `Visibility`
//!   run here from the class property-changed hook, after `RangeBase`'s.
//! - `OnApplyTemplate` (:36-49) resolves `LayoutRoot` (Grid) and the three indicator
//!   Rectangles by their literal names, typed like `GetTemplateChildT` (a part of another type
//!   is treated as missing), then `UpdateStates`.
//! - `OnIsIndeterminatePropertyChanged`/`OnShowPausedPropertyChanged`/
//!   `OnShowErrorPropertyChanged` (:63-85) and `OnSizeChanged` (:51-55).
//! - `UpdateStates` (:87-121): `Indeterminate`/`IndeterminateError`/`IndeterminatePaused` while
//!   indeterminate and visible, else `Determinate`/`Error`/`Paused`.
//! - `SetProgressBarIndicatorWidth` (:128-202): the determinate indicator is
//!   `(Value - Minimum) / (Maximum - Minimum)` of the track inside `Padding` and the
//!   layout-rounded horizontal `BorderThickness`, with `IndicatorLengthDelta` the negated width
//!   change; a range narrower than `DBL_EPSILON` gives a zero-width indicator, never a division by
//!   zero. Indeterminate sizes the two indicators to 40%/60% (100% for the second while paused
//!   or in error). The transient `Updating`/`UpdatingError` state brackets the change.
//! - `UpdateWidthBasedTemplateSettings` (:204-266).
//! - `OnCreateAutomationPeer` (:30-33) returns a `ProgressBarAutomationPeer`
//!   (`progress_bar_automation_peer.rs`).
//!
//! `Minimum`/`Maximum`/`Value` validation and clamping are `RangeBase`'s (NaN and infinities are
//! rejected before they are stored, `scrolling/range_base.rs`).

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTROL_BORDERTHICKNESS, PROP_CONTROL_PADDING, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT,
    PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PROGRESSBAR_ISINDETERMINATE,
    PROP_PROGRESSBAR_SHOWERROR, PROP_PROGRESSBAR_SHOWPAUSED, PROP_PROGRESSBAR_TEMPLATESETTINGS, PROP_RANGEBASE_MAXIMUM,
    PROP_RANGEBASE_MINIMUM, PROP_RANGEBASE_VALUE, PROP_UIELEMENT_USELAYOUTROUNDING, PROP_UIELEMENT_VISIBILITY,
    TYPE_GRID, TYPE_PROGRESSBAR, TYPE_RECTANGLE,
};
use uno_props::diagnostics::{DiagnosticKind, record};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, StructValue, Value};
use uno_types::{Rect, Thickness};

use crate::control::{CONTROL_VTABLE, Control, control_drain_class_data};
use crate::event_manager::add_handler_record;
use crate::framework_element::FrameworkElement;
use crate::range::progress_bar_template_settings::{self as settings, ProgressBarTemplateSettings};
use crate::rectangle_geometry::RectangleGeometry;
use crate::scrolling::RangeBase;
use crate::scrolling::range_base::with_subclass_data;
use crate::visual_state_manager::VisualStateManager;

static PROGRESS_BAR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PROGRESSBAR),
    base: Some(RangeBase::class_vtable()),
    create: Some(create_progress_bar),
    on_property_changed: Some(progress_bar_property_changed),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(progress_bar_on_apply_template),
    on_create_automation_peer: Some(super::progress_bar_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `Visibility.Visible`.
const VISIBLE: i64 = 0;

/// The template parts (`m_layoutRoot`, `m_*ProgressBarIndicator*`), held weakly.
#[derive(Default)]
struct ProgressBarData {
    layout_root: Option<Weak<DependencyObject>>,
    determinate_indicator: Option<Weak<DependencyObject>>,
    indeterminate_indicator: Option<Weak<DependencyObject>>,
    indeterminate_indicator2: Option<Weak<DependencyObject>>,
}

fn create_progress_bar(type_index: TypeIndex) -> Strong<DependencyObject> {
    let bar = RangeBase::create_with_subclass_data(
        type_index,
        &PROGRESS_BAR_VTABLE,
        Some(Box::new(ProgressBarData::default())),
    );
    add_handler_record(&bar, FrameworkElement::SIZE_CHANGED, on_size_changed, std::ptr::null_mut(), None, false);
    // `SetValue(s_TemplateSettingsProperty, ...)`: read-only for app code.
    let _ = bar.set_value_internal(
        PropertyIndex(PROP_PROGRESSBAR_TEMPLATESETTINGS),
        Value::Object(ProgressBarTemplateSettings::create()),
    );
    bar
}

fn part(bar: &DependencyObject, pick: fn(&ProgressBarData) -> &Option<Weak<DependencyObject>>) -> Option<Strong<DependencyObject>> {
    with_subclass_data::<ProgressBarData, _>(bar, |data| pick(data).as_ref().and_then(Weak::upgrade)).flatten()
}

fn get_bool(object: &DependencyObject, property: u32) -> bool {
    matches!(object.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn thickness(object: &DependencyObject, property: u32) -> Thickness {
    match object.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        _ => Thickness::default(),
    }
}

fn set_width(element: &DependencyObject, width: f64) {
    // A finite, non-negative width: the set cannot fail validation.
    let _ = element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width));
}

fn template_settings(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match bar.get_value(PropertyIndex(PROP_PROGRESSBAR_TEMPLATESETTINGS)) {
        Value::Object(settings) => Some(settings),
        _ => None,
    }
}

/// `GetTemplateChildT<T>`: the named part when it is a `T`.
fn typed_part(control: &DependencyObject, name: &str, expected: u32) -> Option<Weak<DependencyObject>> {
    let found = Control::get_template_child(control, name)?;
    if is_assignable_from(TypeIndex(expected), found.type_index()) {
        Some(found.downgrade())
    } else {
        record(DiagnosticKind::TemplatePartMissing, control, None, name, "the template part has the wrong type");
        None
    }
}

/// `OnApplyTemplate` (ProgressBar.cpp:36-49).
fn progress_bar_on_apply_template(bar: &Strong<DependencyObject>) {
    let parts = ProgressBarData {
        layout_root: typed_part(bar, "LayoutRoot", TYPE_GRID),
        determinate_indicator: typed_part(bar, "DeterminateProgressBarIndicator", TYPE_RECTANGLE),
        indeterminate_indicator: typed_part(bar, "IndeterminateProgressBarIndicator", TYPE_RECTANGLE),
        indeterminate_indicator2: typed_part(bar, "IndeterminateProgressBarIndicator2", TYPE_RECTANGLE),
    };
    with_subclass_data::<ProgressBarData, _>(bar, |data| *data = parts);
    update_states(bar);
}

/// The registered callbacks (:21-25) and the IDL property-changed callbacks (:63-85).
fn progress_bar_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = RangeBase::class_vtable().find_property_changed() {
        base(object, change);
    }
    match change.property.0 {
        PROP_RANGEBASE_VALUE | PROP_RANGEBASE_MINIMUM | PROP_RANGEBASE_MAXIMUM | PROP_CONTROL_PADDING => {
            set_progress_bar_indicator_width(object);
        }
        PROP_UIELEMENT_VISIBILITY => update_states(object),
        PROP_PROGRESSBAR_ISINDETERMINATE | PROP_PROGRESSBAR_SHOWERROR | PROP_PROGRESSBAR_SHOWPAUSED => {
            set_progress_bar_indicator_width(object);
            update_states(object);
        }
        _ => {}
    }
}

/// `OnSizeChanged` (:51-55).
extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    set_progress_bar_indicator_width(sender);
    update_width_based_template_settings(sender);
}

/// `UpdateStates` (:87-121).
fn update_states(bar: &DependencyObject) {
    let Some(bar) = Weak::from_ref(bar).upgrade() else { return };
    let (error, paused) = (ProgressBar::show_error(&bar), ProgressBar::show_paused(&bar));
    let visible = matches!(bar.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(VISIBLE));
    if ProgressBar::is_indeterminate(&bar) && visible {
        let state = if error {
            "IndeterminateError"
        } else if paused {
            "IndeterminatePaused"
        } else {
            "Indeterminate"
        };
        VisualStateManager::go_to_state(&bar, state, true);
        update_width_based_template_settings(&bar);
    } else {
        let state = if error {
            "Error"
        } else if paused {
            "Paused"
        } else {
            "Determinate"
        };
        VisualStateManager::go_to_state(&bar, state, true);
    }
}

/// `LayoutRound` (:123-126): C `round` (half away from zero).
fn layout_round(value: f64, scale: f64) -> f64 {
    (value * scale).round() / scale
}

/// `SetProgressBarIndicatorWidth` (:128-202).
fn set_progress_bar_indicator_width(bar: &DependencyObject) {
    let Some(bar) = Weak::from_ref(bar).upgrade() else { return };
    let (Some(layout_root), Some(determinate)) =
        (part(&bar, |p| &p.layout_root), part(&bar, |p| &p.determinate_indicator))
    else {
        return;
    };
    let progress_bar_width = get_f64(&layout_root, PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
    let prev_indicator_width = get_f64(&determinate, PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
    let (maximum, minimum) = (RangeBase::maximum(&bar), RangeBase::minimum(&bar));
    let padding = thickness(&bar, PROP_CONTROL_PADDING);
    let border = thickness(&bar, PROP_CONTROL_BORDERTHICKNESS);

    // Round the border width, if necessary; Left and Right are rounded individually.
    let scale = f64::from(crate::content_root::rasterization_scale_for(&layout_root));
    let rounded_border_width = if !matches!(layout_root.get_value(PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING)), Value::Bool(false)) {
        layout_round(border.left, scale) + layout_round(border.right, scale)
    } else {
        border.left + border.right
    };
    let padding_and_border_width = (padding.left + padding.right) + rounded_border_width;
    let max_indicator_width = (progress_bar_width - padding_and_border_width).max(0.0);

    // The "Updating" state in between triggers the RepositionThemeAnimation transition.
    let error = ProgressBar::show_error(&bar);
    VisualStateManager::go_to_state(&bar, if error { "UpdatingError" } else { "Updating" }, true);

    if ProgressBar::is_indeterminate(&bar) {
        set_width(&determinate, 0.0);
        if let Some(indicator) = part(&bar, |p| &p.indeterminate_indicator) {
            set_width(&indicator, max_indicator_width * 0.4);
        }
        if let Some(indicator2) = part(&bar, |p| &p.indeterminate_indicator2) {
            let factor = if ProgressBar::show_paused(&bar) || error { 1.0 } else { 0.6 };
            set_width(&indicator2, max_indicator_width * factor);
        }
    } else if (maximum - minimum).abs() > f64::EPSILON {
        let increment = max_indicator_width / (maximum - minimum);
        let indicator_width = increment * (RangeBase::value(&bar) - minimum);
        let width_delta = indicator_width - prev_indicator_width;
        if let Some(settings) = template_settings(&bar) {
            ProgressBarTemplateSettings::set(&settings, settings::INDICATOR_LENGTH_DELTA, Value::F64(-width_delta));
        }
        set_width(&determinate, indicator_width);
    } else {
        set_width(&determinate, 0.0);
    }

    update_states(&bar);
}

/// `UpdateWidthBasedTemplateSettings` (:204-266).
fn update_width_based_template_settings(bar: &DependencyObject) {
    let Some(template_settings) = template_settings(bar) else { return };
    let (width, height) = match part(bar, |p| &p.layout_root) {
        Some(root) => (
            get_f64(&root, PROP_FRAMEWORKELEMENT_ACTUALWIDTH) as f32,
            get_f64(&root, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT) as f32,
        ),
        None => (0.0, 0.0),
    };
    let set = |property: u32, value: f64| ProgressBarTemplateSettings::set(&template_settings, property, Value::F64(value));

    let indicator_width = f64::from(width) * 0.4;
    let indicator_width2 = f64::from(width) * 0.6;
    set(settings::CONTAINER_ANIMATION_START_POSITION, -indicator_width);
    set(settings::CONTAINER_ANIMATION_END_POSITION, indicator_width * 3.0);
    set(settings::CONTAINER2_ANIMATION_START_POSITION, indicator_width2 * -1.5);
    set(settings::CONTAINER2_ANIMATION_END_POSITION, indicator_width2 * 1.66);
    set(settings::CONTAINER_ANIMATION_MID_POSITION, 0.0);

    let padding = thickness(bar, PROP_CONTROL_PADDING);
    let clip = RectangleGeometry::create();
    // WinUI builds the Rect from floats. A write the geometry rejects leaves it empty.
    let _ =RectangleGeometry::set_rect(
        &clip,
        Rect {
            x: f64::from(padding.left as f32),
            y: f64::from(padding.top as f32),
            width: f64::from(width - (padding.right + padding.left) as f32),
            height: f64::from(height - (padding.bottom + padding.top) as f32),
        },
    );
    ProgressBarTemplateSettings::set(&template_settings, ProgressBarTemplateSettings::CLIP_RECT, Value::Object(clip));

    // TemplateSetting properties from WUXC for backwards compatibility.
    let width = f64::from(width);
    set(settings::ELLIPSE_ANIMATION_END_POSITION, (1.0 / 3.0) * width);
    set(settings::ELLIPSE_ANIMATION_WELL_POSITION, (2.0 / 3.0) * width);
    let (diameter, offset) = if width <= 180.0 {
        (4.0, 4.0)
    } else if width <= 280.0 {
        (5.0, 7.0)
    } else {
        (6.0, 9.0)
    };
    set(settings::ELLIPSE_DIAMETER, diameter);
    set(settings::ELLIPSE_OFFSET, offset);
}

/// `Microsoft.UI.Xaml.Controls.ProgressBar`.
pub struct ProgressBar;

impl ProgressBar {
    /// The class vtable (`TYPE_PROGRESSBAR`, base `RangeBase`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &PROGRESS_BAR_VTABLE
    }

    /// `ProgressBar()`.
    pub fn create() -> Strong<DependencyObject> {
        create_progress_bar(TypeIndex(TYPE_PROGRESSBAR))
    }

    /// `IsIndeterminate`.
    pub fn is_indeterminate(bar: &DependencyObject) -> bool {
        get_bool(bar, PROP_PROGRESSBAR_ISINDETERMINATE)
    }

    /// `put_IsIndeterminate`.
    pub fn set_is_indeterminate(bar: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_PROGRESSBAR_ISINDETERMINATE), Value::Bool(value))
    }

    /// `ShowError`.
    pub fn show_error(bar: &DependencyObject) -> bool {
        get_bool(bar, PROP_PROGRESSBAR_SHOWERROR)
    }

    /// `put_ShowError`.
    pub fn set_show_error(bar: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_PROGRESSBAR_SHOWERROR), Value::Bool(value))
    }

    /// `ShowPaused`.
    pub fn show_paused(bar: &DependencyObject) -> bool {
        get_bool(bar, PROP_PROGRESSBAR_SHOWPAUSED)
    }

    /// `put_ShowPaused`.
    pub fn set_show_paused(bar: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        bar.set_value(PropertyIndex(PROP_PROGRESSBAR_SHOWPAUSED), Value::Bool(value))
    }

    /// `TemplateSettings` (a `ProgressBarTemplateSettings`).
    pub fn template_settings(bar: &DependencyObject) -> Option<Strong<DependencyObject>> {
        template_settings(bar)
    }
}

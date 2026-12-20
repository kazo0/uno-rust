//! `AppBarButtonHelpers`: the behaviour `AppBarButton` and `AppBarToggleButton` share although
//! they are unrelated in the class hierarchy (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBarButtonHelpers.h
//!
//! The C++ helpers are templates over the two button types; here one [`AppBarButtonData`] (the
//! shared `m_*` members of `AppBarButton_Partial.h` / `AppBarToggleButton_Partial.h`) lives in
//! the `ButtonBase` subclass slot of both, and [`LabeledProps`] picks each type's property
//! indices (the `Get*DependencyProperty<T>` specialisations). Ported: `OnBeforeApplyTemplate` /
//! `OnApplyTemplate` (the `KeyboardAcceleratorTextLabel` part, then `UpdateInternalStyles` and
//! `UpdateVisualState`), `CloseSubMenusOnPointerEntered` is not carried (the cascading sub-menu
//! helper is not ported, see the deviation record), `OnPropertyChanged` (IsCompact,
//! UseOverflowStyle, LabelPosition and the tool-tip ownership flag), `ChangeCommonVisualStates`,
//! `UpdateTemplateSettings`, `UpdateToolTip`, `GetKeyboardAcceleratorTextDesiredSize` and
//! `IsKeyboardFocusable`. `OnCommandChanged`'s `XamlUICommand` bindings arrive with
//! `XamlUICommand` (the 08-02 `ButtonBase` note).
//!
//! `UpdateInternalStyles` (AppBarButton_Partial.cpp:460-503) runs the `LabelOnRight` width
//! storyboard (`CreateStoryboardForWidthAdjustmentsForLabelOnRightStyle` /
//! `Start`/`StopAnimationForWidthAdjustments`, :509-575, and the AppBarToggleButton copies) and
//! the tool tip. The keyboard is assumed present (`DXamlCore::GetIsKeyboardPresent`), as for the
//! 08-11 menu items.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_APPBARBUTTON_ICON, PROP_APPBARBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE, PROP_APPBARBUTTON_LABEL,
    PROP_APPBARBUTTON_LABELPOSITION, PROP_APPBARBUTTON_TEMPLATESETTINGS, PROP_APPBARTOGGLEBUTTON_ICON,
    PROP_APPBARTOGGLEBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE, PROP_APPBARTOGGLEBUTTON_LABEL,
    PROP_APPBARTOGGLEBUTTON_LABELPOSITION, PROP_APPBARTOGGLEBUTTON_TEMPLATESETTINGS, PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_WIDTH, PROP_OBJECTKEYFRAME_KEYTIME, PROP_OBJECTKEYFRAME_VALUE,
    PROP_TOOLTIPSERVICE_TOOLTIP, PROP_UIELEMENT_VISIBILITY, TYPE_APPBARTOGGLEBUTTON,
};
use uno_props::events::HandlerToken;
use uno_anim::{ClockState, DiscreteObjectKeyFrame, ObjectAnimationUsingKeyFrames, Storyboard, key_frame_collection};
use uno_props::{DependencyObject, LocalValue, PropertyChange, StructValue, Value};
use uno_types::{KeyTime, SizeF};

use super::app_bar_button_template_settings::{AppBarButtonTemplateSettings, AppBarToggleButtonTemplateSettings};
use crate::button::{update_visual_state, with_sub_data};
use crate::control::Control;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `CommandBarDefaultLabelPosition` values.
pub(crate) const DEFAULT_LABEL_POSITION_BOTTOM: i64 = 0;
pub(crate) const DEFAULT_LABEL_POSITION_RIGHT: i64 = 1;
pub(crate) const DEFAULT_LABEL_POSITION_COLLAPSED: i64 = 2;
/// `CommandBarLabelPosition.Collapsed`.
const LABEL_POSITION_COLLAPSED: i64 = 1;

/// `DirectUI::InputDeviceType` values the input-mode states read.
pub(crate) const INPUT_DEVICE_NONE: i64 = 0;
pub(crate) const INPUT_DEVICE_TOUCH: i64 = 2;
pub(crate) const INPUT_DEVICE_GAMEPAD_OR_REMOTE: i64 = 4;

/// The shared `AppBarButton` / `AppBarToggleButton` members.
pub(crate) struct AppBarButtonData {
    /// `ICommandBarElement.IsCompact` (`AppBarButton_IsCompact`).
    pub(crate) is_compact: bool,
    /// `ICommandBarOverflowElement.UseOverflowStyle`.
    pub(crate) use_overflow_style: bool,
    /// `ICommandBarElement.DynamicOverflowOrder`.
    pub(crate) dynamic_overflow_order: i32,
    /// `m_isWithIcons`.
    pub(crate) is_with_icons: bool,
    /// `m_isWithToggleButtons` (AppBarButton only).
    pub(crate) is_with_toggle_buttons: bool,
    /// `m_isWithKeyboardAcceleratorText`.
    pub(crate) is_with_keyboard_accelerator_text: bool,
    /// `m_defaultLabelPosition` (a `CommandBarDefaultLabelPosition`).
    pub(crate) default_label_position: i64,
    /// `m_inputDeviceTypeUsedToOpenOverflow`.
    pub(crate) input_device_type_used_to_open_overflow: i64,
    /// `m_isTemplateApplied`.
    pub(crate) is_template_applied: bool,
    /// `m_ownsToolTip`.
    pub(crate) owns_tool_tip: bool,
    /// `m_isFlyoutClosing` (AppBarButton only).
    pub(crate) is_flyout_closing: bool,
    /// `m_maxKeyboardAcceleratorTextWidth`.
    pub(crate) max_keyboard_accelerator_text_width: f64,
    /// `m_tpKeyboardAcceleratorTextLabel`, held weakly (it lives in the button's template).
    pub(crate) keyboard_accelerator_text_label: Option<Weak<DependencyObject>>,
    /// Set while `UpdateToolTip` writes `ToolTipService.ToolTip` itself.
    pub(crate) setting_own_tool_tip: bool,
    /// `m_flyoutOpenedHandler` / `m_flyoutClosedHandler` (AppBarButton only): the flyout and
    /// its two handler tokens.
    pub(crate) flyout_handlers: Option<(Weak<DependencyObject>, HandlerToken, HandlerToken)>,
    /// `m_widthAdjustmentsForLabelOnRightStyleStoryboard` (targets the button weakly).
    pub(crate) width_adjustments_storyboard: Option<Strong<DependencyObject>>,
}

impl Default for AppBarButtonData {
    fn default() -> Self {
        AppBarButtonData {
            is_compact: false,
            use_overflow_style: false,
            dynamic_overflow_order: 0,
            is_with_icons: false,
            is_with_toggle_buttons: false,
            is_with_keyboard_accelerator_text: false,
            default_label_position: DEFAULT_LABEL_POSITION_BOTTOM,
            input_device_type_used_to_open_overflow: INPUT_DEVICE_NONE,
            is_template_applied: false,
            owns_tool_tip: true,
            is_flyout_closing: false,
            max_keyboard_accelerator_text_width: 0.0,
            keyboard_accelerator_text_label: None,
            setting_own_tool_tip: false,
            flyout_handlers: None,
            width_adjustments_storyboard: None,
        }
    }
}

/// Runs `f` on the shared state; no callout may run inside `f` (ADR 0003).
pub(crate) fn with_data<R>(button: &DependencyObject, f: impl FnOnce(&mut AppBarButtonData) -> R) -> Option<R> {
    with_sub_data::<AppBarButtonData, R>(button, f)
}

/// Each type's property indices (`Get*DependencyProperty<T>`).
pub(crate) struct LabeledProps {
    pub(crate) icon: u32,
    pub(crate) label: u32,
    pub(crate) keyboard_accelerator_text: u32,
    pub(crate) label_position: u32,
    pub(crate) template_settings: u32,
}

const BUTTON_PROPS: LabeledProps = LabeledProps {
    icon: PROP_APPBARBUTTON_ICON,
    label: PROP_APPBARBUTTON_LABEL,
    keyboard_accelerator_text: PROP_APPBARBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE,
    label_position: PROP_APPBARBUTTON_LABELPOSITION,
    template_settings: PROP_APPBARBUTTON_TEMPLATESETTINGS,
};

const TOGGLE_BUTTON_PROPS: LabeledProps = LabeledProps {
    icon: PROP_APPBARTOGGLEBUTTON_ICON,
    label: PROP_APPBARTOGGLEBUTTON_LABEL,
    keyboard_accelerator_text: PROP_APPBARTOGGLEBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE,
    label_position: PROP_APPBARTOGGLEBUTTON_LABELPOSITION,
    template_settings: PROP_APPBARTOGGLEBUTTON_TEMPLATESETTINGS,
};

fn is_toggle(button: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_APPBARTOGGLEBUTTON), button.type_index())
}

pub(crate) fn props(button: &DependencyObject) -> &'static LabeledProps {
    if is_toggle(button) { &TOGGLE_BUTTON_PROPS } else { &BUTTON_PROPS }
}

fn string_value(button: &DependencyObject, property: u32) -> Option<String> {
    match button.get_value(PropertyIndex(property)) {
        Value::Str(text) => Some(text.to_string()),
        _ => None,
    }
}

/// `get_Label` (null when unset).
pub(crate) fn label(button: &DependencyObject) -> Option<String> {
    string_value(button, props(button).label)
}

/// `GetKeyboardAcceleratorText` (AppBarButtonHelpers.h:379-400): the app's override. Building
/// the text from `KeyboardAccelerators` (`KeyboardAccelerator::GetStringRepresentationForUIElement`)
/// is not ported, as for `MenuFlyoutItem` (08-11).
pub(crate) fn keyboard_accelerator_text(button: &DependencyObject) -> Option<String> {
    string_value(button, props(button).keyboard_accelerator_text)
}

/// Whether `Icon` is set.
pub(crate) fn has_icon(button: &DependencyObject) -> bool {
    matches!(button.get_value(PropertyIndex(props(button).icon)), Value::Object(_))
}

/// `GetEffectiveLabelPosition` (AppBarButton_Partial.cpp:448-458).
pub(crate) fn effective_label_position(button: &DependencyObject) -> i64 {
    let collapsed = matches!(
        button.get_value(PropertyIndex(props(button).label_position)),
        Value::Enum(LABEL_POSITION_COLLAPSED)
    );
    if collapsed {
        DEFAULT_LABEL_POSITION_COLLAPSED
    } else {
        with_data(button, |data| data.default_label_position).unwrap_or(DEFAULT_LABEL_POSITION_BOTTOM)
    }
}

/// `GetHasLabelAtPosition` (AppBarButton_Partial.cpp:428-446).
pub(crate) fn has_label_at_position(button: &DependencyObject, position: i64) -> bool {
    effective_label_position(button) == position && label(button).is_some()
}

/// `put_IsCompact` -> `OnPropertyChanged` (AppBarButtonHelpers.h:108-115).
pub(crate) fn set_is_compact(button: &Strong<DependencyObject>, value: bool) {
    let changed = with_data(button, |data| std::mem::replace(&mut data.is_compact, value) != value).unwrap_or(false);
    if changed {
        update_internal_styles(button);
        update_visual_state(button, true);
    }
}

/// `put_UseOverflowStyle` -> `OnPropertyChanged` (AppBarButtonHelpers.h:108-115).
pub(crate) fn set_use_overflow_style(button: &Strong<DependencyObject>, value: bool) {
    let changed =
        with_data(button, |data| std::mem::replace(&mut data.use_overflow_style, value) != value).unwrap_or(false);
    if changed {
        update_internal_styles(button);
        update_visual_state(button, true);
    }
}

/// `SetDefaultLabelPositionImpl` (AppBarButton_Partial.cpp:103-113).
pub(crate) fn set_default_label_position(button: &Strong<DependencyObject>, position: i64) {
    let changed = with_data(button, |data| std::mem::replace(&mut data.default_label_position, position) != position)
        .unwrap_or(false);
    if changed {
        update_internal_styles(button);
        update_visual_state(button, true);
    }
}

/// `SetInputMode`: the input device the overflow was opened with.
pub(crate) fn set_input_mode(button: &Strong<DependencyObject>, input_device_type: i64) {
    let changed = with_data(button, |data| {
        std::mem::replace(&mut data.input_device_type_used_to_open_overflow, input_device_type) != input_device_type
    })
    .unwrap_or(false);
    if changed {
        update_visual_state(button, false);
    }
}

/// `OnBeforeApplyTemplate` (AppBarButtonHelpers.h:66-75).
pub(crate) fn on_before_apply_template(button: &DependencyObject) {
    if with_data(button, |data| data.is_template_applied).unwrap_or(false) {
        stop_animation_for_width_adjustments(button);
        with_data(button, |data| data.is_template_applied = false);
    }
}

/// `OnApplyTemplate` (AppBarButtonHelpers.h:77-90).
pub(crate) fn on_apply_template(button: &Strong<DependencyObject>) {
    let label = Control::get_template_child(button, "KeyboardAcceleratorTextLabel");
    with_data(button, |data| {
        data.keyboard_accelerator_text_label = label.as_ref().map(Strong::downgrade);
        data.is_template_applied = true;
    });
    update_internal_styles(button);
    update_visual_state(button, false);
}

/// `OnPropertyChanged` (AppBarButtonHelpers.h:106-136), for the DP-backed members.
pub(crate) fn on_property_changed(button: &Strong<DependencyObject>, change: &PropertyChange) {
    let property = change.property.0;
    if property == props(button).label_position {
        update_internal_styles(button);
        update_visual_state(button, true);
    }
    if property == props(button).keyboard_accelerator_text || property == props(button).label {
        // The tool tip text is built from both (`UpdateToolTip`).
        update_internal_styles(button);
    }
    if property == PROP_TOOLTIPSERVICE_TOOLTIP {
        let owns = with_data(button, |data| data.setting_own_tool_tip).unwrap_or(false)
            || matches!(change.new_value, Value::Null);
        with_data(button, |data| data.owns_tool_tip = owns);
    }
    if property == PROP_UIELEMENT_VISIBILITY {
        // `OnVisibilityChanged` -> `CommandBar::OnCommandBarElementVisibilityChanged`.
        super::command_bar::on_command_bar_element_visibility_changed(button);
    }
}

/// `UpdateInternalStyles` (AppBarButton_Partial.cpp:460-503): with the label on the right (and
/// not in the overflow), a storyboard sets `Width` to `NaN` over the style's fixed width, unless
/// the app set `Width` itself; otherwise the storyboard stops and the previous width returns.
/// Then the tool tip.
pub(crate) fn update_internal_styles(button: &Strong<DependencyObject>) {
    let Some((applied, overflow)) = with_data(button, |data| (data.is_template_applied, data.use_overflow_style)) else {
        return;
    };
    if !applied {
        return;
    }
    let label_on_right = effective_label_position(button) == DEFAULT_LABEL_POSITION_RIGHT && !overflow;
    let storyboard = with_data(button, |data| data.width_adjustments_storyboard.clone()).flatten();
    // `HasLocalOrModifierValue(Width)`: a local value, or an animation that is not ours.
    let width = PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH);
    let ours_running = storyboard.as_ref().is_some_and(|storyboard| is_active(storyboard));
    let width_overridden = matches!(button.read_local_value(width), LocalValue::Value(_))
        || (button.is_animated(width) && !ours_running);
    if label_on_right && !width_overridden {
        let storyboard = match storyboard {
            Some(storyboard) => storyboard,
            None => {
                let storyboard = create_storyboard_for_width_adjustments(button);
                with_data(button, |data| data.width_adjustments_storyboard = Some(storyboard.clone()));
                storyboard
            }
        };
        // `StartAnimationForWidthAdjustments` (:548-557).
        stop_animation_for_width_adjustments(button);
        let _ = Storyboard::begin(&storyboard);
        let _ = Storyboard::skip_to_fill(&storyboard);
    } else if !label_on_right && storyboard.is_some() {
        stop_animation_for_width_adjustments(button);
    }
    update_tool_tip(button);
}

fn is_active(storyboard: &DependencyObject) -> bool {
    matches!(Storyboard::get_current_state(storyboard), ClockState::Active | ClockState::Filling)
}

/// `CreateStoryboardForWidthAdjustmentsForLabelOnRightStyle` (:509-546): one zero-time discrete
/// object key frame writing `NaN` to the button's `Width`.
fn create_storyboard_for_width_adjustments(button: &DependencyObject) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    let animation = ObjectAnimationUsingKeyFrames::create();
    let _ = Storyboard::set_target(&animation, button);
    Storyboard::set_target_property_index(&animation, PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH));
    if let Some(frames) = ObjectAnimationUsingKeyFrames::key_frames(&animation) {
        let frame = DiscreteObjectKeyFrame::create();
        let _ = frame.set_value(
            PropertyIndex(PROP_OBJECTKEYFRAME_KEYTIME),
            Value::Struct(StructValue::KeyTime(KeyTime { time_span_ticks: 0 })),
        );
        let _ = frame.set_value(PropertyIndex(PROP_OBJECTKEYFRAME_VALUE), Value::F64(f64::NAN));
        let _ = key_frame_collection::add(&frames, &frame);
    }
    let _ = Storyboard::add_child(&storyboard, &animation);
    storyboard
}

/// `StopAnimationForWidthAdjustments` (:559-575).
fn stop_animation_for_width_adjustments(button: &DependencyObject) {
    let Some(storyboard) = with_data(button, |data| data.width_adjustments_storyboard.clone()).flatten() else {
        return;
    };
    if is_active(&storyboard) {
        let _ = Storyboard::stop(&storyboard);
    }
}

/// `UpdateToolTip` (AppBarButtonHelpers.h:265-321): in the primary area with accelerator text,
/// the button owns a `"<label> (<accelerator>)"` tool tip (the `KEYBOARD_ACCELERATOR_TEXT_TOOLTIP`
/// resource format `%s (%s)`); otherwise its own tool tip is cleared.
pub(crate) fn update_tool_tip(button: &Strong<DependencyObject>) {
    let Some((owns, overflow)) = with_data(button, |data| (data.owns_tool_tip, data.use_overflow_style)) else {
        return;
    };
    if !owns {
        return;
    }
    let accelerator = keyboard_accelerator_text(button).filter(|text| !text.is_empty());
    with_data(button, |data| data.setting_own_tool_tip = true);
    match accelerator {
        Some(accelerator) if !overflow => {
            let text = format!("{} ({})", label(button).unwrap_or_default(), accelerator);
            // ToolTipService.ToolTip accepts any object; the set cannot fail validation.
            let _ = button.set_value(PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP), Value::Str(text.into()));
        }
        _ => {
            let _ = button.clear_value(PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP));
        }
    }
    with_data(button, |data| {
        data.setting_own_tool_tip = false;
        data.owns_tool_tip = true;
    });
}

/// `ChangeCommonVisualStates` (AppBarButtonHelpers.h:138-205).
pub(crate) fn change_common_visual_states(button: &Strong<DependencyObject>, use_transitions: bool) {
    let Some((overflow, compact, with_accelerator_text, input_device)) = with_data(button, |data| {
        (
            data.use_overflow_style,
            data.is_compact,
            data.is_with_keyboard_accelerator_text,
            data.input_device_type_used_to_open_overflow,
        )
    }) else {
        return;
    };
    let label_position = effective_label_position(button);
    if !overflow {
        let state = if label_position == DEFAULT_LABEL_POSITION_RIGHT {
            "LabelOnRight"
        } else if label_position == DEFAULT_LABEL_POSITION_COLLAPSED {
            "LabelCollapsed"
        } else if compact {
            "Compact"
        } else {
            "FullSize"
        };
        VisualStateManager::go_to_state(button, state, use_transitions);
    }
    VisualStateManager::go_to_state(button, "InputModeDefault", use_transitions);
    if input_device == INPUT_DEVICE_TOUCH {
        VisualStateManager::go_to_state(button, "TouchInputMode", use_transitions);
    } else if input_device == INPUT_DEVICE_GAMEPAD_OR_REMOTE {
        VisualStateManager::go_to_state(button, "GameControllerInputMode", use_transitions);
    }
    let keyboard_present = true;
    let state = if with_accelerator_text && keyboard_present && overflow {
        "KeyboardAcceleratorTextVisible"
    } else {
        "KeyboardAcceleratorTextCollapsed"
    };
    VisualStateManager::go_to_state(button, state, use_transitions);
}

/// `UpdateTemplateSettings` (AppBarButtonHelpers.h:236-263): creates `TemplateSettings` on first
/// use and sets `KeyboardAcceleratorTextMinWidth`.
pub(crate) fn update_template_settings(button: &Strong<DependencyObject>, max_width: f64) {
    let changed = with_data(button, |data| {
        let changed = data.max_keyboard_accelerator_text_width != max_width;
        data.max_keyboard_accelerator_text_width = max_width;
        changed
    })
    .unwrap_or(false);
    if !changed {
        return;
    }
    let property = PropertyIndex(props(button).template_settings);
    let settings = match button.get_value(property) {
        Value::Object(settings) => settings,
        _ => {
            let settings = if is_toggle(button) {
                AppBarToggleButtonTemplateSettings::create()
            } else {
                AppBarButtonTemplateSettings::create()
            };
            // `put_TemplateSettings` is internal; the property is read-only to the app.
            let _ = button.set_value_internal(property, Value::Object(settings.clone()));
            settings
        }
    };
    if is_toggle(button) {
        AppBarToggleButtonTemplateSettings::set_keyboard_accelerator_text_min_width(&settings, max_width);
    } else {
        AppBarButtonTemplateSettings::set_keyboard_accelerator_text_min_width(&settings, max_width);
    }
}

/// `GetKeyboardAcceleratorTextDesiredSize` (AppBarButtonHelpers.h:323-339): the label part's
/// desired width without its horizontal margin.
pub(crate) fn keyboard_accelerator_text_desired_width(button: &DependencyObject) -> f64 {
    let Some(label) =
        with_data(button, |data| data.keyboard_accelerator_text_label.as_ref().and_then(Weak::upgrade)).flatten()
    else {
        return 0.0;
    };
    UIElement::measure(&label, SizeF { width: f32::INFINITY, height: f32::INFINITY });
    let desired = UIElement::desired_size(&label).width as f64;
    let margin = match label.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(margin)) => margin.left + margin.right,
        _ => 0.0,
    };
    desired - margin
}

/// `IsKeyboardFocusable` (AppBarButtonHelpers.h:402-413): visible, enabled (or focusable while
/// disabled) and in a live tree, whether or not the button is a tab stop.
pub(crate) fn is_keyboard_focusable(button: &Strong<DependencyObject>) -> bool {
    crate::live_tree::is_live(button)
        && !crate::ui_element::is_collapsed(button)
        && (!matches!(button.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false))
            || matches!(
                button.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED)),
                Value::Bool(true)
            ))
}

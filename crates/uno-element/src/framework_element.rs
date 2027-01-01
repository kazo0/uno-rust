//! `Microsoft.UI.Xaml.FrameworkElement`: the layout and naming base of elements (TREE-01, LAYT-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   winui@14364e6c src/dxaml/xcp/components/elements/FrameworkElement.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElement_Partial.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElement_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore_namescope.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.Layout.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/IFrameworkElement.cs
//! Implements: Microsoft.UI.Xaml.FrameworkElement
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_LayoutSlot.cs
//!
//! Phase 2 lands the object-model slice: the class vtable in the
//! UIElement -> FrameworkElement -> Panel/Control chain, the `Loaded`/`Unloaded` events and
//! `FindName`. Their timing (Loaded on the next tick in request order, Unloaded queued parent
//! first by `LeaveImpl`, framework.cpp:2433-2443) lives in `event_manager` and `live_tree`;
//! `FindName` (`FindNameImpl` -> `CCoreServices::TryGetElementByName`) lives in `namescope`.
//!
//! Plan 03-04 ports the layout slice: `MeasureCore` (`framework.cpp:1474`) and `ArrangeCore`
//! (`framework.cpp:1728`) with margin, `HorizontalAlignment`/`VerticalAlignment`, explicit
//! `Width`/`Height`, `Min*`/`Max*` (Min wins over Max), the unclipped desired size and the
//! needs-clip flag, all in `f32` (D-01) and layout-rounded through `UIElement::layout_round`.
//! Plan 04-10 adds template application: `MeasureCore` calls [`invoke_apply_template`] before
//! `GetMinMax` (framework.cpp:1474-1498), as WinUI does ("Templates should be applied here").

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_ACTUALTHEMECHANGED, EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED,
    EVENT_FRAMEWORKELEMENT_EFFECTIVEVIEWPORTCHANGED,
    EVENT_FRAMEWORKELEMENT_LAYOUTUPDATED,
    EVENT_FRAMEWORKELEMENT_LOADED, EVENT_FRAMEWORKELEMENT_LOADING,
    EVENT_FRAMEWORKELEMENT_SIZECHANGED,
    EVENT_FRAMEWORKELEMENT_UNLOADED, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT,
    PROP_FRAMEWORKELEMENT_ACTUALTHEME, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_ACTUALWIDTH,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH, PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MAXHEIGHT,
    PROP_FRAMEWORKELEMENT_MAXWIDTH, PROP_FRAMEWORKELEMENT_MINHEIGHT,
    PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_STYLE,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_TOOLTIPSERVICE_TOOLTIP, TYPE_CANVAS, TYPE_FRAMEWORKELEMENT, TYPE_PANEL,
};
use uno_props::events::EventList;
use uno_props::inherited_properties::DataContextHook;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Theme, Value};
use uno_types::{PointF, RectF, SizeF};

/// Updates the read-only `ActualWidth`/`ActualHeight` properties from the element's render
/// size after arrange (`CFrameworkElement::ArrangeCore` writes the actual size; Uno exposes
/// `ActualWidth => RenderSize.Width`). Written through the internal read-only setter so the
/// change callouts fire without opening a public write path.
pub(crate) fn update_actual_size(element: &DependencyObject, render_size: SizeF) {
    for (property, value) in [
        (PROP_FRAMEWORKELEMENT_ACTUALWIDTH, f64::from(render_size.width)),
        (PROP_FRAMEWORKELEMENT_ACTUALHEIGHT, f64::from(render_size.height)),
    ] {
        let current = match element.get_value(PropertyIndex(property)) {
            Value::F64(current) => current,
            _ => f64::NAN,
        };
        if current != value {
            let _ = element.set_value_internal(PropertyIndex(property), Value::F64(value));
        }
    }
}

use crate::content_root::rasterization_scale_for;
use crate::layout_storage::LayoutStorage;
use crate::routed_event::EventIndex;
use crate::theme_layer;
use crate::ui_element::{
    UIElement, UI_ELEMENT_VTABLE, element_local_matrix, invert_or_identity, layout_round_floor,
    layout_round_value, transform_rect_bounds, use_layout_rounding,
};

pub(crate) static FRAMEWORK_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(&UI_ELEMENT_VTABLE),
    on_created: Some(framework_element_created),
    validate_set: Some(framework_element_validate_set),
    on_property_changed: Some(framework_element_property_changed),
    on_enter_tree: Some(framework_element_enter_tree),
    default_value: Some(framework_element_default_value),
    overrides: Some(&DataContextHook(framework_element_data_context_set)),
    ..ClassVTable::EMPTY
};

/// `CFrameworkElement::SetValue` style validation (T-04-23): a `Style` set on the element must
/// be a `Style` whose `TargetType` is assignable from the element's type. Returning an error
/// refuses the write before the store mutates.
pub(crate) fn framework_element_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if property != PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE) {
        return Ok(());
    }
    let Value::Object(style) = value else {
        return Ok(());
    };
    if !uno_styling::Style::is_style(style) {
        return Err(PropertyError::TypeMismatch);
    }
    if let Some(target) = uno_styling::Style::target_type(style)
        && !is_assignable_from(target, object.type_index())
    {
        return Err(PropertyError::TypeMismatch);
    }
    Ok(())
}

/// Attaches the `Binding`-valued (`04-07`) and `TemplateBinding`-valued (`04-10`) setters a
/// style application returned.
pub(crate) fn attach_style_bindings(
    element: &Strong<DependencyObject>,
    application: uno_styling::StyleApplication,
) {
    for (property, binding) in application.bindings {
        let _ = uno_binding::set_binding(element, property, &binding);
    }
    for (property, template_binding) in application.template_bindings {
        crate::template_binding_expression::TemplateBinding::attach_to(
            element,
            property,
            &template_binding,
        );
    }
}

/// `CFrameworkElement::SetValue` style step: unapply the previous style and apply the new
/// explicit style (or fall back to the implicit style when the local `Style` is cleared).
fn framework_element_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = FRAMEWORK_ELEMENT_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let style = change.property == PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE);
    if !style && change.property != PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP) {
        return;
    }
    let Some(element) = Weak::from_ref(object).upgrade() else {
        return;
    };
    if !style {
        // `DependencyObject::OnPropertyChanged2` (DependencyObject.cpp:2199-2216).
        crate::tool_tip_service::on_tool_tip_changed(&element, &change.old_value, &change.new_value);
        return;
    }
    let live = crate::live_tree::is_live(&element);
    let application =
        uno_styling::Style::on_style_property_changed(&element, &change.new_value, live);
    attach_style_bindings(&element, application);
}

/// `CFrameworkElement::EnterImpl` style step: apply the element's implicit type-keyed style
/// when it has no explicit style (`ApplyStyle`).
pub(crate) fn framework_element_enter_tree(element: &Strong<DependencyObject>) {
    let application = uno_styling::Style::on_enter_tree(element);
    attach_style_bindings(element, application);
    // `CTransition::ProcessLoadTrigger` (LayoutTransition.cpp): an element entering the live
    // tree with a Load-participating transition (Entrance/AddDelete) is recorded for the next
    // layout pass, where its first slot is known and the storyboard is generated.
    crate::layout_transition::on_element_entered(element);
}

/// `ElementTheme` values (`Microsoft.UI.Xaml.ElementTheme`).
const ELEMENT_THEME_DEFAULT: i64 = 0;
const ELEMENT_THEME_LIGHT: i64 = 1;
const ELEMENT_THEME_DARK: i64 = 2;

fn theme_to_element_theme(theme: Theme) -> i64 {
    match theme {
        Theme::Dark => ELEMENT_THEME_DARK,
        Theme::Light => ELEMENT_THEME_LIGHT,
        Theme::None => ELEMENT_THEME_DEFAULT,
    }
}

/// Registers the element's theme listener when the element is created; the listener is stored
/// on the object's theme state and dropped with it (`FrameworkElement` theme tracking, RES-05).
fn framework_element_created(object: &Strong<DependencyObject>) {
    // `ActualTheme` is written pre-order (WinUI updates the property store during the walk);
    // `ActualThemeChanged` is raised post-walk, descendants before ancestors
    // (WinUI CFrameworkElement::NotifyThemeChangedCore raises after CUIElement's child walk).
    uno_props::theming::register_theme_changed_listener(
        object,
        framework_element_update_actual_theme,
        std::ptr::null_mut(),
    );
    uno_props::theming::register_post_theme_changed_listener(
        object,
        framework_element_raise_actual_theme_changed,
        std::ptr::null_mut(),
    );
}

/// `CFrameworkElement::RaiseActiveThemeChangedEvent` (framework.cpp): on an effective-theme
/// change, write `ActualTheme` through `set_value_internal` (read-only DP, F-6). A forced
/// refresh whose theme did not change writes nothing.
fn framework_element_update_actual_theme(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    old_theme: Theme,
    new_theme: Theme,
) {
    // `CFrameworkElement::NotifyThemeChangedCore` (framework.cpp:3299-3308): an element with its
    // own RequestedTheme freezes the theme's default text brush at its level, so its subtree does
    // not inherit the Foreground of a parent in another theme. Also on a forced refresh, which
    // may change the high-contrast state at the same base theme.
    if !matches!(
        sender.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME)),
        Value::Enum(ELEMENT_THEME_DEFAULT)
    ) && new_theme != Theme::None
    {
        uno_styling::framework_theming::notify_theme_changed_for_inherited_properties(
            sender, new_theme,
        );
    }
    crate::visual_state_manager::notify_groups_theme_changed(sender, new_theme);
    if old_theme == new_theme {
        return;
    }
    let _ = sender.set_value_internal(
        PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALTHEME),
        Value::Enum(theme_to_element_theme(new_theme)),
    );
}

/// Raises `ActualThemeChanged` through the direct-event raise after the subtree walk.
fn framework_element_raise_actual_theme_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    old_theme: Theme,
    new_theme: Theme,
) {
    // The theme walk re-resolved the template parts' base values: re-apply the applied visual
    // states' setters (`RefreshAllAppliedPropertySetters`), also on a forced refresh.
    crate::visual_state_manager::refresh_all_applied_property_setters(sender);
    if old_theme == new_theme {
        return;
    }
    let mut args = uno_props::RoutedEventArgs::new();
    uno_props::events::raise_direct_event(
        sender,
        FrameworkElement::ACTUAL_THEME_CHANGED,
        &mut args,
    );
}

/// `FrameworkElement.ActualTheme` default before the first theme walk: the application's
/// effective base theme (so a newly created element reports the app theme, Uno
/// `Given_Element_Theme.ActualTheme_Matching_App_Theme`).
fn framework_element_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    let theme = || match uno_props::theming::effective_theme(object) {
        Theme::None => uno_styling::framework_theming::effective_base_theme(),
        theme => theme,
    };
    match property.0 {
        PROP_FRAMEWORKELEMENT_ACTUALTHEME => Some(Value::Enum(theme_to_element_theme(theme()))),
        PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH => default_focus_visual_brush(
            object,
            theme(),
            "SystemControlFocusVisualPrimaryBrush",
            "SystemBaseHighColor",
        ),
        PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH => default_focus_visual_brush(
            object,
            theme(),
            "SystemControlFocusVisualSecondaryBrush",
            "SystemAltMediumColor",
        ),
        _ => None,
    }
}

/// `CDependencyProperty::GetDefaultFocusVisualBrush` (DependencyProperty.cpp:303-352) with the
/// keys of `GetFocusVisualResourceData` (:278-301): the brush theme resource for the element's
/// theme, else a brush of the color theme resource.
// ponytail: with neither key resolvable WinUI makes a White/Black fallback brush; this returns
// none so focus_rect.rs keeps FocusRectManager's black/white defaults. A frozen fallback brush
// when a host runs without any theme dictionary and needs the property value itself.
fn default_focus_visual_brush(
    object: &DependencyObject,
    theme: Theme,
    brush_key: &str,
    color_key: &str,
) -> Option<Value> {
    let high_contrast = uno_styling::framework_theming::high_contrast();
    let lookup = |key: &str| {
        uno_styling::lookup(object, &uno_styling::ResourceKey::string(key), theme, high_contrast)
    };
    if let Some(Value::Object(brush)) = lookup(brush_key) {
        return Some(Value::Object(brush));
    }
    let Some(Value::Struct(StructValue::Color(color))) = lookup(color_key) else {
        return None;
    };
    let brush = uno_props::SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .ok()?;
    Some(Value::Object(brush))
}

/// `Microsoft.UI.Xaml.DataContextChangedEventArgs`: the payload of
/// `FrameworkElement.DataContextChanged`.
#[derive(Clone, Debug)]
pub struct DataContextChangedEventArgs {
    new_value: Value,
    handled: bool,
}

impl DataContextChangedEventArgs {
    /// `DataContextChangedEventArgs.NewValue`.
    pub fn new_value(&self) -> &Value {
        &self.new_value
    }

    /// `DataContextChangedEventArgs.Handled`.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `DataContextChangedEventArgs.Handled`: true keeps the change from the descendants and
    /// the tooltip of the element.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }
}

/// The [`DataContextHook`] of a set of `DataContext` on `element` or an ancestor. It raises in and
/// outside the live tree. An element that is just entering hears its value at the end of the entry.
fn framework_element_data_context_set(element: &DependencyObject, new_value: &Value) -> bool {
    if !hears_data_context(element) || crate::live_tree::is_entering(element) {
        return false;
    }
    crate::live_tree::data_context_heard(element);
    raise_data_context_changed(element, new_value)
}

/// Whether `element` has a `DataContextChanged` handler or a tooltip. Most elements have no
/// handler list, and a tooltip owner has one.
pub(crate) fn hears_data_context(element: &DependencyObject) -> bool {
    element
        .event_list::<EventList, _>(|list| list.has(FrameworkElement::DATA_CONTEXT_CHANGED))
        .is_some_and(|has_handler| {
            has_handler || crate::tool_tip_service::get_actual_tool_tip(element).is_some()
        })
}

/// `FrameworkElement::NotifyOfDataContextChange` (FrameworkElement_partial.cpp:434-515) without the
/// binding expressions and the descendants: raises `DataContextChanged`, then gives the value to
/// the tooltip of the element. Returns whether a handler set `Handled`, which skips the tooltip.
pub(crate) fn raise_data_context_changed(element: &DependencyObject, new_value: &Value) -> bool {
    if crate::event_manager::has_handler(element, FrameworkElement::DATA_CONTEXT_CHANGED) {
        let mut args = uno_props::RoutedEventArgs::new();
        args.set_payload(DataContextChangedEventArgs { new_value: new_value.clone(), handled: false });
        uno_props::events::raise_direct_event(element, FrameworkElement::DATA_CONTEXT_CHANGED, &mut args);
        if args.payload::<DataContextChangedEventArgs>().is_some_and(DataContextChangedEventArgs::handled) {
            crate::live_tree::data_context_handled(element);
            return true;
        }
    }
    crate::tool_tip_service::on_owner_data_context_changed(element);
    false
}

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

    /// `FrameworkElement.Loading`: raised synchronously at the start of the element's first
    /// measure in a live tree, before its template is applied, once per stay in the tree
    /// (`CFrameworkElement::RaiseLoadingEventIfNeeded`, framework.cpp:1702-1724). Not routed; a
    /// parent raises it before its children.
    pub const LOADING: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_LOADING);

    /// `FrameworkElement.Unloaded`: captured when the element leaves the live tree and raised
    /// on the next tick, parent before children.
    pub const UNLOADED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_UNLOADED);

    /// `FrameworkElement.SizeChanged`: raised from the layout loop's SizeChanged queue after
    /// arrange when the render size changes (`CLayoutManager::RaiseSizeChangedEvents`,
    /// LayoutManager.cpp:566-605). Not routed; the payload is in
    /// [`RoutedEventArgs::size_changed`](crate::RoutedEventArgs::size_changed).
    pub const SIZE_CHANGED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED);

    /// `FrameworkElement.ActualThemeChanged`: raised when the element's effective theme
    /// changes (direct, non-routed).
    pub const ACTUAL_THEME_CHANGED: EventIndex =
        EventIndex(EVENT_FRAMEWORKELEMENT_ACTUALTHEMECHANGED);

    /// `FrameworkElement.DataContextChanged`: raised for a new own or inherited `DataContext`, in
    /// or outside the live tree, and when the element enters the live tree, whatever the value
    /// (direct, non-routed; the payload is a [`DataContextChangedEventArgs`]).
    pub const DATA_CONTEXT_CHANGED: EventIndex =
        EventIndex(EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED);

    /// `FrameworkElement.ActualTheme`: the effective `ElementTheme` (`Light` = 1, `Dark` = 2),
    /// set by the theme walk through `set_value_internal`.
    pub fn actual_theme(element: &DependencyObject) -> i64 {
        match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALTHEME)) {
            Value::Enum(theme) => theme,
            _ => ELEMENT_THEME_DEFAULT,
        }
    }

    /// `FrameworkElement.LayoutUpdated`: raised once per completed layout pass
    /// (`CLayoutManager::UpdateLayout`, LayoutManager.cpp:414-444). Not routed.
    pub const LAYOUT_UPDATED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_LAYOUTUPDATED);

    /// `FrameworkElement.EffectiveViewportChanged`: raised by the layout manager's
    /// effective-viewport pass after arrange and before SizeChanged, only when the element's
    /// effective viewport, max viewport or bring-into-view distances changed
    /// (`CLayoutManager::RaiseEffectiveViewportChangedEvents`, LayoutManager.cpp:638-666). Not
    /// routed; the payload is an
    /// [`EffectiveViewportChangedEventArgs`](crate::routed_event_args::EffectiveViewportChangedEventArgs)
    /// read with `RoutedEventArgs::payload`.
    pub const EFFECTIVE_VIEWPORT_CHANGED: EventIndex =
        EventIndex(EVENT_FRAMEWORKELEMENT_EFFECTIVEVIEWPORTCHANGED);

    /// `FrameworkElement.FindName`: resolves `name` in the namescope that governs `element`
    /// (`FrameworkElement::FindNameImpl` -> `CCoreServices::TryGetElementByName`). A template
    /// member resolves through its templated parent's template namescope; any other element
    /// walks parents to the nearest standard namescope owner (a page root or a UserControl).
    /// Returns `None` for an empty or unknown name; names compare as exact, case-sensitive
    /// strings.
    ///
    /// A name that resolves to an `ElementStub` (an `x:Load="False"` element) materializes the
    /// stub and returns the real element (Uno `ConvertFromStubToElement`; WinUI realizes the
    /// deferred element in `TryGetElementByName`).
    pub fn find_name(element: &DependencyObject, name: &str) -> Option<Strong<DependencyObject>> {
        let found = crate::namescope::find_name(element, name)?;
        if !crate::element_stub::ElementStub::is_element_stub(&found) {
            return Some(found);
        }
        crate::element_stub::ElementStub::materialize(&found);
        crate::namescope::find_name(element, name)
    }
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

/// `REAL_EPSILON` (`winui@14364e6c src/dxaml/xcp/pal/inc/xcpmath.h:83`, `FLT_EPSILON`).
const REAL_EPSILON: f32 = f32::EPSILON;

/// `IsCloseReal` (`components/math/inlined.cpp:339-360`): relative closeness to within
/// `10 * REAL_EPSILON`.
pub(crate) fn is_close_real(a: f32, b: f32) -> bool {
    let denominator = if b == 0.0 { 1.0 } else { b };
    ((a - b) / denominator).abs() < 10.0 * REAL_EPSILON
}

/// `IsLessThanReal` (`components/math/inlined.cpp:362-365`): strictly less and not close.
fn is_less_than_real(a: f32, b: f32) -> bool {
    a < b && !is_close_real(a, b)
}

fn f64_property(element: &DependencyObject, property: u32) -> f32 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// `(left, top, right, bottom)` of `Margin`, converted from the f64 DP once at the boundary
/// (D-01).
pub(crate) fn margin(element: &DependencyObject) -> (f32, f32, f32, f32) {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
        Value::Struct(StructValue::Thickness(thickness)) => (
            thickness.left as f32,
            thickness.top as f32,
            thickness.right as f32,
            thickness.bottom as f32,
        ),
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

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

/// `CFrameworkElement::GetMinMax` (`framework.cpp:1130-1173`): applies `Width`/`Height` to
/// `Min*`/`Max*` (Min wins over Max) and layout-rounds the finite values.
pub(crate) fn get_min_max(element: &DependencyObject, scale: f32) -> (f32, f32, f32, f32) {
    let is_default_height = f64_property(element, PROP_FRAMEWORKELEMENT_HEIGHT).is_nan();
    let is_default_width = f64_property(element, PROP_FRAMEWORKELEMENT_WIDTH).is_nan();
    let user_height = f64_property(element, PROP_FRAMEWORKELEMENT_HEIGHT);
    let user_width = f64_property(element, PROP_FRAMEWORKELEMENT_WIDTH);

    let mut max_height = f64_property(element, PROP_FRAMEWORKELEMENT_MAXHEIGHT);
    let mut min_height = f64_property(element, PROP_FRAMEWORKELEMENT_MINHEIGHT);
    let height = if is_default_height {
        f32::INFINITY
    } else {
        user_height
    };
    max_height = height.min(max_height).max(min_height);
    let height = if is_default_height { 0.0 } else { user_height };
    min_height = max_height.min(height).max(min_height);

    let mut max_width = f64_property(element, PROP_FRAMEWORKELEMENT_MAXWIDTH);
    let mut min_width = f64_property(element, PROP_FRAMEWORKELEMENT_MINWIDTH);
    let width = if is_default_width {
        f32::INFINITY
    } else {
        user_width
    };
    max_width = width.min(max_width).max(min_width);
    let width = if is_default_width { 0.0 } else { user_width };
    min_width = max_width.min(width).max(min_width);

    if use_layout_rounding(element) {
        // It is possible for max vars to be INF so we don't want to round those.
        min_width = layout_round_value(min_width, scale);
        if max_width.is_finite() {
            max_width = layout_round_value(max_width, scale);
        }
        min_height = layout_round_value(min_height, scale);
        if max_height.is_finite() {
            max_height = layout_round_value(max_height, scale);
        }
    }
    (min_width, max_width, min_height, max_height)
}

/// `CCoreServices::GetDefaultTextBrush` (xcpcore.cpp:1468-1510): the inherited default of the
/// text foreground properties (`TextBlock.Foreground`, `Control.Foreground`,
/// `IconElement.Foreground`, ...) is the theme's `DefaultTextForegroundThemeBrush`. Returns
/// `None` when the resource is not defined, so the property keeps its zero default.
pub(crate) fn default_text_foreground(element: &DependencyObject) -> Option<Value> {
    let theme = match uno_props::theming::effective_theme(element) {
        Theme::None => uno_styling::framework_theming::effective_base_theme(),
        theme => theme,
    };
    uno_styling::lookup(
        element,
        &uno_styling::ResourceKey::string("DefaultTextForegroundThemeBrush"),
        theme,
        uno_styling::framework_theming::high_contrast(),
    )
    .filter(|value| matches!(value, Value::Object(_)))
}

/// `CFrameworkElement::MeasureCore` (`framework.cpp:1474-1721`): subtracts the (layout
/// rounded) margin, applies `Min*`/`Max*` to the available size, calls the class
/// `measure_override`, then rounds, stores the unclipped desired size, clamps to Max and to the
/// parent's available size, and rounds again.
pub(crate) fn measure_core(element: &DependencyObject, available: SizeF) -> SizeF {
    // Before the layout-transition check and the template (framework.cpp:1493).
    crate::event_manager::raise_loading_if_needed(element);
    // `CFrameworkElement::MeasureCore` (framework.cpp:1474-1480): while the element is the
    // layout manager's transitioning element its measure is frozen at the transition target
    // slot and its template is not applied (`bInLayoutTransition`).
    if let Some(frozen) = crate::layout_transition::frozen_measure(element) {
        return frozen;
    }
    if let Some(strong) = Weak::from_ref(element).upgrade() {
        invoke_apply_template(&strong);
    }
    let use_rounding = use_layout_rounding(element);
    let scale = rasterization_scale_for(element);
    let (margin_left, margin_top, margin_right, margin_bottom) = margin(element);
    let mut rounded_margin_width = margin_left + margin_right;
    let mut rounded_margin_height = margin_top + margin_bottom;
    if use_rounding {
        // Both MeasureCore and ArrangeCore round the total margin width/height together.
        rounded_margin_width = layout_round_value(rounded_margin_width, scale);
        rounded_margin_height = layout_round_value(rounded_margin_height, scale);
    }

    // The IsFiniteF checks protect against NaN getting in (framework.cpp:1526-1529).
    let mut framework_available = SizeF {
        width: if available.width.is_finite() {
            (available.width - rounded_margin_width).max(0.0)
        } else {
            f32::INFINITY
        },
        height: if available.height.is_finite() {
            (available.height - rounded_margin_height).max(0.0)
        } else {
            f32::INFINITY
        },
    };
    if use_rounding {
        // Floor the available size so the element never rounds up past the parent's constraint
        // (framework.cpp:1544-1567).
        if framework_available.width.is_finite() {
            framework_available.width = layout_round_floor(framework_available.width, scale);
        }
        if framework_available.height.is_finite() {
            framework_available.height = layout_round_floor(framework_available.height, scale);
        }
    }

    let (min_width, max_width, min_height, max_height) = get_min_max(element, scale);
    framework_available.width = min_width.max(framework_available.width.min(max_width));
    framework_available.height = min_height.max(framework_available.height.min(max_height));

    let mut desired = match element.class().find_measure_override() {
        Some(hook) => hook(element, framework_available),
        None => SizeF::default(),
    };

    // Maximize desired size with the user-provided min size; a NaN from the override also
    // takes the min size (framework.cpp:1609-1621).
    desired.width = desired.width.max(min_width);
    if desired.width.is_nan() {
        desired.width = min_width;
    }
    desired.height = desired.height.max(min_height);
    if desired.height.is_nan() {
        desired.height = min_height;
    }

    if use_rounding {
        desired.width = layout_round_value(desired.width, scale);
        desired.height = layout_round_value(desired.height, scale);
    }

    // The "true minimum" desired size, needed by ArrangeCore to detect over-constrained slots.
    element.with_layout_storage::<LayoutStorage, _>(|state| {
        state.unclipped_desired_size = desired;
    });

    if desired.width > max_width {
        desired.width = max_width;
    }
    if desired.height > max_height {
        desired.height = max_height;
    }

    // Because of negative margins the clipped desired size may be negative; clamp at 0 last.
    let mut clipped_width = desired.width + rounded_margin_width;
    let mut clipped_height = desired.height + rounded_margin_height;
    // Only a non-clipping subtree (list items) skips this; this tree always clips.
    if clipped_width > available.width {
        clipped_width = available.width;
    }
    if clipped_height > available.height {
        clipped_height = available.height;
    }
    desired.width = clipped_width.max(0.0);
    desired.height = clipped_height.max(0.0);

    if use_rounding {
        desired.width = layout_round_value(desired.width, scale);
        desired.height = layout_round_value(desired.height, scale);
    }
    desired
}

/// `CFrameworkElement::InvokeApplyTemplate` from `MeasureCore` (framework.cpp:1474-1498): a
/// control without a template child applies its template. Templates are applied only here and
/// from an explicit `ApplyTemplate()` call, never from arrange or a property set.
///
/// WinUI skips this while the element is the layout manager's transitioning element
/// (`GetTransitioningElement() == this`); `measure_core` returns early for a transitioning
/// element (`layout_transition::frozen_measure`) before reaching this function.
pub(crate) fn invoke_apply_template(element: &Strong<DependencyObject>) {
    if crate::content_presenter::is_content_presenter(element) {
        crate::content_presenter::apply_template(element);
    } else if crate::items_presenter::is_items_presenter(element) {
        crate::items_presenter::apply_template(element);
    } else if crate::control::is_control(element) {
        // A failed application (circular template, TargetType mismatch) leaves the control
        // without visuals; layout continues (WinUI's MeasureCore returns the error code, which
        // the layout manager logs and skips).
        let _ = crate::control::apply_template(element);
    } else if let Some(hook) = element.class().find_on_apply_template() {
        // A non-Control FrameworkElement with an `ApplyTemplate` override (IconElement
        // subclasses build their internal child here, icon.cpp:749-799).
        hook(element);
    }
}

/// `CFrameworkElement::ArrangeCore` (`framework.cpp:1728-2027`): subtracts the rounded margin,
/// enforces the unclipped desired size and Max clamps, calls the class `arrange_override`,
/// records the render size and alignment/margin offset, and sets the needs-clip flag.
pub(crate) fn arrange_core(element: &DependencyObject, final_rect: RectF) -> SizeF {
    // `CFrameworkElement::ArrangeCore` (framework.cpp:1728-1735): while the element is the
    // layout manager's transitioning element its slot is frozen at the transition target slot.
    if let Some((slot, render_size, offset)) =
        crate::layout_transition::frozen_arrangement(element)
    {
        return crate::layout_transition::apply_frozen_arrangement(
            element,
            slot,
            render_size,
            offset,
        );
    }
    let use_rounding = use_layout_rounding(element);
    let scale = rasterization_scale_for(element);
    let (margin_left, margin_top, margin_right, margin_bottom) = margin(element);
    let mut rounded_margin_width = margin_left + margin_right;
    let mut rounded_margin_height = margin_top + margin_bottom;
    let ha = alignment_horizontal(element);
    let va = alignment_vertical(element);
    let unclipped_desired = element.with_layout_storage::<LayoutStorage, _>(|state| {
        state.unclipped_desired_size
    });
    let mut needs_clip_bounds = false;

    if use_rounding {
        rounded_margin_width = layout_round_value(rounded_margin_width, scale);
        rounded_margin_height = layout_round_value(rounded_margin_height, scale);
    }

    let mut arrange_size = SizeF {
        width: (final_rect.width - rounded_margin_width).max(0.0),
        height: (final_rect.height - rounded_margin_height).max(0.0),
    };

    if is_less_than_real(arrange_size.width, unclipped_desired.width) {
        needs_clip_bounds = true;
        arrange_size.width = unclipped_desired.width;
    }
    if is_less_than_real(arrange_size.height, unclipped_desired.height) {
        needs_clip_bounds = true;
        arrange_size.height = unclipped_desired.height;
    }

    // Alignment == Stretch arranges at the slot size minus margins; anything else arranges at
    // the unclipped desired size (framework.cpp:1786-1795).
    if ha != HORIZONTAL_ALIGNMENT_STRETCH {
        arrange_size.width = unclipped_desired.width;
    }
    if va != VERTICAL_ALIGNMENT_STRETCH {
        arrange_size.height = unclipped_desired.height;
    }

    let (_min_width, max_width, _min_height, max_height) = get_min_max(element, scale);

    // Max between the unclipped desired size and Max: clipping by Max limits Stretch, and
    // never arranges below the unclipped desired size (framework.cpp:1801-1816).
    let effective_max_width = unclipped_desired.width.max(max_width);
    if is_less_than_real(effective_max_width, arrange_size.width) {
        needs_clip_bounds = true;
        arrange_size.width = effective_max_width;
    }
    let effective_max_height = unclipped_desired.height.max(max_height);
    if is_less_than_real(effective_max_height, arrange_size.height) {
        needs_clip_bounds = true;
        arrange_size.height = effective_max_height;
    }

    let arrange_rect = RectF {
        x: 0.0,
        y: 0.0,
        width: arrange_size.width,
        height: arrange_size.height,
    };
    let mut inner_ink_size = match element.class().find_arrange_override() {
        Some(hook) => hook(element, arrange_rect),
        None => arrange_size,
    };

    // Inner ink size is rounded only when the plateau is not 1 (framework.cpp:1838-1846).
    if scale != 1.0 && use_rounding {
        inner_ink_size.width = layout_round_value(inner_ink_size.width, scale);
        inner_ink_size.height = layout_round_value(inner_ink_size.height, scale);
    }
    let render_size = inner_ink_size;

    // ClippedInkSize differs from InkSize only when Max clips the arrangement.
    let clipped_ink_width = inner_ink_size.width.min(max_width);
    let clipped_ink_height = inner_ink_size.height.min(max_height);
    needs_clip_bounds |= is_less_than_real(clipped_ink_width, inner_ink_size.width)
        || is_less_than_real(clipped_ink_height, inner_ink_size.height);

    // The client size is the layout slot decreased by the rounded margins.
    let client_size = SizeF {
        width: (final_rect.width - rounded_margin_width).max(0.0),
        height: (final_rect.height - rounded_margin_height).max(0.0),
    };
    needs_clip_bounds |= is_less_than_real(client_size.width, clipped_ink_width)
        || is_less_than_real(client_size.height, clipped_ink_height);

    let (mut offset_x, mut offset_y) = compute_alignment_offset(
        ha,
        va,
        client_size,
        SizeF {
            width: clipped_ink_width,
            height: clipped_ink_height,
        },
    );
    // VisualOffset uses the unrounded margin, then layout-rounds the sum.
    offset_x += final_rect.x + margin_left;
    offset_y += final_rect.y + margin_top;
    if use_rounding {
        offset_x = layout_round_value(offset_x, scale);
        offset_y = layout_round_value(offset_y, scale);
    }

    element.with_layout_storage::<LayoutStorage, _>(|state| {
        state.render_size = render_size;
        state.offset = PointF {
            x: offset_x,
            y: offset_y,
        };
        state.needs_clip = needs_clip_bounds;
    });
    render_size
}

/// The layout clip computed by `CFrameworkElement::UpdateLayoutClip` (`framework.cpp:2126-2279`):
/// a rect in the element's local coordinate space, or in its parent's for a Panel
/// (`ShouldApplyLayoutClipAsAncestorClip`, Uno `UIElement.Layout.crossruntime.cs:343-347`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ElementLayoutClip {
    pub(crate) rect: RectF,
    pub(crate) is_ancestor_clip: bool,
}

/// The clip that drawing and hit test share: the clip of the layout cut with the clip of the theme
/// layer (`CTransitionTarget::ClipToTransitionTarget`), when a generated animation made one.
pub(crate) fn layout_clip(element: &DependencyObject) -> Option<ElementLayoutClip> {
    let clip = arrange_clip(element);
    let Some(layer) = theme_layer::clip_rect(element) else {
        return clip;
    };
    let rect = match clip {
        None => layer,
        Some(clip) => {
            let own = if clip.is_ancestor_clip {
                // ponytail: the bounds of the mapped rect, so a panel that is turned by 45 degrees
                // while a split animation clips it shows a little more than its slot. Two clips on
                // the visual would be exact.
                transform_rect_bounds(&invert_or_identity(&element_local_matrix(element)), clip.rect)
            } else {
                clip.rect
            };
            crate::focus_rect::intersect(own, layer)
        }
    };
    Some(ElementLayoutClip { rect, is_ancestor_clip: false })
}

/// `CFrameworkElement::UpdateLayoutClip` (`framework.cpp:2126-2279`): the clip that keeps an
/// element that exceeded its layout slot (or its `Max*`/`Width`/`Height` box) inside the space it
/// was given. The clip is in the element's local coordinates, mirrored horizontally when the
/// element's FlowDirection differs from its parent's (`clipRect.X = RenderSize.width - (clipRect.X
/// + clipRect.Width)`), and offset into parent coordinates for Panels (ancestor clip). `None` when
/// `needs_clip` is not set (`GetRequiresClip`).
fn arrange_clip(element: &DependencyObject) -> Option<ElementLayoutClip> {
    // `CCanvas::UpdateLayoutClip` (canvas.cpp:81-93): a Canvas does not clip to its bounds
    // (Uno `Canvas.Layout.cs` `GetClipRect => null`).
    if is_assignable_from(TypeIndex(TYPE_CANVAS), element.type_index()) {
        return None;
    }
    if !UIElement::needs_clip(element) {
        return None;
    }
    let ink_size = UIElement::render_size(element);
    let slot = UIElement::layout_slot(element)?;
    let scale = rasterization_scale_for(element);
    let round_clip_rect = scale != 1.0 && use_layout_rounding(element);
    let (_min_width, max_width, _min_height, max_height) = get_min_max(element, scale);

    let max_width_clip = if max_width.is_finite() {
        max_width
    } else {
        ink_size.width
    };
    let max_height_clip = if max_height.is_finite() {
        max_height
    } else {
        ink_size.height
    };
    let need_to_clip_locally = is_less_than_real(max_width_clip, ink_size.width)
        || is_less_than_real(max_height_clip, ink_size.height);

    let ink_width = ink_size.width.min(max_width);
    let ink_height = ink_size.height.min(max_height);

    let (margin_left, margin_top, margin_right, margin_bottom) = margin(element);
    let mut clipping_width = (slot.width - (margin_left + margin_right)).max(0.0);
    let mut clipping_height = (slot.height - (margin_top + margin_bottom)).max(0.0);
    if round_clip_rect {
        clipping_width = layout_round_value(clipping_width, scale);
        clipping_height = layout_round_value(clipping_height, scale);
    }
    let need_to_clip_slot = is_less_than_real(clipping_width, ink_width)
        || is_less_than_real(clipping_height, ink_height);
    if !need_to_clip_slot && !need_to_clip_locally {
        return None;
    }

    let mut rect = if need_to_clip_slot {
        let (mut offset_x, mut offset_y) = compute_alignment_offset(
            alignment_horizontal(element),
            alignment_vertical(element),
            SizeF {
                width: clipping_width,
                height: clipping_height,
            },
            SizeF {
                width: ink_width,
                height: ink_height,
            },
        );
        if round_clip_rect {
            offset_x = layout_round_value(offset_x, scale);
            offset_y = layout_round_value(offset_y, scale);
        }
        let mut clip = RectF {
            x: -offset_x,
            y: -offset_y,
            width: clipping_width,
            height: clipping_height,
        };
        if need_to_clip_locally {
            // IntersectRect with (0, 0, maxWidthClip, maxHeightClip).
            let x0 = clip.x.max(0.0);
            let y0 = clip.y.max(0.0);
            let x1 = (clip.x + clip.width).min(max_width_clip);
            let y1 = (clip.y + clip.height).min(max_height_clip);
            clip = RectF {
                x: x0,
                y: y0,
                width: (x1 - x0).max(0.0),
                height: (y1 - y0).max(0.0),
            };
        }
        clip
    } else {
        RectF {
            x: 0.0,
            y: 0.0,
            width: max_width_clip,
            height: max_height_clip,
        }
    };

    // A child whose FlowDirection differs from its parent is mirrored about its render width
    // (Uno `GetFlowDirectionTransform` is non-identity), so the clip moves to the mirrored side.
    if crate::ui_element::should_mirror_flow_direction(element) {
        rect.x = ink_size.width - (rect.x + rect.width);
    }

    // `ShouldApplyLayoutClipAsAncestorClip`: Panels clip in the parent's coordinate space.
    let is_ancestor_clip = is_assignable_from(TypeIndex(TYPE_PANEL), element.type_index());
    if is_ancestor_clip {
        let offset = UIElement::layout_offset(element);
        rect.x += offset.x;
        rect.y += offset.y;
    }
    Some(ElementLayoutClip {
        rect,
        is_ancestor_clip,
    })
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

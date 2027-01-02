//! `Microsoft.UI.Xaml.Controls.Expander`: the header/content disclosure control (CTRL-02,
//! CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Expander/Expander.cpp
//!   winui@14364e6c src/controls/dev/Expander/ExpanderAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Expander/Expander.cs
//! Implements: Microsoft.UI.Xaml.Controls.Expander
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Expander.cs
//!
//! **Template.** `Expander` is a `ContentControl`. `OnApplyTemplate` (Expander.cpp:31-82) looks
//! up the `ExpanderHeader` toggle button, the `ExpanderContentClip` border (which gets an
//! inset composition clip, `ElementCompositionPreview::GetElementVisual(...).Clip =
//! Compositor.CreateInsetClip()`), and the `ExpanderContent` border whose `SizeChanged` writes
//! `ExpanderTemplateSettings.ContentHeight` and `NegativeContentHeight` (OnContentSizeChanged,
//! :84-92). It then runs `UpdateExpandState(false)` and `UpdateExpandDirection(false)`.
//!
//! **States.** `UpdateExpandDirection` (:134-146) goes to `Down`/`Up` in
//! `ExpandDirectionStates`; `UpdateExpandState` (:148-183) goes to `ExpandDown`/`ExpandUp` or
//! `CollapseUp`/`CollapseDown` in `ExpandStates` and raises the `ExpandCollapseState` property
//! change through the `ExpanderAutomationPeer` when one exists.
//!
//! **Events.** An `IsExpanded` change raises `Expanding` before the state update when it turns
//! true, then updates the state, then raises `Collapsed` when it turns false
//! (`OnIsExpandedPropertyChanged`, :104-127). The `ExpanderExpandingEventArgs` and
//! `ExpanderCollapsedEventArgs` types carry no members at the pin, so the events travel as
//! plain `RoutedEventArgs`.
//!
//! **Automation.** `OnCreateAutomationPeer` (:26-29) returns `ExpanderAutomationPeer`
//! (`expander_automation_peer.rs`). `OnApplyTemplate` also copies the header toggle button
//! peer's name to the expander's `AutomationProperties.Name` when the expander has none; the
//! toggle button's `EventsSource` redirect is not ported (the Phase 7 peer has no events
//! source).

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_EXPANDER_COLLAPSED, EVENT_EXPANDER_EXPANDING, PROP_EXPANDER_EXPANDDIRECTION,
    PROP_EXPANDER_HEADER, PROP_EXPANDER_HEADERTEMPLATE, PROP_EXPANDER_HEADERTEMPLATESELECTOR,
    PROP_EXPANDER_ISEXPANDED, PROP_EXPANDER_TEMPLATESETTINGS, TYPE_EXPANDER,
};
use uno_props::events::{
    self, EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn,
};
use uno_props::namescope;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::automation::automation_event_sink::EVENT_PROPERTY_CHANGED;
use crate::automation::automation_properties;
use crate::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use crate::content_control::{
    CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set,
};
use crate::control::{Control, ControlData, control_drain_class_data, create_control_with};
use crate::ui_element::UIElement;
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::framework_element::FrameworkElement;
use crate::layout_controls::expander_automation_peer;
use crate::layout_controls::expander_template_settings::ExpanderTemplateSettings;
use crate::visual_state_manager::VisualStateManager;

pub(crate) static EXPANDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_EXPANDER),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_expander),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(expander_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(expander_drain_class_data),
    on_apply_template: Some(expander_on_apply_template),
    default_value: Some(expander_default_value),
    on_create_automation_peer: Some(expander_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `ExpandDirection` (API-model values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpandDirection {
    Down = 0,
    Up = 1,
}

impl ExpandDirection {
    fn from_i64(value: i64) -> Self {
        match value {
            1 => Self::Up,
            _ => Self::Down,
        }
    }
}

/// The template part names (`c_expanderHeader`, `c_expanderContent`, `c_expanderContentClip`,
/// Expander.cpp:13-15).
const EXPANDER_HEADER: &str = "ExpanderHeader";
const EXPANDER_CONTENT: &str = "ExpanderContent";
const EXPANDER_CONTENT_CLIP: &str = "ExpanderContentClip";

#[derive(Default)]
struct ExpanderData {
    expander_content: Option<Strong<DependencyObject>>,
    content_size_changed_token: Option<HandlerToken>,
}

fn with_data_mut<R>(
    expander: &DependencyObject,
    f: impl FnOnce(&mut ExpanderData) -> R,
) -> Option<R> {
    expander
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<ExpanderData>())
                .map(f)
        })
        .flatten()
}

fn prop_bool(expander: &DependencyObject, property: u32) -> bool {
    matches!(expander.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn prop_enum(expander: &DependencyObject, property: u32) -> i64 {
    match expander.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

pub(crate) fn is_expander(object: &DependencyObject) -> bool {
    object.type_index() == TypeIndex(TYPE_EXPANDER)
}

fn create_expander(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_control_with(type_index, &EXPANDER_VTABLE);
    object.class_data_mut::<ControlData, _>(|data| data.extra = Some(Box::new(ExpanderData::default())));
    // `Expander::Expander` (Expander.cpp:17-24): TemplateSettings is created with the control.
    let settings = ExpanderTemplateSettings::create();
    let _ = object.set_value_internal(
        PropertyIndex(PROP_EXPANDER_TEMPLATESETTINGS),
        Value::Object(settings),
    );
    object
}

/// `IsExpanded` defaults to false and `ExpandDirection` to `Down`.
fn expander_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_EXPANDER_ISEXPANDED => Some(Value::Bool(false)),
        PROP_EXPANDER_EXPANDDIRECTION => Some(Value::Enum(0)),
        _ => None,
    }
}

fn expander_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    control_drain_class_data(object, out);
    let extra = object
        .class_data_mut::<ControlData, _>(|data| data.extra.take())
        .flatten();
    let Some(Ok(data)) = extra.map(|extra| extra.downcast::<ExpanderData>()) else {
        return;
    };
    if let Some(content) = data.expander_content {
        out.push(content);
    }
}

fn expander_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = EXPANDER_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(expander) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_EXPANDER_ISEXPANDED => on_is_expanded_property_changed(&expander),
        PROP_EXPANDER_EXPANDDIRECTION => update_expand_direction(&expander, true),
        _ => {}
    }
}

fn expander_on_apply_template(control: &Strong<DependencyObject>) {
    // `Expander::OnApplyTemplate` (Expander.cpp:31-82).
    if let Some((old_content, old_token)) = with_data_mut(control, |data| {
        (data.expander_content.take(), data.content_size_changed_token.take())
    })
    .and_then(|(content, token)| Some((content?, token?)))
    {
        remove_handler_record(&old_content, old_token);
    }

    // WinUI reads the header peer's name even without listeners. This raises no event.
    if let Some(toggle_button) = Control::get_template_child(control, EXPANDER_HEADER)
        && let Some(toggle_button_peer) = FrameworkElementAutomationPeer::from_element(&toggle_button)
        && automation_properties::get_name(control).is_empty()
        && let Ok(name) = AutomationPeer::get_name(&toggle_button_peer)
        && !name.is_empty()
    {
        // `Expander::OnApplyTemplate` step 2: take the toggle button's name when the expander
        // has none.
        let _ = automation_properties::set_name(control, &name);
    }

    if let Some(clip_border) = Control::get_template_child(control, EXPANDER_CONTENT_CLIP) {
        // `ElementCompositionPreview.GetElementVisual(expanderContentClip).Clip =
        // Compositor.CreateInsetClip()` (:69-73).
        let visual = UIElement::element_visual(&clip_border);
        if visual.clip().is_none() {
            let clip = crate::composition_target::shared_compositor().create_inset_clip();
            visual.set_clip(Some(&clip));
        }
    }

    if let Some(content) = Control::get_template_child(control, EXPANDER_CONTENT) {
        let token = add_handler_record(
            &content,
            FrameworkElement::SIZE_CHANGED,
            on_content_size_changed,
            std::ptr::null_mut(),
            None,
            false,
        );
        with_data_mut(control, |data| {
            data.expander_content = Some(content);
            data.content_size_changed_token = Some(token);
        });
    }

    update_expand_state(control, false);
    update_expand_direction(control, false);
}

extern "C" fn on_content_size_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    // `Expander::OnContentSizeChanged` (Expander.cpp:84-92).
    let Some(expander) = namescope::templated_parent(sender).filter(|parent| is_expander(parent)) else {
        return;
    };
    let Value::Object(settings) = expander.get_value(PropertyIndex(PROP_EXPANDER_TEMPLATESETTINGS))
    else {
        return;
    };
    let Some(new_size) = args.size_changed().map(|size| size.new_size) else {
        return;
    };
    let height = new_size.height;
    let _ = ExpanderTemplateSettings::set_content_height(&settings, height);
    let _ = ExpanderTemplateSettings::set_negative_content_height(&settings, -height);
}

fn raise_expander_event(expander: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(expander.clone()));
    events::raise_direct_event(expander, EventIndex(event), &mut args);
}

/// `Expander::OnIsExpandedPropertyChanged` (Expander.cpp:104-127).
fn on_is_expanded_property_changed(expander: &Strong<DependencyObject>) {
    let is_expanded = prop_bool(expander, PROP_EXPANDER_ISEXPANDED);
    if is_expanded {
        raise_expander_event(expander, EVENT_EXPANDER_EXPANDING);
    }
    update_expand_state(expander, true);
    if !is_expanded {
        raise_expander_event(expander, EVENT_EXPANDER_COLLAPSED);
    }
}

/// `Expander::UpdateExpandDirection` (Expander.cpp:134-146).
fn update_expand_direction(expander: &Strong<DependencyObject>, use_transitions: bool) {
    let state = match ExpandDirection::from_i64(prop_enum(expander, PROP_EXPANDER_EXPANDDIRECTION)) {
        ExpandDirection::Down => "Down",
        ExpandDirection::Up => "Up",
    };
    VisualStateManager::go_to_state(expander, state, use_transitions);
}

/// `Expander::UpdateExpandState` (Expander.cpp:148-183).
fn update_expand_state(expander: &Strong<DependencyObject>, use_transitions: bool) {
    let is_expanded = prop_bool(expander, PROP_EXPANDER_ISEXPANDED);
    let direction = ExpandDirection::from_i64(prop_enum(expander, PROP_EXPANDER_EXPANDDIRECTION));
    let state = match (is_expanded, direction) {
        (true, ExpandDirection::Down) => "ExpandDown",
        (true, ExpandDirection::Up) => "ExpandUp",
        (false, ExpandDirection::Down) => "CollapseUp",
        (false, ExpandDirection::Up) => "CollapseDown",
    };
    VisualStateManager::go_to_state(expander, state, use_transitions);
    if AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED)
        && let Some(peer) = FrameworkElementAutomationPeer::from_element(expander)
    {
        crate::layout_controls::expander_automation_peer::ExpanderAutomationPeer::raise_expand_collapse_automation_event(&peer, is_expanded);
    }
}

fn add_event_handler(
    expander: &Strong<DependencyObject>,
    event: u32,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    events::add_handler_record(expander, EventIndex(event), handler, ctx, release, false)
}

/// `Expander.Expanding += handler`.
pub fn add_expanding_handler(
    expander: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(expander, EVENT_EXPANDER_EXPANDING, handler, ctx, release)
}

/// `Expander.Collapsed += handler`.
pub fn add_collapsed_handler(
    expander: &Strong<DependencyObject>,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
) -> HandlerToken {
    add_event_handler(expander, EVENT_EXPANDER_COLLAPSED, handler, ctx, release)
}

/// Removes a handler added by one of the `add_*_handler` functions.
pub fn remove_handler(expander: &DependencyObject, token: HandlerToken) -> bool {
    events::remove_handler_record(expander, token).is_some()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Expander`.
pub struct Expander;

impl Expander {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &EXPANDER_VTABLE
    }

    /// Creates a collapsed `Expander` with no header or content.
    pub fn create() -> Strong<DependencyObject> {
        create_expander(TypeIndex(TYPE_EXPANDER))
    }

    /// Whether `object` is an `Expander`.
    pub fn is_expander(object: &DependencyObject) -> bool {
        is_expander(object)
    }

    /// `Expander.Header`.
    pub fn header(expander: &DependencyObject) -> Value {
        expander.get_value(PropertyIndex(PROP_EXPANDER_HEADER))
    }

    /// Sets `Expander.Header`.
    pub fn set_header(expander: &DependencyObject, header: Value) -> Result<(), PropertyError> {
        expander.set_value(PropertyIndex(PROP_EXPANDER_HEADER), header)
    }

    /// `Expander.HeaderTemplate`.
    pub fn header_template(expander: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match expander.get_value(PropertyIndex(PROP_EXPANDER_HEADERTEMPLATE)) {
            Value::Object(template) => Some(template),
            _ => None,
        }
    }

    /// Sets `Expander.HeaderTemplate`.
    pub fn set_header_template(
        expander: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        expander.set_value(
            PropertyIndex(PROP_EXPANDER_HEADERTEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// `Expander.HeaderTemplateSelector`.
    pub fn header_template_selector(expander: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match expander.get_value(PropertyIndex(PROP_EXPANDER_HEADERTEMPLATESELECTOR)) {
            Value::Object(selector) => Some(selector),
            _ => None,
        }
    }

    /// Sets `Expander.HeaderTemplateSelector`.
    pub fn set_header_template_selector(
        expander: &DependencyObject,
        selector: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        expander.set_value(
            PropertyIndex(PROP_EXPANDER_HEADERTEMPLATESELECTOR),
            selector.map_or(Value::Null, |selector| Value::Object(selector.clone())),
        )
    }

    /// `Expander.IsExpanded` (default false).
    pub fn is_expanded(expander: &DependencyObject) -> bool {
        prop_bool(expander, PROP_EXPANDER_ISEXPANDED)
    }

    /// Sets `Expander.IsExpanded`.
    pub fn set_is_expanded(
        expander: &DependencyObject,
        expanded: bool,
    ) -> Result<(), PropertyError> {
        expander.set_value(PropertyIndex(PROP_EXPANDER_ISEXPANDED), Value::Bool(expanded))
    }

    /// `Expander.ExpandDirection` (default `Down`).
    pub fn expand_direction(expander: &DependencyObject) -> ExpandDirection {
        ExpandDirection::from_i64(prop_enum(expander, PROP_EXPANDER_EXPANDDIRECTION))
    }

    /// Sets `Expander.ExpandDirection`.
    pub fn set_expand_direction(
        expander: &DependencyObject,
        direction: ExpandDirection,
    ) -> Result<(), PropertyError> {
        expander.set_value(
            PropertyIndex(PROP_EXPANDER_EXPANDDIRECTION),
            Value::Enum(direction as i64),
        )
    }

    /// `Expander.TemplateSettings`: the `ExpanderTemplateSettings` created with the control.
    pub fn template_settings(expander: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match expander.get_value(PropertyIndex(PROP_EXPANDER_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }

    /// `Expander.Content` (inherited from `ContentControl`).
    pub fn content(expander: &DependencyObject) -> Value {
        crate::content_control::ContentControl::content(expander)
    }

    /// Sets `Expander.Content`.
    pub fn set_content(expander: &DependencyObject, content: Value) -> Result<(), PropertyError> {
        crate::content_control::ContentControl::set_content(expander, content)
    }
}

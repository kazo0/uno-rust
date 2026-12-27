//! `Microsoft.UI.Xaml.Controls.Control`: the base of templated controls (TREE-01, RES-04,
//! TMPL-01, TMPL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Control_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (InvokeApplyTemplate / ApplyTemplate :1193-1400)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Control/Control.cs
//! Implements: Microsoft.UI.Xaml.Controls.Control
//!
//! Plan 04-08 extends the live-tree enter hook (`CControl::EnterImpl`): after the
//! FrameworkElement step (implicit style), a live control that supports built-in styles
//! (`!UserControl`) resolves its `DefaultStyleKey` through the generic-dictionary registry and
//! applies the style at `BaseSource::BuiltInStyle`, once per object (`m_fIsBuiltInStyleApplied`).
//! The StateTriggers initialisation (`CVisualStateManager2::InitializeStateTriggers`, forced)
//! ends the same hook (plan 04-11); a template applied while live initialises them too
//! (framework.cpp:1211-1217), before its TemplateBindings refresh and `OnApplyTemplate`.
//!
//! Plan 04-10 lands template application. `apply_template` (`CFrameworkElement::ApplyTemplate`)
//! is a no-op once the control has a template child; otherwise it takes the effective
//! `Template` (Local > Style > BuiltInStyle, the property store's precedence), rejects a
//! circular templated-parent chain (`E_INVALIDARG`) and a `TargetType` mismatch, runs the
//! recipe into a fresh template namescope, wires the root as the control's only visual child
//! (parent link, live-tree enter when live), attaches the recorded `TemplateBinding`s and only
//! then calls the class's `on_apply_template` hook (`OnApplyTemplate`). It runs lazily from the
//! first `MeasureCore` (`framework_element::invoke_apply_template`) or from an explicit
//! `Control::apply_template` call. A `Template` change removes the template child so the next
//! measure applies the new template.
//!
//! Plan 07-03 adds the [`ControlOverrides`] table (`OnRightTappedUnhandled`, raised after an
//! unhandled `RightTapped` by [`raise_right_tapped_unhandled`]) and the per-class `IsTabStop`
//! default through the `default_value` hook.
//!
//! `get_template_child` looks a name up in the control's template namescope
//! (`CControl::GetTemplateChild`, Control.cpp:277-293): a missing or empty name returns `None`,
//! and in strict mode records `TemplatePartMissing` (D-06). A deferred (`x:Load` /
//! `x:DeferLoadStrategy="Lazy"`) part is realized on lookup, and
//! `conditionally_get_template_part_and_update_visibility` leaves a hidden one unrealized.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_CONTROL_ISENABLEDCHANGED, PROP_CONTROL_ISENABLED, PROP_CONTROL_TEMPLATE, PROP_UIELEMENT_ISRIGHTTAPENABLED, PROP_UIELEMENT_ISTABSTOP,
    PROP_USERCONTROL_CONTENT, TYPE_CONTROL, TYPE_USERCONTROL,
};
use uno_props::events::{EventIndex, RoutedEventArgs};
use uno_props::diagnostics::{DiagnosticKind, record};
use uno_props::namescope;
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, Theme,
    Value,
};
use uno_types::{RectF, SizeF};

use crate::control_template::ControlTemplate;
use crate::event_manager::request_raise_loaded_on_next_tick;
use crate::framework_element::{FRAMEWORK_ELEMENT_VTABLE, framework_element_enter_tree};
use crate::framework_template::instantiate;
use crate::live_tree::{self, is_live};
use crate::template_binding_expression::{self, Subscription};
use crate::ui_element::{UIElement, is_ui_element};

/// Per-control template state (`CControl` members): the template child (WinUI keeps it as the
/// first and only visual child).
#[derive(Default)]
pub(crate) struct ControlData {
    pub(crate) template_child: Option<Strong<DependencyObject>>,
    /// `m_propertySubscriptions`: the TemplateBindings whose source is this control.
    pub(crate) template_bindings: Vec<Subscription>,
    /// A subclass's own state (`ItemsControl`'s items host), like `ContentPresenterData::extra`.
    pub(crate) extra: Option<Box<dyn std::any::Any>>,
    /// `CContentControl::m_pTemplatePresenter`: the template's ContentPresenter showing this
    /// control's content (ContentControl only; cleared with the template child).
    pub(crate) content_template_presenter: Option<uno_base::Weak<DependencyObject>>,
    /// `CControl::m_fSuppressIsEnabled` (CControl.h:289): a command that cannot execute holds
    /// `IsEnabled` at false (`SuppressIsEnabled`).
    pub(crate) suppress_is_enabled: bool,
}

/// Whether `control` suppresses its `IsEnabled` (`CControl::m_fSuppressIsEnabled`).
pub(crate) fn is_enabled_suppressed(control: &DependencyObject) -> bool {
    control.class_data::<ControlData, _>(|data| data.suppress_is_enabled).unwrap_or(false)
}

/// `CControl::SuppressIsEnabled` (Control.cpp:1541-1548): a change re-coerces `IsEnabled`
/// (and the controls below it). Like Uno's `Control.CoerceIsEnabled`, lifting the suppression
/// re-enables the control only when its parent passes down an enabled value.
pub(crate) fn suppress_is_enabled(control: &DependencyObject, suppress: bool) {
    let changed = control
        .class_data_mut::<ControlData, _>(|data| std::mem::replace(&mut data.suppress_is_enabled, suppress) != suppress)
        .unwrap_or(false);
    if changed {
        crate::ui_element::coerce_is_enabled(control, crate::ui_element::parent_is_enabled(control, None));
    }
}

pub(crate) static CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTROL),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_control),
    on_property_changed: Some(control_property_changed),
    drain_class_data: Some(control_drain_class_data),
    measure_override: Some(control_measure),
    arrange_override: Some(control_arrange),
    on_enter_tree: Some(control_enter_tree),
    for_each_child: Some(control_for_each_child),
    default_value: Some(control_default_value),
    ..ClassVTable::EMPTY
};

/// `IsTabStop`'s per-class default (`CControl.h:212/352`, reported through the property
/// metadata as `DependencyProperty.GetMetadata(type).DefaultValue`): true on `Control`, false on
/// `UserControl` (and `UIElement`/`FrameworkElement`, the generated default). An unset
/// `Foreground` falls back to the theme's `DefaultTextForegroundThemeBrush`
/// (`CCoreServices::GetDefaultInheritedPropertyValue`, xcpcore.cpp:1580-1590, `Control_Foreground`).
fn control_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_UIELEMENT_ISTABSTOP => Some(Value::Bool(!is_assignable_from(TypeIndex(TYPE_USERCONTROL), object.type_index()))),
        uno_meta::tables::PROP_CONTROL_FOREGROUND => crate::framework_element::default_text_foreground(object),
        _ => None,
    }
}

/// `Microsoft.UI.Xaml.DependencyPropertyChangedEventArgs`: the payload of
/// `Control.IsEnabledChanged` (`CIsEnabledChangedEventArgs`, IsEnabledChangedEventArgs.h).
#[derive(Clone, Debug)]
pub struct DependencyPropertyChangedEventArgs {
    property: PropertyIndex,
    old_value: Value,
    new_value: Value,
}

impl DependencyPropertyChangedEventArgs {
    /// `DependencyPropertyChangedEventArgs.Property`.
    pub fn property(&self) -> PropertyIndex {
        self.property
    }

    /// `DependencyPropertyChangedEventArgs.OldValue`.
    pub fn old_value(&self) -> &Value {
        &self.old_value
    }

    /// `DependencyPropertyChangedEventArgs.NewValue`.
    pub fn new_value(&self) -> &Value {
        &self.new_value
    }
}

/// `CControl::RaiseIsEnabledChangedEvent` (Control.cpp:821-835): queues `IsEnabledChanged` for an
/// effective change to `enabled`. The event manager holds the handlers of an element from the end
/// of its Enter to the end of its Leave (uielement.cpp:1418, 1838), so a control outside the live
/// tree or on its way in raises nothing.
pub(crate) fn raise_is_enabled_changed(control: &DependencyObject, enabled: bool) {
    let event = EventIndex(EVENT_CONTROL_ISENABLEDCHANGED);
    if !crate::event_manager::has_handler(control, event)
        || !live_tree::is_live_object(control)
        || live_tree::is_entering(control)
    {
        return;
    }
    let Some(control) = uno_base::Weak::from_ref(control).upgrade() else {
        return;
    };
    let mut args = RoutedEventArgs::new();
    args.set_payload(DependencyPropertyChangedEventArgs {
        property: PropertyIndex(PROP_CONTROL_ISENABLED),
        old_value: Value::Bool(!enabled),
        new_value: Value::Bool(enabled),
    });
    crate::event_manager::queue_event(&control, event, args);
}

/// `OnRightTappedUnhandled(e)`: called with the `RightTappedUnhandled` event's arguments.
pub type OnRightTappedUnhandledFn = fn(control: &Strong<DependencyObject>, args: &mut RoutedEventArgs);

/// The `Control` overridables that are not generic class-vtable hooks. A `None` slot inherits
/// the base class's; WinUI's base `Control::OnRightTappedUnhandled` does nothing.
pub struct ControlOverrides {
    pub on_right_tapped_unhandled: Option<OnRightTappedUnhandledFn>,
}

impl ControlOverrides {
    /// A table that overrides nothing.
    pub const NONE: ControlOverrides = ControlOverrides {
        on_right_tapped_unhandled: None,
    };
}

/// `CInputServices::RaiseRightTappedUnhandledEvent` (InputServices.cpp:2507-2553): after an
/// unhandled `RightTapped` on a right-tap-enabled `element`, the internal
/// `RightTappedUnhandled` event bubbles from it; each `Control` on the route gets
/// `OnRightTappedUnhandled` (Control_Partial.cpp:316-322) until one sets `Handled`.
pub(crate) fn raise_right_tapped_unhandled(element: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
    if !matches!(element.get_value(PropertyIndex(PROP_UIELEMENT_ISRIGHTTAPENABLED)), Value::Bool(true)) {
        return;
    }
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if is_control(&node) {
            Control::invoke_right_tapped_unhandled(&node, args);
            if args.handled() {
                return;
            }
        }
        current = node.parent();
    }
}

/// The children the inherited-property and theme walks follow: a templated control's template
/// root (its only visual child). Without this the theme walk could not reach instantiated
/// template members, so a theme flip would never re-resolve their `ThemeResource` references.
fn control_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Some(child) = template_child(object) {
        f(&child);
    }
}

fn create_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_control_with(type_index, &CONTROL_VTABLE)
}

/// Allocates a Control-shaped object with `vtable` (subclasses whose vtable chains here).
pub(crate) fn create_control_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(ControlData::default());
    object
}

/// Moves the template child into the release worklist.
pub(crate) fn control_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let child = object
        .class_data_mut::<ControlData, _>(|data| data.template_child.take())
        .flatten();
    if let Some(child) = child {
        out.push(child);
    }
}

/// Whether `object` is a `Control` (or derived).
pub(crate) fn is_control(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_CONTROL), object.type_index())
}

/// The control's template child (its only visual child once a template is applied).
pub(crate) fn template_child(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
    object
        .class_data::<ControlData, _>(|data| data.template_child.clone())
        .flatten()
}

/// `CControl::EnterImpl`: the FrameworkElement enter step first, then `ApplyBuiltInStyle` when
/// the control is live, supports built-in styles and has not had one applied yet.
pub(crate) fn control_enter_tree(element: &Strong<DependencyObject>) {
    framework_element_enter_tree(element);
    if !is_live(element) {
        return;
    }
    // `CControl::SupportsBuiltInStyles`: UserControl does not get a built-in style.
    if !is_assignable_from(TypeIndex(TYPE_USERCONTROL), element.type_index())
        && !uno_styling::Style::built_in_applied(element)
    {
        apply_built_in_style(element);
    }

    // `CVisualStateManager2::InitializeStateTriggers(this, true /*forceUpdate*/)` (Control.cpp:357).
    crate::visual_state_manager::initialize_state_triggers(element, true);
}

/// `CControl::ApplyBuiltInStyle`.
fn apply_built_in_style(element: &Strong<DependencyObject>) {
    // `CControl::ApplyBuiltInStyle` sets the flag even when no style is found.
    uno_styling::Style::mark_built_in_applied(element);
    crate::content_control::ensure_framework_default_styles();

    // Apply under the element's effective theme (WinUI's theme guard around ApplyBuiltInStyle).
    let theme = match uno_props::theming::effective_theme(element) {
        Theme::None => uno_styling::framework_theming::effective_base_theme(),
        theme => theme,
    };
    let high_contrast = uno_styling::framework_theming::high_contrast();
    let key = uno_styling::default_style_key(element);
    if let Some(Value::Object(style)) =
        uno_styling::get_built_in_style_for_key(&key, theme, high_contrast)
        && uno_styling::Style::is_style(&style)
        && let Ok(application) = uno_styling::Style::apply_with_source(
            &style,
            element,
            BaseSource::BuiltInStyle,
        )
    {
        crate::framework_element::attach_style_bindings(element, application);
    }
}

/// `CControl::OnPropertyChanged` for `Template`: drop the old template child (the next
/// measure applies the new template, framework.cpp `InvokeApplyTemplate`).
fn control_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    // `CControl` template-binding subscriptions follow their source properties.
    template_binding_expression::on_source_changed(object, change);
    // Uno `Control.OnIsEnabledChanged` (Control.cs:133-136): the cached peer re-reads its
    // automatic properties, raising `IsEnabled` when the coerced value changed (WinUI raises it
    // from the layout pass's `RaiseAutomaticPropertyChanges`).
    if change.property == PropertyIndex(PROP_CONTROL_ISENABLED)
        && let Some(control) = uno_base::Weak::from_ref(object).upgrade()
        && let Some(peer) = crate::automation::framework_element_automation_peer::cached_automation_peer(&control)
    {
        crate::automation::AutomationPeer::raise_automatic_property_changes(&peer, true);
    }
    if change.property == PropertyIndex(PROP_CONTROL_TEMPLATE) {
        remove_template_child(object);
        UIElement::invalidate_measure(object);
    }
}

/// Removes the template child: leaves the live tree, clears its parent link and the
/// control's template namescope.
fn remove_template_child(control: &DependencyObject) {
    let old = control
        .class_data_mut::<ControlData, _>(|data| {
            // `CContentControl::Invalidate`: the template presenter goes with the children.
            data.content_template_presenter = None;
            data.template_child.take()
        })
        .flatten();
    let Some(old) = old else {
        return;
    };
    // App code that runs while the old child leaves may apply the next template, which keeps its
    // bindings and names.
    template_binding_expression::clear(control);
    if is_live(&old) {
        live_tree::leave(&old);
    }
    old.set_parent(None);
    if template_child(control).is_none() {
        namescope::remove_template_name_scope(control);
    }
}

/// The first visual child (`get_ImplementationRoot`): the template root, or a `UserControl`'s
/// `Content` (`CUserControl::GetContent` is `GetFirstChildNoAddRef`, Control.cpp:1247-1258).
pub(crate) fn implementation_root(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    template_child(element).or_else(|| {
        if !is_assignable_from(TypeIndex(TYPE_USERCONTROL), element.type_index()) {
            return None;
        }
        match element.get_value(PropertyIndex(PROP_USERCONTROL_CONTENT)) {
            Value::Object(content) if is_ui_element(&content) => Some(content),
            _ => None,
        }
    })
}

/// `CFrameworkElement::MeasureOverride` default: the first visual child (the template root)
/// is measured with the available size and its desired size is returned.
pub(crate) fn control_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    match implementation_root(element) {
        Some(child) => {
            UIElement::measure(&child, available);
            UIElement::desired_size(&child)
        }
        None => SizeF::default(),
    }
}

/// `CFrameworkElement::ArrangeOverride` default: the template root fills the final rect.
fn control_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(child) = implementation_root(element) {
        UIElement::arrange(
            &child,
            RectF {
                x: 0.0,
                y: 0.0,
                width: final_size.width,
                height: final_size.height,
            },
        );
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// `AddTemplateChild`: `root` becomes the control's only visual child, entering the live tree
/// when the control is live.
pub(crate) fn add_template_child(control: &Strong<DependencyObject>, root: &Strong<DependencyObject>) {
    root.set_parent(Some(control));
    control.class_data_mut::<ControlData, _>(|data| data.template_child = Some(root.clone()));
    if is_live(control) {
        live_tree::enter(root);
        let _ = request_raise_loaded_on_next_tick();
        // framework.cpp:1211-1217: in the visual tree, the state triggers initialise now.
        crate::visual_state_manager::initialize_state_triggers(control, false);
    }
}

/// `CFrameworkElement::ApplyTemplate` + `InvokeApplyTemplate` for a control. Returns whether
/// visuals were added. See the module docs for the order. An `ItemsControl` left without
/// visuals gets its default `ItemsPresenter` (`CItemsControl::ApplyTemplate`).
pub(crate) fn apply_template(control: &Strong<DependencyObject>) -> Result<bool, PropertyError> {
    let added = apply_control_template(control)?;
    if !added
        && template_child(control).is_none()
        && crate::items_control::is_items_control(control)
    {
        return Ok(crate::items_control::add_default_presenter(control));
    }
    Ok(added)
}

fn apply_control_template(control: &Strong<DependencyObject>) -> Result<bool, PropertyError> {
    if template_child(control).is_some() {
        return Ok(false);
    }
    let Value::Object(template) = control.get_value(PropertyIndex(PROP_CONTROL_TEMPLATE)) else {
        return Ok(false);
    };
    if !ControlTemplate::is_control_template(&template) {
        return Ok(false);
    }

    // Circular check (framework.cpp:1322-1347): an ancestor templated parent that applies the
    // same template means the template instantiates itself. A templated parent with a local
    // Template (or a non-Control one) ends the check.
    let mut templated_parent = namescope::templated_parent(control);
    while let Some(parent) = templated_parent {
        if !is_control(&parent)
            || parent.read_local_value(PropertyIndex(PROP_CONTROL_TEMPLATE)) != LocalValue::Unset
        {
            break;
        }
        if let Value::Object(parent_template) =
            parent.get_value(PropertyIndex(PROP_CONTROL_TEMPLATE))
            && parent_template.ptr_eq(&template)
        {
            return Err(PropertyError::InvalidValue);
        }
        templated_parent = namescope::templated_parent(&parent);
    }

    // `ValidateTargetType` (framework.cpp:1350-1360). WinUI's `RadioMenuFlyoutItem` secretly
    // derives from `ToggleMenuFlyoutItem`, so the pinned Fluent
    // `DefaultRadioMenuFlyoutItemStyle` template is valid with
    // `TargetType="ToggleMenuFlyoutItem"` (RadioMenuFlyoutItem_themeresources.xaml:16); this port
    // follows the public base `MenuFlyoutItem` (Uno's choice), so accept that one pair.
    if let Some(target) = ControlTemplate::target_type(&template)
        && !is_assignable_from(target, control.type_index())
        && !(target.0 == uno_meta::tables::TYPE_TOGGLEMENUFLYOUTITEM
            && control.type_index().0 == uno_meta::tables::TYPE_RADIOMENUFLYOUTITEM)
    {
        return Err(PropertyError::TypeMismatch);
    }

    // A control subclass created without class data gets its template state now; one whose
    // class data is something else cannot host a template.
    if control.class_data::<ControlData, _>(|_| ()).is_none() {
        if control.has_class_data() {
            return Ok(false);
        }
        control.set_class_data(ControlData::default());
    }

    // Fresh template namescope for this instance.
    namescope::remove_template_name_scope(control);
    let Some(instance) = instantiate(&template, Some(control)) else {
        return Ok(false);
    };
    let root = instance.root;
    if !is_ui_element(&root) {
        return Err(PropertyError::TypeMismatch);
    }
    // T-04-29: a recipe that returns an element parented elsewhere is refused.
    if root.parent().is_some_and(|parent| !parent.ptr_eq(control)) {
        return Err(PropertyError::AlreadyParented);
    }

    add_template_child(control, &root);

    // `RefreshTemplateBindings(All)`: the recorded TemplateBindings attach and push their
    // values only now that the tree is wired (T-04-28), then `OnApplyTemplate` runs.
    for binding in instance.bindings {
        binding.attach(control);
    }
    if let Some(hook) = control.class().find_on_apply_template() {
        hook(control);
    }
    Ok(true)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Control`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Control;

impl Control {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CONTROL_VTABLE
    }

    /// Allocates a Control subclass instance of `type_index` with `vtable` (whose base chain
    /// reaches `Control`), with the control's template state installed.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        create_control_with(type_index, vtable)
    }

    /// `Control.Template`.
    pub fn template(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match control.get_value(PropertyIndex(PROP_CONTROL_TEMPLATE)) {
            Value::Object(template) => Some(template),
            _ => None,
        }
    }

    /// Sets `Control.Template` (local value).
    pub fn set_template(
        control: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_CONTROL_TEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// `FrameworkElement.ApplyTemplate()`: applies the template now if it has not been applied.
    /// Returns whether new visuals were added; a circular template chain or a `TargetType`
    /// mismatch is an error.
    pub fn apply_template(control: &Strong<DependencyObject>) -> Result<bool, PropertyError> {
        let added = apply_template(control)?;
        if added {
            UIElement::invalidate_measure(control);
        }
        Ok(added)
    }

    /// `InvokeRightTappedUnhandled` (Uno's internal entry the tests call): runs the nearest
    /// `ControlOverrides::on_right_tapped_unhandled` with `args`; the base does nothing.
    pub fn invoke_right_tapped_unhandled(control: &Strong<DependencyObject>, args: &mut RoutedEventArgs) {
        if let Some(hook) = control
            .class()
            .overrides_chain::<ControlOverrides>()
            .find_map(|table| table.on_right_tapped_unhandled)
        {
            hook(control, args);
        }
    }

    /// The template root, or `None` before the template is applied.
    pub fn template_root(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
        template_child(control)
    }

    /// `Control.GetTemplateChild(name)`: the named part of the applied template, or `None`.
    /// Names compare as exact, case-sensitive strings; a miss records `TemplatePartMissing` in
    /// strict mode and never panics.
    ///
    /// A part declared `x:Load="False"` / `x:DeferLoadStrategy="Lazy"` is realized and the real
    /// element returned (WinUI `GetNamedObject` realizes a `CDeferredElement`; Uno's
    /// `GetTemplateChild` goes through `FindName`, which converts an `ElementStub`).
    pub fn get_template_child(
        control: &DependencyObject,
        name: &str,
    ) -> Option<Strong<DependencyObject>> {
        let Some(found) = namescope::find_template_name(control, name) else {
            record(
                DiagnosticKind::TemplatePartMissing,
                control,
                None,
                name,
                "GetTemplateChild found no template part with this name",
            );
            return None;
        };
        if !crate::element_stub::ElementStub::is_element_stub(&found) {
            return Some(found);
        }
        crate::element_stub::ElementStub::materialize(&found).or(Some(found))
    }

    /// `ConditionallyGetTemplatePartAndUpdateVisibility` (Control_Partial.h:274-301): fetches
    /// the part when it should be `visible` or is not deferred (a hidden deferred part stays
    /// unrealized), then sets its `Visibility`. Returns the part when one was fetched.
    pub fn conditionally_get_template_part_and_update_visibility(
        control: &DependencyObject,
        name: &str,
        visible: bool,
    ) -> Option<Strong<DependencyObject>> {
        let element = if visible {
            Self::get_template_child(control, name)
        } else {
            // A hidden part that does not exist records no missing-part diagnostic.
            namescope::find_template_name(control, name)
                .filter(|found| !crate::element_stub::ElementStub::is_element_stub(found))
        }?;
        if is_ui_element(&element) {
            let _ = element.set_value(
                PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY),
                Value::Enum(if visible { 0 } else { 1 }),
            );
        }
        Some(element)
    }
}

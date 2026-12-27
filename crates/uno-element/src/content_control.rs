//! `Microsoft.UI.Xaml.Controls.ContentControl`: a Control with a logical `Content` child
//! (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentControl.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentControl_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentControl/ContentControl.cs
//! Implements: Microsoft.UI.Xaml.Controls.ContentControl
//!
//! `CContentControl::Content` (:224-310) calls `AddLogicalChild` before committing `m_content`,
//! so an already-parented or cyclic content is refused before the store changes. Here the
//! refusal runs in the vtable's `validate_set` hook (before the 02-09 store mutation): a
//! UIElement content that already has a different parent fails with
//! `PropertyError::AlreadyParented` (WinUI `CFrameworkElement::AddLogicalChild`, framework.cpp
//! :3140, `AG_E_MANAGED_ELEMENT_ASSOCIATED`), and content that is the host or one of its
//! ancestors fails with `PropertyError::Cycle`. The after-mutation `on_property_changed` hook
//! keeps maintaining the parent links: a UIElement content gets its weak parent set to the
//! ContentControl, and replacing it clears the old child's parent. Non-UIElement content (a
//! string) is stored in the property store with no parent link.
//!
//! Content is a logical child, not a visual child: before a template is applied the
//! ContentControl has no visual children (`VisualTreeHelper::get_children_count` is 0), as
//! in WinUI. It is still walked by Enter/Leave (`for_each_child`): a live host's UIElement
//! content enters the live tree when set and leaves when replaced. Once the template is
//! applied, the template's ContentPresenter (whose `Content` is template-bound to the control's)
//! becomes the content's parent and the template root is the control's only tree child.
//!
//! Plan 04-10 registers the ContentControl default style in the framework generic dictionary:
//! a code-built port of `generic.xaml:7145-7166` (`HorizontalContentAlignment=Left`,
//! `VerticalContentAlignment=Top`, and a `ControlTemplate` holding one `ContentPresenter`
//! whose `Content`, `ContentTemplate`, `Margin` (= `Padding`), `ContentTransitions`,
//! `HorizontalAlignment` (= `HorizontalContentAlignment`) and `VerticalAlignment`
//! (= `VerticalContentAlignment`) are `TemplateBinding`s). It applies through the 04-08
//! built-in style machinery when a ContentControl enters the live tree. Phase 6 replaces the
//! code-built entry with the real `generic.xaml` data.
//!
//! Plan 07-03 adds the `ContentControl` overridables `OnContentChanged`,
//! `OnContentTemplateChanged` and `OnContentTemplateSelectorChanged` (ContentControl_Partial.cpp
//! `OnPropertyChanged2`) as a [`ContentControlOverrides`] table on the class vtable's
//! `overrides` slot, called after the base property-change logic with the old and new values.
//! `ContentTemplateRoot` (`CContentControl::GetContentTemplateRoot`, ContentControl.cpp:556-569)
//! is the hosted child of the template presenter that registered itself through
//! `ConsiderContentPresenterForContentTemplateRoot` (ContentControl.cpp:548-554): the
//! ContentPresenter in this control's template whose `Content` equals the control's.
//!
//! WinUI gives `ContentControl` no automation peer of its own (`UIElement::
//! OnCreateAutomationPeerImpl` returns none and ContentControl does not override it), so the
//! peer walk descends through it to its template's peered elements.

use std::cell::Cell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTCONTROL_CONTENTTEMPLATE,
    PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR,
    PROP_CONTENTCONTROL_CONTENTTRANSITIONS, PROP_CONTENTPRESENTER_CONTENT,
    PROP_CONTENTPRESENTER_CONTENTTEMPLATE, PROP_CONTENTPRESENTER_CONTENTTRANSITIONS,
    PROP_CONTROL_HORIZONTALCONTENTALIGNMENT, PROP_CONTROL_PADDING, PROP_CONTROL_TEMPLATE,
    PROP_CONTROL_VERTICALCONTENTALIGNMENT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, TYPE_CONTENTCONTROL,
};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, Value,
};
use uno_styling::{ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};

use crate::content_presenter::ContentPresenter;
use crate::control::{CONTROL_VTABLE, control_drain_class_data, create_control_with};
use crate::control_template::ControlTemplate;
use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::event_manager::request_raise_loaded_on_next_tick;
use crate::live_tree::{self, is_live};
use crate::ui_element::{is_self_or_ancestor, is_ui_element};

pub(crate) static CONTENT_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTCONTROL),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_content_control),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(content_control_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_content_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_control_with(type_index, &CONTENT_CONTROL_VTABLE)
}

/// Shared Content/UserControl validation, called before any store mutation: refuses a UIElement
/// content that already has a different parent (`CFrameworkElement::AddLogicalChild`) or that is
/// the host itself or one of its ancestors. Non-UIElement values and other properties pass.
pub(crate) fn validate_content(
    object: &DependencyObject,
    property: PropertyIndex,
    content_property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if property != content_property {
        return Ok(());
    }
    let Value::Object(child) = value else {
        return Ok(());
    };
    if !is_ui_element(child) {
        return Ok(());
    }
    let Some(host) = Weak::from_ref(object).upgrade() else {
        return Ok(());
    };
    // A template's ContentPresenter takes over the content its templated parent was hosting
    // (the content is the presenter's visual child, the control's logical child). A content that
    // is leaving a part of the host's template may come back: the part has another child already.
    if child.parent().is_some_and(|parent| {
        !parent.ptr_eq(&host)
            && !uno_props::namescope::templated_parent(&host).is_some_and(|tp| tp.ptr_eq(&parent))
            && !(uno_props::namescope::templated_parent(&parent).is_some_and(|tp| tp.ptr_eq(&host))
                && !live_tree::children_of(&parent).iter().any(|other| other.ptr_eq(child)))
    }) {
        return Err(PropertyError::AlreadyParented);
    }
    if is_self_or_ancestor(&host, child) {
        return Err(PropertyError::Cycle);
    }
    Ok(())
}

pub(crate) fn content_control_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    validate_content(
        object,
        property,
        PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
        value,
    )
}

/// Shared Content/UserControl parent maintenance: clears the old UIElement child's parent
/// when it was this host, and sets the new UIElement child's parent to this host.
pub(crate) fn sync_content_parent(
    object: &DependencyObject,
    change: &PropertyChange,
    content_property: PropertyIndex,
) {
    if change.property != content_property {
        return;
    }
    let Some(host) = Weak::from_ref(object).upgrade() else {
        return;
    };
    if let Value::Object(old) = &change.old_value
        && is_ui_element(old)
        && old.parent().is_some_and(|parent| parent.ptr_eq(&host))
    {
        if is_live(old) {
            live_tree::leave(old);
        }
        // App code that ran while it left may have set it again.
        if object.get_value(content_property) != change.old_value {
            old.set_parent(None);
        }
    }
    // App code may have set another content since, here or in a part of the host's template. That
    // one has its parent already.
    if object.get_value(content_property) != change.new_value {
        return;
    }
    // A content the host's template presenter already took (the base hook pushed the
    // TemplateBinding first) keeps the presenter as its parent. The other way round, a template
    // part that takes its templated parent's content (`<Border Child="{TemplateBinding
    // Content}"/>` in SplitView's template) becomes its parent, as `validate_content` allows:
    // the layout dirty path follows the parent, so it must be the visual one.
    if let Value::Object(new) = &change.new_value
        && is_ui_element(new)
        && new.parent().is_none_or(|parent| {
            parent.ptr_eq(&host)
                || uno_props::namescope::templated_parent(&host).is_some_and(|tp| tp.ptr_eq(&parent))
        })
    {
        new.set_parent(Some(&host));
        if is_live(&host) {
            live_tree::enter(new);
            // A property hook cannot fail the set; without a queue the raise waits for the
            // next successful request.
            let _ = request_raise_loaded_on_next_tick();
        }
    }
}

/// Enumerates a content host's UIElement `content_property` value.
pub(crate) fn content_for_each_child(
    object: &DependencyObject,
    content_property: PropertyIndex,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Value::Object(content) = object.get_value(content_property)
        && is_ui_element(&content)
    {
        f(&content);
    }
}

pub(crate) fn content_control_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    // Once a template is applied the template root is the only live child (content is hosted
    // by its ContentPresenter), matching `live_tree::children_of`; the theme walk needs it to
    // reach the template's members.
    if let Some(child) = crate::control::template_child(object) {
        f(&child);
    } else {
        content_for_each_child(object, PropertyIndex(PROP_CONTENTCONTROL_CONTENT), f);
    }
}

fn content_control_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    sync_content_parent(
        object,
        change,
        PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
    );
    // `ContentControl::OnPropertyChanged2`: the On*Changed overridables run after the base logic.
    let pick: fn(&ContentControlOverrides) -> Option<OnContentPropertyChangedFn> =
        match change.property.0 {
            PROP_CONTENTCONTROL_CONTENT => |table| table.on_content_changed,
            PROP_CONTENTCONTROL_CONTENTTEMPLATE => |table| table.on_content_template_changed,
            PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR => {
                |table| table.on_content_template_selector_changed
            }
            _ => return,
        };
    let Some(control) = Weak::from_ref(object).upgrade() else {
        return;
    };
    // The hook is copied out first: no borrow is held while app code runs (T-07-04).
    if let Some(hook) = control
        .class()
        .overrides_chain::<ContentControlOverrides>()
        .find_map(pick)
    {
        hook(&control, &change.old_value, &change.new_value);
    }
}

/// `OnContentChanged(oldContent, newContent)`, `OnContentTemplateChanged(old, new)`,
/// `OnContentTemplateSelectorChanged(old, new)`.
pub type OnContentPropertyChangedFn =
    fn(control: &Strong<DependencyObject>, old_value: &Value, new_value: &Value);

/// The overridables of `ContentControl`. A `None` slot inherits the base class's; WinUI's base
/// implementations do nothing, so a subclass need not chain.
pub struct ContentControlOverrides {
    pub on_content_changed: Option<OnContentPropertyChangedFn>,
    pub on_content_template_changed: Option<OnContentPropertyChangedFn>,
    pub on_content_template_selector_changed: Option<OnContentPropertyChangedFn>,
}

impl ContentControlOverrides {
    /// A table that overrides nothing (subclasses name their slots and finish with
    /// `..ContentControlOverrides::NONE`).
    pub const NONE: ContentControlOverrides = ContentControlOverrides {
        on_content_changed: None,
        on_content_template_changed: None,
        on_content_template_selector_changed: None,
    };
}

/// `CContentPresenter::SetValue(Content)` -> `ConsiderContentPresenterForContentTemplateRoot`
/// (ContentControl.cpp:548-554): a presenter in `control`'s template whose content equals the
/// control's becomes the control's template presenter.
pub(crate) fn consider_content_presenter_for_content_template_root(
    control: &DependencyObject,
    presenter: &DependencyObject,
    content: &Value,
) {
    if !is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), control.type_index()) {
        return;
    }
    if &control.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)) == content {
        control.class_data_mut::<crate::control::ControlData, _>(|data| {
            data.content_template_presenter = Some(Weak::from_ref(presenter));
        });
    }
}

/// `HorizontalAlignment.Left` / `VerticalAlignment.Top`.
const ALIGNMENT_LEFT_OR_TOP: i64 = 0;

/// The `ContentControl` default template (`generic.xaml:7149-7157`).
fn content_control_default_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ContentPresenter::create();
    for (target, source) in [
        (PROP_CONTENTPRESENTER_CONTENT, PROP_CONTENTCONTROL_CONTENT),
        (PROP_CONTENTPRESENTER_CONTENTTEMPLATE, PROP_CONTENTCONTROL_CONTENTTEMPLATE),
        (PROP_FRAMEWORKELEMENT_MARGIN, PROP_CONTROL_PADDING),
        (PROP_CONTENTPRESENTER_CONTENTTRANSITIONS, PROP_CONTENTCONTROL_CONTENTTRANSITIONS),
        (PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_CONTROL_HORIZONTALCONTENTALIGNMENT),
        (PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_CONTROL_VERTICALCONTENTALIGNMENT),
    ] {
        cx.template_bind(&presenter, PropertyIndex(target), PropertyIndex(source));
    }
    presenter
}

thread_local! {
    static FRAMEWORK_STYLES_REGISTERED: Cell<bool> = const { Cell::new(false) };
}

/// Registers the code-built framework default styles (the ContentControl style of
/// `generic.xaml:7145-7166`) in the framework generic dictionary, once per thread.
pub(crate) fn ensure_framework_default_styles() {
    if FRAMEWORK_STYLES_REGISTERED.with(|flag| flag.replace(true)) {
        return;
    }
    let style = Style::create_for_target(TypeIndex(TYPE_CONTENTCONTROL));
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_CONTENTCONTROL),
        TemplateFactory::new(content_control_default_template),
    );
    let setters = Style::setters(&style);
    for (property, value) in [
        (
            PROP_CONTROL_HORIZONTALCONTENTALIGNMENT,
            Value::Enum(ALIGNMENT_LEFT_OR_TOP),
        ),
        (
            PROP_CONTROL_VERTICALCONTENTALIGNMENT,
            Value::Enum(ALIGNMENT_LEFT_OR_TOP),
        ),
        (PROP_CONTROL_TEMPLATE, Value::Object(template)),
    ] {
        let setter = Setter::create_with(PropertyIndex(property), value);
        let _ = SetterBaseCollection::add(&setters, &setter);
    }
    ResourceDictionary::insert(
        &uno_styling::framework_generic(),
        ResourceKey::type_key(TypeIndex(TYPE_CONTENTCONTROL)),
        Value::Object(style),
    );
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ContentControl`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ContentControl;

impl ContentControl {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CONTENT_CONTROL_VTABLE
    }

    /// Creates an empty ContentControl.
    pub fn create() -> Strong<DependencyObject> {
        create_content_control(TypeIndex(TYPE_CONTENTCONTROL))
    }

    /// The current `Content` value (default null).
    pub fn content(control: &DependencyObject) -> Value {
        control.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT))
    }

    /// Sets `Content` (`SetValue(ContentProperty, value)`).
    pub fn set_content(control: &DependencyObject, content: Value) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), content)
    }

    /// Sets `ContentTemplate`.
    pub fn set_content_template(
        control: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// `ContentControl.ContentTemplateRoot` (`CContentControl::GetContentTemplateRoot`): the
    /// hosted child of the template presenter showing this control's content (the realised
    /// DataTemplate root, the UIElement content or the implicit TextBlock), or `None` before
    /// the template is applied.
    pub fn content_template_root(control: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let presenter = control
            .class_data::<crate::control::ControlData, _>(|data| {
                data.content_template_presenter.as_ref().and_then(Weak::upgrade)
            })
            .flatten()?;
        crate::content_presenter::hosted_child(&presenter)
    }
}

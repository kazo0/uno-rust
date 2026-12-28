//! `Microsoft.UI.Xaml.Controls.ContentPresenter`: displays its `Content` with padding and
//! content alignment (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentPresenter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentPresenter_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentPresenter/ContentPresenter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentPresenter/ContentPresenter.crossruntime.cs
//! Implements: Microsoft.UI.Xaml.Controls.ContentPresenter
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs
//!
//! `MeasureOverride` (`ContentPresenter.cpp:831-865`) measures the first child with the combined
//! border/padding subtracted and adds the combined thickness to its desired size; with no child
//! the desired size is the combined thickness. `ArrangeOverride` (`ContentPresenter.cpp:867-925`)
//! computes the inner rect, sizes the child by `HorizontalContentAlignment`/
//! `VerticalContentAlignment` (Stretch uses the available size, otherwise the child's desired
//! size), aligns it with `CFrameworkElement::ComputeAlignmentOffset`, and arranges it.
//!
//! The visual child is the `Content` when it is a `UIElement`, or a generated `TextBlock` for
//! any other non-null content (`CContentPresenter::CreateDefaultContent`, ContentPresenter.cpp
//! :1156-1200; Uno `SetContentTemplateRootToPlaceholder`, ContentPresenter.cs:1044-1060). The
//! generated `TextBlock` binds `Text` to the content value's string form and copies
//! `HorizontalAlignment`/`VerticalAlignment`/`TextWrapping`/`MaxLines`/`TextAlignment` from the
//! presenter, and inherits the presenter's text formatting through the text-formatting family.
//! A non-UIElement `DependencyObject` content shows its type name, as `Content.ToString()` does.
//!
//! Inside a `ContentControl` template, `CContentPresenter::ApplyTemplate` (ContentPresenter.cpp
//! :565-640) template-binds a presenter's default, unbound `ContentTemplate` and `Content` to its
//! templated parent's; here that runs from the presenter's first `MeasureCore`
//! ([`apply_implicit_template_bindings`], plan 04-10). A UIElement content the templated parent
//! was hosting moves to the presenter. `ScrollContentPresenter` derives from this class and
//! reuses its content hosting.
//!
//! Plan 04-13 adds DataTemplate realisation (TMPL-05). The template is chosen in the order
//! `ContentTemplate` > `ContentTemplateSelector.SelectTemplate(content, presenter)` > an implicit
//! `DataTemplateKey` entry (a `DataTemplate` keyed by the content's type in the presenter's or
//! application's resources) > the default text/UIElement path (`CContentPresenter::GetTemplate`,
//! ContentPresenter.cpp:814-825, with the implicit key added by the 04-10 assumption delta). The
//! template is instantiated with the presenter as templated parent (`CFrameworkElement::
//! ApplyTemplate`), and the presenter's `DataContext` is its non-UIElement content
//! (`CContentPresenter::SetDataContext`, ContentPresenter.cpp:536-563), so the realised root
//! inherits the content as its DataContext. A content change that keeps the same template keeps
//! the realised tree and only moves the DataContext. Inside a ContentControl template the
//! presenter also template-binds `ContentTemplateSelector` (Uno's stand-in for WinUI's internal
//! `SelectedContentTemplate`, ContentPresenter.cs:637-644).

use std::any::Any;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, type_info};
use uno_meta::tables::{
    PROP_CONTENTPRESENTER_BACKGROUND, PROP_CONTENTPRESENTER_BACKGROUNDSIZING,
    PROP_CONTENTPRESENTER_BACKGROUNDTRANSITION, PROP_CONTENTPRESENTER_BORDERBRUSH,
    PROP_CONTENTPRESENTER_BORDERTHICKNESS, PROP_CONTENTPRESENTER_CORNERRADIUS,
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTCONTROL_CONTENTTEMPLATE,
    PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR, PROP_CONTENTPRESENTER_CONTENT,
    PROP_CONTENTPRESENTER_CONTENTTEMPLATE, PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR,
    PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT,
    PROP_CONTENTPRESENTER_MAXLINES, PROP_CONTENTPRESENTER_TEXTWRAPPING,
    PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_TEXTBLOCK_MAXLINES,
    PROP_TEXTBLOCK_TEXTWRAPPING, TYPE_CONTENTCONTROL, TYPE_CONTENTPRESENTER,
};
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, Theme,
    Value,
};
use uno_styling::ResourceKey;
use uno_types::{RectF, SizeF};

use crate::border::{helper_get_combined_thickness, helper_get_inner_rect};
use crate::content_control::validate_content;
use crate::data_template::DataTemplate;
use crate::data_template_selector::DataTemplateSelector;
use crate::event_manager::request_raise_loaded_on_next_tick;
use crate::framework_element::{FRAMEWORK_ELEMENT_VTABLE, compute_alignment_offset};
use crate::live_tree::{self, is_live};
use crate::text_block::TextBlock;
use crate::ui_element::{UIElement, is_ui_element};

/// `Microsoft.UI.Xaml.HorizontalAlignment.Stretch` / `VerticalAlignment.Stretch`.
const ALIGNMENT_STRETCH: i64 = 3;

/// Per-ContentPresenter state: the weak self-reference for parent maintenance, the hosted
/// visual child and a subclass slot (`ScrollContentPresenter`'s scroll state).
pub(crate) struct ContentPresenterData {
    pub(crate) self_weak: Weak<DependencyObject>,
    pub(crate) child: Option<Strong<DependencyObject>>,
    pub(crate) child_is_generated: bool,
    /// The DataTemplate the hosted child was realised from, if any.
    pub(crate) template: Option<Strong<DependencyObject>>,
    /// `OnApplyTemplate` has run for this presenter.
    pub(crate) applied: bool,
    /// Counts the calls of `update_hosted_child`.
    pub(crate) updates: u32,
    pub(crate) extra: Option<Box<dyn Any>>,
}

pub(crate) static CONTENT_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTPRESENTER),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_content_presenter),
    validate_set: Some(content_presenter_validate_set),
    on_property_changed: Some(content_presenter_property_changed),
    drain_class_data: Some(content_presenter_drain_class_data),
    for_each_child: Some(content_presenter_for_each_child),
    measure_override: Some(content_presenter_measure),
    arrange_override: Some(content_presenter_arrange),
    hit_test_local: Some(content_presenter_hit_test_local),
    record: Some(content_presenter_record),
    ..ClassVTable::EMPTY
};

/// The presenter's own chrome: Uno's `ContentPresenter` paints `Background`/`BorderBrush`/
/// `BorderThickness`/`CornerRadius` through `BorderHelper` into the same `BorderVisual` a
/// `Border` uses (`CContentPresenter` renders them as `CBorder` does). The thickness is
/// layout-rounded like `BorderHelper.UpdateBorderThickness`.
fn content_presenter_record(
    element: &DependencyObject,
    session: &mut dyn uno_gfx::DrawingSession,
    factory: &dyn uno_gfx::DrawingFactory,
) {
    let (left, top, right, bottom) = crate::border::element_border_thickness(element);
    let round = |value: f32| {
        f64::from(if crate::ui_element::use_layout_rounding(element) { UIElement::layout_round(element, value) } else { value })
    };
    let corner_radius = match element.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CORNERRADIUS)) {
        Value::Struct(uno_props::StructValue::CornerRadius(value)) => value,
        _ => uno_types::CornerRadius::default(),
    };
    let background_sizing = match element.get_value(PropertyIndex(PROP_CONTENTPRESENTER_BACKGROUNDSIZING)) {
        Value::Enum(value) => value,
        _ => 0,
    };
    crate::border::paint_border_box(
        element,
        PROP_CONTENTPRESENTER_BACKGROUND,
        PROP_CONTENTPRESENTER_BORDERBRUSH,
        (round(left), round(top), round(right), round(bottom)),
        corner_radius,
        background_sizing,
        session,
        factory,
    );
}

/// `CContentPresenter::HitTestLocalInternal` (ContentPresenter.cpp:1411): `CBorder`'s test over
/// the presenter's own `Background`/`BorderBrush`, so a template whose root is a presenter
/// (the Fluent Button) receives pointer input on its background.
// ponytail: tests the arranged rectangle, not Border's rounded box; a 4px corner radius is
// within a corner pixel or two. Share border.rs's rounded test when it takes the brush props.
fn content_presenter_hit_test_local(element: &DependencyObject, point: uno_types::PointF) -> bool {
    let has_brush = [PROP_CONTENTPRESENTER_BACKGROUND, uno_meta::tables::PROP_CONTENTPRESENTER_BORDERBRUSH]
        .into_iter()
        .any(|property| matches!(element.get_value(PropertyIndex(property)), Value::Object(_)));
    let size = UIElement::render_size(element);
    has_brush && point.x >= 0.0 && point.y >= 0.0 && point.x < size.width && point.y < size.height
}

fn create_content_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_content_presenter_with(type_index, &CONTENT_PRESENTER_VTABLE)
}

/// Allocates a ContentPresenter-shaped object with `vtable` (used by ScrollContentPresenter).
pub(crate) fn create_content_presenter_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(ContentPresenterData {
        self_weak: object.downgrade(),
        child: None,
        child_is_generated: false,
        template: None,
        applied: false,
        updates: 0,
        extra: None,
    });
    object
}

pub(crate) fn content_presenter_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    validate_content(
        object,
        property,
        PropertyIndex(PROP_CONTENTPRESENTER_CONTENT),
        value,
    )
}

pub(crate) fn content_presenter_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let child = object
        .class_data_mut::<ContentPresenterData, _>(|data| data.child.take())
        .flatten();
    if let Some(child) = child {
        out.push(child);
    }
}

/// Enumerates the hosted visual child (the UIElement content or the generated TextBlock).
pub(crate) fn content_presenter_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Some(child) = hosted_child(object) {
        f(&child);
    }
}

pub(crate) fn hosted_child(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    element
        .class_data::<ContentPresenterData, _>(|data| data.child.clone())
        .flatten()
}

/// The Content when it is a UIElement (the only content ScrollContentPresenter lays out, as
/// Uno's `Content is UIElement` check).
pub(crate) fn hosted_ui_element_content(
    element: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    match element.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENT)) {
        Value::Object(object) if is_ui_element(&object) => Some(object),
        _ => None,
    }
}

/// Runs `f` with the subclass extra state of a ContentPresenter-shaped object.
pub(crate) fn content_presenter_extra<T: Any, R>(
    object: &DependencyObject,
    f: impl FnOnce(&T) -> R,
) -> Option<R> {
    object.class_data::<ContentPresenterData, _>(|data| {
        data.extra
            .as_ref()
            .and_then(|extra| extra.downcast_ref::<T>())
            .map(f)
    })
    .flatten()
}

/// Mutates the subclass extra state of a ContentPresenter-shaped object.
pub(crate) fn content_presenter_extra_mut<T: Any, R>(
    object: &DependencyObject,
    f: impl FnOnce(&mut T) -> R,
) -> Option<R> {
    object.class_data_mut::<ContentPresenterData, _>(|data| {
        data.extra
            .as_mut()
            .and_then(|extra| extra.downcast_mut::<T>())
            .map(f)
    })
    .flatten()
}

/// Installs the subclass extra state of a ContentPresenter-shaped object.
pub(crate) fn set_content_presenter_extra<T: Any>(object: &DependencyObject, extra: T) {
    object.class_data_mut::<ContentPresenterData, _>(|data| {
        data.extra = Some(Box::new(extra));
    });
}

/// `Content.ToString()` for WinUI's default `TextBlock` binding: strings verbatim, numbers and
/// booleans in their invariant forms, a non-UIElement DependencyObject by its type name.
pub(crate) fn content_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(value) => if *value { "True" } else { "False" }.to_string(),
        Value::I32(value) => value.to_string(),
        Value::I64(value) => value.to_string(),
        Value::F64(value) => format!("{value}"),
        Value::Str(value) => value.to_string(),
        Value::Enum(value) => value.to_string(),
        Value::Object(object) => type_info(object.type_index())
            .map(|info| info.name().to_string())
            .unwrap_or_else(|| "DependencyObject".to_string()),
        Value::Struct(_) | Value::Foreign(_) => "System.Object".to_string(),
    }
}

/// WinUI `CreateDefaultContent` + Uno `SetContentTemplateRootToPlaceholder`: the generated
/// TextBlock for non-UIElement content.
fn create_default_text_block(
    presenter: &DependencyObject,
    content: &Value,
) -> Strong<DependencyObject> {
    let text_block = TextBlock::create();
    TextBlock::set_text(&text_block, Value::Str(Rc::from(content_text(content))))
        .expect("TextBlock.Text");
    let copy = |from: u32, to: u32| {
        let value = presenter.get_value(PropertyIndex(from));
        let _ = text_block.set_value(PropertyIndex(to), value);
    };
    copy(
        PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT,
        PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    );
    copy(
        PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT,
        PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    );
    copy(PROP_CONTENTPRESENTER_TEXTWRAPPING, PROP_TEXTBLOCK_TEXTWRAPPING);
    copy(PROP_CONTENTPRESENTER_MAXLINES, PROP_TEXTBLOCK_MAXLINES);
    text_block
}

/// `CContentPresenter::SetDataContext`: the DataContext is the content unless the content is
/// null or a UIElement, in which case the local DataContext is cleared so it inherits.
fn set_data_context(presenter: &DependencyObject, content: &Value) {
    let property = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    match content {
        Value::Null => {
            let _ = presenter.clear_value(property);
        }
        Value::Object(object) if is_ui_element(object) => {
            let _ = presenter.clear_value(property);
        }
        other => {
            let _ = presenter.set_value(property, other.clone());
        }
    }
}

/// An implicit `DataTemplateKey` entry: a `DataTemplate` keyed by `type_index` in the
/// element's or the application's resources (the 04-02 resolver).
fn implicit_data_template(
    element: &DependencyObject,
    type_index: TypeIndex,
) -> Option<Strong<DependencyObject>> {
    let theme = match uno_props::theming::effective_theme(element) {
        Theme::None => uno_styling::framework_theming::effective_base_theme(),
        theme => theme,
    };
    // ponytail: the implicit key shares `ResourceKey::Type` with implicit styles; only a
    // DataTemplate value counts. A dedicated DataTemplateKey variant if both ever collide.
    match uno_styling::lookup(
        element,
        &ResourceKey::type_key(type_index),
        theme,
        uno_styling::framework_theming::high_contrast(),
    ) {
        Some(Value::Object(template)) if DataTemplate::is_data_template(&template) => Some(template),
        _ => None,
    }
}

/// The template for `content`: `ContentTemplate`, then the selector, then the implicit key.
pub(crate) fn select_content_template(
    presenter: &DependencyObject,
    content: &Value,
) -> Option<Strong<DependencyObject>> {
    if let Value::Object(template) =
        presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATE))
        && DataTemplate::is_data_template(&template)
    {
        return Some(template);
    }
    if let Value::Object(selector) =
        presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR))
        && let Some(template) =
            DataTemplateSelector::select_template(&selector, content, Some(presenter))
    {
        return Some(template);
    }
    match content {
        Value::Object(object) if !is_ui_element(object) => {
            implicit_data_template(presenter, object.type_index())
        }
        _ => None,
    }
}

/// Instantiates `template` with the presenter as templated parent and returns its root, or
/// `None` when the template has no recipe or its root cannot be hosted.
fn realise_template(
    presenter: &Strong<DependencyObject>,
    template: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    uno_props::namescope::remove_template_name_scope(presenter);
    // The recorded TemplateBindings have no ControlData source here: a DataTemplate's
    // TemplateBinding resolves nothing (WinUI binds it to the presenter's own properties,
    // which carry no Content* sources), so they are dropped.
    let root = crate::framework_template::instantiate(template, Some(presenter))?.root;
    if !is_ui_element(&root) || root.parent().is_some_and(|parent| !parent.ptr_eq(presenter)) {
        return None;
    }
    Some(root)
}

/// Re-chooses the hosted child for the current `Content`, `ContentTemplate` and
/// `ContentTemplateSelector`, maintaining the live tree and the child's parent link.
fn update_hosted_child(presenter: &DependencyObject) {
    let Some(host) = presenter
        .class_data::<ContentPresenterData, _>(|data| data.self_weak.upgrade())
        .flatten()
    else {
        return;
    };
    let updates = || presenter.class_data::<ContentPresenterData, _>(|data| data.updates);
    presenter.class_data_mut::<ContentPresenterData, _>(|data| data.updates = data.updates.wrapping_add(1));
    let update = updates();
    let content = presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENT));
    // Uno `ContentPresenter.OnContentChanged` (ContentPresenter.cs:737-745): a Content bound to
    // the inherited DataContext must not become the DataContext, or the binding re-evaluates
    // against its own value and never settles (WinUI breaks the same recursion with
    // `m_bInOnApplyTemplate`, ContentPresenter.cpp:79-89). TemplateBindings are not Bindings.
    if uno_binding::get_binding_expression(presenter, PropertyIndex(PROP_CONTENTPRESENTER_CONTENT))
        .is_none_or(|expression| expression.is_explicitly_sourced())
    {
        set_data_context(presenter, &content);
    }
    let template = select_content_template(presenter, &content);
    let unchanged = presenter
        .class_data::<ContentPresenterData, _>(|data| {
            data.child.is_some()
                && match (&data.template, &template) {
                    (Some(old), Some(new)) => old.ptr_eq(new),
                    _ => false,
                }
        })
        .unwrap_or(false);
    // App code may set another content here, and also while the old child leaves. The newer call
    // has done everything then.
    if unchanged || updates() != update {
        return;
    }
    let old = presenter
        .class_data_mut::<ContentPresenterData, _>(|data| data.child.take())
        .flatten();
    if let Some(old) = old {
        if is_live(&old) {
            live_tree::leave(&old);
        }
        let hosted = presenter.class_data::<ContentPresenterData, _>(|data| data.child.clone()).flatten();
        if old.parent().is_some_and(|parent| parent.ptr_eq(&host))
            && !hosted.is_some_and(|hosted| hosted.ptr_eq(&old))
        {
            old.set_parent(None);
        }
        if updates() != update {
            return;
        }
    }

    let realised = template
        .as_ref()
        .and_then(|template| realise_template(&host, template));
    let (new_child, generated) = match (&realised, &content) {
        (Some(root), _) => (Some(root.clone()), false),
        (None, Value::Null) => (None, false),
        (None, Value::Object(object)) if is_ui_element(object) => (Some(object.clone()), false),
        (None, other) => (Some(create_default_text_block(presenter, other)), true),
    };
    let realised_from = realised.and(template);
    presenter.class_data_mut::<ContentPresenterData, _>(|data| {
        data.child = new_child.clone();
        data.child_is_generated = generated;
        data.template = realised_from;
    });

    if let Some(child) = new_child {
        child.set_parent(Some(&host));
        if is_live(&host) {
            live_tree::enter(&child);
            let _ = request_raise_loaded_on_next_tick();
        }
    }
    UIElement::invalidate_measure(presenter);
}

pub(crate) fn content_presenter_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_PRESENTER_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property == PropertyIndex(PROP_CONTENTPRESENTER_CONTENT)
        || change.property == PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATE)
        || change.property == PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR)
    {
        update_hosted_child(object);
    }
    // ContentPresenter.cpp:97-103: register with the templated parent ContentControl so it can
    // report its `ContentTemplateRoot`.
    if change.property == PropertyIndex(PROP_CONTENTPRESENTER_CONTENT)
        && let Some(templated_parent) = uno_props::namescope::templated_parent(object)
    {
        crate::content_control::consider_content_presenter_for_content_template_root(
            &templated_parent,
            object,
            &change.new_value,
        );
    }
    // The chrome geometry repaints (the brushes are linked through `brush_paint`).
    if change.property == PropertyIndex(PROP_CONTENTPRESENTER_BORDERTHICKNESS)
        || change.property == PropertyIndex(PROP_CONTENTPRESENTER_CORNERRADIUS)
        || change.property == PropertyIndex(PROP_CONTENTPRESENTER_BACKGROUNDSIZING)
    {
        UIElement::invalidate_render(object);
    }
    // Uno `ContentPresenter.OnBackgroundChanged` -> `BorderHelper.SetUpBrushTransitionIfAllowed`.
    crate::simple_transitions::on_background_changed(
        object,
        change,
        PROP_CONTENTPRESENTER_BACKGROUND,
        PROP_CONTENTPRESENTER_BACKGROUNDTRANSITION,
    );
}

fn horizontal_content_alignment(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT)) {
        Value::Enum(value) => value,
        _ => ALIGNMENT_STRETCH,
    }
}

fn vertical_content_alignment(element: &DependencyObject) -> i64 {
    match element.get_value(PropertyIndex(PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT)) {
        Value::Enum(value) => value,
        _ => ALIGNMENT_STRETCH,
    }
}

/// `CContentPresenter::MeasureOverride` (`ContentPresenter.cpp:831-865`).
pub(crate) fn content_presenter_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let combined = helper_get_combined_thickness(element);
    let Some(child) = hosted_child(element) else {
        return combined;
    };
    let child_available = SizeF {
        width: (available.width - combined.width).max(0.0),
        height: (available.height - combined.height).max(0.0),
    };
    UIElement::measure(&child, child_available);
    let desired = UIElement::desired_size(&child);
    SizeF {
        width: desired.width + combined.width,
        height: desired.height + combined.height,
    }
}

/// `CContentPresenter::ArrangeOverride` (`ContentPresenter.cpp:867-925`).
pub(crate) fn content_presenter_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(child) = hosted_child(element) {
        let inner = helper_get_inner_rect(
            element,
            SizeF {
                width: final_size.width,
                height: final_size.height,
            },
        );
        let available = SizeF {
            width: inner.width,
            height: inner.height,
        };
        let desired = UIElement::desired_size(&child);
        let ha = horizontal_content_alignment(element);
        let va = vertical_content_alignment(element);
        let content_size = SizeF {
            width: if ha == ALIGNMENT_STRETCH {
                available.width
            } else {
                desired.width
            },
            height: if va == ALIGNMENT_STRETCH {
                available.height
            } else {
                desired.height
            },
        };
        let (offset_x, offset_y) = compute_alignment_offset(ha, va, available, content_size);
        UIElement::arrange(
            &child,
            RectF {
                x: inner.x + offset_x,
                y: inner.y + offset_y,
                width: content_size.width,
                height: content_size.height,
            },
        );
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Whether `object` is a `ContentPresenter` (or derived).
pub(crate) fn is_content_presenter(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_CONTENTPRESENTER), object.type_index())
}

/// `CContentPresenter::ApplyTemplate` implicit bindings (ContentPresenter.cpp:580-631): a
/// presenter whose templated parent is a `ContentControl` template-binds its `ContentTemplate`
/// and `Content` when they are default and not already template-bound.
pub(crate) fn apply_implicit_template_bindings(presenter: &Strong<DependencyObject>) {
    let Some(templated_parent) = uno_props::namescope::templated_parent(presenter) else {
        return;
    };
    if !is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), templated_parent.type_index()) {
        return;
    }
    for (target, source) in [
        (
            PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR,
            PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR,
        ),
        (PROP_CONTENTPRESENTER_CONTENTTEMPLATE, PROP_CONTENTCONTROL_CONTENTTEMPLATE),
        (PROP_CONTENTPRESENTER_CONTENT, PROP_CONTENTCONTROL_CONTENT),
    ] {
        let target = PropertyIndex(target);
        let is_default = presenter.read_local_value(target) == LocalValue::Unset
            && presenter.base_value_source(target) == BaseSource::Default;
        if is_default && !crate::template_binding_expression::is_template_bound(presenter, target) {
            crate::template_binding_expression::attach(
                &templated_parent,
                presenter,
                target,
                PropertyIndex(source),
            );
        }
    }
}

/// `CContentPresenter::ApplyTemplate` tail (from the presenter's `MeasureCore`): the first time
/// the presenter has visuals, a subclass's `OnApplyTemplate` runs, once.
pub(crate) fn apply_template(presenter: &Strong<DependencyObject>) {
    apply_implicit_template_bindings(presenter);
    // ContentPresenter.cpp:633-634: while the presenter has no template child, ApplyTemplate
    // re-runs `SetDataContext`, so a null content drops a local DataContext and inherits.
    if hosted_child(presenter).is_none() {
        let content = presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENT));
        set_data_context(presenter, &content);
    }
    // Content set before the presenter was in its tree (an items container) chose its
    // template without the ancestors' resources; WinUI chooses at ApplyTemplate, so the
    // choice is made again once, now that the presenter is parented.
    let (applied, current) = presenter
        .class_data::<ContentPresenterData, _>(|data| (data.applied, data.template.clone()))
        .unwrap_or((true, None));
    if !applied {
        let content = presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENT));
        let chosen = select_content_template(presenter, &content);
        let same = match (&chosen, &current) {
            (Some(chosen), Some(current)) => chosen.ptr_eq(current),
            (None, None) => true,
            _ => false,
        };
        if !same {
            update_hosted_child(presenter);
        }
    }
    let first = presenter
        .class_data_mut::<ContentPresenterData, _>(|data| {
            let first = data.child.is_some() && !data.applied;
            data.applied |= first;
            first
        })
        .unwrap_or(false);
    if first {
        if let Some(hook) = presenter.class().find_on_apply_template() {
            hook(presenter);
        }
        // framework.cpp:1211-1217: a realised template root's state triggers initialise now.
        if is_live(presenter) {
            crate::visual_state_manager::initialize_state_triggers(presenter, false);
        }
    }
}

/// The realised template root (a DataTemplate instance), the VSM lookup root for state
/// triggers on a presenter.
pub(crate) fn realised_template_root(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    presenter
        .class_data::<ContentPresenterData, _>(|data| {
            data.template.as_ref().and(data.child.clone())
        })
        .flatten()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ContentPresenter`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ContentPresenter;

impl ContentPresenter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CONTENT_PRESENTER_VTABLE
    }

    /// Creates an empty ContentPresenter.
    pub fn create() -> Strong<DependencyObject> {
        create_content_presenter(TypeIndex(TYPE_CONTENTPRESENTER))
    }

    /// A ContentPresenter subclass instance of `type_index` with `vtable` (whose base chain
    /// reaches `ContentPresenter`).
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        create_content_presenter_with(type_index, vtable)
    }

    /// Sets `ContentTemplate`.
    pub fn set_content_template(
        presenter: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        presenter.set_value(
            PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// Sets `ContentTemplateSelector`.
    pub fn set_content_template_selector(
        presenter: &DependencyObject,
        selector: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        presenter.set_value(
            PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR),
            selector.map_or(Value::Null, |selector| Value::Object(selector.clone())),
        )
    }

    /// The current `Content` value (default null).
    pub fn content(presenter: &DependencyObject) -> Value {
        presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENT))
    }

    /// Sets `Content` (`SetValue(ContentProperty, value)`).
    pub fn set_content(presenter: &DependencyObject, content: Value) -> Result<(), PropertyError> {
        presenter.set_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENT), content)
    }

    /// The hosted visual child: the UIElement content or the generated TextBlock.
    pub fn child(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        hosted_child(presenter)
    }

    /// Whether the hosted child is the generated TextBlock for non-UIElement content.
    pub fn has_generated_text_block(presenter: &DependencyObject) -> bool {
        presenter
            .class_data::<ContentPresenterData, _>(|data| data.child_is_generated)
            .unwrap_or(false)
    }
}

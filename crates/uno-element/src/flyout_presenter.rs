//! `Microsoft.UI.Xaml.Controls.FlyoutPresenter`: the presenter a flyout shows its content in
//! (TREE-08, D-09, D-11).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutPresenter_partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/FlyoutPresenter.cs
//! Implements: Microsoft.UI.Xaml.Controls.FlyoutPresenter
//!
//! D-11: no `ControlTemplate`, default style or theme transition is required. The presenter is
//! a `ContentControl` whose measure and arrange host `Content` directly when no template is
//! applied; `IsDefaultShadowEnabled` is stored only (no shadow is drawn in this phase).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FLYOUTPRESENTER_ISDEFAULTSHADOWENABLED, TYPE_FLYOUTPRESENTER};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF};

use crate::content_control::{CONTENT_CONTROL_VTABLE, ContentControl, content_control_for_each_child};
use crate::control::{control_drain_class_data, create_control_with, template_child};
use crate::ui_element::{UIElement, is_ui_element};

pub(crate) static FLYOUT_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLYOUTPRESENTER),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_flyout_presenter),
    measure_override: Some(flyout_presenter_measure),
    arrange_override: Some(flyout_presenter_arrange),
    // `for_each_child` is not inherited through the vtable base chain, so the presenter
    // repeats `ContentControl`'s child walk; the control class data holds the template child.
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    on_create_automation_peer: Some(crate::flyout_presenter_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_flyout_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_control_with(type_index, &FLYOUT_PRESENTER_VTABLE)
}

/// `FlyoutPresenter::GetOwnerFlyout` (FlyoutPresenter_partial.cpp:149-162): the flyout whose popup
/// holds the presenter, open or not. The popup links to it weakly, as `m_wrFlyout` does.
pub(crate) fn owner_flyout(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    presenter
        .parent()
        .filter(|parent| crate::popup::is_popup(parent))
        .and_then(|popup| crate::popup::associated_flyout(&popup))
}

/// The presenter's only hosted child: the template root when a template is applied, else the
/// `ContentControl`'s `Content` (`CContentControl` before its template is applied).
fn hosted_child(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if let Some(child) = template_child(element) {
        return Some(child);
    }
    match ContentControl::content(element) {
        Value::Object(child) if is_ui_element(&child) => Some(child),
        _ => None,
    }
}

fn flyout_presenter_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let Some(child) = hosted_child(element) else {
        return SizeF::default();
    };
    UIElement::measure(&child, available);
    UIElement::desired_size(&child)
}

fn flyout_presenter_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(child) = hosted_child(element) {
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

/// Entry points for `Microsoft.UI.Xaml.Controls.FlyoutPresenter`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct FlyoutPresenter;

impl FlyoutPresenter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FLYOUT_PRESENTER_VTABLE
    }

    /// Creates an empty presenter.
    pub fn create() -> Strong<DependencyObject> {
        create_flyout_presenter(TypeIndex(TYPE_FLYOUTPRESENTER))
    }

    /// Whether `object` is a `FlyoutPresenter`.
    pub fn is_flyout_presenter(object: &DependencyObject) -> bool {
        uno_meta::metadata_api::is_assignable_from(
            TypeIndex(TYPE_FLYOUTPRESENTER),
            object.type_index(),
        )
    }

    /// `FlyoutPresenter.IsDefaultShadowEnabled` (default true; stored only in this phase).
    pub fn is_default_shadow_enabled(presenter: &DependencyObject) -> bool {
        matches!(
            presenter.get_value(PropertyIndex(PROP_FLYOUTPRESENTER_ISDEFAULTSHADOWENABLED)),
            Value::Bool(true)
        )
    }

    /// Sets `FlyoutPresenter.IsDefaultShadowEnabled`.
    pub fn set_is_default_shadow_enabled(
        presenter: &DependencyObject,
        enabled: bool,
    ) -> Result<(), uno_props::PropertyError> {
        presenter.set_value(
            PropertyIndex(PROP_FLYOUTPRESENTER_ISDEFAULTSHADOWENABLED),
            Value::Bool(enabled),
        )
    }
}

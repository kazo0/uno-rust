//! `Microsoft.UI.Xaml.Controls.ItemsPresenter`: lays out the items panel with an optional
//! header and footer and its own padding (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ItemsPresenter.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ItemsControl/ItemsPresenter.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemsPresenter
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsPresenter.cs
//!
//! WinUI's core `CItemsPresenter::MeasureOverride`/`ArrangeOverride` (`ItemsPresenter.cpp
//! :216-290`) are a pass-through to the first child; the real stacking lives in the template's
//! Grid. Uno's managed `ItemsPresenter` (`ItemsPresenter.cs:360-425`) ports that template logic
//! directly: it stacks `HeaderContentControl`, the items panel and `FooterContentControl` along
//! the panel's physical orientation (`PhysicalOrientation`, defaulting to Horizontal), measures
//! every child with the unpadded size, and arranges them with the padding offset. The items
//! panel stretches to leave room for the footer (`finalSize - footer - offset`). This file ports
//! Uno's layout math.
//!
//! `Header`/`Footer` are hosted by `ContentPresenter` children (`header_host`/`footer_host`)
//! rather than `ContentControl`s: a `ContentPresenter` has the same single-child layout path.
//! `HeaderTemplate`/`FooterTemplate` become the hosts' `ContentTemplate` (plan 04-13). Snap
//! points (`IScrollSnapPointsInfo`) are Phase 7, so the `PanelIsScrollSpInfo` guard is always
//! false here.
//!
//! The `ItemsControl` coupling (plan 04-13): on its first measure a presenter whose templated
//! parent is an `ItemsControl` registers with it (`CItemsControl::RegisterItemsPresenter`, first
//! presenter wins) and the control loads its `ItemsPanel` into it through
//! [`ItemsPresenter::set_items_panel`].

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_ITEMSPRESENTER_FOOTER, PROP_ITEMSPRESENTER_FOOTERTEMPLATE,
    PROP_ITEMSPRESENTER_HEADER, PROP_ITEMSPRESENTER_HEADERTEMPLATE,
    PROP_CONTENTPRESENTER_CONTENTTEMPLATE, PROP_ITEMSPRESENTER_PADDING,
    PROP_STACKPANEL_ORIENTATION,
    PROP_VARIABLESIZEDWRAPGRID_ORIENTATION, TYPE_ITEMSPRESENTER, TYPE_STACKPANEL,
    TYPE_VARIABLESIZEDWRAPGRID,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};
use uno_types::{RectF, SizeF};

use crate::border::element_padding;
use crate::content_presenter::ContentPresenter;
use crate::event_manager::request_raise_loaded_on_next_tick;
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::live_tree::{self, is_live};
use crate::ui_element::UIElement;

/// `Microsoft.UI.Xaml.Controls.Orientation` enum values.
const ORIENTATION_VERTICAL: i64 = 0;
const ORIENTATION_HORIZONTAL: i64 = 1;

/// Per-ItemsPresenter state: the header/footer content hosts and the items panel.
struct ItemsPresenterData {
    self_weak: Weak<DependencyObject>,
    header_host: Option<Strong<DependencyObject>>,
    footer_host: Option<Strong<DependencyObject>>,
    items_panel: Option<Strong<DependencyObject>>,
}

pub(crate) static ITEMS_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSPRESENTER),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_items_presenter),
    on_property_changed: Some(items_presenter_property_changed),
    drain_class_data: Some(items_presenter_drain_class_data),
    for_each_child: Some(items_presenter_for_each_child),
    measure_override: Some(items_presenter_measure),
    arrange_override: Some(items_presenter_arrange),
    ..ClassVTable::EMPTY
};

fn create_items_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ITEMS_PRESENTER_VTABLE);
    // Uno `CreateHeaderAndFooter` (ItemsPresenter.cs:225-256): the header and footer content
    // hosts exist from the start, with null content until Header/Footer is set.
    let header_host = ContentPresenter::create();
    let footer_host = ContentPresenter::create();
    header_host.set_parent(Some(&object));
    footer_host.set_parent(Some(&object));
    object.set_class_data(ItemsPresenterData {
        self_weak: object.downgrade(),
        header_host: Some(header_host),
        footer_host: Some(footer_host),
        items_panel: None,
    });
    object
}

fn items_presenter_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    if let Some((header, panel, footer)) =
        object.class_data_mut::<ItemsPresenterData, _>(|data| {
            (
                data.header_host.take(),
                data.items_panel.take(),
                data.footer_host.take(),
            )
        })
    {
        for element in [header, panel, footer].into_iter().flatten() {
            if !out.iter().any(|existing| existing.ptr_eq(&element)) {
                out.push(element);
            }
        }
    }
}

/// Uno child order (ItemsPresenter.cs:199-211): header, panel, footer.
fn items_presenter_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Some(header) = ItemsPresenter::header_host(object) {
        f(&header);
    }
    if let Some(panel) = ItemsPresenter::items_panel(object) {
        f(&panel);
    }
    if let Some(footer) = ItemsPresenter::footer_host(object) {
        f(&footer);
    }
}

fn update_host_content(
    presenter: &DependencyObject,
    host: Option<Strong<DependencyObject>>,
    content: Value,
) {
    if let Some(host) = host {
        let _ = ContentPresenter::set_content(&host, content);
    }
    UIElement::invalidate_measure(presenter);
}

fn update_host_template(
    presenter: &DependencyObject,
    host: Option<Strong<DependencyObject>>,
    template: &Value,
) {
    if let Some(host) = host {
        let _ = host.set_value(
            PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATE),
            template.clone(),
        );
    }
    UIElement::invalidate_measure(presenter);
}

/// Whether `object` is an `ItemsPresenter` (sealed).
pub(crate) fn is_items_presenter(object: &DependencyObject) -> bool {
    object.type_index() == TypeIndex(TYPE_ITEMSPRESENTER)
}

/// `ItemsPresenter` apply step (`ItemsPresenter::OnApplyTemplate` + `CItemsControl::
/// RegisterItemsPresenter`): the first time, a presenter templated by an `ItemsControl` gets
/// that control's items panel.
pub(crate) fn apply_template(presenter: &Strong<DependencyObject>) {
    if ItemsPresenter::items_panel(presenter).is_some() {
        return;
    }
    if let Some(owner) = uno_props::namescope::templated_parent(presenter)
        && crate::items_control::is_items_control(&owner)
    {
        crate::items_control::attach_presenter(&owner, presenter);
    }
}

fn items_presenter_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ITEMS_PRESENTER_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    match change.property.0 {
        PROP_ITEMSPRESENTER_HEADER => {
            update_host_content(
                object,
                ItemsPresenter::header_host(object),
                change.new_value.clone(),
            );
        }
        PROP_ITEMSPRESENTER_FOOTER => {
            update_host_content(
                object,
                ItemsPresenter::footer_host(object),
                change.new_value.clone(),
            );
        }
        PROP_ITEMSPRESENTER_HEADERTEMPLATE => {
            update_host_template(object, ItemsPresenter::header_host(object), &change.new_value);
        }
        PROP_ITEMSPRESENTER_FOOTERTEMPLATE => {
            update_host_template(object, ItemsPresenter::footer_host(object), &change.new_value);
        }
        PROP_ITEMSPRESENTER_PADDING => UIElement::invalidate_measure(object),
        _ => {}
    }
}

fn padding(element: &DependencyObject) -> (f32, f32, f32, f32) {
    element_padding(element)
}

/// Uno `ItemsPresenter.Orientation` (ItemsPresenter.cs:28-29): the items panel's physical
/// orientation, defaulting to Horizontal when the panel has none.
fn is_horizontal(element: &DependencyObject) -> bool {
    let Some(panel) = ItemsPresenter::items_panel(element) else {
        return true;
    };
    let orientation = if is_assignable_from(TypeIndex(TYPE_STACKPANEL), panel.type_index()) {
        match panel.get_value(PropertyIndex(PROP_STACKPANEL_ORIENTATION)) {
            Value::Enum(value) => value,
            _ => ORIENTATION_VERTICAL,
        }
    } else if is_assignable_from(TypeIndex(TYPE_VARIABLESIZEDWRAPGRID), panel.type_index()) {
        match panel.get_value(PropertyIndex(PROP_VARIABLESIZEDWRAPGRID_ORIENTATION)) {
            Value::Enum(value) => value,
            _ => ORIENTATION_VERTICAL,
        }
    } else {
        return true;
    };
    orientation == ORIENTATION_HORIZONTAL
}

/// Uno `ItemsPresenter.MeasureOverride` (ItemsPresenter.cs:360-425): stacks header, panel and
/// footer along the orientation axis. Uno computes an infinite available size for header/footer
/// but passes `unpaddedSize` to every child; the port keeps that behaviour.
fn items_presenter_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let (left, top, right, bottom) = padding(element);
    let unpadded = SizeF {
        width: available.width - left - right,
        height: available.height - top - bottom,
    };
    let horizontal = is_horizontal(element);
    let mut desired = SizeF::default();
    let panel = ItemsPresenter::items_panel(element);
    let views = [
        ItemsPresenter::header_host(element),
        panel.clone(),
        ItemsPresenter::footer_host(element),
    ];
    for view in views.into_iter().flatten() {
        UIElement::measure(&view, unpadded);
        let measured = UIElement::desired_size(&view);
        let is_panel = panel.as_ref().is_some_and(|p| p.ptr_eq(&view));
        if horizontal {
            // `PanelIsScrollSpInfo` is false until Phase 7 snap points.
            let _ = is_panel;
            desired.width += measured.width;
            desired.height = desired.height.max(measured.height);
        } else {
            desired.height += measured.height;
            desired.width = desired.width.max(measured.width);
        }
    }
    SizeF {
        width: desired.width + left + right,
        height: desired.height + top + bottom,
    }
}

/// Uno `ItemsPresenter.ArrangeOverride` (ItemsPresenter.cs:300-358).
fn items_presenter_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let horizontal = is_horizontal(element);
    let (left, top, right, bottom) = padding(element);
    let unpadded = SizeF {
        width: final_size.width - left - right,
        height: final_size.height - top - bottom,
    };
    let mut child_rect = RectF {
        x: left,
        y: top,
        width: 0.0,
        height: 0.0,
    };
    let mut previous_child_size = 0.0f32;
    let panel = ItemsPresenter::items_panel(element);
    let footer = ItemsPresenter::footer_host(element);
    let views = [
        ItemsPresenter::header_host(element),
        panel.clone(),
        footer.clone(),
    ];
    for view in views.into_iter().flatten() {
        let desired = UIElement::desired_size(&view);
        let is_panel = panel.as_ref().is_some_and(|p| p.ptr_eq(&view));
        if horizontal {
            child_rect.x += previous_child_size;
            child_rect.width = desired.width;
            child_rect.height = unpadded.height.max(desired.height);
            if is_panel {
                let footer_width = footer
                    .as_ref()
                    .map_or(0.0, |host| UIElement::desired_size(host).width);
                child_rect.width = child_rect
                    .width
                    .max(final_size.width - footer_width - child_rect.x);
            }
            previous_child_size = child_rect.width;
        } else {
            child_rect.y += previous_child_size;
            child_rect.height = desired.height;
            child_rect.width = unpadded.width.max(desired.width);
            if is_panel {
                let footer_height = footer
                    .as_ref()
                    .map_or(0.0, |host| UIElement::desired_size(host).height);
                child_rect.height = child_rect
                    .height
                    .max(final_size.height - footer_height - child_rect.y);
            }
            previous_child_size = child_rect.height;
        }
        UIElement::arrange(&view, child_rect);
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsPresenter`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ItemsPresenter;

impl ItemsPresenter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_PRESENTER_VTABLE
    }

    /// Creates an ItemsPresenter with its header/footer hosts and no items panel.
    pub fn create() -> Strong<DependencyObject> {
        create_items_presenter(TypeIndex(TYPE_ITEMSPRESENTER))
    }

    /// Sets the items panel (`ItemsPresenter.SetItemsPanel`, ItemsPresenter.cs:190-218), the
    /// counterpart of `ItemsControl` placing its panel between the header and footer hosts.
    pub fn set_items_panel(
        presenter: &DependencyObject,
        panel: Option<Strong<DependencyObject>>,
    ) {
        let Some(host) = presenter
            .class_data::<ItemsPresenterData, _>(|data| data.self_weak.upgrade())
            .flatten()
        else {
            return;
        };
        let old = presenter
            .class_data_mut::<ItemsPresenterData, _>(|data| data.items_panel.take())
            .flatten();
        if let Some(old) = old {
            if is_live(&old) {
                live_tree::leave(&old);
            }
            if old.parent().is_some_and(|parent| parent.ptr_eq(&host)) {
                old.set_parent(None);
            }
        }
        presenter.class_data_mut::<ItemsPresenterData, _>(|data| {
            data.items_panel = panel.clone();
        });
        if let Some(panel) = panel {
            panel.set_parent(Some(&host));
            if is_live(&host) {
                live_tree::enter(&panel);
                let _ = request_raise_loaded_on_next_tick();
            }
        }
        UIElement::invalidate_measure(presenter);
    }

    /// The items panel set by `set_items_panel`, if any.
    pub fn items_panel(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        presenter
            .class_data::<ItemsPresenterData, _>(|data| data.items_panel.clone())
            .flatten()
    }

    /// The `Header` content host (a ContentPresenter).
    pub fn header_host(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        presenter
            .class_data::<ItemsPresenterData, _>(|data| data.header_host.clone())
            .flatten()
    }

    /// The `Footer` content host (a ContentPresenter).
    pub fn footer_host(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        presenter
            .class_data::<ItemsPresenterData, _>(|data| data.footer_host.clone())
            .flatten()
    }
}

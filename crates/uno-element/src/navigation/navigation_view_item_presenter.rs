//! `Microsoft.UI.Xaml.Controls.Primitives.NavigationViewItemPresenter`: the presenter inside a
//! NavigationViewItem's template (`CTRL-03`).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemPresenter.cpp
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemPresenter.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItemPresenter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItemPresenter.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.NavigationViewItemPresenter
//!
//! The presenter is a `ContentControl` carrying `Icon`, `InfoBadge` and its read-only
//! `TemplateSettings` (the icon column width). `OnApplyTemplate` looks up
//! `PresenterContentRootGrid`, `InfoBadgePresenter` and `ExpandCollapseChevron`, restores the
//! compact-pane length the presenter last saw, and updates its margin. The item drives the
//! presenter's visual states (`PointerStates`, `DisabledStates`, `IconStates`, ...); the
//! presenter itself implements `UpdateCompactPaneLength`, `UpdateContentLeftIndentation` and
//! `UpdateClosedCompactVisualState` (`NavigationViewItemPresenter.cpp:264-305`).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_NAVIGATIONVIEWITEMPRESENTER_TEMPLATESETTINGS,
    PROP_NAVIGATIONVIEWITEMPRESENTER_ICON, PROP_NAVIGATIONVIEWITEMPRESENTER_INFOBADGE,
    TYPE_CONTENTPRESENTER, TYPE_FRAMEWORKELEMENT, TYPE_GRID, TYPE_NAVIGATIONVIEWITEMPRESENTER,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::Thickness;

use crate::content_control::{
    CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set,
};
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::navigation::navigation_view_item_presenter_template_settings::NavigationViewItemPresenterTemplateSettings;
use crate::visual_state_manager::VisualStateManager;

pub(crate) static NAVIGATION_VIEW_ITEM_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_navigation_view_item_presenter),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(presenter_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(presenter_on_apply_template),
    ..ClassVTable::EMPTY
};

/// The template parts the presenter looks up (`NavigationViewItemPresenter.cpp:13-16`).
#[derive(Default)]
struct PresenterParts {
    content_grid: Option<Weak<DependencyObject>>,
    info_badge_presenter: Option<Weak<DependencyObject>>,
    expand_collapse_chevron: Option<Weak<DependencyObject>>,
}

/// Per-presenter state (`NavigationViewItemPresenter` members).
#[derive(Default)]
struct PresenterData {
    parts: PresenterParts,
    /// `m_leftIndentation`: the content grid's left margin (depth indentation).
    left_indentation: f64,
    /// `m_compactPaneLengthValue`: the last compact pane length applied.
    compact_pane_length: f64,
}

fn create_navigation_view_item_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    let presenter = create_control_with(type_index, &NAVIGATION_VIEW_ITEM_PRESENTER_VTABLE);
    let settings = NavigationViewItemPresenterTemplateSettings::create();
    let _ = presenter.set_value_internal(
        PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_TEMPLATESETTINGS),
        Value::Object(settings),
    );
    presenter.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(PresenterData::default()));
    });
    presenter
}

fn with_data<R>(
    presenter: &DependencyObject,
    f: impl FnOnce(&PresenterData) -> R,
) -> Option<R> {
    presenter
        .class_data::<ControlData, _>(|data| {
            data.extra
                .as_ref()
                .and_then(|extra| extra.downcast_ref::<PresenterData>())
                .map(f)
        })
        .flatten()
}

fn with_data_mut<R>(
    presenter: &DependencyObject,
    f: impl FnOnce(&mut PresenterData) -> R,
) -> Option<R> {
    presenter
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<PresenterData>())
                .map(f)
        })
        .flatten()
}

fn template_part(
    presenter: &Strong<DependencyObject>,
    name: &str,
    expected: u32,
) -> Option<Weak<DependencyObject>> {
    let child = crate::control::Control::get_template_child(presenter, name)?;
    if uno_meta::metadata_api::is_assignable_from(TypeIndex(expected), child.type_index()) {
        Some(child.downgrade())
    } else {
        None
    }
}

fn presenter_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    if change.property == PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_ICON)
        && let Some(presenter) = Weak::from_ref(object).upgrade()
    {
        crate::navigation::refresh_item_visual_state(&presenter);
    }
}

fn presenter_on_apply_template(presenter: &Strong<DependencyObject>) {
    let parts = PresenterParts {
        content_grid: template_part(presenter, "PresenterContentRootGrid", TYPE_GRID),
        info_badge_presenter: template_part(presenter, "InfoBadgePresenter", TYPE_CONTENTPRESENTER),
        expand_collapse_chevron: template_part(presenter, "ExpandCollapseChevron", TYPE_FRAMEWORKELEMENT),
    };
    let compact_pane_length = with_data(presenter, |data| data.compact_pane_length).unwrap_or(0.0);
    with_data_mut(presenter, |data| data.parts = parts);
    // Restore the icon column width the presenter last saw (`OnApplyTemplate`, :71-78).
    NavigationViewItemPresenter::update_compact_pane_length(presenter, compact_pane_length, true);
    NavigationViewItemPresenter::update_margin(presenter);
    if let Some(item) = crate::navigation::find_item_ancestor(presenter) {
        crate::navigation::navigation_view_item::update_visual_state(&item, false);
    }
}

/// Entry points for
/// `Microsoft.UI.Xaml.Controls.Primitives.NavigationViewItemPresenter`.
pub struct NavigationViewItemPresenter;

impl NavigationViewItemPresenter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_VIEW_ITEM_PRESENTER_VTABLE
    }

    /// Creates an empty presenter with its `TemplateSettings` object.
    pub fn create() -> Strong<DependencyObject> {
        create_navigation_view_item_presenter(TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER))
    }

    /// `Icon`.
    pub fn icon(presenter: &DependencyObject) -> Value {
        presenter.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_ICON))
    }

    /// Writes `Icon` (the owning item propagates its `Icon` to the presenter).
    pub fn set_icon(presenter: &DependencyObject, icon: Value) -> Result<(), PropertyError> {
        presenter.set_value(PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_ICON), icon)
    }

    /// `InfoBadge`.
    pub fn info_badge(presenter: &DependencyObject) -> Value {
        presenter.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_INFOBADGE))
    }

    /// Writes `InfoBadge`.
    pub fn set_info_badge(presenter: &DependencyObject, badge: Value) -> Result<(), PropertyError> {
        presenter.set_value(PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_INFOBADGE), badge)
    }

    /// `TemplateSettings`: the presenter's icon widths.
    pub fn template_settings(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match presenter.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }

    /// `UpdateCompactPaneLength(compactPaneLength, shouldUpdate)` (:279-291): stores the length
    /// and, when asked, sets the `TemplateSettings` icon widths (`IconWidth` = the length,
    /// `SmallerIconWidth` = `max(0, length - 8)`).
    pub fn update_compact_pane_length(
        presenter: &DependencyObject,
        compact_pane_length: f64,
        should_update: bool,
    ) {
        with_data_mut(presenter, |data| data.compact_pane_length = compact_pane_length);
        if !should_update {
            return;
        }
        if let Some(settings) = Self::template_settings(presenter) {
            let _ = NavigationViewItemPresenterTemplateSettings::set_icon_width(
                &settings,
                compact_pane_length,
            );
            let _ = NavigationViewItemPresenterTemplateSettings::set_smaller_icon_width(
                &settings,
                (compact_pane_length - 8.0).max(0.0),
            );
        }
    }

    /// `UpdateContentLeftIndentation(leftIndentation)` (:264-268).
    pub fn update_content_left_indentation(presenter: &DependencyObject, left_indentation: f64) {
        with_data_mut(presenter, |data| data.left_indentation = left_indentation);
        Self::update_margin(presenter);
    }

    /// `UpdateMargin()` (:270-277): applies the stored left indentation to `ContentGrid.Margin`.
    fn update_margin(presenter: &DependencyObject) {
        let Some(grid) = with_data(presenter, |data| {
            data.parts.content_grid.as_ref().and_then(Weak::upgrade)
        })
        .flatten() else {
            return;
        };
        let left = with_data(presenter, |data| data.left_indentation).unwrap_or(0.0);
        let old = match grid.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)) {
            Value::Struct(uno_props::StructValue::Thickness(thickness)) => thickness,
            _ => Thickness::default(),
        };
        let _ = grid.set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
            Value::Struct(uno_props::StructValue::Thickness(Thickness {
                left,
                top: old.top,
                right: old.right,
                bottom: old.bottom,
            })),
        );
    }

    /// `UpdateClosedCompactVisualState(isTopLevelItem, isClosedCompact)` (:293-305): the
    /// `ClosedCompactAndTopLevelItem` / `NotClosedCompactAndTopLevelItem` state.
    pub fn update_closed_compact_visual_state(
        presenter: &Strong<DependencyObject>,
        is_top_level_item: bool,
        is_closed_compact: bool,
    ) {
        let state = if is_closed_compact && is_top_level_item {
            "ClosedCompactAndTopLevelItem"
        } else {
            "NotClosedCompactAndTopLevelItem"
        };
        VisualStateManager::go_to_state(presenter, state, false);
    }

    /// Whether the presenter found an `ExpandCollapseChevron` part (chevron loading).
    pub fn has_expand_collapse_chevron(presenter: &DependencyObject) -> bool {
        with_data(presenter, |data| {
            data.parts
                .expand_collapse_chevron
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some()
        })
        .unwrap_or(false)
    }

    /// The `InfoBadgePresenter` part, when the template provides one.
    pub fn info_badge_presenter(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(presenter, |data| {
            data.parts
                .info_badge_presenter
                .as_ref()
                .and_then(Weak::upgrade)
        })
        .flatten()
    }
}

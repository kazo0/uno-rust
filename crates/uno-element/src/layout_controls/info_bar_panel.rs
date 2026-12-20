//! `Microsoft.UI.Xaml.Controls.Primitives.InfoBarPanel`: the panel that lays out the InfoBar's
//! title, message and action button horizontally or vertically (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBarPanel.cpp
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBarPanel.h
//!   winui@14364e6c src/controls/dev/InfoBar/InfoBar.idl
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.InfoBarPanel
//!
//! `MeasureOverride` (InfoBarPanel.cpp:8-87) measures every child and sums the horizontal and
//! vertical extents with each child's `HorizontalOrientationMargin`/`VerticalOrientationMargin`
//! attached properties (first child's leading and last child's trailing margin are ignored).
//! The items lay out vertically when there is one item, when the horizontal sum exceeds the
//! available width, or when the tallest item with its horizontal margins exceeds the parent
//! InfoBar's `MinHeight` minus the panel's own vertical margin (:71-83); otherwise horizontally.
//! `ArrangeOverride` (:89-152) arranges in that orientation, giving the rest of the horizontal
//! space to the last child. The four padding/margin properties are `Thickness` values.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MINHEIGHT,
    PROP_INFOBARPANEL_HORIZONTALORIENTATIONMARGIN, PROP_INFOBARPANEL_HORIZONTALORIENTATIONPADDING,
    PROP_INFOBARPANEL_VERTICALORIENTATIONMARGIN, PROP_INFOBARPANEL_VERTICALORIENTATIONPADDING,
    TYPE_FRAMEWORKELEMENT, TYPE_INFOBARPANEL,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::{RectF, SizeF, Thickness};

use crate::panel::{PANEL_VTABLE, Panel, PanelData, drain_panel_class_data, panel_default_value, panel_for_each_child};
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;

pub(crate) static INFO_BAR_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INFOBARPANEL),
    base: Some(&PANEL_VTABLE),
    create: Some(create_info_bar_panel),
    // Panel's `Children` default, class-data release and child walk (the live tree and the
    // renderer enumerate `for_each_child` of the concrete class, as for StackPanel).
    default_value: Some(panel_default_value),
    drain_class_data: Some(drain_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(info_bar_panel_measure),
    arrange_override: Some(info_bar_panel_arrange),
    ..ClassVTable::EMPTY
};

#[derive(Default)]
struct InfoBarPanelData {
    is_vertical: bool,
}

fn create_info_bar_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    let panel = Panel::create_with_vtable(type_index, &INFO_BAR_PANEL_VTABLE);
    panel.class_data_mut::<PanelData, _>(|data| data.extra = Some(Box::new(InfoBarPanelData::default())));
    panel
}

fn thickness_of(value: Value) -> Thickness {
    match value {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        _ => Thickness::default(),
    }
}

fn horizontal_margin(child: &DependencyObject) -> Thickness {
    thickness_of(child.get_value(PropertyIndex(PROP_INFOBARPANEL_HORIZONTALORIENTATIONMARGIN)))
}

fn vertical_margin(child: &DependencyObject) -> Thickness {
    thickness_of(child.get_value(PropertyIndex(PROP_INFOBARPANEL_VERTICALORIENTATIONMARGIN)))
}

fn horizontal_padding(panel: &DependencyObject) -> Thickness {
    thickness_of(panel.get_value(PropertyIndex(PROP_INFOBARPANEL_HORIZONTALORIENTATIONPADDING)))
}

fn vertical_padding(panel: &DependencyObject) -> Thickness {
    thickness_of(panel.get_value(PropertyIndex(PROP_INFOBARPANEL_VERTICALORIENTATIONPADDING)))
}

fn children_of(panel: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let Some(children) = Panel::children(panel) else {
        return Vec::new();
    };
    (0..UIElementCollection::size(&children))
        .filter_map(|index| match UIElementCollection::get_at(&children, index) {
            Ok(Value::Object(child)) => Some(child),
            _ => None,
        })
        .collect()
}

fn parent_min_height(panel: &DependencyObject) -> f64 {
    let Some(parent) = panel.parent() else {
        return 0.0;
    };
    if !is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), parent.type_index()) {
        return 0.0;
    }
    let min_height = match parent.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINHEIGHT)) {
        Value::F64(value) => value,
        _ => 0.0,
    };
    let margin = thickness_of(parent.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)));
    (min_height - (margin.top + margin.bottom)).max(0.0)
}

fn set_is_vertical(panel: &DependencyObject, is_vertical: bool) {
    let _ = panel.class_data_mut::<PanelData, _>(|data| {
        if let Some(extra) = data.extra.as_mut().and_then(|extra| extra.downcast_mut::<InfoBarPanelData>()) {
            extra.is_vertical = is_vertical;
        }
    });
}

fn is_vertical(panel: &DependencyObject) -> bool {
    panel
        .class_data::<PanelData, _>(|data| {
            data.extra
                .as_ref()
                .and_then(|extra| extra.downcast_ref::<InfoBarPanelData>())
                .is_some_and(|extra| extra.is_vertical)
        })
        .unwrap_or(false)
}

/// `InfoBarPanel::MeasureOverride` (InfoBarPanel.cpp:8-87).
fn info_bar_panel_measure(panel: &DependencyObject, available: SizeF) -> SizeF {
    let children = children_of(panel);
    let child_count = children.len() as i32;
    let min_height = parent_min_height(panel);

    let mut total_width = 0.0_f64;
    let mut total_height = 0.0_f64;
    let mut width_of_widest = 0.0_f64;
    let mut height_of_tallest = 0.0_f64;
    let mut height_of_tallest_in_horizontal = 0.0_f64;
    let mut item_count = 0_i32;

    for child in &children {
        UIElement::measure(child, available);
        let desired = UIElement::desired_size(child);
        let width = f64::from(desired.width);
        let height = f64::from(desired.height);
        if width == 0.0 || height == 0.0 {
            continue;
        }
        let horizontal_margin = horizontal_margin(child);
        total_width += width
            + if item_count > 0 { horizontal_margin.left } else { 0.0 }
            + if item_count < child_count - 1 { horizontal_margin.right } else { 0.0 };
        let vertical_margin = vertical_margin(child);
        total_height += height
            + if item_count > 0 { vertical_margin.top } else { 0.0 }
            + if item_count < child_count - 1 { vertical_margin.bottom } else { 0.0 };
        width_of_widest = width_of_widest.max(width);
        height_of_tallest = height_of_tallest.max(height);
        height_of_tallest_in_horizontal =
            height_of_tallest_in_horizontal.max(height + horizontal_margin.top + horizontal_margin.bottom);
        item_count += 1;
    }

    if item_count == 1
        || total_width > f64::from(available.width)
        || (min_height > 0.0 && height_of_tallest_in_horizontal > min_height)
    {
        set_is_vertical(panel, true);
        let padding = vertical_padding(panel);
        SizeF {
            width: (width_of_widest + padding.left + padding.right) as f32,
            height: (total_height + padding.top + padding.bottom) as f32,
        }
    } else {
        set_is_vertical(panel, false);
        let padding = horizontal_padding(panel);
        SizeF {
            width: (total_width + padding.left + padding.right) as f32,
            height: (height_of_tallest + padding.top + padding.bottom) as f32,
        }
    }
}

/// `InfoBarPanel::ArrangeOverride` (InfoBarPanel.cpp:89-152).
fn info_bar_panel_arrange(panel: &DependencyObject, final_size: RectF) -> SizeF {
    let children = children_of(panel);
    if is_vertical(panel) {
        let padding = vertical_padding(panel);
        let mut vertical_offset = padding.top;
        let mut has_previous = false;
        for child in &children {
            let desired = UIElement::desired_size(child);
            let width = f64::from(desired.width);
            let height = f64::from(desired.height);
            if width == 0.0 || height == 0.0 {
                continue;
            }
            let margin = vertical_margin(child);
            vertical_offset += if has_previous { margin.top } else { 0.0 };
            UIElement::arrange(
                child,
                RectF {
                    x: (padding.left + margin.left) as f32,
                    y: vertical_offset as f32,
                    width: width as f32,
                    height: height as f32,
                },
            );
            vertical_offset += height + margin.bottom;
            has_previous = true;
        }
    } else {
        let padding = horizontal_padding(panel);
        let mut horizontal_offset = padding.left;
        let mut has_previous = false;
        let child_count = children.len();
        for (index, child) in children.iter().enumerate() {
            let desired = UIElement::desired_size(child);
            let width = f64::from(desired.width);
            let height = f64::from(desired.height);
            if width == 0.0 || height == 0.0 {
                continue;
            }
            let margin = horizontal_margin(child);
            horizontal_offset += if has_previous { margin.left } else { 0.0 };
            let arrange_width = if index + 1 < child_count {
                width
            } else {
                width.max(f64::from(final_size.width) - horizontal_offset)
            };
            UIElement::arrange(
                child,
                RectF {
                    x: horizontal_offset as f32,
                    y: (padding.top + margin.top) as f32,
                    width: arrange_width as f32,
                    height: height as f32,
                },
            );
            horizontal_offset += width + margin.right;
            has_previous = true;
        }
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.InfoBarPanel`.
pub struct InfoBarPanel;

impl InfoBarPanel {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &INFO_BAR_PANEL_VTABLE
    }

    /// Creates an empty InfoBarPanel.
    pub fn create() -> Strong<DependencyObject> {
        create_info_bar_panel(TypeIndex(TYPE_INFOBARPANEL))
    }

    /// `InfoBarPanel.HorizontalOrientationPadding`.
    pub fn horizontal_orientation_padding(panel: &DependencyObject) -> Thickness {
        horizontal_padding(panel)
    }

    /// Sets `InfoBarPanel.HorizontalOrientationPadding`.
    pub fn set_horizontal_orientation_padding(
        panel: &DependencyObject,
        value: Thickness,
    ) -> Result<(), PropertyError> {
        panel.set_value(
            PropertyIndex(PROP_INFOBARPANEL_HORIZONTALORIENTATIONPADDING),
            Value::Struct(StructValue::Thickness(value)),
        )
    }

    /// `InfoBarPanel.VerticalOrientationPadding`.
    pub fn vertical_orientation_padding(panel: &DependencyObject) -> Thickness {
        vertical_padding(panel)
    }

    /// Sets `InfoBarPanel.VerticalOrientationPadding`.
    pub fn set_vertical_orientation_padding(
        panel: &DependencyObject,
        value: Thickness,
    ) -> Result<(), PropertyError> {
        panel.set_value(
            PropertyIndex(PROP_INFOBARPANEL_VERTICALORIENTATIONPADDING),
            Value::Struct(StructValue::Thickness(value)),
        )
    }

    /// `InfoBarPanel.GetHorizontalOrientationMargin(element)`.
    pub fn horizontal_orientation_margin(element: &DependencyObject) -> Thickness {
        horizontal_margin(element)
    }

    /// `InfoBarPanel.SetHorizontalOrientationMargin(element, value)`.
    pub fn set_horizontal_orientation_margin(
        element: &DependencyObject,
        value: Thickness,
    ) -> Result<(), PropertyError> {
        element.set_value(
            PropertyIndex(PROP_INFOBARPANEL_HORIZONTALORIENTATIONMARGIN),
            Value::Struct(StructValue::Thickness(value)),
        )
    }

    /// `InfoBarPanel.GetVerticalOrientationMargin(element)`.
    pub fn vertical_orientation_margin(element: &DependencyObject) -> Thickness {
        vertical_margin(element)
    }

    /// `InfoBarPanel.SetVerticalOrientationMargin(element, value)`.
    pub fn set_vertical_orientation_margin(
        element: &DependencyObject,
        value: Thickness,
    ) -> Result<(), PropertyError> {
        element.set_value(
            PropertyIndex(PROP_INFOBARPANEL_VERTICALORIENTATIONMARGIN),
            Value::Struct(StructValue::Thickness(value)),
        )
    }
}

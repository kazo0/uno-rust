//! `Microsoft.UI.Xaml.Controls.Border`: a single-child element with a border thickness and
//! padding (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Border.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/Border.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Border/Border.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Border/Border.Layout.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Border/Border.Helpers.cs
//! Implements: Microsoft.UI.Xaml.Controls.Border
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/BorderTests/Given_Border.cs
//!
//! Layout is `CBorder::MeasureOverride`/`ArrangeOverride` (Border.cpp:206-330) plus
//! `HelperCollapseThickness`, `HelperDeflateRect`, `HelperGetInnerRect`,
//! `HelperGetCombinedThickness` and `GetLayoutRoundedThickness`. The border thickness is
//! layout-rounded per side when `UseLayoutRounding` is set; padding is never rounded (WinUI's
//! comment: padding is not drawn by the border). The helpers are shared with `StackPanel`,
//! which has the same border/padding properties (`CFrameworkElement::GetBorderThickness`/
//! `GetPadding` virtuals).
//!
//! Painting is `BorderVisual.RebuildPathsAndCornerClip`/`Paint` (BorderVisual.skia.cs): the
//! background fills the inner rounded rect (or the outer one for `OuterBorderEdge`), offset by
//! the border thickness, and the border is the rounded-rect ring between the outer and inner
//! rects. `BorderHelper.UpdateBorderThickness` layout-rounds the thickness into the visual when
//! `BorderThickness`/`UseLayoutRounding` changes, so the painted thickness is rounded at the
//! scale in effect when the property was set (the layout pass rounds at its own scale).
//!
//! `Child` is a single logical child: the `validate_set` hook refuses an already-parented or
//! cyclic child (`AddLogicalChild`), and the `on_property_changed` hook maintains the parent
//! link and live tree (`sync_content_parent`), as for `ContentControl.Content`.

use uno_base::Strong;
use uno_gfx::{ClipOp, DrawingFactory, DrawingSession, RoundRect};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BACKGROUNDSIZING, PROP_BORDER_BACKGROUNDTRANSITION,
    PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_CHILD,
    PROP_BORDER_CORNERRADIUS, PROP_BORDER_PADDING, PROP_PANEL_BACKGROUND,
    PROP_CONTENTPRESENTER_BORDERTHICKNESS, PROP_CONTENTPRESENTER_PADDING,
    PROP_GRID_BORDERTHICKNESS, PROP_GRID_PADDING, PROP_ITEMSPRESENTER_PADDING,
    PROP_LISTVIEWITEMPRESENTER_CONTENTMARGIN, TYPE_LISTVIEWITEMPRESENTER,
    PROP_RELATIVEPANEL_BORDERTHICKNESS, PROP_RELATIVEPANEL_PADDING,
    PROP_STACKPANEL_BORDERTHICKNESS, PROP_STACKPANEL_PADDING,
    PROP_UIELEMENT_USELAYOUTROUNDING, TYPE_BORDER, TYPE_CONTENTPRESENTER, TYPE_GRID,
    TYPE_ITEMSPRESENTER, TYPE_RELATIVEPANEL, TYPE_STACKPANEL,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_types::{CornerRadius, PointF, RectF, SizeF};

use crate::brush_paint::{fill_ring, fill_round_rect, property_paint};
use crate::content_control::{
    content_for_each_child, sync_content_parent, validate_content,
};
use crate::content_root::rasterization_scale_for;
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::ui_element::{UIElement, is_ui_element, use_layout_rounding, xcp_round};

pub(crate) static BORDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BORDER),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_border),
    validate_set: Some(border_validate_set),
    on_property_changed: Some(border_property_changed),
    for_each_child: Some(border_for_each_child),
    measure_override: Some(border_measure),
    arrange_override: Some(border_arrange),
    record: Some(border_record),
    hit_test_local: Some(border_hit_test_local),
    ..ClassVTable::EMPTY
};

/// `CBorder::HitTestLocalInternalImpl` (Border.cpp:647-762). The border brush hits only
/// the ring between the outer and inner rounded rectangles. The inner exclusion applies
/// to this element's stroke, never to the child walk.
fn border_hit_test_local(element: &DependencyObject, point: PointF) -> bool {
    let has_background = matches!(
        element.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)),
        Value::Object(_)
    );
    let has_border = matches!(
        element.get_value(PropertyIndex(PROP_BORDER_BORDERBRUSH)),
        Value::Object(_)
    );
    if (!has_background && !has_border) || !rounded_bounds_contains(element, point) {
        return false;
    }
    if has_background {
        return true;
    }

    let size = UIElement::render_size(element);
    let (width, height) = (f64::from(size.width), f64::from(size.height));
    let thickness @ (left, top, right, bottom) = rendered_border_thickness(element);
    let inner_width = width - left - right;
    let inner_height = height - top - bottom;
    if inner_width <= 0.0 || inner_height <= 0.0 {
        return true;
    }
    let radii = corner_radii(element_corner_radius(element), (width, height), thickness, false);
    let local = PointF { x: point.x - left as f32, y: point.y - top as f32 };
    !rounded_rect_contains(inner_width as f32, inner_height as f32, &radii, local)
}

/// Whether the border has a non-zero `CornerRadius` (WinUI `RequiresCompNodeForRoundedCorners`):
/// the walk clips the point to the outer rounded box for this element and its descendants.
pub(crate) fn has_rounded_corner_clip(element: &DependencyObject) -> bool {
    !radii_are_empty(outer_corner_radii(element))
}

/// Whether `point` (element-local) is inside the border's outer rounded box
/// (`CBorder::HitTestRoundedCornerClipImpl`, Border.cpp:785-806).
pub(crate) fn rounded_bounds_contains(element: &DependencyObject, point: PointF) -> bool {
    let size = UIElement::render_size(element);
    if !(size.width > 0.0 && size.height > 0.0) {
        return false;
    }
    let radii = outer_corner_radii(element);
    rounded_rect_contains(size.width, size.height, &radii, point)
}

/// The outer corner radii (`CornerRadius.GetRadii` with the rendered border thickness).
fn outer_corner_radii(element: &DependencyObject) -> Radii {
    let size = UIElement::render_size(element);
    let thickness = rendered_border_thickness(element);
    corner_radii(
        element_corner_radius(element),
        (f64::from(size.width), f64::from(size.height)),
        thickness,
        true,
    )
}

/// Point-in-rounded-rect in plain arithmetic: inside the rect and, in a corner's quadrant,
/// inside the corner's ellipse.
fn rounded_rect_contains(width: f32, height: f32, radii: &Radii, point: PointF) -> bool {
    if point.x < 0.0 || point.y < 0.0 || point.x > width || point.y > height {
        return false;
    }
    let in_corner = |rx: f32, ry: f32, dx: f32, dy: f32| -> bool {
        if rx <= 0.0 || ry <= 0.0 {
            return true;
        }
        let nx = dx / rx;
        let ny = dy / ry;
        nx * nx + ny * ny <= 1.0
    };
    if point.x < radii.top_left.x && point.y < radii.top_left.y {
        return in_corner(
            radii.top_left.x,
            radii.top_left.y,
            radii.top_left.x - point.x,
            radii.top_left.y - point.y,
        );
    }
    if point.x > width - radii.top_right.x && point.y < radii.top_right.y {
        return in_corner(
            radii.top_right.x,
            radii.top_right.y,
            point.x - (width - radii.top_right.x),
            radii.top_right.y - point.y,
        );
    }
    if point.x > width - radii.bottom_right.x && point.y > height - radii.bottom_right.y {
        return in_corner(
            radii.bottom_right.x,
            radii.bottom_right.y,
            point.x - (width - radii.bottom_right.x),
            point.y - (height - radii.bottom_right.y),
        );
    }
    if point.x < radii.bottom_left.x && point.y > height - radii.bottom_left.y {
        return in_corner(
            radii.bottom_left.x,
            radii.bottom_left.y,
            radii.bottom_left.x - point.x,
            point.y - (height - radii.bottom_left.y),
        );
    }
    true
}

fn create_border(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &BORDER_VTABLE)
}

fn border_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    validate_content(object, property, PropertyIndex(PROP_BORDER_CHILD), value)
}

fn border_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = BORDER_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    sync_content_parent(object, change, PropertyIndex(PROP_BORDER_CHILD));
    if change.property == PropertyIndex(PROP_BORDER_BACKGROUND)
        || change.property == PropertyIndex(PROP_BORDER_BORDERBRUSH)
        || change.property == PropertyIndex(PROP_BORDER_BORDERTHICKNESS)
        || change.property == PropertyIndex(PROP_BORDER_CORNERRADIUS)
        || change.property == PropertyIndex(PROP_BORDER_BACKGROUNDSIZING)
    {
        UIElement::invalidate_render(object);
    }
    // Uno `Border.OnBackgroundChanged` -> `BorderHelper.SetUpBrushTransitionIfAllowed`.
    crate::simple_transitions::on_background_changed(
        object,
        change,
        PROP_BORDER_BACKGROUND,
        PROP_BORDER_BACKGROUNDTRANSITION,
    );
    // BorderHelper.UpdateBorderThickness runs from OnBorderThicknessChanged and
    // OnUseLayoutRoundingChanged; it captures the layout-rounded thickness at the scale in
    // effect now (1.0 while detached).
    if change.property == PropertyIndex(PROP_BORDER_BORDERTHICKNESS)
        || change.property == PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING)
    {
        let thickness = rendered_border_thickness_now(object);
        UIElement::set_rendered_border_thickness(object, thickness);
    }
}

/// Reads `BorderThickness` as `(left, top, right, bottom)` in `f64` (the DP's own precision).
fn raw_border_thickness(element: &DependencyObject) -> (f64, f64, f64, f64) {
    match element.get_value(PropertyIndex(PROP_BORDER_BORDERTHICKNESS)) {
        Value::Struct(StructValue::Thickness(t)) => (t.left, t.top, t.right, t.bottom),
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

/// `BorderHelper.UpdateBorderThickness`: `UIElement.LayoutRound(Thickness)` at the element's
/// current rasterization scale (each side layout-rounded; `XcpRound(x + 0.5)`).
fn rendered_border_thickness_now(element: &DependencyObject) -> (f64, f64, f64, f64) {
    let (left, top, right, bottom) = raw_border_thickness(element);
    if !use_layout_rounding(element) {
        return (left, top, right, bottom);
    }
    let scale = f64::from(rasterization_scale_for(element));
    let round = |value: f64| -> f64 {
        if scale != 1.0 {
            xcp_round(value * scale) / scale
        } else {
            xcp_round(value)
        }
    };
    (round(left), round(top), round(right), round(bottom))
}

/// The `BorderVisual.BorderThickness` the border paints with: the value captured by the
/// property-change hook, or computed and captured now when no change ran (the default is zero).
fn rendered_border_thickness(element: &DependencyObject) -> (f64, f64, f64, f64) {
    let thickness = peek_rendered_border_thickness(element);
    UIElement::set_rendered_border_thickness(element, thickness);
    thickness
}

/// [`rendered_border_thickness`] without capturing the value.
fn peek_rendered_border_thickness(element: &DependencyObject) -> (f64, f64, f64, f64) {
    UIElement::rendered_border_thickness(element)
        .unwrap_or_else(|| rendered_border_thickness_now(element))
}

/// Captures a `Border`'s rendered thickness if nothing did yet (the visual sync does this before
/// it computes the children clip).
pub(crate) fn capture_rendered_border_thickness(element: &DependencyObject) {
    if is_assignable_from(TypeIndex(TYPE_BORDER), element.type_index()) {
        rendered_border_thickness(element);
    }
}

fn border_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    content_for_each_child(object, PropertyIndex(PROP_BORDER_CHILD), f);
}

fn border_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let combined = helper_get_combined_thickness(element);
    match Border::child(element) {
        Some(child) => {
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
        None => combined,
    }
}

fn border_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    if let Some(child) = Border::child(element) {
        let inner = helper_get_inner_rect(
            element,
            SizeF {
                width: final_size.width,
                height: final_size.height,
            },
        );
        UIElement::arrange(&child, inner);
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Reads a `Thickness` dependency property as `(left, top, right, bottom)` in `f32` (D-01).
fn thickness(element: &DependencyObject, property: u32) -> (f32, f32, f32, f32) {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Thickness(t)) => {
            (t.left as f32, t.top as f32, t.right as f32, t.bottom as f32)
        }
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

/// `CFrameworkElement::GetBorderThickness`: `Border`, `Grid`, `RelativePanel`, `StackPanel`
/// and `ContentPresenter` carry their own `BorderThickness` property
/// (`CGrid::GetBorderThickness` overrides the virtual, `CRelativePanel::GetBorderThickness`
/// reads `RelativePanel.BorderThickness`, `RelativePanel.cpp:124-137`, and
/// `CContentPresenter::GetBorderThickness` reads `ContentPresenter.BorderThickness`,
/// `ContentPresenter.cpp:1279-1284`). `ScrollContentPresenter` derives from ContentPresenter.
pub(crate) fn element_border_thickness(element: &DependencyObject) -> (f32, f32, f32, f32) {
    let type_index = element.type_index();
    if is_assignable_from(TypeIndex(TYPE_BORDER), type_index) {
        thickness(element, PROP_BORDER_BORDERTHICKNESS)
    } else if is_assignable_from(TypeIndex(TYPE_GRID), type_index) {
        thickness(element, PROP_GRID_BORDERTHICKNESS)
    } else if is_assignable_from(TypeIndex(TYPE_RELATIVEPANEL), type_index) {
        thickness(element, PROP_RELATIVEPANEL_BORDERTHICKNESS)
    } else if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        thickness(element, PROP_STACKPANEL_BORDERTHICKNESS)
    } else if is_assignable_from(TypeIndex(TYPE_CONTENTPRESENTER), type_index) {
        thickness(element, PROP_CONTENTPRESENTER_BORDERTHICKNESS)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    }
}

/// `CFrameworkElement::GetPadding`: `Border`, `Grid`, `RelativePanel`, `StackPanel` and
/// `ContentPresenter` carry their own `Padding` (`CRelativePanel::GetPadding`,
/// `RelativePanel.cpp:139-144`; `CContentPresenter::GetPadding`, `ContentPresenter.cpp:1286-1291`).
pub(crate) fn element_padding(element: &DependencyObject) -> (f32, f32, f32, f32) {
    let type_index = element.type_index();
    if is_assignable_from(TypeIndex(TYPE_BORDER), type_index) {
        thickness(element, PROP_BORDER_PADDING)
    } else if is_assignable_from(TypeIndex(TYPE_GRID), type_index) {
        thickness(element, PROP_GRID_PADDING)
    } else if is_assignable_from(TypeIndex(TYPE_RELATIVEPANEL), type_index) {
        thickness(element, PROP_RELATIVEPANEL_PADDING)
    } else if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        thickness(element, PROP_STACKPANEL_PADDING)
    } else if is_assignable_from(TypeIndex(TYPE_LISTVIEWITEMPRESENTER), type_index) {
        // ArrangeNewStyle insets only the backplate by its chrome margin. The item
        // content is positioned by the template-bound ContentMargin alone.
        thickness(element, PROP_LISTVIEWITEMPRESENTER_CONTENTMARGIN)
    } else if is_assignable_from(TypeIndex(TYPE_CONTENTPRESENTER), type_index) {
        thickness(element, PROP_CONTENTPRESENTER_PADDING)
    } else if is_assignable_from(TypeIndex(TYPE_ITEMSPRESENTER), type_index) {
        thickness(element, PROP_ITEMSPRESENTER_PADDING)
    } else {
        (0.0, 0.0, 0.0, 0.0)
    }
}

/// `CBorder::GetLayoutRoundedThickness` (Border.cpp:376-397): each side layout-rounded at the
/// element's plateau scale.
fn layout_rounded_thickness(
    element: &DependencyObject,
    (left, top, right, bottom): (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    (
        UIElement::layout_round(element, left),
        UIElement::layout_round(element, top),
        UIElement::layout_round(element, right),
        UIElement::layout_round(element, bottom),
    )
}

/// `CBorder::HelperCollapseThickness` (Border.cpp:294-303).
fn collapse_thickness((left, top, right, bottom): (f32, f32, f32, f32)) -> SizeF {
    SizeF {
        width: left + right,
        height: top + bottom,
    }
}

/// `CBorder::HelperDeflateRect` (Border.cpp:314-326): deflates by the thickness, clamping each
/// dimension at 0.
fn deflate_rect(rect: RectF, (left, top, right, bottom): (f32, f32, f32, f32)) -> RectF {
    RectF {
        x: rect.x + left,
        y: rect.y + top,
        width: (rect.width - (left + right)).max(0.0),
        height: (rect.height - (top + bottom)).max(0.0),
    }
}

/// `CBorder::HelperGetCombinedThickness` (Border.cpp:344-373): border (layout-rounded when
/// `UseLayoutRounding`) plus unrounded padding.
pub(crate) fn helper_get_combined_thickness(element: &DependencyObject) -> SizeF {
    let mut border_thickness = element_border_thickness(element);
    if use_layout_rounding(element) {
        border_thickness = layout_rounded_thickness(element, border_thickness);
    }
    let border = collapse_thickness(border_thickness);
    let padding = collapse_thickness(element_padding(element));
    SizeF {
        width: border.width + padding.width,
        height: border.height + padding.height,
    }
}

/// `CBorder::HelperGetInnerRect` (Border.cpp:328-341): the outer size is layout-rounded when
/// `UseLayoutRounding`, deflated by the rounded border thickness and then by the padding.
pub(crate) fn helper_get_inner_rect(element: &DependencyObject, outer_size: SizeF) -> RectF {
    let mut outer = RectF {
        x: 0.0,
        y: 0.0,
        width: outer_size.width,
        height: outer_size.height,
    };
    let mut border_thickness = element_border_thickness(element);
    if use_layout_rounding(element) {
        outer.width = UIElement::layout_round(element, outer.width);
        outer.height = UIElement::layout_round(element, outer.height);
        border_thickness = layout_rounded_thickness(element, border_thickness);
    }
    let inner = deflate_rect(outer, border_thickness);
    deflate_rect(inner, element_padding(element))
}

/// The element's `Border.CornerRadius`.
fn element_corner_radius(element: &DependencyObject) -> CornerRadius {
    match element.get_value(PropertyIndex(PROP_BORDER_CORNERRADIUS)) {
        Value::Struct(StructValue::CornerRadius(corner_radius)) => corner_radius,
        _ => CornerRadius::default(),
    }
}

/// `CornerRadius.GetRadii` (`CornerRadius.cs:126`): the outer radii grow by half the border
/// thickness, the inner radii shrink by it, and overlapping corners are distributed along the
/// side. Computed in `f64` and cast to `f32` as Uno does.
fn corner_radii(
    corner_radius: CornerRadius,
    size: (f64, f64),
    (left, top, right, bottom): (f64, f64, f64, f64),
    outer: bool,
) -> Radii {
    let half_left = left * 0.5;
    let half_top = top * 0.5;
    let half_right = right * 0.5;
    let half_bottom = bottom * 0.5;

    let mut left_top = 0.0_f64;
    let mut top_left = 0.0_f64;
    let mut top_right = 0.0_f64;
    let mut right_top = 0.0_f64;
    let mut right_bottom = 0.0_f64;
    let mut bottom_right = 0.0_f64;
    let mut left_bottom = 0.0_f64;
    let mut bottom_left = 0.0_f64;

    if outer {
        if !is_close_real(corner_radius.top_left, 0.0) {
            left_top = corner_radius.top_left + half_left;
            top_left = corner_radius.top_left + half_top;
        }
        if !is_close_real(corner_radius.top_right, 0.0) {
            top_right = corner_radius.top_right + half_top;
            right_top = corner_radius.top_right + half_right;
        }
        if !is_close_real(corner_radius.bottom_right, 0.0) {
            right_bottom = corner_radius.bottom_right + half_right;
            bottom_right = corner_radius.bottom_right + half_bottom;
        }
        if !is_close_real(corner_radius.bottom_left, 0.0) {
            bottom_left = corner_radius.bottom_left + half_bottom;
            left_bottom = corner_radius.bottom_left + half_left;
        }
    } else {
        left_top = (corner_radius.top_left - half_left).max(0.0);
        top_left = (corner_radius.top_left - half_top).max(0.0);
        top_right = (corner_radius.top_right - half_top).max(0.0);
        right_top = (corner_radius.top_right - half_right).max(0.0);
        right_bottom = (corner_radius.bottom_right - half_right).max(0.0);
        bottom_right = (corner_radius.bottom_right - half_bottom).max(0.0);
        bottom_left = (corner_radius.bottom_left - half_bottom).max(0.0);
        left_bottom = (corner_radius.bottom_left - half_left).max(0.0);
    }

    let (width, height) = size;
    if left_top + right_top > width {
        let ratio = left_top / (left_top + right_top);
        left_top = ratio * width;
        right_top = width - left_top;
    }
    if top_right + bottom_right > height {
        let ratio = top_right / (top_right + bottom_right);
        top_right = ratio * height;
        bottom_right = height - top_right;
    }
    if right_bottom + left_bottom > width {
        let ratio = right_bottom / (right_bottom + left_bottom);
        right_bottom = ratio * width;
        left_bottom = width - right_bottom;
    }
    if bottom_left + top_left > height {
        let ratio = bottom_left / (bottom_left + top_left);
        bottom_left = ratio * height;
        top_left = height - bottom_left;
    }

    Radii {
        top_left: PointF {
            x: left_top as f32,
            y: top_left as f32,
        },
        top_right: PointF {
            x: right_top as f32,
            y: top_right as f32,
        },
        bottom_right: PointF {
            x: right_bottom as f32,
            y: bottom_right as f32,
        },
        bottom_left: PointF {
            x: left_bottom as f32,
            y: bottom_left as f32,
        },
    }
}

#[derive(Clone, Copy)]
struct Radii {
    top_left: PointF,
    top_right: PointF,
    bottom_right: PointF,
    bottom_left: PointF,
}

/// BorderVisual geometry for a chrome border without a separate Border element.
pub(crate) fn border_round_rect(
    rect: RectF,
    radius: CornerRadius,
    (left, top, right, bottom): (f32, f32, f32, f32),
    outer: bool,
) -> RoundRect {
    let radii = corner_radii(
        radius,
        (f64::from(rect.width), f64::from(rect.height)),
        (f64::from(left), f64::from(top), f64::from(right), f64::from(bottom)),
        outer,
    );
    RoundRect {
        rect,
        top_left: radii.top_left,
        top_right: radii.top_right,
        bottom_right: radii.bottom_right,
        bottom_left: radii.bottom_left,
    }
}

/// `NonUniformCornerRadius.IsEmpty`: every corner radius is zero.
fn radii_are_empty(radii: Radii) -> bool {
    let zero = PointF { x: 0.0, y: 0.0 };
    radii.top_left == zero
        && radii.top_right == zero
        && radii.bottom_right == zero
        && radii.bottom_left == zero
}

/// `MathHelpers.IsCloseReal(double, double)` (`Uno.WinRT/Helpers/MathHelpers.cs:254`).
fn is_close_real(a: f64, b: f64) -> bool {
    let denominator = if b == 0.0 { 1.0 } else { b };
    ((a - b) / denominator).abs() < 10.0 * f64::from(f32::EPSILON)
}

/// `BorderVisual._childClipCausedByCornerRadius` (`BorderVisual.skia.cs:344-354`): the inner
/// rounded rect that clips the border's children when any corner radius is non-zero, even when
/// the child draws outside the border bounds. The clip is in the border's local coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CornerClipSpec {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
    pub(crate) top_left: [f32; 2],
    pub(crate) top_right: [f32; 2],
    pub(crate) bottom_right: [f32; 2],
    pub(crate) bottom_left: [f32; 2],
}

/// Computes the border's child clip, or `None` when `FullCornerRadius.IsEmpty`
/// (`FullCornerRadius.cs`: both outer and inner radii are zero).
pub(crate) fn children_corner_clip(element: &DependencyObject) -> Option<CornerClipSpec> {
    let ((left, top, right, bottom), corner_radius) = if is_assignable_from(TypeIndex(TYPE_BORDER), element.type_index()) {
        (peek_rendered_border_thickness(element), element_corner_radius(element))
    } else {
        let (_, thickness, corner) = crate::panel::panel_border_properties(element.type_index())?;
        panel_border_metrics(element, thickness, corner)
    };
    if corner_radius == CornerRadius::default() {
        return None;
    }
    let size = UIElement::render_size(element);
    let size_f64 = (f64::from(size.width), f64::from(size.height));
    let outer = corner_radii(corner_radius, size_f64, (left, top, right, bottom), true);
    let inner = corner_radii(corner_radius, size_f64, (left, top, right, bottom), false);
    if radii_are_empty(outer) && radii_are_empty(inner) {
        return None;
    }
    let inner_left = left as f32;
    let inner_top = top as f32;
    let inner_width = (f64::from(size.width) - (left + right)).max(0.0) as f32;
    let inner_height = (f64::from(size.height) - (top + bottom)).max(0.0) as f32;
    Some(CornerClipSpec {
        left: inner_left,
        top: inner_top,
        right: inner_left + inner_width,
        bottom: inner_top + inner_height,
        top_left: [inner.top_left.x, inner.top_left.y],
        top_right: [inner.top_right.x, inner.top_right.y],
        bottom_right: [inner.bottom_right.x, inner.bottom_right.y],
        bottom_left: [inner.bottom_left.x, inner.bottom_left.y],
    })
}

/// `BorderVisual.RebuildPathsAndCornerClip`/`Paint` for any element that paints through a
/// `BorderVisual` (`Border` and the Panels: Uno `Panel.CreateElementVisual` returns a
/// `BorderVisual` too): paints the background rounded rect (inner area for `InnerBorderEdge`)
/// and the border ring between the outer and inner rounded rects.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_border_box(
    element: &DependencyObject,
    background_property: u32,
    border_brush_property: u32,
    (left, top, right, bottom): (f64, f64, f64, f64),
    corner_radius: CornerRadius,
    background_sizing: i64,
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
) {
    let size = UIElement::render_size(element);
    let size_x = size.width;
    let size_y = size.height;
    if !(size_x > 0.0 && size_y > 0.0) {
        return;
    }

    let border_left = left as f32;
    let border_top = top as f32;
    let inner_width = (f64::from(size_x) - (left + right)).max(0.0) as f32;
    let inner_height = (f64::from(size_y) - (top + bottom)).max(0.0) as f32;
    let outer_area = RectF {
        x: 0.0,
        y: 0.0,
        width: size_x,
        height: size_y,
    };
    let inner_area = RectF {
        x: border_left,
        y: border_top,
        width: inner_width,
        height: inner_height,
    };
    let outer_radii = corner_radii(
        corner_radius,
        (f64::from(size_x), f64::from(size_y)),
        (left, top, right, bottom),
        true,
    );
    let inner_radii = corner_radii(
        corner_radius,
        (f64::from(size_x), f64::from(size_y)),
        (left, top, right, bottom),
        false,
    );

    // BackgroundSizing: InnerBorderEdge (0, the default) or OuterBorderEdge (1).
    let use_inner_background = background_sizing != 1;

    // BorderVisual.ApplyPrePaintingClipping clips the whole visual to `_borderPathOuterRect`
    // when the border brush exists and any corner radius is non-zero. The border ring is then
    // drawn through this clip too, squaring the antialiased coverage of its outer edge.
    let border_brush_present = matches!(
        element.get_value(PropertyIndex(border_brush_property)),
        Value::Object(_)
    );
    let corner_radius_is_zero = corner_radius == CornerRadius::default();
    let outer_clip_active = border_brush_present && !corner_radius_is_zero;
    if outer_clip_active {
        session.save();
        let outer_clip = RoundRect {
            rect: outer_area,
            top_left: outer_radii.top_left,
            top_right: outer_radii.top_right,
            bottom_right: outer_radii.bottom_right,
            bottom_left: outer_radii.bottom_left,
        };
        session.clip_round_rect(&outer_clip, ClipOp::Intersect);
    }

    let (bg_rect, bg_radii, offset_x, offset_y) = if use_inner_background {
        (
            RectF {
                x: 0.0,
                y: 0.0,
                width: inner_width,
                height: inner_height,
            },
            inner_radii,
            border_left,
            border_top,
        )
    } else {
        (outer_area, outer_radii, 0.0, 0.0)
    };
    // The background brush maps onto the background shape's own bounds (`bgRect`, offset at
    // render time), as BorderVisual's background CompositionSpriteShape does.
    // An active BrushTransition renders its interpolated colour in place of the background
    // brush (`CompositionSpriteShape.Paint` -> `Compositor.TryGetEffectiveBackgroundColor`).
    let background_paint = match crate::simple_transitions::effective_background_color(element) {
        Some(color) => {
            let argb = crate::brush_paint::color_with_opacity(color, 1.0);
            (argb >> 24 != 0).then_some(crate::brush_paint::Paint::Color(argb))
        }
        None => property_paint(element, background_property, bg_rect, factory),
    };
    if let Some(paint) = background_paint {
        let round_rect = RoundRect {
            rect: bg_rect,
            top_left: bg_radii.top_left,
            top_right: bg_radii.top_right,
            bottom_right: bg_radii.bottom_right,
            bottom_left: bg_radii.bottom_left,
        };
        // BorderVisual.Paint clips the background to `_backgroundClip` (a RectangleClip with the
        // inner radii, or the outer ones for OuterBorderEdge) whenever any corner radius is
        // non-zero. The clip and the shape are the same rounded rect, so the antialiased edge
        // coverage is squared, as in Uno's output.
        let full_radius_empty = radii_are_empty(outer_radii) && radii_are_empty(inner_radii);
        session.save();
        if !full_radius_empty {
            let clip_rect = if use_inner_background {
                RoundRect {
                    rect: inner_area,
                    top_left: inner_radii.top_left,
                    top_right: inner_radii.top_right,
                    bottom_right: inner_radii.bottom_right,
                    bottom_left: inner_radii.bottom_left,
                }
            } else {
                RoundRect {
                    rect: outer_area,
                    top_left: outer_radii.top_left,
                    top_right: outer_radii.top_right,
                    bottom_right: outer_radii.bottom_right,
                    bottom_left: outer_radii.bottom_left,
                }
            };
            session.clip_round_rect(&clip_rect, ClipOp::Intersect);
        }
        if offset_x != 0.0 || offset_y != 0.0 {
            session.translate(offset_x, offset_y);
        }
        fill_round_rect(session, factory, &round_rect, &paint);
        session.restore();
    }

    if (left > 0.0 || top > 0.0 || right > 0.0 || bottom > 0.0)
        && let Some(paint) = property_paint(element, border_brush_property, outer_area, factory)
    {
        let outer = RoundRect {
            rect: outer_area,
            top_left: outer_radii.top_left,
            top_right: outer_radii.top_right,
            bottom_right: outer_radii.bottom_right,
            bottom_left: outer_radii.bottom_left,
        };
        let inner = RoundRect {
            rect: inner_area,
            top_left: inner_radii.top_left,
            top_right: inner_radii.top_right,
            bottom_right: inner_radii.bottom_right,
            bottom_left: inner_radii.bottom_left,
        };
        fill_ring(session, factory, &outer, &inner, &paint);
    }

    if outer_clip_active {
        session.restore();
    }
}

/// `BorderVisual.RebuildPathsAndCornerClip`/`Paint` for a Panel (`Grid`, `StackPanel`,
/// `RelativePanel`): its `Background` is `Panel.Background`; its border and corners are the
/// panel's own `BorderBrush`/`BorderThickness`/`CornerRadius` properties.
pub(crate) fn paint_panel_border_box(
    element: &DependencyObject,
    border_brush_property: u32,
    border_thickness_property: u32,
    corner_radius_property: u32,
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
) {
    let (thickness, corner_radius) = panel_border_metrics(element, border_thickness_property, corner_radius_property);
    paint_border_box(
        element,
        PROP_PANEL_BACKGROUND,
        border_brush_property,
        thickness,
        corner_radius,
        0,
        session,
        factory,
    );
}

fn panel_border_metrics(
    element: &DependencyObject,
    border_thickness_property: u32,
    corner_radius_property: u32,
) -> ((f64, f64, f64, f64), CornerRadius) {
    let raw = thickness_f64(element, border_thickness_property);
    let thickness = if use_layout_rounding(element) {
        layout_rounded_thickness(
            element,
            (raw.0 as f32, raw.1 as f32, raw.2 as f32, raw.3 as f32),
        )
    } else {
        (raw.0 as f32, raw.1 as f32, raw.2 as f32, raw.3 as f32)
    };
    let thickness = (
        f64::from(thickness.0),
        f64::from(thickness.1),
        f64::from(thickness.2),
        f64::from(thickness.3),
    );
    let corner_radius = match element.get_value(PropertyIndex(corner_radius_property)) {
        Value::Struct(StructValue::CornerRadius(value)) => value,
        _ => CornerRadius::default(),
    };
    (thickness, corner_radius)
}

fn thickness_f64(element: &DependencyObject, property: u32) -> (f64, f64, f64, f64) {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Thickness(t)) => (t.left, t.top, t.right, t.bottom),
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

/// `BorderVisual.RebuildPathsAndCornerClip`/`Paint` for `Border`.
fn border_record(
    element: &DependencyObject,
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
) {
    let background_sizing = match element.get_value(PropertyIndex(PROP_BORDER_BACKGROUNDSIZING)) {
        Value::Enum(value) => value,
        _ => 0,
    };
    paint_border_box(
        element,
        PROP_BORDER_BACKGROUND,
        PROP_BORDER_BORDERBRUSH,
        rendered_border_thickness(element),
        element_corner_radius(element),
        background_sizing,
        session,
        factory,
    );
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Border`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Border;

impl Border {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BORDER_VTABLE
    }

    /// Creates an empty Border.
    pub fn create() -> Strong<DependencyObject> {
        create_border(TypeIndex(TYPE_BORDER))
    }

    /// The current `Child` when it is a `UIElement` (the property's declared type).
    pub fn child(border: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match border.get_value(PropertyIndex(PROP_BORDER_CHILD)) {
            Value::Object(child) if is_ui_element(&child) => Some(child),
            _ => None,
        }
    }

    /// Sets `Child` (`SetValue(ChildProperty, value)`).
    ///
    /// Setting the same child again removes and re-adds it in WinUI (`CBorder::SetChild`), which
    /// re-measures and re-arranges the child (`When_Child_Set_Same_Reference`); the store treats
    /// an equal value as no change, so the re-add invalidation is explicit here.
    pub fn set_child(
        border: &DependencyObject,
        child: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        let value = match child {
            Some(child) => Value::Object(child.clone()),
            None => Value::Null,
        };
        if let (Some(current), Some(new)) = (Border::child(border), child)
            && current.ptr_eq(new)
        {
            UIElement::invalidate_measure(new);
            UIElement::invalidate_measure(border);
            return Ok(());
        }
        border.set_value(PropertyIndex(PROP_BORDER_CHILD), value)
    }
}

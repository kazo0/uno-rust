//! System focus visuals (TREE-06, D-11): WinUI's focus rectangle drawn as root-owned composition
//! visuals, with no `ControlTemplate`, theme resource or Phase 4 code.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/FocusRect/FocusRectManager.cpp
//!   winui@14364e6c src/dxaml/xcp/components/FocusRect/inc/focusrectoptions.h
//!   winui@14364e6c src/dxaml/xcp/core/dll/focusmgr.cpp (GetFocusTarget :2706)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/Internal/FocusRectManager.cs
//! Implements: Microsoft.UI.Xaml.FrameworkElement, Microsoft.UI.Xaml.UIElement
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_FocusVisuals.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Controls/Given_SystemFocusVisual.cs
//!
//! **Without templates (D-11).** WinUI draws the focus rectangle with two `CBorder`s on a focus
//! host canvas (`ConfigureFocusElement`, FocusRectManager.cpp:435-510). This port rebuilds the
//! same two rectangles as a root-owned composition overlay: a container visual holding an outer
//! and an inner `ShapeVisual`, each made of four solid-colour bars (top, bottom, left, right) so
//! per-side `FocusVisual*Thickness` values are honoured. The overlay sits above the content
//! visual in the root composition tree, is not part of the element tree (not hit-testable and no
//! effect on layout), and is rebuilt every frame from the live focused element and its
//! `FocusState` (T-05-35: a rectangle can never outlive its focus).
//!
//! **Brushes.** Solid-colour `FocusVisualPrimaryBrush`/`FocusVisualSecondaryBrush` are read
//! directly; an unset or non-solid brush falls back to WinUI's C++ default colours
//! (`GetDefaultFocusOptions`, FocusRectManager.cpp:393-411: black outer, white inner).
//! An unset property reads its default from `framework_element.rs`
//! (`GetDefaultFocusVisualBrush`): `SystemControlFocusVisual*Brush`, else
//! `SystemBaseHighColor`/`SystemAltMediumColor`, which resolve from the HighContrast dictionary or
//! the HighContrast column of the built-in system colors while high contrast is on (A11Y-02), so
//! the rectangle stays visible and is rebuilt with the new colours on the next frame.

use uno_base::Weak;
use uno_composition::{Compositor, ContainerVisual, ShapeVisual};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN, PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYTHICKNESS,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYTHICKNESS, PROP_RECTANGLEGEOMETRY_RECT,
    PROP_UIELEMENT_CLIP, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, TYPE_RECTANGLEGEOMETRY,
    TYPE_SOLIDCOLORBRUSH,
};
use uno_props::{Brush, DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Matrix, RectF, Thickness};

use crate::content_root::ContentRoot;
use crate::focus_events::FocusState;
use crate::focus_properties;
use crate::focus_manager::focus_state_of;
use crate::live_tree::is_live_object;
use crate::ui_element::UIElement;

/// `GetDefaultFocusOptions` (FocusRectManager.cpp:391-411): the outer (primary) rectangle's
/// fallback colour, black `0xFF000000`.
pub const FOCUS_VISUAL_DEFAULT_PRIMARY_COLOR: u32 = 0xFF000000;
/// `GetDefaultFocusOptions` (FocusRectManager.cpp:391-411): the inner (secondary) rectangle's
/// fallback colour, white `0xFFFFFFFF`.
pub const FOCUS_VISUAL_DEFAULT_SECONDARY_COLOR: u32 = 0xFFFFFFFF;

/// `FocusRectangleOptions` (focusrectoptions.h): the bounds, thicknesses, colours and margin of
/// one focus rectangle. The outer rectangle uses `primary_*`; the inner one uses `secondary_*`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusRectOptions {
    /// `bounds`: the element's bounds in root coordinates (before the margin is applied).
    pub bounds: RectF,
    /// `firstThickness`: the outer rectangle's border thickness.
    pub primary_thickness: Thickness,
    /// `secondThickness`: the inner rectangle's border thickness.
    pub secondary_thickness: Thickness,
    /// `firstBrush` colour (solid-colour brushes only).
    pub primary_color: u32,
    /// `secondBrush` colour (solid-colour brushes only).
    pub secondary_color: u32,
    /// `FocusVisualMargin`: applied with `ShrinkRectByThickness` (a negative margin grows).
    pub margin: Thickness,
    /// `UIElement.UseSystemFocusVisuals`.
    pub use_system_focus_visuals: bool,
}

/// WinUI's default focus-rectangle options: black outer, white inner, primary thickness 2,
/// secondary thickness 1, margin 0 (`GetDefaultFocusOptions`, FocusRectManager.cpp:391-411;
/// FrameworkElement metadata defaults, generated.rs:6452-6456).
pub fn default_options() -> FocusRectOptions {
    FocusRectOptions {
        bounds: RectF::default(),
        primary_thickness: Thickness {
            left: 2.0,
            top: 2.0,
            right: 2.0,
            bottom: 2.0,
        },
        secondary_thickness: Thickness {
            left: 1.0,
            top: 1.0,
            right: 1.0,
            bottom: 1.0,
        },
        primary_color: FOCUS_VISUAL_DEFAULT_PRIMARY_COLOR,
        secondary_color: FOCUS_VISUAL_DEFAULT_SECONDARY_COLOR,
        margin: Thickness::default(),
        use_system_focus_visuals: false,
    }
}

fn use_system_focus_visuals(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_UIELEMENT_USESYSTEMFOCUSVISUALS)),
        Value::Bool(true)
    )
}

fn thickness_property(element: &DependencyObject, property: u32, fallback: Thickness) -> Thickness {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Thickness(value)) => value,
        _ => fallback,
    }
}

/// Reads a focus-visual brush colour: a solid-colour brush's `#AARRGGBB` colour with its
/// opacity, else `fallback`.
fn brush_color(element: &DependencyObject, property: u32, fallback: u32) -> u32 {
    let Value::Object(brush) = element.get_value(PropertyIndex(property)) else {
        return fallback;
    };
    if !is_assignable_from(TypeIndex(TYPE_SOLIDCOLORBRUSH), brush.type_index()) {
        // ponytail: only solid-colour focus brushes are read; gradient/image focus brushes fall
        // back to WinUI's C++ default colour. Add gradient support when a theme uses them.
        return fallback;
    }
    let color = SolidColorBrush::color(&brush).unwrap_or_default();
    crate::brush_paint::color_with_opacity(color, Brush::opacity(&brush))
}

/// Maps `rect` through `matrix` and returns its axis-aligned bounding box (row-vector 3x2).
fn transform_rect(matrix: &Matrix, rect: RectF) -> RectF {
    let corners = [
        (f64::from(rect.x), f64::from(rect.y)),
        (f64::from(rect.x + rect.width), f64::from(rect.y)),
        (f64::from(rect.x), f64::from(rect.y + rect.height)),
        (
            f64::from(rect.x + rect.width),
            f64::from(rect.y + rect.height),
        ),
    ];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in corners {
        let tx = x * matrix.m11 + y * matrix.m21 + matrix.offset_x;
        let ty = x * matrix.m12 + y * matrix.m22 + matrix.offset_y;
        min_x = min_x.min(tx);
        min_y = min_y.min(ty);
        max_x = max_x.max(tx);
        max_y = max_y.max(ty);
    }
    if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
        return RectF::default();
    }
    RectF {
        x: min_x as f32,
        y: min_y as f32,
        width: (max_x - min_x) as f32,
        height: (max_y - min_y) as f32,
    }
}

/// The element's bounds mapped to root coordinates (`TransformToVisual(nullptr)`).
pub(crate) fn global_bounds(element: &DependencyObject) -> RectF {
    let Some(element) = Weak::from_ref(element).upgrade() else {
        return RectF::default();
    };
    let size = UIElement::render_size(&element);
    let local = RectF {
        x: 0.0,
        y: 0.0,
        width: size.width,
        height: size.height,
    };
    transform_rect(&UIElement::transform_to_visual(&element, None), local)
}

/// Intersects two rects; no overlap is an empty rect at the origin.
pub(crate) fn intersect(a: RectF, b: RectF) -> RectF {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    if right <= x || bottom <= y {
        RectF::default()
    } else {
        RectF {
            x,
            y,
            width: right - x,
            height: bottom - y,
        }
    }
}

/// `UIElement.Clip`'s `RectangleGeometry.Rect` in element-local space (other geometry shapes
/// are not clipped here).
fn element_clip_rect(element: &DependencyObject) -> Option<RectF> {
    let Value::Object(geometry) = element.get_value(PropertyIndex(PROP_UIELEMENT_CLIP)) else {
        return None;
    };
    if !is_assignable_from(TypeIndex(TYPE_RECTANGLEGEOMETRY), geometry.type_index()) {
        return None;
    }
    Some(crate::geometry::rect_property(
        &geometry,
        PROP_RECTANGLEGEOMETRY_RECT,
    ))
}

/// `GetGlobalBoundsWithOptions(ignoreClipping: false)` (Uno `GetGlobalBoundsWithOptions`): the
/// element's root-space bounds intersected with its own `Clip`, every ancestor scroller's
/// viewport and `Clip`, and the window bounds. Used by `IsOffscreen`, `GetBoundingRectangle`,
/// `GetClickablePoint` and XY focus occlusion.
pub(crate) fn global_bounds_with_clipping(element: &DependencyObject) -> RectF {
    let mut bounds = global_bounds(element);
    let Some(strong) = Weak::from_ref(element).upgrade() else {
        return bounds;
    };
    if let Some(clip) = element_clip_rect(&strong) {
        bounds = intersect(bounds, transform_rect(&UIElement::transform_to_visual(&strong, None), clip));
    }
    let mut current = strong.parent();
    while let Some(ancestor) = current {
        if let Some(viewport) = crate::ui_element::scroller_viewport(&ancestor) {
            let mapped = transform_rect(&UIElement::transform_to_visual(&ancestor, None), viewport);
            bounds = intersect(bounds, mapped);
        }
        if let Some(clip) = element_clip_rect(&ancestor) {
            let mapped = transform_rect(&UIElement::transform_to_visual(&ancestor, None), clip);
            bounds = intersect(bounds, mapped);
        }
        if crate::popup::is_popup(&ancestor) {
            break;
        }
        current = ancestor.parent();
    }
    let window = crate::content_root::window_size_for(&strong);
    intersect(
        bounds,
        RectF {
            x: 0.0,
            y: 0.0,
            width: window.width,
            height: window.height,
        },
    )
}

/// Reads the six focus-visual properties of `element` (`UseSystemFocusVisuals`,
/// `FocusVisualPrimaryBrush`, `FocusVisualSecondaryBrush`, `FocusVisualPrimaryThickness`,
/// `FocusVisualSecondaryThickness`, `FocusVisualMargin`) and the element's bounds in root
/// coordinates. Unset brushes fall back to the WinUI C++ default colours.
pub fn options_for(element: &DependencyObject) -> FocusRectOptions {
    let defaults = default_options();
    FocusRectOptions {
        bounds: global_bounds(element),
        primary_thickness: thickness_property(
            element,
            PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYTHICKNESS,
            defaults.primary_thickness,
        ),
        secondary_thickness: thickness_property(
            element,
            PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYTHICKNESS,
            defaults.secondary_thickness,
        ),
        primary_color: brush_color(
            element,
            PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH,
            defaults.primary_color,
        ),
        secondary_color: brush_color(
            element,
            PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH,
            defaults.secondary_color,
        ),
        margin: thickness_property(
            element,
            PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN,
            defaults.margin,
        ),
        use_system_focus_visuals: use_system_focus_visuals(element),
    }
}

/// Whether `element` shows a system focus rectangle in `focus_state` (`GetFocusTarget`,
/// focusmgr.cpp:2706-2775): keyboard focus, `UseSystemFocusVisuals` set, live, visible and not a
/// disabled `AllowFocusWhenDisabled` element.
pub fn should_show(element: &DependencyObject, focus_state: FocusState) -> bool {
    focus_state == FocusState::Keyboard
        && use_system_focus_visuals(element)
        && is_live_object(element)
        && focus_properties::is_visible(element)
        && focus_properties::are_all_ancestors_visible(element)
        && !(focus_properties::allow_focus_when_disabled(element)
            && !focus_properties::is_enabled(element))
}

/// `ShrinkRectByThickness` (math.cpp:1374): a negative margin grows the rectangle.
fn shrink_rect_by_thickness(bounds: RectF, margin: Thickness) -> RectF {
    let left = margin.left as f32;
    let top = margin.top as f32;
    let right = margin.right as f32;
    let bottom = margin.bottom as f32;
    RectF {
        x: bounds.x + left,
        y: bounds.y + top,
        width: (bounds.width - (left + right)).max(0.0),
        height: (bounds.height - (top + bottom)).max(0.0),
    }
}

/// The inner rectangle's bounds (`ConfigureFocusElement`, FocusRectManager.cpp:446-452). Upstream
/// subtracts `firstThickness.left + firstThickness.right` from the height as well; kept as-is.
fn inner_rect(outer: RectF, first: Thickness) -> RectF {
    let left = first.left as f32;
    let top = first.top as f32;
    let right = first.right as f32;
    RectF {
        x: outer.x + left,
        y: outer.y + top,
        width: (outer.width - (left + right)).max(0.0),
        height: (outer.height - (left + right)).max(0.0),
    }
}

/// The applied overlay state for one focused element: the outer and inner rectangle bounds and
/// their border styles. Compared each frame so an idle frame rebuilds nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AppliedFocusRect {
    /// The outer and inner rectangles in the element's local coordinate space.
    outer: RectF,
    inner: RectF,
    /// The element's local-to-root transform (`TransformToVisual(root)`), so the focus visual
    /// follows the element's transforms (including rotation) instead of its axis-aligned bounds.
    transform: [f32; 6],
    primary_thickness: Thickness,
    secondary_thickness: Thickness,
    primary_color: u32,
    secondary_color: u32,
}

fn applied_rect(element: &DependencyObject) -> Option<AppliedFocusRect> {
    let focus_state = focus_state_of(element);
    if !should_show(element, focus_state) {
        return None;
    }
    let options = options_for(element);
    let size = UIElement::render_size(element);
    let local_bounds = RectF {
        x: 0.0,
        y: 0.0,
        width: size.width,
        height: size.height,
    };
    let outer = shrink_rect_by_thickness(local_bounds, options.margin);
    let inner = inner_rect(outer, options.primary_thickness);
    let element = Weak::from_ref(element).upgrade()?;
    let matrix = UIElement::transform_to_visual(&element, None);
    let transform = [
        matrix.m11 as f32,
        matrix.m12 as f32,
        matrix.m21 as f32,
        matrix.m22 as f32,
        matrix.offset_x as f32,
        matrix.offset_y as f32,
    ];
    Some(AppliedFocusRect {
        outer,
        inner,
        transform,
        primary_thickness: options.primary_thickness,
        secondary_thickness: options.secondary_thickness,
        primary_color: options.primary_color,
        secondary_color: options.secondary_color,
    })
}

/// Widens a row-vector 3x2 transform into the 4x4 the composition visual takes.
fn mat4x4_from_3x2(m: &[f32; 6]) -> [f32; 16] {
    [
        m[0], m[1], 0.0, 0.0, //
        m[2], m[3], 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        m[4], m[5], 0.0, 1.0,
    ]
}

/// Builds one focus rectangle as a `ShapeVisual` of four solid-colour bars (top, bottom, left,
/// right) so per-side thicknesses are honoured; geometry offsets are in the element's local
/// coordinates and the visual's transform places it in root coordinates.
fn build_rectangle(
    compositor: &Compositor,
    rect: RectF,
    border: Thickness,
    color: u32,
) -> ShapeVisual {
    let visual = compositor.create_shape_visual();
    visual
        .as_visual()
        .set_size(rect.width.max(0.0), rect.height.max(0.0));
    let left = border.left as f32;
    let top = border.top as f32;
    let right = border.right as f32;
    let bottom = border.bottom as f32;
    let inner_height = (rect.height - top - bottom).max(0.0);
    let bars = [
        RectF {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: top,
        },
        RectF {
            x: rect.x,
            y: rect.y + rect.height - bottom,
            width: rect.width,
            height: bottom,
        },
        RectF {
            x: rect.x,
            y: rect.y + top,
            width: left,
            height: inner_height,
        },
        RectF {
            x: rect.x + rect.width - right,
            y: rect.y + top,
            width: right,
            height: inner_height,
        },
    ];
    for bar in bars {
        if bar.width <= 0.0 || bar.height <= 0.0 {
            continue;
        }
        let shape = compositor.create_sprite_shape();
        let geometry = compositor.create_rectangle_geometry();
        geometry.set_offset(bar.x, bar.y);
        geometry.set_size(bar.width, bar.height);
        shape.set_geometry(Some(&geometry.as_geometry()));
        let brush = compositor.create_color_brush_with_color(color);
        shape.set_fill_brush(Some(&brush.as_brush()));
        visual.shapes().add(&shape);
    }
    visual
}

/// Per-root focus-overlay state owned by `ContentRootState`: the overlay container and the
/// options last applied (an idle frame rebuilds nothing).
#[derive(Default)]
pub(crate) struct FocusOverlayState {
    container: Option<ContainerVisual>,
    applied: Option<AppliedFocusRect>,
}

impl FocusOverlayState {
    pub(crate) fn container(&self) -> Option<ContainerVisual> {
        self.container.clone()
    }

    pub(crate) fn container_mut(&mut self) -> &mut Option<ContainerVisual> {
        &mut self.container
    }

    pub(crate) fn applied(&self) -> Option<AppliedFocusRect> {
        self.applied
    }

    pub(crate) fn set_applied(&mut self, applied: Option<AppliedFocusRect>) {
        self.applied = applied;
    }
}

/// Rebuilds the root's focus overlay from the live focused element and its `FocusState`
/// (`UpdateFocusRect`, FocusRectManager.cpp:702). Returns the overlay container when it holds a
/// visible rectangle, so `prepare_frame` attaches it after the content visual.
pub fn update_overlay(root: &ContentRoot) -> Option<ContainerVisual> {
    let root_state = root.state();
    let focused = root_state.focus_state().borrow().focused_element();
    let desired = focused.as_ref().and_then(|element| applied_rect(element));

    let mut overlay = root_state.focus_overlay_state().borrow_mut();
    if overlay.applied() == desired {
        return desired.and(overlay.container());
    }
    let container = overlay
        .container_mut()
        .get_or_insert_with(|| crate::composition_target::shared_compositor().create_container_visual())
        .clone();
    container.children().remove_all();
    if let Some(applied) = desired {
        let compositor = crate::composition_target::shared_compositor();
        let transform = mat4x4_from_3x2(&applied.transform);
        let outer = build_rectangle(
            &compositor,
            applied.outer,
            applied.primary_thickness,
            applied.primary_color,
        );
        let inner = build_rectangle(
            &compositor,
            applied.inner,
            applied.secondary_thickness,
            applied.secondary_color,
        );
        outer.as_visual().set_transform_matrix(&transform);
        inner.as_visual().set_transform_matrix(&transform);
        let children = container.children();
        for rectangle in [outer.as_visual(), inner.as_visual()] {
            // Both are new, so nothing refuses them.
            let inserted = children.insert_at_top(rectangle);
            debug_assert!(inserted.is_ok(), "focus rectangle: {inserted:?}");
        }
    }
    overlay.set_applied(desired);
    desired.map(|_| container)
}

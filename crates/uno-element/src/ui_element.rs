//! `Microsoft.UI.Xaml.UIElement`: the base class of every element (TREE-01 structure).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp
//!   winui@14364e6c src/dxaml/xcp/components/elements/UIElement.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/UIElement_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.cs
//! Implements: Microsoft.UI.Xaml.UIElement
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_BorderVisual.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Opacity.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.TransformToVisual.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ContainerVisual.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ShapeVisual.cs
//!
//! Phase 2 lands the object-model slice: the class vtable in the
//! DependencyObject -> UIElement -> FrameworkElement chain, the type check other element
//! classes use, and `AddHandler`/`RemoveHandler` (`CUIElement::AddEventListener`, :1880-1925;
//! a Loaded handler added to a live element joins the pending Loaded list). Enter/Leave
//! (`EnterImpl` :1251, `LeaveImpl` :1625) are the iterative walks in `live_tree`.
//! Layout and rendering are Phase 3 (those members are reported as not present by the port
//! tracker).

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_composition::{Compositor, ContainerVisual, Visual};
use uno_gfx::{GeometryFillRule, PathData};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, property_info};
use uno_meta::tables::{
    PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_FLAG_AFFECTS_ARRANGE, PROP_FLAG_AFFECTS_MEASURE,
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_GRID_COLUMN, PROP_GRID_COLUMNSPAN, PROP_GRID_ROW,
    PROP_GRID_ROWSPAN, PROP_RELATIVEPANEL_ABOVE, PROP_RELATIVEPANEL_ALIGNBOTTOMWITH,
    PROP_RELATIVEPANEL_ALIGNBOTTOMWITHPANEL, PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITH,
    PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITHPANEL, PROP_RELATIVEPANEL_ALIGNLEFTWITH,
    PROP_RELATIVEPANEL_ALIGNLEFTWITHPANEL, PROP_RELATIVEPANEL_ALIGNRIGHTWITH,
    PROP_RELATIVEPANEL_ALIGNRIGHTWITHPANEL, PROP_RELATIVEPANEL_ALIGNTOPWITH,
    PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL, PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITH,
    PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITHPANEL, PROP_RELATIVEPANEL_BELOW,
    PROP_CONTROL_ISENABLED, PROP_RELATIVEPANEL_LEFTOF, PROP_RELATIVEPANEL_RIGHTOF,
    PROP_UIELEMENT_ACCESSKEY, PROP_UIELEMENT_ACCESSKEYSCOPEOWNER, PROP_UIELEMENT_CLIP,
    PROP_UIELEMENT_ISACCESSKEYSCOPE, PROP_UIELEMENT_KEYBOARDACCELERATORS, PROP_UIELEMENT_OPACITY,
    PROP_UIELEMENT_RENDERTRANSFORM,
    PROP_UIELEMENT_RENDERTRANSFORMORIGIN, PROP_UIELEMENT_USELAYOUTROUNDING,
    PROP_UIELEMENT_VISIBILITY, PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN,
    PROP_VARIABLESIZEDWRAPGRID_ROWSPAN, TYPE_FRAMEWORKELEMENT, TYPE_TEXTBLOCK,
    TYPE_UIELEMENT,
};
use uno_props::diagnostics::DiagnosticKind;
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value, visual_sync,
};
use uno_types::{Matrix, PointF, RectF, SizeF};

use crate::border::CornerClipSpec;
use crate::content_root::rasterization_scale_for;
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::event_manager::{add_app_handler_record, add_handler_record, remove_handler_record};
use crate::keyboard_accelerator::{KeyboardAcceleratorCollection, ProcessKeyboardAcceleratorEventArgs};
use crate::layout_manager::Level;
use crate::layout_storage::LayoutStorage;
use crate::routed_event::{EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
use crate::theme_layer;
use crate::transform::{IDENTITY_3X2, Transform, mat3x2_mul};

pub(crate) static UI_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    validate_set: Some(ui_element_validate_set),
    on_property_changed: Some(ui_element_property_changed),
    default_value: Some(|_, property| theme_layer::default_value(property)),
    ..ClassVTable::EMPTY
};

/// `UIElement::put_AccessKeyScopeOwnerImpl` (UIElement_Partial.cpp:3099-3124): the scope owner
/// must be a `FlyoutBase`, `UIElement` or `TextElement`, and a `UIElement` owner must have
/// `IsAccessKeyScope` set; otherwise the write fails with `E_INVALIDARG` and nothing changes.
fn ui_element_validate_set(
    _object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if property != PropertyIndex(PROP_UIELEMENT_ACCESSKEYSCOPEOWNER) {
        return Ok(());
    }
    let Value::Object(owner) = value else {
        return Ok(());
    };
    if !crate::access_keys::is_valid_ak_owner_type(owner) {
        return Err(PropertyError::InvalidValue);
    }
    if is_ui_element(owner) && !crate::access_keys::is_access_key_scope(owner) {
        return Err(PropertyError::InvalidValue);
    }
    Ok(())
}

/// `CUIElement::OnPropertySet` (uielement.cpp:763-1060): a property whose metadata carries
/// `AffectsMeasure`/`AffectsArrange` propagates layout dirty to the element and its ancestors
/// (`CDependencyObject::PropagateLayoutDirty`, PropertySystem.cpp:1970-1973). `Canvas.Left`/
/// `Canvas.Top` changes invalidate the parent's arrange (Uno `Canvas.OnLeftChanged`/
/// `OnTopChanged`, Canvas.cs:23-33/40-50), and a `Visibility` change invalidates the parent's
/// measure so layout algorithms that inspect child visibility (StackPanel spacing) re-evaluate
/// (Uno `UIElement.OnVisibilityChanged`, UIElement.cs:573-581).
fn ui_element_property_changed(object: &DependencyObject, change: &PropertyChange) {
    // A collapsed or disabled element loses its pointer captures (TREE-04, T-05-13).
    if change.property == PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)
        && matches!(change.new_value, Value::Enum(1))
    {
        crate::pointer_capture::release_all_for(object);
    }
    if change.property == PropertyIndex(uno_meta::tables::PROP_CONTROL_ISENABLED)
        && matches!(change.new_value, Value::Bool(false))
    {
        crate::pointer_capture::release_all_for(object);
    }
    // `CUIElement::CoerceIsEnabled` (uielement.cpp:6204-6227): an effective `IsEnabled` change
    // (the app's value or a coercion) raises the event, then coerces the controls below.
    if change.property == PropertyIndex(PROP_CONTROL_ISENABLED) {
        crate::control::raise_is_enabled_changed(object, !matches!(change.new_value, Value::Bool(false)));
        coerce_is_enabled_on_visual_children(object, !matches!(change.new_value, Value::Bool(false)));
    }
    // Access-key property hooks, each at the site upstream calls the export from:
    // `uielement.cpp:799` (Visibility), `:1014` (AccessKey), `:6230` (IsEnabled).
    if change.property == PropertyIndex(PROP_UIELEMENT_VISIBILITY)
        && change.old_value != change.new_value
    {
        crate::access_keys::on_visibility_property_changed(
            object,
            !matches!(change.new_value, Value::Enum(1)),
        );
    }
    if change.property == PropertyIndex(PROP_UIELEMENT_ACCESSKEY) {
        crate::access_keys::on_access_key_property_changed(object);
    }
    if change.property == PropertyIndex(PROP_UIELEMENT_ISACCESSKEYSCOPE)
        || change.property == PropertyIndex(PROP_UIELEMENT_ACCESSKEYSCOPEOWNER)
    {
        crate::access_keys::on_scope_property_changed(object);
    }
    if change.property == PropertyIndex(PROP_CONTROL_ISENABLED) {
        crate::access_keys::on_is_enabled_property_changed(
            object,
            matches!(change.new_value, Value::Bool(true)),
        );
    }
    // The flyout resolves its `XamlRoot` through the element before it is shown, as a
    // `Button.Flyout` does. From the change's values: `get_value` creates the default menu of a
    // text control.
    if change.property == PropertyIndex(uno_meta::tables::PROP_UIELEMENT_CONTEXTFLYOUT)
        && let Some(element) = Weak::from_ref(object).upgrade()
    {
        if let Value::Object(flyout) = &change.old_value {
            crate::flyout_base::set_attached_owner(flyout, None);
        }
        if let Value::Object(flyout) = &change.new_value {
            crate::flyout_base::set_attached_owner(flyout, Some(&element));
        }
    }
    // A focused element (or focused descendant) that is collapsed or disabled hands focus to
    // the next focusable element (TREE-06; uielement.cpp:6481, Control.cpp:1503).
    crate::focus_manager::on_element_property_changed(object, change);
    // `UIElement_CanBeScrollAnchor` (uielement.cpp:861): auto-register/unregister with the
    // nearest IScrollAnchorProvider ancestor.
    if change.property == PropertyIndex(uno_meta::tables::PROP_UIELEMENT_CANBESCROLLANCHOR)
        && let Some(element) = Weak::from_ref(object).upgrade()
    {
        crate::repeater::viewport_manager_with_platform_features::
            update_anchor_candidate_on_parent_scroll_provider(
                &element,
                matches!(change.new_value, Value::Bool(true)),
            );
    }
    if is_ui_element(object)
        && let Some(prop) = property_info(change.property)
    {
        let flags = prop.flags();
        if flags & PROP_FLAG_AFFECTS_MEASURE != 0 {
            UIElement::invalidate_measure(object);
        }
        if flags & PROP_FLAG_AFFECTS_ARRANGE != 0 {
            UIElement::invalidate_arrange(object);
        }
    }
    // `CUIElement::NWSetTransformDirty` / Uno `OnRenderTransformChanged`: a render transform or
    // origin change updates the owner's visual transform matrix only — no re-measure and no
    // content re-record. The element registers itself as a weak owner of the transform so later
    // transform property changes notify it (one type-erased observer, no closures).
    if change.property == PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM) {
        if let Value::Object(old) = &change.old_value
            && Transform::is_transform(old)
        {
            crate::transform::unregister_transform_owner(old, object);
        }
        object.render_state_mut::<ElementRenderState, _>(|state| {
            state.registered_transform = None;
        });
        // At once, and not only by the visual sync: a storyboard that skips to its end before the
        // first frame looks for the element of the transform (a CommandBar that is loaded open).
        if let Some(element) = Weak::from_ref(object).upgrade() {
            sync_render_transform_owner(&element);
        }
        UIElement::on_render_transform_changed(object);
    }
    if change.property == PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN)
        || theme_layer::is_transform_origin(change.property)
    {
        UIElement::on_render_transform_changed(object);
    }
    // Uno `OnFlowDirectionChanged`: the element-level mirror transform is part of the visual
    // transform matrix (`GetFlowDirectionTransform`).
    if change.property == PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION) {
        UIElement::on_render_transform_changed(object);
    }
    // A replaced Background/BorderBrush/Foreground brush loses this element as an owner; the
    // visual sync links the new brush (Uno `Brush.SetupBrushChanged`).
    crate::brush_paint::on_brush_property_changed(object, change);
    // Scalar transitions animate Opacity/Rotation changes over their Duration.
    crate::simple_transitions::on_scalar_property_changed(object, change);
    // `CUIElement::NWSetClipDirty` / Uno `ApplyClip`: a Clip change updates the visual's clip
    // immediately and marks it transform-dirty only (no content re-record).
    if change.property == PropertyIndex(PROP_UIELEMENT_CLIP) {
        if object.class().find_scroller_viewport().is_some()
            || is_assignable_from(TypeIndex(uno_meta::tables::TYPE_SCROLLVIEWER), object.type_index())
        {
            // Like a Shape's Data, the Clip can change in place, including its transform.
            crate::geometry::relink(object, Weak::from_ref(object), change);
            crate::layout_manager::note_viewport_change(object);
        }
        if let Value::Object(old) = &change.old_value
            && old.parent().is_some_and(|parent| address(&parent) == address(object))
        {
            old.set_parent(None);
        }
        // Parented like a transform (`register_transform_owner`), for an animation of the
        // geometry's own transform.
        if let Some(clip) = element_clip(object)
            && clip.parent().is_none()
            && let Some(element) = Weak::from_ref(object).upgrade()
        {
            clip.set_parent(Some(&element));
        }
        if let Some(visual) = UIElement::existing_visual(object) {
            let key = element_clip(object).map(|geometry| clip_key(&geometry));
            apply_element_clip(object, &visual, key);
        }
    }
    if (change.property == PropertyIndex(PROP_CANVAS_LEFT)
        || change.property == PropertyIndex(PROP_CANVAS_TOP))
        && let Some(parent) = object.parent()
    {
        UIElement::invalidate_arrange(&parent);
    }
    if change.property == PropertyIndex(PROP_UIELEMENT_VISIBILITY)
        && let Some(parent) = object.parent()
    {
        UIElement::invalidate_measure(&parent);
    }
    // Uno `Grid.OnRowChanged`/`OnColumnChanged`/`OnRowSpanChanged`/`OnColumnSpanChanged`
    // (Grid.Properties.cs:86-181): a Grid child's cell placement change invalidates the
    // parent Grid's measure, so the Grid re-runs its layout with the new cell.
    if (change.property == PropertyIndex(PROP_GRID_ROW)
        || change.property == PropertyIndex(PROP_GRID_COLUMN)
        || change.property == PropertyIndex(PROP_GRID_ROWSPAN)
        || change.property == PropertyIndex(PROP_GRID_COLUMNSPAN))
        && let Some(parent) = object.parent()
    {
        UIElement::invalidate_measure(&parent);
    }
    // Uno `RelativePanel.OnPositioningChanged` (RelativePanel.Properties.cs:536-553): changing
    // any RelativePanel attached constraint on a child invalidates the parent panel's measure so
    // it rebuilds its constraint graph.
    if is_relative_panel_attached(change.property)
        && let Some(parent) = object.parent()
    {
        UIElement::invalidate_measure(&parent);
    }
    // WinUI `VariableSizedWrapGrid::OnPropertyChanged2` (VariableSizedWrapGrid_Partial.cpp:44-45)
    // treats RowSpan/ColumnSpan changes as measure-invalidating: a child's span change invalidates
    // the parent panel's measure so its occupancy map is rebuilt.
    if (change.property == PropertyIndex(PROP_VARIABLESIZEDWRAPGRID_ROWSPAN)
        || change.property == PropertyIndex(PROP_VARIABLESIZEDWRAPGRID_COLUMNSPAN))
        && let Some(parent) = object.parent()
    {
        UIElement::invalidate_measure(&parent);
    }
}

/// Whether `property` is one of the sixteen `RelativePanel.*` attached constraint properties.
fn is_relative_panel_attached(property: PropertyIndex) -> bool {
    matches!(
        property.0,
        PROP_RELATIVEPANEL_ABOVE
            | PROP_RELATIVEPANEL_ALIGNBOTTOMWITH
            | PROP_RELATIVEPANEL_ALIGNBOTTOMWITHPANEL
            | PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITH
            | PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITHPANEL
            | PROP_RELATIVEPANEL_ALIGNLEFTWITH
            | PROP_RELATIVEPANEL_ALIGNLEFTWITHPANEL
            | PROP_RELATIVEPANEL_ALIGNRIGHTWITH
            | PROP_RELATIVEPANEL_ALIGNRIGHTWITHPANEL
            | PROP_RELATIVEPANEL_ALIGNTOPWITH
            | PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL
            | PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITH
            | PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITHPANEL
            | PROP_RELATIVEPANEL_BELOW
            | PROP_RELATIVEPANEL_LEFTOF
            | PROP_RELATIVEPANEL_RIGHTOF
    )
}

/// Per-element render state stored in the object's type-erased render slot (plan 03-12):
/// the element's composition visual (Uno's `UIElement._visual`) and its render-dirty flag.
#[derive(Default)]
pub(crate) struct ElementRenderState {
    /// XamlBindingHelper.DataTemplateComponent, retained while this visual is recycled.
    pub(crate) template_component: Option<std::rc::Rc<dyn crate::repeater::DataTemplateComponent>>,
    /// The element's `ContainerVisual`, created lazily on first access.
    pub(crate) visual: Option<Visual>,
    /// The element's render inputs changed and its content must be re-recorded on the next frame.
    render_dirty: bool,
    /// The visual was handed to code outside the framework, which may write to it.
    exposed: bool,
    /// `BorderVisual.BorderThickness` (Uno `BorderHelper.UpdateBorderThickness`): the layout-rounded
    /// border thickness captured when `BorderThickness`/`UseLayoutRounding` changed.
    pub(crate) rendered_border_thickness: Option<(f64, f64, f64, f64)>,
    /// Layout transform (row-vector 3x2 matrix `[m11, m12, m21, m22, m31, m32]`) pushed onto
    /// the element's visual by the layout pass. Viewbox sets its child's scale here
    /// (`CViewbox`'s `ScaleTransform` on its container, Viewbox.cpp:20-21); `None` is identity.
    pub(crate) layout_transform: Option<[f32; 6]>,
    /// Address of the `RenderTransform` this element registered as a weak owner of, so the
    /// visual sync registers it once (`sync_render_transform_owner`).
    pub(crate) registered_transform: Option<usize>,
    /// The geometry inputs the visual's `UIElement.Clip` composition clip was built from.
    clip_state: Option<ClipKey>,
    /// The rounded rect the visual's CornerRadius children clip was built from.
    children_clip_state: Option<CornerClipSpec>,
    /// `(brush property, brush address)` pairs the visual sync registered this element as an
    /// owner of (`brush_paint::sync_brush_owners`).
    pub(crate) registered_brushes: Vec<(u32, usize)>,
    /// The hidden opacity, transform and clip of the generated animations, once there was one.
    pub(crate) theme_layer: Option<Box<theme_layer::ThemeLayer>>,
}

/// The geometry inputs a `UIElement.Clip` composition clip was built from, so the sync rebuilds
/// the path only when the geometry, its rectangle/radii or its transform changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClipKey {
    geometry: usize,
    matrix: [f32; 6],
    rect: [f32; 4],
    radius_x: f32,
    radius_y: f32,
}

/// `CUIElement::IsCollapsed` (components/elements/UIElement.cpp:1662): `Visibility` is
/// `Collapsed` (enum value 1; `Visible` is 0 and the default).
pub(crate) fn is_collapsed(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(1)
    )
}

/// `OnProcessKeyboardAccelerators(args)`: called with the accelerator key before the public
/// `ProcessKeyboardAccelerators` event; setting `Handled` stops accelerator processing and skips
/// the event.
pub type OnProcessKeyboardAcceleratorsFn =
    fn(element: &Strong<DependencyObject>, args: &mut ProcessKeyboardAcceleratorEventArgs);

/// The `UIElement` overridables a subclass replaces, on the subclass's `overrides` slot. A `None`
/// slot inherits the base behaviour; an override that wants it calls the matching `*_base`
/// entry point (C#'s `base.OnProcessKeyboardAccelerators(args)`).
pub struct UIElementOverrides {
    /// `OnProcessKeyboardAccelerators` (`UIElement::OnProcessKeyboardAcceleratorsImpl`,
    /// UIElement_Partial.cpp:1593); the base is [`UIElement::on_process_keyboard_accelerators_base`].
    pub on_process_keyboard_accelerators: Option<OnProcessKeyboardAcceleratorsFn>,
}

impl UIElementOverrides {
    /// A table that overrides nothing.
    pub const NONE: UIElementOverrides = UIElementOverrides {
        on_process_keyboard_accelerators: None,
    };
}

/// `UIElementGenerated::OnProcessKeyboardAcceleratorsProtected`: the most derived
/// `OnProcessKeyboardAccelerators` override, else the base implementation.
pub(crate) fn on_process_keyboard_accelerators_protected(
    element: &Strong<DependencyObject>,
    args: &mut ProcessKeyboardAcceleratorEventArgs,
) {
    match element
        .class()
        .overrides_chain::<UIElementOverrides>()
        .find_map(|table| table.on_process_keyboard_accelerators)
    {
        Some(on_process_keyboard_accelerators) => on_process_keyboard_accelerators(element, args),
        None => UIElement::on_process_keyboard_accelerators_base(element, args),
    }
}

/// Entry points for `Microsoft.UI.Xaml.UIElement`; instances are `Strong<DependencyObject>`
/// like every other object.
pub struct UIElement;

impl UIElement {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &UI_ELEMENT_VTABLE
    }

    /// Registers `handler` for `event` on `element` (`UIElement.AddHandler`; also what `+=`
    /// does, with `handled_events_too == false`). Handlers on one element run in registration
    /// order. `release`, when given, is called once with `ctx` when the handler is removed or
    /// the element is freed; `ctx` must not hold a strong reference to `element` (use a weak
    /// one) or the element can never be freed.
    pub fn add_handler(
        element: &Strong<DependencyObject>,
        event: EventIndex,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
        handled_events_too: bool,
    ) -> HandlerToken {
        add_app_handler_record(element, event, handler, ctx, release, handled_events_too)
    }

    /// [`UIElement::add_handler`] for a listener that belongs to the port, not to the app: the
    /// guard against endless handlers (`uno_props::handler_nesting`) leaves it out only at its hard
    /// limit.
    #[doc(hidden)]
    pub fn add_framework_handler(
        element: &Strong<DependencyObject>,
        event: EventIndex,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
        handled_events_too: bool,
    ) -> HandlerToken {
        add_handler_record(element, event, handler, ctx, release, handled_events_too)
    }

    /// Removes the handler registered under `token` and calls its `release` once. Returns
    /// whether a handler was removed (an unknown token is a no-op, as in WinUI).
    pub fn remove_handler(element: &DependencyObject, token: HandlerToken) -> bool {
        remove_handler_record(element, token).is_some()
    }

    /// `UIElement.Measure(availableSize)` (`CUIElement::Measure`, uielement.cpp:3909-4045; Uno
    /// `DoMeasure`, UIElement.Layout.crossruntime.cs:216-334). Runs `MeasureCore` when the
    /// element is measure-dirty or the constraint changed (WinUI's early-out); when only a
    /// descendant is dirty (the element is on the measure dirty path), bypasses this element's
    /// `MeasureOverride` and measures the dirty children with their previous constraint instead.
    /// The inner loop is bounded by [`MAX_LAYOUT_ITERATIONS`], and takes one turn over all children
    /// in a layout that does not come to rest (`layout_manager::one_turn`). No borrow is held across the
    /// class override callout (ADR 0003, T-03-07).
    ///
    /// An element that is nested too deep (`layout_manager::enter`) is left out: it measures to 0x0
    /// and arranges to 0x0, its children are not visited, and it keeps neither a constraint nor a
    /// slot, so it is laid out as usual when it stands higher in the tree.
    ///
    /// NaN counts as 0. WinUI's call fails (UIElement_Partial.cpp:279-311), this one has no result,
    /// and NaN would never equal the constraint of the last measure.
    pub fn measure(element: &Strong<DependencyObject>, mut available: SizeF) {
        let replaced = zero_if(f32::is_nan, [&mut available.width, &mut available.height]);
        let (dirty, dirty_path, previous, to_record) = element.with_layout_storage::<LayoutStorage, _>(|state| {
            let to_record = replaced && !state.measure_number_replaced;
            // The walk along the dirty path gives the constraint of the last measure again.
            if replaced || state.previous_available_size != Some(available) {
                state.measure_number_replaced = replaced;
            }
            (
                state.measure_dirty,
                state.measure_dirty_path,
                state.previous_available_size,
                to_record,
            )
        });
        if to_record {
            record_replaced_number(element, "UIElement.Measure");
        }
        let mut is_dirty = dirty || previous != Some(available);
        if !is_dirty && !dirty_path {
            return;
        }

        let mut remaining = crate::layout_manager::MAX_LAYOUT_ITERATIONS;
        while remaining > 0 {
            remaining -= 1;
            if is_dirty {
                // Clear the flags before the override so the element can re-invalidate itself
                // (Uno DoMeasure, UIElement.Layout.crossruntime.cs:247-249).
                element.with_layout_storage::<LayoutStorage, _>(|state| {
                    state.measure_dirty = false;
                    state.measure_dirty_path = false;
                    state.on_measure_stack = true;
                });
                let previous_desired = Self::desired_size(element);
                let level = crate::layout_manager::enter(Level::Measure);
                let allowed = level.is_some();
                let desired = if !allowed || is_collapsed(element) || !is_framework_element(element) {
                    // `CUIElement::MeasureInternal` (uielement.cpp:4065-4078): a collapsed
                    // element is layout-suspended and measures to 0x0 without MeasureCore.
                    SizeF::default()
                } else {
                    crate::framework_element::measure_core(element, available)
                };
                drop(level);
                element.with_layout_storage::<LayoutStorage, _>(|state| {
                    state.on_measure_stack = false;
                    state.previous_available_size = allowed.then_some(available);
                    state.desired_size = desired;
                });
                // MeasureInternal calls InvalidateArrange (uielement.cpp:4082).
                Self::invalidate_arrange(element);
                // `OnChildDesiredSizeChanged` (uielement.cpp:4184): a changed desired size
                // invalidates the parent.
                if desired != previous_desired
                    && let Some(parent) = element.parent()
                {
                    Self::invalidate_measure(&parent);
                }
                break;
            }

            // `GetIsOnMeasureDirtyPath` (uielement.cpp:3978-4013): bypass this element's
            // MeasureCore and measure the children on the dirty path with their previous
            // constraint. A popup's child is measured by the popup root, not by the popup.
            element.with_layout_storage::<LayoutStorage, _>(|state| {
                state.measure_dirty_path = false;
            });
            if crate::popup::is_popup(element) {
                break;
            }
            let Some(level) = crate::layout_manager::enter(Level::Path) else {
                // Left out by the branch above.
                is_dirty = true;
                continue;
            };
            let mut child_changed = false;
            for child in crate::live_tree::children_of(element) {
                if !Self::requires_measure(&child) {
                    continue;
                }
                let previous_desired = Self::desired_size(&child);
                let child_available = child
                    .layout_storage::<LayoutStorage, _>(|state| state.previous_available_size)
                    .flatten()
                    .unwrap_or(available);
                Self::measure(&child, child_available);
                if Self::desired_size(&child) != previous_desired {
                    child_changed = true;
                    if !crate::layout_manager::one_turn() {
                        break;
                    }
                }
            }
            drop(level);
            if child_changed && !crate::layout_manager::one_turn() {
                // A child's desired size changed, which invalidated this element: re-measure it.
                crate::layout_manager::count_second_turn();
                is_dirty = true;
                continue;
            }
            break;
        }
    }

    /// `UIElement.Arrange(finalRect)` (`CUIElement::Arrange`, uielement.cpp:4221-4340; Uno
    /// `DoArrange`, UIElement.Layout.crossruntime.cs:350-493). Rounds the slot through
    /// `LayoutRound` when `UseLayoutRounding` is set, measures first if the element is still
    /// measure-dirty (`ArrangeInternal`, uielement.cpp:4385), runs `ArrangeCore`, or walks the
    /// children on the arrange dirty path when only a descendant is dirty. A changed render size
    /// queues the element for `SizeChanged` (framework.cpp:1877).
    ///
    /// The walk along the dirty path turns up to [`MAX_LAYOUT_ITERATIONS`] times; once one of them
    /// did in this pass, each takes one turn over all children (`layout_manager::one_turn`).
    ///
    /// A number that is NaN or infinite counts as 0. WinUI's call fails
    /// (UIElement_Partial.cpp:313-345), this one has no result.
    pub fn arrange(element: &Strong<DependencyObject>, final_rect: RectF) {
        let mut rect = final_rect;
        let replaced = zero_if(
            |number| !number.is_finite(),
            [&mut rect.x, &mut rect.y, &mut rect.width, &mut rect.height],
        );
        if use_layout_rounding(element) {
            let scale = rasterization_scale_for(element);
            rect.x = layout_round_value(rect.x, scale);
            rect.y = layout_round_value(rect.y, scale);
            rect.width = layout_round_value(rect.width, scale);
            rect.height = layout_round_value(rect.height, scale);
        }
        let (dirty, dirty_path, stored, to_record) = element.with_layout_storage::<LayoutStorage, _>(|state| {
            let to_record = replaced && !state.arrange_number_replaced;
            if replaced || state.final_rect != Some(rect) {
                state.arrange_number_replaced = replaced;
            }
            (state.arrange_dirty, state.arrange_dirty_path, state.final_rect, to_record)
        });
        if to_record {
            record_replaced_number(element, "UIElement.Arrange");
        }
        if !dirty && !dirty_path && stored == Some(rect) {
            return;
        }

        let mut remaining = crate::layout_manager::MAX_LAYOUT_ITERATIONS;
        loop {
            if remaining == 0 {
                Self::leave_arrange_to_the_pass(element);
                break;
            }
            remaining -= 1;
            // ArrangeInternal measures first when the element is still measure-dirty
            // (uielement.cpp:4385).
            let measure_pending = element.with_layout_storage::<LayoutStorage, _>(|state| {
                state.measure_dirty || state.measure_dirty_path
            });
            if measure_pending {
                let available = element
                    .layout_storage::<LayoutStorage, _>(|state| state.previous_available_size)
                    .flatten()
                    .unwrap_or(SizeF {
                        width: rect.width,
                        height: rect.height,
                    });
                Self::measure(element, available);
            }

            let (dirty, dirty_path, stored) = element.with_layout_storage::<LayoutStorage, _>(|state| {
                (state.arrange_dirty, state.arrange_dirty_path, state.final_rect)
            });
            if dirty || stored != Some(rect) {
                element.with_layout_storage::<LayoutStorage, _>(|state| {
                    state.arrange_dirty = false;
                    state.arrange_dirty_path = false;
                    state.on_arrange_stack = true;
                    // The slot is stored before ArrangeCore so code invoked during arrange sees it
                    // (WinUI sets FinalRect after; Uno before, so an oracle scene reading the slot
                    // in ArrangeOverride agrees).
                    state.final_rect = Some(rect);
                });
                let old_render_size = Self::render_size(element);
                let level = crate::layout_manager::enter(Level::Arrange);
                if level.is_none() || is_collapsed(element) {
                    // `CUIElement::ArrangeInternal` (uielement.cpp:4365-4371): layout-suspended
                    // elements record the slot and skip ArrangeCore; RenderSize reads 0x0.
                    element.with_layout_storage::<LayoutStorage, _>(|state| {
                        state.render_size = SizeF::default();
                        state.final_rect = level.is_some().then_some(rect);
                    });
                    if level.is_none() {
                        Self::forget_places_below(element);
                    }
                } else {
                    if is_framework_element(element) {
                        crate::framework_element::arrange_core(element, rect);
                    } else {
                        element.with_layout_storage::<LayoutStorage, _>(|state| {
                            state.render_size = SizeF {
                                width: rect.width,
                                height: rect.height,
                            };
                            state.offset = PointF {
                                x: rect.x,
                                y: rect.y,
                            };
                        });
                    }
                }
                drop(level);
                element.with_layout_storage::<LayoutStorage, _>(|state| {
                    state.on_arrange_stack = false;
                });
                // `CFrameworkElement::ArrangeCore` (framework.cpp:1872-1878): a changed render
                // size queues the element for SizeChanged; the layout loop raises it after
                // arrange.
                let new_render_size = Self::render_size(element);
                if is_framework_element(element) {
                    crate::framework_element::update_actual_size(element, new_render_size);
                }
                if old_render_size != new_render_size {
                    crate::layout_manager::enqueue_for_size_changed(element, old_render_size);
                }
                // The offset, size, slot and clip the visual sync reads were just stored.
                visual_sync::mark_self(element);
                break;
            }
            if !dirty_path {
                break;
            }
            // `GetIsOnArrangeDirtyPath` (uielement.cpp:4299-4319): arrange the children on the
            // dirty path in their stored slots. A popup's child is arranged by the popup root.
            element.with_layout_storage::<LayoutStorage, _>(|state| {
                state.arrange_dirty_path = false;
            });
            if crate::popup::is_popup(element) {
                break;
            }
            let Some(level) = crate::layout_manager::enter(Level::Path) else {
                // Left out by the branch above.
                element.with_layout_storage::<LayoutStorage, _>(|state| state.arrange_dirty = true);
                continue;
            };
            for child in crate::live_tree::children_of(element) {
                if !Self::requires_arrange(&child) {
                    continue;
                }
                let child_slot = Self::layout_slot(&child).unwrap_or(rect);
                Self::arrange(&child, child_slot);
                if Self::requires_measure(element) && !crate::layout_manager::one_turn() {
                    break;
                }
            }
            drop(level);
            if Self::requires_measure(element) {
                // Keep the arrange dirty-path flag so the remaining children arrange next time
                // (uielement.cpp:4328-4338).
                element.with_layout_storage::<LayoutStorage, _>(|state| {
                    state.arrange_dirty_path = true;
                });
            }
            if crate::layout_manager::one_turn() {
                Self::leave_arrange_to_the_pass(element);
                break;
            }
        }
    }

    /// The elements below one that is left out lose the places that they had before they came here,
    /// so that they are not drawn there.
    fn forget_places_below(element: &Strong<DependencyObject>) {
        let mut stack = vec![element.clone()];
        while let Some(parent) = stack.pop() {
            if crate::popup::is_popup(&parent) {
                // The popup root places its child.
                continue;
            }
            for child in crate::live_tree::children_of(&parent) {
                let had_a_place = child.with_layout_storage::<LayoutStorage, _>(|state| {
                    state.previous_available_size = None;
                    state.desired_size = SizeF::default();
                    state.render_size = SizeF::default();
                    state.final_rect.take().is_some()
                });
                if had_a_place {
                    visual_sync::mark_self(&child);
                }
                stack.push(child);
            }
        }
    }

    /// An `arrange` has no turn left. When there is work left, all others in this pass take one turn
    /// too, and the ancestors, which took their marks away before they came here, are on the
    /// arrange dirty path again.
    fn leave_arrange_to_the_pass(element: &DependencyObject) {
        if Self::requires_arrange(element) {
            crate::layout_manager::take_one_turn();
            Self::put_ancestors_on_arrange_path(element);
        }
    }

    /// `UIElement.InvalidateMeasure` (`CUIElement::InvalidateMeasure`, uielement.cpp:3551-3600):
    /// marks the element measure-dirty and its ancestor path on the measure dirty path. A
    /// no-op when already dirty or while the element is measuring itself.
    pub fn invalidate_measure(element: &DependencyObject) {
        // Before the early return: some child-list changes announce themselves only here.
        visual_sync::mark_self(element);
        let (dirty, on_stack) = element.with_layout_storage::<LayoutStorage, _>(|state| {
            (state.measure_dirty, state.on_measure_stack)
        });
        if dirty || on_stack {
            return;
        }
        element.with_layout_storage::<LayoutStorage, _>(|state| {
            state.measure_dirty = true;
        });
        // `PropagateOnMeasureDirtyPath` (UIElementLayout.cpp:271-307): walk the parents and
        // stop at the first ancestor already on the path.
        let mut parent = element.parent();
        while let Some(current) = parent {
            let already = current.with_layout_storage::<LayoutStorage, _>(|state| {
                state.measure_dirty || state.measure_dirty_path
            });
            if already {
                break;
            }
            current.with_layout_storage::<LayoutStorage, _>(|state| {
                state.measure_dirty_path = true;
            });
            parent = current.parent();
        }
    }

    /// `CUIElement::RecursiveInvalidateMeasure` (uielement.cpp:3530-3547) for a new display scale,
    /// because layout rounding depends on it: every element from `root` down is measured again. It
    /// is drawn again too, as WinUI does then (`m_zoomScaleChanged_ForceRerender`, xcpcore.cpp:6334):
    /// a shape can keep its size and still have another line. Not a recursion, for a deep tree.
    pub fn recursive_invalidate_measure(root: &Strong<DependencyObject>) {
        let mut stack = vec![root.clone()];
        while let Some(element) = stack.pop() {
            Self::invalidate_measure(&element);
            Self::invalidate_render(&element);
            stack.extend(crate::live_tree::children_of(&element));
        }
    }

    /// `UIElement.InvalidateArrange` (`CUIElement::InvalidateArrange`, uielement.cpp:3611-3660):
    /// marks the element arrange-dirty and its ancestor path on the arrange dirty path. A no-op
    /// when already dirty.
    pub fn invalidate_arrange(element: &DependencyObject) {
        // Before the early return: some child-list changes announce themselves only here.
        visual_sync::mark_self(element);
        let dirty =
            element.with_layout_storage::<LayoutStorage, _>(|state| state.arrange_dirty);
        if dirty {
            return;
        }
        element.with_layout_storage::<LayoutStorage, _>(|state| {
            state.arrange_dirty = true;
        });
        Self::put_ancestors_on_arrange_path(element);
    }

    /// `PropagateOnArrangeDirtyPath`: stops at the first ancestor already on the path.
    fn put_ancestors_on_arrange_path(element: &DependencyObject) {
        let mut parent = element.parent();
        while let Some(current) = parent {
            let already = current.with_layout_storage::<LayoutStorage, _>(|state| {
                state.arrange_dirty || state.arrange_dirty_path
            });
            if already {
                break;
            }
            current.with_layout_storage::<LayoutStorage, _>(|state| {
                state.arrange_dirty_path = true;
            });
            parent = current.parent();
        }
    }

    /// The element's `DesiredSize` from the last measure pass.
    pub fn desired_size(element: &DependencyObject) -> SizeF {
        element
            .layout_storage::<LayoutStorage, _>(|state| state.desired_size)
            .unwrap_or_default()
    }

    /// The element's `RenderSize` from the last arrange pass.
    pub fn render_size(element: &DependencyObject) -> SizeF {
        element
            .layout_storage::<LayoutStorage, _>(|state| state.render_size)
            .unwrap_or_default()
    }

    /// The element's visual offset (`VisualOffset`, exposed as `ActualOffset`).
    pub fn layout_offset(element: &DependencyObject) -> PointF {
        element
            .layout_storage::<LayoutStorage, _>(|state| state.offset)
            .unwrap_or_default()
    }

    /// The layout slot the parent gave the element (`LayoutInformation.GetLayoutSlot`,
    /// WinUI's `FinalRect`), or `None` before the element has been arranged.
    pub fn layout_slot(element: &DependencyObject) -> Option<RectF> {
        element
            .layout_storage::<LayoutStorage, _>(|state| state.final_rect)
            .flatten()
    }

    /// Whether the last arrange pass found the element larger than the space it was given
    /// (`CFrameworkElement::SetRequiresClip(needsClipBounds)`).
    pub fn needs_clip(element: &DependencyObject) -> bool {
        element
            .layout_storage::<LayoutStorage, _>(|state| state.needs_clip)
            .unwrap_or(false)
    }

    /// `CUIElement::LayoutRound(value)`: rounds `value` to a device-pixel boundary at the
    /// element's rasterization scale (`uielement.cpp:4759-4794`).
    pub fn layout_round(element: &DependencyObject, value: f32) -> f32 {
        layout_round_value(value, rasterization_scale_for(element))
    }

    /// `UIElement.XamlRoot` (`XamlRoot.GetForElement`, XamlRoot.mux.cs:64): the `XamlRoot` of
    /// the content root whose live tree contains `element`, or `None` when the element is not
    /// in a live tree.
    pub fn xaml_root(element: &Strong<DependencyObject>) -> Option<crate::xaml_root::XamlRoot> {
        if !crate::live_tree::is_live(element) {
            // An open parentless Popup is not in the live tree in this port (its child is);
            // it still resolves its content root through its open registration, as WinUI's
            // `Popup.XamlRoot` does (`CPopup::GetXamlRoot`).
            if crate::popup::is_popup(element)
                && crate::popup::registered_root_state(element).is_some()
            {
                return crate::content_root::xaml_root_for(element);
            }
            return None;
        }
        crate::content_root::xaml_root_for(element)
    }

    /// `CUIElement::GetRequiresMeasure` (UIElementLayout.cpp:244): this element or a descendant
    /// needs the measure pass.
    pub(crate) fn requires_measure(element: &DependencyObject) -> bool {
        // An element with no layout storage yet has never been measured: LayoutStorage's
        // default flags are measure- and arrange-dirty.
        element
            .layout_storage::<LayoutStorage, _>(|state| state.measure_dirty || state.measure_dirty_path)
            .unwrap_or(true)
    }

    /// `CUIElement::GetRequiresArrange` (UIElementLayout.cpp:249): this element or a descendant
    /// needs the arrange pass.
    pub(crate) fn requires_arrange(element: &DependencyObject) -> bool {
        element
            .layout_storage::<LayoutStorage, _>(|state| state.arrange_dirty || state.arrange_dirty_path)
            .unwrap_or(true)
    }

    /// `CUIElement::GetRequiresLayout` (UIElementLayout.cpp:254): either layout pass is needed.
    pub(crate) fn requires_layout(element: &DependencyObject) -> bool {
        Self::requires_measure(element) || Self::requires_arrange(element)
    }

    /// The composition visual that backs `element` (Uno `UIElement.Visual`,
    /// `ElementCompositionPreview.GetElementVisual`). Created lazily as a `ContainerVisual` and
    /// owned by the element; its offset, size, opacity and visibility reflect the element's
    /// current layout state.
    ///
    /// The caller may write to the visual, and every frame overwrites what the sync owns, so an
    /// element whose visual was handed out here is synchronised on every frame. Framework code
    /// uses `element_visual`.
    pub fn visual(element: &DependencyObject) -> Visual {
        let visual = visual_for(element);
        let first = element
            .with_render_state::<ElementRenderState, _>(|state| !std::mem::replace(&mut state.exposed, true));
        if first {
            visual_sync::mark_self(element);
        }
        visual
    }

    /// [`Self::visual`] for framework code, which writes nothing the visual sync owns.
    pub(crate) fn element_visual(element: &DependencyObject) -> Visual {
        visual_for(element)
    }

    /// Stores the layout transform applied to the element's visual on the next sync (Viewbox
    /// scales its child here). `None` clears it to identity.
    pub fn set_layout_transform(element: &DependencyObject, transform: Option<[f32; 6]>) {
        element.with_render_state::<ElementRenderState, _>(|state| {
            state.layout_transform = transform;
        });
        visual_sync::mark_self(element);
    }

    /// The layout transform the layout pass stored on `element`, if any.
    pub fn layout_transform(element: &DependencyObject) -> Option<[f32; 6]> {
        element
            .render_state::<ElementRenderState, _>(|state| state.layout_transform)
            .flatten()
    }

    /// `CUIElement::TransformToVisual` (`uielement.cpp:3087-3172`; Uno `UIElement.GetTransform`):
    /// the 2D matrix mapping `element`'s local coordinates into `other`'s, or into the tree root
    /// when `other` is `None`. Includes layout offsets, render transforms (about their origin),
    /// FlowDirection mirroring and layout transforms. Returns identity when the elements are the
    /// same, not in a live tree, or when a reverse mapping is not invertible (WinUI
    /// `matTransform.SetToIdentity()`), and for ScaleX/ScaleY 0 (T-03-42).
    pub fn transform_to_visual(
        element: &Strong<DependencyObject>,
        other: Option<&Strong<DependencyObject>>,
    ) -> Matrix {
        if !crate::live_tree::is_live(element) {
            return Matrix::IDENTITY;
        }
        if let Some(other) = other
            && (!crate::live_tree::is_live(other) || element.ptr_eq(other))
        {
            return Matrix::IDENTITY;
        }
        let chain = ancestor_chain(element);
        let Some(other) = other else {
            // TransformToVisual(null): to the tree root, including the root's own local matrix.
            return to_matrix(&product_up_to(&chain));
        };
        let other_ptr = address(other);
        if let Some(index) = chain.iter().position(|current| address(current) == other_ptr) {
            // `other` is an ancestor: the product from `element` up to (excluding) `other`.
            return to_matrix(&product_up_to(&chain[..index]));
        }
        let other_chain = ancestor_chain(other);
        if let Some(index) = other_chain
            .iter()
            .position(|current| current.ptr_eq(element))
        {
            // `other` is a descendant: invert its transform to `element`.
            let reverse = product_up_to(&other_chain[..index]);
            return to_matrix(&invert_or_identity(&reverse));
        }
        // Sibling branches: from -> root, then root -> other (inverse of other -> root).
        let from_to_root = product_up_to(&chain);
        let other_to_root = product_up_to(&other_chain);
        to_matrix(&mat3x2_mul(
            &from_to_root,
            &invert_or_identity(&other_to_root),
        ))
    }

    /// Marks `element` render-dirty so the next frame re-records its content (Uno's
    /// `Compositor.InvalidateRender` path from an element's property-changed hooks).
    pub fn invalidate_render(element: &DependencyObject) {
        set_render_dirty(element);
        visual_sync::mark_self(element);
    }

    /// Recomputes `element`'s visual transform matrix in place after its `RenderTransform`, its
    /// `RenderTransformOrigin` or a property of its transform changed (`CTransform::NWSetRenderDirty`
    /// -> `UIElement::NWSetTransformDirty`). Touches only the visual transform: no layout pass and
    /// no content re-record. Only the child of an open popup is arranged again.
    pub(crate) fn on_render_transform_changed(element: &DependencyObject) {
        let visual = Self::existing_visual(element);
        let matrix = element_transform_matrix(element);
        // The child of a popup is no part of the popup's visual, so a popup that moves passes it
        // on by an arrange of the child.
        if visual.as_ref().map(Visual::transform_matrix) != Some(mat4x4_from_3x2(&matrix)) {
            crate::layout_manager::note_viewport_change(element);
            if crate::popup::is_popup(element) {
                crate::popup_root::on_popup_transform_changed(element);
            }
        }
        let linear_changed = visual.is_some_and(|visual| set_element_matrix(&visual, &matrix));
        if linear_changed {
            visual_sync::mark_force(element);
        } else {
            visual_sync::mark_self(element);
        }
    }

    /// Synchronises `element`'s visual with its current layout state, marking it render-dirty
    /// when its render size changed (record bounds follow the size). Also registers the element
    /// as a weak owner of its `RenderTransform` so transform property changes update the visual
    /// transform in place. Returns whether the subtree must be synchronised too: a descendant
    /// TextBlock's matrix depends on the linear part of this one.
    pub(crate) fn sync_visual(element: &Strong<DependencyObject>) -> bool {
        let is_new = Self::existing_visual(element).is_none();
        sync_render_transform_owner(element);
        crate::brush_paint::sync_brush_owners(element);
        let visual = visual_for(element);
        let applied = apply_element_to_visual(element, &visual);
        if applied.size_changed {
            set_render_dirty(element);
        }
        is_new || applied.linear_changed
    }

    /// Whether the visual sync must visit the element on every frame because something it reads
    /// or writes changes without telling the element: a visual handed out to app code, or the
    /// geometry a `Clip` holds.
    pub(crate) fn is_sync_pinned(element: &DependencyObject) -> bool {
        element
            .render_state::<ElementRenderState, _>(|state| state.exposed)
            .unwrap_or(false)
            || element_clip(element).is_some()
    }

    /// The element's existing visual, without creating one.
    pub(crate) fn existing_visual(element: &DependencyObject) -> Option<Visual> {
        element.render_state::<ElementRenderState, _>(|state| state.visual.clone()).flatten()
    }

    /// The `RenderTransform` the element should be registered as an owner of and the one it is
    /// registered with, by address, when they differ (`sync_render_transform_owner`).
    #[cfg(debug_assertions)]
    pub(crate) fn stale_transform_owner(
        element: &DependencyObject,
    ) -> Option<(usize, Option<usize>)> {
        let Value::Object(transform) =
            element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM))
        else {
            return None;
        };
        if !Transform::is_transform(&transform) {
            return None;
        }
        let registered = element
            .render_state::<ElementRenderState, _>(|state| state.registered_transform)
            .flatten();
        (registered != Some(address(&transform))).then(|| (address(&transform), registered))
    }

    /// The element's render-dirty flag, unchanged.
    #[cfg(debug_assertions)]
    pub(crate) fn is_render_dirty(element: &DependencyObject) -> bool {
        element
            .render_state::<ElementRenderState, _>(|state| state.render_dirty)
            .unwrap_or(false)
    }

    /// Clears and returns the element's render-dirty flag.
    pub(crate) fn take_render_dirty(element: &DependencyObject) -> bool {
        element
            .render_state_mut::<ElementRenderState, _>(|state| {
                let dirty = state.render_dirty;
                state.render_dirty = false;
                dirty
            })
            .unwrap_or(false)
    }

    /// Stores the layout-rounded border thickness Uno's `BorderVisual` paints with.
    pub(crate) fn set_rendered_border_thickness(
        element: &DependencyObject,
        thickness: (f64, f64, f64, f64),
    ) {
        element.with_render_state::<ElementRenderState, _>(|state| {
            state.rendered_border_thickness = Some(thickness);
        });
    }

    /// The cached `BorderVisual` border thickness, or `None` when no property change captured it.
    pub(crate) fn rendered_border_thickness(element: &DependencyObject) -> Option<(f64, f64, f64, f64)> {
        element
            .render_state::<ElementRenderState, _>(|state| state.rendered_border_thickness)
            .flatten()
    }

    /// `UIElement.CapturePointer(value)`: captures `pointer` for this element. Succeeds only
    /// when the pointer is pressed and not already captured by another element; re-capturing
    /// the same pointer from the owner returns true without a second host call (WinUI
    /// `SetPointerCapture`, PointerInputProcessor.cpp:1742).
    pub fn capture_pointer(element: &Strong<DependencyObject>, pointer: &crate::pointer::Pointer) -> bool {
        crate::pointer_capture::try_capture(element, pointer)
    }

    /// `UIElement.ReleasePointerCapture(value)`: releases this element's capture of `pointer`
    /// and raises `PointerCaptureLost` once on the element when it held the capture.
    pub fn release_pointer_capture(element: &Strong<DependencyObject>, pointer: &crate::pointer::Pointer) {
        crate::pointer_capture::release(element, pointer)
    }

    /// `UIElement.ReleasePointerCaptures()`: releases every pointer this element captured,
    /// raising `PointerCaptureLost` once per pointer.
    pub fn release_pointer_captures(element: &Strong<DependencyObject>) {
        crate::pointer_capture::release_all(element)
    }

    /// `UIElement.PointerCaptures`: the pointers this element currently has captured.
    pub fn pointer_captures(element: &Strong<DependencyObject>) -> Vec<crate::pointer::Pointer> {
        crate::pointer_capture::captures_of(element)
    }

    /// `UIElement.CancelDirectManipulations()`: cancels the managed direct manipulations owned
    /// by this element or any of its ancestors when they conflict with its `ManipulationMode`
    /// (Uno `InputManager.Pointers.ManagedDirectManip.cs:154`; plan 07-13). Returns whether any
    /// active manipulation was cancelled.
    pub fn cancel_direct_manipulations(element: &Strong<DependencyObject>) -> bool {
        crate::direct_manipulation::cancel_direct_manipulations(element)
    }

    /// `UIElement.TryStartDirectManipulation(pointer)`: starts a system direct manipulation.
    /// No system direct manipulation exists in this port, so this always returns `false`.
    pub fn try_start_direct_manipulation(
        _element: &Strong<DependencyObject>,
        _pointer: &crate::pointer::Pointer,
    ) -> bool {
        false
    }

    /// `UIElement.Focus(FocusState)`: moves focus to this element (`CUIElement::Focus`,
    /// uielement.cpp:6282). Returns false, changing nothing, when the element is not in a live
    /// tree, is not focusable and has no focusable descendant, or when `state` is
    /// `FocusState::Unfocused`.
    pub fn focus(
        element: &Strong<DependencyObject>,
        state: crate::focus_events::FocusState,
    ) -> bool {
        crate::focus_manager::focus_element(element, state)
    }

    /// `UIElement.FocusState`: the element's current focus state (`Unfocused` when never
    /// focused).
    pub fn focus_state(element: &DependencyObject) -> crate::focus_events::FocusState {
        crate::focus_manager::focus_state_of(element)
    }

    /// `UIElement.KeyboardAccelerators`: the element's accelerator collection, created on first
    /// access and stored in the `KeyboardAccelerators` property (`UIElement.GetDefaultValue2`,
    /// `UIElement.cs:231-236`; `CUIElement::GetKeyboardAccelerators`). The collection's parent
    /// link is the element.
    pub fn keyboard_accelerators(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        if let Value::Object(collection) =
            element.get_value(PropertyIndex(PROP_UIELEMENT_KEYBOARDACCELERATORS))
            && KeyboardAcceleratorCollection::is_collection(&collection)
        {
            return collection;
        }
        let collection = KeyboardAcceleratorCollection::create();
        collection.set_parent(Some(element));
        // `KeyboardAccelerators` is read-only in the model; the element itself stores its own
        // collection (F-6 internal write).
        let _ = element.set_value_internal(
            PropertyIndex(PROP_UIELEMENT_KEYBOARDACCELERATORS),
            Value::Object(collection.clone()),
        );
        collection
    }

    /// `UIElement::OnProcessKeyboardAcceleratorsImpl` (UIElement_Partial.cpp:1593-1615), the
    /// base `OnProcessKeyboardAccelerators`: `TryInvokeKeyboardAccelerator` on the
    /// `ContextFlyout`, then, while unhandled and the element is a `Button`,
    /// `Button::OnProcessKeyboardAcceleratorsImplLocal` (the `Button.Flyout`).
    pub fn on_process_keyboard_accelerators_base(
        element: &Strong<DependencyObject>,
        args: &mut ProcessKeyboardAcceleratorEventArgs,
    ) {
        if let Value::Object(flyout) =
            element.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_CONTEXTFLYOUT))
        {
            crate::flyout_base::try_invoke_keyboard_accelerator(&flyout, args);
            if args.handled() {
                return;
            }
        }
        // If event is not yet handled and current element is Button then TryInvoke on Flyout if
        // it exists.
        if is_assignable_from(TypeIndex(uno_meta::tables::TYPE_BUTTON), element.type_index()) {
            crate::button::on_process_keyboard_accelerators_impl_local(element, args);
        }
    }

    /// `UIElement.TryInvokeKeyboardAccelerator(args)` (`UIElement_Partial.cpp:1617`): searches
    /// this element's subtree depth-first for a matching accelerator and sets `args.handled` on
    /// a match. Locally scoped accelerators away from the focused element's chain are skipped.
    pub fn try_invoke_keyboard_accelerator(
        element: &Strong<DependencyObject>,
        args: &mut ProcessKeyboardAcceleratorEventArgs,
    ) {
        crate::keyboard_accelerator_utility::try_invoke_keyboard_accelerator(element, args);
    }

    /// `UIElement.BringIntoViewRequested`: the bubbling routed event raised by
    /// [`start_bring_into_view`](Self::start_bring_into_view). The payload is a
    /// [`BringIntoViewRequestedEventArgs`](crate::routed_event_args::BringIntoViewRequestedEventArgs).
    pub const BRING_INTO_VIEW_REQUESTED: EventIndex =
        EventIndex(uno_meta::tables::EVENT_UIELEMENT_BRINGINTOVIEWREQUESTED);

    /// `UIElement.StartBringIntoView()` (`UIElement::StartBringIntoViewImpl`,
    /// UIElement_Partial.cpp:1677-1692): requests that the element's render bounds be brought
    /// into view, with animation. A no-op when the element is not in a live tree
    /// (`CUIElement::BringIntoView`, uielement.cpp:6669-6712).
    pub fn start_bring_into_view(element: &Strong<DependencyObject>) {
        // The default options are valid, so this cannot fail.
        let _ = Self::start_bring_into_view_with_options(
            element,
            &crate::routed_event_args::BringIntoViewOptions::default(),
        );
    }

    /// `UIElement.StartBringIntoView(BringIntoViewOptions)` (`StartBringIntoViewWithOptionsImpl`,
    /// UIElement_Partial.cpp:1694-1744): raises `BringIntoViewRequested` from `element` with the
    /// options' target rect (the element's render bounds when unset). Non-finite offsets are
    /// rejected with [`PropertyError::InvalidValue`] before anything is raised
    /// (`BringIntoViewOptions::put_HorizontalOffsetImpl` returns `E_INVALIDARG`); alignment
    /// ratios stay NaN when unset and are otherwise clamped to `[0, 1]`
    /// (`SetClampedAlignmentRatio`). A non-finite target rect is rejected the same way.
    ///
    /// At each element of the route the class's `OnBringIntoViewRequested` override runs, then
    /// its handlers; a scroll container (a class with the `scroller_viewport` hook) then
    /// retargets the request to itself, mapping `TargetRect` into its own space, as WinUI's
    /// ScrollViewer does at the end of its handler, and bubbling continues.
    pub fn start_bring_into_view_with_options(
        element: &Strong<DependencyObject>,
        options: &crate::routed_event_args::BringIntoViewOptions,
    ) -> Result<(), PropertyError> {
        if !options.horizontal_offset.is_finite() || !options.vertical_offset.is_finite() {
            return Err(PropertyError::InvalidValue);
        }
        if let Some(rect) = options.target_rect
            && ![rect.x, rect.y, rect.width, rect.height].iter().all(|v| v.is_finite())
        {
            return Err(PropertyError::InvalidValue);
        }
        if !crate::live_tree::is_live(element) {
            return Ok(());
        }
        let clamp = |ratio: f64| if ratio.is_nan() { ratio } else { ratio.clamp(0.0, 1.0) };
        let target_rect = options.target_rect.unwrap_or_else(|| {
            let size = Self::render_size(element);
            uno_types::Rect {
                x: 0.0,
                y: 0.0,
                width: f64::from(size.width),
                height: f64::from(size.height),
            }
        });
        let mut args = crate::routed_event_args::RoutedEventArgs::new();
        args.set_original_source(Some(element.clone()));
        args.set_payload(crate::routed_event_args::BringIntoViewRequestedEventArgs {
            target_element: element.clone(),
            target_rect,
            animation_desired: options.animation_desired,
            horizontal_alignment_ratio: clamp(options.horizontal_alignment_ratio),
            vertical_alignment_ratio: clamp(options.vertical_alignment_ratio),
            horizontal_offset: options.horizontal_offset,
            vertical_offset: options.vertical_offset,
            from_focus: false,
        });
        raise_bring_into_view_requested(element, &mut args);
        Ok(())
    }

    /// The focus-driven bring-into-view (`InputManager.NotifyFocusChanged`, Uno
    /// `src/Uno.UI/UI/Xaml/Internal/InputManager.cs:82-97`): the same route as
    /// [`start_bring_into_view_with_options`], marked `from_focus` so a ScrollViewer whose
    /// `BringIntoViewOnFocusChange` is false can skip it. A no-op outside a live tree.
    pub(crate) fn start_bring_into_view_from_focus(element: &Strong<DependencyObject>, animate: bool) {
        if !crate::live_tree::is_live(element) {
            return;
        }
        let size = Self::render_size(element);
        let mut args = crate::routed_event_args::RoutedEventArgs::new();
        args.set_original_source(Some(element.clone()));
        args.set_payload(crate::routed_event_args::BringIntoViewRequestedEventArgs {
            target_element: element.clone(),
            target_rect: uno_types::Rect {
                x: 0.0,
                y: 0.0,
                width: f64::from(size.width),
                height: f64::from(size.height),
            },
            animation_desired: animate,
            horizontal_alignment_ratio: f64::NAN,
            vertical_alignment_ratio: f64::NAN,
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            from_focus: true,
        });
        raise_bring_into_view_requested(element, &mut args);
    }
}

/// `CUIElement::RaiseRequestBringIntoViewEvent` (uielement.cpp:6722-6760) bubbling the event:
/// the class override runs before each element's handlers while the event is unhandled, and a
/// scroller retargets the request after its handlers. The parent is read after the element's
/// handlers ran, as for every bubbling event.
fn raise_bring_into_view_requested(
    source: &Strong<DependencyObject>,
    args: &mut crate::routed_event_args::RoutedEventArgs,
) {
    let mut current = Some(source.clone());
    while let Some(element) = current {
        if !args.handled()
            && let Some(hook) = element.class().find_on_bring_into_view_requested()
        {
            hook(&element, args);
        }
        uno_props::events::invoke_handlers(&element, UIElement::BRING_INTO_VIEW_REQUESTED, args);
        if !args.handled() && scroller_viewport(&element).is_some() {
            retarget_bring_into_view(&element, args);
        }
        current = element.parent();
    }
}

/// Maps the request's `TargetRect` from its target element into `scroller`'s space and makes the
/// scroller the target (WinUI's ScrollViewer `OnBringIntoViewRequested` tail, which hands the
/// outer scrollers a request expressed in its own coordinates).
fn retarget_bring_into_view(
    scroller: &Strong<DependencyObject>,
    args: &mut crate::routed_event_args::RoutedEventArgs,
) {
    let Some(payload) = args.payload_mut::<crate::routed_event_args::BringIntoViewRequestedEventArgs>()
    else {
        return;
    };
    if payload.target_element.ptr_eq(scroller) {
        return;
    }
    // A collapsed target (or a collapsed ancestor below the scroller) is ignored, as WinUI's
    // `SharedHelpers.IsAncestor(..., checkVisibility: true)` does; leave the request as-is so
    // the scroller's own handler can see the collapsed element.
    let mut current = Some(payload.target_element.clone());
    while let Some(node) = current {
        if node.ptr_eq(scroller) {
            break;
        }
        if is_collapsed(&node) {
            return;
        }
        current = node.parent();
    }
    let chain = ancestor_chain(&payload.target_element);
    let Some(index) = chain.iter().position(|current| current.ptr_eq(scroller)) else {
        return;
    };
    let rect = payload.target_rect;
    let mapped = transform_rect_bounds(
        &product_up_to(&chain[..index]),
        RectF {
            x: rect.x as f32,
            y: rect.y as f32,
            width: rect.width as f32,
            height: rect.height as f32,
        },
    );
    payload.target_rect = rect_f64(mapped);
    payload.target_element = scroller.clone();
}

/// The shared per-thread `Compositor` (`Compositor.GetSharedCompositor()` in Uno).
fn shared_compositor() -> Compositor {
    crate::composition_target::shared_compositor()
}

/// `CUIElement::GetOpacityCombined`: the opacity of the element times that of its theme layer.
fn element_opacity(element: &DependencyObject) -> f32 {
    let opacity = match element.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)) {
        Value::F64(value) => value as f32,
        _ => 1.0,
    };
    opacity * theme_layer::opacity(element)
}

/// The element's visual, created on first access (`UIElement.Visual` getter).
fn visual_for(element: &DependencyObject) -> Visual {
    if let Some(visual) = UIElement::existing_visual(element) {
        return visual;
    }
    let visual = shared_compositor().create_container_visual().as_visual().clone();
    apply_element_to_visual(element, &visual);
    element.with_render_state::<ElementRenderState, _>(|state| state.visual = Some(visual.clone()));
    // A fresh visual has never recorded its content.
    set_render_dirty(element);
    visual
}

/// The one writer of `ElementRenderState::render_dirty`, so the record walk always finds the
/// element. An element without render state has no visual to record into yet.
fn set_render_dirty(element: &DependencyObject) {
    element.render_state_mut::<ElementRenderState, _>(|state| state.render_dirty = true);
    visual_sync::mark_render(element);
}

/// Everything the visual sync writes on an element's visual, computed from the element without
/// changing anything (a debug build compares it with the visual after every sync).
#[derive(Clone, Copy, Debug)]
pub(crate) struct VisualState {
    /// Uno `OnArrangeVisual`: the visual's arrange offset is the element's layout offset and its
    /// size is the render size.
    pub(crate) offset: PointF,
    pub(crate) size: SizeF,
    pub(crate) visible: bool,
    /// Uno `UpdateOpacity`: `Visual.Opacity = Visibility == Visible ? Opacity : 0`, times the
    /// opacity of the theme layer.
    pub(crate) opacity: f32,
    /// RenderTransform (about RenderTransformOrigin) and the transform of the theme layer (about
    /// its own origin), followed by the FlowDirection mirror and
    /// the layout transform (Viewbox's child scale); the visual's own local matrix appends the
    /// arrange offset after it (`Visual.LocalMatrix`).
    pub(crate) matrix: [f32; 6],
    pub(crate) clip: Option<ClipKey>,
    /// `CFrameworkElement::UpdateLayoutClip` -> `UIElement.OnArrangeVisual`: the element's
    /// layout clip (the slot/max box clip, mirrored under FlowDirection, in parent coordinates
    /// for Panels), `ContainerVisual.LayoutClip`.
    pub(crate) layout_clip: Option<uno_composition::LayoutClip>,
    pub(crate) children_clip: Option<CornerClipSpec>,
}

impl VisualState {
    pub(crate) fn of(element: &DependencyObject) -> VisualState {
        let visible = !is_collapsed(element);
        VisualState {
            offset: UIElement::layout_offset(element),
            size: UIElement::render_size(element),
            visible,
            opacity: if visible { element_opacity(element) } else { 0.0 },
            matrix: element_transform_matrix(element),
            clip: element_clip(element).map(|geometry| clip_key(&geometry)),
            layout_clip: crate::framework_element::layout_clip(element).map(|clip| {
                uno_composition::LayoutClip {
                    rect: clip.rect,
                    is_ancestor_clip: clip.is_ancestor_clip,
                }
            }),
            children_clip: crate::border::children_corner_clip(element),
        }
    }
}

/// What a sync of one element changed beyond its own visual.
#[derive(Clone, Copy)]
struct Applied {
    size_changed: bool,
    /// The linear part of the transform matrix changed: descendant TextBlocks cancel the
    /// mirrors above them (`flow_direction_transform`), so they depend on it.
    linear_changed: bool,
}

/// Writes the element's current [`VisualState`] to `visual`.
fn apply_element_to_visual(element: &DependencyObject, visual: &Visual) -> Applied {
    crate::border::capture_rendered_border_thickness(element);
    let state = VisualState::of(element);
    let size_changed = visual.size() != [state.size.width, state.size.height];
    visual.set_arrange_offset(state.offset.x, state.offset.y, 0.0);
    visual.set_size(state.size.width, state.size.height);
    visual.set_is_visible(state.visible);
    visual.set_opacity(state.opacity);
    let linear_changed = set_element_matrix(visual, &state.matrix);
    apply_element_clip(element, visual, state.clip);
    visual.set_layout_clip(state.layout_clip);
    apply_element_children_clip(element, visual, state.children_clip);
    Applied {
        size_changed,
        linear_changed,
    }
}

/// The one writer of an element visual's transform matrix. Returns whether the linear part
/// (everything but the translation) changed.
fn set_element_matrix(visual: &Visual, matrix: &[f32; 6]) -> bool {
    let matrix = mat4x4_from_3x2(matrix);
    let linear_changed = linear_part(&visual.transform_matrix()) != linear_part(&matrix);
    visual.set_transform_matrix(&matrix);
    linear_changed
}

pub(crate) fn linear_part(matrix: &[f32; 16]) -> [f32; 4] {
    [matrix[0], matrix[1], matrix[4], matrix[5]]
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

/// The element's `UIElement.Clip` geometry, if it has one.
pub(crate) fn element_clip(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_CLIP)) {
        Value::Object(geometry) if crate::geometry::Geometry::is_geometry(&geometry) => {
            Some(geometry)
        }
        _ => None,
    }
}

/// `UIElement.Clip` (a `Geometry`) as a `CompositionGeometricClip` on the element's visual,
/// built in element-local coordinates (the geometry's own `Transform` applied to its path).
/// Cached by geometry/rect/radii/transform key so the path is rebuilt only on change.
fn apply_element_clip(element: &DependencyObject, visual: &Visual, key: Option<ClipKey>) {
    let cached = applied_clip(element);
    let (Some(key), Some(geometry)) = (key, element_clip(element)) else {
        if cached.is_some() {
            visual.set_clip(None);
            element.with_render_state::<ElementRenderState, _>(|state| state.clip_state = None);
        }
        return;
    };
    if cached == Some(key) {
        return;
    }

    let path = crate::geometry::Geometry::path(&geometry).unwrap_or_else(|| PathData {
        commands: Vec::new(),
        fill_rule: GeometryFillRule::NonZero,
    });
    let compositor = shared_compositor();
    let path_geometry = compositor.create_path_geometry();
    path_geometry.set_path(path);
    let geometric_clip = compositor.create_geometric_clip();
    geometric_clip.set_geometry(Some(&path_geometry.as_geometry()));
    let clip = geometric_clip.as_clip();
    visual.set_clip(Some(&clip));
    element.with_render_state::<ElementRenderState, _>(|state| state.clip_state = Some(key));
}

/// The key of the clip [`apply_element_clip`] last put on the visual.
pub(crate) fn applied_clip(element: &DependencyObject) -> Option<ClipKey> {
    element
        .render_state::<ElementRenderState, _>(|state| state.clip_state)
        .flatten()
}

fn clip_key(geometry: &DependencyObject) -> ClipKey {
    use uno_meta::tables::{
        PROP_RECTANGLEGEOMETRY_RADIUSX, PROP_RECTANGLEGEOMETRY_RADIUSY,
        PROP_RECTANGLEGEOMETRY_RECT, TYPE_RECTANGLEGEOMETRY,
    };
    let mut rect = [0.0f32; 4];
    let mut radius_x = 0.0f32;
    let mut radius_y = 0.0f32;
    if is_assignable_from(TypeIndex(TYPE_RECTANGLEGEOMETRY), geometry.type_index()) {
        let r = crate::geometry::rect_property(geometry, PROP_RECTANGLEGEOMETRY_RECT);
        rect = [r.x, r.y, r.width, r.height];
        radius_x = match geometry.get_value(PropertyIndex(PROP_RECTANGLEGEOMETRY_RADIUSX)) {
            Value::F64(value) => value as f32,
            _ => 0.0,
        };
        radius_y = match geometry.get_value(PropertyIndex(PROP_RECTANGLEGEOMETRY_RADIUSY)) {
            Value::F64(value) => value as f32,
            _ => 0.0,
        };
    }
    ClipKey {
        geometry: address(geometry),
        matrix: crate::geometry::Geometry::transform_matrix(geometry).unwrap_or(IDENTITY_3X2),
        rect,
        radius_x,
        radius_y,
    }
}

/// `BorderVisual._childClipCausedByCornerRadius`: a rounded Border or Panel clips its children to its
/// inner rounded rect (the visual's children-only clip).
fn apply_element_children_clip(
    element: &DependencyObject,
    visual: &Visual,
    spec: Option<CornerClipSpec>,
) {
    let cached = applied_children_clip(element);
    if cached == spec {
        return;
    }
    let clip = spec.map(|spec| {
        let clip = shared_compositor().create_rectangle_clip();
        clip.set_left(spec.left);
        clip.set_top(spec.top);
        clip.set_right(spec.right);
        clip.set_bottom(spec.bottom);
        clip.set_top_left_radius(spec.top_left[0], spec.top_left[1]);
        clip.set_top_right_radius(spec.top_right[0], spec.top_right[1]);
        clip.set_bottom_right_radius(spec.bottom_right[0], spec.bottom_right[1]);
        clip.set_bottom_left_radius(spec.bottom_left[0], spec.bottom_left[1]);
        clip.as_clip()
    });
    visual.set_children_clip(clip.as_ref());
    element.with_render_state::<ElementRenderState, _>(|state| state.children_clip_state = spec);
}

/// The corner clip [`apply_element_children_clip`] last put on the visual.
pub(crate) fn applied_children_clip(element: &DependencyObject) -> Option<CornerClipSpec> {
    element
        .render_state::<ElementRenderState, _>(|state| state.children_clip_state)
        .flatten()
}

/// The ancestor chain from `element` to its tree root, inclusive.
fn ancestor_chain(element: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let mut chain = vec![element.clone()];
    let mut current = element.parent();
    while let Some(parent) = current {
        // A popup's child is arranged in root coordinates (its own layout offset already
        // includes the popup's position), so the chain stops before the popup element: summing
        // the popup's own offset on top would double-count it.
        if crate::popup::is_popup(&parent) {
            break;
        }
        let next = parent.parent();
        chain.push(parent);
        current = next;
    }
    chain
}

/// The row-vector product of each element's local matrix from the leaf up:
/// `local(chain[0]) * local(chain[1]) * ...`.
fn product_up_to(chain: &[Strong<DependencyObject>]) -> [f32; 6] {
    let mut result = IDENTITY_3X2;
    for element in chain {
        result = mat3x2_mul(&result, &element_local_matrix(element));
    }
    result
}

/// The element's full local matrix: transform (render * flow * layout), the zoom of a
/// ScrollContentPresenter around it, then arrange offset. The visual has the same order
/// (`ApplyElementCustomTransform`, UIElement.cs:702).
pub(crate) fn element_local_matrix(element: &DependencyObject) -> [f32; 6] {
    let offset = UIElement::layout_offset(element);
    let mut matrix = element_transform_matrix(element);
    let zoom =
        element.parent().map_or(1.0, |parent| crate::scroll_content_presenter::drawn_zoom_of(&parent, element));
    if zoom != 1.0 {
        matrix = mat3x2_mul(&matrix, &[zoom, 0.0, 0.0, zoom, 0.0, 0.0]);
    }
    mat3x2_mul(&matrix, &crate::transform::mat3x2_translation(offset.x, offset.y))
}

/// Inverts a row-vector 3x2 matrix; a singular or non-finite matrix becomes identity (WinUI
/// `CMatrixTransform` reverse mapping `matTransform.SetToIdentity()`, T-03-42).
pub(crate) fn invert_or_identity(m: &[f32; 6]) -> [f32; 6] {
    let det = m[0] * m[3] - m[1] * m[2];
    if det == 0.0 || !det.is_finite() {
        return IDENTITY_3X2;
    }
    let inv = 1.0 / det;
    let inverse = [
        m[3] * inv,
        -m[1] * inv,
        -m[2] * inv,
        m[0] * inv,
        (m[2] * m[5] - m[3] * m[4]) * inv,
        (m[1] * m[4] - m[0] * m[5]) * inv,
    ];
    if inverse.iter().all(|v| v.is_finite()) {
        inverse
    } else {
        IDENTITY_3X2
    }
}

fn to_matrix(m: &[f32; 6]) -> Matrix {
    Matrix {
        m11: f64::from(m[0]),
        m12: f64::from(m[1]),
        m21: f64::from(m[2]),
        m22: f64::from(m[3]),
        offset_x: f64::from(m[4]),
        offset_y: f64::from(m[5]),
    }
}

/// `CUIElement::GetShouldFlipRTL` (`uielement.cpp:2130-2175`) / Uno `GetFlowDirectionTransform`:
/// an element whose effective FlowDirection differs from its parent's is mirrored horizontally
/// about its render width (`[-1, 0, 0, 1, width, 0]`). A `TextBlock` lays its own text out in
/// its effective FlowDirection and never mirrors its Visual matrix, however many FlowDirection
/// layers sit above it (`Given_TextBlock.When_Layered_FlowDirection`, uno#21264).
/// The layout of a popup child is in root coordinates, without the matrix of the popup, so the
/// child also takes over the mirror of a popup in the tree.
/// Whether the element's FlowDirection transform is non-identity (it is mirrored about its
/// render width), so the layout clip moves to the mirrored side.
pub(crate) fn should_mirror_flow_direction(element: &DependencyObject) -> bool {
    flow_direction_transform(element) != IDENTITY_3X2
}

fn flow_direction_transform(element: &DependencyObject) -> [f32; 6] {
    if !is_framework_element(element) {
        return IDENTITY_3X2;
    }
    if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), element.type_index()) {
        // A TextBlock lays its own text out for its effective FlowDirection, so its visual
        // must not be mirrored: cancel any FlowDirection mirror accumulated from the layers
        // above it (Given_TextBlock.When_Layered_FlowDirection, uno#21264).
        let Some(strong) = uno_base::Weak::from_ref(element).upgrade() else {
            return IDENTITY_3X2;
        };
        let chain = ancestor_chain(&strong);
        let parent_m11 = product_up_to(&chain[1..])[0];
        if parent_m11 < 0.0 {
            let width = UIElement::render_size(element).width;
            return [-1.0, 0.0, 0.0, 1.0, width, 0.0];
        }
        return IDENTITY_3X2;
    }
    let Some(parent) = element.parent() else {
        return IDENTITY_3X2;
    };
    let is_rtl = |object: &DependencyObject| {
        matches!(
            object.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
            Value::Enum(1)
        )
    };
    let is_popup_mirrored = crate::popup::is_popup(&parent) && crate::popup_root::is_mirrored(&parent);
    if (is_rtl(element) != is_rtl(&parent)) == is_popup_mirrored {
        return IDENTITY_3X2;
    }
    let width = UIElement::render_size(element).width;
    [-1.0, 0.0, 0.0, 1.0, width, 0.0]
}

/// Registers `element` as a weak owner of its current `RenderTransform`, once per transform
/// object (the transform's one observer then notifies this element of property changes).
fn sync_render_transform_owner(element: &Strong<DependencyObject>) {
    let Value::Object(transform) =
        element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM))
    else {
        return;
    };
    if !Transform::is_transform(&transform) {
        return;
    }
    let ptr = &*transform as *const DependencyObject as usize;
    let already = element
        .render_state::<ElementRenderState, _>(|state| state.registered_transform == Some(ptr))
        .unwrap_or(false);
    if already {
        return;
    }
    crate::transform::register_transform_owner(&transform, element.downgrade());
    element.with_render_state::<ElementRenderState, _>(|state| {
        state.registered_transform = Some(ptr);
    });
}

/// The element's `RenderTransformOrigin` as a fraction of the render size (default 0,0).
fn render_transform_origin(element: &DependencyObject) -> PointF {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN)) {
        Value::Struct(StructValue::Point(point)) => PointF {
            x: point.x as f32,
            y: point.y as f32,
        },
        _ => PointF { x: 0.0, y: 0.0 },
    }
}

/// The element's `RenderTransform` matrix with `RenderTransformOrigin` applied: the origin is
/// `RenderTransformOrigin * RenderSize` in element-local pixels (`XamlLocalTransformBuilder::
/// ApplyTransform`, `UIElement.cpp:252-260`). Identity when no transform is set.
fn render_transform_matrix(element: &DependencyObject) -> [f32; 6] {
    let Value::Object(transform) =
        element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM))
    else {
        return IDENTITY_3X2;
    };
    if !Transform::is_transform(&transform) {
        return IDENTITY_3X2;
    }
    let origin = render_transform_origin(element);
    let size = UIElement::render_size(element);
    Transform::matrix_with_origin(
        &transform,
        origin.x * size.width,
        origin.y * size.height,
    )
}

/// The element's local 3x2 transform: `RenderTransform` (about its origin), then the transform of
/// the theme layer (`CUIElement::GetLocalTransformHelper`), then the FlowDirection mirror
/// (`XamlLocalTransformBuilder::ApplyFlowDirection`), then the layout transform (Viewbox's child
/// scale). The visual's local matrix appends the arrange offset.
pub(crate) fn element_transform_matrix(element: &DependencyObject) -> [f32; 6] {
    let mut render = render_transform_matrix(element);
    if let Some(layer) = theme_layer::matrix(element) {
        render = mat3x2_mul(&render, &layer);
    }
    let flow = flow_direction_transform(element);
    let layout = UIElement::layout_transform(element).unwrap_or(IDENTITY_3X2);
    mat3x2_mul(&mat3x2_mul(&render, &flow), &layout)
}

/// Widens a row-vector `Matrix3x2` (`[m11, m12, m21, m22, m31, m32]`) into a `Matrix4x4`
/// (`uno-composition`'s `mat4x4_from_3x2` layout; same row-vector convention).
pub(crate) fn mat4x4_from_3x2(m: &[f32; 6]) -> [f32; 16] {
    [
        m[0], m[1], 0.0, 0.0, //
        m[2], m[3], 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        m[4], m[5], 0.0, 1.0,
    ]
}

/// The children collection of a visual, when it is a `ContainerVisual` (every element visual is).
pub(crate) fn container_children(visual: &Visual) -> Option<uno_composition::VisualCollection> {
    ContainerVisual::try_from_object(&visual.composition_object()).map(|container| container.children())
}

/// Whether `element` is a `FrameworkElement` or a subclass.
pub(crate) fn is_framework_element(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), element.type_index())
}

/// Puts 0 in place of each number that cannot be used, and says whether there was one.
fn zero_if<const N: usize>(unusable: fn(f32) -> bool, numbers: [&mut f32; N]) -> bool {
    let mut replaced = false;
    for number in numbers {
        if unusable(*number) {
            *number = 0.0;
            replaced = true;
        }
    }
    replaced
}

fn record_replaced_number(element: &DependencyObject, call: &str) {
    let reason = "a number that is not finite was replaced by 0";
    uno_props::diagnostics::record_always(DiagnosticKind::NumberReplaced, element, None, call, reason);
}

/// `UIElement.UseLayoutRounding` (default true).
pub(crate) fn use_layout_rounding(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING)),
        Value::Bool(true)
    )
}

/// `XcpRound` (`winui@14364e6c src/dxaml/xcp/components/math/inlined.cpp:127-130`):
/// `XcpFloor(x + 0.5)`. Ties round up toward +infinity; `f64::round` rounds ties away from
/// zero and differs at `-n.5` (RESEARCH Pattern 2).
pub(crate) fn xcp_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `XcpFloor` (`inlined.cpp:15`): floor toward -infinity.
pub(crate) fn xcp_floor(x: f64) -> f64 {
    x.floor()
}

/// Port of `CUIElement::LayoutRoundHelper` (`uielement.cpp:4759-4788`): non-finite values pass
/// through unchanged; the computation is in `f64` and the result is cast to `f32`.
pub(crate) fn layout_round_helper(value: f32, scale: f32, op: fn(f64) -> f64) -> f32 {
    if !value.is_finite() {
        return value;
    }
    let v = value as f64;
    let s = scale as f64;
    let rounded = if s != 1.0 { op(v * s) / s } else { op(v) };
    rounded as f32
}

/// `CUIElement::LayoutRound(value)` at an explicit scale.
pub(crate) fn layout_round_value(value: f32, scale: f32) -> f32 {
    layout_round_helper(value, scale, xcp_round)
}

/// `CUIElement::LayoutRoundFloor(value)` at an explicit scale: `MeasureCore` floors the
/// framework available size so it never rounds up past the parent's constraint.
pub(crate) fn layout_round_floor(value: f32, scale: f32) -> f32 {
    layout_round_helper(value, scale, xcp_floor)
}

/// Whether `object` is a `UIElement` or a subclass (WinUI `OfTypeByIndex<KnownTypeIndex::UIElement>`).
pub(crate) fn is_ui_element(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_UIELEMENT), object.type_index())
}

// ---------------------------------------------------------------------------------------------
// IsEnabled coercion (`CUIElement::CoerceIsEnabled`, uielement.cpp:6163-6279)
//
// WinUI keeps two bits per element: `m_fIsEnabled` (the app's value, `GetIsEnabled`) and
// `m_fCoercedIsEnabled` (what `IsEnabled` reads, `IsEnabled()`). Here the app's value is the
// property's base level and the coerced bit is the property store's coerced level
// (`DependencyObject::set_coerced_value`), so every `get_value(IsEnabled)` reader sees the
// coerced value and the change callouts fire only on effective changes. A `Control` is coerced
// to false while the IsEnabled passed down by its parent is false or the control suppresses it
// (`CControl::SuppressIsEnabled`, `CanExecute`). Elements that are not controls have no
// `IsEnabled` property; they pass their parent's value through to their children.

/// `EnterParams::fCoercedIsEnabled` for `element`: the `IsEnabled` of the nearest `Control`
/// ancestor, true when there is none. With `boundary` (a subtree leaving the live tree,
/// `CUIElement::LeaveImpl` with the default `fCoercedIsEnabled = TRUE`) the walk does not
/// look above `boundary`, and `boundary` itself is treated as having an enabled parent.
pub(crate) fn parent_is_enabled(element: &DependencyObject, boundary: Option<&DependencyObject>) -> bool {
    let is_boundary = |node: &DependencyObject| boundary.is_some_and(|b| std::ptr::eq(node, b));
    if is_boundary(element) {
        return true;
    }
    let mut current = element.parent();
    while let Some(node) = current {
        if crate::control::is_control(&node) {
            return !matches!(node.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false));
        }
        if is_boundary(&node) {
            return true;
        }
        current = node.parent();
    }
    true
}

/// `CUIElement::CoerceIsEnabled(bIsEnabled, bCoerceChildren)` with `CControl::CoerceIsEnabled`
/// (Control.cpp:1561-1570): `control`'s `IsEnabled` is coerced to false while `parent_enabled`
/// is false or the control suppresses it, else it reads the app's value. An effective change
/// fires the `IsEnabled` change callouts, whose UIElement step coerces the children
/// ([`coerce_is_enabled_on_visual_children`]). A non-control is ignored.
pub(crate) fn coerce_is_enabled(control: &DependencyObject, parent_enabled: bool) {
    if !crate::control::is_control(control) {
        return;
    }
    let coerced = (!parent_enabled || crate::control::is_enabled_suppressed(control)).then_some(Value::Bool(false));
    // `IsEnabled` is a bool property of `Control`; the write cannot fail validation.
    let _ = control.set_coerced_value(PropertyIndex(PROP_CONTROL_ISENABLED), coerced);
}

/// `CUIElement::CoerceIsEnabledOnVisualChildren` (uielement.cpp:6251-6279): after `element`'s
/// `IsEnabled` changed to `enabled`, coerce the controls below it. Non-control children pass
/// the value through; the walk stops at each control, whose own change callouts continue it
/// only when its effective value changed (T-08-33). The children go in order, each with its
/// subtree.
fn coerce_is_enabled_on_visual_children(element: &DependencyObject, enabled: bool) {
    let children = |of: &DependencyObject| crate::live_tree::children_of(of).into_iter().rev();
    let mut stack: Vec<_> = children(element).collect();
    while let Some(child) = stack.pop() {
        if crate::control::is_control(&child) {
            coerce_is_enabled(&child, enabled);
        } else {
            stack.extend(children(&child));
        }
    }
}

/// `CUIElement::EnterImpl` (uielement.cpp:1286-1300): an entering control takes the
/// `IsEnabled` its new parent passes down. Called pre-order, so the parent is already coerced.
pub(crate) fn on_enter_coerce_is_enabled(element: &DependencyObject) {
    if crate::control::is_control(element) {
        coerce_is_enabled(element, parent_is_enabled(element, None));
    }
}

/// `CUIElement::LeaveImpl` (uielement.cpp:1628-1650): a control leaving the live tree with
/// `root` is coerced as if `root`'s parent were enabled, so a control disabled only by its old
/// parent is enabled again (a `CanExecute`-suppressed one stays disabled).
pub(crate) fn on_leave_coerce_is_enabled(element: &DependencyObject, root: &DependencyObject) {
    if crate::control::is_control(element) {
        coerce_is_enabled(element, parent_is_enabled(element, Some(root)));
    }
}

/// Whether `candidate` is `node` itself or one of `node`'s ancestors: adding it as a child
/// would make a cycle (`CDOCollection::CycleCheck`).
pub(crate) fn is_self_or_ancestor(
    node: &Strong<DependencyObject>,
    candidate: &Strong<DependencyObject>,
) -> bool {
    let mut ancestor = Some(node.clone());
    while let Some(current) = ancestor {
        if current.ptr_eq(candidate) {
            return true;
        }
        ancestor = current.parent();
    }
    false
}

/// `CUIElement::UnidimensionalViewportInformation`: one viewport along one axis, in global
/// (root) coordinates.
#[derive(Clone, Copy)]
struct Viewport1D {
    offset: f32,
    length: f32,
}

/// `ComputeUnidimensionalEffectiveViewport` (UIElementLayout.cpp:14-72): intersects the
/// viewports from the outermost in. No visible part is `(inf, -inf)`.
fn unidimensional_effective_viewport(viewports: &[Viewport1D]) -> (f32, f32) {
    let empty = (f32::INFINITY, f32::NEG_INFINITY);
    let Some(first) = viewports.first() else {
        return empty;
    };
    let mut near = first.offset;
    let mut far = first.offset + first.length;
    let mut length = first.length;
    for info in viewports {
        let viewport_near = info.offset;
        let viewport_far = viewport_near + info.length;
        if !std::ptr::eq(info, first) {
            length = 0.0f32.max(viewport_far.min(far) - viewport_near.max(near));
            near = viewport_near.max(near);
            far = near + length;
        }
        if length <= 0.0 {
            break;
        }
    }
    if length <= 0.0 { empty } else { (near, length) }
}

/// `ComputeUnidimensionalMaxViewport` (UIElementLayout.cpp:74-129): the largest window the
/// element could be seen through, projected onto each smaller viewport in turn.
fn unidimensional_max_viewport(viewports: &[Viewport1D]) -> (f32, f32) {
    let Some(first) = viewports.first() else {
        return (f32::INFINITY, f32::NEG_INFINITY);
    };
    let mut max_near = first.offset;
    let mut max_far = first.offset + first.length;
    let mut max_length = first.length;
    for info in &viewports[1..] {
        let viewport_near = info.offset;
        let viewport_far = viewport_near + info.length;
        if max_length >= info.length {
            max_near = viewport_near;
            max_far = viewport_far;
            max_length = info.length;
        } else {
            let near_to_near = viewport_near - max_near;
            let far_to_far = viewport_far - max_far;
            if !(near_to_near <= 0.0 && far_to_far >= 0.0) {
                if near_to_near.abs() < far_to_far.abs() {
                    max_near = viewport_near;
                    max_far = viewport_near + max_length;
                } else {
                    max_near = viewport_far - max_length;
                    max_far = viewport_far;
                }
            }
        }
    }
    (max_near, max_length)
}

/// `ComputeUnidimensionalBringIntoViewDistance` (UIElementLayout.cpp:131-185): how far the
/// element (global offset and length) must move, summed from the innermost viewport out. An
/// element whose edge touches a viewport edge is inside it (distance 0).
fn unidimensional_bring_into_view_distance(
    element_offset: f32,
    element_length: f32,
    viewports: &[Viewport1D],
) -> f32 {
    if viewports.is_empty() {
        return f32::INFINITY;
    }
    let mut temp_offset = element_offset;
    let mut temp_length = element_length;
    let mut distance = 0.0f32;
    for info in viewports.iter().rev() {
        let viewport_near = info.offset;
        let viewport_far = viewport_near + info.length;
        let near_to_near = info.offset - temp_offset;
        let far_to_far = info.offset + info.length - (temp_offset + temp_length);
        temp_length = temp_length.min(info.length);
        if near_to_near <= 0.0 && far_to_far >= 0.0 {
            // Entirely within the viewport.
        } else if near_to_near > 0.0 && far_to_far < 0.0 {
            // Larger than the viewport, and the most possible is visible.
            temp_offset = viewport_near;
        } else if near_to_near.abs() <= far_to_far.abs() {
            distance += near_to_near.abs();
            temp_offset = viewport_near;
        } else {
            distance += far_to_far.abs();
            temp_offset = viewport_far - temp_length;
        }
    }
    distance
}

/// Bounds of `rect` mapped through the row-vector matrix `m` (`CGeneralTransform::TransformRect`).
pub(crate) fn transform_rect_bounds(m: &[f32; 6], rect: RectF) -> RectF {
    let corners = [
        (rect.x, rect.y),
        (rect.x + rect.width, rect.y),
        (rect.x, rect.y + rect.height),
        (rect.x + rect.width, rect.y + rect.height),
    ];
    let mut min = (f32::INFINITY, f32::INFINITY);
    let mut max = (f32::NEG_INFINITY, f32::NEG_INFINITY);
    for (x, y) in corners {
        let tx = x * m[0] + y * m[2] + m[4];
        let ty = x * m[1] + y * m[3] + m[5];
        min = (min.0.min(tx), min.1.min(ty));
        max = (max.0.max(tx), max.1.max(ty));
    }
    RectF {
        x: min.0,
        y: min.1,
        width: max.0 - min.0,
        height: max.1 - min.1,
    }
}

fn rect_f64(rect: RectF) -> uno_types::Rect {
    uno_types::Rect {
        x: f64::from(rect.x),
        y: f64::from(rect.y),
        width: f64::from(rect.width),
        height: f64::from(rect.height),
    }
}

/// `CUIElement::EffectiveViewportWalk` (UIElementLayout.cpp:381-470) with
/// `EffectiveViewportWalkCore` and `ComputeEffectiveViewportChangedEventArgsAndNotifyLayoutManager`
/// (uielement.cpp:4645-4745): for each listener, collect the root's arrange rect and the
/// viewport of every scroller between the root and the element, in global coordinates, compute
/// the effective viewport, max viewport and bring-into-view distances, and queue the element
/// on the layout manager when they changed.
///
/// WinUI reaches the listeners by walking down the viewport-dirty paths; this port walks up
/// from each listener instead (same viewports, same math), skipping elements that are not in
/// `root`'s tree, have no layout storage, or sit under a collapsed element (`GetIsLayoutSuspended`).
// ponytail: every listener is recomputed on each pass (O(listeners x depth)) instead of WinUI's
// LF_VIEWPORT_DIRTY paths, and queue order is registration order rather than tree order; port
// the dirty flags if listener counts make the pass show up in profiles.
pub(crate) fn effective_viewport_walk(
    root: &crate::content_root::ContentRootState,
    arrange_rect: RectF,
    listeners: &[Strong<DependencyObject>],
) {
    let Some(root_visual) = root.root_visual() else {
        return;
    };
    for element in listeners {
        if !is_framework_element(element) || element.layout_storage::<LayoutStorage, _>(|_| ()).is_none() {
            continue;
        }
        // The element must be in this root's tree, with no collapsed element on the way up.
        let mut top = element.clone();
        let mut suspended = is_collapsed(element);
        while let Some(parent) = top.parent() {
            suspended |= is_collapsed(&parent);
            top = parent;
        }
        if suspended || !(top.ptr_eq(&root_visual) || crate::popup::is_popup(&top)) {
            continue;
        }
        compute_effective_viewport(element, arrange_rect);
    }
}

/// The viewport `element` provides as a scroll container (its class's `scroller_viewport` hook),
/// in its own local space, or `None` when it is not a scroller.
pub(crate) fn scroller_viewport(element: &DependencyObject) -> Option<RectF> {
    let hook = element.class().find_scroller_viewport()?;
    // TransformToGlobalCoordinateSpaceThroughViewports (uielement.cpp:4545-4566)
    // intersects a scroll port with its own Clip before transforming it. An
    // ordinary element's clip never contributes a viewport.
    let mut visible = hook(element)?.visible;
    if let Some(clip) = element_clip(element) {
        visible = crate::focus_rect::intersect(visible, crate::geometry::Geometry::bounds(&clip));
    }
    // The managed ScrollViewer delegates its port to its template's presenter.
    // Its Clip lives in viewer coordinates, even when the template adds padding.
    if let Some(viewer) = crate::scrolling::scroll_content_presenter_managed::scroller(element)
        && let Some(clip) = element_clip(&viewer)
        && let Some(presenter) = Weak::from_ref(element).upgrade()
    {
        let chain = ancestor_chain(&presenter);
        if let Some(index) = chain.iter().position(|ancestor| ancestor.ptr_eq(&viewer)) {
            let from_viewer = invert_or_identity(&product_up_to(&chain[..index]));
            let bounds = transform_rect_bounds(&from_viewer, crate::geometry::Geometry::bounds(&clip));
            visible = crate::focus_rect::intersect(visible, bounds);
        }
    }
    Some(visible)
}

/// The viewport of the nearest scroller above `element`, in `element`'s coordinates, not clipped
/// by the scrollers above that one or by the window; `None` when no ancestor is a scroller.
pub(crate) fn nearest_scroller_viewport(element: &Strong<DependencyObject>) -> Option<RectF> {
    let chain = ancestor_chain(element);
    let (index, visible) = (1..chain.len()).find_map(|index| Some((index, scroller_viewport(&chain[index])?)))?;
    // The scroller's own matrix places it in its parent; its viewport is already in its space.
    let from_scroller = invert_or_identity(&product_up_to(&chain[..index]));
    Some(transform_rect_bounds(&from_scroller, visible))
}

/// `ComputeEffectiveViewportChangedEventArgsAndNotifyLayoutManager` (uielement.cpp:4673-4745)
/// for one element.
fn compute_effective_viewport(element: &Strong<DependencyObject>, arrange_rect: RectF) {
    let chain = ancestor_chain(element);
    // The root visual is not a viewport, but the original arrange rect clamps every effective
    // viewport (LayoutManager.cpp:371-380).
    let mut horizontal = vec![Viewport1D {
        offset: arrange_rect.x,
        length: arrange_rect.width,
    }];
    let mut vertical = vec![Viewport1D {
        offset: arrange_rect.y,
        length: arrange_rect.height,
    }];
    // `EffectiveViewportWalkCore` (uielement.cpp:4645-4670): every scroller above the element,
    // outermost first, adds its viewport in global coordinates. The element's own viewport (when
    // it is a scroller) is not one of them: WinUI computes the args before adding it.
    for index in (1..chain.len()).rev() {
        if let Some(visible) = scroller_viewport(&chain[index]) {
            let global = transform_rect_bounds(&product_up_to(&chain[index..]), visible);
            horizontal.push(Viewport1D {
                offset: global.x,
                length: global.width,
            });
            vertical.push(Viewport1D {
                offset: global.y,
                length: global.height,
            });
        }
    }

    let to_global = product_up_to(&chain);
    let from_global = invert_or_identity(&to_global);
    let size = UIElement::render_size(element);
    let rect = transform_rect_bounds(
        &to_global,
        RectF {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        },
    );

    let (ev_x, ev_width) = unidimensional_effective_viewport(&horizontal);
    let (ev_y, ev_height) = unidimensional_effective_viewport(&vertical);
    let ev = if ev_x != f32::INFINITY && ev_y != f32::INFINITY {
        transform_rect_bounds(
            &from_global,
            RectF {
                x: ev_x,
                y: ev_y,
                width: ev_width,
                height: ev_height,
            },
        )
    } else {
        RectF {
            x: f32::INFINITY,
            y: f32::INFINITY,
            width: f32::NEG_INFINITY,
            height: f32::NEG_INFINITY,
        }
    };
    let (mv_x, mv_width) = unidimensional_max_viewport(&horizontal);
    let (mv_y, mv_height) = unidimensional_max_viewport(&vertical);
    let mv = transform_rect_bounds(
        &from_global,
        RectF {
            x: mv_x,
            y: mv_y,
            width: mv_width,
            height: mv_height,
        },
    );
    let dx = unidimensional_bring_into_view_distance(rect.x, rect.width, &horizontal);
    let dy = unidimensional_bring_into_view_distance(rect.y, rect.height, &vertical);

    let values = crate::routed_event_args::EffectiveViewportChangedEventArgs {
        effective_viewport: rect_f64(ev),
        max_viewport: rect_f64(mv),
        bring_into_view_distance_x: f64::from(dx),
        bring_into_view_distance_y: f64::from(dy),
    };
    let changed = element.with_layout_storage::<LayoutStorage, _>(|state| {
        if state.effective_viewport == values {
            false
        } else {
            state.effective_viewport = values;
            true
        }
    });
    if changed {
        crate::layout_manager::enqueue_for_effective_viewport_changed(element, values);
    }
}

#[cfg(test)]
mod layout_round_tests {
    use super::*;

    #[test]
    fn layout_round_ties_round_toward_positive_infinity() {
        // XcpRound(x) = floor(x + 0.5):
        //   0.5  -> floor(1.0)  = 1
        //  -0.5  -> floor(0.0)  = 0
        //  -1.5  -> floor(-1.0) = -1   (f64::round would give -2)
        //   2.5  -> floor(3.0)  = 3
        assert_eq!(layout_round_value(0.5, 1.0), 1.0);
        assert_eq!(layout_round_value(-0.5, 1.0), 0.0);
        assert_eq!(layout_round_value(-1.5, 1.0), -1.0);
        assert_eq!(layout_round_value(2.5, 1.0), 3.0);
    }

    #[test]
    fn layout_round_scales_ties_in_device_pixels() {
        // 28.5 / 1.5 = 19; scaled by 1.5 -> 28.5; floor(28.5 + 0.5) = 29;
        // 29 / 1.5 = 19.333333... as f32.
        let expected = (29.0_f64 / 1.5_f64) as f32;
        assert_eq!(layout_round_value(28.5 / 1.5, 1.5), expected);
    }

    #[test]
    fn layout_round_non_finite_values_pass_through() {
        for value in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            let rounded = layout_round_value(value, 1.5);
            if value.is_nan() {
                assert!(rounded.is_nan(), "NaN passes through unchanged");
            } else {
                assert_eq!(rounded, value, "{value} passes through unchanged");
            }
        }
    }

    #[test]
    fn layout_round_disabled_arrange_keeps_unrounded_rect() {
        let element = DependencyObject::with_type(TypeIndex(TYPE_UIELEMENT), &UI_ELEMENT_VTABLE);
        let raw = RectF {
            x: 0.3,
            y: 0.6,
            width: 10.7,
            height: 20.4,
        };
        // With layout rounding on (the default) at scale 1: floor(x + 0.5) per component.
        UIElement::arrange(&element, raw);
        assert_eq!(
            UIElement::layout_slot(&element),
            Some(RectF {
                x: 0.0,
                y: 1.0,
                width: 11.0,
                height: 20.0,
            })
        );
        element
            .set_value(
                PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING),
                Value::Bool(false),
            )
            .expect("UseLayoutRounding");
        UIElement::invalidate_arrange(&element);
        UIElement::arrange(&element, raw);
        assert_eq!(UIElement::layout_slot(&element), Some(raw));
        assert_eq!(
            UIElement::render_size(&element),
            SizeF {
                width: 10.7,
                height: 20.4,
            }
        );
        let offset = UIElement::layout_offset(&element);
        assert_eq!((offset.x, offset.y), (0.3, 0.6));
    }
}

//! `Microsoft.UI.Xaml.Controls.Panel`: the base of containers with a `Children` collection
//! (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/panel.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Panel_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Panel/Panel.cs
//! Implements: Microsoft.UI.Xaml.Controls.Panel
//!
//! `Panel` is abstract in the API model (`TYPE_FLAG_ABSTRACT`), so `activate` refuses it; its
//! class data carries the `Children` collection object (`UIElementCollection`) that subclasses
//! such as `Canvas` inherit. Measure/arrange are Phase 3.
//!
//! `Panel.Background` paints the panel's render size through the panel's `record` hook (Uno's
//! panels use a `BorderVisual`, `Panel.CreateElementVisual`, whose background with no border fills
//! the whole visual). Grid, StackPanel and RelativePanel share the BorderVisual painting and child clip.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_gfx::{DrawingFactory, DrawingSession, PointF, RectF, RoundRect};
use uno_meta::tables::{
    PROP_GRID_BORDERBRUSH, PROP_GRID_BORDERTHICKNESS, PROP_GRID_CORNERRADIUS,
    PROP_PANEL_BACKGROUND, PROP_PANEL_BACKGROUNDTRANSITION, PROP_PANEL_CHILDREN,
    PROP_RELATIVEPANEL_BORDERBRUSH, PROP_RELATIVEPANEL_BORDERTHICKNESS,
    PROP_RELATIVEPANEL_CORNERRADIUS, PROP_STACKPANEL_BORDERBRUSH,
    PROP_STACKPANEL_BORDERTHICKNESS, PROP_STACKPANEL_CORNERRADIUS, TYPE_GRID, TYPE_PANEL,
    TYPE_RELATIVEPANEL, TYPE_STACKPANEL,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};

use crate::brush_paint::{fill_round_rect, property_paint};
use crate::ui_element::UIElement;

use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::ui_element_collection::UIElementCollection;

/// Class-specific state of a Panel: its `Children` collection object and an optional
/// subclass-specific slot (Grid's definitions and flags), so a Panel subclass keeps Panel's
/// `Children` plumbing without a second class-data slot.
pub(crate) struct PanelData {
    pub(crate) children: Option<Strong<DependencyObject>>,
    pub(crate) extra: Option<Box<dyn std::any::Any>>,
}

pub(crate) static PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_panel),
    default_value: Some(panel_default_value),
    drain_class_data: Some(drain_panel_class_data),
    on_property_changed: Some(panel_property_changed),
    for_each_child: Some(panel_for_each_child),
    record: Some(panel_record),
    hit_test_local: Some(panel_hit_test_local),
    ..ClassVTable::EMPTY
};

/// `CPanel::HitTestLocalInternal` -> `CBorder::HitTestLocalInternalImpl` (panel.cpp:334-340):
/// a Panel is hit in its arranged box only when it has a `Background`.
fn panel_hit_test_local(element: &DependencyObject, point: PointF) -> bool {
    let size = UIElement::render_size(element);
    if !(size.width > 0.0 && size.height > 0.0) {
        return false;
    }
    if !matches!(
        element.get_value(PropertyIndex(PROP_PANEL_BACKGROUND)),
        Value::Object(_)
    ) {
        return false;
    }
    point.x >= 0.0 && point.y >= 0.0 && point.x < size.width && point.y < size.height
}

fn is_assignable_grid(type_index: TypeIndex) -> bool {
    is_assignable_from(TypeIndex(TYPE_GRID), type_index)
}

fn panel_property_changed(object: &DependencyObject, change: &PropertyChange) {
    // BorderBrush/BorderThickness/CornerRadius of a Panel subclass repaint its border box.
    let property = change.property.0;
    if property == PROP_GRID_BORDERBRUSH
        || property == PROP_GRID_BORDERTHICKNESS
        || property == PROP_GRID_CORNERRADIUS
        || property == PROP_STACKPANEL_BORDERBRUSH
        || property == PROP_STACKPANEL_BORDERTHICKNESS
        || property == PROP_STACKPANEL_CORNERRADIUS
        || property == PROP_RELATIVEPANEL_BORDERBRUSH
        || property == PROP_RELATIVEPANEL_BORDERTHICKNESS
        || property == PROP_RELATIVEPANEL_CORNERRADIUS
    {
        UIElement::invalidate_render(object);
    }
    if let Some(base) = PANEL_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    // Uno `Panel.OnBackgroundChanged` -> `BorderHelper.SetUpBrushTransitionIfAllowed`.
    crate::simple_transitions::on_background_changed(
        object,
        change,
        PROP_PANEL_BACKGROUND,
        PROP_PANEL_BACKGROUNDTRANSITION,
    );
}

/// The border brush, thickness and radius used for both painting and child clipping.
pub(crate) fn panel_border_properties(type_index: TypeIndex) -> Option<(u32, u32, u32)> {
    if is_assignable_grid(type_index) {
        Some((PROP_GRID_BORDERBRUSH, PROP_GRID_BORDERTHICKNESS, PROP_GRID_CORNERRADIUS))
    } else if is_assignable_from(TypeIndex(TYPE_STACKPANEL), type_index) {
        Some((
            PROP_STACKPANEL_BORDERBRUSH,
            PROP_STACKPANEL_BORDERTHICKNESS,
            PROP_STACKPANEL_CORNERRADIUS,
        ))
    } else if is_assignable_from(TypeIndex(TYPE_RELATIVEPANEL), type_index) {
        Some((
            PROP_RELATIVEPANEL_BORDERBRUSH,
            PROP_RELATIVEPANEL_BORDERTHICKNESS,
            PROP_RELATIVEPANEL_CORNERRADIUS,
        ))
    } else {
        None
    }
}

/// The panel's `BorderVisual` background (`BorderVisual.Paint` with no border or corner radius):
/// `Background` fills the render size.
fn panel_record(
    element: &DependencyObject,
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
) {
    let size = UIElement::render_size(element);
    if !(size.width > 0.0 && size.height > 0.0) {
        return;
    }
    // Uno `Panel.CreateElementVisual` returns a `BorderVisual`: a Panel subclass with its own
    // border and corner properties paints through the shared border-box path.
    if let Some((brush_property, thickness_property, corner_property)) = panel_border_properties(element.type_index()) {
        crate::border::paint_panel_border_box(
            element,
            brush_property,
            thickness_property,
            corner_property,
            session,
            factory,
        );
        return;
    }
    paint_background(element, PROP_PANEL_BACKGROUND, session, factory);
}

/// Fills the render size of `element` with the brush in `property`, without border or corners
/// (Panel and Page).
pub(crate) fn paint_background(
    element: &DependencyObject,
    property: u32,
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
) {
    let size = UIElement::render_size(element);
    if !(size.width > 0.0 && size.height > 0.0) {
        return;
    }
    let rect = RectF {
        x: 0.0,
        y: 0.0,
        width: size.width,
        height: size.height,
    };
    if let Some(paint) = property_paint(element, property, rect, factory) {
        let zero = PointF { x: 0.0, y: 0.0 };
        let round_rect = RoundRect {
            rect,
            top_left: zero,
            top_right: zero,
            bottom_right: zero,
            bottom_left: zero,
        };
        fill_round_rect(session, factory, &round_rect, &paint);
    }
}

fn create_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_panel_object(type_index, &PANEL_VTABLE)
}

/// Allocates a Panel-shaped object (Panel or a subclass such as Canvas) with its `Children`
/// collection. The vtable's `create` hook passes the object's own (possibly dynamic) type
/// index.
pub(crate) fn create_panel_object(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    let children = UIElementCollection::create_with_owner(&object);
    object.set_class_data(PanelData {
        children: Some(children),
        extra: None,
    });
    object
}

/// Reads the Panel subclass's type-erased `extra` state.
pub(crate) fn panel_extra<T: std::any::Any, R>(
    object: &DependencyObject,
    f: impl FnOnce(&T) -> R,
) -> Option<R> {
    object.class_data::<PanelData, _>(|data| data.extra.as_ref().and_then(|e| e.downcast_ref::<T>()).map(f))
        .flatten()
}

/// Mutates the Panel subclass's type-erased `extra` state.
pub(crate) fn panel_extra_mut<T: std::any::Any, R>(
    object: &DependencyObject,
    f: impl FnOnce(&mut T) -> R,
) -> Option<R> {
    object.class_data_mut::<PanelData, _>(|data| {
        data.extra
            .as_mut()
            .and_then(|e| e.downcast_mut::<T>())
            .map(f)
    })
    .flatten()
}

/// Installs the Panel subclass's type-erased `extra` state.
pub(crate) fn set_panel_extra<T: std::any::Any>(object: &DependencyObject, extra: T) {
    object.class_data_mut::<PanelData, _>(|data| {
        data.extra = Some(Box::new(extra));
    });
}

/// `Panel.Children` default: the panel's child collection (WinUI creates the collection with
/// the panel as owner).
pub(crate) fn panel_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    if property == PropertyIndex(PROP_PANEL_CHILDREN) {
        return Panel::children(object).map(Value::Object);
    }
    PANEL_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

/// Moves the `Children` collection into the release worklist; its own `drain_class_data` hook
/// then releases the child elements iteratively.
pub(crate) fn drain_panel_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    if let Some(Some(children)) =
        object.class_data_mut::<PanelData, _>(|data| data.children.take())
    {
        out.push(children);
    }
}

/// Enumerates the panel's `Children` in order (`CUIElement::EnterImpl` "work on the
/// children" over `m_pChildren`).
pub(crate) fn panel_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    let Some(children) = Panel::children(object) else {
        return;
    };
    for index in 0..UIElementCollection::size(&children) {
        if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
            f(&child);
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Panel`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Panel;

impl Panel {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PANEL_VTABLE
    }

    /// The panel's `Children` collection object.
    pub fn children(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
        panel
            .class_data::<PanelData, _>(|data| data.children.clone())
            .flatten()
    }

    /// Allocates a Panel-shaped object (with its `Children` collection) whose class vtable is
    /// `vtable`: the Rust counterpart of a custom `Panel` subclass in app code.
    pub fn create_with_vtable(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        create_panel_object(type_index, vtable)
    }
}

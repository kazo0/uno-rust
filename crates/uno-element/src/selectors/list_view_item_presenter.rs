//! `Microsoft.UI.Xaml.Controls.Primitives.ListViewItemPresenter`: the template root of the
//! Fluent `ListViewItem` and `GridViewItem` styles (CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewItemPresenter_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ListViewBaseItemChrome.cpp (the chrome layers)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ListViewItemPresenter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ListViewBaseItemChrome.h.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ListViewBaseItemChrome.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ListViewBaseItemChrome.uno.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ListViewBaseItemChromeVisual.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.ListViewItemPresenter
//!
//! The presenter is a `ContentPresenter` subclass: it hosts the item's content (its inherited
//! `Content`/`ContentTemplate`/`ContentMargin`) and the Fluent templates set its chrome brush
//! and metric properties (`SelectedBackground`, `SelectionIndicatorBrush`, ...). The chrome
//! (`CListViewBaseItemChrome`) paints three layers around the content:
//! - the backplate, the item's background at rest and the state brush otherwise
//!   (`SetBackplateBackground`);
//! - the selection indicator, a 3x16 pill at the item's left edge shown when the item is
//!   selected and `SelectionIndicatorVisualEnabled` (`EnsureSelectionIndicator`);
//! - for a `GridViewItem` parent, a 1px hover border or a selection ring of
//!   `SelectedBorderThickness`/`SelectedBorderBrush` plus the 1px `SelectedInnerBorderBrush`
//!   ring just inside it (`EnsureOuterBorder`/`EnsureInnerSelectionBorder`).
//!
//! Since 08-45 the selected-state layers draw; the multi-select check glyph, drag/reorder hint
//! and check-box chrome remain unported (tracking/deviations/08-07).
//!
//! The rounded chrome (`IsRoundedListViewBaseItemChromeEnabled`, theme resource
//! `ListViewBaseItemRoundedChromeEnabled`) is assumed on: the port's only
//! `ListViewItemPresenter` templates are the Fluent corpus styles, whose theme dictionaries set
//! it to True (ListViewItem_themeresources.xaml:698).

use uno_base::Strong;
use uno_composition::Visual;
use uno_gfx::{ClipOp, DrawingFactory, DrawingSession};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTENTPRESENTER_CORNERRADIUS, PROP_CONTROL_BACKGROUND, PROP_LISTVIEWITEMPRESENTER_CHECKMODE,
    PROP_LISTVIEWITEMPRESENTER_POINTEROVERBACKGROUND, PROP_LISTVIEWITEMPRESENTER_PRESSEDBACKGROUND,
    PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBACKGROUND, PROP_LISTVIEWITEMPRESENTER_SELECTEDPRESSEDBACKGROUND,
    PROP_LISTVIEWITEMPRESENTER_SELECTEDDISABLEDBACKGROUND,
    PROP_CONTENTPRESENTER_FOREGROUND, PROP_LISTVIEWITEMPRESENTER_POINTEROVERFOREGROUND,
    PROP_LISTVIEWITEMPRESENTER_SELECTEDFOREGROUND, PROP_LISTVIEWITEMPRESENTER_POINTEROVERBORDERBRUSH,
    PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTEDPRESSEDBORDERBRUSH,
    PROP_LISTVIEWITEMPRESENTER_SELECTEDDISABLEDBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORDISABLEDBRUSH,
    PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORPOINTEROVERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORPRESSEDBRUSH,
    PROP_LISTVIEWITEMPRESENTER_CONTENTMARGIN, PROP_LISTVIEWITEMPRESENTER_SELECTEDBACKGROUND,
    PROP_LISTVIEWITEMPRESENTER_SELECTEDBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTEDBORDERTHICKNESS,
    PROP_LISTVIEWITEMPRESENTER_SELECTEDINNERBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORBRUSH,
    PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORCORNERRADIUS,
    PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORVISUALENABLED, TYPE_GRIDVIEWITEM, TYPE_LISTVIEWITEMPRESENTER,
};
use uno_props::namescope::templated_parent;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, Value};
use uno_types::{CornerRadius, RectF, Thickness};

use crate::border::border_round_rect;
use crate::brush_paint::{fill_ring, fill_round_rect, property_paint};
use crate::content_presenter::{
    CONTENT_PRESENTER_VTABLE, content_presenter_drain_class_data, content_presenter_for_each_child,
    content_presenter_extra, set_content_presenter_extra,
    content_presenter_property_changed, content_presenter_validate_set,
    create_content_presenter_with as create_presenter_with,
};
use crate::selectors::selector_item::{Interaction, ListItemState, list_item_state};
use crate::ui_element::UIElement;

pub(crate) static LIST_VIEW_ITEM_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWITEMPRESENTER),
    base: Some(&CONTENT_PRESENTER_VTABLE),
    create: Some(create_list_view_item_presenter),
    validate_set: Some(content_presenter_validate_set),
    on_property_changed: Some(list_view_item_presenter_property_changed),
    drain_class_data: Some(content_presenter_drain_class_data),
    for_each_child: Some(content_presenter_for_each_child),
    record: Some(list_view_item_presenter_record),
    ..ClassVTable::EMPTY
};

fn create_list_view_item_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_presenter_with(type_index, &LIST_VIEW_ITEM_PRESENTER_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.ListViewItemPresenter`; instances
/// are `Strong<DependencyObject>`.
pub struct ListViewItemPresenter;

impl ListViewItemPresenter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_ITEM_PRESENTER_VTABLE
    }

    /// Creates an empty presenter.
    pub fn create() -> Strong<DependencyObject> {
        create_list_view_item_presenter(TypeIndex(TYPE_LISTVIEWITEMPRESENTER))
    }
}

// ---- the chrome (ListViewBaseItemChrome.mux.cs) -------------------------------------------------

/// `s_backplateMargin` (ListViewBaseItemChrome.mux.cs:63): the ListViewItem backplate's inset.
const BACKPLATE_MARGIN: (f32, f32, f32, f32) = (4.0, 2.0, 4.0, 2.0);

/// The GridView backplate's inset when the outer border is present: a 1px margin keeps the
/// backplate from bleeding through the opaque selection border (`SetBackplateMargin`).
const GRID_BACKPLATE_MARGIN: f32 = 1.0;

/// `s_selectionIndicatorSize` (:36).
const SELECTION_INDICATOR_SIZE: (f32, f32) = (3.0, 16.0);

/// `s_selectionIndicatorMargin.Left` (:38): the pill's left offset inside the item.
const SELECTION_INDICATOR_LEFT: f32 = 4.0;

/// `s_generalCornerRadius` (:27): the backplate and outer border radius.
const GENERAL_CORNER_RADIUS: f64 = 4.0;

/// The presenter's templated parent: the `ListViewItem`/`GridViewItem` that owns the chrome
/// (`GetParentListViewBaseItemNoRef`). A detached presenter (contract fixtures) has none.
fn owner_item(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    templated_parent(presenter).or_else(|| presenter.parent())
}

fn outer_border(state: &ListItemState) -> Option<u32> {
    match (state.selected, state.interaction) {
        (true, Interaction::Disabled) => Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDDISABLEDBORDERBRUSH),
        (true, Interaction::Pressed) => Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDPRESSEDBORDERBRUSH),
        (true, Interaction::Over) => Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBORDERBRUSH),
        (true, Interaction::Rest) => Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDBORDERBRUSH),
        (false, Interaction::Over) => Some(PROP_LISTVIEWITEMPRESENTER_POINTEROVERBORDERBRUSH),
        (false, _) => None,
    }
}

fn shows_selection_border(presenter: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_LISTVIEWITEMPRESENTER), presenter.type_index())
        && owner_item(presenter).is_some_and(|item| {
            is_assignable_from(TypeIndex(TYPE_GRIDVIEWITEM), item.type_index())
                && outer_border(&list_item_state(&item)).is_some()
        })
}

/// IsOpaqueBrush tests the colors, ignoring Brush.Opacity.
fn opaque_border(presenter: &DependencyObject, property: u32) -> bool {
    let Value::Object(brush) = presenter.get_value(PropertyIndex(property)) else { return false };
    if let Some(color) = uno_props::SolidColorBrush::color(&brush) {
        return color.a == u8::MAX;
    }
    crate::GradientBrush::gradient_stops(&brush).is_some_and(|stops| {
        let stops = crate::GradientStopCollection::items(&stops);
        !stops.is_empty() && stops.iter().all(|stop| crate::GradientStop::color(stop).a == u8::MAX)
    })
}

/// SetForegroundBrush uses the animation layer, leaving local and inherited values intact.
pub(super) fn update_foreground(presenter: &DependencyObject, state: &ListItemState) {
    let property = if state.selected {
        Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDFOREGROUND)
    } else if matches!(state.interaction, Interaction::Over | Interaction::Pressed) {
        Some(PROP_LISTVIEWITEMPRESENTER_POINTEROVERFOREGROUND)
    } else {
        None
    };
    let foreground = PropertyIndex(PROP_CONTENTPRESENTER_FOREGROUND);
    if let Some(value @ Value::Object(_)) = property.map(|p| presenter.get_value(PropertyIndex(p))) {
        let _ = presenter.set_animated_value(foreground, value);
    } else {
        let _ = presenter.clear_animated_value(foreground);
    }
}

/// The selection border the presenter should show, without creating or sizing it:
/// `Some(None)` when it should show one that does not exist yet.
#[cfg(debug_assertions)]
pub(crate) fn peek_selection_border(presenter: &DependencyObject) -> Option<Option<Visual>> {
    shows_selection_border(presenter)
        .then(|| content_presenter_extra::<Visual, _>(presenter, Clone::clone))
}

/// `EnsureOuterBorder` appends a non-hit-testable layer after the item's content. Keep the
/// layer on the presenter so a clean frame reuses its recording, and detach it on deselection.
pub(crate) fn selection_border_visual(presenter: &DependencyObject) -> Option<Visual> {
    if !shows_selection_border(presenter) {
        return None;
    }
    let visual = content_presenter_extra::<Visual, _>(presenter, Clone::clone).unwrap_or_else(|| {
        let visual = crate::composition_target::shared_compositor().create_container_visual().as_visual().clone();
        set_content_presenter_extra(presenter, visual.clone());
        visual
    });
    let size = UIElement::render_size(presenter);
    visual.set_size(size.width, size.height);
    Some(visual)
}

fn collapse(thickness: Thickness) -> (f32, f32, f32, f32) {
    (
        thickness.left as f32,
        thickness.top as f32,
        thickness.right as f32,
        thickness.bottom as f32,
    )
}

fn corner_radius(presenter: &DependencyObject, property: u32, default: f64) -> CornerRadius {
    match presenter.get_value(PropertyIndex(property)) {
        Value::Struct(uno_props::StructValue::CornerRadius(radius)) => radius,
        _ => CornerRadius {
            top_left: default,
            top_right: default,
            bottom_right: default,
            bottom_left: default,
        },
    }
}

/// Deflates `rect` by `(left, top, right, bottom)`.
fn deflate(rect: RectF, (left, top, right, bottom): (f32, f32, f32, f32)) -> RectF {
    RectF {
        x: rect.x + left,
        y: rect.y + top,
        width: (rect.width - left - right).max(0.0),
        height: (rect.height - top - bottom).max(0.0),
    }
}

/// Paints a brush fill, skipping the fully transparent brushes (the Fluent item backgrounds are
/// `SubtleFillColorTransparentBrush`).
fn fill(
    element: &DependencyObject,
    property: u32,
    bounds: RectF,
    radius: CornerRadius,
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
) {
    let Some(paint) = property_paint(element, property, bounds, factory) else {
        return;
    };
    if let crate::brush_paint::Paint::Color(argb) = paint
        && argb >> 24 == 0
    {
        return;
    }
    // BorderVisual clips the rounded background to its own shape before painting.
    let shape = border_round_rect(bounds, radius, (0.0, 0.0, 0.0, 0.0), true);
    session.save();
    session.clip_round_rect(&shape, ClipOp::Intersect);
    fill_round_rect(session, factory, &shape, &paint);
    session.restore();
}

/// The chrome's render walk (`RenderLayers`): the backplate under the content, then the
/// selection indicator and the GridView selection borders over it.
fn list_view_item_presenter_record(
    element: &DependencyObject,
    session: &mut dyn DrawingSession,
    factory: &dyn DrawingFactory,
) {
    let size = UIElement::render_size(element);
    if !(size.width > 0.0 && size.height > 0.0) {
        return;
    }
    let bounds = RectF {
        x: 0.0,
        y: 0.0,
        width: size.width,
        height: size.height,
    };
    let corner = corner_radius(element, PROP_CONTENTPRESENTER_CORNERRADIUS, GENERAL_CORNER_RADIUS);
    let Some(item) = owner_item(element) else { return };
    let state = list_item_state(&item);
    let selected = state.selected;
    let grid = is_assignable_from(TypeIndex(TYPE_GRIDVIEWITEM), item.type_index());

    // Uno's ListViewBaseItemChrome.uno.cs implements IBorderInfoProvider. Its
    // rounded presenter clips the chrome layers in addition to their own clips.
    if grid {
        let clip = border_round_rect(bounds, corner, (0.0, 0.0, 0.0, 0.0), true);
        session.save();
        session.clip_round_rect(&clip, ClipOp::Intersect);
    }

    // SetBackplateBackground (ListViewBaseItemChrome.cpp:4232-4302).
    let border = outer_border(&state);
    let backplate_inset = if grid {
        if border.is_some_and(|property| opaque_border(element, property)) {
            (
                GRID_BACKPLATE_MARGIN,
                GRID_BACKPLATE_MARGIN,
                GRID_BACKPLATE_MARGIN,
                GRID_BACKPLATE_MARGIN,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        }
    } else {
        BACKPLATE_MARGIN
    };
    let background = match (selected, state.interaction) {
        (true, Interaction::Disabled) => Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDDISABLEDBACKGROUND),
        (true, Interaction::Pressed) => Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDPRESSEDBACKGROUND),
        (true, Interaction::Over) => Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBACKGROUND),
        (true, Interaction::Rest) => Some(PROP_LISTVIEWITEMPRESENTER_SELECTEDBACKGROUND),
        (false, Interaction::Pressed) => Some(PROP_LISTVIEWITEMPRESENTER_PRESSEDBACKGROUND),
        (false, Interaction::Over) => Some(PROP_LISTVIEWITEMPRESENTER_POINTEROVERBACKGROUND),
        (false, _) => None,
    };
    let backplate = deflate(bounds, backplate_inset);
    if let Some(property) = background {
        fill(element, property, backplate, corner, session, factory);
    } else if state.interaction == Interaction::Rest {
        fill(&item, PROP_CONTROL_BACKGROUND, backplate, corner, session, factory);
    }

    if grid {
        session.restore();
        if let Some(property) = border && let Some(visual) = selection_border_visual(element) {
            let Ok(mut recorder) = factory.create_recording(&bounds) else {
                visual.set_content(None);
                return;
            };
            let session = recorder.as_mut();
            let clip = border_round_rect(bounds, corner, (0.0, 0.0, 0.0, 0.0), true);
            session.save();
            session.clip_round_rect(&clip, ClipOp::Intersect);
            // Outer selection border (`EnsureOuterBorder`): the ring over the content.
            let thickness = if selected {
                match element.get_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_SELECTEDBORDERTHICKNESS)) {
                    Value::Struct(uno_props::StructValue::Thickness(thickness)) => collapse(thickness),
                    _ => (2.0, 2.0, 2.0, 2.0),
                }
            } else {
                (1.0, 1.0, 1.0, 1.0)
            };
            let inner_bounds = deflate(bounds, thickness);
            let inner_edge = border_round_rect(inner_bounds, corner, thickness, false);
            if let Some(paint) = property_paint(element, property, bounds, factory) {
                let outer = border_round_rect(bounds, corner, thickness, true);
                session.save();
                session.clip_round_rect(&outer, ClipOp::Intersect);
                fill_ring(session, factory, &outer, &inner_edge, &paint);
                session.restore();
            }
            // SetInnerSelectionBorderCornerRadius clamps the nested border radii to 3.
            if selected && let Some(paint) = property_paint(
                element,
                PROP_LISTVIEWITEMPRESENTER_SELECTEDINNERBORDERBRUSH,
                inner_bounds,
                factory,
            ) {
                let radius = CornerRadius {
                    top_left: (corner.top_left - f64::from(thickness.0)).max(3.0),
                    top_right: (corner.top_right - f64::from(thickness.2)).max(3.0),
                    bottom_right: (corner.bottom_right - f64::from(thickness.2)).max(3.0),
                    bottom_left: (corner.bottom_left - f64::from(thickness.0)).max(3.0),
                };
                let stroke = (1.0, 1.0, 1.0, 1.0);
                let outer = border_round_rect(inner_bounds, radius, stroke, true);
                let inner = border_round_rect(deflate(inner_bounds, stroke), radius, stroke, false);
                session.save();
                session.clip_round_rect(&inner_edge, ClipOp::Intersect);
                session.clip_round_rect(&outer, ClipOp::Intersect);
                fill_ring(session, factory, &outer, &inner, &paint);
                session.restore();
            }
            session.restore();
            visual.set_content(Some(recorder.finish()));
        }
    } else if selected && state.indicator
        && matches!(
            element.get_value(PropertyIndex(
                PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORVISUALENABLED
            )),
            Value::Bool(true)
        )
    {
        // Selection indicator (`EnsureSelectionIndicator`): the 3x16 pill at the left edge,
        // vertically centered (`GetSelectionIndicatorHeightFromAvailableHeight`: stretched
        // between the 20px top/bottom margins, at least 16px tall).
        let height = SELECTION_INDICATOR_SIZE.1.max(size.height - 40.0);
        let indicator = RectF {
            x: SELECTION_INDICATOR_LEFT,
            y: ((size.height - height) / 2.0).max(0.0),
            width: SELECTION_INDICATOR_SIZE.0,
            height,
        };
        fill(
            element,
            match state.interaction {
                Interaction::Disabled => PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORDISABLEDBRUSH,
                Interaction::Pressed => PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORPRESSEDBRUSH,
                Interaction::Over => PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORPOINTEROVERBRUSH,
                Interaction::Rest => PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORBRUSH,
            },
            indicator,
            corner_radius(element, PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORCORNERRADIUS, 1.5),
            session,
            factory,
        );
    }
}

/// The chrome's property range (`ListViewItemPresenterCheckMode` .. `SelectionIndicatorVisualEnabled`):
/// a change re-records the chrome; `ContentMargin` re-measures the content too.
fn is_chrome_property(property: u32) -> bool {
    (PROP_LISTVIEWITEMPRESENTER_CHECKMODE..=PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORVISUALENABLED)
        .contains(&property)
}

fn list_view_item_presenter_property_changed(object: &DependencyObject, change: &PropertyChange) {
    content_presenter_property_changed(object, change);
    if matches!(change.property.0,
        PROP_LISTVIEWITEMPRESENTER_SELECTEDFOREGROUND | PROP_LISTVIEWITEMPRESENTER_POINTEROVERFOREGROUND
    ) && let Some(item) = owner_item(object) {
        update_foreground(object, &list_item_state(&item));
    }
    if is_chrome_property(change.property.0) {
        if change.property.0 == PROP_LISTVIEWITEMPRESENTER_CONTENTMARGIN {
            UIElement::invalidate_measure(object);
        }
        UIElement::invalidate_render(object);
    }
}

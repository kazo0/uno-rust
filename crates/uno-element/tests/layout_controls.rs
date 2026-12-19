//! SplitView, Expander and InfoBar tests (CTRL-02, CTRL-04): code-built trees with the controls'
//! Fluent template parts and visual states, driven through the public API, `window_input` and
//! the dispatcher clock. The real Fluent styles are exercised by
//! `crates/uno-theme-fluent/tests/template_contract.rs`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_SplitView.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Expander.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_InfoBar.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use support::TestRoot;

use uno_base::Strong;
use uno_binding::{Binding, RelativeSource, RelativeSourceMode};
use uno_element::layout_controls::{
    SplitView, SplitViewDisplayMode, SplitViewLightDismissAutomationPeer, SplitViewPaneClosingEventArgs,
    SplitViewPanePlacement, SplitViewTemplateSettings,
};
use uno_element::automation::AutomationPeer;
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, CompositeTransform, Control,
    ControlTemplate, Grid, Rectangle, RectangleGeometry, TemplateContext,
    TemplateFactory, UIElement, VisualState, VisualStateGroup, VisualStateManager, VisualTransition,
    window_input,
};
use uno_host::input_event::{InputKind, PointerDeviceKind};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_CHILD, PROP_COLUMNDEFINITION_WIDTH, PROP_COMPOSITETRANSFORM_TRANSLATEX,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_GEOMETRY_TRANSFORM,
    PROP_GRID_COLUMN, PROP_GRID_COLUMNSPAN,
    PROP_SHAPE_FILL, PROP_SPLITVIEW_CONTENT, PROP_SPLITVIEW_PANE,
    PROP_UIELEMENT_CLIP, PROP_UIELEMENT_RENDERTRANSFORM, PROP_UIELEMENT_VISIBILITY, TYPE_SPLITVIEW,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_styling::Setter;
use uno_types::{GridLength, GridUnitType, SizeF};

const TS: u64 = 1_000_000;

// ---- shared helpers ----

fn bind_to_templated_parent(target: &Strong<DependencyObject>, property: u32, path: &str) {
    let binding = Binding::with_path(path);
    let source = RelativeSource::create(RelativeSourceMode::TemplatedParent);
    Binding::set_relative_source(&binding, &source).expect("RelativeSource");
    uno_binding::set_binding(target, PropertyIndex(property), &binding);
}

fn transparent_brush() -> Value {
    Value::Object(SolidColorBrush::from_string("#00000000").expect("transparent"))
}

fn setter_for(target: &Strong<DependencyObject>, property: u32, value: Value) -> Strong<DependencyObject> {
    let setter = Setter::create();
    Setter::set_target(&setter, Some(Value::Object(target.clone()))).expect("Setter.Target");
    Setter::set_property(&setter, Some(PropertyIndex(property))).expect("Setter.Property");
    Setter::set_value(&setter, value).expect("Setter.Value");
    setter
}

fn state_with_setters(name: &str, setters: &[Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let state = VisualState::create_named(name);
    for setter in setters {
        VisualState::add_setter(&state, setter).expect("state setter");
    }
    state
}

fn template_control(
    type_index: TypeIndex,
    recipe: fn(&mut TemplateContext) -> Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let control = uno_element::activate_type(type_index).expect("activate control");
    let template = ControlTemplate::create_for_target(type_index, TemplateFactory::new(recipe));
    Control::set_template(&control, Some(&template)).expect("Template");
    control
}

fn pump_settled(root: &TestRoot) {
    root.pump_at(2_000_000_000);
    root.layout().expect("layout");
    root.pump_at(3_000_000_000);
    root.layout().expect("layout");
}

// ---- SplitView ----

/// The Fluent SplitView template's structure: root Grid with the two column definitions,
/// PaneRoot and ContentRoot, PaneClipRectangle and the DisplayModeStates/OverlayVisibilityStates
/// groups (SplitView_themeresources.xaml:38-735).
fn split_view_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("SplitViewRoot", &root).expect("register root");

    let columns = Grid::column_definitions(&root);
    let column1 = ColumnDefinition::create();
    cx.register_name("ColumnDefinition1", &column1).expect("ColumnDefinition1");
    bind_to_templated_parent(&column1, PROP_COLUMNDEFINITION_WIDTH, "TemplateSettings.OpenPaneGridLength");
    ColumnDefinitionCollection::append(&columns, Value::Object(column1)).expect("ColumnDefinition1");
    let column2 = ColumnDefinition::create();
    column2
        .set_value(
            PropertyIndex(PROP_COLUMNDEFINITION_WIDTH),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        )
        .expect("ColumnDefinition2 width");
    ColumnDefinitionCollection::append(&columns, Value::Object(column2)).expect("ColumnDefinition2");

    let pane_root = Grid::create();
    cx.register_name("PaneRoot", &pane_root).expect("PaneRoot");
    pane_root.set_value(PropertyIndex(PROP_GRID_COLUMNSPAN), Value::I32(2)).expect("PaneRoot span");
    pane_root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT), Value::Enum(0)).expect("PaneRoot left");
    pane_root.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1)).expect("PaneRoot collapsed");
    bind_to_templated_parent(&pane_root, PROP_FRAMEWORKELEMENT_WIDTH, "TemplateSettings.OpenPaneLength");
    let pane_transform = CompositeTransform::create();
    cx.register_name("PaneTransform", &pane_transform).expect("PaneTransform");
    pane_root.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(pane_transform.clone())).expect("PaneTransform");
    let clip_transform = CompositeTransform::create();
    cx.register_name("PaneClipRectangleTransform", &clip_transform).expect("PaneClipRectangleTransform");
    bind_to_templated_parent(
        &clip_transform,
        PROP_COMPOSITETRANSFORM_TRANSLATEX,
        "TemplateSettings.NegativeOpenPaneLengthMinusCompactLength",
    );
    let clip = RectangleGeometry::create();
    cx.register_name("PaneClipRectangle", &clip).expect("PaneClipRectangle");
    clip.set_value(PropertyIndex(PROP_GEOMETRY_TRANSFORM), Value::Object(clip_transform.clone())).expect("clip transform");
    pane_root.set_value(PropertyIndex(PROP_UIELEMENT_CLIP), Value::Object(clip)).expect("PaneRoot clip");
    let pane_host = Border::create();
    cx.template_bind(&pane_host, PropertyIndex(PROP_BORDER_CHILD), PropertyIndex(PROP_SPLITVIEW_PANE));
    support::append_child(&pane_root, &pane_host);
    let hc_border = Rectangle::create();
    cx.register_name("HCPaneBorder", &hc_border).expect("HCPaneBorder");
    hc_border.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1)).expect("HCPaneBorder collapsed");
    support::append_child(&pane_root, &hc_border);
    support::append_child(&root, &pane_root);

    let content_root = Grid::create();
    cx.register_name("ContentRoot", &content_root).expect("ContentRoot");
    content_root.set_value(PropertyIndex(PROP_GRID_COLUMNSPAN), Value::I32(2)).expect("ContentRoot span");
    let content_transform = CompositeTransform::create();
    cx.register_name("ContentTransform", &content_transform).expect("ContentTransform");
    content_root.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(content_transform.clone())).expect("ContentTransform");
    let content_host = Border::create();
    cx.template_bind(&content_host, PropertyIndex(PROP_BORDER_CHILD), PropertyIndex(PROP_SPLITVIEW_CONTENT));
    support::append_child(&content_root, &content_host);
    let light_dismiss = Rectangle::create();
    cx.register_name("LightDismissLayer", &light_dismiss).expect("LightDismissLayer");
    light_dismiss.set_value(PropertyIndex(PROP_SHAPE_FILL), transparent_brush()).expect("Fill");
    light_dismiss.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1)).expect("LightDismissLayer collapsed");
    support::append_child(&content_root, &light_dismiss);
    support::append_child(&root, &content_root);

    let visible = || Value::Enum(0);
    let group = VisualStateGroup::create_named("DisplayModeStates");
    VisualStateGroup::add_state(&group, &VisualState::create_named("Closed")).expect("Closed");
    VisualStateGroup::add_state(
        &group,
        &state_with_setters("ClosedCompactLeft", &[
            setter_for(&pane_root, PROP_UIELEMENT_VISIBILITY, visible()),
        ]),
    )
    .expect("ClosedCompactLeft");
    VisualStateGroup::add_state(
        &group,
        &state_with_setters("ClosedCompactRight", &[
            setter_for(&pane_root, PROP_UIELEMENT_VISIBILITY, visible()),
            setter_for(&pane_root, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(2)),
            setter_for(&clip_transform, PROP_COMPOSITETRANSFORM_TRANSLATEX, Value::F64(100.0)),
        ]),
    )
    .expect("ClosedCompactRight");
    VisualStateGroup::add_state(
        &group,
        &state_with_setters("OpenOverlayLeft", &[
            setter_for(&pane_root, PROP_UIELEMENT_VISIBILITY, visible()),
            setter_for(&light_dismiss, PROP_UIELEMENT_VISIBILITY, visible()),
        ]),
    )
    .expect("OpenOverlayLeft");
    VisualStateGroup::add_state(
        &group,
        &state_with_setters("OpenOverlayRight", &[
            setter_for(&pane_root, PROP_UIELEMENT_VISIBILITY, visible()),
            setter_for(&pane_root, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(2)),
            setter_for(&light_dismiss, PROP_UIELEMENT_VISIBILITY, visible()),
        ]),
    )
    .expect("OpenOverlayRight");
    VisualStateGroup::add_state(
        &group,
        &state_with_setters("OpenInlineLeft", &[
            setter_for(&pane_root, PROP_UIELEMENT_VISIBILITY, visible()),
            setter_for(&pane_root, PROP_GRID_COLUMNSPAN, Value::I32(1)),
            setter_for(&content_root, PROP_GRID_COLUMN, Value::I32(1)),
            setter_for(&content_root, PROP_GRID_COLUMNSPAN, Value::I32(1)),
            setter_for(&pane_transform, PROP_COMPOSITETRANSFORM_TRANSLATEX, Value::F64(0.0)),
            setter_for(&content_transform, PROP_COMPOSITETRANSFORM_TRANSLATEX, Value::F64(0.0)),
            setter_for(&clip_transform, PROP_COMPOSITETRANSFORM_TRANSLATEX, Value::F64(0.0)),
        ]),
    )
    .expect("OpenInlineLeft");
    VisualStateGroup::add_state(
        &group,
        &state_with_setters("OpenInlineRight", &[
            setter_for(&pane_root, PROP_UIELEMENT_VISIBILITY, visible()),
            setter_for(&pane_root, PROP_GRID_COLUMN, Value::I32(1)),
            setter_for(&pane_root, PROP_GRID_COLUMNSPAN, Value::I32(1)),
            setter_for(&content_root, PROP_GRID_COLUMNSPAN, Value::I32(1)),
            setter_for(&pane_root, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(2)),
            setter_for(&hc_border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0)),
        ]),
    )
    .expect("OpenInlineRight");
    VisualStateGroup::add_state(
        &group,
        &state_with_setters("OpenCompactOverlayLeft", &[
            setter_for(&content_root, PROP_GRID_COLUMN, Value::I32(1)),
            setter_for(&content_root, PROP_GRID_COLUMNSPAN, Value::I32(1)),
            setter_for(&pane_root, PROP_UIELEMENT_VISIBILITY, visible()),
            setter_for(&light_dismiss, PROP_UIELEMENT_VISIBILITY, visible()),
        ]),
    )
    .expect("OpenCompactOverlayLeft");
    VisualStateGroup::add_state(
        &group,
        &state_with_setters("OpenCompactOverlayRight", &[
            setter_for(&content_root, PROP_GRID_COLUMNSPAN, Value::I32(1)),
            setter_for(&pane_root, PROP_UIELEMENT_VISIBILITY, visible()),
            setter_for(&pane_root, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(2)),
            setter_for(&light_dismiss, PROP_UIELEMENT_VISIBILITY, visible()),
        ]),
    )
    .expect("OpenCompactOverlayRight");
    for (from, to) in [
        ("Closed", "OpenInlineRight"),
        ("OpenInlineRight", "Closed"),
        ("ClosedCompactRight", "OpenInlineRight"),
        ("OpenInlineRight", "ClosedCompactRight"),
    ] {
        VisualStateGroup::add_transition(&group, &VisualTransition::create_between(Some(from), Some(to)))
            .expect("transition");
    }

    let overlay = VisualStateGroup::create_named("OverlayVisibilityStates");
    VisualStateGroup::add_state(&overlay, &VisualState::create_named("OverlayNotVisible")).expect("OverlayNotVisible");
    VisualStateGroup::add_state(&overlay, &VisualState::create_named("OverlayVisible")).expect("OverlayVisible");

    VisualStateManager::set_visual_state_groups(&root, &[group, overlay]).expect("VisualStateGroups");
    root
}

struct SplitViewFixture {
    root: TestRoot,
    split_view: Strong<DependencyObject>,
}

fn split_view_fixture(
    width: f64,
    height: f64,
    display_mode: SplitViewDisplayMode,
    placement: SplitViewPanePlacement,
) -> SplitViewFixture {
    let root = TestRoot::new(
        SizeF {
            width: width as f32,
            height: height as f32,
        },
        1.0,
    );
    let split_view = template_control(TypeIndex(TYPE_SPLITVIEW), split_view_template);
    support::set_f64(&split_view, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&split_view, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&split_view, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&split_view, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    SplitView::set_display_mode(&split_view, display_mode).expect("DisplayMode");
    SplitView::set_pane_placement(&split_view, placement).expect("PanePlacement");
    SplitView::set_open_pane_length(&split_view, 150.0).expect("OpenPaneLength");
    SplitView::set_compact_pane_length(&split_view, 50.0).expect("CompactPaneLength");
    SplitView::set_light_dismiss_overlay_mode(&split_view, 2).expect("LightDismissOverlayMode Off");
    let pane = Border::create();
    let content = Border::create();
    SplitView::set_pane(&split_view, Some(&pane)).expect("Pane");
    SplitView::set_content(&split_view, Some(&content)).expect("Content");
    root.set_content(&split_view);
    root.layout().expect("layout");
    root.pump_at(TS);
    root.layout().expect("layout");
    SplitViewFixture { root, split_view }
}

fn state_group(split_view: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    let root = Control::template_root(split_view).expect("template root");
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(name))
        .unwrap_or_else(|| panic!("missing VisualStateGroup {name}"))
}

fn current_state_name(group: &DependencyObject) -> Option<String> {
    VisualStateGroup::current_state(group).and_then(|state| VisualState::name(&state))
}

fn template_part(split_view: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    Control::get_template_child(split_view, name).unwrap_or_else(|| panic!("missing part {name}"))
}

// Given_SplitView.cs

#[test]
fn update_open_pane_length() {
    let root = TestRoot::new(SizeF { width: 300.0, height: 200.0 }, 1.0);
    let split_view = template_control(TypeIndex(TYPE_SPLITVIEW), split_view_template);
    support::set_f64(&split_view, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&split_view, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    SplitView::set_open_pane_length(&split_view, 100.0).expect("OpenPaneLength");
    SplitView::set_compact_pane_length(&split_view, 50.0).expect("CompactPaneLength");
    root.set_content(&split_view);
    root.layout().expect("layout");

    let root_grid = template_part(&split_view, "SplitViewRoot");
    let columns = Grid::column_definitions(&root_grid);
    let column = ColumnDefinitionCollection::get(&columns, 0).expect("ColumnDefinition1");
    assert_eq!(ColumnDefinition::width(&column).value, 100.0, "ColumnDefinition1 width follows OpenPaneLength");

    SplitView::set_open_pane_length(&split_view, 105.0).expect("OpenPaneLength update");
    root.layout().expect("layout");
    assert_eq!(ColumnDefinition::width(&column).value, 105.0, "ColumnDefinition1 width follows the update");
}

#[test]
fn when_pane_lengths_set_template_settings_follow() {
    let split_view = SplitView::create();
    SplitView::set_open_pane_length(&split_view, 200.0).expect("OpenPaneLength");
    SplitView::set_compact_pane_length(&split_view, 50.0).expect("CompactPaneLength");
    let settings = SplitView::template_settings(&split_view).expect("TemplateSettings");
    assert_eq!(SplitViewTemplateSettings::open_pane_length(&settings), 200.0);
    assert_eq!(SplitViewTemplateSettings::negative_open_pane_length(&settings), -200.0);
    assert_eq!(SplitViewTemplateSettings::open_pane_length_minus_compact_length(&settings), 150.0);
    assert_eq!(
        SplitViewTemplateSettings::negative_open_pane_length_minus_compact_length(&settings),
        -150.0
    );
    assert_eq!(SplitViewTemplateSettings::open_pane_grid_length(&settings).value, 200.0);
    assert_eq!(SplitViewTemplateSettings::compact_pane_grid_length(&settings).value, 50.0);
}

#[test]
fn default_template_contains_pinned_parts() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Inline, SplitViewPanePlacement::Left);
    let split_view = &fixture.split_view;
    assert!(Control::template(split_view).is_some(), "Template");
    assert_eq!(template_part(split_view, "PaneRoot").type_index(), TypeIndex(uno_meta::tables::TYPE_GRID));
    assert_eq!(template_part(split_view, "ContentRoot").type_index(), TypeIndex(uno_meta::tables::TYPE_GRID));
    assert_eq!(
        template_part(split_view, "PaneClipRectangle").type_index(),
        TypeIndex(uno_meta::tables::TYPE_RECTANGLEGEOMETRY)
    );
    assert!(state_group(split_view, "DisplayModeStates").type_index().0 != 0);
    assert!(state_group(split_view, "OverlayVisibilityStates").type_index().0 != 0);

    SplitView::set_is_pane_open(split_view, false).expect("close");
    fixture.root.layout().expect("layout");
    SplitView::set_is_pane_open(split_view, true).expect("open");
    fixture.root.layout().expect("layout");
}

#[test]
fn when_pane_open_pane_clip_rectangle_covers_pane() {
    for display_mode in [
        SplitViewDisplayMode::Inline,
        SplitViewDisplayMode::Overlay,
        SplitViewDisplayMode::CompactInline,
        SplitViewDisplayMode::CompactOverlay,
    ] {
        for placement in [SplitViewPanePlacement::Left, SplitViewPanePlacement::Right] {
            let fixture = split_view_fixture(300.0, 200.0, display_mode, placement);
            SplitView::set_is_pane_open(&fixture.split_view, true).expect("open");
            pump_settled(&fixture.root);
            let clip = SplitView::pane_clip_rect(&fixture.split_view).expect("PaneClipRectangle");
            assert_eq!(clip.width, 150.0, "{display_mode:?} {placement:?} clip width");
            assert_eq!(clip.height, 200.0, "{display_mode:?} {placement:?} clip height");
            assert_eq!((clip.x, clip.y), (0.0, 0.0), "{display_mode:?} {placement:?} clip origin");
        }
    }
}

#[test]
fn when_pane_closed_compact_shows_compact_strip() {
    for display_mode in [SplitViewDisplayMode::CompactOverlay, SplitViewDisplayMode::CompactInline] {
        for placement in [SplitViewPanePlacement::Left, SplitViewPanePlacement::Right] {
            let fixture = split_view_fixture(300.0, 200.0, display_mode, placement);
            pump_settled(&fixture.root);
            let pane_root = template_part(&fixture.split_view, "PaneRoot");
            assert_eq!(
                pane_root.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
                Value::Enum(0),
                "{display_mode:?} {placement:?}: the compact pane strip stays visible"
            );
            let clip_transform = template_part(&fixture.split_view, "PaneClipRectangleTransform");
            let expected = match placement {
                SplitViewPanePlacement::Left => -100.0,
                SplitViewPanePlacement::Right => 100.0,
            };
            assert_eq!(
                clip_transform.get_value(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX)),
                Value::F64(expected),
                "{display_mode:?} {placement:?}: clip shifts to leave the compact strip"
            );
        }
    }
}

#[test]
fn when_pane_length_changes_while_closed_compact_compact_strip_follows() {
    for placement in [SplitViewPanePlacement::Left, SplitViewPanePlacement::Right] {
        let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::CompactOverlay, placement);
        pump_settled(&fixture.root);
        SplitView::set_compact_pane_length(&fixture.split_view, 50.0).expect("CompactPaneLength");
        SplitView::set_open_pane_length(&fixture.split_view, 150.0).expect("OpenPaneLength");
        pump_settled(&fixture.root);
        let clip_transform = template_part(&fixture.split_view, "PaneClipRectangleTransform");
        let expected = match placement {
            SplitViewPanePlacement::Left => 50.0 - 150.0,
            SplitViewPanePlacement::Right => 150.0 - 50.0,
        };
        assert_eq!(
            clip_transform.get_value(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX)),
            Value::F64(expected),
            "{placement:?}: the pane clip follows the new pane lengths"
        );
    }
}

#[test]
fn when_open_overlay_switches_to_inline_content_moves_beside_pane() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Overlay, SplitViewPanePlacement::Left);
    SplitView::set_is_pane_open(&fixture.split_view, true).expect("open");
    pump_settled(&fixture.root);
    SplitView::set_display_mode(&fixture.split_view, SplitViewDisplayMode::Inline).expect("Inline");
    pump_settled(&fixture.root);

    let content = SplitView::content(&fixture.split_view).expect("Content");
    let content_root = template_part(&fixture.split_view, "ContentRoot");
    let rect = support::arranged_rect(&content_root);
    assert!((rect.x - 150.0).abs() < 0.5, "content left {}, expected 150", rect.x);
    assert!((UIElement::render_size(&content).width - 150.0).abs() < 0.5, "content width");
}

#[test]
fn when_open_inline_switches_to_overlay_content_spans_full_width() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Inline, SplitViewPanePlacement::Left);
    SplitView::set_is_pane_open(&fixture.split_view, true).expect("open");
    pump_settled(&fixture.root);
    SplitView::set_display_mode(&fixture.split_view, SplitViewDisplayMode::Overlay).expect("Overlay");
    pump_settled(&fixture.root);

    let content = SplitView::content(&fixture.split_view).expect("Content");
    let content_root = template_part(&fixture.split_view, "ContentRoot");
    let rect = support::arranged_rect(&content_root);
    assert!(rect.x.abs() < 0.5, "content left {}, expected 0", rect.x);
    assert!((rect.width - 300.0).abs() < 0.5, "content width {}", rect.width);
    assert!((UIElement::render_size(&content).width - 300.0).abs() < 0.5, "content width");
}

#[test]
fn when_light_dismiss_overlay_mode_changes_overlay_visibility_states() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Overlay, SplitViewPanePlacement::Left);
    SplitView::set_light_dismiss_overlay_mode(&fixture.split_view, 2).expect("Off");
    pump_settled(&fixture.root);
    let group = state_group(&fixture.split_view, "OverlayVisibilityStates");
    assert_eq!(current_state_name(&group).as_deref(), Some("OverlayNotVisible"));

    SplitView::set_light_dismiss_overlay_mode(&fixture.split_view, 1).expect("On");
    pump_settled(&fixture.root);
    assert_eq!(current_state_name(&group).as_deref(), Some("OverlayVisible"));

    SplitView::set_light_dismiss_overlay_mode(&fixture.split_view, 2).expect("Off");
    pump_settled(&fixture.root);
    assert_eq!(current_state_name(&group).as_deref(), Some("OverlayNotVisible"));
}

thread_local! {
    static PANE_EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_pane_opening(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
    PANE_EVENTS.with(|events| events.borrow_mut().push("PaneOpening"));
}
extern "C" fn record_pane_opened(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
    PANE_EVENTS.with(|events| events.borrow_mut().push("PaneOpened"));
}
extern "C" fn record_pane_closing(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
    PANE_EVENTS.with(|events| events.borrow_mut().push("PaneClosing"));
}
extern "C" fn record_pane_closed(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
    PANE_EVENTS.with(|events| events.borrow_mut().push("PaneClosed"));
}

fn take_pane_events() -> Vec<&'static str> {
    PANE_EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut()))
}

#[test]
fn when_pane_toggled_events_are_raised_in_order() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Inline, SplitViewPanePlacement::Left);
    let split_view = &fixture.split_view;
    uno_element::layout_controls::split_view::add_pane_opening_handler(split_view, record_pane_opening, std::ptr::null_mut(), None);
    uno_element::layout_controls::split_view::add_pane_opened_handler(split_view, record_pane_opened, std::ptr::null_mut(), None);
    uno_element::layout_controls::split_view::add_pane_closing_handler(split_view, record_pane_closing, std::ptr::null_mut(), None);
    uno_element::layout_controls::split_view::add_pane_closed_handler(split_view, record_pane_closed, std::ptr::null_mut(), None);
    let _ = take_pane_events();

    SplitView::set_is_pane_open(split_view, true).expect("open");
    pump_settled(&fixture.root);
    assert_eq!(take_pane_events(), vec!["PaneOpening", "PaneOpened"]);

    SplitView::set_is_pane_open(split_view, false).expect("close");
    pump_settled(&fixture.root);
    assert_eq!(take_pane_events(), vec!["PaneClosing", "PaneClosed"]);

    SplitView::set_display_mode(split_view, SplitViewDisplayMode::Overlay).expect("Overlay");
    pump_settled(&fixture.root);
    assert!(take_pane_events().is_empty(), "changing the display mode of a closed pane raises no pane events");
}

#[test]
fn right_pane_inline_transitions_are_present_and_run() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Inline, SplitViewPanePlacement::Right);
    let group = state_group(&fixture.split_view, "DisplayModeStates");
    let transitions: Vec<(Option<String>, Option<String>)> = VisualStateGroup::transitions(&group)
        .into_iter()
        .map(|transition| (VisualTransition::from(&transition), VisualTransition::to(&transition)))
        .collect();
    for expected in [
        (Some("Closed".to_owned()), Some("OpenInlineRight".to_owned())),
        (Some("OpenInlineRight".to_owned()), Some("Closed".to_owned())),
        (Some("ClosedCompactRight".to_owned()), Some("OpenInlineRight".to_owned())),
        (Some("OpenInlineRight".to_owned()), Some("ClosedCompactRight".to_owned())),
    ] {
        assert!(transitions.contains(&expected), "missing transition {expected:?}");
    }

    let pane_root = template_part(&fixture.split_view, "PaneRoot");
    SplitView::set_is_pane_open(&fixture.split_view, true).expect("open");
    pump_settled(&fixture.root);
    assert_eq!(pane_root.get_value(PropertyIndex(PROP_GRID_COLUMN)), Value::I32(1));
    assert_eq!(pane_root.get_value(PropertyIndex(PROP_GRID_COLUMNSPAN)), Value::I32(1));

    SplitView::set_is_pane_open(&fixture.split_view, false).expect("close");
    pump_settled(&fixture.root);
    assert_eq!(
        pane_root.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(1),
        "inline closed pane is collapsed"
    );
}

fn pointer_release(root: &TestRoot, x: f64, y: f64) -> bool {
    let down = support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, TS);
    window_input(&root.content_root(), &down).expect("pointer down");
    let up = support::pointer_event(InputKind::PointerUp, 1, PointerDeviceKind::Mouse, x, y, TS);
    window_input(&root.content_root(), &up).expect("pointer up").handled
}

#[test]
fn when_light_dismiss_layer_clicked_pane_closes() {
    for (display_mode, placement) in [
        (SplitViewDisplayMode::Overlay, SplitViewPanePlacement::Left),
        (SplitViewDisplayMode::Overlay, SplitViewPanePlacement::Right),
        (SplitViewDisplayMode::CompactOverlay, SplitViewPanePlacement::Left),
    ] {
        let fixture = split_view_fixture(300.0, 200.0, display_mode, placement);
        SplitView::set_is_pane_open(&fixture.split_view, true).expect("open");
        pump_settled(&fixture.root);

        thread_local! {
            static CLOSING: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
            static CLOSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }
        CLOSING.with(|c| c.set(0));
        CLOSED.with(|c| c.set(0));
        extern "C" fn closing(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
            CLOSING.with(|c| c.set(c.get() + 1));
        }
        extern "C" fn closed(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
            CLOSED.with(|c| c.set(c.get() + 1));
        }
        uno_element::layout_controls::split_view::add_pane_closing_handler(
            &fixture.split_view,
            closing,
            std::ptr::null_mut(),
            None,
        );
        uno_element::layout_controls::split_view::add_pane_closed_handler(
            &fixture.split_view,
            closed,
            std::ptr::null_mut(),
            None,
        );

        let x = match placement {
            SplitViewPanePlacement::Left => 300.0 - 20.0,
            SplitViewPanePlacement::Right => 20.0,
        };
        pointer_release(&fixture.root, x, 100.0);
        pump_settled(&fixture.root);
        assert!(!SplitView::is_pane_open(&fixture.split_view), "{display_mode:?} {placement:?}: pane closes");
        assert_eq!(CLOSING.with(|c| c.get()), 1, "{display_mode:?} {placement:?}: one PaneClosing");
        assert_eq!(CLOSED.with(|c| c.get()), 1, "{display_mode:?} {placement:?}: one PaneClosed");
    }
}

#[test]
fn when_light_dismiss_closing_canceled_pane_stays_open() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Overlay, SplitViewPanePlacement::Left);
    SplitView::set_is_pane_open(&fixture.split_view, true).expect("open");
    pump_settled(&fixture.root);

    thread_local! {
        static CANCEL: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
        static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    CANCEL.with(|c| c.set(true));
    COUNT.with(|c| c.set(0));
    extern "C" fn closing(_: *mut c_void, _: &DependencyObject, args: &mut uno_props::RoutedEventArgs) {
        COUNT.with(|c| c.set(c.get() + 1));
        let cancel = CANCEL.with(std::cell::Cell::get);
        if let Some(args) = args.payload_mut::<SplitViewPaneClosingEventArgs>() {
            args.set_cancel(cancel);
        }
    }
    uno_element::layout_controls::split_view::add_pane_closing_handler(
        &fixture.split_view,
        closing,
        std::ptr::null_mut(),
        None,
    );

    pointer_release(&fixture.root, 280.0, 100.0);
    pump_settled(&fixture.root);
    assert_eq!(COUNT.with(|c| c.get()), 1, "PaneClosing raised once");
    assert!(SplitView::is_pane_open(&fixture.split_view), "a canceled light dismiss keeps the pane open");

    CANCEL.with(|c| c.set(false));
    pointer_release(&fixture.root, 280.0, 100.0);
    pump_settled(&fixture.root);
    assert!(!SplitView::is_pane_open(&fixture.split_view), "a canceled light dismiss does not block the next one");
    assert_eq!(COUNT.with(|c| c.get()), 2, "PaneClosing raised for the second attempt");
}

#[test]
fn when_inline_content_clicked_pane_stays_open() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Inline, SplitViewPanePlacement::Left);
    SplitView::set_is_pane_open(&fixture.split_view, true).expect("open");
    pump_settled(&fixture.root);
    pointer_release(&fixture.root, 280.0, 100.0);
    pump_settled(&fixture.root);
    assert!(SplitView::is_pane_open(&fixture.split_view), "an inline pane is not light-dismissed");
}

#[test]
fn split_view_light_dismiss_peer_invokes_light_dismiss() {
    let fixture = split_view_fixture(300.0, 200.0, SplitViewDisplayMode::Overlay, SplitViewPanePlacement::Left);
    SplitView::set_is_pane_open(&fixture.split_view, true).expect("open");
    pump_settled(&fixture.root);
    let layer = template_part(&fixture.split_view, "LightDismissLayer");
    let peer = SplitViewLightDismissAutomationPeer::create(&layer);
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "SplitViewLightDismiss");
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer).expect("control type"),
        0,
        "AutomationControlType.Button"
    );
    assert_eq!(AutomationPeer::get_automation_id(&peer).expect("id"), "LightDismiss");
    assert_eq!(AutomationPeer::get_name(&peer).expect("name"), "Light dismiss");
    let provider = AutomationPeer::get_pattern(&peer, 0).expect("Invoke pattern").expect("provider");
    assert!(provider.ptr_eq(&peer), "the peer itself is the Invoke provider");

    uno_element::automation::uia_pattern_provider::invoke::invoke(&peer).expect("Invoke");
    pump_settled(&fixture.root);
    assert!(!SplitView::is_pane_open(&fixture.split_view), "Invoke closes the pane");
}

// ---- Expander ----

use uno_element::layout_controls::{
    ExpandDirection, Expander, ExpanderAutomationPeer, ExpanderTemplateSettings,
};
use uno_element::scrolling::RepeatButton;
use uno_element::automation::automation_properties;
use uno_element::automation::automation_event_sink::{
    AutomationEventSinkFns, EVENT_PROPERTY_CHANGED, register_automation_event_sink,
    unregister_automation_event_sink,
};
use uno_element::{ContentPresenter, ElementCompositionPreview, RowDefinition, RowDefinitionCollection};
use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTPRESENTER_CONTENT, PROP_GRID_ROW, PROP_ROWDEFINITION_HEIGHT};

/// The Fluent Expander template's structure: a two-row Grid with the ExpanderHeader toggle
/// button (AutomationId `ExpanderToggleButton`), ExpanderContentClip and ExpanderContent, and
/// the ExpandStates/ExpandDirectionStates groups (Expander.xaml:25-120).
fn expander_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("ExpanderRoot", &root).expect("register root");
    let rows = Grid::row_definitions(&root);
    let row0 = RowDefinition::create();
    row0.set_value(
        PropertyIndex(PROP_ROWDEFINITION_HEIGHT),
        Value::Struct(StructValue::GridLength(GridLength {
            value: 1.0,
            unit: GridUnitType::Auto,
        })),
    )
    .expect("row0");
    RowDefinitionCollection::append(&rows, Value::Object(row0)).expect("row0");
    let row1 = RowDefinition::create();
    row1.set_value(
        PropertyIndex(PROP_ROWDEFINITION_HEIGHT),
        Value::Struct(StructValue::GridLength(GridLength {
            value: 1.0,
            unit: GridUnitType::Star,
        })),
    )
    .expect("row1");
    RowDefinitionCollection::append(&rows, Value::Object(row1)).expect("row1");

    let header = RepeatButton::create();
    cx.register_name("ExpanderHeader", &header).expect("ExpanderHeader");
    automation_properties::set_automation_id(&header, "ExpanderToggleButton").expect("AutomationId");
    support::set_f64(&header, PROP_FRAMEWORKELEMENT_HEIGHT, 48.0);
    support::set_enum(&header, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 3);
    support::append_child(&root, &header);

    let clip = Border::create();
    cx.register_name("ExpanderContentClip", &clip).expect("ExpanderContentClip");
    clip.set_value(PropertyIndex(PROP_GRID_ROW), Value::I32(1)).expect("Grid.Row");
    support::append_child(&root, &clip);

    let content = Border::create();
    cx.register_name("ExpanderContent", &content).expect("ExpanderContent");
    content.set_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY), Value::Enum(1)).expect("Collapsed");
    let presenter = ContentPresenter::create();
    cx.template_bind(&presenter, PropertyIndex(PROP_CONTENTPRESENTER_CONTENT), PropertyIndex(PROP_CONTENTCONTROL_CONTENT));
    content.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(presenter)).expect("content child");
    clip.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(content.clone())).expect("clip child");

    let expand_states = VisualStateGroup::create_named("ExpandStates");
    let visible = || Value::Enum(0);
    VisualStateGroup::add_state(
        &expand_states,
        &state_with_setters("ExpandUp", &[setter_for(&content, PROP_UIELEMENT_VISIBILITY, visible())]),
    )
    .expect("ExpandUp");
    VisualStateGroup::add_state(
        &expand_states,
        &state_with_setters("CollapseDown", &[setter_for(&content, PROP_UIELEMENT_VISIBILITY, Value::Enum(1))]),
    )
    .expect("CollapseDown");
    VisualStateGroup::add_state(
        &expand_states,
        &state_with_setters("ExpandDown", &[setter_for(&content, PROP_UIELEMENT_VISIBILITY, visible())]),
    )
    .expect("ExpandDown");
    VisualStateGroup::add_state(
        &expand_states,
        &state_with_setters("CollapseUp", &[setter_for(&content, PROP_UIELEMENT_VISIBILITY, Value::Enum(1))]),
    )
    .expect("CollapseUp");

    let direction_states = VisualStateGroup::create_named("ExpandDirectionStates");
    VisualStateGroup::add_state(&direction_states, &VisualState::create_named("Down")).expect("Down");
    VisualStateGroup::add_state(
        &direction_states,
        &state_with_setters("Up", &[
            setter_for(&header, PROP_GRID_ROW, Value::I32(1)),
            setter_for(&clip, PROP_GRID_ROW, Value::I32(0)),
        ]),
    )
    .expect("Up");

    VisualStateManager::set_visual_state_groups(&root, &[expand_states, direction_states]).expect("VisualStateGroups");
    root
}

fn expander_fixture() -> (TestRoot, Strong<DependencyObject>) {
    let root = TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0);
    let expander = template_control(TypeIndex(uno_meta::tables::TYPE_EXPANDER), expander_template);
    support::set_f64(&expander, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_enum(&expander, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&expander, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    Expander::set_header(&expander, Value::Str("Header".into())).expect("Header");
    let content = Border::create();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    Expander::set_content(&expander, Value::Object(content)).expect("Content");
    root.set_content(&expander);
    root.layout().expect("layout");
    root.pump_at(TS);
    root.layout().expect("layout");
    (root, expander)
}

fn expander_state(expander: &DependencyObject, group: &str) -> Option<String> {
    let root = Control::template_root(expander)?;
    let group = VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|candidate| VisualStateGroup::name(candidate).as_deref() == Some(group))?;
    current_state_name(&group)
}

#[test]
fn when_content_translated_over_header_then_clipped() {
    // Given_Expander.When_Content_Translated_Over_Header_Then_Clipped: the ExpandDown state
    // shows the content and the ExpanderContentClip border carries an inset clip that keeps a
    // translated content out of the header.
    let (_root, expander) = expander_fixture();
    Expander::set_is_expanded(&expander, true).expect("IsExpanded");
    _root.layout().expect("layout");
    _root.pump_at(2 * TS);
    _root.layout().expect("layout");

    let clip = template_part(&expander, "ExpanderContentClip");
    let content = template_part(&expander, "ExpanderContent");
    assert_eq!(
        content.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(0),
        "ExpandDown shows ExpanderContent"
    );
    let visual = ElementCompositionPreview::get_element_visual(&clip);
    assert!(visual.clip().is_some(), "ExpanderContentClip carries an inset composition clip");
    let clip_top = support::arranged_rect(&clip).y;
    assert!(clip_top > 0.0, "the clip starts below the header (top {clip_top})");

    let transform = CompositeTransform::create();
    CompositeTransform::set_translate_y(&transform, -40.0).expect("TranslateY");
    content.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(transform)).expect("RenderTransform");
    _root.layout().expect("layout");
    assert!(support::arranged_rect(&content).y < clip_top, "content translated above the clip");
}

#[test]
fn expander_expand_and_collapse_raise_events_and_states() {
    thread_local! {
        static EXPANDER_EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }
    extern "C" fn expanding(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
        EXPANDER_EVENTS.with(|events| events.borrow_mut().push("Expanding"));
    }
    extern "C" fn collapsed(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
        EXPANDER_EVENTS.with(|events| events.borrow_mut().push("Collapsed"));
    }
    let (root, expander) = expander_fixture();
    assert!(!Expander::is_expanded(&expander), "default IsExpanded is false");
    assert_eq!(expander_state(&expander, "ExpandStates").as_deref(), Some("CollapseUp"));
    uno_element::layout_controls::expander::add_expanding_handler(&expander, expanding, std::ptr::null_mut(), None);
    uno_element::layout_controls::expander::add_collapsed_handler(&expander, collapsed, std::ptr::null_mut(), None);

    Expander::set_is_expanded(&expander, true).expect("expand");
    root.layout().expect("layout");
    assert_eq!(expander_state(&expander, "ExpandStates").as_deref(), Some("ExpandDown"));
    assert_eq!(EXPANDER_EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut())), vec!["Expanding"]);

    Expander::set_is_expanded(&expander, false).expect("collapse");
    root.layout().expect("layout");
    assert_eq!(expander_state(&expander, "ExpandStates").as_deref(), Some("CollapseUp"));
    assert_eq!(EXPANDER_EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut())), vec!["Collapsed"]);
}

#[test]
fn expander_up_direction_uses_direction_states() {
    let (root, expander) = expander_fixture();
    assert_eq!(expander_state(&expander, "ExpandDirectionStates").as_deref(), Some("Down"));
    Expander::set_expand_direction(&expander, ExpandDirection::Up).expect("Up");
    root.layout().expect("layout");
    assert_eq!(expander_state(&expander, "ExpandDirectionStates").as_deref(), Some("Up"));
    Expander::set_is_expanded(&expander, true).expect("expand");
    root.layout().expect("layout");
    assert_eq!(expander_state(&expander, "ExpandStates").as_deref(), Some("ExpandUp"));
    Expander::set_is_expanded(&expander, false).expect("collapse");
    root.layout().expect("layout");
    assert_eq!(expander_state(&expander, "ExpandStates").as_deref(), Some("CollapseDown"));
}

#[test]
fn expander_template_settings_follow_content_height() {
    let (root, expander) = expander_fixture();
    Expander::set_is_expanded(&expander, true).expect("expand");
    root.layout().expect("layout");
    let settings = Expander::template_settings(&expander).expect("TemplateSettings");
    assert_eq!(ExpanderTemplateSettings::content_height(&settings), 100.0);
    assert_eq!(ExpanderTemplateSettings::negative_content_height(&settings), -100.0);
    // TemplateSettings are read-only for app code.
    assert_eq!(
        settings.set_value(PropertyIndex(uno_meta::tables::PROP_EXPANDERTEMPLATESETTINGS_CONTENTHEIGHT), Value::F64(1.0)),
        Err(uno_props::PropertyError::ReadOnly)
    );
}

#[test]
fn expander_automation_peer_reports_expand_collapse() {
    let (root, expander) = expander_fixture();
    let peer = uno_element::automation::FrameworkElementAutomationPeer::from_element(&expander)
        .expect("ExpanderAutomationPeer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "Expander");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("control type"), 26);
    let provider = AutomationPeer::get_pattern(&peer, 6).expect("ExpandCollapse").expect("provider");
    assert!(provider.ptr_eq(&peer));
    assert_eq!(ExpanderAutomationPeer::expand_collapse_state(&peer).expect("state"), 0);

    let header = template_part(&expander, "ExpanderHeader");
    let header_peer = uno_element::automation::FrameworkElementAutomationPeer::from_element(&header)
        .expect("header peer");
    assert_eq!(AutomationPeer::get_automation_id(&header_peer).expect("id"), "ExpanderToggleButton");
    let children = AutomationPeer::get_children(&peer).expect("children");
    assert!(
        !children.iter().any(|child| AutomationPeer::get_automation_id(child).ok().as_deref() == Some("ExpanderToggleButton")),
        "the header toggle button peer is spliced out of the expander's children"
    );
    let from_point = AutomationPeer::get_peer_from_point(&peer, uno_types::Point::default()).expect("peer from point");
    assert!(from_point.is_some_and(|found| found.ptr_eq(&header_peer)), "GetPeerFromPoint returns the toggle button peer");

    uno_element::automation::uia_pattern_provider::expand_collapse::expand(&peer).expect("Expand");
    root.layout().expect("layout");
    assert!(Expander::is_expanded(&expander), "Expand sets IsExpanded");
    assert_eq!(ExpanderAutomationPeer::expand_collapse_state(&peer).expect("state"), 1);
    uno_element::automation::uia_pattern_provider::expand_collapse::collapse(&peer).expect("Collapse");
    root.layout().expect("layout");
    assert!(!Expander::is_expanded(&expander), "Collapse clears IsExpanded");
}

#[test]
fn expander_peer_raises_expand_collapse_property_changed() {
    thread_local! {
        static CHANGES: RefCell<Vec<(u8, i64, i64)>> = const { RefCell::new(Vec::new()) };
    }
    static SINK: AutomationEventSinkFns = AutomationEventSinkFns {
        listener_exists: |_ctx, event| event == EVENT_PROPERTY_CHANGED,
        on_event: |_ctx, _peer, _event| {},
        on_property_changed: |_ctx, _peer, property, old, new| {
            let old = match old { Value::Enum(v) => *v, _ => -1 };
            let new = match new { Value::Enum(v) => *v, _ => -1 };
            CHANGES.with(|changes| changes.borrow_mut().push((property, old, new)));
        },
        on_structure_changed: |_ctx, _peer, _change, _child| {},
        on_invalidate_peer: |_ctx, _peer| {},
    };
    let id = register_automation_event_sink(&SINK, 0);
    let (root, expander) = expander_fixture();
    let peer = uno_element::automation::FrameworkElementAutomationPeer::from_element(&expander).expect("peer");
    Expander::set_is_expanded(&expander, true).expect("expand");
    root.layout().expect("layout");
    unregister_automation_event_sink(id);
    let changes = CHANGES.with(|changes| changes.borrow().clone());
    assert!(
        changes.iter().any(|(property, old, new)| *property == 28 && *old == 0 && *new == 1),
        "ExpandCollapseState property change Collapsed(0)->Expanded(1): {changes:?}"
    );
    let _ = peer;
}

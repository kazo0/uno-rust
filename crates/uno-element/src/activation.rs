//! Activation by type name from the generated static tables (OBJM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/metadata/MetadataAPI.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/MetadataAPI.h
//!
//! `activate` resolves a full, case-sensitive type name through `uno_meta::type_by_name` and
//! constructs the object from a static vtable slice sorted by `TypeIndex` (binary search, no
//! per-type registration at startup, PROJECT.md binary-size rule). Types flagged abstract or
//! static, and types with no vtable in this phase, return [`ActivationError::NotActivatable`].
//! A runtime-registered dynamic type (`TypeIndex >= DYNAMIC_BASE`) with a host vtable registered
//! through [`register_foreign_vtable`] (ABI-02/04: a foreign class over the C ABI, or a Rust host
//! subclass) is created with that vtable, so its own slots run; one without walks its base chain
//! to the first static type with a vtable and creates through that vtable with its own
//! `TypeIndex`.

use std::cell::RefCell;
use std::fmt;

use uno_base::Strong;
use uno_meta::dynamic_metadata::DYNAMIC_BASE;
use uno_meta::metadata_api::{TypeIndex, bases, type_by_name, type_info};
use uno_meta::tables::{
    TYPE_APPLICATION, TYPE_CONTENTCONTROL, TYPE_CONTROL, TYPE_FLAG_ABSTRACT, TYPE_FLAG_STATIC,
    TYPE_ITEMSCONTROL, TYPE_PAGE, TYPE_PANEL, TYPE_RESOURCEDICTIONARY, TYPE_SELECTOR,
    TYPE_USERCONTROL,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush};

use crate::border::Border;
use crate::canvas::Canvas;
use crate::composite_transform::CompositeTransform;
use crate::content_control::ContentControl;
use crate::content_presenter::ContentPresenter;
use crate::control::Control;
use crate::control_template::ControlTemplate;
use crate::data_template::DataTemplate;
use crate::data_template_selector::DataTemplateSelector;
use crate::items_panel_template::ItemsPanelTemplate;
use crate::tool_tip_template_settings::ToolTipTemplateSettings;
use crate::dependency_object_collection::{DEPENDENCY_OBJECT_VTABLE, DependencyObjectCollection};
use crate::flyout::Flyout;
use crate::flyout_presenter::FlyoutPresenter;
use crate::flyout_show_options::FlyoutShowOptions;
use crate::menu_flyout::MenuFlyout;
use crate::font_family::FontFamily;
use crate::framework_element::FrameworkElement;
use crate::gradient_brush::GradientBrush;
use crate::gradient_stop::GradientStop;
use crate::gradient_stop_collection::GradientStopCollection;
use crate::grid::Grid;
use crate::group_style::GroupStyle;
use crate::image::Image;
use crate::image_brush::ImageBrush;
use crate::grid_definitions::{
    ColumnDefinition, ColumnDefinitionCollection, RowDefinition, RowDefinitionCollection,
};
use crate::inline_collection::InlineCollection;
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::items_presenter::ItemsPresenter;
use crate::line_break::LineBreak;
use crate::linear_gradient_brush::LinearGradientBrush;
use crate::matrix_transform::MatrixTransform;
use crate::panel::Panel;
use crate::radial_gradient_brush::RadialGradientBrush;
use crate::rectangle_geometry::RectangleGeometry;
use crate::relative_panel::RelativePanel;
use crate::run::Run;
use crate::scroll_content_presenter::ScrollContentPresenter;
use crate::double_collection::DoubleCollection;
use crate::ellipse_geometry::EllipseGeometry;
use crate::geometry_group::GeometryGroup;
use crate::line_geometry::LineGeometry;
use crate::path_figure::PathFigure;
use crate::path_geometry::PathGeometry;
use crate::path_segments::{
    ARC_SEGMENT_VTABLE, BEZIER_SEGMENT_VTABLE, LINE_SEGMENT_VTABLE, PATH_SEGMENT_COLLECTION_VTABLE,
    POLY_BEZIER_SEGMENT_VTABLE, POLY_LINE_SEGMENT_VTABLE, POLY_QUADRATIC_BEZIER_SEGMENT_VTABLE,
    QUADRATIC_BEZIER_SEGMENT_VTABLE,
};
use crate::point_collection::PointCollection;
use crate::shapes::{Ellipse, Line, Path, Polygon, Polyline, Rectangle};
use crate::simple_transitions::{
    BrushTransition, ContentThemeTransition, EdgeUIThemeTransition, NavigationTransitionInfo,
    PaneThemeTransition, PopupThemeTransition, ScalarTransition, Vector3Transition,
};
use crate::span::{Bold, Italic, Span, Underline};
use crate::transition::Transition;
use crate::transition_collection::TransitionCollection;
use crate::stack_panel::StackPanel;
use crate::style_selector::StyleSelector;
use crate::group_style_selector::GroupStyleSelector;
use crate::template_binding_expression::TemplateBinding;
use crate::text_block::TextBlock;
use crate::theme_animations::{
    AddDeleteThemeTransition, DragItemThemeAnimation, DragOverThemeAnimation,
    DrillInThemeAnimation, DrillOutThemeAnimation, DropTargetItemThemeAnimation,
    EntranceThemeTransition, FadeInThemeAnimation, FadeOutThemeAnimation,
    PointerDownThemeAnimation, PointerUpThemeAnimation, PopInThemeAnimation,
    PopOutThemeAnimation, RepositionThemeAnimation, RepositionThemeTransition,
    ReorderThemeTransition, SplitCloseThemeAnimation, SplitOpenThemeAnimation,
    SwipeBackThemeAnimation, SwipeHintThemeAnimation,
};
use crate::transform::{RotateTransform, ScaleTransform, SkewTransform, TranslateTransform};
use crate::transform_group::{TransformCollection, TransformGroup};
use crate::ui_element::UIElement;
use crate::user_control::UserControl;
use crate::variable_sized_wrap_grid::VariableSizedWrapGrid;
use crate::viewbox::Viewbox;
use crate::xaml_composition_brush_base::XamlCompositionBrushBase;

/// Why activation by name did not produce an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationError {
    /// No type with that name exists in the static tables or the dynamic registry.
    UnknownType,
    /// The type is abstract/static, or has no implementation vtable in this phase.
    NotActivatable,
}

impl fmt::Display for ActivationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ActivationError::UnknownType => f.write_str("unknown type"),
            ActivationError::NotActivatable => f.write_str("type is not activatable"),
        }
    }
}

impl std::error::Error for ActivationError {}

/// Every implemented class vtable, sorted by `TypeIndex` for binary search. Types with no
/// entry here are table-only and return [`ActivationError::NotActivatable`].
pub static VTABLES: &[&ClassVTable] = &[
    UIElement::class_vtable(),                  // 1
    Border::class_vtable(),                     // 2
    crate::button::Button::class_vtable(),      // 3 TYPE_BUTTON
    ContentControl::class_vtable(),             // 4
    Control::class_vtable(),                    // 5
    Grid::class_vtable(),                       // 6
    Image::class_vtable(),                      // 7
    ItemsControl::class_vtable(),               // 8
    crate::page::Page::class_vtable(),          // 9 TYPE_PAGE
    Panel::class_vtable(),                      // 10
    crate::button::ButtonBase::class_vtable(),  // 11 TYPE_BUTTONBASE
    StackPanel::class_vtable(),                 // 12
    TextBlock::class_vtable(),                  // 13
    UserControl::class_vtable(),                // 14
    &DEPENDENCY_OBJECT_VTABLE,                  // 15
    FrameworkElement::class_vtable(),           // 16
    Rectangle::class_vtable(),                  // 19
    crate::adaptive_trigger::AdaptiveTrigger::class_vtable(), // 31
    BrushTransition::class_vtable(),            // 200
    Canvas::class_vtable(),                     // 227
    ColumnDefinition::class_vtable(),           // 234
    ColumnDefinitionCollection::class_vtable(), // 235
    ContentPresenter::class_vtable(),           // 259
    ControlTemplate::class_vtable(),            // 262
    DataTemplateSelector::class_vtable(),       // 263
    Flyout::class_vtable(),                     // 275 TYPE_FLYOUT
    FlyoutPresenter::class_vtable(),            // 276 TYPE_FLYOUTPRESENTER
    GroupStyle::class_vtable(),                 // 286
    GroupStyleSelector::class_vtable(),         // 287
    ItemCollection::class_vtable(),             // 319
    ItemsPanelTemplate::class_vtable(),         // 321
    ItemsPresenter::class_vtable(),             // 322
    MenuFlyout::class_vtable(),                 // 343 TYPE_MENUFLYOUT
    crate::menu_flyout_item::MenuFlyoutItem::class_vtable(), // 344 TYPE_MENUFLYOUTITEM
    crate::menu_flyout_item::MenuFlyoutItemBase::class_vtable(), // 345 TYPE_MENUFLYOUTITEMBASE
    crate::menu_flyout_presenter::MenuFlyoutPresenter::class_vtable(), // 346 TYPE_MENUFLYOUTPRESENTER
    crate::menu_flyout_separator::MenuFlyoutSeparator::class_vtable(), // 347 TYPE_MENUFLYOUTSEPARATOR
    crate::menu_flyout_sub_item::MenuFlyoutSubItem::class_vtable(), // 348 TYPE_MENUFLYOUTSUBITEM
    FlyoutShowOptions::class_vtable(),          // 375 TYPE_FLYOUTSHOWOPTIONS
    crate::menu_flyout_item::MenuFlyoutItemTemplateSettings::class_vtable(), // 388 TYPE_MENUFLYOUTITEMTEMPLATESETTINGS
    &crate::menu_flyout_presenter::MENU_FLYOUT_PRESENTER_TEMPLATE_SETTINGS_VTABLE, // 389 TYPE_MENUFLYOUTPRESENTERTEMPLATESETTINGS
    crate::popup::Popup::class_vtable(),        // 392
    crate::selector::Selector::class_vtable(),  // 401 TYPE_SELECTOR
    ToolTipTemplateSettings::class_vtable(),    // 411
    RelativePanel::class_vtable(),              // 414
    RowDefinition::class_vtable(),              // 422
    RowDefinitionCollection::class_vtable(),    // 423
    ScrollContentPresenter::class_vtable(),     // 425
    StyleSelector::class_vtable(),              // 445
    crate::toggle_menu_flyout_item::ToggleMenuFlyoutItem::class_vtable(), // 465 TYPE_TOGGLEMENUFLYOUTITEM
    crate::tool_tip::ToolTip::class_vtable(),   // 467 TYPE_TOOLTIP
    VariableSizedWrapGrid::class_vtable(),      // 470
    Viewbox::class_vtable(),                    // 471
    DataTemplate::class_vtable(),               // 506
    DependencyObjectCollection::class_vtable(), // 509
    Bold::class_vtable(),                       // 516
    InlineCollection::class_vtable(),           // 521
    Italic::class_vtable(),                     // 523
    LineBreak::class_vtable(),                  // 524
    Run::class_vtable(),                        // 527
    Span::class_vtable(),                       // 528
    Underline::class_vtable(),                  // 535
    crate::keyboard_accelerator::KeyboardAccelerator::class_vtable(), // 618
    AddDeleteThemeTransition::class_vtable(),   // 677
    ContentThemeTransition::class_vtable(),     // 692
    DragItemThemeAnimation::class_vtable(),     // 703
    DragOverThemeAnimation::class_vtable(),     // 704
    DrillInThemeAnimation::class_vtable(),      // 705
    DrillOutThemeAnimation::class_vtable(),     // 706
    DropTargetItemThemeAnimation::class_vtable(), // 707
    EdgeUIThemeTransition::class_vtable(),      // 713
    EntranceThemeTransition::class_vtable(),    // 715
    FadeInThemeAnimation::class_vtable(),       // 717
    FadeOutThemeAnimation::class_vtable(),      // 718
    NavigationTransitionInfo::class_vtable(),   // 726
    PaneThemeTransition::class_vtable(),        // 731
    PointerDownThemeAnimation::class_vtable(),  // 736
    PointerUpThemeAnimation::class_vtable(),    // 737
    PopInThemeAnimation::class_vtable(),        // 738
    PopOutThemeAnimation::class_vtable(),       // 739
    PopupThemeTransition::class_vtable(),       // 740
    ReorderThemeTransition::class_vtable(),     // 745
    RepositionThemeAnimation::class_vtable(),   // 748
    RepositionThemeTransition::class_vtable(),  // 749
    SplitCloseThemeAnimation::class_vtable(),   // 754
    SplitOpenThemeAnimation::class_vtable(),    // 755
    SwipeBackThemeAnimation::class_vtable(),    // 757
    SwipeHintThemeAnimation::class_vtable(),    // 758
    Transition::class_vtable(),                 // 762
    TransitionCollection::class_vtable(),       // 763
    &ARC_SEGMENT_VTABLE,                        // 764
    &BEZIER_SEGMENT_VTABLE,                     // 765
    CompositeTransform::class_vtable(),         // 772
    DoubleCollection::class_vtable(),           // 774
    EllipseGeometry::class_vtable(),            // 776
    FontFamily::class_vtable(),                 // 779
    GeometryGroup::collection_class_vtable(),   // 782
    GeometryGroup::class_vtable(),              // 783
    GradientBrush::class_vtable(),              // 784
    GradientStop::class_vtable(),               // 786
    GradientStopCollection::class_vtable(),     // 787
    ImageBrush::class_vtable(),                 // 788
    uno_imaging::BitmapImage::class_vtable(),   // 791
    LineGeometry::class_vtable(),               // 805
    &LINE_SEGMENT_VTABLE,                       // 806
    LinearGradientBrush::class_vtable(),        // 807
    MatrixTransform::class_vtable(),            // 813
    PathFigure::class_vtable(),                 // 819
    PathFigure::collection_class_vtable(),      // 820
    PathGeometry::class_vtable(),               // 821
    &PATH_SEGMENT_COLLECTION_VTABLE,            // 823
    PointCollection::class_vtable(),            // 827
    &POLY_BEZIER_SEGMENT_VTABLE,                // 828
    &POLY_LINE_SEGMENT_VTABLE,                  // 829
    &POLY_QUADRATIC_BEZIER_SEGMENT_VTABLE,      // 830
    &QUADRATIC_BEZIER_SEGMENT_VTABLE,           // 832
    RectangleGeometry::class_vtable(),          // 833
    RotateTransform::class_vtable(),            // 836
    ScaleTransform::class_vtable(),             // 837
    SkewTransform::class_vtable(),              // 839
    SolidColorBrush::class_vtable(),            // 840
    TransformCollection::class_vtable(),        // 848
    TransformGroup::class_vtable(),             // 849
    TranslateTransform::class_vtable(),         // 850
    XamlCompositionBrushBase::class_vtable(),   // 852
    ScalarTransition::class_vtable(),           // 879
    Ellipse::class_vtable(),                    // 881
    Line::class_vtable(),                       // 882
    Path::class_vtable(),                       // 883
    Polygon::class_vtable(),                    // 884
    Polyline::class_vtable(),                   // 885
    crate::state_trigger::StateTrigger::class_vtable(), // 889
    Vector3Transition::class_vtable(),          // 906
    crate::visual_state::VisualState::class_vtable(), // 910
    crate::visual_state_group::VisualStateGroup::class_vtable(), // 912
    crate::visual_state_manager::VisualStateManager::class_vtable(), // 913
    crate::visual_transition::VisualTransition::class_vtable(), // 914
    crate::window::Window::class_vtable(),      // 915
    RadialGradientBrush::class_vtable(),        // 974
    TemplateBinding::class_vtable(),            // 977
    crate::element_stub::ElementStub::class_vtable(), // 990 TYPE_ELEMENTSTUB
    crate::radio_menu_flyout_item::RadioMenuFlyoutItem::class_vtable(), // 1105 TYPE_RADIOMENUFLYOUTITEM
    crate::acrylic_brush::AcrylicBrush::class_vtable(), // 1121 TYPE_ACRYLICBRUSH
];

fn search_vtables(
    tables: &'static [&'static ClassVTable],
    type_index: TypeIndex,
) -> Option<&'static ClassVTable> {
    tables
        .binary_search_by_key(&type_index, |vtable| vtable.type_index)
        .ok()
        .map(|index| tables[index])
}

thread_local! {
    /// Host class vtables registered at run time ([`register_foreign_vtable`]), append-only:
    /// a later registration for the same type wins. Foreign classes are process-lifetime.
    static FOREIGN_VTABLES: RefCell<Vec<&'static ClassVTable>> = const { RefCell::new(Vec::new()) };
}

/// Registers a host class vtable for a runtime-registered type (ABI-02, ABI-04): `vtable.type_index`
/// is the dynamic type and `vtable.base` its base class's vtable. Activation of that type then
/// creates the object with `vtable`, so the host's slots (measure, arrange, OnApplyTemplate,
/// OnLaunched, ProvideValue, ...) run. A later registration for the same type replaces the
/// earlier one for objects created afterwards.
pub fn register_foreign_vtable(vtable: &'static ClassVTable) {
    FOREIGN_VTABLES.with(|list| list.borrow_mut().push(vtable));
}

fn find_foreign_vtable(type_index: TypeIndex) -> Option<&'static ClassVTable> {
    FOREIGN_VTABLES.with(|list| {
        list.borrow()
            .iter()
            .rev()
            .find(|vtable| vtable.type_index == type_index)
            .copied()
    })
}

/// The class vtable for `type_index`: a static one, or a host vtable registered with
/// [`register_foreign_vtable`].
pub fn find_vtable(type_index: TypeIndex) -> Option<&'static ClassVTable> {
    search_vtables(VTABLES, type_index)
        .or_else(|| search_vtables(crate::automation::vtables(), type_index))
        .or_else(|| search_vtables(crate::scrolling::vtables(), type_index))
        .or_else(|| search_vtables(crate::virtualization::vtables(), type_index))
        .or_else(|| search_vtables(crate::repeater::vtables(), type_index))
        .or_else(|| search_vtables(crate::navigation::vtables(), type_index))
        .or_else(|| search_vtables(crate::icons::vtables(), type_index))
        .or_else(|| search_vtables(crate::documents::vtables(), type_index))
        .or_else(|| search_vtables(crate::range::vtables(), type_index))
        .or_else(|| search_vtables(crate::buttons::vtables(), type_index))
        .or_else(|| search_vtables(crate::text_editing::vtables(), type_index))
        .or_else(|| search_vtables(crate::selectors::vtables(), type_index))
        .or_else(|| search_vtables(crate::dropdowns::vtables(), type_index))
        .or_else(|| search_vtables(crate::dialogs::vtables(), type_index))
        .or_else(|| search_vtables(crate::commands::vtables(), type_index))
        .or_else(|| search_vtables(crate::layout_controls::vtables(), type_index))
        .or_else(|| search_vtables(crate::tabs::vtables(), type_index))
        .or_else(|| search_vtables(crate::corner_radius_filter_converter::vtables(), type_index))
        .or_else(|| search_vtables(uno_styling::vtables(), type_index))
        .or_else(|| search_vtables(uno_anim::vtables(), type_index))
        .or_else(|| search_vtables(uno_binding::vtables(), type_index))
        .or_else(|| find_foreign_vtable(type_index))
}

fn create_with(type_index: TypeIndex, vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    match vtable.create {
        Some(create) => create(type_index),
        None => DependencyObject::with_type(type_index, vtable),
    }
}

/// Creates an instance of a host class whose vtable is `vtable`. A static class's `create` hook
/// allocates with its own vtable, so the object is allocated here by the shape of the nearest
/// static base: a base without a `create` hook is a plain `DependencyObject`; the ABI-02 bases
/// (and `Application`, `ResourceDictionary`) have a `_with(type, vtable)` allocator. Any other base needs class data
/// this function cannot supply and is not activatable.
fn create_foreign(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Result<Strong<DependencyObject>, ActivationError> {
    // An exact host factory (e.g. a compiled x:Class ResourceDictionary)
    // allocates its own subclass and runs InitializeComponent. Never inherit
    // that factory into a different dynamic type.
    if vtable.type_index == type_index && let Some(create) = vtable.create {
        return Ok(create(type_index));
    }
    let base = std::iter::successors(Some(vtable), |class| class.base)
        .find(|class| class.type_index.0 < DYNAMIC_BASE);
    let Some(base) = base.filter(|base| base.create.is_some()) else {
        return Ok(DependencyObject::with_type(type_index, vtable));
    };
    let object = match base.type_index.0 {
        TYPE_CONTROL | TYPE_CONTENTCONTROL => crate::control::create_control_with(type_index, vtable),
        TYPE_USERCONTROL | TYPE_PAGE => crate::page::create_page_with(type_index, vtable),
        TYPE_PANEL => crate::panel::create_panel_object(type_index, vtable),
        TYPE_ITEMSCONTROL | TYPE_SELECTOR => ItemsControl::create_derived(type_index, vtable),
        TYPE_APPLICATION => uno_styling::application::Application::create_subclass(vtable),
        TYPE_RESOURCEDICTIONARY => uno_styling::ResourceDictionary::create_subclass(vtable),
        _ => return Err(ActivationError::NotActivatable),
    };
    Ok(object)
}

/// Creates an object for a resolved type index (OBJM-01). Never panics.
pub fn activate_type(type_index: TypeIndex) -> Result<Strong<DependencyObject>, ActivationError> {
    let info = type_info(type_index).ok_or(ActivationError::UnknownType)?;
    if info.flags() & (TYPE_FLAG_ABSTRACT | TYPE_FLAG_STATIC) != 0 {
        return Err(ActivationError::NotActivatable);
    }
    if type_index.0 >= DYNAMIC_BASE {
        // A host class registered its own vtable: create with it.
        if let Some(vtable) = find_foreign_vtable(type_index) {
            return create_foreign(type_index, vtable);
        }
        // A dynamic type has no vtable of its own: walk bases to the first static type with
        // one and create with the dynamic type's own TypeIndex.
        for base in bases(type_index) {
            if let Some(vtable) = find_vtable(base) {
                if base.0 >= DYNAMIC_BASE {
                    // The nearest vtable is a host class's: allocate by its static base's shape.
                    return create_foreign(type_index, vtable);
                }
                return Ok(create_with(type_index, vtable));
            }
        }
        return Err(ActivationError::NotActivatable);
    }
    match find_vtable(type_index) {
        Some(vtable) => Ok(create_with(type_index, vtable)),
        None => Err(ActivationError::NotActivatable),
    }
}

/// Creates an object by its full API-model type name (exact, case-sensitive).
pub fn activate(name: &str) -> Result<Strong<DependencyObject>, ActivationError> {
    let type_index = type_by_name(name).ok_or(ActivationError::UnknownType)?;
    activate_type(type_index)
}

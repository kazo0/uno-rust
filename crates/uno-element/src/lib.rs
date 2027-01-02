//! Elements and trees (TREE-01/02/03, OBJM-07): observable collections, UIElement..UserControl,
//! logical/visual trees, enter/leave, deferred Loaded, name scopes, routed events, activation.
//!
//! Filled by plans 02-11, 02-12, 02-13, 02-15 and 02-16. Plan 02-11 lands the observable
//! collections: the non-generic `ObservableVector` over `Value`, `DependencyObjectCollection`
//! and `ItemCollection`. Plan 02-12 lands the Phase 2 element object model (UIElement,
//! FrameworkElement, Panel, Canvas, Control, ContentControl, UserControl, TextBlock), the
//! `UIElementCollection` with parent management, `VisualTreeHelper` and activation by name.
//! Plan 02-13 lands the event manager: routed events, the live tree (Enter/Leave), the
//! deferred Loaded/Unloaded raised from the dispatcher, and `ContentRoot`. Plan 02-16 lands
//! the namescope module and `FrameworkElement::find_name`.

#![forbid(unsafe_code)]

pub mod acrylic_brush;
pub mod access_key_manager;
pub mod access_keys;
pub mod activation;
pub mod adaptive_trigger;
pub mod automation;
pub mod border;
pub mod brush_paint;
pub mod buttons;
pub mod canvas;
pub mod commands;
pub mod composite_transform;
pub mod composition_target;
mod context_menu_processor;
pub mod content_root;
pub mod content_control;
pub mod content_presenter;
pub mod control;
pub mod control_template;
pub mod corner_radius_filter_converter;
pub mod data_template;
pub mod data_template_selector;
pub mod dependency_object_collection;
pub mod dialogs;
pub mod direct_manipulation;
pub mod documents;
pub mod double_collection;
pub mod dropdowns;
pub mod dynamic_transition_storyboard_generator;
pub mod element_composition_preview;
pub mod ellipse_geometry;
pub mod event_manager;
pub mod focus_async_operation;
pub mod focus_events;
pub mod focus_manager;
pub mod focus_rect;
pub mod focus_properties;
pub mod flyout;
pub mod flyout_base;
pub mod flyout_base_placement;
pub mod flyout_presenter;
pub mod flyout_presenter_automation_peer;
pub mod flyout_show_options;
pub mod font_family;
pub mod framework_element;
pub mod framework_template;
pub mod geometry;
pub mod geometry_group;
pub mod gesture_events;
pub(crate) mod gesture_input;
pub mod gradient_brush;
pub mod gradient_stop;
pub mod gradient_stop_collection;
pub mod grid;
pub mod group_style;
pub mod group_style_selector;
pub mod hit_test;
pub mod host_driver;
pub mod icons;
pub mod image;
pub mod image_brush;
pub mod grid_definitions;
pub mod inline;
pub mod inline_collection;
pub mod item_collection;
pub mod items_control;
pub mod items_panel_template;
pub mod items_presenter;
pub mod layout_controls;
pub mod line_break;
pub mod line_geometry;
pub mod linear_gradient_brush;
pub mod layout_manager;
pub mod layout_storage;
pub mod layout_transition;
pub mod live_tree;
pub mod matrix_transform;
pub mod menu_flyout;
pub mod menu_flyout_item;
pub mod menu_flyout_item_automation_peer;
pub mod menu_flyout_presenter;
pub mod menu_flyout_presenter_automation_peer;
pub mod menu_flyout_separator;
pub mod menu_flyout_sub_item;
pub mod menu_flyout_sub_item_automation_peer;
pub mod namescope;
pub mod navigation;
pub mod observable_vector;
pub mod page;
pub mod panel;
pub mod path_figure;
pub mod path_geometry;
pub mod path_segments;
pub mod point_collection;
pub mod popup;
pub mod popup_root;
pub mod radial_gradient_brush;
pub mod radio_menu_flyout_item;
pub mod radio_menu_flyout_item_automation_peer;
pub mod range;
pub mod rectangle_geometry;
pub mod relative_panel;
pub mod render_target_bitmap;
pub mod repeater;
pub mod routed_event;
pub mod routed_event_args;
pub mod rp_graph;
pub mod rp_node;
pub mod run;
#[cfg(feature = "sample-edit")]
pub mod sample_edit;
pub mod scroll_content_presenter;
pub mod scrolling;
pub mod selector;
pub mod selectors;
pub mod shapes;
pub mod simple_transitions;
pub mod span;
pub mod stack_panel;
pub mod style_selector;
#[cfg(debug_assertions)]
mod sync_check;
pub mod state_trigger;
pub mod state_trigger_base;
pub mod tabs;
pub mod template_binding_expression;
pub mod text_block;
pub mod text_editing;
mod theme_animation_base;
pub mod theme_animations;
pub mod theme_generator;
pub mod theme_layer;
pub mod toggle_menu_flyout_item;
pub mod toggle_menu_flyout_item_automation_peer;
pub mod tool_tip;
pub mod tool_tip_service;
pub mod tool_tip_template_settings;
pub mod transform;
pub mod transition;
pub mod transition_collection;
pub mod transform_group;
pub mod transition_target;
pub mod ui_element;
pub mod ui_element_collection;
pub mod user_control;
pub mod variable_sized_wrap_grid;
pub mod variable_sized_wrap_grid_occupancy_map;
pub mod viewbox;
pub mod virtualization;
pub mod visual_state;
pub mod visual_state_group;
pub mod visual_state_manager;
pub mod visual_transition;
pub mod visual_tree_helper;
pub mod window;
pub mod wrap_grid;
pub mod xaml_composition_brush_base;
pub mod xaml_root;
pub mod xy_focus;

pub use access_keys::{
    AccessKeyDisplayDismissedEventArgs, AccessKeyDisplayRequestedEventArgs, AccessKeyInvokedEventArgs,
};
pub use activation::{
    ActivationError, VTABLES, activate, activate_type, find_vtable, register_foreign_vtable,
};
pub use border::Border;
pub use brush_paint::{
    ImagePaint, Paint, owner_link_count, paint_for, register_brush_owner, unregister_brush_owner,
};
pub use canvas::Canvas;
pub use composite_transform::CompositeTransform;
pub use composition_target::{FrameStatus, frame, frame_status, layout_is_clean, prepare_frame};
pub use content_root::ContentRoot;
pub use window::Window;
pub use content_control::{ContentControl, ContentControlOverrides, OnContentPropertyChangedFn};
pub use content_presenter::ContentPresenter;
pub use control::{Control, ControlOverrides, OnRightTappedUnhandledFn};
pub use control_template::ControlTemplate;
pub use corner_radius_filter_converter::{CornerRadiusFilterConverter, CornerRadiusFilterKind};
pub use data_template::DataTemplate;
pub use data_template_selector::{DataTemplateSelector, DataTemplateSelectorOverrides};
pub use double_collection::DoubleCollection;
pub use ellipse_geometry::EllipseGeometry;
pub use geometry::{Geometry, GeometryCollections, tight_bounds};
pub use geometry_group::GeometryGroup;
pub use line_geometry::LineGeometry;
pub use path_figure::PathFigure;
pub use path_geometry::PathGeometry;
pub use path_segments::PathSegments;
pub use point_collection::PointCollection;
pub use gradient_brush::GradientBrush;
pub use gradient_stop::GradientStop;
pub use gradient_stop_collection::GradientStopCollection;
pub use linear_gradient_brush::LinearGradientBrush;
pub use radial_gradient_brush::RadialGradientBrush;
pub use xaml_composition_brush_base::XamlCompositionBrushBase;
pub use acrylic_brush::AcrylicBrush;
pub use matrix_transform::MatrixTransform;
pub use rectangle_geometry::RectangleGeometry;
pub use transform_group::{TransformCollection, TransformGroup};
pub use dependency_object_collection::DependencyObjectCollection;
pub use element_composition_preview::ElementCompositionPreview;
pub use event_manager::{raise_direct_event, raise_routed_event, raise_tunneling_event};
pub use focus_async_operation::{AsyncStatus, FocusAsyncCompletedFn, FocusAsyncOperation};
pub use focus_events::{
    FocusInputDeviceKind, FocusManagerGotFocusEventArgs, FocusManagerLostFocusEventArgs,
    FocusMovementResult, FocusNavigationDirection, FocusState, GettingFocusEventArgs,
    LosingFocusEventArgs,
};
pub use focus_manager::{
    FindNextElementOptions, FocusManager, FocusManagerHandlerFn,
    FocusMovement, NoFocusCandidateFoundEventArgs, focus_state_of, last_search_visit_count,
};
pub use focus_rect::{
    FOCUS_VISUAL_DEFAULT_PRIMARY_COLOR, FOCUS_VISUAL_DEFAULT_SECONDARY_COLOR, FocusRectOptions,
    default_options, options_for, should_show, update_overlay,
};
pub use focus_properties::{
    are_all_ancestors_visible, can_have_focusable_children, first_focusable_element,
    has_focusable_child, is_focusable, is_potential_tab_stop, is_visible, last_focusable_element,
    tab_navigation,
};
pub use flyout::Flyout;
pub use flyout_base::{FlyoutBase, FlyoutBaseClosingEventArgs};
pub use flyout_presenter::FlyoutPresenter;
pub use flyout_presenter_automation_peer::FlyoutPresenterAutomationPeer;
pub use flyout_show_options::FlyoutShowOptions;
pub use font_family::FontFamily;
pub use menu_flyout::MenuFlyout;
pub use menu_flyout_item::{MenuFlyoutItem, MenuFlyoutItemBase};
pub use menu_flyout_item_automation_peer::MenuFlyoutItemAutomationPeer;
pub use menu_flyout_presenter::MenuFlyoutPresenter;
pub use menu_flyout_presenter_automation_peer::MenuFlyoutPresenterAutomationPeer;
pub use menu_flyout_separator::MenuFlyoutSeparator;
pub use menu_flyout_sub_item::MenuFlyoutSubItem;
pub use menu_flyout_sub_item_automation_peer::MenuFlyoutSubItemAutomationPeer;
pub use radio_menu_flyout_item::RadioMenuFlyoutItem;
pub use radio_menu_flyout_item_automation_peer::RadioMenuFlyoutItemAutomationPeer;
pub use toggle_menu_flyout_item::ToggleMenuFlyoutItem;
pub use toggle_menu_flyout_item_automation_peer::ToggleMenuFlyoutItemAutomationPeer;
pub use framework_element::FrameworkElement;
pub use framework_template::{FrameworkTemplate, TemplateContext, TemplateFactory};
pub use adaptive_trigger::AdaptiveTrigger;
pub use state_trigger::StateTrigger;
pub use state_trigger_base::StateTriggerBase;
pub use uno_anim::Storyboard;
pub use uno_appmodel::DisplayInformation;
pub use visual_state::VisualState;
pub use visual_state_group::{VisualStateChangedEventArgs, VisualStateGroup};
pub use visual_state_manager::VisualStateManager;
pub use visual_transition::VisualTransition;
pub use grid::Grid;
pub use group_style::GroupStyle;
pub use group_style_selector::{GroupStyleSelector, GroupStyleSelectorOverrides};
pub use hit_test::{hit_test_point, hit_test_rect, top_most_element_at};
pub use image::Image;
pub use image_brush::ImageBrush;
pub use icons::{
    AnimatedIcon, BitmapIcon, BitmapIconSource, FontIcon, FontIconSource, IconElement, IconSource,
    IconSourceElement, ImageIcon, ImageIconSource, PathIcon, PathIconSource, SymbolIcon,
    SymbolIconSource,
};
pub use grid_definitions::{
    ColumnDefinition, ColumnDefinitionCollection, RowDefinition, RowDefinitionCollection,
};
pub use inline::{Inline, TextElement};
pub use inline_collection::InlineCollection;
pub use documents::inline_ui_container::InlineUIContainer;
pub use documents::text_highlighter::{TextHighlighter, TextRange};
pub use documents::text_highlighter_collection::TextHighlighterCollection;
pub use item_collection::ItemCollection;
pub use items_control::{ItemsControl, ItemsControlOverrides};
pub use items_panel_template::{ItemsPanelTemplate, ItemsPanelTemplateError};
pub use items_presenter::ItemsPresenter;
pub use line_break::LineBreak;
pub use run::{Run, RunSegment};
#[cfg(feature = "sample-edit")]
pub use sample_edit::SampleEdit;
pub use span::{Bold, Italic, Span, Underline};
pub use layout_manager::{
    LayoutError, MAX_LAYOUT_DEPTH, MAX_LAYOUT_ITERATIONS, WARNING_LAYOUT_ITERATIONS, size_changed_queue_len,
    take_layout_error, update_layout,
};
pub use layout_storage::LayoutStorage;
pub use layout_transition::{
    STAGGER_DELAY_MS, TRIGGER_REPARENT, TransitionKind, active_transition_count, is_transitioning,
    pending_load_count, transition_kind,
};
pub use live_tree::{LiveTreeError, LiveTreeObserverFn, is_live, set_live_tree_observer};
pub use namescope::{
    NameScopeError, NameScopeRoot, NameScopeTable, NameScopeTableEntry, NameScopeType,
    StandardNameScopeTable, TemplateNameScopeTable, TemplateNamescope, ensure_name_scope,
    register_name, remove_name_scope, scope_count, unregister_name,
};
pub use navigation::{
    Frame, FrameNavigationOptions, NavigatingCancelEventArgs, NavigationError,
    NavigationEventArgs, NavigationFailedEventArgs, NavigationMode, PageStackEntry,
    PageStackEntryTrackerCollection,
};
pub use page::{Page, PageOverrides};
pub use observable_vector::{CollectionChange, CollectionError, ObservableVector, VectorChangedFn};
pub use panel::Panel;
pub use popup::Popup;
pub use relative_panel::RelativePanel;
pub use render_target_bitmap::RenderTargetBitmap;
pub use routed_event::{EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};
pub use rp_graph::{RPGraph, RelativePanelError};
pub use rp_node::RPNode;
pub use scroll_content_presenter::ScrollContentPresenter;
pub use routed_event_args::{RoutedEventArgs, SizeChangedEventArgs};
pub use virtualization::item_container_generator::{
    GeneratorDirection, GeneratorPosition, ItemContainerGenerator, ItemsChangedEventArgs,
};
pub use virtualization::virtualizing_panel::{
    VirtualizingPanel, VirtualizingPanelOverrides,
};
pub use virtualization::items_stack_panel::ItemsStackPanel;
pub use virtualization::items_wrap_grid::ItemsWrapGrid;
pub use virtualization::oriented_virtualizing_panel::{
    CleanUpVirtualizedItemEventArgs, OrientedVirtualizingPanel, OrientedVirtualizingPanelOverrides,
};
pub use virtualization::virtualizing_stack_panel::{
    VirtualizingStackPanel, VirtualizingStackPanelOverrides,
};
pub use virtualization::modern_collection_base_panel::ModernCollectionBasePanel;
pub use shapes::{Ellipse, Line, Path, PathDataError, Polygon, Polyline, Rectangle, Shape};
pub use stack_panel::StackPanel;
pub use style_selector::{StyleSelector, StyleSelectorOverrides};
pub use template_binding_expression::TemplateBinding;
pub use text_block::TextBlock;
pub use theme_animations::{
    AddDeleteThemeTransition, DragItemThemeAnimation, DragOverThemeAnimation,
    DrillInThemeAnimation, DrillOutThemeAnimation, DropTargetItemThemeAnimation,
    EntranceThemeTransition, FadeInThemeAnimation, FadeOutThemeAnimation,
    PointerDownThemeAnimation, PointerUpThemeAnimation, PopInThemeAnimation,
    PopOutThemeAnimation, RepositionThemeAnimation, RepositionThemeTransition,
    ReorderThemeTransition, SplitCloseThemeAnimation, SplitOpenThemeAnimation,
    SwipeBackThemeAnimation, SwipeHintThemeAnimation,
};
pub use theme_generator::{
    ThemeGenerator, ThemeGeneratorHelper, TimingFunction, TransformType,
    ThemeAnimationTransform,
};
pub use tool_tip::ToolTip;
pub use tool_tip_service::{
    get_actual_tool_tip, get_placement, get_placement_target, get_tool_tip, set_placement,
    set_placement_target, set_tool_tip,
};
pub use tool_tip_template_settings::ToolTipTemplateSettings;
pub use transform::{RotateTransform, ScaleTransform, SkewTransform, Transform, TranslateTransform};
pub use transition::Transition;
pub use transition_collection::TransitionCollection;
pub use transition_target::TransitionTarget;
pub use simple_transitions::{
    BrushTransition, ContentThemeTransition, EdgeUIThemeTransition, NavigationTransitionInfo,
    PaneThemeTransition, PopupThemeTransition, ScalarTransition, Vector3Transition,
};
pub use ui_element::{OnProcessKeyboardAcceleratorsFn, UIElement, UIElementOverrides};
pub use ui_element_collection::UIElementCollection;
pub use user_control::UserControl;
pub use variable_sized_wrap_grid::VariableSizedWrapGrid;
pub use variable_sized_wrap_grid_occupancy_map::{OccupancyBlock, OccupancyMap};
pub use viewbox::Viewbox;
pub use visual_tree_helper::VisualTreeHelper;
pub use wrap_grid::compute_alignment_offsets;
pub use xaml_root::{
    XamlRoot, XamlRootChangedEventArgs, XamlRootChangedHandlerFn,
};
pub mod input_cursor;
pub mod input_manager;
pub mod keyboard;
pub mod keyboard_accelerator;
pub mod key_tip_automatic_placement_algorithm;
pub(crate) mod key_tip_manager;
pub mod keyboard_accelerator_utility;
pub(crate) mod keyboard_automation_invoker;
pub mod key_state;
pub mod text_input;
pub mod pointer;
pub mod pointer_capture;
pub mod pointer_input;
pub use input_manager::{
    InputError, InputResult, register_direct_manipulation_handler,
    unregister_direct_manipulation_handler, window_input,
};
pub use direct_manipulation::{
    DirectManipulationHandlerFns, DmCompletedArgs, DmContact, DmDeltaArgs, DmHandlerId,
    DmInertiaStartingArgs, MANIPULATION_MODE_ALL, MANIPULATION_MODE_NONE,
    MANIPULATION_MODE_ROTATE, MANIPULATION_MODE_ROTATE_INERTIA, MANIPULATION_MODE_SCALE,
    MANIPULATION_MODE_SCALE_INERTIA, MANIPULATION_MODE_SYSTEM, MANIPULATION_MODE_TRANSLATE_INERTIA,
    MANIPULATION_MODE_TRANSLATE_RAILS_X, MANIPULATION_MODE_TRANSLATE_RAILS_Y,
    MANIPULATION_MODE_TRANSLATE_X, MANIPULATION_MODE_TRANSLATE_Y, ManipulationModes,
};
pub use keyboard::{
    CharacterReceivedRoutedEventArgs, CorePhysicalKeyStatus, KeyRoutedEventArgs,
};
pub use keyboard_accelerator::{
    KeyboardAccelerator, KeyboardAcceleratorCollection, KeyboardAcceleratorInvokedEventArgs,
    ProcessKeyboardAcceleratorEventArgs,
};
pub use key_state::{KeyState, KeyboardStateTracker};
pub use text_input::{
    INPUT_SCOPE_DEFAULT, INPUT_SCOPE_NUMERIC_PASSWORD, INPUT_SCOPE_PASSWORD, TextInputClient,
    client_of, notify_caret_changed, register_client, unregister_client,
};
pub use pointer::{
    Pointer, PointerDeviceType, PointerPoint, PointerPointProperties, PointerRoutedEventArgs,
};
pub use input_cursor::{InputCursor, InputSystemCursor, InputSystemCursorShape, resolve_cursor};
pub use gesture_events::{
    ContextRequestedEventArgs, DoubleTappedRoutedEventArgs, HoldingRoutedEventArgs, HoldingState, ManipulationCompletedRoutedEventArgs,
    ManipulationDelta, ManipulationDeltaRoutedEventArgs, ManipulationInertiaStartingRoutedEventArgs,
    ManipulationStartedRoutedEventArgs, ManipulationStartingRoutedEventArgs, ManipulationVelocities,
    RightTappedRoutedEventArgs, TappedRoutedEventArgs,
};
pub mod element_stub;
pub mod button;
pub use button::{Button, ButtonBase};

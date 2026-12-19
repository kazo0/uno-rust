//! Repeater family vtables (Phase 7 plans 07-08, 07-33, 07-34, 07-31, 07-35, 07-36, 07-37,
//! 07-38, 07-39, 07-30): `ItemsRepeater`, the `Layout` family, the element-recycling machinery
//! and the item-transition family (LAYT-04, D-07, D-08, D-08a).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

use uno_props::ClassVTable;

pub mod build_tree_scheduler;
pub mod children_in_tab_focus_order_iterable;
pub mod element_factory;
pub mod element_manager;
pub mod flow_layout;
pub mod flow_layout_algorithm;
pub mod flow_layout_state;
pub mod index_path;
pub(crate) mod index_range;
pub mod inspecting_data_source;
pub(crate) mod item_template_wrapper;
pub mod item_collection_transition;
pub mod item_collection_transition_completed_event_args;
pub mod item_collection_transition_progress;
pub mod item_collection_transition_provider;
pub mod items_repeater;
pub mod items_repeater_element_clearing_event_args;
pub mod items_repeater_element_index_changed_event_args;
pub mod items_repeater_element_prepared_event_args;
pub mod items_repeater_scroll_host;
pub mod items_source_view;
pub mod layout;
pub mod layout_context;
pub mod lined_flow_layout;
pub mod lined_flow_layout_item_aspect_ratios;
pub mod lined_flow_layout_item_collection_transition_provider;
pub mod lined_flow_layout_items_info_requested_event_args;
pub(crate) mod layout_context_adapter;
pub mod non_virtualizing_layout;
pub mod non_virtualizing_layout_context;
pub mod orientation_based_measures;
pub mod phaser;
pub mod recycle_pool;
pub(crate) mod recycle_pool_factory;
pub mod recycling_element_factory;
pub mod repeater_automation_peer;
pub mod repeater_layout_context;
pub mod select_template_event_args;
pub mod selected_items;
pub mod selection_model;
pub mod selection_model_children_requested_event_args;
pub(crate) mod selection_node;
pub mod selection_model_selection_changed_event_args;
pub(crate) mod selection_tree_helper;
pub mod stack_layout;
pub mod stack_layout_state;
pub(crate) mod transition_manager;
pub mod uniform_grid_layout;
pub mod uniform_grid_layout_state;
pub(crate) mod unique_id_element_pool;
pub mod view_manager;
pub(crate) mod viewport_manager_with_platform_features;
pub mod virtual_layout_context_adapter;
pub mod virtualization_info;
pub mod virtualizing_layout;
pub mod virtualizing_layout_context;

pub use element_factory::{
    ElementFactory, ElementFactoryError, ElementFactoryOverrides, GetElementCoreFn,
    RecycleElementCoreFn,
};
pub use element_manager::ElementManager;
pub use flow_layout::{FlowLayout, FlowLayoutOverrides};
pub use flow_layout_state::{FlowLayoutState, FlowLayoutStateData};
pub use flow_layout_algorithm::{
    FlowLayoutAlgorithm, FlowLayoutAlgorithmDelegates, FlowLayoutAnchorInfo, LineAlignment,
};
pub use orientation_based_measures::{OrientationBasedMeasures, ScrollOrientation};
pub use inspecting_data_source::{InspectingDataSource, KeyIndexMapping};
pub use item_collection_transition::{
    ItemCollectionTransition, TRANSITION_OPERATION_ADD, TRANSITION_OPERATION_MOVE,
    TRANSITION_OPERATION_REMOVE, TRANSITION_TRIGGER_COLLECTION_CHANGE_ADD,
    TRANSITION_TRIGGER_COLLECTION_CHANGE_REMOVE, TRANSITION_TRIGGER_COLLECTION_CHANGE_RESET,
    TRANSITION_TRIGGER_LAYOUT_TRANSITION,
};
pub use item_collection_transition_completed_event_args::ItemCollectionTransitionCompletedEventArgs;
pub use item_collection_transition_progress::ItemCollectionTransitionProgress;
pub use item_collection_transition_provider::{
    ItemCollectionTransitionProvider, ItemCollectionTransitionProviderOverrides,
    ShouldAnimateCoreFn, StartTransitionsFn,
};
pub use items_repeater::ItemsRepeater;
pub use items_repeater_scroll_host::ItemsRepeaterScrollHost;
pub use phaser::{
    DataTemplateComponent, PHASE_NOT_SPECIFIED, PHASE_REACHED_END, get_data_template_component,
    set_data_template_component,
};
pub use items_repeater_element_clearing_event_args::ItemsRepeaterElementClearingEventArgs;
pub use items_repeater_element_index_changed_event_args::ItemsRepeaterElementIndexChangedEventArgs;
pub use items_repeater_element_prepared_event_args::ItemsRepeaterElementPreparedEventArgs;
pub use items_source_view::{
    CollectionChangedFn, ItemsSourceView, ItemsSourceViewOverrides, NotifyCollectionChangedAction,
    NotifyCollectionChangedArgs,
};
pub use layout::{Layout, LayoutOverrides};
pub use layout_context::{LayoutContext, LayoutContextOverrides};
pub use lined_flow_layout::{LinedFlowLayout, LinedFlowLayoutError};
pub use lined_flow_layout_item_aspect_ratios::{ItemAspectRatio, LinedFlowLayoutItemAspectRatios};
pub use lined_flow_layout_item_collection_transition_provider::LinedFlowLayoutItemCollectionTransitionProvider;
pub use lined_flow_layout_items_info_requested_event_args::{
    ItemsInfoError, LinedFlowLayoutItemsInfoRequestedEventArgs,
};
pub use non_virtualizing_layout::{
    NonVirtualizingLayout, NonVirtualizingLayoutOverrides,
};
pub use non_virtualizing_layout_context::{
    NonVirtualizingLayoutContext, NonVirtualizingLayoutContextOverrides,
};
pub use recycle_pool::{RecyclePool, RecyclePoolOverrides};
pub use recycling_element_factory::{
    OnSelectTemplateKeyCoreFn, RecyclingElementFactory, RecyclingElementFactoryOverrides,
};
pub use index_path::IndexPath;
pub use select_template_event_args::SelectTemplateEventArgs;
pub use selected_items::SelectedItems;
pub use selection_model::{
    PropertyChangedEventArgs, PropertyChangedFn, SelectionError, SelectionModel,
    SelectionModelEventFn,
};
pub use selection_model_children_requested_event_args::SelectionModelChildrenRequestedEventArgs;
pub use selection_model_selection_changed_event_args::SelectionModelSelectionChangedEventArgs;
pub use stack_layout::StackLayout;
pub use stack_layout_state::{StackLayoutState, StackLayoutStateData};
pub use uniform_grid_layout::UniformGridLayout;
pub use uniform_grid_layout_state::{UniformGridLayoutState, UniformGridLayoutStateData};
pub use virtualization_info::{ElementOwner, INVALID_RECT, VirtualizationInfo};
pub use virtualizing_layout::{VirtualizingLayout, VirtualizingLayoutOverrides};
pub use virtualizing_layout_context::{
    ELEMENT_REALIZATION_FORCE_CREATE, ELEMENT_REALIZATION_NONE,
    ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE, VirtualizingLayoutContext,
    VirtualizingLayoutContextOverrides,
};

/// Every class vtable owned by the repeater family, sorted by `TypeIndex` for binary search.
///
/// The internal `RepeaterLayoutContext`, `VirtualLayoutContextAdapter`, `LayoutContextAdapter`
/// and `InspectingDataSource` borrow a public base `TypeIndex` and are not registered here.
static REPEATER_VTABLES: [&ClassVTable; 34] = [
    ItemsRepeater::class_vtable(),                              // 1004
    repeater_automation_peer::class_vtable(),                   // 1005
    ElementFactory::class_vtable(),                             // 1006
    FlowLayout::class_vtable(),                                 // 1008
    FlowLayoutState::class_vtable(),                            // 1011
    IndexPath::class_vtable(),                                  // 1015
    ItemCollectionTransition::class_vtable(),                   // 1016
    ItemCollectionTransitionCompletedEventArgs::class_vtable(), // 1017
    ItemCollectionTransitionProgress::class_vtable(),           // 1019
    ItemCollectionTransitionProvider::class_vtable(),           // 1020
    ItemsRepeaterElementClearingEventArgs::class_vtable(),      // 1022
    ItemsRepeaterElementIndexChangedEventArgs::class_vtable(),  // 1023
    ItemsRepeaterElementPreparedEventArgs::class_vtable(),      // 1024
    items_repeater_scroll_host::class_vtable(),                 // 1025
    ItemsSourceView::class_vtable(),               // 1026
    Layout::class_vtable(),                        // 1027
    LayoutContext::class_vtable(),                 // 1028
    LinedFlowLayout::class_vtable(),               // 1029
    LinedFlowLayoutItemCollectionTransitionProvider::class_vtable(), // 1030
    LinedFlowLayoutItemsInfoRequestedEventArgs::class_vtable(), // 1031
    NonVirtualizingLayout::class_vtable(),         // 1034
    NonVirtualizingLayoutContext::class_vtable(),  // 1035
    RecyclePool::class_vtable(),                   // 1036
    RecyclingElementFactory::class_vtable(),       // 1037
    SelectTemplateEventArgs::class_vtable(),       // 1038
    SelectionModel::class_vtable(),                // 1039
    SelectionModelChildrenRequestedEventArgs::class_vtable(), // 1040
    SelectionModelSelectionChangedEventArgs::class_vtable(),  // 1041
    StackLayout::class_vtable(),                   // 1042
    StackLayoutState::class_vtable(),              // 1043
    UniformGridLayout::class_vtable(),             // 1044
    UniformGridLayoutState::class_vtable(),        // 1047
    VirtualizingLayout::class_vtable(),            // 1048
    VirtualizingLayoutContext::class_vtable(),     // 1049
];

/// The repeater family's class vtables, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &REPEATER_VTABLES
}

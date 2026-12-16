//! `Microsoft.UI.Xaml.Controls.RelativePanel`: a panel that positions children by constraints
//! relative to each other or the panel (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/RelativePanel.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/RelativePanel.h
//!   winui@14364e6c src/dxaml/xcp/components/relativepanel/lib/RPGraph.cpp
//!   winui@14364e6c src/dxaml/xcp/components/relativepanel/lib/RPNode.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RelativePanel/RelativePanel.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RelativePanel/RelativePanel.Properties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RelativePanel/RPGraph.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RelativePanel/RPNode.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.RelativePanel
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_RelativePanel.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/RelativePanelUnitTests.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/RelativePanelTests/Given_RelativePanel.cs
//!
//! `MeasureOverride` (`RelativePanel.cpp:18-69`) subtracts the combined border/padding thickness
//! from the available size, rebuilds the constraint graph from the children's attached
//! `RelativePanel.*` properties (`GenerateGraph`, `RelativePanel.cpp:81-108`), measures the graph
//! and returns the graph's desired size plus the border/padding. `ArrangeOverride`
//! (`RelativePanel.cpp:71-79`) arranges the graph inside the inner rect.
//!
//! A graph failure (a cycle or a constraint naming/referencing a non-child) is WinUI's
//! `AG_E_RELATIVEPANEL_*` error: the measure returns 0x0 and records a
//! [`LayoutError`](crate::LayoutError) that the layout pass reports instead of hanging (T-03-38).
//! A constraint change on a child invalidates the parent panel's measure (Uno
//! `RelativePanel.Properties.cs:536-553`), handled in the `UIElement` property-changed hook.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_RELATIVEPANEL;
use uno_props::{ClassVTable, DependencyObject};
use uno_types::{RectF, SizeF};

use crate::border::{helper_get_combined_thickness, helper_get_inner_rect};
use crate::layout_manager::{LayoutError, record_layout_error};
use crate::live_tree::children_of;
use crate::panel::{
    PANEL_VTABLE, create_panel_object, drain_panel_class_data, panel_default_value,
    panel_extra_mut, panel_for_each_child, set_panel_extra,
};
use crate::rp_graph::{RPGraph, RelativePanelError};
use crate::rp_node::RPNode;

/// `CRelativePanel`'s non-Children state: the constraint graph from the last measure.
#[derive(Default)]
struct RelativePanelData {
    graph: RPGraph,
}

pub(crate) static RELATIVE_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RELATIVEPANEL),
    base: Some(&PANEL_VTABLE),
    create: Some(create_relative_panel),
    // RelativePanel inherits Panel's `Children` default and class-data release explicitly.
    default_value: Some(panel_default_value),
    drain_class_data: Some(relative_panel_drain_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(relative_panel_measure),
    arrange_override: Some(relative_panel_arrange),
    ..ClassVTable::EMPTY
};

fn create_relative_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_panel_object(type_index, &RELATIVE_PANEL_VTABLE);
    set_panel_extra(&object, RelativePanelData::default());
    object
}

/// Moves the graph's element references into the release worklist before Panel's own drain
/// takes the `Children` collection.
fn relative_panel_drain_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let graph = panel_extra_mut::<RelativePanelData, _>(object, |data| {
        std::mem::take(&mut data.graph)
    });
    if let Some(graph) = graph {
        for node in graph.nodes() {
            let element = node.element().clone();
            if !out.iter().any(|existing| existing.ptr_eq(&element)) {
                out.push(element);
            }
        }
    }
    drain_panel_class_data(object, out);
}

fn store_graph(element: &DependencyObject, graph: RPGraph) {
    panel_extra_mut::<RelativePanelData, _>(element, |data| {
        data.graph = graph;
    });
}

/// `CRelativePanel::GenerateGraph` (`RelativePanel.cpp:81-108`): one node per child, then
/// resolve the attached constraints.
fn generate_graph(
    panel: &DependencyObject,
    graph: &mut RPGraph,
) -> Result<(), RelativePanelError> {
    graph.clear();
    for child in children_of(panel) {
        graph.add_node(RPNode::new(child));
    }
    if !graph.nodes().is_empty() {
        graph.resolve_constraints(panel)?;
    }
    Ok(())
}

fn record_error(error: RelativePanelError) {
    let layout_error = match error {
        RelativePanelError::CircularDependency => LayoutError::RelativePanelCircularDependency,
        RelativePanelError::NameNotFound(_) => LayoutError::RelativePanelNameNotFound,
        RelativePanelError::ReferenceNotFound => LayoutError::RelativePanelReferenceNotFound,
    };
    record_layout_error(layout_error);
}

/// `CRelativePanel::MeasureOverride` (`RelativePanel.cpp:18-69`).
fn relative_panel_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let border_size = helper_get_combined_thickness(element);
    let available_size_for_children = SizeF {
        width: available.width - border_size.width,
        height: available.height - border_size.height,
    };

    let mut graph = RPGraph::new();
    let outcome = generate_graph(element, &mut graph)
        .and_then(|()| graph.measure_nodes(available_size_for_children))
        .map(|()| graph.calculate_desired_size());

    let desired = match outcome {
        Ok(desired_size_of_children) => SizeF {
            width: desired_size_of_children.width + border_size.width,
            height: desired_size_of_children.height + border_size.height,
        },
        Err(error) => {
            record_error(error);
            SizeF::default()
        }
    };

    store_graph(element, graph);
    desired
}

/// `CRelativePanel::ArrangeOverride` (`RelativePanel.cpp:71-79`).
fn relative_panel_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let mut graph = panel_extra_mut::<RelativePanelData, _>(element, |data| {
        std::mem::take(&mut data.graph)
    })
    .unwrap_or_default();

    if !graph.has_error() {
        let child_rect = helper_get_inner_rect(
            element,
            SizeF {
                width: final_size.width,
                height: final_size.height,
            },
        );
        graph.arrange_nodes(child_rect);
    }

    store_graph(element, graph);
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.RelativePanel`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct RelativePanel;

impl RelativePanel {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RELATIVE_PANEL_VTABLE
    }

    /// Creates an empty RelativePanel.
    pub fn create() -> Strong<DependencyObject> {
        create_relative_panel(TypeIndex(TYPE_RELATIVEPANEL))
    }
}

//! `Microsoft.UI.Xaml.Controls.RelativePanel` constraint graph (RPGraph).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/relativepanel/lib/RPGraph.cpp
//!   winui@14364e6c src/dxaml/xcp/components/relativepanel/inc/RPGraph.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RelativePanel/RPGraph.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RelativePanel/RPGraph.h.mux.cs
//!
//! The graph builds one [`RPNode`] per child from the attached `RelativePanel.*` constraints,
//! measures and pseudo-arranges the nodes in dependency order (`MeasureNode`, `RPGraph.cpp:1100`),
//! computes the panel's desired size by walking the horizontal and vertical dependency chains
//! (`CalculateDesiredSize`, `RPGraph.cpp:218`), and arranges every node into its layout slot
//! (`ArrangeNodes`, `RPGraph.cpp:157`). All arithmetic is `f32` (D-01).
//!
//! T-03-38: `MeasureNode` marks a node pending while resolving its dependencies, so a circular
//! constraint chain (including a node constrained to itself) returns
//! [`RelativePanelError::CircularDependency`] instead of recursing forever. A string constraint
//! naming no child returns [`RelativePanelError::NameNotFound`] and a direct element reference
//! outside the panel returns [`RelativePanelError::ReferenceNotFound`], matching WinUI's
//! `AG_E_RELATIVEPANEL_*` errors (`RPGraph.cpp:252-325`).

use std::fmt;

use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_RELATIVEPANEL_ABOVE, PROP_RELATIVEPANEL_ALIGNBOTTOMWITH,
    PROP_RELATIVEPANEL_ALIGNBOTTOMWITHPANEL, PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITH,
    PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITHPANEL, PROP_RELATIVEPANEL_ALIGNLEFTWITH,
    PROP_RELATIVEPANEL_ALIGNLEFTWITHPANEL, PROP_RELATIVEPANEL_ALIGNRIGHTWITH,
    PROP_RELATIVEPANEL_ALIGNRIGHTWITHPANEL, PROP_RELATIVEPANEL_ALIGNTOPWITH,
    PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL, PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITH,
    PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITHPANEL, PROP_RELATIVEPANEL_BELOW,
    PROP_RELATIVEPANEL_LEFTOF, PROP_RELATIVEPANEL_RIGHTOF,
};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF};

use crate::rp_node::RPNode;
use crate::ui_element::is_ui_element;

/// A failure resolving or measuring a `RelativePanel` constraint graph.
///
/// WinUI fails the measure with `E_FAIL` and `AG_E_RELATIVEPANEL_*`
/// (`RelativePanel.cpp:42-68`); the Rust layout pass maps these to
/// [`LayoutError`](crate::layout_manager::LayoutError) variants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelativePanelError {
    /// `AG_E_RELATIVEPANEL_CIRCULAR_DEP` (`RPGraph.cpp:1107-1117`).
    CircularDependency,
    /// `AG_E_RELATIVEPANEL_NAME_NOT_FOUND` (`RPGraph.cpp:291-297`): a string constraint names
    /// no child of the panel.
    NameNotFound(String),
    /// `AG_E_RELATIVEPANEL_REF_NOT_FOUND` (`RPGraph.cpp:315-319`): a direct element reference
    /// is not a child of the panel.
    ReferenceNotFound,
}

impl fmt::Display for RelativePanelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelativePanelError::CircularDependency => {
                f.write_str("RelativePanel constraint graph has a circular dependency")
            }
            RelativePanelError::NameNotFound(name) => {
                write!(f, "RelativePanel constraint names no child `{name}`")
            }
            RelativePanelError::ReferenceNotFound => {
                f.write_str("RelativePanel constraint references an element outside the panel")
            }
        }
    }
}

impl std::error::Error for RelativePanelError {}

/// The `RelativePanel` constraint graph (`RPGraph.h:15-130`).
#[derive(Default)]
pub struct RPGraph {
    nodes: Vec<RPNode>,
    available_size_for_node_resolution: SizeF,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
    is_min_capped: bool,
    is_max_capped: bool,
    error_pending: bool,
}

impl RPGraph {
    /// Creates an empty graph (`RPGraph::RPGraph`, `RPGraph.h:18-27`).
    pub fn new() -> RPGraph {
        RPGraph::default()
    }

    /// The graph's nodes (`RPGraph::GetNodes`).
    pub fn nodes(&self) -> &[RPNode] {
        &self.nodes
    }

    /// A node by its graph index.
    pub fn node(&self, index: usize) -> &RPNode {
        &self.nodes[index]
    }

    /// A mutable node by its graph index (the Rust counterpart of WinUI's `RPNode*`).
    pub fn node_mut(&mut self, index: usize) -> &mut RPNode {
        &mut self.nodes[index]
    }

    /// Appends a node and returns its index, which is the node's handle in this graph.
    pub fn add_node(&mut self, node: RPNode) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// Drops every node (`GenerateGraph` clears the list before rebuilding it).
    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    /// Whether the last measure or constraint resolution failed.
    pub fn has_error(&self) -> bool {
        self.error_pending
    }

    fn record_error(&mut self, error: RelativePanelError) -> RelativePanelError {
        self.error_pending = true;
        error
    }

    /// `RPGraph::ResolveConstraints` (`RPGraph.cpp:14-143`): reads every child's attached
    /// `RelativePanel.*` constraint properties and links the nodes.
    pub fn resolve_constraints(
        &mut self,
        _parent: &DependencyObject,
    ) -> Result<(), RelativePanelError> {
        self.error_pending = false;
        for index in 0..self.nodes.len() {
            let element = self.nodes[index].element().clone();

            let neighbor_constraints = [
                (PROP_RELATIVEPANEL_LEFTOF, 0u8),
                (PROP_RELATIVEPANEL_ABOVE, 1),
                (PROP_RELATIVEPANEL_RIGHTOF, 2),
                (PROP_RELATIVEPANEL_BELOW, 3),
                (PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITH, 4),
                (PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITH, 5),
                (PROP_RELATIVEPANEL_ALIGNLEFTWITH, 6),
                (PROP_RELATIVEPANEL_ALIGNTOPWITH, 7),
                (PROP_RELATIVEPANEL_ALIGNRIGHTWITH, 8),
                (PROP_RELATIVEPANEL_ALIGNBOTTOMWITH, 9),
            ];
            for (property, slot) in neighbor_constraints {
                let value = element.get_value(PropertyIndex(property));
                if !value_is_null_or_unset(&value) {
                    let neighbor = match self.node_by_value(&value) {
                        Ok(neighbor) => neighbor,
                        Err(error) => return Err(self.record_error(error)),
                    };
                    let node = &mut self.nodes[index];
                    match slot {
                        0 => node.set_left_of_constraint(neighbor),
                        1 => node.set_above_constraint(neighbor),
                        2 => node.set_right_of_constraint(neighbor),
                        3 => node.set_below_constraint(neighbor),
                        4 => node.set_align_horizontal_center_with_constraint(neighbor),
                        5 => node.set_align_vertical_center_with_constraint(neighbor),
                        6 => node.set_align_left_with_constraint(neighbor),
                        7 => node.set_align_top_with_constraint(neighbor),
                        8 => node.set_align_right_with_constraint(neighbor),
                        _ => node.set_align_bottom_with_constraint(neighbor),
                    }
                }
            }

            let panel_constraints = [
                (PROP_RELATIVEPANEL_ALIGNLEFTWITHPANEL, 0u8),
                (PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL, 1),
                (PROP_RELATIVEPANEL_ALIGNRIGHTWITHPANEL, 2),
                (PROP_RELATIVEPANEL_ALIGNBOTTOMWITHPANEL, 3),
                (PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITHPANEL, 4),
                (PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITHPANEL, 5),
            ];
            for (property, slot) in panel_constraints {
                let value = element.get_value(PropertyIndex(property));
                if !value_is_null_or_unset(&value) {
                    let Value::Bool(flag) = value else {
                        continue;
                    };
                    let node = &mut self.nodes[index];
                    match slot {
                        0 => node.set_align_left_with_panel_constraint(flag),
                        1 => node.set_align_top_with_panel_constraint(flag),
                        2 => node.set_align_right_with_panel_constraint(flag),
                        3 => node.set_align_bottom_with_panel_constraint(flag),
                        4 => node.set_align_horizontal_center_with_panel_constraint(flag),
                        _ => node.set_align_vertical_center_with_panel_constraint(flag),
                    }
                }
            }
        }
        Ok(())
    }

    /// `RPGraph::GetNodeByValue` (`RPGraph.cpp:252-325`): resolves a constraint value (a name
    /// or a direct `UIElement` reference) to a node. Deferred elements are not modelled, so a
    /// name that matches no child is the WinUI `NAME_NOT_FOUND` error.
    fn node_by_value(&self, value: &Value) -> Result<Option<usize>, RelativePanelError> {
        match value {
            Value::Str(name) => {
                if name.is_empty() {
                    return Ok(None);
                }
                for (index, node) in self.nodes.iter().enumerate() {
                    if node.get_name().as_deref() == Some(name.as_ref()) {
                        return Ok(Some(index));
                    }
                }
                Err(RelativePanelError::NameNotFound(name.to_string()))
            }
            Value::Object(element) => {
                if !is_ui_element(element) {
                    return Ok(None);
                }
                for (index, node) in self.nodes.iter().enumerate() {
                    if node.element().ptr_eq(element) {
                        return Ok(Some(index));
                    }
                }
                Err(RelativePanelError::ReferenceNotFound)
            }
            _ => Ok(None),
        }
    }

    /// `RPGraph::MeasureNodes` (`RPGraph.cpp:145-155`).
    pub fn measure_nodes(&mut self, available_size: SizeF) -> Result<(), RelativePanelError> {
        for index in 0..self.nodes.len() {
            if let Err(error) = self.measure_node(Some(index), available_size) {
                return Err(self.record_error(error));
            }
        }
        self.available_size_for_node_resolution = available_size;
        Ok(())
    }

    /// `RPGraph::ArrangeNodes` (`RPGraph.cpp:157-216`).
    pub fn arrange_nodes(&mut self, final_rect: RectF) {
        let final_size = SizeF {
            width: final_rect.width,
            height: final_rect.height,
        };

        if self.available_size_for_node_resolution.width != final_size.width {
            for node in &mut self.nodes {
                node.set_arranged_horizontally(false);
            }
            for index in 0..self.nodes.len() {
                self.arrange_node_horizontally(Some(index), final_size);
            }
        }

        if self.available_size_for_node_resolution.height != final_size.height {
            for node in &mut self.nodes {
                node.set_arranged_vertically(false);
            }
            for index in 0..self.nodes.len() {
                self.arrange_node_vertically(Some(index), final_size);
            }
        }

        self.available_size_for_node_resolution = final_size;

        for node in &self.nodes {
            debug_assert!(node.is_arranged());
            let layout_slot = RectF {
                x: (node.arrange_rect.x + final_rect.x).max(0.0),
                y: (node.arrange_rect.y + final_rect.y).max(0.0),
                width: node.arrange_rect.width.max(0.0),
                height: node.arrange_rect.height.max(0.0),
            };
            node.arrange(layout_slot);
        }
    }

    /// `RPGraph::CalculateDesiredSize` (`RPGraph.cpp:218-250`).
    pub fn calculate_desired_size(&mut self) -> SizeF {
        let mut max_desired_size = SizeF::default();

        self.mark_horizontal_and_vertical_leaves();

        for index in 0..self.nodes.len() {
            if self.nodes[index].is_horizontal_leaf() {
                self.min_x = 0.0;
                self.max_x = 0.0;
                self.is_min_capped = false;
                self.is_max_capped = false;

                self.accumulate_positive_desired_width(index, 0.0);
                max_desired_size.width = max_desired_size.width.max(self.max_x - self.min_x);
            }

            if self.nodes[index].is_vertical_leaf() {
                self.min_y = 0.0;
                self.max_y = 0.0;
                self.is_min_capped = false;
                self.is_max_capped = false;

                self.accumulate_positive_desired_height(index, 0.0);
                max_desired_size.height = max_desired_size.height.max(self.max_y - self.min_y);
            }
        }

        max_desired_size
    }

    /// `RPGraph::CalculateMeasureRectHorizontally` (`RPGraph.cpp:327-431`).
    fn calculate_measure_rect_horizontally(
        &self,
        index: usize,
        available_size: SizeF,
    ) -> (f32, f32) {
        let mut is_horizontally_centered_from_left = false;
        let mut is_horizontally_centered_from_right = false;

        let mut x = 0.0_f32;
        let mut width = available_size.width;

        if available_size.width != f32::INFINITY {
            let node = &self.nodes[index];
            if !node.is_align_left_with_panel() {
                if node.is_align_left_with() {
                    if let Some(neighbor) = node.constraint_snapshot().align_left_with_node {
                        let restricted_horizontal_space = self.nodes[neighbor].arrange_rect.x;
                        x = restricted_horizontal_space;
                        width -= restricted_horizontal_space;
                    }
                } else if node.is_align_horizontal_center_with() {
                    is_horizontally_centered_from_left = true;
                } else if node.is_right_of()
                    && let Some(neighbor) = node.constraint_snapshot().right_of_node {
                        let neighbor_rect = self.nodes[neighbor].arrange_rect;
                        let restricted_horizontal_space = neighbor_rect.x + neighbor_rect.width;
                        x = restricted_horizontal_space;
                        width -= restricted_horizontal_space;
                    }
            }

            if !node.is_align_right_with_panel() {
                if node.is_align_right_with() {
                    if let Some(neighbor) = node.constraint_snapshot().align_right_with_node {
                        let neighbor_rect = self.nodes[neighbor].arrange_rect;
                        width -= available_size.width - (neighbor_rect.x + neighbor_rect.width);
                    }
                } else if node.is_align_horizontal_center_with() {
                    is_horizontally_centered_from_right = true;
                } else if node.is_left_of()
                    && let Some(neighbor) = node.constraint_snapshot().left_of_node {
                        let neighbor_x = self.nodes[neighbor].arrange_rect.x;
                        width -= available_size.width - neighbor_x;
                    }
            }

            if is_horizontally_centered_from_left && is_horizontally_centered_from_right
                && let Some(neighbor) = node.constraint_snapshot().align_horizontal_center_with_node
                {
                    let neighbor_rect = self.nodes[neighbor].arrange_rect;
                    let center_of_neighbor = neighbor_rect.x + (neighbor_rect.width / 2.0);
                    width = center_of_neighbor.min(available_size.width - center_of_neighbor) * 2.0;
                    x = center_of_neighbor - (width / 2.0);
                }
        }
        (x, width)
    }

    /// `RPGraph::CalculateMeasureRectVertically` (`RPGraph.cpp:433-570`).
    fn calculate_measure_rect_vertically(
        &self,
        index: usize,
        available_size: SizeF,
    ) -> (f32, f32) {
        let mut is_vertically_centered_from_top = false;
        let mut is_vertically_centered_from_bottom = false;

        let mut y = 0.0_f32;
        let mut height = available_size.height;

        if available_size.height != f32::INFINITY {
            let node = &self.nodes[index];
            if !node.is_align_top_with_panel() {
                if node.is_align_top_with() {
                    if let Some(neighbor) = node.constraint_snapshot().align_top_with_node {
                        let restricted_vertical_space = self.nodes[neighbor].arrange_rect.y;
                        y = restricted_vertical_space;
                        height -= restricted_vertical_space;
                    }
                } else if node.is_align_vertical_center_with() {
                    is_vertically_centered_from_top = true;
                } else if node.is_below()
                    && let Some(neighbor) = node.constraint_snapshot().below_node {
                        let neighbor_rect = self.nodes[neighbor].arrange_rect;
                        let restricted_vertical_space = neighbor_rect.y + neighbor_rect.height;
                        y = restricted_vertical_space;
                        height -= restricted_vertical_space;
                    }
            }

            if !node.is_align_bottom_with_panel() {
                if node.is_align_bottom_with() {
                    if let Some(neighbor) = node.constraint_snapshot().align_bottom_with_node {
                        let neighbor_rect = self.nodes[neighbor].arrange_rect;
                        height -= available_size.height - (neighbor_rect.y + neighbor_rect.height);
                    }
                } else if node.is_align_vertical_center_with() {
                    is_vertically_centered_from_bottom = true;
                } else if node.is_above()
                    && let Some(neighbor) = node.constraint_snapshot().above_node {
                        let neighbor_y = self.nodes[neighbor].arrange_rect.y;
                        height -= available_size.height - neighbor_y;
                    }
            }

            if is_vertically_centered_from_top && is_vertically_centered_from_bottom
                && let Some(neighbor) = node.constraint_snapshot().align_vertical_center_with_node {
                    let neighbor_rect = self.nodes[neighbor].arrange_rect;
                    let center_of_neighbor = neighbor_rect.y + (neighbor_rect.height / 2.0);
                    height =
                        center_of_neighbor.min(available_size.height - center_of_neighbor) * 2.0;
                    y = center_of_neighbor - (height / 2.0);
                }
        }
        (y, height)
    }

    /// `RPGraph::CalculateArrangeRectHorizontally` (`RPGraph.cpp:572-609`).
    fn calculate_arrange_rect_horizontally(&self, index: usize) -> (f32, f32) {
        let node = &self.nodes[index];
        let measure_rect = node.measure_rect;
        let desired_width = measure_rect.width.min(node.desired_width());
        debug_assert!(node.is_measured() && measure_rect.width != f32::INFINITY);

        let mut x = measure_rect.x;
        let mut width = desired_width;

        if node.is_left_anchored() {
            if node.is_right_anchored() {
                x = measure_rect.x;
                width = measure_rect.width;
            } else {
                x = measure_rect.x;
                width = desired_width;
            }
        } else if node.is_right_anchored() {
            x = measure_rect.x + measure_rect.width - desired_width;
            width = desired_width;
        } else if node.is_horizontal_center_anchored() {
            x = measure_rect.x + (measure_rect.width / 2.0) - (desired_width / 2.0);
            width = desired_width;
        }
        (x, width)
    }

    /// `RPGraph::CalculateArrangeRectVertically` (`RPGraph.cpp:611-648`).
    fn calculate_arrange_rect_vertically(&self, index: usize) -> (f32, f32) {
        let node = &self.nodes[index];
        let measure_rect = node.measure_rect;
        let desired_height = measure_rect.height.min(node.desired_height());
        debug_assert!(node.is_measured() && measure_rect.height != f32::INFINITY);

        let mut y = measure_rect.y;
        let mut height = desired_height;

        if node.is_top_anchored() {
            if node.is_bottom_anchored() {
                y = measure_rect.y;
                height = measure_rect.height;
            } else {
                y = measure_rect.y;
                height = desired_height;
            }
        } else if node.is_bottom_anchored() {
            y = measure_rect.y + measure_rect.height - desired_height;
            height = desired_height;
        } else if node.is_vertical_center_anchored() {
            y = measure_rect.y + (measure_rect.height / 2.0) - (desired_height / 2.0);
            height = desired_height;
        }
        (y, height)
    }

    /// `RPGraph::MarkHorizontalAndVerticalLeaves` (`RPGraph.cpp:650-662`).
    fn mark_horizontal_and_vertical_leaves(&mut self) {
        for node in &mut self.nodes {
            node.set_horizontal_leaf(true);
            node.set_vertical_leaf(true);
        }
        for index in 0..self.nodes.len() {
            RPNode::unmark_neighbors_as_horizontal_or_vertical_leaves(&mut self.nodes, index);
        }
    }

    /// `RPGraph::AccumulatePositiveDesiredWidth` (`RPGraph.cpp:664-771`).
    fn accumulate_positive_desired_width(&mut self, index: usize, x: f32) {
        let initial_x = x;
        let mut is_horizontally_centered_from_left = false;
        let mut is_horizontally_centered_from_right = false;

        let desired_width = self.nodes[index].desired_width();
        let node = &self.nodes[index];
        let snapshot = node.constraint_snapshot();
        let flags = crate::rp_node::ConstraintFlags::from(snapshot.constraints);
        let horizontal_center_anchored = node.is_horizontal_center_anchored();
        debug_assert!(node.is_measured());

        let x = x + desired_width;
        self.max_x = self.max_x.max(x);

        if flags.align_left_with_panel {
            if !self.is_max_capped {
                self.max_x = x;
                self.is_max_capped = true;
            }
        } else if flags.align_left_with {
            if snapshot.align_left_with_node != snapshot.align_right_with_node
                && let Some(neighbor) = snapshot.align_left_with_node {
                    self.accumulate_negative_desired_width(neighbor, x);
                }
        } else if flags.align_horizontal_center_with {
            is_horizontally_centered_from_left = true;
        } else if flags.right_of
            && let Some(neighbor) = snapshot.right_of_node {
                self.accumulate_positive_desired_width(neighbor, x);
            }

        if flags.align_right_with_panel {
            if self.is_min_capped {
                self.min_x = self.min_x.min(initial_x);
            } else {
                self.min_x = initial_x;
                self.is_min_capped = true;
            }
        } else if flags.align_right_with {
            if let Some(neighbor) = snapshot.align_right_with_node {
                self.accumulate_positive_desired_width(neighbor, initial_x);
            }
        } else if flags.align_horizontal_center_with {
            is_horizontally_centered_from_right = true;
        } else if flags.left_of
            && let Some(neighbor) = snapshot.left_of_node {
                self.accumulate_negative_desired_width(neighbor, initial_x);
            }

        if is_horizontally_centered_from_left && is_horizontally_centered_from_right {
            if let Some(neighbor) = snapshot.align_horizontal_center_with_node {
                let center_x = x - (desired_width / 2.0);
                let neighbor_width = self.nodes[neighbor].desired_width();
                let edge_x = center_x - (neighbor_width / 2.0);
                self.min_x = self.min_x.min(edge_x);
                self.accumulate_positive_desired_width(neighbor, edge_x);
            }
        } else if horizontal_center_anchored {
            let center_x = x - (desired_width / 2.0);
            let upper = self.max_x - center_x;
            let lower = center_x - self.min_x;
            self.max_x = upper.max(lower) * 2.0;
            self.min_x = 0.0;
        }
    }

    /// `RPGraph::AccumulateNegativeDesiredWidth` (`RPGraph.cpp:773-880`).
    fn accumulate_negative_desired_width(&mut self, index: usize, x: f32) {
        let initial_x = x;
        let mut is_horizontally_centered_from_left = false;
        let mut is_horizontally_centered_from_right = false;

        let desired_width = self.nodes[index].desired_width();
        let node = &self.nodes[index];
        let snapshot = node.constraint_snapshot();
        let flags = crate::rp_node::ConstraintFlags::from(snapshot.constraints);
        let horizontal_center_anchored = node.is_horizontal_center_anchored();
        debug_assert!(node.is_measured());

        let x = x - desired_width;
        self.min_x = self.min_x.min(x);

        if flags.align_right_with_panel {
            if !self.is_min_capped {
                self.min_x = x;
                self.is_min_capped = true;
            }
        } else if flags.align_right_with {
            if snapshot.align_right_with_node != snapshot.align_left_with_node
                && let Some(neighbor) = snapshot.align_right_with_node {
                    self.accumulate_positive_desired_width(neighbor, x);
                }
        } else if flags.align_horizontal_center_with {
            is_horizontally_centered_from_right = true;
        } else if flags.left_of
            && let Some(neighbor) = snapshot.left_of_node {
                self.accumulate_negative_desired_width(neighbor, x);
            }

        if flags.align_left_with_panel {
            if self.is_max_capped {
                self.max_x = self.max_x.max(initial_x);
            } else {
                self.max_x = initial_x;
                self.is_max_capped = true;
            }
        } else if flags.align_left_with {
            if let Some(neighbor) = snapshot.align_left_with_node {
                self.accumulate_negative_desired_width(neighbor, initial_x);
            }
        } else if flags.align_horizontal_center_with {
            is_horizontally_centered_from_left = true;
        } else if flags.right_of
            && let Some(neighbor) = snapshot.right_of_node {
                self.accumulate_positive_desired_width(neighbor, initial_x);
            }

        if is_horizontally_centered_from_left && is_horizontally_centered_from_right {
            if let Some(neighbor) = snapshot.align_horizontal_center_with_node {
                let center_x = x + (desired_width / 2.0);
                let neighbor_width = self.nodes[neighbor].desired_width();
                let edge_x = center_x + (neighbor_width / 2.0);
                self.max_x = self.max_x.max(edge_x);
                self.accumulate_negative_desired_width(neighbor, edge_x);
            }
        } else if horizontal_center_anchored {
            let center_x = x + (desired_width / 2.0);
            let upper = self.max_x - center_x;
            let lower = center_x - self.min_x;
            self.max_x = upper.max(lower) * 2.0;
            self.min_x = 0.0;
        }
    }

    /// `RPGraph::AccumulatePositiveDesiredHeight` (`RPGraph.cpp:882-989`).
    fn accumulate_positive_desired_height(&mut self, index: usize, y: f32) {
        let initial_y = y;
        let mut is_vertically_centered_from_top = false;
        let mut is_vertically_centered_from_bottom = false;

        let desired_height = self.nodes[index].desired_height();
        let node = &self.nodes[index];
        let snapshot = node.constraint_snapshot();
        let flags = crate::rp_node::ConstraintFlags::from(snapshot.constraints);
        let vertical_center_anchored = node.is_vertical_center_anchored();
        debug_assert!(node.is_measured());

        let y = y + desired_height;
        self.max_y = self.max_y.max(y);

        if flags.align_top_with_panel {
            if !self.is_max_capped {
                self.max_y = y;
                self.is_max_capped = true;
            }
        } else if flags.align_top_with {
            if snapshot.align_top_with_node != snapshot.align_bottom_with_node
                && let Some(neighbor) = snapshot.align_top_with_node {
                    self.accumulate_negative_desired_height(neighbor, y);
                }
        } else if flags.align_vertical_center_with {
            is_vertically_centered_from_top = true;
        } else if flags.below
            && let Some(neighbor) = snapshot.below_node {
                self.accumulate_positive_desired_height(neighbor, y);
            }

        if flags.align_bottom_with_panel {
            if self.is_min_capped {
                self.min_y = self.min_y.min(initial_y);
            } else {
                self.min_y = initial_y;
                self.is_min_capped = true;
            }
        } else if flags.align_bottom_with {
            if let Some(neighbor) = snapshot.align_bottom_with_node {
                self.accumulate_positive_desired_height(neighbor, initial_y);
            }
        } else if flags.align_vertical_center_with {
            is_vertically_centered_from_bottom = true;
        } else if flags.above
            && let Some(neighbor) = snapshot.above_node {
                self.accumulate_negative_desired_height(neighbor, initial_y);
            }

        if is_vertically_centered_from_top && is_vertically_centered_from_bottom {
            if let Some(neighbor) = snapshot.align_vertical_center_with_node {
                let center_y = y - (desired_height / 2.0);
                let neighbor_height = self.nodes[neighbor].desired_height();
                let edge_y = center_y - (neighbor_height / 2.0);
                self.min_y = self.min_y.min(edge_y);
                self.accumulate_positive_desired_height(neighbor, edge_y);
            }
        } else if vertical_center_anchored {
            let center_y = y - (desired_height / 2.0);
            let upper = self.max_y - center_y;
            let lower = center_y - self.min_y;
            self.max_y = upper.max(lower) * 2.0;
            self.min_y = 0.0;
        }
    }

    /// `RPGraph::AccumulateNegativeDesiredHeight` (`RPGraph.cpp:991-1098`).
    fn accumulate_negative_desired_height(&mut self, index: usize, y: f32) {
        let initial_y = y;
        let mut is_vertically_centered_from_top = false;
        let mut is_vertically_centered_from_bottom = false;

        let desired_height = self.nodes[index].desired_height();
        let node = &self.nodes[index];
        let snapshot = node.constraint_snapshot();
        let flags = crate::rp_node::ConstraintFlags::from(snapshot.constraints);
        let vertical_center_anchored = node.is_vertical_center_anchored();
        debug_assert!(node.is_measured());

        let y = y - desired_height;
        self.min_y = self.min_y.min(y);

        if flags.align_bottom_with_panel {
            if !self.is_min_capped {
                self.min_y = y;
                self.is_min_capped = true;
            }
        } else if flags.align_bottom_with {
            if snapshot.align_bottom_with_node != snapshot.align_top_with_node
                && let Some(neighbor) = snapshot.align_bottom_with_node {
                    self.accumulate_positive_desired_height(neighbor, y);
                }
        } else if flags.align_vertical_center_with {
            is_vertically_centered_from_bottom = true;
        } else if flags.above
            && let Some(neighbor) = snapshot.above_node {
                self.accumulate_negative_desired_height(neighbor, y);
            }

        if flags.align_top_with_panel {
            if self.is_max_capped {
                self.max_y = self.max_y.max(initial_y);
            } else {
                self.max_y = initial_y;
                self.is_max_capped = true;
            }
        } else if flags.align_top_with {
            if let Some(neighbor) = snapshot.align_top_with_node {
                self.accumulate_negative_desired_height(neighbor, initial_y);
            }
        } else if flags.align_vertical_center_with {
            is_vertically_centered_from_top = true;
        } else if flags.below
            && let Some(neighbor) = snapshot.below_node {
                self.accumulate_positive_desired_height(neighbor, initial_y);
            }

        if is_vertically_centered_from_top && is_vertically_centered_from_bottom {
            if let Some(neighbor) = snapshot.align_vertical_center_with_node {
                let center_y = y + (desired_height / 2.0);
                let neighbor_height = self.nodes[neighbor].desired_height();
                let edge_y = center_y + (neighbor_height / 2.0);
                self.max_y = self.max_y.max(edge_y);
                self.accumulate_negative_desired_height(neighbor, edge_y);
            }
        } else if vertical_center_anchored {
            let center_y = y + (desired_height / 2.0);
            let upper = self.max_y - center_y;
            let lower = center_y - self.min_y;
            self.max_y = upper.max(lower) * 2.0;
            self.min_y = 0.0;
        }
    }

    /// `RPGraph::MeasureNode` (`RPGraph.cpp:1100-1166`).
    fn measure_node(
        &mut self,
        node: Option<usize>,
        available_size: SizeF,
    ) -> Result<(), RelativePanelError> {
        let Some(index) = node else {
            return Ok(());
        };

        if self.nodes[index].is_pending() {
            return Err(RelativePanelError::CircularDependency);
        }
        if self.nodes[index].is_unresolved() {
            self.nodes[index].set_pending(true);

            let snapshot = self.nodes[index].constraint_snapshot();
            let dependencies = [
                snapshot.left_of_node,
                snapshot.above_node,
                snapshot.right_of_node,
                snapshot.below_node,
                snapshot.align_left_with_node,
                snapshot.align_top_with_node,
                snapshot.align_right_with_node,
                snapshot.align_bottom_with_node,
                snapshot.align_horizontal_center_with_node,
                snapshot.align_vertical_center_with_node,
            ];
            for dependency in dependencies {
                self.measure_node(dependency, available_size)?;
            }

            self.nodes[index].set_pending(false);

            let (x, width) = self.calculate_measure_rect_horizontally(index, available_size);
            let (y, height) = self.calculate_measure_rect_vertically(index, available_size);
            self.nodes[index].measure_rect = RectF {
                x,
                y,
                width,
                height,
            };

            let constrained_available_size = SizeF {
                width: width.max(0.0),
                height: height.max(0.0),
            };
            self.nodes[index].measure(constrained_available_size);
            self.nodes[index].set_measured(true);

            if available_size.width != f32::INFINITY {
                let (arrange_x, arrange_width) = self.calculate_arrange_rect_horizontally(index);
                self.nodes[index].arrange_rect.x = arrange_x;
                self.nodes[index].arrange_rect.width = arrange_width;
                self.nodes[index].set_arranged_horizontally(true);
            }

            if available_size.height != f32::INFINITY {
                let (arrange_y, arrange_height) = self.calculate_arrange_rect_vertically(index);
                self.nodes[index].arrange_rect.y = arrange_y;
                self.nodes[index].arrange_rect.height = arrange_height;
                self.nodes[index].set_arranged_vertically(true);
            }
        }

        Ok(())
    }

    /// `RPGraph::ArrangeNodeHorizontally` (`RPGraph.cpp:1168-1196`).
    fn arrange_node_horizontally(&mut self, node: Option<usize>, final_size: SizeF) {
        let Some(index) = node else {
            return;
        };
        if !self.nodes[index].is_arranged_horizontally() {
            let snapshot = self.nodes[index].constraint_snapshot();
            let dependencies = [
                snapshot.left_of_node,
                snapshot.above_node,
                snapshot.right_of_node,
                snapshot.below_node,
                snapshot.align_left_with_node,
                snapshot.align_top_with_node,
                snapshot.align_right_with_node,
                snapshot.align_bottom_with_node,
                snapshot.align_horizontal_center_with_node,
                snapshot.align_vertical_center_with_node,
            ];
            for dependency in dependencies {
                self.arrange_node_horizontally(dependency, final_size);
            }

            let (x, width) = self.calculate_measure_rect_horizontally(index, final_size);
            self.nodes[index].measure_rect.x = x;
            self.nodes[index].measure_rect.width = width;
            let (arrange_x, arrange_width) = self.calculate_arrange_rect_horizontally(index);
            self.nodes[index].arrange_rect.x = arrange_x;
            self.nodes[index].arrange_rect.width = arrange_width;
            self.nodes[index].set_arranged_horizontally(true);
        }
    }

    /// `RPGraph::ArrangeNodeVertically` (`RPGraph.cpp:1198-1226`).
    fn arrange_node_vertically(&mut self, node: Option<usize>, final_size: SizeF) {
        let Some(index) = node else {
            return;
        };
        if !self.nodes[index].is_arranged_vertically() {
            let snapshot = self.nodes[index].constraint_snapshot();
            let dependencies = [
                snapshot.left_of_node,
                snapshot.above_node,
                snapshot.right_of_node,
                snapshot.below_node,
                snapshot.align_left_with_node,
                snapshot.align_top_with_node,
                snapshot.align_right_with_node,
                snapshot.align_bottom_with_node,
                snapshot.align_horizontal_center_with_node,
                snapshot.align_vertical_center_with_node,
            ];
            for dependency in dependencies {
                self.arrange_node_vertically(dependency, final_size);
            }

            let (y, height) = self.calculate_measure_rect_vertically(index, final_size);
            self.nodes[index].measure_rect.y = y;
            self.nodes[index].measure_rect.height = height;
            let (arrange_y, arrange_height) = self.calculate_arrange_rect_vertically(index);
            self.nodes[index].arrange_rect.y = arrange_y;
            self.nodes[index].arrange_rect.height = arrange_height;
            self.nodes[index].set_arranged_vertically(true);
        }
    }
}

fn value_is_null_or_unset(value: &Value) -> bool {
    matches!(value, Value::Null)
}

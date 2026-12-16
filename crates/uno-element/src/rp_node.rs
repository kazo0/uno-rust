//! `Microsoft.UI.Xaml.Controls.RelativePanel` constraint-graph node (RPNode).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/relativepanel/lib/RPNode.cpp
//!   winui@14364e6c src/dxaml/xcp/components/relativepanel/inc/RPNode.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RelativePanel/RPNode.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RelativePanel/RPNode.h.mux.cs
//!
//! One node per child of a `RelativePanel`. The WinUI node holds raw `RPNode*` pointers to its
//! constraint neighbours; this port stores the neighbour's index in the owning [`RPGraph`]'s
//! node list instead, so the graph stays safe Rust (`forbid(unsafe_code)`) with the same
//! algorithms. The constraint flags and state bits keep WinUI's exact values
//! (`RPNode.h:11-42`).
//!
//! [`RPGraph`]: crate::rp_graph::RPGraph

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_NAME;
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF};

use crate::ui_element::{UIElement, is_ui_element};

/// `RPConstraints` flags (`RPNode.h:11-30`).
const CONSTRAINT_LEFT_OF: u32 = 0x00001;
const CONSTRAINT_ABOVE: u32 = 0x00002;
const CONSTRAINT_RIGHT_OF: u32 = 0x00004;
const CONSTRAINT_BELOW: u32 = 0x00008;
const CONSTRAINT_ALIGN_HORIZONTAL_CENTER_WITH: u32 = 0x00010;
const CONSTRAINT_ALIGN_VERTICAL_CENTER_WITH: u32 = 0x00020;
const CONSTRAINT_ALIGN_LEFT_WITH: u32 = 0x00040;
const CONSTRAINT_ALIGN_TOP_WITH: u32 = 0x00080;
const CONSTRAINT_ALIGN_RIGHT_WITH: u32 = 0x00100;
const CONSTRAINT_ALIGN_BOTTOM_WITH: u32 = 0x00200;
const CONSTRAINT_ALIGN_LEFT_WITH_PANEL: u32 = 0x00400;
const CONSTRAINT_ALIGN_TOP_WITH_PANEL: u32 = 0x00800;
const CONSTRAINT_ALIGN_RIGHT_WITH_PANEL: u32 = 0x01000;
const CONSTRAINT_ALIGN_BOTTOM_WITH_PANEL: u32 = 0x02000;
const CONSTRAINT_ALIGN_HORIZONTAL_CENTER_WITH_PANEL: u32 = 0x04000;
const CONSTRAINT_ALIGN_VERTICAL_CENTER_WITH_PANEL: u32 = 0x08000;

/// `RPState` flags (`RPNode.h:33-41`).
const STATE_PENDING: u32 = 0x01;
const STATE_MEASURED: u32 = 0x02;
const STATE_ARRANGED_HORIZONTALLY: u32 = 0x04;
const STATE_ARRANGED_VERTICALLY: u32 = 0x08;

/// A copy of a node's constraint flags and neighbour indices, taken before a traversal mutates
/// other nodes (the Rust equivalent of dereferencing WinUI's `RPNode*` neighbours).
#[derive(Clone, Copy)]
pub(crate) struct ConstraintSnapshot {
    pub(crate) constraints: u32,
    pub(crate) left_of_node: Option<usize>,
    pub(crate) above_node: Option<usize>,
    pub(crate) right_of_node: Option<usize>,
    pub(crate) below_node: Option<usize>,
    pub(crate) align_horizontal_center_with_node: Option<usize>,
    pub(crate) align_vertical_center_with_node: Option<usize>,
    pub(crate) align_left_with_node: Option<usize>,
    pub(crate) align_top_with_node: Option<usize>,
    pub(crate) align_right_with_node: Option<usize>,
    pub(crate) align_bottom_with_node: Option<usize>,
}

/// One child of a `RelativePanel` in its constraint graph (`RPNode`).
pub struct RPNode {
    element: Strong<DependencyObject>,
    /// `m_measureRect`: the space available to the element under its constraints.
    pub measure_rect: RectF,
    /// `m_arrangeRect`: the exact space within `measure_rect` the element is arranged in.
    pub arrange_rect: RectF,
    state: u32,
    is_horizontal_leaf: bool,
    is_vertical_leaf: bool,
    constraints: u32,
    left_of_node: Option<usize>,
    above_node: Option<usize>,
    right_of_node: Option<usize>,
    below_node: Option<usize>,
    align_horizontal_center_with_node: Option<usize>,
    align_vertical_center_with_node: Option<usize>,
    align_left_with_node: Option<usize>,
    align_top_with_node: Option<usize>,
    align_right_with_node: Option<usize>,
    align_bottom_with_node: Option<usize>,
}

impl RPNode {
    /// `RPNode::RPNode(CDependencyObject* element)` (`RPNode.h:47-63`).
    pub fn new(element: Strong<DependencyObject>) -> RPNode {
        RPNode {
            element,
            measure_rect: RectF::default(),
            arrange_rect: RectF::default(),
            state: 0,
            is_horizontal_leaf: true,
            is_vertical_leaf: true,
            constraints: 0,
            left_of_node: None,
            above_node: None,
            right_of_node: None,
            below_node: None,
            align_horizontal_center_with_node: None,
            align_vertical_center_with_node: None,
            align_left_with_node: None,
            align_top_with_node: None,
            align_right_with_node: None,
            align_bottom_with_node: None,
        }
    }

    /// `RPNode::GetElement` (`RPNode.cpp:14-17`).
    pub fn element(&self) -> &Strong<DependencyObject> {
        &self.element
    }

    /// `RPNode::GetName` (`RPNode.cpp:19-22`): the element's `FrameworkElement.Name`.
    pub fn get_name(&self) -> Option<String> {
        match self.element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) {
            Value::Str(name) if !name.is_empty() => Some(name.to_string()),
            _ => None,
        }
    }

    /// `RPNode::GetDesiredWidth` (`RPNode.cpp:24-35`): the element's layout desired width, or
    /// 0 for a non-UIElement.
    pub fn desired_width(&self) -> f32 {
        if is_ui_element(&self.element) {
            UIElement::desired_size(&self.element).width
        } else {
            0.0
        }
    }

    /// `RPNode::GetDesiredHeight` (`RPNode.cpp:37-48`).
    pub fn desired_height(&self) -> f32 {
        if is_ui_element(&self.element) {
            UIElement::desired_size(&self.element).height
        } else {
            0.0
        }
    }

    /// `RPNode::Measure` (`RPNode.cpp:50-60`).
    pub(crate) fn measure(&self, constrained_available_size: SizeF) {
        if is_ui_element(&self.element) {
            UIElement::measure(&self.element, constrained_available_size);
        }
    }

    /// `RPNode::Arrange` (`RPNode.cpp:62-71`).
    pub(crate) fn arrange(&self, final_rect: RectF) {
        if is_ui_element(&self.element) {
            UIElement::arrange(&self.element, final_rect);
        }
    }

    /// The state flag accessors (`RPNode.h:103-108`).
    pub(crate) fn is_unresolved(&self) -> bool {
        self.state == 0
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.state & STATE_PENDING != 0
    }

    pub(crate) fn is_measured(&self) -> bool {
        self.state & STATE_MEASURED != 0
    }

    pub(crate) fn is_arranged_horizontally(&self) -> bool {
        self.state & STATE_ARRANGED_HORIZONTALLY != 0
    }

    pub(crate) fn is_arranged_vertically(&self) -> bool {
        self.state & STATE_ARRANGED_VERTICALLY != 0
    }

    pub(crate) fn is_arranged(&self) -> bool {
        self.state & (STATE_ARRANGED_HORIZONTALLY | STATE_ARRANGED_VERTICALLY)
            == (STATE_ARRANGED_HORIZONTALLY | STATE_ARRANGED_VERTICALLY)
    }

    /// The state setters (`RPNode.cpp:185-231`).
    pub(crate) fn set_pending(&mut self, value: bool) {
        set_flag(&mut self.state, STATE_PENDING, value);
    }

    pub(crate) fn set_measured(&mut self, value: bool) {
        set_flag(&mut self.state, STATE_MEASURED, value);
    }

    pub(crate) fn set_arranged_horizontally(&mut self, value: bool) {
        set_flag(&mut self.state, STATE_ARRANGED_HORIZONTALLY, value);
    }

    pub(crate) fn set_arranged_vertically(&mut self, value: bool) {
        set_flag(&mut self.state, STATE_ARRANGED_VERTICALLY, value);
    }

    /// The constraint-flag checks (`RPNode.h:116-131`).
    pub fn is_left_of(&self) -> bool {
        self.constraints & CONSTRAINT_LEFT_OF != 0
    }

    pub fn is_above(&self) -> bool {
        self.constraints & CONSTRAINT_ABOVE != 0
    }

    pub fn is_right_of(&self) -> bool {
        self.constraints & CONSTRAINT_RIGHT_OF != 0
    }

    pub fn is_below(&self) -> bool {
        self.constraints & CONSTRAINT_BELOW != 0
    }

    pub fn is_align_horizontal_center_with(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_HORIZONTAL_CENTER_WITH != 0
    }

    pub fn is_align_vertical_center_with(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_VERTICAL_CENTER_WITH != 0
    }

    pub fn is_align_left_with(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_LEFT_WITH != 0
    }

    pub fn is_align_top_with(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_TOP_WITH != 0
    }

    pub fn is_align_right_with(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_RIGHT_WITH != 0
    }

    pub fn is_align_bottom_with(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_BOTTOM_WITH != 0
    }

    pub fn is_align_left_with_panel(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_LEFT_WITH_PANEL != 0
    }

    pub fn is_align_top_with_panel(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_TOP_WITH_PANEL != 0
    }

    pub fn is_align_right_with_panel(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_RIGHT_WITH_PANEL != 0
    }

    pub fn is_align_bottom_with_panel(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_BOTTOM_WITH_PANEL != 0
    }

    pub fn is_align_horizontal_center_with_panel(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_HORIZONTAL_CENTER_WITH_PANEL != 0
    }

    pub fn is_align_vertical_center_with_panel(&self) -> bool {
        self.constraints & CONSTRAINT_ALIGN_VERTICAL_CENTER_WITH_PANEL != 0
    }

    /// The neighbour constraint setters (`RPNode.cpp:233-371`).
    fn set_neighbor_constraint(
        constraints: &mut u32,
        slot: &mut Option<usize>,
        neighbor: Option<usize>,
        flag: u32,
    ) {
        *slot = neighbor;
        set_flag(constraints, flag, neighbor.is_some());
    }

    pub fn set_left_of_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.left_of_node,
            neighbor,
            CONSTRAINT_LEFT_OF,
        );
    }

    pub fn set_above_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.above_node,
            neighbor,
            CONSTRAINT_ABOVE,
        );
    }

    pub fn set_right_of_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.right_of_node,
            neighbor,
            CONSTRAINT_RIGHT_OF,
        );
    }

    pub fn set_below_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.below_node,
            neighbor,
            CONSTRAINT_BELOW,
        );
    }

    pub fn set_align_horizontal_center_with_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.align_horizontal_center_with_node,
            neighbor,
            CONSTRAINT_ALIGN_HORIZONTAL_CENTER_WITH,
        );
    }

    pub fn set_align_vertical_center_with_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.align_vertical_center_with_node,
            neighbor,
            CONSTRAINT_ALIGN_VERTICAL_CENTER_WITH,
        );
    }

    pub fn set_align_left_with_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.align_left_with_node,
            neighbor,
            CONSTRAINT_ALIGN_LEFT_WITH,
        );
    }

    pub fn set_align_top_with_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.align_top_with_node,
            neighbor,
            CONSTRAINT_ALIGN_TOP_WITH,
        );
    }

    pub fn set_align_right_with_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.align_right_with_node,
            neighbor,
            CONSTRAINT_ALIGN_RIGHT_WITH,
        );
    }

    pub fn set_align_bottom_with_constraint(&mut self, neighbor: Option<usize>) {
        Self::set_neighbor_constraint(
            &mut self.constraints,
            &mut self.align_bottom_with_node,
            neighbor,
            CONSTRAINT_ALIGN_BOTTOM_WITH,
        );
    }

    /// The panel constraint setters (`RPNode.cpp:373-443`).
    fn set_panel_constraint(&mut self, value: bool, flag: u32) {
        set_flag(&mut self.constraints, flag, value);
    }

    pub fn set_align_left_with_panel_constraint(&mut self, value: bool) {
        self.set_panel_constraint(value, CONSTRAINT_ALIGN_LEFT_WITH_PANEL);
    }

    pub fn set_align_top_with_panel_constraint(&mut self, value: bool) {
        self.set_panel_constraint(value, CONSTRAINT_ALIGN_TOP_WITH_PANEL);
    }

    pub fn set_align_right_with_panel_constraint(&mut self, value: bool) {
        self.set_panel_constraint(value, CONSTRAINT_ALIGN_RIGHT_WITH_PANEL);
    }

    pub fn set_align_bottom_with_panel_constraint(&mut self, value: bool) {
        self.set_panel_constraint(value, CONSTRAINT_ALIGN_BOTTOM_WITH_PANEL);
    }

    pub fn set_align_horizontal_center_with_panel_constraint(&mut self, value: bool) {
        self.set_panel_constraint(value, CONSTRAINT_ALIGN_HORIZONTAL_CENTER_WITH_PANEL);
    }

    pub fn set_align_vertical_center_with_panel_constraint(&mut self, value: bool) {
        self.set_panel_constraint(value, CONSTRAINT_ALIGN_VERTICAL_CENTER_WITH_PANEL);
    }

    /// `RPNode::IsLeftAnchored` (`RPNode.cpp:153-156`).
    pub fn is_left_anchored(&self) -> bool {
        self.is_align_left_with_panel()
            || self.is_align_left_with()
            || (self.is_right_of() && !self.is_align_horizontal_center_with())
    }

    /// `RPNode::IsTopAnchored` (`RPNode.cpp:158-161`).
    pub fn is_top_anchored(&self) -> bool {
        self.is_align_top_with_panel()
            || self.is_align_top_with()
            || (self.is_below() && !self.is_align_vertical_center_with())
    }

    /// `RPNode::IsRightAnchored` (`RPNode.cpp:163-166`).
    pub fn is_right_anchored(&self) -> bool {
        self.is_align_right_with_panel()
            || self.is_align_right_with()
            || (self.is_left_of() && !self.is_align_horizontal_center_with())
    }

    /// `RPNode::IsBottomAnchored` (`RPNode.cpp:168-171`).
    pub fn is_bottom_anchored(&self) -> bool {
        self.is_align_bottom_with_panel()
            || self.is_align_bottom_with()
            || (self.is_above() && !self.is_align_vertical_center_with())
    }

    /// `RPNode::IsHorizontalCenterAnchored` (`RPNode.cpp:173-177`).
    pub fn is_horizontal_center_anchored(&self) -> bool {
        (self.is_align_horizontal_center_with_panel()
            && !self.is_align_left_with_panel()
            && !self.is_align_right_with_panel()
            && !self.is_align_left_with()
            && !self.is_align_right_with()
            && !self.is_left_of()
            && !self.is_right_of())
            || (self.is_align_horizontal_center_with()
                && !self.is_align_left_with_panel()
                && !self.is_align_right_with_panel()
                && !self.is_align_left_with()
                && !self.is_align_right_with())
    }

    /// `RPNode::IsVerticalCenterAnchored` (`RPNode.cpp:179-183`).
    pub fn is_vertical_center_anchored(&self) -> bool {
        (self.is_align_vertical_center_with_panel()
            && !self.is_align_top_with_panel()
            && !self.is_align_bottom_with_panel()
            && !self.is_align_top_with()
            && !self.is_align_bottom_with()
            && !self.is_above()
            && !self.is_below())
            || (self.is_align_vertical_center_with()
                && !self.is_align_top_with_panel()
                && !self.is_align_bottom_with_panel()
                && !self.is_align_top_with()
                && !self.is_align_bottom_with())
    }

    /// A copy of the constraint flags and neighbour indices.
    pub(crate) fn constraint_snapshot(&self) -> ConstraintSnapshot {
        ConstraintSnapshot {
            constraints: self.constraints,
            left_of_node: self.left_of_node,
            above_node: self.above_node,
            right_of_node: self.right_of_node,
            below_node: self.below_node,
            align_horizontal_center_with_node: self.align_horizontal_center_with_node,
            align_vertical_center_with_node: self.align_vertical_center_with_node,
            align_left_with_node: self.align_left_with_node,
            align_top_with_node: self.align_top_with_node,
            align_right_with_node: self.align_right_with_node,
            align_bottom_with_node: self.align_bottom_with_node,
        }
    }

    pub(crate) fn is_horizontal_leaf(&self) -> bool {
        self.is_horizontal_leaf
    }

    pub(crate) fn is_vertical_leaf(&self) -> bool {
        self.is_vertical_leaf
    }

    pub(crate) fn set_horizontal_leaf(&mut self, value: bool) {
        self.is_horizontal_leaf = value;
    }

    pub(crate) fn set_vertical_leaf(&mut self, value: bool) {
        self.is_vertical_leaf = value;
    }

    /// `RPNode::UnmarkNeighborsAsHorizontalOrVerticalLeaves` (`RPNode.cpp:445-525`): the
    /// neighbouring nodes of a constrained edge stop being chain leaves.
    pub(crate) fn unmark_neighbors_as_horizontal_or_vertical_leaves(
        nodes: &mut [RPNode],
        index: usize,
    ) {
        let snapshot = nodes[index].constraint_snapshot();
        let flags = ConstraintFlags::from(snapshot.constraints);

        let mut is_horizontally_centered_from_left = false;
        let mut is_horizontally_centered_from_right = false;
        let mut is_vertically_centered_from_top = false;
        let mut is_vertically_centered_from_bottom = false;

        if !flags.align_left_with_panel {
            if flags.align_left_with {
                if let Some(neighbor) = snapshot.align_left_with_node {
                    nodes[neighbor].is_horizontal_leaf = false;
                }
            } else if flags.align_horizontal_center_with {
                is_horizontally_centered_from_left = true;
            } else if flags.right_of {
                if let Some(neighbor) = snapshot.right_of_node {
                    nodes[neighbor].is_horizontal_leaf = false;
                }
            }
        }

        if !flags.align_top_with_panel {
            if flags.align_top_with {
                if let Some(neighbor) = snapshot.align_top_with_node {
                    nodes[neighbor].is_vertical_leaf = false;
                }
            } else if flags.align_vertical_center_with {
                is_vertically_centered_from_top = true;
            } else if flags.below {
                if let Some(neighbor) = snapshot.below_node {
                    nodes[neighbor].is_vertical_leaf = false;
                }
            }
        }

        if !flags.align_right_with_panel {
            if flags.align_right_with {
                if let Some(neighbor) = snapshot.align_right_with_node {
                    nodes[neighbor].is_horizontal_leaf = false;
                }
            } else if flags.align_horizontal_center_with {
                is_horizontally_centered_from_right = true;
            } else if flags.left_of {
                if let Some(neighbor) = snapshot.left_of_node {
                    nodes[neighbor].is_horizontal_leaf = false;
                }
            }
        }

        if !flags.align_bottom_with_panel {
            if flags.align_bottom_with {
                if let Some(neighbor) = snapshot.align_bottom_with_node {
                    nodes[neighbor].is_vertical_leaf = false;
                }
            } else if flags.align_vertical_center_with {
                is_vertically_centered_from_bottom = true;
            } else if flags.above {
                if let Some(neighbor) = snapshot.above_node {
                    nodes[neighbor].is_vertical_leaf = false;
                }
            }
        }

        if is_horizontally_centered_from_left && is_horizontally_centered_from_right {
            if let Some(neighbor) = snapshot.align_horizontal_center_with_node {
                nodes[neighbor].is_horizontal_leaf = false;
            }
        }

        if is_vertically_centered_from_top && is_vertically_centered_from_bottom {
            if let Some(neighbor) = snapshot.align_vertical_center_with_node {
                nodes[neighbor].is_vertical_leaf = false;
            }
        }
    }
}

fn set_flag(bits: &mut u32, flag: u32, value: bool) {
    if value {
        *bits |= flag;
    } else {
        *bits &= !flag;
    }
}

/// The `RPConstraints` flag view of a `constraints` bitfield.
#[derive(Clone, Copy)]
pub(crate) struct ConstraintFlags {
    pub(crate) left_of: bool,
    pub(crate) above: bool,
    pub(crate) right_of: bool,
    pub(crate) below: bool,
    pub(crate) align_horizontal_center_with: bool,
    pub(crate) align_vertical_center_with: bool,
    pub(crate) align_left_with: bool,
    pub(crate) align_top_with: bool,
    pub(crate) align_right_with: bool,
    pub(crate) align_bottom_with: bool,
    pub(crate) align_left_with_panel: bool,
    pub(crate) align_top_with_panel: bool,
    pub(crate) align_right_with_panel: bool,
    pub(crate) align_bottom_with_panel: bool,
}

impl From<u32> for ConstraintFlags {
    fn from(constraints: u32) -> ConstraintFlags {
        let has = |flag: u32| constraints & flag != 0;
        ConstraintFlags {
            left_of: has(CONSTRAINT_LEFT_OF),
            above: has(CONSTRAINT_ABOVE),
            right_of: has(CONSTRAINT_RIGHT_OF),
            below: has(CONSTRAINT_BELOW),
            align_horizontal_center_with: has(CONSTRAINT_ALIGN_HORIZONTAL_CENTER_WITH),
            align_vertical_center_with: has(CONSTRAINT_ALIGN_VERTICAL_CENTER_WITH),
            align_left_with: has(CONSTRAINT_ALIGN_LEFT_WITH),
            align_top_with: has(CONSTRAINT_ALIGN_TOP_WITH),
            align_right_with: has(CONSTRAINT_ALIGN_RIGHT_WITH),
            align_bottom_with: has(CONSTRAINT_ALIGN_BOTTOM_WITH),
            align_left_with_panel: has(CONSTRAINT_ALIGN_LEFT_WITH_PANEL),
            align_top_with_panel: has(CONSTRAINT_ALIGN_TOP_WITH_PANEL),
            align_right_with_panel: has(CONSTRAINT_ALIGN_RIGHT_WITH_PANEL),
            align_bottom_with_panel: has(CONSTRAINT_ALIGN_BOTTOM_WITH_PANEL),
        }
    }
}

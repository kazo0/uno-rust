//! The layout manager: drives a content root's measure and arrange passes (LAYT-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/layout/LayoutManager.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/LayoutManager.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/ContentRoot.cs
//!
//! Plan 03-04 lands the minimal synchronous pass: measure the content root against the window
//! size and arrange it at (0, 0, size). The dirty queue, the 250-iteration cycle guard that
//! returns `LayoutError::Cycle`, and SizeChanged/LayoutUpdated raising are plan 03-06.

use std::fmt;

use uno_types::{RectF, SizeF};

use crate::content_root::ContentRoot;
use crate::ui_element::UIElement;

/// Failure of a layout pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// Layout re-dirtied itself past `MaxLayoutIterations` (`AG_E_LAYOUT_CYCLE`; the 250
    /// iteration guard lands with the layout queue in plan 03-06).
    Cycle,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::Cycle => f.write_str("layout cycle exceeded the iteration budget"),
        }
    }
}

impl std::error::Error for LayoutError {}

/// Lays out the content root's tree against the root's window size: measure with the size,
/// then arrange at (0, 0, size) (`CLayoutManager::UpdateLayout`).
pub fn update_layout(root: &ContentRoot) -> Result<(), LayoutError> {
    let Some(content) = root.root_visual() else {
        return Ok(());
    };
    let size: SizeF = root.size();
    UIElement::measure(&content, size);
    UIElement::arrange(
        &content,
        RectF {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        },
    );
    Ok(())
}

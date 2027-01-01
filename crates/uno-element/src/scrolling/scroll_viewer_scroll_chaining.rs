//! Scroll chaining: a ScrollViewer at its limit hands the unconsumed delta to the next one out
//! (LAYT-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.ScrollChaining.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/ScrollViewerTests/Given_ScrollViewer_ScrollChaining.cs
//!
//! Two paths chain, as in Uno:
//! - **Pointer input** chains through the 07-13 direct-manipulation handoff: every presenter on
//!   the contact's ancestor chain is a registered handler, each `on_delta` consumes what it can
//!   and returns the remainder for the next one out, and [`absorb_unchained_remainder`] drops the
//!   remainder on an axis whose ScrollViewer has `Is{Horizontal,Vertical}ScrollChainingEnabled`
//!   false (`IDirectManipulationHandler.OnUpdated`, `ScrollContentPresenter.Managed.cs:1056-1064`).
//!   Inertia goes to the first handler that claims it in `on_inertia_starting`: a presenter with
//!   room in the fling direction claims it, one at its limit declines and an outer one takes it.
//! - **Deltas Uno's pointer pipeline never saw** (Uno: a native HTML element on Skia WebAssembly
//!   that exhausted its own scrolling) enter through [`chain_scroll_from_descendant`], which walks
//!   the origin's ScrollViewer ancestry directly, as Uno's `ChainScrollFromDescendant` does: such
//!   a delta has no contact, so no direct manipulation exists to hand it off through.

use uno_base::Strong;
use uno_input::manipulation_types::ManipulationDelta;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_SCROLLVIEWER_ISHORIZONTALSCROLLCHAININGENABLED, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED,
    PROP_SCROLLVIEWER_ISVERTICALSCROLLCHAININGENABLED, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};

use crate::direct_manipulation::keeps_its_fingers;
use crate::scroll_content_presenter::{can_horizontally_scroll, can_vertically_scroll};
use crate::scrolling::scroll_content_presenter_managed::{self, ScrollOptions};
use crate::scrolling::scroll_viewer;
use crate::visual_tree_helper::VisualTreeHelper;

/// `ScrollChainingResidualEpsilon`: sub-pixel leftovers are not worth chaining.
const SCROLL_CHAINING_RESIDUAL_EPSILON: f64 = 0.01;

/// The result of [`chain_scroll_from_descendant`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChainedScroll {
    /// Whether any ScrollViewer moved.
    pub did_scroll: bool,
    /// The horizontal delta no ScrollViewer in the ancestry could consume.
    pub remaining_horizontal_delta: f64,
    /// The vertical delta no ScrollViewer in the ancestry could consume.
    pub remaining_vertical_delta: f64,
}

fn get_bool(object: &DependencyObject, property: u32) -> bool {
    matches!(object.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// A ScrollViewer that opts out of chaining absorbs the rest of the delta on that axis rather
/// than let it reach its ancestors. `takes_part` limits the rule to the axes the ScrollViewer
/// scrolls on (the direct-manipulation path applies it to both, as Uno's `OnUpdated` does).
pub(crate) fn absorb_unchained_remainder(
    scroll_viewer: &DependencyObject,
    remainder: &mut ManipulationDelta,
    takes_part: (bool, bool),
) {
    if takes_part.0 && !get_bool(scroll_viewer, PROP_SCROLLVIEWER_ISHORIZONTALSCROLLCHAININGENABLED) {
        remainder.translation.x = 0.0;
    }
    if takes_part.1 && !get_bool(scroll_viewer, PROP_SCROLLVIEWER_ISVERTICALSCROLLCHAININGENABLED) {
        remainder.translation.y = 0.0;
    }
}

/// A ScrollViewer and its presenter.
type Scroller = (Strong<DependencyObject>, Strong<DependencyObject>);

/// `EnumerateVisualParents(origin)` filtered to ScrollViewers with a presenter. `of_a_finger` ends
/// it at the first element that keeps its fingers, `origin` included, as for a press.
fn scroll_viewer_ancestors(origin: &DependencyObject, of_a_finger: bool) -> Vec<Scroller> {
    let parent = |element: &DependencyObject| {
        if of_a_finger && keeps_its_fingers(element) { None } else { VisualTreeHelper::get_parent(element) }
    };
    let mut ancestors = Vec::new();
    let mut current = parent(origin);
    while let Some(element) = current {
        if is_assignable_from(TypeIndex(TYPE_SCROLLVIEWER), element.type_index())
            && let Some(presenter) = scroll_viewer::presenter(&element)
        {
            ancestors.push((element.clone(), presenter));
        }
        current = parent(&element);
    }
    ancestors
}

/// `ChainScrollFromDescendant`: scrolls the ScrollViewer ancestry of `origin` by the delta,
/// innermost first, each consuming what it can. The delta is user touch input, not a programmatic
/// scroll: the offset intents are cleared and the presenter is set as touch. `is_intermediate` is
/// false only for a gesture's last delta; `is_inertial` marks the fling phase, which a ScrollViewer
/// with `IsScrollInertiaEnabled` false refuses (and stops) on the axes it takes part in.
pub(crate) fn chain_scroll_from_descendant(
    origin: &DependencyObject,
    horizontal_delta: f64,
    vertical_delta: f64,
    is_intermediate: bool,
    is_inertial: bool,
) -> ChainedScroll {
    let ancestors = scroll_viewer_ancestors(origin, false);
    chain_scroll(ancestors, (horizontal_delta, vertical_delta), is_intermediate, is_inertial, false)
}

/// What `presenter` leaves of the last movement of a finger that lifts goes to the ScrollViewers
/// around its own that the finger belongs to. It is the end of the gesture for each that it reaches.
pub(crate) fn chain_release(presenter: &DependencyObject, horizontal_delta: f64, vertical_delta: f64) {
    // The first one is the ScrollViewer of `presenter`.
    let ancestors = scroll_viewer_ancestors(presenter, true).into_iter().skip(1).collect();
    chain_scroll(ancestors, (horizontal_delta, vertical_delta), true, false, true);
}

fn chain_scroll(
    ancestors: Vec<Scroller>,
    (horizontal_delta, vertical_delta): (f64, f64),
    is_intermediate: bool,
    is_inertial: bool,
    is_release: bool,
) -> ChainedScroll {
    // Nothing guarantees a delta from a hosted element is finite; a NaN must never reach the
    // presenter's offset validation.
    if !horizontal_delta.is_finite() || !vertical_delta.is_finite() {
        return ChainedScroll { did_scroll: false, remaining_horizontal_delta: 0.0, remaining_vertical_delta: 0.0 };
    }
    let mut remaining = ManipulationDelta::EMPTY;
    remaining.translation.x = horizontal_delta;
    remaining.translation.y = vertical_delta;
    let mut did_scroll = false;

    for (scroll_viewer, presenter) in ancestors {
        let scrolls_horizontally =
            can_horizontally_scroll(&presenter) && remaining.translation.x.abs() >= SCROLL_CHAINING_RESIDUAL_EPSILON;
        let scrolls_vertically =
            can_vertically_scroll(&presenter) && remaining.translation.y.abs() >= SCROLL_CHAINING_RESIDUAL_EPSILON;

        if is_inertial && !get_bool(&scroll_viewer, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED) {
            // Mirrors `OnInertiaStarting`: with inertia opted out this ScrollViewer neither moves
            // during the fling nor lets it continue past it on the axes it takes part in.
            if scrolls_horizontally {
                remaining.translation.x = 0.0;
            }
            if scrolls_vertically {
                remaining.translation.y = 0.0;
            }
        } else if scrolls_horizontally || scrolls_vertically {
            // `ChangeView` would arm an offset intent that the post-layout recompute keeps
            // re-applying against the drag; go through the presenter as touch instead.
            scroll_viewer::clear_offset_intents(&scroll_viewer);
            // Fingers that hold it already end their gesture themselves.
            let is_end = is_release && !scroll_content_presenter_managed::hold(&presenter);
            let (consumed_h, consumed_v) = scroll_content_presenter_managed::scroll_by_pixels(
                &presenter,
                if scrolls_horizontally { remaining.translation.x } else { 0.0 },
                if scrolls_vertically { remaining.translation.y } else { 0.0 },
                ScrollOptions { disable_animation: true, is_intermediate, ..Default::default() },
            );
            if is_end {
                scroll_content_presenter_managed::lift(&presenter);
            }
            remaining.translation.x -= consumed_h;
            remaining.translation.y -= consumed_v;
            did_scroll |= consumed_h.abs() >= SCROLL_CHAINING_RESIDUAL_EPSILON
                || consumed_v.abs() >= SCROLL_CHAINING_RESIDUAL_EPSILON;
        }

        absorb_unchained_remainder(&scroll_viewer, &mut remaining, (scrolls_horizontally, scrolls_vertically));

        if remaining.translation.x.abs() < SCROLL_CHAINING_RESIDUAL_EPSILON
            && remaining.translation.y.abs() < SCROLL_CHAINING_RESIDUAL_EPSILON
        {
            break;
        }
    }

    ChainedScroll {
        did_scroll,
        remaining_horizontal_delta: remaining.translation.x,
        remaining_vertical_delta: remaining.translation.y,
    }
}

/// `CompleteChainedScrollFromDescendant`: re-reports the offsets in place as non-intermediate, so
/// `ViewChanged` observers see the gesture end.
pub(crate) fn complete_chained_scroll_from_descendant(origin: &DependencyObject) {
    for (_, presenter) in scroll_viewer_ancestors(origin, false) {
        scroll_content_presenter_managed::set(
            &presenter,
            None,
            None,
            None,
            ScrollOptions { disable_animation: true, is_touch: true, ..Default::default() },
        );
    }
}

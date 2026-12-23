//! The check behind the incremental visual sync (debug builds only): a read-only walk that
//! compares every element's visual with what a full sync would write, and every render-dirty
//! element with the path the record walk follows.
//!
//! The sync visits only marked elements (`uno_props::visual_sync`), so an input that nobody marks
//! would leave a stale visual on screen. Running this after every sync turns that into a panic
//! naming the element type and the field, in whatever test or debug session changes the input.
//! The fix is to mark at the place the input changes, or to pin the element
//! (`UIElement::is_sync_pinned`) when there is no such place.
//!
//! The walk repairs, creates and caches nothing. It does not compare what the sync does not own:
//! a visual's scale, and a clip set by `ScrollContentPresenter` or `Expander`.

use std::fmt::Debug;

use uno_base::Strong;
use uno_meta::metadata_api::type_info;
use uno_props::DependencyObject;
use uno_props::visual_sync::{FORCE, RENDER, RENDER_PATH, SELF, SYNC, peek};

use crate::composition_target::{children_in_render_order, is_forced_by_an_ancestor};
use crate::selectors::list_view_item_presenter::peek_selection_border;
use crate::ui_element::{
    UIElement, VisualState, applied_children_clip, applied_clip,
    container_children, linear_part, mat4x4_from_3x2,
};

/// A visual that differs from its element: the field, the expected and the actual value.
struct Stale {
    field: &'static str,
    expected: String,
    actual: String,
}

/// `None` when both values are the same. A NaN equals itself here.
fn differs<T: Debug + PartialEq>(field: &'static str, expected: T, actual: T) -> Option<Stale> {
    if expected == actual {
        return None;
    }
    let (expected, actual) = (format!("{expected:?}"), format!("{actual:?}"));
    (expected != actual).then_some(Stale {
        field,
        expected,
        actual,
    })
}

/// Panics when an element below one of `roots` has a stale visual that no mark leads to, so that
/// no later sync would find it either. `phase` says when the check ran.
pub(crate) fn check_visuals(roots: &[Strong<DependencyObject>], phase: &str) {
    struct Entry {
        element: Strong<DependencyObject>,
        /// The whole subtree would be synchronised.
        forced: bool,
        /// The walk would get to this element and look at its flags.
        reached: bool,
    }
    let mut stack: Vec<Entry> = roots
        .iter()
        .rev()
        .map(|root| Entry {
            element: root.clone(),
            forced: is_forced_by_an_ancestor(root, &[]),
            reached: true,
        })
        .collect();
    while let Some(Entry { element, forced, reached }) = stack.pop() {
        let is_popup = crate::popup::is_popup(&element);
        let children = if is_popup {
            Vec::new()
        } else {
            children_in_render_order(&element)
        };
        let is_foreign = |child: &DependencyObject| {
            !child.parent().is_some_and(|parent| parent.ptr_eq(&element))
        };
        let flags = peek(&element);
        let pinned =
            UIElement::is_sync_pinned(&element) || children.iter().any(|child| is_foreign(child));
        let synced = forced || (reached && (flags & (SELF | FORCE) != 0 || pinned));
        if !synced
            && let Some(Stale { field, expected, actual }) =
                stale_field(&element, (!is_popup).then_some(&children))
        {
            let name = type_name(&element);
            report(&format!(
                "stale visual {phase}: {name}.{field} should be {expected} but is {actual}, and \
                 nothing marked the element"
            ));
        }
        let visual = UIElement::existing_visual(&element);
        // The sync carries force to the subtree when it changes the linear part of the matrix.
        let forces = forced
            || (reached && flags & FORCE != 0)
            || (synced
                && visual.as_ref().is_none_or(|visual| {
                    let matrix = mat4x4_from_3x2(&VisualState::of(&element).matrix);
                    linear_part(&visual.transform_matrix()) != linear_part(&matrix)
                }));
        let enters_children = forced || (reached && (flags & SYNC != 0 || pinned));
        let shown = visual
            .as_ref()
            .and_then(container_children)
            .map(|children| children.to_vec())
            .unwrap_or_default();
        for child in children.into_iter().rev() {
            // A child the element did not show before is synchronised with its subtree.
            let appears = synced
                && UIElement::existing_visual(&child)
                    .is_none_or(|visual| !shown.iter().any(|other| other.same_object(&visual)));
            let forced = forces
                || appears
                || (is_foreign(&child) && is_forced_by_an_ancestor(&child, &[]));
            stack.push(Entry {
                forced,
                reached: enters_children,
                element: child,
            });
        }
    }
}

/// The first field of the element's visual that a sync would change. `children` are the element's
/// children in render order, or `None` for a popup, whose visual shows none.
fn stale_field(
    element: &Strong<DependencyObject>,
    children: Option<&Vec<Strong<DependencyObject>>>,
) -> Option<Stale> {
    let Some(visual) = UIElement::existing_visual(element) else {
        return differs("Visual", "a visual", "none");
    };
    let state = VisualState::of(element);
    let own = differs(
        "ArrangeOffset",
        [state.offset.x, state.offset.y, 0.0],
        visual.arrange_offset(),
    )
    .or_else(|| differs("Size", [state.size.width, state.size.height], visual.size()))
    .or_else(|| differs("IsVisible", state.visible, visual.is_visible()))
    .or_else(|| differs("Opacity", state.opacity, visual.opacity()))
    .or_else(|| {
        differs(
            "TransformMatrix",
            mat4x4_from_3x2(&state.matrix),
            visual.transform_matrix(),
        )
    })
    .or_else(|| differs("Clip", state.clip, applied_clip(element)))
    .or_else(|| differs("LayoutClip", state.layout_clip, visual.layout_clip()))
    .or_else(|| {
        differs(
            "ChildrenClip",
            state.children_clip,
            applied_children_clip(element),
        )
    })
    .or_else(|| {
        let (current, registered) = UIElement::stale_transform_owner(element)?;
        differs("RenderTransform owner", Some(current), registered)
    })
    .or_else(|| {
        let (_, current, registered) = crate::brush_paint::stale_brush_owner(element)?;
        differs("brush owner", current, registered)
    });
    if own.is_some() {
        return own;
    }

    let shown = container_children(&visual)?.to_vec();
    let children = children?;
    // Children by type and address: what the panic has to say when the lists differ.
    let describe = |visual: Option<uno_composition::Visual>| match visual {
        Some(visual) => format!("{:p}", &*visual.composition_object()),
        None => "no visual".to_string(),
    };
    let border = peek_selection_border(element);
    let mut expected: Vec<String> = children
        .iter()
        .map(|child| describe(UIElement::existing_visual(child)))
        .collect();
    expected.extend(border.clone().map(describe));
    let actual: Vec<String> = shown.into_iter().map(|child| describe(Some(child))).collect();
    differs("Children", expected, actual).or_else(|| {
        let border = border.flatten()?;
        let size = [state.size.width, state.size.height];
        differs("selection border size", size, border.size())
    })
}

/// Panics when a render-dirty element below one of `roots` would not be visited by the record
/// walk.
pub(crate) fn check_render_marks(roots: &[Strong<DependencyObject>]) {
    let mut stack: Vec<(Strong<DependencyObject>, bool)> =
        roots.iter().rev().map(|root| (root.clone(), true)).collect();
    while let Some((element, reached)) = stack.pop() {
        let flags = peek(&element);
        if UIElement::is_render_dirty(&element) && !(reached && flags & RENDER != 0) {
            let name = type_name(&element);
            report(&format!("{name} is render-dirty and the record walk would not visit it"));
        }
        if crate::popup::is_popup(&element) {
            continue;
        }
        let children = crate::live_tree::children_of(&element);
        let enters_children = reached && flags & RENDER_PATH != 0;
        stack.extend(children.into_iter().rev().map(|child| (child, enters_children)));
    }
}

fn type_name(element: &DependencyObject) -> String {
    type_info(element.type_index()).map_or_else(
        || format!("{:?}", element.type_index()),
        |info| info.name().to_string(),
    )
}

/// Prints before it panics: the C ABI catches panics and would lose the message.
fn report(message: &str) -> ! {
    eprintln!("VISUAL-SYNC {message}");
    panic!("{message}");
}

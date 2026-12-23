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

use std::collections::HashSet;
use std::fmt::Debug;

use uno_base::Strong;
use uno_meta::metadata_api::type_info;
use uno_props::DependencyObject;
use uno_props::visual_sync::{FORCE, SELF, SYNC, peek};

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

/// Panics when an element below one of `roots` has a stale visual after a sync. The exception is
/// an element marked again during the sync, which the next one finds.
pub(crate) fn check_visuals(roots: &[Strong<DependencyObject>]) {
    struct Entry {
        element: Strong<DependencyObject>,
        /// The next sync would synchronise the whole subtree.
        forced: bool,
        /// The next sync would get to this element and look at its flags.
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
        let synced = forced || (reached && flags & (SELF | FORCE) != 0);
        if !synced
            && let Some(Stale { field, expected, actual }) =
                stale_field(&element, (!is_popup).then_some(&children))
        {
            let name = type_name(&element);
            report(&format!(
                "stale visual: {name}.{field} should be {expected} but is {actual}, and nothing \
                 marked the element"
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
        let enters_children = forced || (reached && flags & SYNC != 0);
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

/// Checks that a record walk visits every element that is render-dirty when it starts. It says
/// nothing about afterwards: a record hook may invalidate an element the walk already left.
pub(crate) struct RecordCheck {
    dirty: Vec<Strong<DependencyObject>>,
    visited: HashSet<usize>,
}

impl RecordCheck {
    pub(crate) fn new(roots: &[Strong<DependencyObject>]) -> RecordCheck {
        let mut dirty = Vec::new();
        let mut stack: Vec<Strong<DependencyObject>> = roots.to_vec();
        while let Some(element) = stack.pop() {
            if !crate::popup::is_popup(&element) {
                stack.extend(crate::live_tree::children_of(&element));
            }
            if UIElement::is_render_dirty(&element) {
                dirty.push(element);
            }
        }
        RecordCheck {
            dirty,
            visited: HashSet::new(),
        }
    }

    pub(crate) fn visited(&mut self, element: &DependencyObject) {
        self.visited.insert(std::ptr::from_ref(element) as usize);
    }

    pub(crate) fn finish(self) {
        for element in &self.dirty {
            if !self.visited.contains(&(std::ptr::from_ref::<DependencyObject>(element) as usize)) {
                let name = type_name(element);
                report(&format!("{name} is render-dirty and the record walk did not visit it"));
            }
        }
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

#[cfg(test)]
mod tests {
    use std::ffi::c_void;

    use uno_dispatch::DispatcherQueue;
    use uno_host::HostCallbacks;
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::PROP_UIELEMENT_OPACITY;
    use uno_props::Value;
    use uno_props::visual_sync::take;
    use uno_types::SizeF;

    use super::*;
    use crate::composition_target::prepare_frame;
    use crate::{Canvas, ContentRoot, Panel, UIElementCollection};

    extern "C" fn noop(_: *mut c_void) {}

    /// A canvas with two canvases in it, after two frames.
    fn scene() -> (DispatcherQueue, ContentRoot, [Strong<DependencyObject>; 3]) {
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let root = ContentRoot::new();
        root.set_size(SizeF { width: 100.0, height: 100.0 });
        let [panel, first, second] = [Canvas::create(), Canvas::create(), Canvas::create()];
        let children = Panel::children(&panel).expect("children");
        for child in [&first, &second] {
            UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
        }
        root.set_root_visual(Some(panel.clone())).expect("root visual");
        prepare_frame(&root, 1).expect("frame");
        prepare_frame(&root, 2).expect("frame");
        (queue, root, [panel, first, second])
    }

    #[test]
    #[should_panic(expected = "Canvas.Opacity should be 0.5 but is 1.0")]
    fn an_unmarked_change_panics_with_the_type_and_the_field() {
        let (_queue, root, [panel, first, _]) = scene();
        first
            .set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::F64(0.5))
            .expect("Opacity");
        // As if nothing had marked the change.
        for element in [&first, &panel] {
            take(element, SYNC);
        }
        let _ = prepare_frame(&root, 3);
    }

    #[test]
    fn a_move_inside_the_collection_reorders_the_visuals() {
        let (_queue, root, [panel, first, second]) = scene();
        let children = Panel::children(&panel).expect("children");
        UIElementCollection::move_internal(&children, 0, 1);
        prepare_frame(&root, 3).expect("frame");
        let shown = UIElement::existing_visual(&panel)
            .as_ref()
            .and_then(container_children)
            .expect("children")
            .to_vec();
        let expected = [second, first].map(|child| UIElement::existing_visual(&child).expect("visual"));
        assert!(shown.len() == 2 && shown.iter().zip(&expected).all(|(a, b)| a.same_object(b)));
    }
}

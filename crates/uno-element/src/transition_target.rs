//! `TransitionTarget`: the animated stand-in that keeps a leaving element alive while its
//! delete transition runs (ANIM-03 part 2, D-07, T-04-33).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TransitionTarget.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TransitionRoot.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/LayoutTransition_partial.cpp (AddDeleteThemeTransition unload flow)
//!
//! WinUI's `CTransitionTarget` is an internal layer (it is not a XamlOM public type, so no
//! `Implements:` line): a leaving element is represented by a target that holds it alive and
//! animates its fade-out; the layout manager's `TransitionRoot` renders the target on top of the
//! live tree. This port keeps the same lifetime contract in a smaller shape: a
//! `TransitionTarget` holds a `Strong` for the leaving element and its generated fade-out
//! storyboard, which fades the theme layer of the element (`theme_layer`, the other half of
//! WinUI's class) and not its `Opacity`; the frame pipeline renders its visual alongside the root
//! content, and the target runs the normal leave sequence (`live_tree::leave` + parent unlink) and drops the element
//! when the storyboard completes, when the transition is stopped, or when the root subtree it
//! belongs to leaves the live tree.
//!
//! Lifetime gate: the element is released exactly once. `release_entry` removes the entry from
//! the registry before running the leave sequence, and the completion callback unregisters
//! itself, so a completed storyboard and a root teardown cannot both release the same element.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_anim::{Storyboard, register_completed_callback, unregister_completed_callback};
use uno_base::{Strong, Weak};
use uno_props::DependencyObject;

use crate::routed_event::HandlerToken;
use crate::theme_generator::{
    TA_DELETEFROMGRID_DELETED, TAS_DELETEFROMGRID, ThemeGenerator, ThemeGeneratorHelper,
};
use crate::ui_element::UIElement;

/// One leaving element kept alive by a transition target.
struct TargetEntry {
    token: u64,
    element: Strong<DependencyObject>,
    /// The container the element was leaving; the leave sequence only runs while the element
    /// is still parented there (or nowhere).
    owner: Weak<DependencyObject>,
    storyboard: Strong<DependencyObject>,
    handler: HandlerToken,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static TARGETS: ManuallyDrop<RefCell<Vec<TargetEntry>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
    static NEXT_TOKEN: Cell<u64> = const { Cell::new(1) };
}

fn next_token() -> u64 {
    NEXT_TOKEN.with(|next| {
        let token = next.get();
        next.set(token + 1);
        token
    })
}

fn belongs_to_root(element: &Strong<DependencyObject>, root: &Strong<DependencyObject>) -> bool {
    if element.ptr_eq(root) {
        return true;
    }
    let mut current = element.parent();
    let mut visited = 0usize;
    while let Some(parent) = current {
        if parent.ptr_eq(root) {
            return true;
        }
        visited += 1;
        if visited > 100_000 {
            return false;
        }
        current = parent.parent();
    }
    false
}

/// Runs the normal leave sequence for a released target element: stop the storyboard, leave the
/// live tree and unlink the parent. An element re-parented elsewhere is left alone (WR-02).
fn release_entry(entry: TargetEntry) {
    unregister_completed_callback(&entry.storyboard, entry.handler);
    let _ = Storyboard::stop(&entry.storyboard);
    let still_owned = match (entry.element.parent(), entry.owner.upgrade()) {
        (None, _) => true,
        (Some(parent), Some(owner)) => parent.ptr_eq(&owner),
        (Some(_), None) => false,
    };
    if !still_owned {
        return;
    }
    if crate::live_tree::is_live(&entry.element) {
        crate::live_tree::leave(&entry.element);
    }
    entry.element.set_parent(None);
}

/// `Timeline.Completed` for a leave storyboard: release the element once the fade-out ends.
extern "C" fn on_leave_completed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut uno_props::RoutedEventArgs,
) {
    let token = ctx as usize as u64;
    let entry = TARGETS.with(|targets| {
        let mut targets = targets.borrow_mut();
        let index = targets.iter().position(|entry| entry.token == token)?;
        Some(targets.remove(index))
    });
    if let Some(entry) = entry {
        release_entry(entry);
    }
}

/// Entry points for the internal `TransitionTarget`.
pub struct TransitionTarget;

impl TransitionTarget {
    /// Routes a child removed from a live container through a delete transition when the
    /// container (or the child) declares an `AddDeleteThemeTransition`. Returns `true` when a
    /// target now owns the child's leave sequence; `false` means the caller must leave the
    /// child immediately.
    pub(crate) fn begin_leave(
        owner: &Strong<DependencyObject>,
        child: &Strong<DependencyObject>,
    ) -> bool {
        if !crate::live_tree::is_live(owner) || !crate::live_tree::is_live(child) {
            return false;
        }
        // A child that was never laid out has no visual to fade out.
        if UIElement::layout_slot(child).is_none() {
            return false;
        }
        if crate::layout_transition::find_delete_transition(owner, child).is_none() {
            return false;
        }
        let already_tracked = TARGETS.with(|targets| {
            targets
                .borrow()
                .iter()
                .any(|entry| entry.element.ptr_eq(child))
        });
        if already_tracked {
            return false;
        }

        let storyboard = Storyboard::create();
        let mut helper = ThemeGeneratorHelper::new(
            (0.0, 0.0),
            (0.0, 0.0),
            None,
            Some(child),
            false,
            &storyboard,
        );
        helper.initialize();
        ThemeGenerator::add_timelines(TAS_DELETEFROMGRID, TA_DELETEFROMGRID_DELETED, &mut helper);
        let Some(duration) = Storyboard::duration_seconds(&storyboard) else {
            return false;
        };
        if duration <= 0.0 {
            return false;
        }

        let token = next_token();
        let ctx = std::ptr::without_provenance_mut::<c_void>(token as usize);
        let handler = register_completed_callback(&storyboard, on_leave_completed, ctx, None);
        if Storyboard::begin_with_first_frame(&storyboard).is_err() {
            unregister_completed_callback(&storyboard, handler);
            return false;
        }
        TARGETS.with(|targets| {
            targets.borrow_mut().push(TargetEntry {
                token,
                element: child.clone(),
                owner: owner.downgrade(),
                storyboard,
                handler,
            });
        });
        true
    }

    /// Whether a transition target currently owns `child`'s leave sequence. Read-only: the
    /// registry is only inspected, never mutated.
    pub(crate) fn is_leaving(child: &DependencyObject) -> bool {
        TARGETS.with(|targets| {
            targets
                .borrow()
                .iter()
                .any(|entry| std::ptr::eq(&*entry.element, child))
        })
    }

    /// Cancels the in-flight leave of `child` (it is being re-added): stops its fade-out and
    /// runs the leave sequence now, so the child is a clean detached element the add path can
    /// enter again. Returns whether a target owned the child.
    pub(crate) fn cancel_leave(child: &Strong<DependencyObject>) -> bool {
        let entry = TARGETS.with(|targets| {
            let mut targets = targets.borrow_mut();
            let index = targets.iter().position(|entry| entry.element.ptr_eq(child))?;
            Some(targets.remove(index))
        });
        match entry {
            Some(entry) => {
                release_entry(entry);
                true
            }
            None => false,
        }
    }

    /// The leaving elements currently kept alive by transition targets, in creation order.
    /// `composition_target::frame` renders their visuals on top of the live tree.
    pub(crate) fn active_elements() -> Vec<Strong<DependencyObject>> {
        TARGETS.with(|targets| {
            targets
                .borrow()
                .iter()
                .map(|entry| entry.element.clone())
                .collect()
        })
    }

    /// The number of active transition targets on this thread (test diagnostics).
    pub fn active_count() -> usize {
        TARGETS.with(|targets| targets.borrow().len())
    }

    /// Releases every target whose element is inside the subtree rooted at `root`. Called from
    /// `live_tree::leave` so a root teardown never strands a leaving element (T-04-33).
    pub(crate) fn release_within(root: &Strong<DependencyObject>) {
        let released: Vec<TargetEntry> = TARGETS.with(|targets| {
            let mut targets = targets.borrow_mut();
            let (inside, outside): (Vec<TargetEntry>, Vec<TargetEntry>) = targets
                .drain(..)
                .partition(|entry| belongs_to_root(&entry.element, root));
            *targets = outside;
            inside
        });
        for entry in released {
            release_entry(entry);
        }
    }

    /// Stops and releases every active target (used by tests and teardown diagnostics).
    pub fn release_all() {
        let released: Vec<TargetEntry> =
            TARGETS.with(|targets| std::mem::take(&mut *targets.borrow_mut()));
        for entry in released {
            release_entry(entry);
        }
    }
}

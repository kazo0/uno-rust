---
phase: 04-styling-templating-animation-and-binding
reviewed: 2026-12-17T23:59:00Z
depth: standard
files_reviewed: 13
files_reviewed_list:
  - crates/uno-anim/src/storyboard.rs
  - crates/uno-anim/tests/storyboard.rs
  - crates/uno-binding/src/binding_expression.rs
  - crates/uno-binding/tests/binding_expression.rs
  - crates/uno-element/src/theme_animations.rs
  - crates/uno-element/src/transition_target.rs
  - crates/uno-element/src/ui_element_collection.rs
  - crates/uno-element/tests/layout_transitions.rs
  - crates/uno-element/tests/state_change.rs
  - crates/uno-element/tests/theme_animations.rs
  - crates/uno-props/src/dependency_object.rs
  - crates/uno-styling/src/theme_resource.rs
  - size-budget.toml
findings:
  critical: 0
  warning: 2
  info: 4
  total: 6
  necessity: 1
status: issues_found
---

# Phase 4: Code Review Report (gap-closure re-review)

**Reviewed:** 2026-12-17T23:59:00Z
**Depth:** standard
**Files Reviewed:** 13
**Status:** issues_found

## Summary

This is an incremental re-review of the gap-closure fixes (plans 04-15 to 04-18) for CR-01 and
WR-01 to WR-05 from `04-REVIEW.md`, against `7abe7d09..HEAD`. I traced each fix and its callers
(`theming.rs` listener registry, `expression.rs`/`drain_owned` drop paths, `refcount.rs`
upgrade-during-release, `ThemeAnimationBase::begin_on/stop`, `time_manager` add/remove, and the
`UIElementCollection` mutators). I also ran the regression suites, and they all pass:
`uno-anim --test storyboard` 33/33, `uno-binding --test binding_expression` 23/23,
`uno-element --test layout_transitions/state_change/theme_animations` 16/16, 6/6, 52/52.

How each original finding was resolved:

- **CR-01: fixed correctly.** The token returned by `register_theme_changed_listener` is now
  stored as `listener_token` and used for unregistering (`theme_resource.rs:304-318, 350`). No
  other path registers a listener for an animated binding. The regression test pushes the
  animated counter past every listener token the part holds.
- **WR-01: fixed.** `Drop` runs `disconnect()`. The owner of the DataContext observer is now
  recorded as a `Weak` (`binding_expression.rs:137, 339, 342-354`), so unregistering no longer
  depends on the current tree position. That also fixes a latent bug: on re-enter under a new
  parent, the old code unregistered from the new parent. Drop is borrow-safe:
  - during `drain_owned` the target's strong count is 0, so `target.upgrade()` returns `None`;
  - `detach_expression` and `set_expression` drop with no map borrow held.
- **WR-02: fixed, but the fix adds a new defect.** See WR-01 below.
- **WR-03: fixed.** Dead links are pruned when the next link is pushed, so the list stays
  bounded. Each handler record lives on the storyboard and dies with it.
- **WR-04: fixed for non-timeline objects.** A `DoubleAnimation` passed to the Storyboard-only
  entry points is still accepted. See WR-02 below.
- **WR-05: fixed.** On the error path, `remove_timeline` clears `in_time_manager` and the
  `TIMELINES` entry, so no frame request is needed.

## Structural Findings (fallow)

No structural pre-pass was provided with this review request.

## Narrative Findings (AI reviewer)

## Warnings

### WR-01: Cancelling a leave inside `check_child` runs before validation finishes, so a refused add still tears down the leaving child

**File:** `crates/uno-element/src/ui_element_collection.rs:155-165` (callers `append` 182-183, `insert_at` 202-203, `set_at` 223-224, `replace_all` 314-320)
**Issue:** `check_child` is documented as validating "before any mutation" (lines 142-143), and
`replace_all` promises "every value is validated before any existing parent is cleared" (line
306). The WR-02 fix put `TransitionTarget::cancel_leave(child)` inside `check_child`, before
the remaining checks. `cancel_leave` is not a check. It removes the target entry and stops the
fade-out storyboard, which restores the base opacity. It also runs `live_tree::leave`, which
queues Unloaded, clears `IN_LIVE_TREE`, runs `on_leave_all`, and unapplies the implicit style.
Finally it clears the parent link. All of this happens even when the add is then refused:

- `Cycle` in `check_child` itself, at line 163;
- `NoDispatcherQueue` from `check_live_owner`, which every mutator calls after `check_child`;
- in `replace_all`, a later item that fails `check_child`, or the duplicate check at line 316.
  Earlier leaving items have already been cancelled by then.

The app gets an `Err`, but the element it tried to add has been cut out of its delete
transition: no fade-out, Unloaded raised, and no longer owned by anyone. That contradicts the
"validate first" contract the callers rely on.
**Fix:** Keep `check_child` free of side effects. Treat a child held by a transition target as
unparented for validation, and cancel the leave only once the mutation is committed:

```rust
// check_child
let leaving = crate::transition_target::TransitionTarget::is_leaving(child); // new: TARGETS lookup, no mutation
if child.parent().is_some() && !leaving {
    return Err(CollectionError::AlreadyParented);
}
// ... cycle check unchanged ...

// append / insert_at / set_at, after check_live_owner(...)?:
crate::transition_target::TransitionTarget::cancel_leave(&child);
child.set_parent(Some(&owner));

// replace_all: cancel every checked child's leave only after the whole `items` loop and the
// duplicate check have passed.
```

Add a regression test: re-adding a leaving child into its own descendant must return `Cycle`,
and `TransitionTarget::active_count()` must still be 1.

### WR-02: `require_timeline` accepts any timeline kind on Storyboard-only entry points

**File:** `crates/uno-anim/src/storyboard.rs:372-379` (used by `add_child`/`remove_child`/`begin`/`stop`/`pause`/`resume`/`seek*`/`skip_to_fill`/`complete`)
**Issue:** The WR-04 fix checks `timeline::is_timeline(object)`, which is true for every
`TimelineState` owner: `DoubleAnimation`, `ColorAnimation`, `PointAnimation`, the key-frame
animations, and `Storyboard`. In WinUI these entry points exist only on `Storyboard`, so a
non-Storyboard argument is a type error. Here it is silently accepted, and the timing state
goes wrong:

- `Storyboard::add_child(&double_animation, &child)` succeeds. `parallel_timeline::add_child`
  pushes `child` into the animation's `children` and sets its timing parent and tree parent to
  the animation. Nothing ever ticks that child. Because `timing_parent` is now set, the child is
  also refused by every real storyboard (`InvalidArgument`) until someone happens to call
  `remove_child` on the animation.
- `Storyboard::begin(&double_animation)` enrolls a bare animation as a top-level timeline. Its
  `on_begin` never runs, so no target is resolved. It ticks to completion and raises Completed
  without animating anything.

No panic, but this is the state corruption the original finding asked to refuse with
`E_INVALIDARG`.
**Fix:** Check the kind, not just that the object is a timeline:

```rust
fn require_storyboard(object: &DependencyObject) -> Result<(), StoryboardError> {
    if timeline::is_timeline(object) && timeline::kind(object) == TimelineKind::Storyboard {
        Ok(())
    } else {
        Err(StoryboardError::InvalidArgument)
    }
}
```

Use it for the group and Storyboard-control entry points. Keep `is_timeline` only for the
attached-property setters (`set_target`, `set_target_name`, `set_target_property`,
`set_target_property_index`), which are valid on any timeline. Extend
`non_timeline_object_is_refused_without_panic` to pass a `DoubleAnimation`.

## Info

### IN-01: Impossible-state guard: the `still_owned` check in `release_entry`

**File:** `crates/uno-element/src/transition_target.rs:81-91`
**Category:** necessity
**Issue:** The completion path now skips teardown when the element has been re-parented. Every
path that can re-parent a leaving element already removes the target entry first or refuses
the add:

- `UIElementCollection::check_child` calls `cancel_leave` (`ui_element_collection.rs:157`);
- `ContentControl` and `ContentPresenter` content goes through `validate_content`, which returns
  `AlreadyParented` (`content_control.rs:100-105`, `content_presenter.rs:137`);
- the internal `set_parent(Some(..))` sites only parent freshly created objects (template
  roots, generated panels, grid definitions, inlines).

So `still_owned == false` looks unreachable, but proving it needs a judgment about every
internal `set_parent` site, which is why this is Info. Keep it as defence in depth if
preferred, and add a comment naming the invariant.
**Fix:** Either remove the branch and add a `debug_assert!` that the parent is `None` or the
recorded owner, or keep it and add a comment saying it only guards future re-parenting paths
that bypass `cancel_leave`.

### IN-02: Leaving elements are accepted by `UIElementCollection` but refused as `Content`

**File:** `crates/uno-element/src/ui_element_collection.rs:155-157` vs `crates/uno-element/src/content_control.rs:100-105`
**Issue:** After WR-02, an element still fading out can be re-added to any panel. Setting the
same element as `ContentControl.Content` or `ContentPresenter.Content` still fails with
`AlreadyParented`, because its parent link still names the old panel. That is inconsistent
behaviour for the same element state.
**Fix:** In `validate_content`, call `TransitionTarget::cancel_leave` (or apply the
`is_leaving` exemption from WR-01) when the content element is owned by a transition target,
or document the asymmetry.

### IN-03: Test-only diagnostics are unconditional public API on core types

**File:** `crates/uno-props/src/dependency_object.rs:335-342`, `crates/uno-element/src/theme_animations.rs:410-415`
**Issue:** `DependencyObject::property_changed_callback_count` and
`PointerUpThemeAnimation::pending_link_count` are documented as "Test diagnostics", but they are
plain `pub` functions on production types. That widens the public surface the ABI generator and
callers can see, and it goes against the binary-size rules.
**Fix:** Put them behind `#[cfg(any(test, feature = "test-diagnostics"))]` (or `#[doc(hidden)]`
at minimum), and enable the feature from the integration tests' dev-dependency.

### IN-04: The size-budget rationale misstates the delta, and the budget has zero headroom

**File:** `size-budget.toml:10-12`
**Issue:** The comment says "+209,920 bytes". Against the previous `max_bytes` (3,801,088) the
increase is +211,456, and against the previous measurement (3,735,552) it is +276,992. The
+209,920 figure is the delta to the superseded 4,011,008 G-01 value, not to anything in this
file. `max_bytes` also equals the measured size exactly, so any one-byte growth, including
linker non-determinism, turns the check red. That is a decision the owner made knowingly, but
it is worth stating.
**Fix:** Correct the delta to "+211,456 bytes over the previous max_bytes". If exact pinning is
not intended as a tripwire, say so in the comment.

---

_Reviewed: 2026-12-17T23:59:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

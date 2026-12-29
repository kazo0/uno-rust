---
phase: 04-styling-templating-animation-and-binding
reviewed: 2026-12-17T23:15:00Z
depth: standard
files_reviewed: 118
files_reviewed_list:
  - crates/uno-anim/src/animation.rs
  - crates/uno-anim/src/color_animation.rs
  - crates/uno-anim/src/double_animation.rs
  - crates/uno-anim/src/easing_functions.rs
  - crates/uno-anim/src/key_frame.rs
  - crates/uno-anim/src/key_frame_collection.rs
  - crates/uno-anim/src/key_spline.rs
  - crates/uno-anim/src/lib.rs
  - crates/uno-anim/src/object_animation_using_key_frames.rs
  - crates/uno-anim/src/parallel_timeline.rs
  - crates/uno-anim/src/point_animation.rs
  - crates/uno-anim/src/storyboard.rs
  - crates/uno-anim/src/time_manager.rs
  - crates/uno-anim/src/timeline.rs
  - crates/uno-base/src/refcount.rs
  - crates/uno-binding/src/bindable_object.rs
  - crates/uno-binding/src/binding.rs
  - crates/uno-binding/src/binding_expression.rs
  - crates/uno-binding/src/binding_operations.rs
  - crates/uno-binding/src/default_value_converter.rs
  - crates/uno-binding/src/dynamic_value_converter.rs
  - crates/uno-binding/src/external_object_reference.rs
  - crates/uno-binding/src/lib.rs
  - crates/uno-binding/src/property_path_listener.rs
  - crates/uno-binding/src/property_path_parser.rs
  - crates/uno-binding/src/property_path_step.rs
  - crates/uno-binding/src/relative_source.rs
  - crates/uno-capi/src/exports.rs
  - crates/uno-element/src/activation.rs
  - crates/uno-element/src/adaptive_trigger.rs
  - crates/uno-element/src/border.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/content_control.rs
  - crates/uno-element/src/content_presenter.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/control.rs
  - crates/uno-element/src/control_template.rs
  - crates/uno-element/src/data_template.rs
  - crates/uno-element/src/data_template_selector.rs
  - crates/uno-element/src/dependency_object_collection.rs
  - crates/uno-element/src/dynamic_transition_storyboard_generator.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/framework_template.rs
  - crates/uno-element/src/gradient_stop_collection.rs
  - crates/uno-element/src/grid_definitions.rs
  - crates/uno-element/src/group_style.rs
  - crates/uno-element/src/inline_collection.rs
  - crates/uno-element/src/item_collection.rs
  - crates/uno-element/src/items_control.rs
  - crates/uno-element/src/items_panel_template.rs
  - crates/uno-element/src/items_presenter.rs
  - crates/uno-element/src/layout_manager.rs
  - crates/uno-element/src/layout_transition.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/namescope/mod.rs
  - crates/uno-element/src/observable_vector.rs
  - crates/uno-element/src/panel.rs
  - crates/uno-element/src/routed_event.rs
  - crates/uno-element/src/routed_event_args.rs
  - crates/uno-element/src/simple_transitions.rs
  - crates/uno-element/src/state_trigger.rs
  - crates/uno-element/src/state_trigger_base.rs
  - crates/uno-element/src/style_selector.rs
  - crates/uno-element/src/template_binding_expression.rs
  - crates/uno-element/src/theme_animation_base.rs
  - crates/uno-element/src/theme_animations.rs
  - crates/uno-element/src/theme_generator.rs
  - crates/uno-element/src/tool_tip_template_settings.rs
  - crates/uno-element/src/transform_group.rs
  - crates/uno-element/src/transition.rs
  - crates/uno-element/src/transition_collection.rs
  - crates/uno-element/src/transition_target.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/ui_element_collection.rs
  - crates/uno-element/src/user_control.rs
  - crates/uno-element/src/viewbox.rs
  - crates/uno-element/src/visual_state.rs
  - crates/uno-element/src/visual_state_group.rs
  - crates/uno-element/src/visual_state_manager.rs
  - crates/uno-element/src/visual_transition.rs
  - crates/uno-element/src/visual_tree_helper.rs
  - crates/uno-host-headless/src/headless_host.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-props/src/class_vtable.rs
  - crates/uno-props/src/collection.rs
  - crates/uno-props/src/dependency_object.rs
  - crates/uno-props/src/diagnostics.rs
  - crates/uno-props/src/events.rs
  - crates/uno-props/src/expression.rs
  - crates/uno-props/src/lib.rs
  - crates/uno-props/src/namescope/mod.rs
  - crates/uno-props/src/namescope/name_scope_root.rs
  - crates/uno-props/src/namescope/name_scope_table.rs
  - crates/uno-props/src/namescope/name_scope_table_entry.rs
  - crates/uno-props/src/namescope/standard_name_scope_table.rs
  - crates/uno-props/src/namescope/template_name_scope_table.rs
  - crates/uno-props/src/namescope/template_namescope.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-props/src/theming.rs
  - crates/uno-props/src/value.rs
  - crates/uno-styling/src/application.rs
  - crates/uno-styling/src/debug_settings.rs
  - crates/uno-styling/src/default_styles.rs
  - crates/uno-styling/src/framework_theming.rs
  - crates/uno-styling/src/lib.rs
  - crates/uno-styling/src/resource_dictionary.rs
  - crates/uno-styling/src/resource_resolver.rs
  - crates/uno-styling/src/scoped_resources.rs
  - crates/uno-styling/src/setter.rs
  - crates/uno-styling/src/setter_base_collection.rs
  - crates/uno-styling/src/style.rs
  - crates/uno-styling/src/theme_resource.rs
  - crates/uno-types/src/lib.rs
  - crates/uno-types/src/repeat_behavior.rs
  - crates/uno-types/src/types.rs
  - tools/api-gen/src/lib.rs
findings:
  critical: 1
  warning: 6
  info: 4
  total: 11
  necessity: 0
status: issues_found
---

# Phase 4: Code Review Report

**Reviewed:** 2026-12-17T23:15:00Z
**Depth:** standard
**Files Reviewed:** 118 (of 112 src files in the supplied list; 6 additional changed src files discovered and reviewed, see WR-06)
**Status:** issues_found

## Structural Findings (fallow)

No structural pre-pass was provided with this review request.

## Narrative Findings (AI reviewer)

### Scope and coverage

The supplied file list (140 entries) was prioritized as instructed: full reads of the
highest-risk paths — the property system and expression map (`uno-props`), the whole
`uno-binding` pipeline, the `uno-anim` timing engine (timeline/time manager/storyboard/
key frames/theme generator handoff), VSM/GoToState, transition targets and layout
transitions, items control sync, styling (style/setters/resources/theme resources/
application), live tree/event manager/ContentPresenter/ContentControl — plus a
panic-pattern and borrow-discipline scan (`unwrap/expect/panic/unreachable/todo`) across
all remaining scoped source files. Hosts, `uno-capi`, `api-gen`, `uno-base/refcount` and
the remaining element files (border, panel, viewbox, grid definitions, collections,
transform group, brushes) were reviewed at scan depth only. Deliberate WinUI-fidelity
choices documented in 04-CONTEXT/04-RESEARCH/plan summaries (permissive diagnostics D-06,
runtime `RequestedTheme` set D-13, template-member resource walk stopping at the templated
parent, Uno key-frame ordering over WinUI's selection sort, the PVL table substitutions)
were not flagged.

The overall quality of this phase is high: the borrow discipline (snapshot-then-callout)
is consistently applied, the timing tree is a careful port, and the re-entrancy guards
(items sync queue, listener pending queue, vector dispatch queue) are well designed. The
findings below are the defects that survived tracing.

## Critical Issues

### CR-01: Animated ThemeResource binding unregisters the wrong theme listener (token-counter mismatch)

**File:** `crates/uno-styling/src/theme_resource.rs:301-347` (with `crates/uno-props/src/theming.rs:129-156`)
**Issue:** `set_theme_resource_animated` registers a theme-changed listener with
`theming::register_theme_changed_listener(object, animated_theme_changed, token_ptr)` and
**discards the token that call returns** (which comes from `NEXT_THEME_TOKEN` in
`theming.rs`). It stores its own counter's value (`next_animated_token()`, from
`NEXT_ANIMATED_TOKEN` in `theme_resource.rs`) in the `AnimatedBinding`. When
`clear_theme_resource_animated` later runs
`theming::unregister_theme_changed_listener(object, binding.token)`, it removes whatever
listener happens to hold that number from the **theme** counter — which is a different
listener. Every `FrameworkElement` registers two listeners from that counter at creation
(`framework_element.rs:160-169`: the pre-order `ActualTheme` writer and the post-walk
`ActualThemeChanged` raiser), so the counters drift immediately and collisions are
routine.

Consequences, both on a primary path (`clear_theme_resource_animated` runs from VSM
`clear_setters` on **every** `GoToState` that replaces a `{ThemeResource}`-valued state
setter, `visual_state_manager.rs:638-640`):

1. An arbitrary element's `ActualTheme`/`ActualThemeChanged` listener is silently
   unregistered — that element stops updating its `ActualTheme` and stops raising
   `ActualThemeChanged` on theme flips (success criterion 2's observable surface).
2. The animated binding's real listener is never unregistered; the dead entry stays in
   the object's listener list forever (inert after the binding is removed, since the
   callback's registry lookup fails, but never reclaimed).

**Fix:** Capture and store the token returned by the registration call, and unregister
with it:

```rust
let token = next_animated_token();
ANIMATED_BINDINGS.with(|bindings| { /* push AnimatedBinding { token, .. } */ });
let listener_token = theming::register_theme_changed_listener(
    object,
    animated_theme_changed,
    std::ptr::without_provenance_mut(token as usize),
);
with_data_or_side_table(object, |b| b.listener_token = listener_token); // or add the field to AnimatedBinding
```

and in `clear_theme_resource_animated`:

```rust
theming::unregister_theme_changed_listener(object, binding.listener_token);
```

(Alternatively, thread the binding token through `register_theme_changed_listener` as an
explicit id, but then both counters must be unified so ids are globally unique.)

## Warnings

### WR-01: BindingExpression drop path never unregisters observers owned by other objects

**File:** `crates/uno-binding/src/binding_expression.rs:325-349, 637-643` (with `crates/uno-props/src/dependency_object.rs:339-366`)
**Issue:** `BindingExpression::Drop` only removes the expression from the thread-local
registry; it does not run `disconnect()`. When the bound target is dropped,
`DependencyObject::drain_owned` drops the expression map without calling `on_detach`
(`dependency_object.rs:361-362`). For the common observers this is fine (they are
registered on the target itself and die with it), but a binding on the `DataContext`
property registers its DataContext observer on the target's **parent**
(`data_context_owner`, `binding_expression.rs:311-323`). If that child is later removed
and released, the parent keeps a registered observer pointing at a dead expression id
forever: the callback no-ops (registry lookup fails) but the entry is never removed, so a
long-lived parent accumulates one dead observer per removed bound child — unbounded
observer-list growth in churny trees (ItemsControl regeneration is exactly this shape via
the DisplayMemberPath binding, `items_control.rs:593-603`).
**Fix:** In `Drop for BindingExpression`, run the same cleanup as `on_detach` (call
`self.disconnect()` before removing the registry entry), or have `drain_owned` call
`on_detach` on every expression it drops instead of dropping them silently.

### WR-02: TransitionTarget release tears down a re-added child when an old delete transition completes

**File:** `crates/uno-element/src/transition_target.rs:78-102, 112-169` (call site `crates/uno-element/src/ui_element_collection.rs:67-81`)
**Issue:** When a child is removed from a live panel with an `AddDeleteThemeTransition`,
`begin_leave` returns true and the child **keeps its parent link and live status**; the
target owns its leave. If the application re-adds the same element to a panel before the
fade-out completes (a normal list refresh pattern: remove + re-insert), the re-add
succeeds — but when the old storyboard completes, `release_entry` runs
`live_tree::leave(&entry.element)` (the element is live in its *new* home) and
`entry.element.set_parent(None)`, ripping the element out of its new parent and leaving
it dead. WinUI's `CTransitionTarget` cancels/skips the release when the element has been
re-parented (the leave sequence only runs for elements the target still owns).
**Fix:** Record the owner at `begin_leave` time (the parent the child had), and in
`release_entry` only run the leave/unlink when `entry.element.parent()` is still that
recorded owner (or `None`); skip the teardown (just unregister + stop the storyboard)
when the element was re-parented.

### WR-03: PointerUp completion links and handler records leak on every stopped/interrupted run

**File:** `crates/uno-element/src/theme_animations.rs:414-487` (with `crates/uno-element/src/theme_animation_base.rs:170-181`)
**Issue:** `pointer_up_timelines` pushes a `(token, Weak)` entry into `POINTER_UP_LINKS`
and registers a Completed callback for every generated storyboard. The link entry is
removed only in `pointer_up_completed`. But Completed never fires on `Stop`
(`timeline.rs:736-737` documents this), so every `ThemeAnimationBase::stop`, every
handoff stop in `begin_on` (`theme_animation_base.rs:162-166`), every failed `Begin`, and
every dropped-before-completion run leaves one `POINTER_UP_LINKS` entry and one handler
record on the (dropped) storyboard alive in the thread-local forever. An interactive app
doing repeated pointer-down/up tilts accumulates these without bound. (The same pattern
in the VSM's `PENDING_LINKS` is cleaned up on both cancel and finish — only group-death
mid-transition leaks there; `visual_state_manager.rs:443-482` — the PointerUp path has no
cleanup at all on the stop path.)
**Fix:** Take the link bookkeeping out of the timeline generator: have
`ThemeAnimationBase::stop`/`begin_on` remove the current run's completion link and
unregister its handler (store the handler token in `ThemeAnimationState` alongside the
storyboard), and prune dead weak entries on push.

### WR-04: Public Storyboard entry points panic on non-timeline objects

**File:** `crates/uno-anim/src/timeline.rs:224-231` (reached from `crates/uno-anim/src/storyboard.rs:136-181, 184-330`)
**Issue:** `with_state` ends in `.expect("object is a uno-anim timeline")`. Most public
entry points guard it (`add_child` checks `is_timeline`), but `Storyboard::set_target`,
`set_target_property_index`, `begin`, `stop`, `pause`, `resume`, `seek`,
`seek_aligned_to_last_tick`, `skip_to_fill`, `complete`, `get_current_state`,
`get_current_time` and `is_paused` take `&Strong<DependencyObject>` and panic if handed
any non-`uno-anim` dependency object — app-supplied input, exactly the class the phase
brief says must never panic. (`VisualStateManager::start_storyboard` swallows begin
errors with `let _ =`, so a template author putting a non-timeline child under a state
storyboard turns this into a process panic on `GoToState`.)
**Fix:** Return `StoryboardError::InvalidArgument` (or a `MustBeTimeline` variant) from
these entry points when `timeline::is_timeline(object)` is false, mirroring the existing
`add_child` check, instead of relying on the `expect`.

### WR-05: A failed Storyboard.Begin leaves the storyboard enrolled in the time manager with no frame requested

**File:** `crates/uno-anim/src/storyboard.rs:355-394`
**Issue:** `begin_private` calls `time_manager::add_timeline(storyboard)` first. If a
child begin then fails, the error path sets `is_stopped`/`completed_fired` and returns
`Err` — but never calls `remove_timeline` and never requests a frame
(`request_additional_frame(0.0)` sits after the success path only). The storyboard stays
in `TIMELINES` (with `in_time_manager = true`) until some *other* frame request happens
to tick; a hostile/buggy first Begin on an otherwise idle tree leaves a stopped timeline
in the manager indefinitely, and `has_active_timelines()` reports true.
**Fix:** On the error path, run the same cleanup as `stop_private` (or call it directly):
`time_manager::remove_timeline(storyboard)` plus a frame request, so the manager never
holds a storyboard whose begin failed.

### WR-06: Review scope gap — the supplied file list omitted 10 changed files in crates/uno-binding

**File:** (process finding; `git diff --name-only a9494601..HEAD -- crates/uno-binding/`)
**Issue:** The workflow's file list contained only 6 of `uno-binding`'s 12 source files.
`binding.rs`, `binding_expression.rs`, `binding_operations.rs`,
`default_value_converter.rs`, `dynamic_value_converter.rs` and `relative_source.rs` — the
entire binding-expression pipeline, i.e. one of the phase's named highest-risk paths —
plus 4 test files changed in the diff range (commits 9989011, 6111a29, aec0c18) but were
absent from the list. They were reviewed anyway for this report (CR-01's neighbour path
and WR-01 are in those files). Any downstream re-review (`--auto`) keyed on this list
will silently skip the binding expression engine.
**Fix:** Regenerate the review file list from the diff range (union of
`git diff --name-only a9494601..HEAD` filtered by the scope rules), not from a partial
enumeration; this review's `files_reviewed_list` above already includes the missing
files.

## Info

### IN-01: Timing-parent link reuses the visual-tree parent slot

**File:** `crates/uno-element/src/parallel_timeline.rs:33-34, 49-50`
**Issue:** `add_child`/`remove_child` set the timeline child's `DependencyObject::parent`
(the single weak parent slot the tree, inherited-property and theme machinery share) to
the storyboard group. This triggers inherited-property propagation machinery on timeline
nesting and lets `parent()`-based walks (resource resolver, `find_independent_animation_targets`
' element walk) traverse into timing trees. No correctness break was found (timelines set
no inherited properties and have no `for_each_child`), but the two relationships are
semantically different in WinUI (`m_timingParent` vs the tree parent).
**Fix:** If a future phase needs `parent()` to mean only the visual tree, give
`TimelineState::timing_parent` its own slot and stop calling `set_parent` here; harmless
to leave until then, but worth a comment at the `set_parent` call naming the conflation.

### IN-02: ItemsControl sync deletes any items-host panel child it did not generate

**File:** `crates/uno-element/src/items_control.rs:469-477`
**Issue:** `place_containers` removes every panel child that is not one of the control's
generated containers. Application code that added a decorator child directly to the
`ItemsPanelRoot` loses it on the next items change. WinUI's generator also owns the
panel, so this is defensible fidelity; flagging it because the deletion is silent (no
diagnostic even in strict mode).
**Fix:** Record a `DiagnosticKind` entry in strict mode when a non-generated child is
removed, or document the ownership rule on `ItemsControl::items_panel_root`.

### IN-03: Default content text formatting diverges from .NET in extreme values

**File:** `crates/uno-element/src/content_presenter.rs:221-235`
**Issue:** `content_text` uses Rust's `Display` for `F64`. Rust never uses exponent
notation (`1e-10` prints `0.0000000001`) while .NET's invariant `double.ToString()`
prints `1E-10`; very small/large doubles produce different default `TextBlock` text than
WinUI/Uno. Ordinary values match.
**Fix:** If pixel/text parity for extreme doubles ever matters, format with an explicit
.NET-compatible rule (shortest round-trip with .NET's exponent thresholds); otherwise
note it as a known deviation.

### IN-04: Duplicated `DEPENDENCY_OBJECT_VTABLE` statics across four styling/binding files

**File:** `crates/uno-styling/src/style.rs:112-115`, `crates/uno-styling/src/theme_resource.rs:46-49`, `crates/uno-binding/src/binding.rs:32-35`, `crates/uno-binding/src/relative_source.rs:18-21`
**Issue:** Four crates/files each define an identical private `static
DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable { type_index: TypeIndex(TYPE_DEPENDENCYOBJECT), ..ClassVTable::EMPTY }`. Each is 3 lines and the duplication is harmless at
runtime, but a shared `uno_props::DEPENDENCY_OBJECT_VTABLE` export would remove four
copies and one future drift risk (e.g. if the base vtable ever gains a hook).
**Fix:** Export the base vtable from `uno-props` (it already owns `ClassVTable`) and
reference it from the four sites.

## Summary

Deep-read coverage: property system + expression map, the full binding pipeline
(including the 6 files missing from the supplied list), the animation timing engine,
VSM/GoToState and state triggers, transition targets and layout transitions, items
control, styling/resources/theme resources, template application
(Control/ContentControl/ContentPresenter/FrameworkTemplate/TemplateBinding), live
tree/event manager, theme generator and the non-layout transitions. Everything else in
scope was pattern-scanned (panics, `unwrap/expect`, dangerous calls, dead code); no
hardcoded secrets, no `unsafe` outside the allowed crates, no empty catch/`let _ =`
swallowing on paths that need errors (the `let _ =` uses match WinUI's `IGNOREHR`
semantics and are commented as such).

The one Critical finding (CR-01) is a token-counter mismatch that corrupts the theme
listener registry through the VSM's theme-resource setter path — it must be fixed before
the phase's theme-flip success criterion can be trusted. The warnings are concentrated in
exactly the areas the brief predicted: token-link registries whose cleanup paths miss
stop/drop (WR-01, WR-03), transition target lifetime on re-add (WR-02), and panic
exposure on app-supplied timeline objects (WR-04). WR-06 is a process defect in the
review scoping itself and should be corrected before any automated re-review.

Necessity (#4100): no necessity findings — the guarded states in this phase's code were
all reachable (the few "ponytail:"-marked simplifications carry named ceilings and
upgrade paths, and nothing defended a state provably impossible in this stack).

---

_Reviewed: 2026-12-17T23:15:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

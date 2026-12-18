---
phase: quick-261217-vot
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/uno-element/src/transition_target.rs
  - crates/uno-element/src/ui_element_collection.rs
  - crates/uno-element/tests/layout_transitions.rs
  - crates/uno-anim/src/storyboard.rs
  - crates/uno-anim/tests/storyboard.rs
autonomous: true
requirements: [04-REVIEW-GAP-WR-01, 04-REVIEW-GAP-WR-02]

estimate:
  tokens: 45000
  raw_tokens: 45000
  tasks: 2
  confidence: low

must_haves:
  truths:
    - "UIElementCollection::check_child has no side effects: a refused add (Cycle, NoDispatcherQueue, TypeMismatch, replace_all duplicate) leaves a leaving child's delete transition running (TransitionTarget::active_count() unchanged)"
    - "A leaving child (parent link still names its old panel) still passes validation and can be re-added; its leave is cancelled only after the add commits, in append, insert_at, set_at and replace_all"
    - "Storyboard group and control entry points (add_child, remove_child, begin, stop, pause, resume, seek, seek_aligned_to_last_tick, skip_to_fill, begin_with_first_frame, complete) return InvalidArgument for a DoubleAnimation"
    - "Attached-property setters (set_target, set_target_name, set_target_property) still accept any timeline, including a DoubleAnimation"
    - "Existing uno-element and uno-anim test suites stay green"
  artifacts:
    - path: crates/uno-element/src/transition_target.rs
      provides: "TransitionTarget::is_leaving (read-only TARGETS lookup)"
    - path: crates/uno-element/src/ui_element_collection.rs
      provides: "side-effect-free check_child; cancel_leave after commit in every add path"
    - path: crates/uno-anim/src/storyboard.rs
      provides: "require_storyboard kind check"
  key_links:
    - from: crates/uno-element/src/ui_element_collection.rs
      to: crates/uno-element/src/transition_target.rs
      via: "check_child calls is_leaving; append/insert_at/set_at/replace_all call cancel_leave after check_live_owner"
    - from: crates/uno-anim/src/storyboard.rs
      to: crates/uno-anim/src/timeline.rs
      via: "require_storyboard uses timeline::is_timeline + timeline::kind == TimelineKind::Storyboard"
---

<objective>
Fix the two warnings in `.planning/phases/04-styling-templating-animation-and-binding/04-REVIEW-GAP.md`:

- WR-01: `UIElementCollection::check_child` calls `TransitionTarget::cancel_leave` before validation finishes, so a refused add still tears down a leaving child (Unloaded raised, fade-out stopped, parent cleared).
- WR-02: `Storyboard`'s `require_timeline` accepts any timeline kind, so `Storyboard::add_child(&double_animation, ..)` and `Storyboard::begin(&double_animation)` succeed and corrupt timing state.

Each fix ships with a regression test that fails before it.

Output: two atomic commits (one per warning), plus the quick SUMMARY.
</objective>

<execution_context>
@~/.claude-personal/gsd-core/workflows/execute-plan.md
@~/.claude-personal/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@.planning/phases/04-styling-templating-animation-and-binding/04-REVIEW-GAP.md
@crates/uno-element/src/ui_element_collection.rs
@crates/uno-element/src/transition_target.rs
@crates/uno-anim/src/storyboard.rs

Environment: `cargo` is at `$HOME/.cargo/bin` (prepend it to PATH). Skia-dependent tests (all of `uno-element --test layout_transitions`) need
`UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`.

Facts gathered at planning time (HEAD 371ec61):
- `check_child` (ui_element_collection.rs ~144-167) calls `cancel_leave(child)` at line 157, before the `AlreadyParented` and `Cycle` checks.
- Callers: `append` (182), `insert_at` (202), `set_at` (223) each do `check_child` -> `check_live_owner` -> `child.set_parent(Some(&owner))`. `replace_all` (307-337) calls `check_child` per item, then a duplicate check, then detaches existing children, then sets parents.
- `TransitionTarget::cancel_leave` (transition_target.rs:187) is `pub(crate)`; entries live in the thread-local `TARGETS: RefCell<Vec<TargetEntry>>`, each with an `element` field. `active_count()` is the public test diagnostic.
- `require_timeline` (storyboard.rs:373) is called 14 times. `timeline::kind` is `pub(crate)` and `TimelineKind` derives `PartialEq`.
- Internal callers of the Storyboard-only entry points in `uno-element` (simple_transitions, theme_generator, dynamic_transition_storyboard_generator, layout_transition, transition_target, theme_animation_base, visual_state_manager) all pass objects from `Storyboard::create`; the full `uno-element` test run in Task 2 confirms none passes a bare animation.
- Test patterns: `crates/uno-element/tests/layout_transitions.rs` has `add_delete_fixture` and `assert_readd_survives_old_leave` (lines ~560-633); `crates/uno-anim/tests/storyboard.rs` has `non_timeline_object_is_refused_without_panic` (line ~698) and uses `DoubleAnimation::create()`.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: WR-01 - make check_child side-effect free; cancel the leave only after the add commits</name>
  <files>crates/uno-element/src/transition_target.rs, crates/uno-element/src/ui_element_collection.rs, crates/uno-element/tests/layout_transitions.rs</files>
  <behavior>
    - Test A (cycle): a leaving child that has a descendant panel, re-added into that descendant's `Panel::children` via `UIElementCollection::append`, returns `Err(CollectionError::Cycle)` and `TransitionTarget::active_count()` is still 1 afterwards; the child's parent link is unchanged (still the old panel).
    - Test B (replace_all): `UIElementCollection::replace_all` on another panel's children with `[leaving_child, leaving_child]` returns `Err(CollectionError::AlreadyParented)` (duplicate check) and `active_count()` is still 1. A second call with `[leaving_child, Value that is not a UIElement]` (e.g. a brush from `red_brush()`) returns `Err(CollectionError::TypeMismatch)` and `active_count()` is still 1.
    - Test C (replace_all success): `replace_all` with `[leaving_child]` succeeds, the child's parent is the new owner, and `active_count()` drops to 0.
    - Existing `readd_during_delete_transition_keeps_child_in_new_parent` and `readd_to_other_panel_during_delete_transition` keep passing (the append path still cancels the leave).
  </behavior>
  <action>
    RED first: add the three tests above to `crates/uno-element/tests/layout_transitions.rs`, reusing `Scene`, `add_delete_fixture`-style setup, `append_child`, `remove_child_at`, `Panel::children`, `UIElementCollection` and `TransitionTarget::active_count`. For Test A, build the leaving child as a `StackPanel` holding an inner `StackPanel` (add a small fixture variant next to `add_delete_fixture` rather than changing it, so existing tests are untouched); remove it from the transition panel with `remove_child_at` and assert `active_count() == 1` before the re-add attempt. Name the tests so the filter `refused_add_keeps_leave` matches all three refusal tests (for example `refused_add_keeps_leave_on_cycle`, `refused_add_keeps_leave_on_replace_all_duplicate`, `refused_add_keeps_leave_on_replace_all_type_mismatch`) and name the success one `replace_all_readds_leaving_child`. Run them and confirm the refusal tests fail on HEAD (active_count is 0 because the leave was already cancelled).

    GREEN:
    1. In `transition_target.rs`, add `pub(crate) fn is_leaving(child: &DependencyObject) -> bool` on `TransitionTarget`: a read-only `TARGETS` borrow that returns whether any entry's `element` is `ptr_eq` to `child`. No mutation.
    2. In `ui_element_collection.rs` `check_child`: delete the `cancel_leave` call and its comment. Change the parent check to refuse with `AlreadyParented` only when `child.parent().is_some()` AND the child is not leaving (`TransitionTarget::is_leaving`). Leave the cycle check as is. Update the doc comment: a child held by a transition target counts as unparented for validation, and the function has no side effects.
    3. In `append`, `insert_at` and `set_at`: immediately after `check_live_owner(Some(&owner))?;` and before `child.set_parent(Some(&owner))`, call `TransitionTarget::cancel_leave(&child)`. Move the WinUI citation comment (UIElementCollection.cpp RemoveUnloadedElement) to a short shared spot, e.g. a one-line comment at the first call site, not duplicated three times.
    4. In `replace_all`: after the whole `items` validation loop and its duplicate check have passed, and before the loop that detaches existing children, call `cancel_leave` for every child in `checked`. Cancel before detaching so a leave started by detaching an existing child is never confused with the re-added one.

    Do not touch `release_entry`, `ContentControl`/`ContentPresenter` (IN-01/IN-02 are out of scope). Keep the diff minimal; no reformatting of untouched code.

    Commit: `fix(uno-element): cancel a leaving child's transition only after the add commits` with a body citing 04-REVIEW-GAP WR-01.
  </action>
  <verify>
    <automated>UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll $HOME/.cargo/bin/cargo test -p uno-element --test layout_transitions</automated>
    <fails_when>Any test in layout_transitions fails, in particular the refused_add_keeps_leave_* tests asserting active_count() == 1 after a refused add, or the readd_* tests asserting the re-added child stays in its new parent.</fails_when>
    <automated>test "$(grep -v '^\s*//' crates/uno-element/src/ui_element_collection.rs | grep -c 'is_leaving')" -ge 1  # [HEAD=0 EXPECT>=1]</automated>
    <fails_when>No is_leaving call in ui_element_collection.rs: check_child still refuses leaving children as AlreadyParented (or still cancels the leave itself). The behavioural tests above are the real gate for where cancel_leave runs.</fails_when>
  </verify>
  <done>check_child performs no mutation; all three refusal tests and replace_all_readds_leaving_child pass; existing layout_transitions tests pass; one commit on the branch.</done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: WR-02 - require a Storyboard (not any timeline) on group and control entry points</name>
  <files>crates/uno-anim/src/storyboard.rs, crates/uno-anim/tests/storyboard.rs</files>
  <behavior>
    - New test `animation_is_refused_by_storyboard_only_entry_points`: with `let animation = DoubleAnimation::create();` and a second `let other = DoubleAnimation::create();`, each of `Storyboard::add_child(&animation, &other)`, `remove_child(&animation, &other)`, `begin`, `stop`, `pause`, `resume`, `seek(.., 0)`, `seek_aligned_to_last_tick(.., 0)`, `skip_to_fill`, `begin_with_first_frame`, `complete(.., true)` on `animation` returns `Err(StoryboardError::InvalidArgument)`.
    - Same test: after the refused `add_child`, `other` can still be added to a real storyboard: `Storyboard::add_child(&Storyboard::create(), &other)` is `Ok(())` (proves no timing parent was set).
    - Same test: `Storyboard::set_target_name(&animation, "x")` and `Storyboard::set_target_property(&animation, "Opacity")` still return `Ok(())` (attached setters stay valid on any timeline).
  </behavior>
  <action>
    RED first: add the test above to `crates/uno-anim/tests/storyboard.rs` next to `non_timeline_object_is_refused_without_panic` (reuse that file's imports; add `Storyboard::create` usage as the file already does). Confirm it fails on HEAD.

    GREEN in `crates/uno-anim/src/storyboard.rs`, per the 04-REVIEW-GAP WR-02 fix:
    1. Add `fn require_storyboard(object: &DependencyObject) -> Result<(), StoryboardError>` returning `Ok(())` only when `timeline::is_timeline(object)` and `timeline::kind(object) == TimelineKind::Storyboard`, else `Err(StoryboardError::InvalidArgument)`. Doc comment: `E_INVALIDARG`, the entry point exists only on `Storyboard` in WinUI.
    2. Switch every group and Storyboard-control entry point from `require_timeline` to `require_storyboard`: `add_child`, `remove_child`, `begin`, `stop`, `pause`, `resume`, `seek`, `seek_aligned_to_last_tick`, `skip_to_fill`, `begin_with_first_frame`, `complete`.
    3. Keep `require_timeline` for `set_target`, `set_target_name`, `set_target_property` only. Leave the read-only queries (`children`, `target`, `duration_seconds`, `get_current_state`, ...) unchanged; they are out of scope.

    Then run the full `uno-element` and `uno-anim` suites to prove no internal caller passes a bare animation to a Storyboard-only entry point. If one does, report it in the SUMMARY rather than widening the check back.

    Commit: `fix(uno-anim): refuse non-Storyboard timelines on Storyboard-only entry points` with a body citing 04-REVIEW-GAP WR-02.
  </action>
  <verify>
    <automated>$HOME/.cargo/bin/cargo test -p uno-anim --test storyboard</automated>
    <fails_when>animation_is_refused_by_storyboard_only_entry_points fails (an entry point returns Ok for a DoubleAnimation, or set_target_name/set_target_property is refused), or any existing storyboard test fails.</fails_when>
    <automated>test "$(grep -v '^\s*//' crates/uno-anim/src/storyboard.rs | grep -c 'require_storyboard(')" -ge 1  # [HEAD=0 EXPECT>=1]</automated>
    <fails_when>require_storyboard does not exist in storyboard.rs. Which entry points use it is gated by the animation_is_refused_by_storyboard_only_entry_points test.</fails_when>
    <automated>UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll $HOME/.cargo/bin/cargo test -p uno-anim -p uno-element</automated>
    <fails_when>Any test in uno-anim or uno-element fails, meaning an internal caller relied on passing a non-Storyboard timeline or Task 1 regressed something.</fails_when>
  </verify>
  <done>require_storyboard guards all 11 Storyboard-only entry points; the new test and the full uno-anim and uno-element suites pass; `cargo clippy -p uno-anim -p uno-element` shows no new warnings; one commit on the branch.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| app code -> UIElementCollection / Storyboard API | Caller-supplied objects reach validation; later the C ABI exposes these entry points |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-q261217-01 | Tampering | UIElementCollection::check_child | medium | mitigate | Validation is side-effect free; cancel_leave runs only after every check passes (Task 1 tests) |
| T-q261217-02 | Tampering | Storyboard entry points | medium | mitigate | require_storyboard refuses non-Storyboard timelines with InvalidArgument (Task 2 test) |
| T-q261217-SC | Tampering | cargo installs | low | accept | No new dependencies in this plan |
</threat_model>

<verification>
- `cargo test -p uno-anim -p uno-element` (with UNO_SKIA_LIB set) passes.
- `cargo clippy -p uno-anim -p uno-element` has no new warnings.
- Grep gates in both tasks hold.
</verification>

<success_criteria>
- WR-01 and WR-02 from 04-REVIEW-GAP.md are fixed as the review prescribed, each with a regression test that fails at HEAD 371ec61 and passes after.
- Two Conventional Commits; no pushes.
</success_criteria>

<output>
Create `.planning/quick/261217-vot-fix-two-warnings-from-the-phase-4-increm/261217-vot-SUMMARY.md` when done, including the test counts from the final `cargo test` run.
</output>

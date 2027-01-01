---
phase: 14-text-keys-and-theme-animations
reviewed: 2027-01-01T01:50:51Z
depth: standard
files_reviewed: 94
files_reviewed_list:
  - apps/catalog/src/browser.rs
  - apps/catalog/tests/goldens_catalog.rs
  - crates/uno-anim/src/animation.rs
  - crates/uno-anim/src/color_animation.rs
  - crates/uno-anim/src/dynamic_timeline.rs
  - crates/uno-anim/src/lib.rs
  - crates/uno-anim/src/parallel_timeline.rs
  - crates/uno-anim/src/storyboard.rs
  - crates/uno-anim/src/time_manager.rs
  - crates/uno-anim/src/timeline.rs
  - crates/uno-anim/tests/dynamic_timeline.rs
  - crates/uno-anim/tests/storyboard.rs
  - crates/uno-element/src/access_keys/mode_container.rs
  - crates/uno-element/src/access_keys/owner.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/dropdowns/auto_suggest_box.rs
  - crates/uno-element/src/dropdowns/combo_box.rs
  - crates/uno-element/src/dynamic_transition_storyboard_generator.rs
  - crates/uno-element/src/focus_rect.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/framework_template.rs
  - crates/uno-element/src/input_manager.rs
  - crates/uno-element/src/keyboard.rs
  - crates/uno-element/src/keyboard_accelerator_utility.rs
  - crates/uno-element/src/layout_manager.rs
  - crates/uno-element/src/layout_transition.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/popup_root.rs
  - crates/uno-element/src/scrolling/scroll_viewer.rs
  - crates/uno-element/src/simple_transitions.rs
  - crates/uno-element/src/tabs/tab_view.rs
  - crates/uno-element/src/text_block.rs
  - crates/uno-element/src/text_editing/mod.rs
  - crates/uno-element/src/text_editing/number_box.rs
  - crates/uno-element/src/text_editing/password_box.rs
  - crates/uno-element/src/text_editing/text_box.rs
  - crates/uno-element/src/text_input.rs
  - crates/uno-element/src/theme_animation_base.rs
  - crates/uno-element/src/theme_animations.rs
  - crates/uno-element/src/theme_generator.rs
  - crates/uno-element/src/theme_layer.rs
  - crates/uno-element/src/tool_tip.rs
  - crates/uno-element/src/transition_target.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/visual_state_manager.rs
  - crates/uno-element/tests/access_keys.rs
  - crates/uno-element/tests/dropdowns.rs
  - crates/uno-element/tests/flyouts.rs
  - crates/uno-element/tests/keyboard_accelerators.rs
  - crates/uno-element/tests/layout_transitions.rs
  - crates/uno-element/tests/state_change.rs
  - crates/uno-element/tests/templates.rs
  - crates/uno-element/tests/text_input.rs
  - crates/uno-element/tests/theme_animations.rs
  - crates/uno-element/tests/tool_tip.rs
  - crates/uno-element/tests/visual_state_manager.rs
  - crates/uno-host-wasm/tests/editing.rs
  - crates/uno-host-win32/src/ime.rs
  - crates/uno-text/src/unicode_text.rs
  - crates/uno-text/tests/layout_rules.rs
  - crates/uno-theme-fluent/src/compiled/helpers.rs
  - crates/uno-theme-fluent/tests/brush_animations.rs
  - crates/uno-theme-fluent/tests/popup_theme_pages.rs
  - crates/uno-theme-fluent/tests/template_contract.rs
  - crates/uno-theme-fluent/tests/text_context_menu.rs
  - crates/uno-theme-fluent/tests/text_input_fluent.rs
  - crates/uno-theme-fluent/tests/theme_animations_fluent.rs
  - crates/uno-xaml/src/namespace.rs
  - crates/uno-xaml/src/parser.rs
  - crates/uno-xaml/tests/conditional.rs
  - crates/uno-xaml/tests/loader.rs
  - crates/uno-xamlc/src/coverage.rs
  - crates/uno-xamlc/src/emit/mod.rs
  - crates/uno-xamlc/src/emit/resources.rs
  - crates/uno-xamlc/src/lib.rs
  - crates/uno-xamlc/src/main.rs
  - crates/uno-xamlc/src/theme/graph.rs
  - crates/uno-xamlc/src/theme/mod.rs
  - crates/uno-xamlc/src/theme/reachable.rs
  - crates/uno-xamlc/tests/build_modes.rs
  - crates/uno-xamlc/tests/diagnostics.rs
  - crates/uno-xamlc/tests/emit_pages.rs
  - crates/uno-xamlc/tests/events.rs
  - crates/uno-xamlc/tests/fixtures/platforms/Platforms.xaml
  - crates/uno-xamlc/tests/fixtures/platforms/PlatformsOptOut.xaml
  - crates/uno-xamlc/tests/ir_equivalence.rs
  - crates/uno-xamlc/tests/markup.rs
  - crates/uno-xamlc/tests/templates.rs
  - crates/uno-xamlc/tests/xbind.rs
  - crates/uno-xamlc/tests/xbind_templates.rs
  - tools/wasm/build.ps1
  - tools/wasm/scenarios/catalog.mjs
  - tools/wasm/scenarios/input-fonts.mjs
  - tools/xtask/src/xaml_gen.rs
findings:
  critical: 0
  warning: 2
  info: 1
  total: 3
  necessity: 0
status: issues_found
---

# Phase 14: Code Review Report

**Reviewed:** 2027-01-01T01:50:51Z
**Depth:** standard, with calls followed across files where a change relies on them
**Files Reviewed:** 94, and `apps/catalog/web/input.js`; the generated files under `tests/generated` only for a glance
**Status:** issues_found

## Summary

No blocker was found: no panic that an app can reach, no endless loop or nesting, no handler or timeline that stays alive, and no expectation of a
test that was weakened. Two warnings remain. The first is a side effect of sending the caret with each frame: on Windows, an input method that is in
the middle of a word takes this word along to the next text box. The second is small: a pressed element leaves a second center on the hidden transform
that all theme animations of the element now share.

**How it was checked.** The diff from `main` to `038a13a9` was read, and the calls around it in the whole files. The result was compared with WinUI at
`14364e6c` and Uno at `2644c82a6f`. What `deferred-items.md` or a deviation record says is not repeated here. Each finding was checked a second time
in the code. Nothing was built and no test was run, so each finding says what is proved from the code and what is only suspected.

Traced without a finding:

- **Theme animations:** children are made at the begin and freed by a stop, by a failed begin and by a drop. Theme animations play only with
  transitions and without a `VisualTransition`, as in `VisualStateManagerActuator.cpp`. Storyboards of a transition take no time when animations are
  off. The copies for a timed transition follow the rule of `GenerateThemeAnimationTransitions`.
- **`read_explicit_from_to`, `interpolate_color` and a replaced brush:** From and To are read while the animation runs, and By is added at the begin, as
  in `DoubleAnimation.cpp`. Without a To, the end comes from the new brush; only the start color is kept.
- **ComboBox:** `on_popups_placed` works on a copy of the list, and no borrow is held while `Opened` runs. A handler in there can close the list. A
  list or a box without a height stops the opening in WinUI as well.
- **Caret:** the step in `prepare_frame` does one more layout at most and asks for no frame of its own. A handler of this layout can move the focus.
  The empty line behind a last line break works for the keys, the pointer and the caret.
- **Text:** line breaks, `MaxLength`, surrogate pairs, the cut of a very long paste, undo and redo of a selection, and `SelectedText` with a handler
  that refuses the change.
- **Keys:** a text box gives a key up only for an accelerator that would run. It runs once, also when its handler changes the tree, the focus or the
  collection. An open dialog still limits the search.
- **ToolTip and TabView:** each way to close a tooltip ends its animation. A tab that is dropped or taken away leaves no running timeline.
- **Platforms in XAML:** the parser and the compiler use the same table. The choice is made by the target of the build, not by the machine that
  compiles. The compiler deletes only files that it made, in its platform folders only.
- **Dropping a clip inside the borrow** in `theme_layer::remove_clip`: a transform has no code of its own that runs when it is freed, so nothing can
  come back into the element.
- **Access keys:** the default action of an access key goes the same way as the one of UI Automation, and no borrow is held while it runs.
- **Platforms of the code:** the new code outside of the tests reads no clock and has no branch for an operating system, except the table of XAML
  platforms and the choice of a compiled folder. Only `ime.rs` is for Windows alone, and WR-01 is about it.
- **Browser:** `browser.rs`, `input.js`, `build.ps1` and the two scenarios. The frame hook of the page is read at each frame and is put back at the end.

**Not reviewed.** Nothing was run: no test, no browser, no real input method, no macOS and no Linux. What the code does there was only read. The
generated files under `crates/uno-xamlc/tests/generated` were only looked at, not compared with the output of the compiler. The changed JSON files
(template contracts, coverage, lists of upstream tests) were not checked line by line. Speed was not looked at.

## Warnings

### WR-01: On Windows, a composition goes on in the next text box

**File:** `crates/uno-element/src/text_input.rs:401-425`, `crates/uno-host-win32/src/ime.rs:615-624`
**Issue:** When the focus moves, `on_focus_changed` cancels the open composition of the old text box and then sends the state of the new one. When both
are text boxes, both states are "on", and no "off" is sent in between. Before this phase, `apply_state` called `ImmAssociateContextEx` for each "on".
Now it does so only when the last state was "off", so the input method is not told that anything happened. No other call in the host ends a
composition (there is no `ImmNotifyIME`).

Failure: a person writes "ka" with a Japanese input method in box A, clicks into box B while the word is still open, and types on.

1. The core cancels the composition in A, and the text goes out of A.
2. Windows still has the word open and sends its next update with the whole text, including "ka".
3. `dispatch_composition` finds no open composition for B and starts one there (lines 312-316). The commit puts the whole word into B.

Uno ends the old session first: `Win32ImeTextBoxExtension.EndImeSession` calls `ImmNotifyIME` with `CPS_COMPLETE`, so the word stays in A.

Proved from the code: no "off" is sent, the host makes no call that could end the composition, and an update without a start opens one in B. Suspected:
that the second `ImmAssociateContextEx` did end it before this phase. The new comment in `apply_state` says that it could. This was not tried on
Windows. No test covers it: `focus_loss_during_composition_cancels_before_ime_disabled` moves to an element that takes no text.

**Fix:** Turn the input method off and on again when a composition was open, as `abandon_composition` in the same file already does. Send the extra
"off" only when the next state is "on", because a move to an element without text already sends one "off", and a test expects exactly one:

```rust
    let (was_open, owner) = {
        let mut state = root_state.input_state().borrow_mut();
        let was_open = std::mem::take(&mut state.composition.open);
        let owner = if was_open { state.composition.owner.take() } else { None };
        (was_open, owner.and_then(|owner| owner.upgrade()))
    };
    if let Some(client) = owner.and_then(|owner| client_of(&owner)) {
        (client.composition_cancelled)(client.ctx);
    }
    let next = new.and_then(|element| client_of(element));
    if was_open && wanted_state(root_state, next.as_ref()).1.is_some() {
        // The host tells the input method only when the state changes.
        send_ime_state(root_state, None);
    }
    send_ime_state(root_state, next.as_ref());
```

Add a test with two text boxes that expects "cancelled, off, on". It shows only what the core sends, so try it once on Windows with a real input
method. If "off and on" does not end the composition there, the host needs `ImmNotifyIME(himc, NI_COMPOSITIONSTR, CPS_CANCEL, 0)` before it turns the
input method off; `abandon_composition` would need that too.

### WR-02: A pressed element scales about its corner in a later theme animation

**File:** `crates/uno-element/src/theme_animations.rs:395-406`
**Issue:** `pointer_down_timelines` writes half the size of the element into `CenterX` and `CenterY` of the hidden transform with `set_value`. Nothing
takes these values back; the comment at `PointerUpThemeAnimation` says that a layer at scale 1 needs no such end. Since this phase, all theme
animations of an element share this one transform. DragItem, DropTargetItem, DrillIn and DrillOut set the hidden origin to (0.5, 0.5), and
`Transform::matrix_with_origin` applies it on top of the center.

Failure: a template of an app has `PointerDownThemeAnimation` in `Pressed` and `DragItemThemeAnimation` in `Dragging` for the same part of 100 x 100.
The part is pressed once and dragged later. The center is then 50 from the center values plus 50 from the origin, so the part grows to 1.05 about its
bottom right corner. It should grow about its middle. All edges are 2.5 px off, and it stays so for each later drag.

In WinUI the press uses a transform of its own in `RenderTransform`, `PointerUpThemeAnimation::OnTimelineCompleted` clears it, and the other
animations use the `TransitionTarget`.

Proved from the code: these two lines are the only ones in `crates/uno-element/src` that write the center of this transform, and no key frame names it.
The Fluent templates do not reach it, because none has both kinds on one element.

**Fix:** Use the origin for the press as well, in both generators. `PointerUp` needs it too, because a state change stops the storyboard of the press,
and its origin goes back to (0, 0) while the element is still on its way back:

```rust
// in pointer_down_timelines, in place of the two set_value calls, and in pointer_up_timelines
helper.set_2d_transform_origin_values((0.5, 0.5));
```

This also follows a size that changes while the element is pressed. Two tests need a change: `when_pointer_down_and_pointer_up_scale_the_composite_transform`
expects `CenterX` 25, and `pointer_up_needs_a_tilt_of_the_layer_and_not_a_transform_of_the_app` counts two timelines.

## Info

### IN-01: The clip of a ComboBox list stays when `PopupBorder` is not the child of the popup

**File:** `crates/uno-element/src/dropdowns/combo_box.rs:1202-1207`
**Issue:** When an open list gets another height, `on_list_placed` takes the clip of the opening animation away from `list`, which is the child of the
popup. The animation puts the clip on its `OpenedTargetName`, which is `PopupBorder` in the Fluent template. There both are the same element. A template
of an app can have another element around `PopupBorder`. Its clip then stays, and a list that gets shorter while it is open can lose its end.

Proved from the code for such a template. The Fluent template is not affected, and
`an_open_list_that_changes_its_length_stays_whole` covers it.
**Fix:** Take the clip away from the part `PopupBorder` and use `list` only when the template has none. `data.popup_border` already holds it.

---

_Reviewed: 2027-01-01T01:50:51Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

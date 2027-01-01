# Phase 14: Text, Keys and Theme Animations - Research

**Researched:** 2026-12-30, by reading the code at `0fe2acef`
**Domain:** text editing, input methods, keyboard routing, animation engine, conditional XAML
**Confidence:** HIGH for the causes, MEDIUM for the design of the theme animations, LOW for picture and size numbers (nothing was built or run)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### From the roadmap
- **D-01:** The input method gets the caret after the current edit. The frame status that phase 12 added is there now, so CO-01 has nothing to wait for.
- **D-02:** The caret is as tall as the text at every text scale.
- **D-03:** An accelerator of the app on Ctrl with a caret key comes before the text box, as in WinUI, and an access key clicks a Button.
- **D-04:** Theme animations run in a Storyboard, so the Fluent parts that use them fade.
- **D-05:** A XAML prefix of a platform is decided by the platform the app runs on, with the loader and with the compiler. The rule must also serve the
  hosts to come (Linux, macOS, Android, iOS).
- **D-06:** Phase 17 builds one text contract for all systems. This phase fixes the caret for Windows and the browser and builds no such contract.

#### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture says so
  before the work starts and stops for the owner.
- **D-91:** No new crate. A plan that needs one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is written
  down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.

### the agent's Discretion
- How the work is cut into plans, and the inner shape of the code.

### Deferred Ideas (OUT OF SCOPE)
None listed in CONTEXT.md. By the roadmap, the common text contract and the other text rests (for example CO-06, Alt with a letter types the letter)
belong to phase 17.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| TREE-15 | The caret has the right height, and the input method gets its place after the current edit, also in an empty TextBox. (CO-01, CO-02) | Part 1: one step after the last layout of a frame, one caret rectangle for empty text |
| CTRL-02 | In a TextBox, the caret is right after pasting several lines, and setting `SelectedText` selects the new text. (CO-03, CO-04) | Part 2: both are two small faults in `replace_selection` and its caller |
| TREE-06 | An accelerator of the app on Ctrl with a caret key runs while a TextBox has the focus, and an access key clicks a Button. (CO-05, CO-158) | Part 3: port the priority function, let the box yield, call the invoker that already exists |
| ANIM-03 | Theme animations in a Storyboard run, so tooltips and other Fluent parts fade as in WinUI. (CO-41) | Part 4: a transition layer, a dynamic timeline, a steady mode, then accept the children |
| XAML-03 | XAML with platform prefixes picks the part for the platform it runs on, in the loader and in the compiler. (CO-156) | Part 5: profile from the Rust target; the compiler writes every differing variant and rustc picks one |
</phase_requirements>

## How to read the labels

- `[VERIFIED: path:lines]`: read in this session. The value stands next to it word for word.
- `[CITED: url]`: official documentation.
- `[ASSUMED]`: a conclusion or knowledge that nothing here proves. Listed at the end.
- `(proposed)`: a new name. It does not exist yet.
- WinUI paths are at `14364e6c`, Uno paths at `2644c82a6f`. `E/` means `crates/uno-element/src/`, `T/` means `crates/uno-element/src/text_editing/`.
- Line numbers are those of `0fe2acef`. Phases 13 and 28 run at the same time, so search for the function name first.

## Summary

All eight faults are still in the code. Five are small. Three are described too narrowly or wrongly in the carry-over:

- **CO-02:** the caret is wrong only when the text is empty or has no layout yet. With text the height is already right.
- **CO-05:** the obvious fix (test Ctrl earlier) is not enough. The box also marks these keys as handled in its own key handler, so the accelerator
  search never starts. PasswordBox has no priority rule at all.
- **CO-156:** the item says every new host needs its own prefix. Uno says no: Linux, macOS and Windows are all `desktop`. Android and iOS get their own.

**CO-01** has a wider effect than its row: the caret that the user sees is also one edit behind until the blink timer fires. Both carets need the same
fix. The frame status of phase 12 only says **when** the next frame is needed. It gives no caret, but it does guarantee the frame after an edit.

**CO-41** is the large one. The generators for all 16 theme animations exist already. Four things are missing around them, and if only the refusal is
removed, controls break: the knob of ToggleSwitch would jump, and a dragged tab would lose its whole state. The order of the work matters.

**Primary recommendation:** eight plans in four waves. Start with the caret slice. In the animation work build the layer first, then the timeline with
its steady mode, and only then accept theme animations as children, for loader and compiler in the same plan.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Caret rectangle for an index, also for empty text | `uno-text` | `uno-element` (`text_block.rs`) | Only the layout knows line heights |
| When the caret is sent | `uno-element` (`composition_target.rs`, `text_input.rs`) | none | Needs the last layout of the frame; serves C hosts too |
| Placing the candidate window | `uno-host-win32`, `uno-host-wasm` and the page | none | Each system has its own call |
| Text edits, undo, selection | `uno-element` (`T/mod.rs`) | none | Pure model |
| Who gets a key first | `uno-element` (`keyboard*.rs`, text boxes) | none | Same order as WinUI's input processor |
| Default action of an access key | `uno-element` (automation peers) | none | Exists as `keyboard_automation_invoker.rs` |
| Timeline group that makes its children | `uno-anim` | `uno-element` gives the generator | `uno-anim` may not know elements |
| Hidden opacity and transform of an element | `uno-element` (`ui_element.rs`) | none | Must multiply into the visual |
| Transition or steady mode | `uno-element` (`visual_state_manager.rs`) | none | WinUI decides it there |
| Which platform prefix counts | `uno-xaml` (`namespace.rs`) | `uno-xamlc`, `xtask` | One table for loader and compiler |

## 1. The caret (CO-01, CO-02)

### How it works today

```
key, paste or commit -> model changes -> sync_ui (moves the drawn caret) -> notify_caret_changed -> host.set_ime_state
                                              |                                   |
                                              +---- both read the OLD layout -----+
next frame: tick -> layout -> Loaded -> layout -> Rendering -> layout -> phased work -> layout -> visuals   (nobody sends the caret again)
```

| Step | Place | Fact |
|---|---|---|
| Edit ends | `T/text_box.rs:1006-1007` | `[VERIFIED]` "`sync_ui(text_box);` `notify_caret_changed(text_box);`" with no layout between |
| Send | `E/text_input.rs:344-358` | `[VERIFIED]` `send_ime_state` calls "`(client.caret_rect)(client.ctx)`" at once and passes it to `uno_host::services::set_ime_state` |
| Where the caret is | `E/text_block.rs:1135-1171` | `[VERIFIED]` "`let layout = data.layout.as_ref()?;`" and "`if lines.is_empty() { return None; }`" |
| No position, for the input method | `T/text_box.rs:2131-2147`, `T/password_box.rs:1039-1055` | `[VERIFIED]` fallback `x: 0.0, y: 0.0, width: 1.0, height: 1.0`, the corner of the window |
| No position, for the drawn caret | `T/text_box.rs:1237-1245`, `T/password_box.rs` (same code) | `[VERIFIED]` "`.unwrap_or((0.0, 0.0, 16.0))`" |

### Causes

- **CO-01:** the caret is read before the layout of the edit. For empty text there are no lines, so the answer is always the window corner, even after
  the layout.
- **CO-02:** the fixed number `16.0` for the same `None`. Quick task 261230-euz changed only the Windows text size with `--committed-fonts`. It does not
  touch this.
- A text that ends with a line break has a related fault. `lines()` lists only lines with text, so a caret behind a last CR is put on the line before
  `[ASSUMED]`. The layout knows the height of that last line. The first test of the plan must decide it.

### What the frame status of phase 12 gives

`[VERIFIED: E/composition_target.rs:277-284]` `FrameStatus` has "`pub again: bool`" and "`pub wake_at_ns: Option<u64>`". It says when, not where. That is
enough: a changed text makes the layout dirty, `again` is true, and a host draws. A pure move of the selection does not change the layout. It changes the
caret visual, which also asks for a frame `[ASSUMED]`. The plan calls `request_frame()` in `notify_caret_changed` so that nothing depends on this.

### WinUI and Uno

- Uno answers an empty text with a real line: `[VERIFIED: uno Documents/UnicodeText.cs:2243-2272]` "`_endingNewLineLineHeight ?? _defaultFontDetails.LineHeight`".
- Uno sends the place again after layout (`OnImeLayoutUpdated`, `TextBoxCore.Input.cs:539-596`) and skips equal places.
- WinUI's own text box code is not public at this revision. Only `TextBoxBase.h` is there.

### The fix

1. `uno-text`: a function for the caret rectangle of an index, `UnicodeText::caret_rect(index)` (proposed). It covers empty text and a last line break,
   and respects the alignment. `text_block_caret_position` calls it. `None` then only means "never laid out".
2. `notify_caret_changed` no longer reads a rectangle. It marks the focused client as due and asks for a frame.
3. In `prepare_frame`, after the last `layout_pass` and before the visual sync: move the drawn caret of the focused box. If its margin or height
   changed, run `layout_pass` **once** more. Then send the state to the host, but only if (enabled, rectangle, scope) differs from what was sent last.
4. The off and on pair on focus changes and in `abandon_composition` stays immediate and is never filtered, because Windows needs both calls to restart
   the input context. On a focus change the "on" goes out at once with the known rectangle, and the frame corrects it.
5. Windows: `[VERIFIED: crates/uno-host-win32/src/ime.rs:591-611]` `apply_state` calls `ImmAssociateContextEx` on **every** call. Call it only when
   `enabled` changes. Otherwise each frame that moves the caret touches a running composition.
6. Browser: `placeIme()` runs only after an input call `[VERIFIED: apps/catalog/web/input.js:116-117]` "`placeIme(); host.dispatchSignals();`". After this
   change the new place comes with the **frame**, so the page must also place the text field after each drawn frame. Without this step the browser gets
   worse than today.

This hook also covers scrolling, a resized window and moved controls. It is in the core, so C hosts get it without new functions. No text contract is
built (D-06). During a composition the caret stays at the start of the composition, as today (`tracking/deviations/11-10-text-composition-events.md`
point 1). See question 4.

## 2. Paste and SelectedText (CO-03, CO-04)

### CO-03

`[VERIFIED: T/mod.rs:670-703]` `replace_selection` counts "`let mut take = new_units.len().min(MAX_PASTE_UTF16).min(available);`", inserts, **then** runs
`normalize_line_endings`, and at last sets "`utf16_floor(&self.text, (start + take) as u32)`". CR LF became CR, so the caret is one too far for each line.
At the end of the text the clamp hides it. That is why the ported tests are green.

All callers pass here: paste, `SelectedText`, typed text and the commit of an input method. The history stores the wrong place as well, so redo is wrong
too. `MaxLength` is also counted before the change, so a paste with CR LF loses characters that would fit.

**Fix:** normalize the new text first, then count, cut and insert it. Do not normalize the text around it again. One function, no other caller changes.
Uno does the same: it removes LF first (`RemoveLF`, `TextBoxCore.Input.cs:1613-1660`) and then cuts to `MaxLength`.

Example for the red test: paste `a\r\nb\r\nc` in front of `tail`. Today the caret is 7, right is 5. Test undo, redo and `SelectionStart` as well.

### CO-04

`[VERIFIED: T/text_box.rs:706-710]` "`let changed = model.insert_str(&new_text, accepts, max); model.set_selection(model.selection_start(), inserted_units);`".
After the insert `selection_start()` is already **behind** the new text.

**Fix:** remember the start before the insert, then select from there to the caret after the insert. This also gives the right length after CR LF and
`MaxLength`.

WinUI calls `ITextSelection2::SetText` (`CTextBox::SetSelectedText`, `TextBox.cpp:699-722`). Microsoft writes that `GetText` after `SetText` gives back
the same text, "In contrast, TypeText [...] leaves the selection as an insertion point just following the inserted text"
`[CITED: learn.microsoft.com/windows/win32/api/tom/nf-tom-itextrange-settext]`. So the new text is selected. The four ported tests `When_SelectedText_*`
only check the text, so a test of our own is needed.

## 3. Keys (CO-05, CO-158)

### CO-05: the order today and in WinUI

WinUI, `KeyboardInputProcessor.cpp`: access keys, then PreviewKeyDown and KeyDown from the focused element upward (each element tries its own
accelerators), then the context menu, then the global accelerators, but only if nobody handled the key and the text input has no priority.

Three things stop an app accelerator today:

1. `[VERIFIED: T/text_box.rs:1636-1656]` `text_input_has_priority` returns `true` for "`VK_BACK | VK_TAB | VK_RETURN | VK_END | VK_HOME | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN | VK_DELETE`"
   before it looks at Ctrl.
2. The key handler of the box marks Ctrl with Left, Home, End, Back or Delete as handled as soon as something moves. Then neither an ancestor nor the
   global search sees the key. `[VERIFIED: E/keyboard.rs:406-412]` "`if !routed_args.handled() && !handled_should_not_impede_text_input`".
3. The password box has no such rule at all, so there a plain letter can fire a global accelerator.

WinUI's rule is short. `[VERIFIED: KeyboardAcceleratorUtility.cpp:357-375]` "`if (isCtrlPressed || isAltPressed) { return false; }`", then F1 to F24, Escape and
Snapshot give false, and everything else gives true. Uno has the same function and calls it for TextBox and PasswordBox.

**What cannot be read:** the key handler inside WinUI's box is not public, and in Uno a global accelerator on Ctrl+Left does **not** run when the caret
moves. "As in WinUI" in D-03 therefore rests on the priority rule above, not on a source that shows the whole order `[ASSUMED]`. D-03 is locked, so the
plan follows it and writes the mechanism down as a deviation from Uno.

**Fix:**

- Port `TextInputHasPriorityForKey` as it is into `E/keyboard_accelerator_utility.rs`. TextBox and PasswordBox both use it. This changes more keys than the
  item names: PageUp, PageDown, Insert and the number pad then belong to the text, as in WinUI.
- Let the box **yield**. `has_matching_accelerator` (`T/text_box.rs:1625`) exists already, but looks only at the box itself. Extend it: with Ctrl held and
  a caret or delete key, look for an enabled accelerator that would run (ancestors and global, same search order as `process_global_accelerators`). If one
  matches, the box does nothing and leaves the key unhandled. The accelerator then runs at its normal place.
- Ctrl+A, C, X, V, Y and Z stay as they are.

An accelerator on the box itself already runs first. NumberBox, AutoSuggestBox and an editable ComboBox contain a TextBox and get the fix with it.

### CO-158: the access key

`[VERIFIED: E/access_keys/owner.rs:133-147]` `invoke` raises only the event. Its comment says "none exists until the automation phase". That is out of date:
`invoke_automation_action` in `E/keyboard_automation_invoker.rs` exists, and accelerators use it.

WinUI, `[VERIFIED: AccessKeysOwner.h:46-64]`: the event is raised if the element is active, and "`if (!eventHandled) { eventHandled = KeyboardAutomationInvoker::InvokeAutomationAction<...>(cDObject.get()); }`".

**Fix:** end `invoke` with `handled || invoke_automation_action(&element)`. `scope_tree.rs` then moves the focus only when no action was found, as WinUI does.
Remove the deviation `05-22-access-key-default-invoke.md` and the old comments.

**Other controls.** The first pattern of the automation peer decides, in this order:

| Pattern | Action | Examples |
|---|---|---|
| Invoke | clicks | Button, HyperlinkButton, RepeatButton, AppBarButton, MenuFlyoutItem |
| Toggle | toggles | CheckBox, ToggleButton, ToggleSwitch |
| SelectionItem | selects | RadioButton, list and tab items |
| ExpandCollapse | opens or closes | ComboBox, Expander, AppBar, MenuFlyoutSubItem |
| none | gets the focus, as today | TextBox, Slider |

This belongs here. It is the same call, and limiting it to Button would need extra code. A disabled control does nothing. The test
`unhandled_invoked_focuses_focusable_element_without_peer` (`tests/access_keys.rs:1128`) expects the old behaviour. Change it to an element without a pattern.

## 4. Theme animations (CO-41)

### The cause, in two paths

| Path | Place | What happens |
|---|---|---|
| Engine | `crates/uno-anim/src/parallel_timeline.rs:23-31` | `[VERIFIED]` "`if !timeline::is_timeline(child)`" gives "`StoryboardError::InvalidArgument`" |
| Loader | `crates/uno-xaml/src/object_writer.rs:1124` | `Storyboard::add_child`. In the theme the entry is dropped. A page **of an app** with such a Storyboard fails to load |
| Compiler | `crates/uno-xamlc/src/emit/resources.rs:67-72`, copied into `uno-theme-fluent/src/compiled/helpers.rs` | `[VERIFIED]` "`if uno_anim::timeline::is_timeline(child) {`" skips it **without any message** |

A theme animation keeps `ThemeAnimationState`, not `TimelineState`, so `is_timeline` says no. One change of the class data opens **both** paths at once. CI
compares the compiled pages with the loaded pages, so they must change in the same plan. The guard in the emitter can go away. Then `cargo xtask xaml-gen`
writes one generated file again, `compiled/helpers.rs`. Leaving the guard gives no difference in generated files, because it then lets theme animations pass.

### What exists

All 16 `*ThemeAnimation` classes have a generator in `E/theme_animations.rs:217-1341`: FadeIn, FadeOut, PopIn, PopOut, PointerDown, PointerUp, Reposition,
DragItem, DragOver, DrillIn, DrillOut, DropTargetItem, SplitOpen, SplitClose, SwipeBack, SwipeHint. The timing table is in `E/theme_generator.rs:301-333`:

| Animation | Timing `[VERIFIED]` | Source of the number |
|---|---|---|
| FadeIn, FadeOut | "`opacity(1.0, 167, TIMING_LINEAR)`", "`opacity(0.0, 167, TIMING_LINEAR)`" | Uno's dump of Windows |
| DragItem | "`scale_origin(1.05, 1.05, 240, TIMING_DECELERATE)`", "`opacity(0.65, 240, TIMING_DECELERATE)`" | Uno's dump |
| DropTargetItem | "`scale_origin(0.95, 0.95, 240, TIMING_DECELERATE)`" | Uno's dump |
| Reposition, DragOver | "`translate(200, TIMING_DECELERATE)`" | documented durations, not a dump |
| SplitOpen, SplitClose | "`SPLIT_OPEN_DURATION: i64 = 250`", "`SPLIT_CLOSE_DURATION: i64 = 167`" (`theme_animations.rs:914, 1114`) | WinUI's C++ |

WinUI asks Windows for the first groups at run time, so the numbers are not in its source. Keep the table.

### How WinUI does it

1. Each theme animation is a **dynamic timeline**: a group that makes its children when it begins and throws them away after an iteration
   (`DynamicTimeline.cpp:11-109`).
2. It has two modes. Transition plays everything. SteadyState has only the end values at time 0.
3. The visual state manager picks the mode. `[VERIFIED: VisualStateManagerActuator.cpp:385-416]`: the storyboard of the new state plays only if transitions
   are wanted, there is no transition object, and "`m_dataSource->IsAnimationEnabled() || destinationStoryboard->m_fIsEssential`". A storyboard of a transition
   always plays.
4. The children do not touch `Opacity` or `RenderTransform`. They animate a hidden **TransitionTarget** of the element. Its opacity is multiplied
   (`UIElement.cpp`, "`fpOpacity * ClampOpacity(transitionTarget->m_opacity)`"), and its transform comes after the render transform and before the mirror for
   right to left (`UIElement.cpp:220-270`).

### What the Fluent templates use

37 uses in nine default files (counted):

| File | Uses | In the port |
|---|---|---|
| ToolTip | 2: FadeOut, FadeIn | yes |
| ComboBox | 2: SplitOpen, SplitClose | yes |
| ToggleSwitch | 4: Reposition of the knob | yes |
| ProgressBar | 5: 2 Reposition, 3 FadeIn | yes |
| ListViewItem | 12: drag states | yes |
| TabView | 7: drag states | yes |
| SelectorBar, BreadcrumbBar, TreeViewItem | 3, 1, 1 | no source file for these controls |

So the needed kinds are FadeIn, FadeOut, Reposition, SplitOpen, SplitClose, DragOver, DragItem and DropTargetItem.

**Uno plays only FadeIn and FadeOut.** Its Reposition does nothing except to report the end, and the split animations are marked as not implemented. The
goldens come from Uno, so a moving knob or an opening list is in no golden.

### Traps if only the refusal is removed

1. **The knob jumps.** `[VERIFIED: E/theme_generator.rs:563-587]` `ensure_render_transform` replaces the `RenderTransform` of the element with a new
   `CompositeTransform`. The knob of ToggleSwitch has a `TranslateTransform x:Name="KnobTranslateTransform"` there, which the `On` state moves and
   `toggle_switch.rs` reads. Needs the hidden layer.
2. **A whole state stops.** TabView `Dragging` has a `DoubleAnimation` on `Opacity` **and** a `DragItemThemeAnimation` on the same element
   `[VERIFIED: TabView.xaml:440-445]`. Two animations of one storyboard on one property give `StoryboardError::AnimationComposition`, and
   `visual_state_manager.rs:805` ignores it: "`let _ = Storyboard::begin_with_first_frame(storyboard);`". Needs the hidden layer. ListViewItem has the same shape.
3. **Everything fades at load.** `go_to_state(.., false)` must give the end state at once. Needs the steady mode.
4. **The offsets are missing.** ToggleSwitch, ProgressBar and ComboBox bind their offsets with `{Binding RelativeSource={RelativeSource TemplatedParent}, ...}`.
   `[VERIFIED: E/framework_template.rs:416-440]` `animation_members` returns only the key frames ("`frames`"), never the timelines, so these bindings are
   never resolved again after the template got its parent. Return the timelines too. Two waiting upstream tests name this gap.
5. **A closing tooltip closes later.** The popup closes when the `Closed` storyboard completes (`E/tool_tip.rs:716-738`). Today that is the next frame.
   After the fix it is 167 ms later, and the `Closed` event too. This is WinUI's behaviour (`ToolTip_Partial.cpp:425-513`), but tests that wait one frame must
   wait longer. Phase 28 works on the same functions.
6. **No system setting.** The flag exists (`scroll_bar::animations_enabled`), but no host sets it. See question 3.

### The fix, in this order

1. **Hidden layer** in `E/ui_element.rs`: per element an optional opacity, a transform with origin and a clip transform. Multiply the opacity where the
   visual state is computed (`VisualState::of`, "`opacity: if visible { element_opacity(element) } else { 0.0 }`") and insert the transform in
   `element_transform_matrix` between render transform and flow. The transform can be a hidden `CompositeTransform`. The opacity needs a property that an
   animation can target. Proposed: a runtime property registered with `DependencyProperty::register`, so that the public API does not change. The
   generators then target the layer, and `ensure_render_transform` goes away.
   **This reaches further than theme animations.** `start_layout_transition` (`E/layout_transition.rs:408-535`) uses the same `ThemeGeneratorHelper` and
   saves and restores the `RenderTransform` of the element (`previous_transform`, lines 449 and 516). So every layout transition (entrance, reposition,
   add and delete, reorder) moves to the layer too, and the save and restore goes away. The file `E/transition_target.rs` is something else (it holds elements that
   leave), so pick another name.
2. **Dynamic timeline** in `uno-anim`: a new `TimelineKind::Dynamic` (proposed). It is a group like Storyboard, with a function pointer that makes the
   children, a mode and the owned objects in its `TimelineState`. These matches need the new kind: `animation.rs:90, 404, 839`; `storyboard.rs:121, 418, 468`;
   `timeline.rs:281, 292, 396, 505, 672, 726, 751`; `time_manager.rs:103, 114`. Most act as for Storyboard, but it cannot be paused or be a root.
3. **Mode and names** in `visual_state_manager.rs`: set the mode before the dynamic transition storyboard is generated. `set_storyboard_scope` and
   `prune_unresolved_timelines` must know that a theme animation names its target in its own `TargetName`.
4. **Generated transitions**: `dynamic_transition_storyboard_generator.rs:24-26` says that the expansion of theme animations is not ported. Two parts:
   - **Leaving a state.** WinUI looks inside the theme animations of the old state (`TimelineLookupList.h`, `FlattenTimeline`) and animates their values
     back to the base. The shipped theme needs this. The timed transitions near theme animations are `To="NoReorderHint"` and `To="NotDragging"`, 0.2 s, in
     ListViewItem and TabView, and both states are empty. `timeline_nodes` in the port opens only a `Storyboard`, so the item would jump back. A generated
     animation gets the duration only when it counts as independent, so the hidden properties must count as independent.
   - **Entering a state.** `GenerateThemeAnimationTransitions` copies the theme animations of the new state. No shipped template with theme animations has a
     timed transition into such a state, but an app can. Port it in the same plan.
5. **Accept them, last**: loader and compiler, with all template tests green. Nothing turns red by itself if a step is missing: `template-contract --check`
   does not notice that `ToolTip.json` still has `states: []`. The plan must edit the contracts by hand.

### Size

The generators are already linked, so the growth is the new group, the layer and the mode, probably some kilobytes `[ASSUMED]`. The budget is
`[VERIFIED: size-budget.toml]` "`max_bytes = 7119974`" for Windows against 6,780,928 measured on 2026-12-22. `apps/hello` contains neither the XAML loader nor the Fluent
theme. Plan 14-05 runs `cargo xtask size` and stops if it is red. Use one function pointer for each class and no generic code.

## 5. Platform prefixes (CO-156)

### How WinUI and Uno decide

- **WinUI** has no platform prefixes. It knows conditions such as `IsApiContractPresent` and skips `mc:Ignorable` namespaces.
- **Uno** decides by the **target framework**, not by the drawing backend and not at run time (`Uno.UI.SourceGenerators.props:132-167`,
  `doc/articles/platform-specific-xaml.md`):

| Prefix | True for | In this port |
|---|---|---|
| `desktop` | Windows, macOS and Linux with Uno's desktop host | Windows, Linux, macOS |
| `wasm` | the browser | browser |
| `android`, `ios`, `tvos` | that system | Android, iOS; tvOS is not a host |
| `win`, `winappsdk` | only real WinUI on Windows | never |
| `not_...` | the opposite of each | the same |
| `skia`, `macos`, `netstdref`, `xamarin`, ... | removed; the compiler warns | see below |

So on our Windows host `win:` parts are **left out** and `not_win:` parts are kept. That is right today and stays.

### What the port does

- `[VERIFIED: crates/uno-xaml/src/namespace.rs:88-105]` "`pub enum PlatformProfile { SkiaDesktop, UnitTests, WebAssembly }`" and
  "`pub const fn current() -> PlatformProfile { PlatformProfile::SkiaDesktop }`". The tables for both platforms are right. Only the choice is fixed.
- The compiler has `--profile skia-desktop|wasm`, but nobody passes it. All jobs in `tools/xtask/src/xaml_gen.rs` say `PlatformProfile::SkiaDesktop` (one says
  `UnitTests`). The output is **checked in**, and the same files are built for Windows and for the browser. A better default for the option does not help.
- An opted-out page writes the profile into the code: `[VERIFIED: crates/uno-xamlc/src/coverage.rs:196]` "`profile: uno_xaml::namespace::PlatformProfile::{profile:?},`".

### One rule

**The target that rustc builds for decides, with one function for all.**

| `target_os` | Profile |
|---|---|
| `emscripten` | `WebAssembly` |
| `android` | `Android` (proposed) |
| `ios` | `Ios` (proposed) |
| everything else | `SkiaDesktop` |

1. **Loader:** `current()` uses `cfg!(target_os = ...)`. The loader is built for the target, so this is right.
2. **Compiler:** it runs on another machine and cannot ask. It does not need to know. If no input file declares a platform prefix, it works as today and
   the output of normal pages does not change by a byte. If one does, it compiles the set for each profile. When the results differ, it writes one folder per differing
   profile and a `mod.rs` that chooses with `#[cfg(target_os = ...)]`. **rustc then picks the variant.** The check compares all variants.
3. **A build script** that calls the compiler for one target must read `CARGO_CFG_TARGET_OS`. `cfg!` in a build script means the machine that builds. Offer
   `PlatformProfile::for_target_os(&str)` (proposed) for this. `--profile` stays for a fixed choice and gets the new names.
4. Opted-out pages write `PlatformProfile::current()`. The `UnitTests` job keeps its fixed profile. This changes two checked-in test files,
   `opt_out.rs` and `broken_opt_out.rs` in `crates/uno-xamlc/tests/generated/build_modes/`. The test `coverage_drift_fails_check` (`build_modes.rs:174`) expects
   a difference in `opt_out.rs` when the profile changes, so it needs another way to make one.

Today no page of the catalog and no file of the Fluent theme uses a platform prefix, only test files do. So no picture and no generated page of the theme or the catalog changes.

**Smaller points:** Uno accepts CLR names behind a platform address (`http://uno.ui/android#using:My.Controls`). The port keeps only addresses that
**start** with `using:`, so such a type is not found. Support one name if it is short, else write a deviation. The warning about removed prefixes is a
message of the Uno compiler. The port has no warnings of this kind; keep the behaviour (content ignored or always applied) and write down the missing
warning.

## Standard Stack

No new library. The phase works inside `uno-text`, `uno-element`, `uno-anim`, `uno-xaml`, `uno-xamlc`, `uno-theme-fluent`, both hosts and `xtask`.

**Installation:** none.

## Package Legitimacy Audit

No package is installed. Removed: none. Suspicious: none.

## Architecture Patterns

### System Architecture Diagram

```
 key / paste / commit                                         go_to_state(state, transitions?)
        |                                                                  |
  access key? --yes--> event --not handled--> automation action    mode: transition or steady
        | no                                                               |
  KeyDown upward: own accelerators                             Storyboard begins
        |                                                                  |
  text box: does an app accelerator match? --yes--> yield      dynamic timeline makes children
        | no                               |                               |
  edit the model, mark caret as due        +--> global search   hidden opacity / transform / clip
        |                                                                  |
        +---------------------------> FRAME <------------------------------+
           tick -> layout ... last layout -> move drawn caret -> (one more layout)
                                               |
                                 caret rectangle changed? --no--> nothing
                                               | yes
                                        set_ime_state(host)
                                     /                      \
                       Windows: place the window      browser: generation + 1,
                       associate only on a change     page places the field after the frame
```

### Patterns

- **Mark now, send after layout.** The only right moment for a caret is after the last layout of the frame.
- **Layer, not property.** A theme animation never writes a public property of the app.
- **One table, many readers.** Loader, compiler and build scripts ask `PlatformProfile`.

### Anti-Patterns to Avoid

- Calling layout from inside an edit to get the caret early. It runs app handlers in the middle of an edit.
- Accepting theme animations before the layer and the steady mode exist.
- A special case for tooltips, or for Button in the access key code.
- Choosing the platform at run time from the drawing backend.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Click by access key | a call to `Button::click` | `keyboard_automation_invoker::invoke_automation_action` | Covers all controls, tested by accelerators |
| Accelerator search | a second search in the box | the snapshot and order rules in `keyboard_accelerator_utility.rs` | Scope, enabled and visible rules |
| Theme timing | new durations | the table in `theme_generator.rs` | Dumped from Windows |
| Template bindings on timelines | a lookup by hand | `uno_binding::resolve_templated_parent_bindings` | Already used for template members |
| Hidden opacity property | a new API type | `DependencyProperty::register` | No change of the API model |
| Frame request | a new timer | `request_frame()` and `FrameStatus` | Hosts already follow it |

## Common Pitfalls

### Pitfall 1: The browser gets worse
**What goes wrong:** the field of the input method stays at the old caret. **Why:** the page places it only after input calls, and the new place now comes
with the frame. **How to avoid:** place it after each frame, in the same plan. **Warning sign:** `ime[5]` grows, but the field does not move.

### Pitfall 2: The filter eats a restart
**What goes wrong:** a composition goes on after other code changed the text. **How to avoid:** never filter the off and on pair. Keep
`text_box_set_text_during_a_composition_restarts_the_ime` green.

### Pitfall 3: Endless layout
**What goes wrong:** the caret changes the layout, which moves the caret. **How to avoid:** at most one extra pass, then send what is there.

### Pitfall 4: Mid-fade pictures
**What goes wrong:** a test takes a picture while a part fades. `run_until_idle` waits for brush transitions, **not** for storyboards. **How to avoid:** pump
frames for at least 250 ms after a state change. Do not make `run_until_idle` wait for storyboards: an endless ProgressBar would never be idle.

### Pitfall 5: A yielding box with a dead accelerator
**What goes wrong:** the box yields for a disabled or hidden accelerator, and Ctrl+Left does nothing. **How to avoid:** the match uses the same enabled and
scope rules as the real search. Test disabled, collapsed, and Ctrl+Shift+Left with an accelerator on Ctrl+Left.

### Pitfall 6: `cfg!` in a build script
**What goes wrong:** a browser build gets desktop XAML. **How to avoid:** `CARGO_CFG_TARGET_OS` only.

## Code Examples

```rust
// Priority of text input. Source: winui KeyboardAcceleratorUtility.cpp:357-375 (sketch, not compiled)
// Today only VK_ESCAPE exists as a constant in uno-element. VK_F1, VK_F24 and VK_SNAPSHOT are proposed.
pub(crate) fn text_input_has_priority_for_key(key: u32, ctrl: bool, alt: bool) -> bool {
    !(ctrl || alt || (VK_F1..=VK_F24).contains(&key) || key == VK_ESCAPE || key == VK_SNAPSHOT)
}
```

```rust
// The profile. Source: uno Uno.UI.SourceGenerators.props:132-167, mapped to Rust targets (sketch, names proposed)
pub const fn current() -> PlatformProfile {
    if cfg!(target_os = "emscripten") { PlatformProfile::WebAssembly }
    else if cfg!(target_os = "android") { PlatformProfile::Android }
    else if cfg!(target_os = "ios") { PlatformProfile::Ios }
    else { PlatformProfile::SkiaDesktop }
}
```

```rust
// SelectedText: the start is taken before the insert (sketch)
let start = model.selection_range().0;
let changed = model.insert_str(&new_text, accepts, max);
let end = model.selection_start();
model.set_selection(start, end - start);
```

## Goldens at risk

No plan may change a golden. This is what I expect. The plans must measure it.

| Pictures | Change | Expected check |
|---|---|---|
| `tests/golden` `catalog-textinput-*-focused` | the focused box has text, so the caret keeps its height | same |
| `tests/golden` other TextInput cases (the first box has the focus; it is empty) | caret 16 becomes about 19 (scale 100) or 26 (scale 150). This moves **toward** Uno's picture: the difference today is about 4 and 11 pixels | green, limit about 73 pixels |
| `tests/golden-browser*` TextInput | these were made with the short caret, so the difference **grows** by about 3 to 20 pixels | green, but see question 1 |
| RangeProgress | three bars play Reposition at load, 200 ms, ends at 0 | same |
| Toggles `checked` | clicks a **CheckBox**, not a ToggleSwitch. The switches load without transitions (`E/buttons/toggle_switch.rs:314`, "`update_visual_state(switch, false);`") | same |
| all pages with layout transitions (after 14-03) | the same movement, now on the hidden layer. It runs after the load and ends before the picture | same |
| Dropdowns, FlyoutsDialogs, Buttons `pointerover` | no tooltip on these controls and none in any catalog page | same |
| Lists, TabView | only drag states use theme animations | same |

**Mid-fade:** `[VERIFIED: apps/catalog/src/capture.rs:190-235]` a case pumps "`host.pump_frames(29)`" after the activation and "`host.pump_frames(30)`" after a state input.
That is about 480 and 500 ms. The longest theme animation in use lasts 250 ms, so none is caught in the middle.
The browser pictures use the same `run_case` with a fake clock (`apps/catalog/src/browser.rs:233-285`), so this holds there too.

**Tests that need a look:** `tests/tool_tip.rs`, `navigation_tooltips.rs`, `popup_lifecycle.rs`, `compiled_popups.rs`, `flyout_pages.rs`, `popup_theme_pages.rs`,
`range_fluent.rs`, `brush_animations.rs` (compares looks of ToggleSwitch) and `template_contract.rs`. For 14-03 also `layout_transitions.rs` and
`item_transitions.rs`. In 14-05, update `contract/ToolTip.json` (`states: []` today), the
note in `ComboBox.json`, and delete `07-09-sc1-tooltip-override.md`. This closes an exception that the owner accepted in v1.0.

## Upstream tests

State from `tracking/upstream-tests/`. All paths below are Uno's.

| File | Tests | State today | For this phase |
|---|---|---|---|
| `Given_TextBox.skia.cs` | 291 | mixed | `When_MaxLine_Paste` (:10081) and `When_IME_Text_Selection_And_Layout_Changes_Update_Session` (:10847) are `n/a` and become portable. The nine `When_Browser_Ime_*` stay `n/a` |
| `Given_TextBox.cs` | 39 | the `When_SelectedText_*` tests are ported | add the selection to our tests |
| `KeyboardAcceleratorTests.cs` | 54 | 37 ported, 14 waiting (MenuBar, Pivot, accelerator tooltips), 3 `n/a` | none becomes portable. None tests Ctrl with a caret key |
| `Given_ThemeAnimation.cs` | 4 | ported | change to real Storyboard children |
| `Given_ThemeGeneratorHelper.cs` | 15 | ported | targets change to the layer |
| `Given_ThemeGeneratedTimeline.cs` | 7 | 5 ported, 2 `n/a` | look at the two again |
| `Given_TransitionTarget.cs` | 12 | 3 "ported" (they test layout transitions, not a layer), 9 `n/a` | up to 9 become portable: opacity 2, transform 4, clip 3 |
| `Given_VisualStateManager.cs` | 16 | 13 ported, 3 waiting | the three wait for bindings to the templated parent. `..._Storyboard_Completes_With_New_Values` is next to trap 4 |
| `Given_ToolTip.cs` | 46 | 30 ported | waiting times may change |
| `Given_Parser.Errors.cs` | 18 | ported | none |
| `Given_Parser.RemovedPrefixes.cs` | 5 methods, 22 data rows | **not in the tracker** | add it. Port the keep and skip results, mark the warning text as deviation |

**Access keys:** no upstream test was found in Uno or WinUI at these revisions. Our own tests stand alone. WinUI has no public tests for theme animations either.

## Files shared with phases 13 and 28

Phases 13 and 28 have no plans yet, so this is a forecast from their items.

| File | Phase 14 | Other phase | Risk |
|---|---|---|---|
| `E/tool_tip.rs` | tests, perhaps timing | 28: endless Opened and Closed (CO-30) | **high**: the fade makes the close late. Merge 14-05 first, or let 28 add its guard first, but not both at once |
| `E/composition_target.rs` | step after the last layout | 28: endless `Loaded` (CO-85) | medium, same function |
| `E/ui_element.rs` | hidden layer | 28: sizes that are not finite (CO-55); 13: zoom transforms | medium, other functions |
| `T/number_box.rs` | none planned | 28: nested write (CO-84) | low, but text box fixes reach it |
| `apps/catalog/web/input.js`, `crates/uno-host-wasm/src/input.rs` | place after a frame | 13: two fingers in the browser (CO-110) | medium |
| `crates/uno-host-win32/src/` | `ime.rs`, `host_services.rs` | 13: touch | low, other files |
| `E/button.rs` | none | 13: release outside (CO-62) | the access key uses `Invoke`, so the click path is shared; run its tests after a merge |
| `E/scrolling/*`, `E/selectors/flip_view.rs` | none | 13 | none |
| `E/commands/app_bar.rs`, `E/navigation/*` | none | 28 | the fade does not touch them |
| `E/visual_state_manager.rs`, `uno-anim` | mode, dynamic timeline | none known | low |
| `tracking/upstream-tests/*.json`, ROADMAP, STATE | many lines | both | merge by hand |

## Suggested plans

| Plan | Wave | Content | Main files |
|---|---|---|---|
| **14-01** thin slice | 1 | From an edit to the right caret for the input method: Windows, browser, headless; empty text; drawn caret and its height (CO-01, CO-02) | `uno-text`, `text_block.rs`, `text_input.rs`, `composition_target.rs`, both text boxes, `ime.rs`, `web/*.js` |
| **14-02** prefixes | 1 | Profile from the target, new profiles, variants in the compiler, removed prefixes (CO-156) | `namespace.rs`, `uno-xamlc`, `xaml_gen.rs` |
| **14-03** hidden layer | 1 | Opacity, transform, clip; generators **and layout transitions** use it; tests of TransitionTarget. Storyboards still refuse theme animations | `ui_element.rs`, `theme_generator.rs`, `theme_animations.rs`, `layout_transition.rs` |
| **14-04** edits | 2 | Paste, undo, `MaxLength`, `SelectedText` (CO-03, CO-04) | `T/mod.rs`, `T/text_box.rs` |
| **14-05** dynamic timeline | 2 | New kind, modes, bindings on timelines, generated transitions, then accept in loader **and** compiler; contracts, old exception closed, all goldens and size (CO-41) | `uno-anim`, `visual_state_manager.rs`, `dynamic_transition_storyboard_generator.rs`, `framework_template.rs`, `emit/resources.rs` |
| **14-06** keys | 3 | Priority function, yielding boxes, access key action (CO-05, CO-158) | `keyboard*.rs`, both text boxes, `access_keys/owner.rs` |
| **14-07** Fluent parts | 3 | Proof per control in the real theme (ToolTip, ComboBox, ToggleSwitch, ProgressBar, ListViewItem, TabView), waiting upstream tests, the place for the owner's tooltip check | tests, tracker |
| **14-08** check by the owner | 4 | Japanese on Windows and in the browser, a tooltip fades | none |

- 14-01, 14-04 and 14-06 all change `T/text_box.rs`, so they are in different waves.
- 14-05 needs 14-03, and is the largest plan. If it is split, the part that accepts theme animations must be the last one.
- 14-05 is the plan that may change pictures. It compares **all** catalog pictures before it merges and stops for the owner if one is red.
- 14-01 also changes pixels inside the tolerance and says so before the work starts (question 1).

## Assumptions Log

| # | Claim | Section | How sure | Risk if wrong |
|---|-------|---------|---------|---------------|
| A1 | In WinUI an accelerator on Ctrl with a caret key runs before the text box | 3 | medium, the box code is not public | none for the plan (D-03 is locked), only for the wording |
| A2 | A caret behind a last line break stands on the line before | 1 | medium | the test is green at once, less work |
| A3 | A caret move always asks for a frame | 1 | high, and the plan asks for one anyway | none |
| A4 | Hit tests and bounds follow the layer, because the local matrix of an element (`ui_element.rs:1528-1535`) uses `element_transform_matrix` | 4 | high | one more place in 14-03 |
| A5 | A runtime property can be an animation target and mark the visual as changed | 4 | medium | another hidden object is needed; first task of 14-03 |
| A6 | Picture differences of the caret (3 to 20 pixels, limit 73) | goldens | low to medium, counted by reading | 14-01 stops for the owner |
| A7 | No case is caught in mid-fade | goldens | high | 14-05 stops for the owner |
| A8 | The size grows by some kilobytes | 4 | medium | 14-05 stops for the owner |
| A9 | SelectorBar, BreadcrumbBar and TreeViewItem are not in the port (no source file with these names) | 4 | high | five more uses to test |
| A10 | Phases 13 and 28 change the files named above | conflicts | medium, no plans yet | more merge work |
| A11 | The Japanese input method accepts a new place during a composition without a flicker | 1 | medium | seen in the owner's check |

## Open Questions (RESOLVED)

The owner accepted every default on 2026-12-30: D-07 to D-11 in 14-CONTEXT.md, in the same order.

1. **The browser pictures of TextInput show the short caret. May they stay?**
   The checks should stay green, because the difference is inside the limit. *Default:* leave them, change nothing. *Otherwise:* new browser pictures, which only the
   owner can approve. If a check turns red, plan 14-01 stops and asks.
2. **Should parts play that Uno does not play?** WinUI moves the knob of ToggleSwitch and the bar of ProgressBar, and opens the list of ComboBox. Uno shows only
   the end. *Default:* play them as WinUI does. The end pictures are the same. *Otherwise:* only FadeIn and FadeOut play, the others jump to the end, and a
   deviation says so. That saves the clip part of 14-03.
3. **Should the fades follow the setting "animation effects" of Windows and of the browser?** WinUI does. Here a switch exists, but no host sets it.
   *Default:* the animations obey the switch, and reading the setting stays out of this phase, with a deviation, because it also changes the scroll bars.
   *Otherwise:* one more task in both hosts.
4. **Where should the candidate window stand during a long Japanese composition?** Today at the start of the composition, because the caret does not move with
   it. *Default:* leave it until phase 17. The place after each finished edit is right. *Otherwise:* 14-01 also follows the caret inside the composition.
5. **May the text box give up its own Ctrl action whenever an app accelerator matches?** Example: an app has an accelerator on Ctrl+Left, but its handler does nothing. Then
   the caret does not move. *Default:* yes, this is what "comes before the text box" means. *Otherwise:* the box acts after a handler that did not mark the
   key as handled. That needs a second step in the key order that neither WinUI nor Uno shows.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust | all | yes | 1.100.1 (pinned) | none |
| Node | browser scenarios, `tools/wasm` | yes | 24.8.0 | none |
| Emscripten build | 14-01 browser part | not checked, no builds allowed | pinned in CI | CI |
| Japanese input method | 14-08 | not checked | | the owner's machine |
| Upstream sources | tests | yes, read only | revisions above | none |

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test`, `cargo xtask`, browser scenarios with Node |
| Config file | `Cargo.toml`, `image-diff-policy*.toml`, `size-budget.toml` |
| Quick run command | `cargo test -p uno-element --test text_input` (or the test of the plan) |
| Full suite command | `cargo test --workspace --no-fail-fast` |

### Phase Requirements to Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| TREE-15 | After an edit **and one frame** the host gets the new caret; same value is sent once; empty box is not at 0,0 | unit | `cargo test -p uno-element --test text_input` | yes, new tests; recorder `rec_ime` exists |
| TREE-15 | Caret height equals the line height at 100, 150, 225, empty and with text, TextBox and PasswordBox | unit | same | yes, new tests |
| TREE-15 | Caret rectangle for empty text and a last line break | unit | `cargo test -p uno-text` | new tests |
| TREE-15 | Windows places the window; association only on a change | unit | `cargo test -p uno-host-win32` | yes, `placement_of` |
| TREE-15 | Browser: the field really moves after an edit in an empty box | browser | scenario `input-fonts.mjs` | yes, but today it checks only a counter. Compare `style.left` and `top` with the core's rectangle |
| CTRL-02 | Paste in front of text, undo, redo, `MaxLength`, `SelectedText` | unit | `cargo test -p uno-element --test text_input` | yes, new tests |
| TREE-06 | Four keys, box empty and full, TextBox and PasswordBox, accelerator on ancestor and global, disabled, hidden | unit | `cargo test -p uno-element --test text_input --test keyboard_accelerators` | yes, new tests |
| TREE-06 | Access key: Button clicks once, CheckBox toggles, ComboBox opens, TextBox gets the focus, disabled does nothing | unit | `cargo test -p uno-element --test access_keys` | yes, new tests |
| ANIM-03 | Layer multiplies opacity, transform order, right to left, public values untouched | unit | `cargo test -p uno-element --test theme_animations` | yes, tests change |
| ANIM-03 | Storyboard with FadeIn from XAML loads; steady mode ends at once | unit | `cargo test -p uno-xaml --test loader`; `--test visual_state_manager` in `uno-element` | new tests |
| ANIM-03 | Real Fluent tooltip: opacity between 0 and 1 at 80 ms, 1 at 200 ms; on close the popup is open until 167 ms, then closed | integration | `cargo test -p uno-theme-fluent`, also with `--features compiled` | new test |
| ANIM-03 | Knob transform of ToggleSwitch is kept; TabView `Dragging` begins; back to `NotDragging` takes 200 ms and ends at the start values | integration | `cargo test -p uno-theme-fluent` | new test |
| XAML-03 | Table of all targets against all prefixes; `current()` for the target | unit | `cargo test -p uno-xaml --test conditional` | yes, new tests |
| XAML-03 | A page with `wasm:` and `desktop:` compiled once gives both variants; loader and compiler agree for each profile | unit | `cargo test -p uno-xamlc --test build_modes --test ir_equivalence` | yes, new tests |
| XAML-03 | In a real browser build `wasm:` shows and `desktop:` does not | browser | new check in `scenarios/catalog.mjs` with a diagnostic page | Wave 0 |
| all | Pictures | golden | `cargo test -p catalog --test goldens_catalog`, then `cargo xtask image-diff --all` | yes |

**The owner's check (14-08) stays short:** 1. On Windows, type Japanese in the first, empty TextBox: the list opens at the caret, also for the second word and
after Enter. 2. The same in the browser, with Escape, Backspace and Ctrl+Z as in `10-VERIFICATION.md`. 3. Rest the pointer on a control with a tooltip: it fades in and
out. No catalog page has a tooltip in its own markup, but the NavigationView template has one on its back button and one on its close button
(`NavigationView.xaml:189-196`). Use one of these and add no markup. One example on the page hides the back button, so 14-07 first finds which button can be
seen and names it.

### Sampling Rate

- **Per task commit:** the test file of the task
- **Per wave merge:** the full suite, `cargo xtask xaml-check`, `template-contract --check`, `port-status --check`
- **After 14-01, 14-03 and 14-05:** all goldens; after 14-05 also `cargo xtask size`
- **Phase gate:** CI green, browser scenarios included, then 14-08

### Wave 0 Gaps

- [ ] A helper that runs an edit and exactly one frame, then returns the last state sent to the host (extend `rec_ime`)
- [ ] A browser page or string with platform prefixes for the diagnostic build
- [ ] Tracker file for `Given_Parser.RemovedPrefixes.cs`

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | |
| V3 Session Management | no | |
| V4 Access Control | no | |
| V5 Input Validation | yes | existing limits: `MAX_PASTE_UTF16`, document size and depth, unknown predicate is an error |
| V6 Cryptography | no | |

### Known Threat Patterns

| Pattern | STRIDE | Severity | Mitigation |
|---------|--------|----------|------------|
| Password text or caret reaches the input method | Information disclosure | high | PasswordBox keeps sending "off". The new step must use `is_password_scope` too. Test it |
| Letter keys in PasswordBox fire global accelerators | Information disclosure, low | low | closed by the shared priority rule |
| A handler changes text, focus or tree while the caret is sent | Denial of service | medium | no borrow during calls to the client or host; find the focused element again after each call |
| Caret and layout chase each other | Denial of service | medium | one extra pass at most |
| Theme offsets that are not finite, from a binding | Denial of service | medium | use 0 for them when the children are made; test NaN and infinity |
| A theme animation begins again in its own `Completed` | Denial of service | medium | generated children are dropped before the event; phase 28 adds the general guard |
| A long paste | Denial of service | low | normalize **after** the cut to a safe size, or in one pass; never the whole text for each insert |
| Access key on a disabled control | Elevation | low | the peer refuses, test it |
| Compiler output escapes its folder through a profile name | Tampering | low | folder names come from the enum, never from input |

**Stability:** a failed Begin of one theme animation must not leave a tooltip open. The popup closes at once when the `Closed` storyboard did not start.

## Project Constraints (from CLAUDE.md)

- WinUI's C++ is the source of truth, Uno the guide. One upstream file to one Rust file, no `todo!()`, upstream tests with the code.
- No new dependency without asking. No push or pull request without asking. Conventional Commits.
- Size is a design input: no registration per type at start-up, function pointers over stored closures, thin generics.
- "Done" means it builds and the relevant tests pass.
- Work runs through the GSD commands. One executor per plan in its own worktree.
- The hosting contract is driven by ticks. No unwinding across the C interface.

## Sources

### Primary (HIGH confidence)
- This repository at `0fe2acef`: the files named above
- WinUI at `14364e6c`: `KeyboardAcceleratorUtility.cpp`, `KeyboardInputProcessor.cpp`, `AccessKeysOwner.h`, `KeyboardAutomationInvoker.h`, `DynamicTimeline.cpp`,
  `DynamicTimelineHelper.cpp`, `TimelineLookupList.h`, `DynamicTransitionStoryboardGenerator.cpp`, `VisualStateManagerActuator.cpp`, `components/elements/UIElement.cpp`, `core/elements/uielement.cpp`, `ToolTip_Partial.cpp`, `TextBox.cpp`
- Uno at `2644c82a6f`: `UnicodeText.cs`, `TextBoxCore*.cs`, `UIElement.TransitionTarget.cs`, `ThemeGenerator*.cs`, `RepositionThemeAnimation.cs`,
  `Uno.UI.SourceGenerators.props`, `XamlFileParser.cs`, `Given_Parser.RemovedPrefixes.cs`, `doc/articles/platform-specific-xaml.md`

### Secondary (MEDIUM confidence)
- [ITextRange::SetText](https://learn.microsoft.com/en-us/windows/win32/api/tom/nf-tom-itextrange-settext)
- [Access keys](https://learn.microsoft.com/en-us/windows/apps/develop/input/access-keys): describes activation, but not the patterns; those come from the C++

### Tertiary (LOW confidence)
- None

## Metadata

**Confidence breakdown:**
- Causes: HIGH - read in the code, both sides
- Text, keys and prefixes, design: HIGH to MEDIUM - small changes at known places
- Theme animations, design: MEDIUM - the mechanism is clear, but nothing was tried
- Pictures and size: LOW - no build was allowed

**Research date:** 2026-12-30
**Valid until:** the merge of phase 13 or 28, or 30 days

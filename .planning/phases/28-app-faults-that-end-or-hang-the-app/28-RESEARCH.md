# Phase 28: App Faults That End or Hang the App - Research

**Researched:** 2026-12-30
**Domain:** Re-entrancy, stack depth, input checks and weak lists in the Rust core (no new library)
**Confidence:** HIGH for the causes in the code, MEDIUM for the numbers of the guard (nothing was built or run)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### From the roadmap
- **D-01:** Handlers that call each other without end are stopped with a clear error, and the app can still be used afterwards. Research says what WinUI does (for example its layout cycle error) and where one common guard can stand in place of one for each control.
- **D-02:** A handler may change its own control again. No borrow is held while a handler of the app runs.
- **D-03:** Numbers from the app (dashes, effects, sizes, item widths) are checked at the edge where they come in, as WinUI does it.
- **D-04:** The list of dependents of a shared brush or geometry does not grow with the number of elements that are gone.

#### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture says so before the work starts and stops for the owner.
- **D-91:** No new crate. A plan that needs one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.

### Claude's Discretion
- How the work is cut into plans, and the inner shape of the code.

### Deferred Ideas (OUT OF SCOPE)
CONTEXT.md has no section for deferred ideas.
</user_constraints>

Paths without a prefix are in this repository, at commit `36345352`. `crates/` is left out when the crate name is clear. `winui:` is WinUI C++ at `14364e6c`. `uno:` is Uno C# at `2644c82a6f`. This research only read code. Everything that needs a measurement says so.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| OBJM-10 | Handlers of an app that call each other, and numbers that are not finite or far too large, no longer end, hang or fill up the app. (CO-16, CO-30, CO-47, CO-48, CO-52, CO-55, CO-84, CO-85) | "The eight items" gives the cause of each. "Architecture Patterns" gives one guard, one budget for loops, one deferral, one detector for borrows, the list of number checks and the clean-up of the weak list. |
</phase_requirements>

## Summary

The eight items have five causes, not eight.

1. **Nesting without a limit (CO-30).** A property write calls the handler of the app in the same call. Two handlers that undo each other nest until the stack is full. Nothing in the core counts the depth.
2. **Loops without a budget (CO-85).** Five loops run "until the queue is empty", and a handler can always add one more entry. A guard for nesting never sees them.
3. **App code runs while a borrow or a layout state is held (CO-16, one half of CO-84).** In ItemsRepeater the borrow is a `RefMut` that spans the call which raises `ElementPrepared`.
4. **Numbers are not checked, or checked too narrowly (CO-47, CO-55, a part of CO-48).** WinUI rejects NaN and infinity for each property that it stores as a float. The port checks six properties only.
5. **A list of weak references is not cleaned (CO-52).** Entries are swept only on removal, and removal is hardly ever called.

Four items are described wrongly or incompletely:

- **CO-48:** the wrong size of the numbers cannot be seen today. The four effects that use them do not compile at all, and only tests build them. Fixing it changes no picture.
- **CO-84:** the nested write in NumberBox does not end the app. It does what WinUI does. Only the lost event payload ends the app, and there are five such places, not one.
- **CO-47:** tiny dashes hang the loop. By reading, NaN and infinity do not. NaN becomes a dash of length 0; infinity and a bad offset go on into Skia.
- **CO-16:** the crash is real, but the same path has a second fault: a template that is changed during layout is silently thrown away.

WinUI has **no** general guard. It has special ones: 250 layout rounds, `m_isClosing` of a popup, an error for re-entrancy in ItemsRepeater. Where its events are queued (Popup, ToolTip, SplitView), an endless pair runs one step per dispatcher pass and the app stays alive. Where they are raised in the call (AppBar, `Flyout.Opening`, property callbacks), WinUI ends with a stack overflow too. So a general guard is a deviation. D-01 asks for it, and it stays small.

**Primary recommendation:** Build one small guard in `uno-props` with one `enter()` at the four places in the property and event code that call the app, limited by stack bytes and by a count, with a "tripped" mode until the outermost call returns. Report once through `Application.UnhandledException`. Give the five loops one shared budget of 250 rounds. Defer ItemsRepeater changes until its layout pass is over. Reject bad floats with WinUI's own property list.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Depth of nested handlers | Object model (`uno-props`) | Direct call sites in `uno-element` | Events and property observers are both called from `uno-props` |
| Report to the app | Application (`uno-styling`) | C interface (`uno-capi`), diagnostics (`uno-props`) | `Application.UnhandledException` and its C slot are there already |
| Budget for loops | Each loop's owner | Shared constant and report in `uno-props` | The state of the queue belongs to the control |
| Re-entrancy of ItemsRepeater | Control (`uno-element/repeater`) | - | Only the repeater knows that a layout pass runs |
| Check of property numbers | Property system (`uno-props`) | - | WinUI checks in `SetEffectiveValue` |
| Check of `Measure`/`Arrange` input | Layout (`uno-element/ui_element.rs`) | - | Every caller passes there |
| Safe dashes and effects | Drawing (`uno-gfx-skia`) | `shape.rs` | Composition shapes reach the factory without `shape.rs` |
| Dependents of brushes and geometry | Composition (`uno-composition`) | - | The list lives there |

No host file is needed. That keeps the phase out of phase 15.

## The eight items: cause, chain, WinUI, verdict

### CO-30: handlers of `Opened` and `Closed` undo each other. TRUE, and wider than described

**ToolTip chain:** `IsOpen = true` -> `dispatch_change` (`uno-props/src/property_system.rs:921-936`) -> `open_tool_tip` -> `raise_tool_tip_event(tooltip, EVENT_TOOLTIP_OPENED)` (`uno-element/src/tool_tip.rs:707`) -> the handler sets `IsOpen = false` -> `close_tool_tip` (715) -> `force_finish_closing` raises `Closed` (764-766) -> the handler sets `IsOpen = true` -> and so on. All of it is one call stack. [VERIFIED: tool_tip.rs:658-767]

One limit: `close_tool_tip` finishes at once only when `if !went || already_closed` (731). With a `Closed` storyboard the event comes later and the chain does not nest. So a tooltip that fades (phase 14) may no longer show the fault. **The first test needs a tooltip without a template, or an AppBar.**

| Control | Where the event is raised in the call | WinUI |
|---------|----------------------------------------|-------|
| ToolTip | `tool_tip.rs:707, 765` | From the queued popup events (`winui: src/dxaml/xcp/dxaml/lib/ToolTip_Partial.cpp:1911-1969`). One step per pass, no error |
| AppBar, CommandBar | `commands/app_bar.rs:512-534`: `Opening`/`Closing` always, `Opened`/`Closed` at once without a display mode group | In the call (`winui: .../AppBar_Partial.cpp:977-1053`). **WinUI overflows too** |
| NavigationView pane | `navigation/navigation_view.rs:2326-2337`, four events in the call | Forwards the events of SplitView, which are queued (`winui: src/controls/dev/NavigationView/NavigationView.cpp:1722-1768, 4251`) |
| SplitView | `layout_controls/split_view.rs:622, 666, 701` | `PaneClosing` is raised with `fRaiseSync` FALSE |
| Flyout.Opening | `flyout_base.rs:1055`. A handler that calls `ShowAt` nests. `Hide` has a mark already (1082-1119) | In the call (`winui: .../FlyoutBase_partial.cpp:1305, 2144`). **WinUI overflows too** |
| ValueChanged that always changes the value | RangeBase raises in the call | In the call, no limit seen |
| Two property callbacks that write each other's property | Three places: observers (`property_system.rs:951-962`), the callback in the metadata of a property of the app (924-926), the property hook of a class of the app (927-929) | In the call, no limit |

Popup, Flyout `Closed`/`Opened` and ComboBox are **already fixed** by plan 11-17, with the rule "opens again once". [VERIFIED: tracking/deviations/11-17-reopen-limit.md] Leave them alone.

WinUI queues popup events: `pEventManager->Raise(hEvent, TRUE, this, NULL)` (`winui: src/dxaml/xcp/core/core/elements/Popup.cpp:2987-2995`). [VERIFIED]

### CO-85: two handlers keep the app busy for ever. TRUE, and there are five loops

| Loop | Place | Endless when |
|------|-------|--------------|
| Loaded | `uno-element/src/event_manager.rs:335-354`: `while let Some((id, element))` over a list that grows | A `Loaded` handler adds a new element with the same handler |
| x:Bind refresh | `uno-xamlc/src/bind/bindable.rs:467-472`: `if !self.pending.get() { break; }` | A bound method writes a source that it reads. `set_{field}` tells the observers for an equal value too (84-87) |
| Selection | `uno-element/src/selectors/selector.rs:664-670` | A `SelectionChanged` handler always selects another item |
| Collection | `uno-element/src/observable_vector.rs:298-315` | A `VectorChanged` handler always adds an item. This also fills the memory |
| ItemsRepeater | `uno-element/src/repeater/items_repeater.rs:779-800` | A handler that runs during a change always makes another change |

[VERIFIED: all five read]

`raise_queued_events` (`event_manager.rs:314-322`) is **not** one of them. It takes the length first: `for _ in 0..PENDING.with(|p| p.borrow().queued.len())`.

**WinUI:** `RaiseLoadedEvent` has the same loop over a growing list (`winui: src/dxaml/xcp/core/dll/eventmgr.cpp:774-830`). It has no limit, so WinUI hangs as well. [VERIFIED] For x:Bind the generated C# updates in the call, so the same mistake ends there in a stack overflow. [ASSUMED] A limit here is a small deviation in all five.

**"The app can still be used" means:** the handler that never ends is cut or spread over passes, input and frames go on, and all other elements get their events.

### CO-16: the first `ItemTemplate` set in a handler during measure. TRUE

**Chain:** measure of the repeater -> `FlowLayoutAlgorithm::generate` -> `self.em().ensure_element_realized(forward, current_index)` (`repeater/flow_layout_algorithm.rs:567`). `em()` returns a `RefMut`: `self.element_manager.borrow_mut()` (192-194). It lives for the whole call. -> `ElementManager::ensure_element_realized` asks the context for the element (`element_manager.rs:299`) -> the view manager raises `ElementPrepared` -> the handler sets `ItemTemplate` -> `on_item_template_changed` (`items_repeater.rs:641`) lets it pass, because the old value is null (646-651) -> `VirtualizingLayout::on_items_changed` (660) -> `self.em().data_source_changed(args)` (`flow_layout_algorithm.rs:377`) -> second `borrow_mut` -> panic. In a `panic = "abort"` build the process ends. [VERIFIED]

`em()` is used 41 times. Six methods of `ElementManager` call out while they hold it: `get_at` (122, 131), `clear_realized_range` (192), `get_realized_element` (282), `ensure_element_realized` (299), `data_source_changed` (380) and everything that calls these. The same file shows the right order at 360-371: get the element first, then `self.em().add(...)`.

**The second fault on this path:** with an old template the change is dropped (`return;`, 650). The property then holds the new template and the repeater uses the old one. `Layout` (573-577) and `ItemsSource` (694-697) do the same.

**WinUI:** throws `E_FAIL` when a template was there before: `if (m_isLayoutInProgress && oldValue)` ... `"ItemTemplate cannot be changed during layout."` (`winui: src/controls/dev/Repeater/ItemsRepeater.cpp:589-596`). With no old template it goes on. **Uno** takes the new template during layout, and has a test for it.

LinedFlowLayout does not crash. It moves its state out during a pass (`lined_flow_layout.rs:67-72`). But by reading, the reset that comes from the handler then works on a default state and is lost. A deferral in the repeater repairs both layouts.

### CO-84: handlers that change the same control again. HALF TRUE

- **ContainerContentChanging: true.** `raise` ends with `.expect("ContainerContentChanging keeps its payload")` (`virtualization/modern_collection_base_panel_container_content_changing.rs:155`). A Rust handler that calls the public `take_payload` or `set_payload` makes it panic. The C interface does not show the payload, so only Rust apps can do it.
- **Four more places of the same kind:** `focus_manager.rs:988` and `:1012`, `navigation/navigation_view.rs:1791` and `:1819`. [VERIFIED: search for `.expect(` with "payload" in `uno-element/src`]
- **NumberBox: described wrongly.** `on_value_changed` (`text_editing/number_box.rs:427-450`) is line for line `NumberBox::OnValuePropertyChanged` (`winui: src/controls/dev/NumberBox/NumberBox.cpp:244-276`), with the comment "This handler may change Value; don't send extra events in that case." No borrow is held. No crash path was found. A nested write out of range is stored without coercion, and that is WinUI's behaviour. **Add a test, change nothing.** Its source, T-08-95, says "stored without coercion or a second event" and not that the app ends.

### CO-55: NaN sizes and tiny `ItemWidth`. TRUE

- **Measure:** `let mut is_dirty = dirty || previous != Some(available);` (`uno-element/src/ui_element.rs:435`). NaN is never equal to NaN, so the element is measured in every pass. `arrange` has the same test: `stored == Some(rect)` (530). [VERIFIED]
- **WinUI:** `MeasureImpl` returns `E_FAIL` for NaN, `ArrangeImpl` for NaN and infinity (`winui: src/dxaml/xcp/dxaml/lib/UIElement_Partial.cpp:279-345`). [VERIFIED]
- **VariableSizedWrapGrid:** `(maximum_size.direct() / item_size.direct()) as u32` (`variable_sized_wrap_grid.rs:363`) becomes `max_row` (386), and `create_occupancy_block` allocates one vector for each row (`variable_sized_wrap_grid_occupancy_map.rs:48-50`). `ItemWidth = 1e-6` in 1000 px asks for a billion rows. `max_col` is limited by the number of tiles (382); `max_row` is not. An infinite size with a huge `RowSpan` or `ColumnSpan` has the same effect through the sum of spans (351-361).
- **WinUI has the same code and no limit** (`winui: .../VariableSizedWrapGrid_Partial.cpp:286-291`). It would run out of memory as well. The clamp here is a small deviation that changes no result.

### CO-47: dash patterns. TRUE for tiny values, not for NaN

`endpoint_dash_state` (`uno-gfx-skia/src/skia_geometry_factory.rs:568-601`) walks dash by dash. When a dash is smaller than the smallest step of `f32` at that place, `position = end` (597) does not move and the loop never ends. Slightly larger dashes make millions of rounds. It runs for each contour when any cap is not flat (292-298).

- NaN: `style.dash_array.iter().map(|v| v.max(0.0))` (211) turns it into 0, so it becomes a dash of length 0. Infinity: the first long dash ends the loop. By reading, neither hangs. Infinity and an offset that is not finite go on to `sk_path_effect_create_dash` (218-224). Skia probably returns no effect for them. [ASSUMED]
- `dash_array` in `shapes/shape.rs:572` tests `*v < 0.0` and "all zero". NaN and infinity pass.
- **WinUI does not check the entries** of a dash array. `shape.cpp:1674-1677` appends each value times the thickness, unchecked. That D2D rejects bad patterns is a comment in the port and was not verified. [ASSUMED] `StrokeThickness`, `StrokeDashOffset` and `StrokeMiterLimit` are checked by WinUI as float properties.
- Composition shapes set a dash array and offset without `shape.rs` (`uno-composition/src/composition_shape.rs:904, 922`; C interface: `uno-capi/src/composition_exports.rs:325`). So the factory must be safe on its own.

### CO-48: numbers of runtime effects. TRUE in the code, without effect today

- `push_half` writes two bytes (`uno-gfx-skia/src/skia_effect_filter.rs:592-594`). Skia keeps a `half` uniform as a 4-byte float in the uniform block. [ASSUMED: from knowledge of Skia; the size can be read from the effect in a test] Right size: 4 bytes, `f32::to_le_bytes`, for each `half`; 16 bytes for each `half4`.
- The message is read only on success: `let message = if !effect.is_null() && !error.is_null()` (513). It is needed when the effect **is** null, so it is always empty.
- `create_effect_filter` in `skia_drawing_factory.rs` drops the reason.
- **These four effects (Contrast, LinearTransfer, GammaTransfer, CrossFade) do not compile on this Skia.** They use the old SkSL form, as Uno's do. The test `null_effect_pre_m88_sksl_effects_return_none` (`uno-gfx-skia/tests/effects.rs:126`) pins that. Only tests build these nodes. The acrylic brush uses Blend, Blur and ColorInput.
- **Can the fix change a golden? No,** as long as the SkSL stays as it is. Rewriting the SkSL would add new behaviour that Uno does not have; that is out of scope (open question 5).

### CO-52: the list of dependents. TRUE

`add_dependent` looks for the same object and then pushes (`uno-composition/src/composition_object.rs:126-135`). It never removes a dead entry. Only `remove_dependent` sweeps (138-142), and only `CompositionShapeCollection` calls it. A `Weak` keeps the memory of the dead object alive, so this is more than a few bytes for each entry.

There is a second leak in the same place: setters that replace a brush or geometry never unregister from the old one: `composition_shape.rs:707-728` (geometry), 738-759 (fill), 769-790 (stroke), `sprite_visual.rs:55-77`, `composition_clip.rs:608-632`, and the clip and view box setters in `visual.rs` and `shape_visual.rs`. A living shape whose brush changes stays in the list of each old brush, and is drawn again when that old brush changes.

**Other lists of this kind are clean.** `geometry.rs:372`, `transform.rs:126` and `gradient_stop.rs:62` sweep on each add, and `brush_paint.rs:341` calls `prune()` on each registration. [VERIFIED] They show the pattern to copy.

## Standard Stack

No library is added (D-91). Everything is the standard library and code that is here already.

| Existing part | Place | Use in this phase |
|---------------|-------|-------------------|
| `invoke_snapshot` | `uno-props/src/events.rs:303-319` | Choke point 1: all XAML events |
| `notify_observers` | `uno-props/src/property_system.rs:939-963` | Choke point 2: all property observers |
| `dispatch_change` | `uno-props/src/property_system.rs:921-936` | Choke points 3 and 4: the `changed` callback of the metadata and the hook of an app class |
| `record_always`, `DiagnosticKind` | `uno-props/src/diagnostics.rs:35-54, 182-190` | The record of a stop |
| `Application::raise_recoverable_unhandled_exception` | `uno-styling/src/application.rs:257-269` | The report to the app, also for C (`unhandled_exception` slot) |
| `MAX_LAYOUT_ITERATIONS: u32 = 250` | `uno-element/src/layout_manager.rs:47` | The number to copy, from `winui: src/dxaml/xcp/core/inc/LayoutManager.h:151` |
| `deferred_properties`, `flush_deferred_changes` | `items_repeater.rs:206, 512-519, 775-802` | The deferral for CO-16 exists and needs one more condition |
| `queue_event` | `event_manager.rs:243-252` | Raising an event on the next pass, if the owner wants WinUI's order (open question 1) |
| Threads with a set stack | `uno-composition/tests/commit.rs:77` | `.stack_size(1024 * 1024)` for the tests |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| One guard in `uno-props` | A mark in each control, as in plan 11-17 | Seven controls and their successors, and property callbacks would stay open. Against D-94 |
| Stop after a depth | Queue the events as WinUI does | Right for ToolTip, SplitView and NavigationView only. Does not help AppBar, Flyout.Opening or property callbacks |
| A limit by stack bytes and count | A count only | Bytes for each level differ by a large factor between debug and release and between controls |
| Guard | A larger main stack through the linker | Only moves the crash |

## Package Legitimacy Audit

No external package is installed in this phase. **Packages removed due to [SLOP] verdict:** none. **Packages flagged as suspicious [SUS]:** none.

## Architecture Patterns

### System Architecture Diagram

```
 app code / input / dispatcher / layout
              |
              v
   property write (never refused)          queue is not empty?
              |                                    |
              v                                    v
   class hook of the control  ---->  loops: Loaded, x:Bind, selection,
              |                      collection, repeater
              |                                    |
              v                                    v
   +-------------------------+          +----------------------+
   | guard: enter()          |          | budget: 250 rounds   |
   | bytes < limit AND       |          | over -> cut or put   |
   | count < limit AND       |          | off to the next pass |
   | not tripped ?           |          +----------+-----------+
   +----+---------------+----+                     |
     yes|            no |                          |
        v               v                          |
   handler of      handler is skipped,             |
   the app         "tripped" until depth 0         |
        |               |                          |
        +---------------+-----------+--------------+
                                    v
                 report once, at depth 0, no borrow held
                    |                          |
                    v                          v
           diagnostic record      Application.UnhandledException
                                  (Rust subscribers, C slot)
```

### Recommended Project Structure

```
crates/uno-props/src/handler_nesting.rs     # new: guard, budget, report hook, borrow check
crates/uno-props/tests/handler_nesting.rs   # new
crates/uno-element/tests/app_faults.rs      # new: one test per fault, not in tool_tip.rs or others
crates/uno-capi/tests/app_faults.rs         # new: the C side sees the report
crates/uno-gfx-skia/tests/dashes.rs         # new
tracking/deviations/28-NN-*.md              # one for each deviation listed below
```

### Pattern 1: one guard at the choke points

**What:** a thread-local depth. `enter()` returns a guard value or "refused".

**Is one place enough? No, but one module is.** Four places in the core call almost all app code, and each asks the same `enter()`:

| Place | Calls | When refused |
|-------|-------|--------------|
| `events.rs:316` `(entry.handler)(entry.ctx, element, args);` | All routed, direct, Loaded and queued events | Skip the handler |
| `property_system.rs:960` `(observer.callback)(observer.ctx, sender, change);` | Property observers | Skip the observer |
| `property_system.rs:924-926` `callback(self, change);` | The `changed` callback in `PropertyMetadata`. Only properties that an app registers have one: no `PropertyMetadata` in the core sets it | Skip the callback |
| `property_system.rs:927-929` `self.class.find_property_changed()` | The property hook of the class. **For built-in controls this is the control itself, so never skip it.** For a class of the app it runs app code | See below |

The last two run **before** the observers and pass neither of the first two lines. Two properties of the app whose `changed` callbacks write each other nest without any event or observer. A guard at the first two places only would not see it. `uno-props/tests/reentrancy.rs` uses callbacks of this kind. So all four belong to the first plan.

For the class hook ask only when the class belongs to the app (its type id is at or above `DYNAMIC_BASE`). When refused, call the hook of the nearest built-in base class instead, so that the control still learns of the change. In the C interface the base hook runs first and the callback after it (`uno-capi/src/foreign_class.rs:334-340`), so there it is enough to put `enter()` around the callback. [The rule for Rust classes is a proposal: ASSUMED until a test shows it]

These sites call app code directly and need the same `enter()` when a cycle can pass through them alone: `observable_vector.rs:312` (queued, so it needs the budget instead), `item_container_generator.rs:467`, the phase callback at `modern_collection_base_panel_container_content_changing.rs:282` (never nested, it runs from a list), the static focus handlers in `focus_manager.rs`, `property_path_listener.rs:258` in `uno-binding`, and the other class slots of the C interface (`uno-capi/src/foreign_class.rs`). Most cycles through them also pass one of the four places and stop there. The last plan checks each one.

**Limit:**

- **Bytes.** Take the address of a local. Remember the highest address seen on the thread as the base. Refuse when more than **512 KiB** are used. This needs no `unsafe` and no call to the system. The main thread on Windows has 1 MiB, because the repository sets no `/STACK`. [VERIFIED: no such linker argument in the repository; the default of 1 MiB is ASSUMED]
- **Count.** Refuse at **250** levels, the number of WinUI's layout budget. The browser needs the count: its engine has a stack of its own that addresses do not show. `-sSTACK_SIZE=5MB` in `tools/wasm/build.ps1` sets only the other one. [ASSUMED: about 1 MB in the engine]
- Both numbers are [ASSUMED]. **The first plan measures** the bytes for one round of ToolTip and of AppBar in debug and in release, and writes them down. The last plan does it in the browser. If 250 rounds do not fit in the browser, the count goes down.
- Main stacks of other systems are the same or larger, but **secondary** threads on Apple systems have 512 KiB. [ASSUMED] The UI runs on the main thread there.

**Tripped mode is necessary.** Refusing only at the limit is not enough. If each handler makes two nested writes, going back costs 2^N calls and the app hangs. So after the first refusal no handler and no observer runs until the depth is 0 again. Then the mode ends by itself.

**The risk of tripped mode.** The framework's own handlers use the same records as the app's; nothing tells them apart. While tripped, they are skipped too: bindings, `brush_changed`, the sync of a closed popup. So:

- Never refuse in `set_value` and never skip the hook of a built-in class. Values and the state of controls still follow.
- The first plan must show that after a stop the same ToolTip opens and closes as usual, a binding still updates, and a brush change still repaints.
- When that fails for a control, the plan marks the tree dirty after a stop, or gives internal records a flag. Decide by the test, not in advance.
- The whole test suite runs with the guard and must show **zero** trips. That also proves that long but honest chains (for example a chain of ElementName bindings) fit below the limit.

```rust
// crates/uno-props/src/handler_nesting.rs - sketch, all names and numbers are proposals [ASSUMED]
const MAX_NESTED_HANDLERS: u32 = 250;       // WinUI's MaxLayoutIterations
const MAX_HANDLER_STACK: usize = 512 * 1024;

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static STACK_BASE: Cell<usize> = const { Cell::new(0) };
    static TRIPPED: RefCell<Option<Stop>> = const { RefCell::new(None) };
}

pub fn enter(what: impl FnOnce() -> Stop) -> Option<Nested> {
    let here = 0_u8;
    let address = std::ptr::from_ref(&here).addr();
    let base = STACK_BASE.with(|b| { b.set(b.get().max(address)); b.get() });
    if TRIPPED.with(|t| t.borrow().is_some()) { return None; }
    if DEPTH.get() >= MAX_NESTED_HANDLERS || base - address > MAX_HANDLER_STACK {
        TRIPPED.with(|t| *t.borrow_mut() = Some(what()));
        return None;
    }
    DEPTH.set(DEPTH.get() + 1);
    Some(Nested)
}
// impl Drop for Nested: depth - 1. At 0: take TRIPPED, record it, call the report hook.
```

In a release build the compiler may inline the frame of `here`. That is fine: only the order of size matters.

### Pattern 2: what the app sees

1. **The call that went too deep:** its property write succeeds. No error value comes back, because the write itself is not wrong.
2. **One report for each stop,** at depth 0, with no borrow held. The text names the control and the event, for example "ToolTip.Opened: handlers called each other more than 250 times; the last call was skipped".
3. **`Application.UnhandledException`** gets the text. `uno-props` is below `uno-styling`, so `uno-styling` installs a function pointer when the application is created.
4. **If nobody handles it, the app goes on.** D-01 decides this. In WinUI an unhandled error ends the app, so this is a line in the deviation record. Print one line to stderr, as the Windows host does with `eprintln!("frame: {error}")` (`uno-host-win32/src/host.rs`).
5. **C interface:** the `unhandled_exception` slot gets it. No new status code: the last code is `UNO_ERR_XAML_PARSE: i32 = -14` (`uno-capi/src/status.rs:43`), and no call failed. Nothing unwinds. The exports keep their `catch_unwind` (`exports.rs:128-133`).
6. **The report itself must not start an endless report.** While a report runs, a new stop is recorded and not reported.

WinUI's model for this is the layout cycle: `AG_E_LAYOUT_CYCLE` becomes `E_LAYOUTCYCLE` and goes to the unhandled error of the app. The port returns `LayoutError::Cycle` to the host. Leave that as it is; hosts belong to phase 15.

### Pattern 3: one budget for loops

A function in the same module: `over_budget(rounds, what) -> bool` with 250 rounds and the same report. What each loop does when it is over:

| Loop | A round is | Then |
|------|-----------|------|
| Loaded | One generation: the entries that were in the list when the round began. The entries have rising ids, so this is one compare | Leave the rest in the list, report once, `schedule()` the next pass, and run one round for each pass until the list is empty |
| x:Bind refresh | One `apply()` | Stop. The target keeps the last value. The next change starts again |
| Selection | One queued operation | Drop the queue |
| Collection | One notification | Drop the queue and send one `Reset`, so that the framework reads the collection again |
| ItemsRepeater | One change | Leave the rest for the next layout pass, invalidate the measure |

The test `child_added_by_a_loaded_handler_is_loaded_in_the_same_pump` (`uno-element/tests/loaded_order.rs:223`) must stay green. That is why Loaded gets 250 generations and not one.

**One rule is broken here on purpose.** The work item for `Loaded` never queues itself today (`event_manager.rs:292-294`), and threat T-9-59 was closed with that reason. With the budget it queues itself, but only while the list is over budget, and it then runs one round. Say so in the comment, in the deviation record and in the security file. Two callers use `raise_loaded_events`: the work item (301) and `prepare_frame` (`composition_target.rs:171`). The limit sits inside the function, so both have it.

For the honest use of the other loops: 250 changes made from inside one notification are rare but possible, for example a handler that fills a list with 1000 items. **Count only rounds that were queued by the handler of the round before,** not all entries. A handler that adds 1000 items once makes one generation with 1000 entries.

`refresh` is source text inside a string (`TRACKING`, `bindable.rs:273-503`). It is written into generated code. Put the budget into `uno-props` as a **public** function, because the generated code lives in the crates of apps, and emit only the call. Then regenerate the fixtures `uno-xamlc/tests/generated/xbind/helpers.rs` and `.../xbind_templates/helpers.rs`. They are the only copies in the repository. [VERIFIED: search over the whole repository, `apps/` included]

### Pattern 4: defer, and hold no borrow

For CO-16 do both steps:

1. **Defer.** `items_repeater_property_changed` (`items_repeater.rs:512-519`) puts a change of `Layout`, `ItemsSource` or `ItemTemplate` aside when `is_changing()`. Use `is_busy()`, which also covers a running layout pass (235-237). **Two more lines are needed:** the code after measure (1042) and after arrange (1084) looks only at `deferred_changes`. It must also look at `deferred_properties`, or the change waits until something else happens. A property that changes twice keeps its first old value and is read again at the flush; the code does that already.
2. **No borrow across a call.** Change the methods of `ElementManager` to `&self` with a `RefCell` or `Cell` for each field, as in WinUI, where they are plain members. `em()` then returns `&ElementManager`, and the 41 uses stay. After each call out, read the state again and do not trust an index from before.

Step 1 makes the crash of the item go away. Step 2 is what D-02 asks for. It also covers handlers of `ElementClearing` and element factories of the app.

The deferral differs from WinUI, which throws when a template was there before. It agrees with what Uno's test expects. Write it down.

### Pattern 5: find every borrow

A text search cannot prove it. Two scripts looked for closures of `class_data`, `with_*` and for `let x = y.borrow_mut()` with a call out behind them. They found no real case and **missed the known one**, because `em()` hides the borrow in a return value. What the scan did show:

- Only two functions return a borrow: `flow_layout_algorithm.rs:192` and `lined_flow_layout.rs:830`.
- `text_block.rs:816-824` measures text inside `class_data_mut`. Fonts come from the host there, no handler runs. Harmless today.
- `uno-styling/src/framework_theming.rs:746-764` writes properties of a new brush while a cache is borrowed. The brush has no observers yet. Harmless, but easy to reorder.

**Use a test instead.** In debug builds count the open closures of the accessors in `uno-props/src/dependency_object.rs:207-304`. In `enter()` assert that the count is 0. Then each existing test in the workspace that raises an event looks for borrows. It costs nothing in release. It does not see other `RefCell`s, so the two functions above are fixed or checked by hand. If the assert finds many harmless places, list them in the plan and fix them there; do not weaken the assert.

For the lost payloads: read the payload and use the default when it is gone. For ContainerContentChanging that means: no phase callback is registered. The other four use `cancel = false` and no new focus target.

### Pattern 6: numbers, where WinUI checks them

WinUI checks in `SetEffectiveValue`, after the value was made to fit the property: `ValidateCValue(pDP, *pValue, valueType)` (`winui: src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp:1570`). Custom properties are skipped (1548). **Only properties that are stored as a float are checked** (`TypeTableStructs.h:508-514`): default is "no infinity, no NaN" (3275-3288). A double that is stored as a double is not checked at all.

**So do not reject NaN and infinity for every number.** `NumberBox.Value`, `ProgressRing.Value`, `VariableSizedWrapGrid.ItemWidth` and `ComboBox.MaxDropDownHeight` are legal with NaN or infinity, and tests here pin that (`uno-element/tests/range.rs:525-527`, `text_input.rs:2810, 2942`).

Extend `validate_float_value` (`property_system.rs:289-311`) with WinUI's list. These are the float properties found in WinUI's type model; keep those that the port has:

| Class | Properties |
|-------|-----------|
| Shape | StrokeMiterLimit, StrokeThickness, StrokeDashOffset |
| Line, Rectangle | X1, Y1, X2, Y2; RadiusX, RadiusY |
| EllipseGeometry, RectangleGeometry, ArcSegment | RadiusX, RadiusY; RotationAngle |
| Brush, GradientStop | Opacity; Offset |
| StackPanel, Grid | Spacing; RowSpacing, ColumnSpacing |
| Popup | HorizontalOffset, VerticalOffset |
| Rotate, Scale, Skew, Translate, CompositeTransform, PlaneProjection | all numbers |
| TextBlock, RichTextBlock, ContentPresenter, Block, Paragraph | LineHeight, TextIndent |
| ListViewItemPresenter, GridViewItemPresenter | DisabledOpacity, DragOpacity, ReorderHintOffset |
| RowDefinition, ColumnDefinition | Min and Max: no NaN, not negative; infinity is allowed |
| TextBlock, RichTextBlock, TextElement, Control, ContentPresenter | FontSize: finite and above 0 |

The list is a lower bound: it was made by a script over the model and it misses properties that are marked in another way (Width itself is missing, for example). Geometry and transforms have a check of their own already (`geometry.rs:442-452`, `transform.rs:212`); do not check twice.

**Far too large:** WinUI checks the value **as a float**. `1e300` becomes infinity there and is rejected. The port checks the `f64`, lets it pass and makes infinity later with `as f32`. Check `(*value as f32)`. That closes "far too large" for all these properties in one place. Properties for which infinity is legal keep it.

Also in WinUI: `Grid.Row` and `Grid.Column` not below 0, spans above 0; padding and border thickness not negative on eight listed properties (NaN passes); `Border.CornerRadius` finite and not negative (3294-3405). Compare with what the port has and add what is missing.

**Cost:** one `match` on an integer for each write of a number. The function runs today already.

**Measure and Arrange:** all callers pass `UIElement::measure` (427) and `UIElement::arrange` (518). Neither returns a result, and an element that returns early stays dirty; the layout loop would then run 250 rounds in each frame. So do not return early. **Replace NaN by 0 (for arrange also infinity), record it, and go on.** WinUI fails the call instead; this is a deviation.

**VariableSizedWrapGrid:** `items_per_line = items_per_line.min(tile_count)`, where the tile count is the sum of spans in that direction. No item can stand beyond that sum, so the result is the same. For huge spans limit the sum as well, for example to 65,536. A property test compares old and new for small sizes.

**Dashes:** in the factory (all callers pass there):

- If any interval or the offset is not finite, stroke without dashes, as `shape.rs` does for negative and all-zero arrays. Test before `max(0.0)` runs. This changes what a NaN dash draws today (a dash of length 0); name it in the deviation record. No golden uses one as far as the code shows; the goldens prove it.
- In `endpoint_dash_state` stop when the walk is pointless: when a step does not move `position`, or after a fixed number of rounds. Return `InRenderedDash` then. **Do not rewrite the loop as a formula.** Another way of rounding could move a pixel in a golden (D-90).

### Pattern 7: a weak list that stays small

```rust
// uno-composition/src/composition_object.rs - replaces the body of add_dependent [sketch]
let mut known = false;
list.retain(|weak| match weak.upgrade() {
    Some(strong) => { known |= strong.ptr_eq(dependent); true }
    None => false,
});
if !known { list.push(dependent.downgrade()); }
```

This costs the same as today, because `add_dependent` walks the whole list already. A list with only living users stays as long as their number; D-04 asks for no more.

Dropping the upgraded reference inside `retain` must not be the last one, or a release runs inside the borrow. `transform.rs:126` does the same on the UI thread today, and the object cannot die in between.

Setters that replace an object also call `old.remove_dependent(..)`. **Care:** the same brush can be fill and stroke of one shape, and the same clip can be used twice in one visual. Remove only when no other slot of this object still holds the old one.

**Proof:** a test in the crate makes 10,000 shapes one after the other with one brush and drops each. The list has at most one or two entries at the end. A second test sets 10,000 brushes on one shape and looks at an old brush. It needs a length accessor with `#[cfg(test)]` or `pub(crate)`.

### Anti-Patterns to Avoid

- **A mark for each control.** Plan 11-17 did that for three controls because their events have an order to keep. The next control forgets it.
- **Refusing the property write.** Framework code that cleans up would fail halfway.
- **Refusing without tripped mode.** The app hangs for 2^N calls.
- **Reporting from inside the nested call.** The handler of the report would run with a full stack.
- **Rejecting NaN everywhere.** It breaks theme styles that set `Width` to NaN, NumberBox and ProgressRing.
- **Early return from `measure` for NaN.** The element stays dirty, see above.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Free stack on each system | Calls to the system, or a crate | Address of a local against a base, plus a count | No `unsafe`, no crate, works in the browser through the count |
| An error channel | A new event or a new C export | `UnhandledException` and the diagnostics records | Both exist, also in C |
| Queue for changes in layout | A new queue | `deferred_properties` | It is there and has the right order |
| Which numbers are legal | A new rule | WinUI's list | D-03 |
| Weak list clean-up | A timer or a sweep pass | `retain` on add | Three files here do it |

## Runtime State Inventory

Not a rename or migration phase. Nothing stored, registered or configured outside the repository changes. Generated files that must be made again: the two x:Bind fixtures named in pattern 3.

## Common Pitfalls

### Pitfall 1: the red test ends the test program
**What goes wrong:** a stack overflow cannot be caught. The whole test binary dies, and the log shows no failed test.
**How to avoid:** run the new test alone before the fix and copy its output into the summary. Use a thread with `.stack_size(1024 * 1024)`; test threads have 2 MiB and hide the fault. Keep it in its own file.

### Pitfall 2: an endless loop in a red test blocks CI
**How to avoid:** let the handler of the test count, and panic at 10,000. Then the test is red and ends. The security audit saw 100,000 rounds of x:Bind.

### Pitfall 3: the tooltip test proves nothing after phase 14
**Why:** with a `Closed` storyboard the event is raised later (`tool_tip.rs:731`).
**How to avoid:** a tooltip without a template, and AppBar as the second case.

### Pitfall 4: a stop leaves a control half open
**Why:** in tripped mode internal handlers are skipped.
**How to avoid:** the test looks at `IsOpen`, at the number of open popups and at a second normal round after the stop.

### Pitfall 5: honest chains hit the limit
**Why:** debug builds use much more stack than release builds.
**How to avoid:** zero trips over the whole suite, in debug and in release. A trip in the suite is a finding, not a reason to raise the limit without a look.

### Pitfall 6: the number check rejects a value of the framework
**Why:** `let _ = x.set_value(..)` is common here and swallows the error. A rejected value is then silent.
**How to avoid:** add the list in small groups, run the whole suite and the goldens after each. If a golden moves, stop (D-90).

### Pitfall 7: animated values
**Why:** WinUI checks them too, because `SetAnimatedValue` ends in `SetEffectiveValue`. If the port's animation path skips `validate_float_value`, an animation can still write NaN. Not checked here. [ASSUMED]
**How to avoid:** one test with a `DoubleAnimation` to NaN on `StrokeThickness`. An overshoot below 0 on Width must not become a new error without a comparison with WinUI.

### Pitfall 8: the size budget
**Why:** the guard and texts add code to the size builds.
**How to avoid:** run `cargo xtask size`. The budget must not change (D-90). Keep the texts short and in one function.

## Code Examples

The sketches are in patterns 1 and 7. The test for the first plan:

```rust
// crates/uno-element/tests/app_faults.rs - sketch
extern "C" fn close(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) { /* IsOpen = false */ }
extern "C" fn open(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) { /* IsOpen = true */ }

#[test]
fn tool_tip_handlers_that_undo_each_other_are_stopped() {
    std::thread::Builder::new().stack_size(1024 * 1024).spawn(|| {
        // 1. ToolTip without template, Opened -> close, Closed -> open, UnhandledException -> count.
        // 2. IsOpen = true returns.
        // 3. exactly one report; its text names ToolTip and the event.
        // 4. remove both handlers; open and close once: each event comes once, no popup is left.
        // 5. a binding and a brush change made now still work.
    }).unwrap().join().unwrap();
}
```

A second test uses handlers that write `IsOpen` twice. Without tripped mode it does not end.

## Upstream tests

| Upstream test | State here | Do |
|---------------|-----------|----|
| `uno: Given_ItemsRepeater.cs:1603 When_ItemTemplate_Set_To_Custom_ElementFactory_During_Layout_Then_It_Realizes_The_Next_Items` | `n/a:the port ignores ItemTemplate changes during layout (items_repeater.rs re-entrancy deviation)` | **Port it.** With the deferral the reason is no longer true. Set it to `ported` in the inventory. The Rust test must be named `when_item_template_set_to_custom_element_factory_during_layout_then_it_realizes_the_next_items` and stand in `uno-element`, the crate that owns the citing file (`tests/items_repeater_scroll.rs` has its neighbours) |
| `uno: Given_FrameworkElement_Layouting.cs When_MaxWidth_NaN` | ported | Must stay green |
| `uno: Given_CommandBar.cs When_IsOpen_True_LayoutCycle`, `Given_ScrollViewer.cs When_SCP_Content_EmptySized_WithMargin_LayoutCycle` | ported | Must stay green |
| `winui/uno: LayoutTests VerifyStackLayoutCycleShortcut` | ported | Must stay green |
| `uno: KeyboardAcceleratorTests.cs VerifyButtonFlyoutDoesNotIntroduceStackOverflow` | ported | Must stay green |
| `uno: Given_Layouter_MeasureException.cs When_MeasureThrowsOnce_Then_Recovers_On_Reinvalidate` | n/a (no exceptions in measure) | Stays n/a |
| `uno: When_Shape.cs`, 19 dash rows | n/a "not a hit-testing case" | Pictures, not faults. Leave them |
| VariableSizedWrapGrid integration tests | inventory exists | Must stay green with the clamp |

A search by name in the tests of Uno and WinUI found **no** test for handlers that undo each other, for bad dashes, for a growing list of dependents, or for an endless `Loaded`. These tests are new and belong to the port.

Rules: `cargo xtask port-status --check` fails for `undecided` and for `ported` without a Rust test of the mapped name with an assertion (`tracking/README.md`).

**Deviation records to write:** the general guard and its limits; the app goes on when nobody handles the report; the budget of the five loops; ItemsRepeater defers instead of throwing; NaN in Measure and Arrange becomes 0; the clamp of VariableSizedWrapGrid; dashes that are not finite stroke solid.

## Recommended cut into plans

The research summary of the milestone guessed five plans. Six fit better, because the files then do not overlap within a wave.

| Plan | Wave | Content | Main files |
|------|------|---------|-----------|
| **28-01** Handlers that undo each other are stopped (thin slice) | 1 | Guard at the four places, tripped mode, record, report. ToolTip and AppBar in tests on a 1 MiB stack. Bytes for each round, debug and release. Suite with zero trips | `uno-props/src/{handler_nesting,events,property_system,diagnostics}.rs`, `uno-styling/src/application.rs`, new `uno-element/tests/app_faults.rs` |
| **28-02** Dashes, effects, dependents (CO-47, CO-48, CO-52) | 1 | Patterns 6 (dashes) and 7, 4-byte uniforms, message of a failed effect | `uno-gfx-skia/src/*`, `uno-composition/src/*` |
| **28-03** No borrow while app code runs (CO-16, CO-84) | 2 | Deferral and `&self` in the repeater with its loop budget, five payloads, debug check in `enter()`, upstream test, NumberBox test | `uno-element/src/repeater/*`, `modern_collection_base_panel_container_content_changing.rs`, `focus_manager.rs`, `navigation_view.rs`, `uno-props/src/dependency_object.rs` |
| **28-04** Numbers (CO-55, properties) | 2 | Property list, Measure and Arrange, VariableSizedWrapGrid | `uno-props/src/property_system.rs`, `ui_element.rs`, `variable_sized_wrap_grid*.rs` |
| **28-05** Loops with a budget (CO-85) | 2 | Loaded, x:Bind, selection, collection | `event_manager.rs`, `selectors/selector.rs`, `observable_vector.rs`, `uno-xamlc/src/bind/bindable.rs` and fixtures |
| **28-06** All pairs, C interface, browser, owner | 3 | A test for each row of the CO-30 table and each direct site, report in C, bytes in the browser, check by the owner | tests, `uno-capi/tests`, only if a test fails: the control |

28-01 stops and reports when the suite trips or when a control does not work after a stop. No plan expects a changed picture. 28-02 and 28-04 run the goldens to prove it.

## Files that phases 13, 14 and 15 probably change too

Phases 13 and 14 have only a context file today. **All overlaps are [ASSUMED]** from their goals.

| File | Here | Other phase | Advice |
|------|------|-------------|--------|
| `tool_tip.rs`, `tests/tool_tip.rs` | not touched; tests go to a new file | 14: tooltips fade | Do not edit. If 28-06 finds a fault there, do it after phase 14 |
| `uno-xamlc/src/bind/bindable.rs` and generated fixtures | 28-05, a few lines | 14: XAML prefixes change the compiler and may make all fixtures again | Highest risk. Merge first, then generate again; never merge generated files by hand |
| `selectors/selector.rs`, `observable_vector.rs` | 28-05 | 13: ListBox and FlipView (selection by swipe) | Small, one loop each |
| `text_editing/number_box.rs` | test only | 14: text boxes | No conflict |
| `focus_manager.rs`, `navigation_view.rs` | 28-03, two lines each | 14: keys and access keys | Small |
| `event_manager.rs`, `events.rs` | 28-01, 28-05 | 13 and 14: routed input goes through them, but should not change them | Small |
| `ui_element.rs` (measure, arrange) | 28-04 | 13: zoom, manipulation in the same file, other functions | Small |
| `property_system.rs` | 28-01, 28-04 | 14: theme animations write animated values | Small |
| `commands/app_bar.rs`, `flyout_base.rs`, `split_view.rs` | not touched | 14: fades and accelerators | No conflict |
| `scrolling/*`, `button.rs`, FlipView, `direct_manipulation` | not touched | 13 | No conflict |
| Hosts, `composition_target.rs`, `uno-dispatch`, `host_contract.rs` | **not touched** | 15: one host driver | Keep it so. The next pass for `Loaded` uses `schedule()` in `event_manager.rs` |

## State of the Art

Not applicable: no outside technology changes in this phase.

## Assumptions Log

| # | Claim | Section | How sure | Risk if wrong |
|---|-------|---------|----------|---------------|
| A1 | 512 KiB and 250 levels are safe and high enough | Pattern 1 | Medium | A crash remains, or an honest chain is stopped. 28-01 measures |
| A2 | The main thread on Windows has 1 MiB | Pattern 1 | High | The limit is only too careful |
| A3 | The browser engine has a stack of about 1 MB that addresses do not show | Pattern 1 | Medium | The count is too high for the browser. 28-06 measures |
| A4 | Controls work after a stop although internal handlers were skipped | Pattern 1 | Medium | The tree must be marked dirty, or internal records need a flag |
| A5 | Skia keeps `half` uniforms as 4-byte floats | CO-48 | High | Wrong size again. A test can ask the effect for its uniform size |
| A6 | Skia rejects dash intervals that are not finite, and has a limit for the number of dashes | CO-47 | Medium | Drawing is slow for tiny dashes; the check in the factory covers NaN |
| A7 | D2D rejects negative and bad dash patterns | CO-47 | Low | Only the wording of the deviation changes |
| A8 | A handler that refreshes x:Bind for ever overflows the stack in WinUI | CO-85 | Medium | Only the wording changes |
| A9 | The list of float properties is complete enough | Pattern 6 | Medium | A property stays unchecked; add it when found |
| A10 | The animation path skips the number check, or not | Pitfall 7 | Unknown | An animation to NaN still passes. One test tells |
| A11 | The reset during a LinedFlowLayout pass is lost | CO-16 | Medium | Nothing; the deferral covers both |
| A12 | The files of phases 13 and 14 in the table | Overlap | Medium | More merges |
| A13 | The Windows host handles input between two dispatcher passes | Pattern 3 | High | An endless `Loaded` would still block input; 28-05 tests it |

## Open Questions (RESOLVED)

The owner accepted every default on 2026-12-30: D-05 to D-09 in 28-CONTEXT.md, in the same order.

At most five, each with a default. The planner can go on with the defaults.

1. **Should ToolTip, SplitView and NavigationView raise their events on the next pass, as WinUI does?**
   - Known: WinUI queues them, so an endless pair never nests there. The port raises them in the call; plan 11-17 chose that for Popup, Flyout and ComboBox.
   - **Default: no.** The guard stops them. Order and timing of events stay as they are.
   - Otherwise: one more plan, tests about the order change, and phase 14 works in the same tooltip code.
2. **What happens to `Loaded` handlers that add elements for ever?**
   - Known: WinUI hangs. The app can be kept usable.
   - **Default:** 250 rounds, one report, then one round for each pass. Every element still gets its `Loaded`. The app stays usable, but it keeps working and its memory grows slowly, because the app goes on adding elements.
   - Otherwise: cut the chain. Then some elements never get `Loaded`.
3. **`ItemTemplate`, `ItemsSource` or `Layout` changed by a handler during the layout of an ItemsRepeater?**
   - Known: WinUI throws (except for the first template). Uno takes a new template at once. The port ignores the change, and the property then shows a value that is not used.
   - **Default:** apply the change right after the pass.
   - Otherwise: keep ignoring it with an error record. Then only the crash for the first template is fixed, and the Uno test stays n/a.
4. **How does the owner check this phase?**
   - **Default:** a small example program with one button for each fault, outside the catalog. No catalog page, because that could change pictures of the catalog.
   - Otherwise: a catalog page, with new or changed goldens that the owner must approve.
5. **The four runtime effects that do not compile (CO-48).**
   - Known: Uno has the same fault, and nothing in the port uses them.
   - **Default:** fix sizes and message, leave the effects as they are.
   - Otherwise: write new SkSL for them. That is a new feature with new pictures.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust | all plans | yes | pinned `1.100.1` in `rust-toolchain.toml` | - |
| Node.js | GSD tools, browser tests | yes | not read | - |
| WinUI and Uno sources at the pins | comparison | yes | `14364e6c`, `2644c82a6f` | - |
| Browser build tools (`tools/wasm`) | 28-06 only | not checked | - | Run the measurement in CI, or ask the owner |

**Missing dependencies with no fallback:** none known.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test` (built in), no extra crate |
| Config file | none; workspace `Cargo.toml` |
| Quick run command | `cargo test -p uno-props --test handler_nesting` and `cargo test -p uno-element --test app_faults` |
| Full suite command | `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask port-status --check` (all as in `.github/workflows/ci.yml`) |

### Phase Requirements -> Test Map

| Req | Behavior | Type | Command | File exists? |
|-----|----------|------|---------|--------------|
| OBJM-10 / CO-30 | Endless ToolTip and AppBar pair stops, one report, control works again | integration | `cargo test -p uno-element --test app_faults` | No, 28-01 |
| CO-30 | Two writes per handler end quickly (tripped mode) | unit | `cargo test -p uno-props --test handler_nesting` | No, 28-01 |
| CO-30 | Two property callbacks that write each other's property: once as observers, once as `changed` in the metadata, once as the hook of an app class | unit | same | No, 28-01 |
| CO-30 | NavigationView, SplitView, `Flyout.Opening`, CommandBar, ValueChanged | integration | `app_faults` | No, 28-06 |
| CO-30 | The C slot gets the report, no unwinding | integration | `cargo test -p uno-capi --test app_faults` | No, 28-06 |
| CO-16 | First template and later template set in `ElementPrepared` | integration | `cargo test -p uno-element --test items_repeater` or `app_faults` | No, 28-03 |
| CO-84 | Payload taken or replaced by a handler, five places | integration | `app_faults` | No, 28-03 |
| CO-84 | Nested write in NumberBox behaves as WinUI | integration | `app_faults` | No, 28-03 |
| D-02 | No open borrow at a handler | debug assert in all tests | full suite | No, 28-03 |
| CO-55 | NaN is measured once; NaN and `1e300` are rejected at the property | unit | `cargo test -p uno-element --test layout`, `cargo test -p uno-props` | Partly |
| CO-55 | `ItemWidth = 1e-6` and huge spans use little memory; same result as before for small sizes | integration | `cargo test -p uno-element --test panels_vswg` | File yes, cases no |
| CO-47 | Tiny, NaN, infinite dashes with round caps end | unit | `cargo test -p uno-gfx-skia --test dashes` | No, 28-02 |
| CO-48 | Uniform bytes; the message of a failed effect is not empty | unit | `cargo test -p uno-gfx-skia --test effects` | File yes, cases no |
| CO-52 | 10,000 short-lived shapes and 10,000 replaced brushes leave the list small | unit | `cargo test -p uno-composition` | No, 28-02 |
| CO-85 | Endless `Loaded`, x:Bind, selection, collection stop or spread; input still works | integration | `app_faults`, `cargo test -p uno-xamlc --test xbind` | No, 28-05 |
| D-90 | Pictures unchanged | golden | `cargo test -p uno-host-headless --tests -- golden`, `cargo test -p catalog --test goldens_catalog` | Yes |
| All | The app is usable after each fault | by the owner | example program | No, 28-06 |

### Sampling Rate
- **Per task commit:** the quick commands and the test file of the changed crate.
- **Per wave merge:** the full suite and the goldens.
- **Phase gate:** full suite green, zero trips of the guard outside the tests that ask for one, size budget unchanged.

### Wave 0 Gaps
- [ ] `crates/uno-props/tests/handler_nesting.rs`, `crates/uno-element/tests/app_faults.rs` - in 28-01
- [ ] `crates/uno-gfx-skia/tests/dashes.rs` - in 28-02
- [ ] `crates/uno-capi/tests/app_faults.rs` - in 28-06
- [ ] A counter of trips that a test can read, so that "zero trips" can be checked
- No framework to install.

## Security Domain

`security_enforcement` is on, ASVS level 1, high threats block. The faults here are about availability. They come from the app's own code or its data, so none is an attack across a border unless the numbers come from outside, for example from a file or a server.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | - |
| V3 Session Management | no | - |
| V4 Access Control | no | - |
| V5 Input Validation | yes | Checks at the property, in Measure/Arrange and in the drawing factory |
| V6 Cryptography | no | - |

### Known Threat Patterns

| Pattern | STRIDE | Severity (proposal) | Standard Mitigation |
|---------|--------|---------------------|---------------------|
| Handlers nest until the stack is full (T-11-39) | Denial of service | low | Guard |
| Endless loops (T-9-72, T-9-73, first part of T-08-95) | Denial of service | low | Budget |
| Numbers from data fill the memory or hang the drawing | Denial of service | medium | Checks |
| Second borrow or lost payload ends the process (T-11-40, T-08-95) | Denial of service | low | Deferral, default values |
| Unwinding across the C interface | Tampering (undefined behaviour) | high if it happened | The guard returns, it never panics; `catch_unwind` stays |
| The report shows app data | Information disclosure | low | The text holds type and event names only, no values |

The plans can close T-11-39, T-11-40, T-9-72, T-9-73 and T-08-95.

## Project Constraints (from CLAUDE.md)

- Rust only. WinUI C++ is the source, Uno the guide. One upstream file to one Rust file, tests ported with the code, no `todo!()`.
- No new dependency without asking. No push and no pull request without asking. Conventional Commits.
- "Done" means that it builds and the relevant tests pass.
- C interface: only scalars and pointers, never unwind across it, callbacks are `extern "C" fn(ctx, ..)`.
- Binary size is a design input: thin generics, function pointers and no stored closures, no start-up registration for each type.
- WebAssembly and size builds use `panic = "abort"`. A panic there ends the app, so a caught panic is no fix.
- Work goes through GSD plans. The executor works in its own worktree.
- Repository is public: no personal data, machine names or user paths.

## Sources

### Primary (HIGH confidence)
- This repository at `36345352`: the files and lines named above. `28-CONTEXT.md`, `ROADMAP.md`, `REQUIREMENTS.md`, `v1.0-CARRYOVER.md`, `08-SECURITY.md`, `09-SECURITY.md`, `11-SECURITY.md`, `tracking/README.md`, `tracking/deviations/11-17-reopen-limit.md`, the inventories in `tracking/upstream-tests/uno`.
- WinUI C++ at `14364e6c`: `PropertySystem.cpp`, `TypeTableStructs.h`, the type model in `XCPTypesAutoGen`, `UIElement_Partial.cpp`, `LayoutManager.h`, `eventmgr.cpp`, `Popup.cpp`, `ToolTip_Partial.cpp`, `AppBar_Partial.cpp`, `FlyoutBase_partial.cpp`, `NavigationView.cpp`, `ItemsRepeater.cpp`, `ElementManager.cpp`, `NumberBox.cpp`, `VariableSizedWrapGrid_*.cpp`, `shape.cpp`, `doublecollection.h`.
- Uno C# at `2644c82a6f`: `Given_ItemsRepeater.cs`, `Given_FrameworkElement_Layouting.cs`, `SkiaEffectFuser.cs`.

### Tertiary (LOW confidence)
- Knowledge about Skia, D2D, browser stacks and default stack sizes. All marked [ASSUMED].

No web source was used.

## Metadata

**Confidence breakdown:**
- Causes: HIGH - each chain was read; none was run
- What WinUI does: HIGH for the named files; MEDIUM for "no general guard", which rests on a search without a hit
- Guard numbers and behaviour after a stop: MEDIUM - must be measured in 28-01
- Overlap with phases 13 and 14: MEDIUM - they have no plans yet

**Research date:** 2026-12-30
**Valid until:** 2027-01-29, or until phase 13 or 14 is merged; check the line numbers then

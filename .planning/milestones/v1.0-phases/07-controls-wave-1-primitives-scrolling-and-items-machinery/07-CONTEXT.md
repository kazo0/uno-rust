# Phase 7: Controls Wave 1 - Primitives, Scrolling and Items Machinery - Context

**Gathered:** 2026-12-18
**Status:** Ready for planning

<domain>
## Phase Boundary

Tier 1 primitives, scrolling, virtualisation, navigation and the automation peer tree are ported, each control shipping its peer, `TemplateSettings`, exact part names, `GoToState` call sites and upstream tests in the same pass.

Scope is fixed by ROADMAP.md §Phase 7: CTRL-01, CTRL-04, LAYT-03, LAYT-04, LAYT-05, A11Y-01, APP-02, across plans 07-01..07-09. Tier 2 controls and the control catalog (Phase 8), the host UIA provider / high-contrast platform pass (A11Y-02, Phase 8), the build-time XAML compiler and `x:Bind` (Phase 9), the WASM host (Phase 10) and the C# projection (milestone two) are out of scope.

</domain>

<decisions>
## Implementation Decisions

### Scroll engine architecture
- **D-01:** **Uno's managed `ScrollViewer` is the one scroll engine.** Port Uno's managed `ScrollViewer` (`ScrollContentPresenter`, `ScrollBar`, `ScrollViewer` logic) over the Phase 5 gesture recogniser and inertia processor (Phase 5 D-12). WinUI's `ScrollViewer`/`ScrollPresenter` split is not ported; `ScrollPresenter` does not enter the API model in this phase. — **Reversibility:** costly — every scrolling control, the ported scroll tests and the scroll feel constants attach to this engine; swapping to WinUI's `ScrollPresenter` later rewrites the scroll family.
- **D-02:** **`BringIntoView` and `EffectiveViewport` follow WinUI's placement on the base types.** `BringIntoView` lives on `UIElement`, `EffectiveViewport` / `EffectiveViewportChanged` on `FrameworkElement`; the remaining scroll members (`ChangeView`, `ScrollToHorizontalOffset`, `Extent`/`Viewport`, `ScrollBarVisibility`, snap points) live on `ScrollViewer`. Base types carry the members with internal hooks the scroll containers register into. — **Reversibility:** costly — the members are public API-model surface with generated C ABI bindings and are called by ported upstream tests.
- **D-03:** **ScrollViewer receives all scroll input through Phase 5's routed input and gesture recogniser.** It subscribes to the routed pointer/manipulation events and the recogniser, plus direct wheel and keyboard handling, as Uno's `ScrollViewer.Managed.cs` does. No second input path; headless tests drive it with the Phase 5 input helper (`window_input`). — **Reversibility:** reversible — internal wiring between existing Phase 5 seams.

### Automation peer surface
- **D-04:** **The full WinUI UIA model enters the API model in Phase 7.** `AutomationPeer`, `FrameworkElementAutomationPeer`, per-control peer classes, all ten pattern interfaces (Invoke, Toggle, Selection, Value, RangeValue, ExpandCollapse, Scroll, Grid, Window, Text), `AutomationProperties` and the control-type enums become public API-model types. Patterns with no Tier 1 implementer are declared and return null. — **Reversibility:** costly — the types enter the API model with append-only `ids.lock` IDs and the generated C ABI, forming a published contract for the Phase 8 host bridge and the milestone-two projection.
- **D-05:** **The peer tree is walkable in Rust and reachable through the generated C ABI; the OS UIA host bridge is Phase 8.** Headless tests walk the tree from the window root and query patterns and `AutomationProperties.*`. The types flow into `bindings/c/uno.h` through the normal API-model generation; no dedicated `uno_automation_*` exports are added in Phase 7. — **Reversibility:** reversible — the ABI export surface can be added later without changing the peer model.
- **D-06:** **Peer lifecycle and event raising are in Phase 7.** Port `OnCreateAutomationPeer`, `CreatePeerForElement`, `PeerFromElement` caching, and the raising hooks (`RaiseAutomationEvent`, `RaisePropertyChangedEvent`, `RaiseStructureChangedEvent`) as WinUI does, so Phase 8's host bridge only forwards events to UIA. — **Reversibility:** reversible — additive hooks on the peer base.

### ItemsRepeater source and API
- **D-07:** **WinUI's C++ `src/controls/dev/Repeater` at the 1.6-stable pin is the source of truth** for `ItemsRepeater` and the `Layout` abstraction; Uno's C# `ItemsRepeater`/`Layout` port guides edge cases. This follows the standard WinUI-wins rule (Phase 2 D-13, Phase 3 D-02) rather than Phase 5 D-12's gesture exception. — **Reversibility:** reversible — internal porting rule; deviations go to `tracking/deviations` with citations.
- **D-08:** **Every public WinUI ItemsRepeater/Layout type enters the API model:** `ItemsRepeater`, `Layout`, `VirtualizingLayout`, `VirtualizingLayoutContext`, `NonVirtualizingLayout`, `NonVirtualizingLayoutContext`, `StackLayout`, `UniformGridLayout`, `FlowLayout`, `ElementFactory` (with its Get/Recycle args), `RecyclePool` (`RecyclePool`) and `ItemsRepeaterScrollHost` if public in WinUI. Only internal helpers stay private. — **Reversibility:** costly — these are public API-model types with append-only `ids.lock` IDs and generated C ABI bindings; custom-layout subclassing and the projection build on them.
- **D-09:** **ItemsRepeater/Layout and the ItemsControl virtualising panels are separate upstream-mapped ports.** `ItemsRepeater` + layouts and `ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`, `ItemContainerGenerator` each stay one-upstream-file-to-one-Rust-file modules, sharing only existing base pieces (`ObservableVector`, `ItemCollection`, `Panel`, scroll offsets). No shared internal virtualisation core. — **Reversibility:** reversible — internal structure; the tracker mapping stays clean.

### Stress page and measurement
- **D-10:** **The 100,000-item stress page is built by a Rust headless stress harness from shared page-builder code.** The builder constructs both pages — 100k templated items in an `ItemsStackPanel` and in an `ItemsRepeater` with `StackLayout`, `UniformGridLayout` and `FlowLayout` — runs on the fake clock, drives scripted scroll frames, and asserts visible-only materialisation and container recycling. The same builder can be mounted in the Win32 host for a visual look. — **Reversibility:** reversible — harness and page builder are additive test/tool code.
- **D-11:** **The harness writes a checked-in JSON measurement record under `baseline/`.** Per layout: peak allocated bytes, live container/object count, frame time p50/p95/max over the scripted scroll, commit, build profile and machine info, so a later comparison with the Phase 1 baseline is a diff of two records. — **Reversibility:** reversible — record file format and location are regenerable.
- **D-12:** **Correctness is gated; performance is recorded, not gated.** Materialisation and recycling assertions run in the normal test suite (small counts) and in the 100k stress run; frame-time and memory numbers are informational until a baseline comparison exists. — **Reversibility:** reversible — a perf threshold gate can be added once the comparison exists.

### Carried forward (not re-decided)
- **D-13 [informational]:** WinUI C++ at `winui3/release/1.6-stable` `14364e6c` wins on disagreement except where Phase 5 D-12 says otherwise (gesture recogniser and inertia: Uno is the source of truth); Uno `2644c82a6f` guides; differences go to `tracking/deviations` with citations (Phase 2 D-13, Phase 3 D-02).
- **D-14 [informational]:** The Fluent theme corpus is Uno's `src/Uno.UI.FluentTheme` embedded in the binary (Phase 6 D-01..D-03); the template-contract suite (CTRL-04) is keyed to it. Templates use the `TemplateFactory` recipe seam (Phase 4 D-05).
- **D-15 [informational]:** Popups are in-window only (Phase 5 D-10); Phase 5 ported `Popup`/`FlyoutBase`/`ToolTipService` behaviour and deferred peers, `TemplateSettings`, visual states, default styles and menu item types to Phase 7/8 (Phase 5 D-09). Plan 07-09 completes Popup and ToolTip on that layer.
- **D-16 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22). Checked 2026-12-18: `ScrollViewer`, `ScrollBar`, `Thumb`, `RepeatButton`, `ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`, `ItemContainerGenerator`, `AutomationPeer`, `FrameworkElementAutomationPeer`, `AutomationProperties`, `Frame`, `Page`, `ToolTip`, `Popup`, `Border`, `Viewbox`, `Image`, `TextBlock`, `ContentControl`, `ContentPresenter`, `UserControl`, `Control`, `ButtonBase` are in `api/model/uno-api.json`; `ScrollPresenter`, `ItemsRepeater`, `Layout`, `StackLayout`, `UniformGridLayout`, `FlowLayout`, `ElementFactory`, `RecyclePool` are not.
- **D-17 [informational]:** Strict diagnostics are the Phase 4 D-06 host-set sink flag (permissive default, strict in CI); the port tracker and stub gate are CI gates; a ported test counts only if it exists, asserts something and passes in the same run.
- **D-18 [informational]:** Dependencies are approved as a set per phase (Phase 1 D-13/D-15). No new crate is anticipated; anything unanticipated is asked about before adding.

### Owner decisions after research (2026-12-18, owner-confirmed)
- **D-01a:** **ScrollViewer zoom is in scope.** Uno's managed engine (D-01) implements zoom and `ZoomMode`/`ZoomFactor`/`ZoomToFactor` are public ScrollViewer surface; plan 07-19 ports it. Overrides research assumption A5.
- **D-07a:** **`ItemsStackPanel`/`ItemsWrapGrid` port from WinUI's C++ ModernCollectionBasePanel family at `14364e6c`** — no Uno exception (standard WinUI-wins rule). Uno's tests guide only. Resolves research Open Question 1.
- **D-08a:** **D-08 keeps the full public surface.** `LinedFlowLayout`, `SelectionModel`, `IndexPath` and `ItemCollectionTransition*` are in Phase 7 scope (no narrowing deviation). Resolves research Open Question 2 and assumption A3.
- **D-19 [informational]:** LAYT-05's wording names `ScrollPresenter`, which D-01 excludes; close it with a `tracking/deviations/` record and a REQUIREMENTS note, and do not add `ScrollPresenter` to the API model. Resolves research Open Question 3.
- **D-20 [informational]:** Missing AutomationPeer `*Core` overridables are added by fixing the XamlOM extractor (scoped to the `IsExcludedFromCore` public-virtual pattern, reviewed diff), not hand-written patches; one API-model batch with a single regeneration. Resolves research Open Question 4.
- **D-21 [informational]:** The Phase 1 baseline has no list-scrolling or memory metric; the stress JSON record uses field names compatible with `baseline/results.json` and the C# counterpart page measurement is a follow-up (not gated, D-12). Resolves research Open Question 5.
- **D-22 [informational]:** The stress harness is a binary in `uno-host-headless` (host crate may read the clock and use `unsafe`); the JSON record is hand-written with no new crate (no `serde_json`; D-18 requires owner approval). Resolves research Open Question 6 / assumption A2.
- **D-24:** **LinedFlowLayout transitions complete immediately (owner-confirmed 2026-12-18).** WinUI's `LinedFlowLayoutItemCollectionTransitionProvider::StartTransitions` animates through Composition `AnimationGroup`/`ScalarKeyFrameAnimation`/`Vector3KeyFrameAnimation`/`CubicBezierEasingFunction`/`ScopedBatch`, which `uno-composition` lacks and REQUIREMENTS lists as v2 (ANIM-05). `StartTransitions` completes each transition immediately through `ItemCollectionTransitionProgress::Complete` (final layout identical, no motion) and the deviation is recorded in `tracking/deviations/07-39-lined-flow-transition-animation.md` with the ANIM-05 revisit condition. — **Reversibility:** reversible — when ANIM-05 lands, the animation body replaces the immediate-complete body.
- **D-23 [informational]:** ListViewBase-only ModernCollectionBasePanel files (Interaction drag reorder, StickyHeaders grouped headers, ICTCP/ContainerContentChanging) move to Phase 8 with ListView (08-04) and are recorded as a deviation; `ItemsStackPanel` still stores its group properties.

### Claude's Discretion
- Crate/module layout for peers, the scroll family, items machinery and navigation within ARCHITECTURE.md's structure.
- Which Uno test files are ported per plan, and the plan order inside the phase.
- Exact harness entry point (`xtask` subcommand vs a test crate), JSON record schema and scripted scroll script.
- `Page`/`Frame` navigation details: transitions, state serialization, `GetNavigationState`.
- How much of the Phase 3-5 partial types (`Control`, `Border`, `TextBlock`, `Image`, `Viewbox`, `Popup`, `ToolTip`) is retrofitted per plan versus extended in place.
- Template-contract suite generator internals and how partially ported files are counted by the port tracker.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions table.
- `.planning/REQUIREMENTS.md` — CTRL-01, CTRL-04, LAYT-03, LAYT-04, LAYT-05, A11Y-01, APP-02; A11Y-02 (Phase 8); out-of-scope table.
- `.planning/ROADMAP.md` §Phase 7 — goal, five success criteria, plans 07-01..07-09; cross-cutting gates at the top.
- `.planning/STATE.md` — Blockers/Concerns (Phase 5 manipulation/inertia dependency; Phase 6 corpus gate).

### Prior decisions and evidence
- `.planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-CONTEXT.md` — D-01..D-03 (embedded Fluent corpus), D-05..D-08 (Application/Window/Windows.*), D-14/D-15 (`add_type`).
- `.planning/phases/05-input-focus-gestures-and-popups/05-CONTEXT.md` — D-09/D-10 (popup scope, in-window), D-12..D-14 (Uno recogniser/inertia source of truth), D-16..D-20 (carried-forward rules).
- `.planning/phases/04-styling-templating-animation-and-binding/04-CONTEXT.md` — D-05 (`TemplateFactory`), D-06 (diagnostics sink/strict flag), D-01a (`Application`).
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-CONTEXT.md` — D-02 (WinUI wins), D-11/D-12 (Uno tests, XAML translated), D-13/D-22 (API model `add_type`).
- `.planning/phases/02-object-model-and-api-model/02-CONTEXT.md` — D-13 (WinUI pin), D-15 (ARCHITECTURE day-one rules).
- `docs/adr/0003-object-storage.md` — storage design; no borrow across callouts.
- `tracking/upstream-tests/README.md` — disposition rules; 33 files hold `awaiting:phase7:*` entries (controls 34, image-surface-release 48, snap-points 11, scrollviewer 9, element-factory 2, …) — this phase's work queue.
- `api/sources/SOURCES.md`, `api/sources/overrides.json` — how types not in XamlOM are added.

### Research
- `.planning/research/ARCHITECTURE.md` §2 (live tree), §3 (input pipeline, manipulation), §5.1 (resource lookup), §5.2 (templates), §6 (host boundary), §7 (C ABI seam).
- `.planning/research/PITFALLS.md` — Pitfall 2 (templates parse but never change state), Pitfall 6 (borrow panics), Pitfall 13 (deviation logging), Pitfall 15 (text/input/accessibility shape controls).
- `.planning/research/STACK.md` — approved crates and "What NOT to use".

### Local upstream sources (read-only)
- `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` — `src/controls/dev/Repeater/` (ItemsRepeater, Layout, StackLayout, UniformGridLayout, FlowLayout, ElementFactory, RecyclePool — D-07); `src/dxaml/xcp/components/` automation peers and `AutomationProperties`; `src/dxaml/xcp/core/core/elements/` (`Frame`, `Page`, `ScrollViewer`, `ContentControl`, `ContentPresenter`, `UserControl`, `Border`, `Viewbox`, `Image`, `TextBlock`); `src/dxaml/xcp/dxaml/lib/` `*_Partial.cpp` peers and controls; `src/dxaml/xcp/core/core/elements/VirtualizingPanel` / `ItemContainerGenerator` family.
- `X:\src\uno` @ `2644c82a6f` — `src/Uno.UI/UI/Xaml/Controls/ScrollViewer/` (`ScrollViewer.cs`, `ScrollViewer.Managed.cs`, `ScrollContentPresenter.cs`, `ScrollBar.cs`, `ScrollPresenter.cs`), `Controls/Primitives/Thumb.cs`, `RepeatButton.cs`, `Controls/ItemsControl/`, `ItemsStackPanel.cs`, `ItemsWrapGrid.cs`, `VirtualizingStackPanel.cs`, `ItemContainerGenerator.cs`, `Controls/ItemsRepeater/`, `Controls/Page.cs`, `Controls/Frame.cs`, `Automation/` peers and `AutomationPeer.cs`; `Uno.UI.Tests` / `Uno.UI.RuntimeTests` for `awaiting:phase7:*` tests.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/uno-element/src/scroll_content_presenter.rs` — Phase 3 scroll content presenter stub; the managed ScrollViewer builds on it.
- `crates/uno-element/src/items_presenter.rs`, `items_control.rs`, `item_collection.rs`, `observable_vector.rs`, `dependency_object_collection.rs` — ItemsControl base, collection types and presenters the virtualising panels attach to.
- `crates/uno-element/src/control.rs`, `content_control.rs`, `content_presenter.rs`, `user_control.rs`, `border.rs`, `viewbox.rs`, `image.rs`, `text_block.rs`, `popup.rs`, `popup_root.rs`, `tool_tip.rs`, `tool_tip_service.rs`, `tool_tip_template_settings.rs`, `shapes/` — existing partial types Phase 7 completes with peers, `TemplateSettings`, parts, `GoToState` and tests.
- `crates/uno-element/src/ui_element.rs`, `framework_element.rs` — where `BringIntoView` and `EffectiveViewport`/`EffectiveViewportChanged` (D-02) land.
- `crates/uno-element/src/gesture_input.rs`, `gesture_events.rs`, `pointer.rs`, `pointer_input.rs`, `focus_manager.rs`, `focus_properties.rs` — Phase 5 input and gesture plumbing the ScrollViewer consumes (D-03).
- `crates/uno-element/src/visual_state_manager.rs`, `control_template.rs`, `template_binding_expression.rs`, `framework_template.rs` — VSM, templates and `TemplateBinding` the controls and template-contract suite use.
- `crates/uno-element/src/namescope/` — `TemplateNameScope`, `FindName` for template parts.
- `crates/uno-element/src/stack_panel.rs`, `grid.rs`, `panel.rs`, `canvas.rs`, `relative_panel.rs`, `wrap_grid.rs` — Panel family and layout base for items panels.
- `crates/uno-element/src/layout_storage.rs`, `layout_manager.rs`, `virtualizing`-adjacent helpers — layout plumbing.
- `crates/uno-element/src/ui_element_collection.rs`, `visual_tree_helper.rs` — tree traversal for peer tree walk.
- `crates/uno-props/`-style metadata: `crates/uno-meta/src/metadata_api.rs` — type/property lookup used by `add_type` patches and `AutomationProperties` attached properties.
- `crates/uno-styling/src/` — `default_styles.rs`, `theme_resource.rs`, `resource_dictionary.rs` — Fluent theme templates the template-contract suite reads.
- `crates/uno-capi/src/exports.rs`, `handles.rs`, `status.rs` — generated C ABI surface for the new API-model types.
- `tools/xtask` — CI gates (stub gate, port tracker, size budget, image diff); the stress harness entry point and template-contract generator join here.
- `tools/oracles/` — C# oracle pattern; the stress record JSON can follow the existing baseline conventions under `baseline/`.

### Established Patterns
- One upstream file maps to one Rust file with a header citing upstream files and SHA. The port tracker and stub gate are CI gates; `todo!()`, `unimplemented!()` and unwaived `#[ignore]` are rejected.
- A ported test counts only if it exists, asserts something and passes in the same run.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi`, the FFI and host crates.
- No `RefCell` borrow is held across a callback; validation runs in `ClassVTable::validate_set`.
- Generated outputs are checked in and drift-checked (`api-gen check`); new public types get append-only `ids.lock` IDs.
- Core is single-threaded, pump-driven, never reads the clock, never spawns a thread.
- Callbacks are `extern "C"` function pointers plus a context pointer, never stored closures; no per-type startup registration.

### Integration Points
- `api/model/uno-api.json`, `api/sources/overrides.json`, `ids.lock` gain the ItemsRepeater/Layout types (D-08) and the full automation peer model (D-04); `bindings/c/uno.h` regenerates.
- `crates/uno-element/src/ui_element.rs` gains `BringIntoView`; `framework_element.rs` gains `EffectiveViewport` / `EffectiveViewportChanged` (D-02).
- `crates/uno-element` gains the scroll family (07-06), virtualising panels + `ItemContainerGenerator` (07-07), ItemsRepeater + Layout (07-08), `Page`/`Frame` navigation (07-05), automation peers (07-01), Tier 1 control completions (07-03/04), Popup/ToolTip completion (07-09).
- `tracking/upstream-tests` `awaiting:phase7:*` dispositions flip to ported as tests land; `tracking/deviations` gains D-01 (no `ScrollPresenter`) and any port deviations.
- `baseline/` gains the stress measurement JSON record (D-11); `tools/xtask` gains the template-contract generator (07-02) and the stress harness entry point.
- `.github/workflows/ci.yml` gains the template-contract suite and stress correctness runs.

</code_context>

<specifics>
## Specific Ideas

- The template-contract suite is data-driven over the real Themes XAML: expected parts exist, every state `GoToState` requests exists, setter targets change value (ROADMAP SC1).
- SC3's stress pages: 100,000 templated items in `ItemsStackPanel` and in `ItemsRepeater` with `StackLayout`, `UniformGridLayout` and `FlowLayout`, materialising only visible containers and recycling on scroll (D-10).
- SC5's peer tree walk starts from the window root and exposes Scroll, Grid, Window and Text patterns where Tier 1 controls support them, and reads `AutomationProperties.*` attached properties.

</specifics>

<deferred>
## Deferred Ideas

- **OS UIA provider / Win32 host bridge and high-contrast platform pass** — Phase 8 (A11Y-02).
- **Control catalog on Skia Desktop** — Phase 8.
- **`ScrollPresenter` public type and WinUI's ScrollPresenter/ScrollViewer split** — deferred; revisit only if a Tier 2 control or the C# projection needs the public `ScrollPresenter` type.
- **Dedicated `uno_automation_*` C ABI exports** — not needed in Phase 7; add with the Phase 8 host bridge if the generated API-model surface is not sufficient.
- **Perf threshold gate for the stress run** — after a baseline comparison exists (D-12).
- **Build-time XAML compiler and `x:Bind`** — Phase 9.
- **WASM host** — Phase 10.
- **C# projection** — milestone two.

</deferred>

---

*Phase: 7-Controls Wave 1 - Primitives, Scrolling and Items Machinery*
*Context gathered: 2026-12-18*

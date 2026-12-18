# Phase 7: Controls Wave 1 - Primitives, Scrolling and Items Machinery - Research

**Researched:** 2026-12-18
**Domain:** Porting WinUI/Uno Tier 1 controls, the scroll engine, virtualisation, ItemsRepeater, Frame navigation and the automation peer tree into the Rust core
**Confidence:** MEDIUM. The codebase seams and upstream file inventory were checked this session. Scope sizing and the ItemsStackPanel source-of-truth choice are judgement calls.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Scroll engine architecture
- **D-01:** **Uno's managed `ScrollViewer` is the one scroll engine.** Port Uno's managed `ScrollViewer` (`ScrollContentPresenter`, `ScrollBar`, `ScrollViewer` logic) over the Phase 5 gesture recogniser and inertia processor (Phase 5 D-12). WinUI's `ScrollViewer`/`ScrollPresenter` split is not ported; `ScrollPresenter` does not enter the API model in this phase. — **Reversibility:** costly — every scrolling control, the ported scroll tests and the scroll feel constants attach to this engine; swapping to WinUI's `ScrollPresenter` later rewrites the scroll family.
- **D-02:** **`BringIntoView` and `EffectiveViewport` follow WinUI's placement on the base types.** `BringIntoView` lives on `UIElement`, `EffectiveViewport` / `EffectiveViewportChanged` on `FrameworkElement`; the remaining scroll members (`ChangeView`, `ScrollToHorizontalOffset`, `Extent`/`Viewport`, `ScrollBarVisibility`, snap points) live on `ScrollViewer`. Base types carry the members with internal hooks the scroll containers register into. — **Reversibility:** costly — the members are public API-model surface with generated C ABI bindings and are called by ported upstream tests.
- **D-03:** **ScrollViewer receives all scroll input through Phase 5's routed input and gesture recogniser.** It subscribes to the routed pointer/manipulation events and the recogniser, plus direct wheel and keyboard handling, as Uno's `ScrollViewer.Managed.cs` does. No second input path; headless tests drive it with the Phase 5 input helper (`window_input`). — **Reversibility:** reversible — internal wiring between existing Phase 5 seams.

#### Automation peer surface
- **D-04:** **The full WinUI UIA model enters the API model in Phase 7.** `AutomationPeer`, `FrameworkElementAutomationPeer`, per-control peer classes, all ten pattern interfaces (Invoke, Toggle, Selection, Value, RangeValue, ExpandCollapse, Scroll, Grid, Window, Text), `AutomationProperties` and the control-type enums become public API-model types. Patterns with no Tier 1 implementer are declared and return null. — **Reversibility:** costly — the types enter the API model with append-only `ids.lock` IDs and the generated C ABI, forming a published contract for the Phase 8 host bridge and the milestone-two projection.
- **D-05:** **The peer tree is walkable in Rust and reachable through the generated C ABI; the OS UIA host bridge is Phase 8.** Headless tests walk the tree from the window root and query patterns and `AutomationProperties.*`. The types flow into `bindings/c/uno.h` through the normal API-model generation; no dedicated `uno_automation_*` exports are added in Phase 7. — **Reversibility:** reversible — the ABI export surface can be added later without changing the peer model.
- **D-06:** **Peer lifecycle and event raising are in Phase 7.** Port `OnCreateAutomationPeer`, `CreatePeerForElement`, `PeerFromElement` caching, and the raising hooks (`RaiseAutomationEvent`, `RaisePropertyChangedEvent`, `RaiseStructureChangedEvent`) as WinUI does, so Phase 8's host bridge only forwards events to UIA. — **Reversibility:** reversible — additive hooks on the peer base.

#### ItemsRepeater source and API
- **D-07:** **WinUI's C++ `src/controls/dev/Repeater` at the 1.6-stable pin is the source of truth** for `ItemsRepeater` and the `Layout` abstraction; Uno's C# `ItemsRepeater`/`Layout` port guides edge cases. This follows the standard WinUI-wins rule (Phase 2 D-13, Phase 3 D-02) rather than Phase 5 D-12's gesture exception. — **Reversibility:** reversible — internal porting rule; deviations go to `tracking/deviations` with citations.
- **D-08:** **Every public WinUI ItemsRepeater/Layout type enters the API model:** `ItemsRepeater`, `Layout`, `VirtualizingLayout`, `VirtualizingLayoutContext`, `NonVirtualizingLayout`, `NonVirtualizingLayoutContext`, `StackLayout`, `UniformGridLayout`, `FlowLayout`, `ElementFactory` (with its Get/Recycle args), `RecyclePool` (`RecyclePool`) and `ItemsRepeaterScrollHost` if public in WinUI. Only internal helpers stay private. — **Reversibility:** costly — these are public API-model types with append-only `ids.lock` IDs and generated C ABI bindings; custom-layout subclassing and the projection build on them.
- **D-09:** **ItemsRepeater/Layout and the ItemsControl virtualising panels are separate upstream-mapped ports.** `ItemsRepeater` + layouts and `ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`, `ItemContainerGenerator` each stay one-upstream-file-to-one-Rust-file modules, sharing only existing base pieces (`ObservableVector`, `ItemCollection`, `Panel`, scroll offsets). No shared internal virtualisation core. — **Reversibility:** reversible — internal structure; the tracker mapping stays clean.

#### Stress page and measurement
- **D-10:** **The 100,000-item stress page is built by a Rust headless stress harness from shared page-builder code.** The builder constructs both pages — 100k templated items in an `ItemsStackPanel` and in an `ItemsRepeater` with `StackLayout`, `UniformGridLayout` and `FlowLayout` — runs on the fake clock, drives scripted scroll frames, and asserts visible-only materialisation and container recycling. The same builder can be mounted in the Win32 host for a visual look. — **Reversibility:** reversible — harness and page builder are additive test/tool code.
- **D-11:** **The harness writes a checked-in JSON measurement record under `baseline/`.** Per layout: peak allocated bytes, live container/object count, frame time p50/p95/max over the scripted scroll, commit, build profile and machine info, so a later comparison with the Phase 1 baseline is a diff of two records. — **Reversibility:** reversible — record file format and location are regenerable.
- **D-12:** **Correctness is gated; performance is recorded, not gated.** Materialisation and recycling assertions run in the normal test suite (small counts) and in the 100k stress run; frame-time and memory numbers are informational until a baseline comparison exists. — **Reversibility:** reversible — a perf threshold gate can be added once the comparison exists.

#### Carried forward (not re-decided)
- **D-13 [informational]:** WinUI C++ at `winui3/release/1.6-stable` `14364e6c` wins on disagreement except where Phase 5 D-12 says otherwise (gesture recogniser and inertia: Uno is the source of truth); Uno `2644c82a6f` guides; differences go to `tracking/deviations` with citations (Phase 2 D-13, Phase 3 D-02).
- **D-14 [informational]:** The Fluent theme corpus is Uno's `src/Uno.UI.FluentTheme` embedded in the binary (Phase 6 D-01..D-03); the template-contract suite (CTRL-04) is keyed to it. Templates use the `TemplateFactory` recipe seam (Phase 4 D-05).
- **D-15 [informational]:** Popups are in-window only (Phase 5 D-10); Phase 5 ported `Popup`/`FlyoutBase`/`ToolTipService` behaviour and deferred peers, `TemplateSettings`, visual states, default styles and menu item types to Phase 7/8 (Phase 5 D-09). Plan 07-09 completes Popup and ToolTip on that layer.
- **D-16 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22). Checked 2026-12-18: `ScrollViewer`, `ScrollBar`, `Thumb`, `RepeatButton`, `ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`, `ItemContainerGenerator`, `AutomationPeer`, `FrameworkElementAutomationPeer`, `AutomationProperties`, `Frame`, `Page`, `ToolTip`, `Popup`, `Border`, `Viewbox`, `Image`, `TextBlock`, `ContentControl`, `ContentPresenter`, `UserControl`, `Control`, `ButtonBase` are in `api/model/uno-api.json`; `ScrollPresenter`, `ItemsRepeater`, `Layout`, `StackLayout`, `UniformGridLayout`, `FlowLayout`, `ElementFactory`, `RecyclePool` are not.
- **D-17 [informational]:** Strict diagnostics are the Phase 4 D-06 host-set sink flag (permissive default, strict in CI); the port tracker and stub gate are CI gates; a ported test counts only if it exists, asserts something and passes in the same run.
- **D-18 [informational]:** Dependencies are approved as a set per phase (Phase 1 D-13/D-15). No new crate is anticipated; anything unanticipated is asked about before adding.

### Claude's Discretion
- Crate/module layout for peers, the scroll family, items machinery and navigation within ARCHITECTURE.md's structure.
- Which Uno test files are ported per plan, and the plan order inside the phase.
- Exact harness entry point (`xtask` subcommand vs a test crate), JSON record schema and scripted scroll script.
- `Page`/`Frame` navigation details: transitions, state serialization, `GetNavigationState`.
- How much of the Phase 3-5 partial types (`Control`, `Border`, `TextBlock`, `Image`, `Viewbox`, `Popup`, `ToolTip`) is retrofitted per plan versus extended in place.
- Template-contract suite generator internals and how partially ported files are counted by the port tracker.

### Deferred Ideas (OUT OF SCOPE)
- **OS UIA provider / Win32 host bridge and high-contrast platform pass** — Phase 8 (A11Y-02).
- **Control catalog on Skia Desktop** — Phase 8.
- **`ScrollPresenter` public type and WinUI's ScrollPresenter/ScrollViewer split** — deferred; revisit only if a Tier 2 control or the C# projection needs the public `ScrollPresenter` type.
- **Dedicated `uno_automation_*` C ABI exports** — not needed in Phase 7; add with the Phase 8 host bridge if the generated API-model surface is not sufficient.
- **Perf threshold gate for the stress run** — after a baseline comparison exists (D-12).
- **Build-time XAML compiler and `x:Bind`** — Phase 9.
- **WASM host** — Phase 10.
- **C# projection** — milestone two.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| CTRL-01 | Tier 1 primitives: Control, ContentControl, ContentPresenter, UserControl, Page, Frame, Border, TextBlock, Image, shapes, Panel family, ScrollViewer/ScrollBar/Thumb/RepeatButton, Popup, ToolTip, icon controls, Viewbox | Upstream file inventory and sizes (§Upstream Source Map); existing partial files in `crates/uno-element/src`; part and state names extracted from WinUI `*_Partial.cpp` (§Template contract) |
| CTRL-04 | Every ported control ships its AutomationPeer, TemplateSettings, exact part names, GoToState call sites, keyboard/pointer/focus behaviour and upstream tests in the same pass | Template-contract extraction approach (Pattern 2); the API model has `template_parts` for only 4 types, so expected parts must come from the C++ (Pitfall 3); test inventory (§Upstream test map) |
| LAYT-03 | Virtualisation: ItemsStackPanel, ItemsWrapGrid, VirtualizingStackPanel, ItemContainerGenerator | WinUI ModernCollectionBasePanel / layout strategies / ICG / OrientedVirtualizingPanel sizes; Uno has **no** Skia implementation of ItemsWrapGrid, VirtualizingStackPanel or ItemContainerGenerator (Pitfall 1, Open Question 1) |
| LAYT-04 | ItemsRepeater and the Layout abstraction (StackLayout, UniformGridLayout, FlowLayout), ElementFactory, RecyclePool | `src/controls/dev/Repeater` file map; IDL public type list; dependencies on EffectiveViewport, CompositionTarget.Rendering and the BuildTree phase (Pitfalls 4, 5) |
| LAYT-05 | ScrollViewer (+ ScrollBar, ScrollPresenter, snap points, chaining, BringIntoView, EffectiveViewport) | Uno managed scroll files; the unported Uno managed direct-manipulation seam (Pitfall 2); WinUI effective-viewport walk placement (Pattern 4). ScrollPresenter is excluded by D-01, so a recorded deviation is needed (Open Question 3) |
| A11Y-01 | AutomationPeer tree with ten patterns and AutomationProperties attached DPs | Most peer/provider types are already in the model. The `*Core` overridables are missing (Pitfall 6). Which Tier 1 peers implement which patterns (§Automation pattern map): **no Tier 1 control implements Grid** |
| APP-02 | Frame/Page navigation with back stack and NavigationCacheMode | WinUI `Frame_Partial.cpp`, `NavigationHistory.cpp`, `NavigationCache.cpp`, `PageStackEntry*`; Uno has `.mux.cs` ports of each. `TypeName` is not modelled by `Value` (Pitfall 7) |
</phase_requirements>

## Summary

Phase 7 is the largest port so far. Nearly all of its control types already exist as API-model types from XamlOM, so the work is behaviour, not surface. There are three exceptions. The ItemsRepeater family is not in the model. `ImageIcon` and `PopupAutomationPeer` are not in the model. The `AutomationPeer` type carries 7 of the 47 `*Core` overridables the WinUI IDL declares. Every `awaiting:phase7:*` row (189 rows in 33 inventory files) is this phase's test queue. About 30 of those rows need Tier 2 controls (CheckBox, ComboBox, TextBox, ToggleSwitch, ListView, SwipeControl, Button), so they must be re-dispositioned to Phase 8.

Phase 7 sits on several unbuilt foundations. **Phase 6 is planned but not executed.** None of 06-01..06-10 has a SUMMARY, so there is no `uno-xaml` crate, no `uno-theme-fluent` corpus, no `template_contract.rs`, no `page.rs` and no `button.rs` yet. Phase 5 has 05-27 still open, and it touches ToolTip, which 07-09 extends. Inside the codebase, three seams that D-01..D-03 and D-07 rely on do not exist. The first is Uno's managed direct-manipulation layer (`InputManager.Pointers.ManagedDirectManip.cs` plus `DirectManipulation.cs`, about 1,280 C# lines), which Uno's `ScrollContentPresenter.Managed.cs` registers with. The second is the `CompositionTarget.Rendering` event, which Uno's fling and wheel animations and WinUI's `ViewportManagerWithPlatformFeatures` both subscribe to. The third is the effective-viewport pass in the layout manager, which is still an explicit empty slot. Each needs a task before the controls that use it.

Scale is the main planning risk. WinUI's `ScrollViewer_Partial.cpp` alone is 16,806 lines, which is why D-01 chose Uno's managed engine. The items stack is just as large: `ModernCollectionBasePanel_*.cpp` is about 15,900 lines, plus 3,700 for the stacking and wrapping layout strategies, 2,825 for `ItemContainerGenerator_Partial.cpp`, and 7,000 for `VirtualizingStackPanel` plus `OrientedVirtualizingPanel`. Uno has no Skia implementation of `ItemsWrapGrid`, `VirtualizingStackPanel` or `ItemContainerGenerator` (they are `[NotImplemented]` generated stubs), so WinUI is the only source for three of LAYT-03's four types.

**Primary recommendation:** Start with a foundation wave before any control plan. It should include:
- one batch of API-model patches and a single regeneration
- a dedicated `on_create_automation_peer` ClassVTable slot
- the `CompositionTarget.Rendering` event inside `prepare_frame`
- the effective-viewport walk in `layout_manager.rs`
- Uno's managed direct-manipulation seam

Then fan out the control plans, and split 07-06 and 07-07 into several plans each.

## Architectural Responsibility Map

This is a native UI core, not a web stack, so the tiers below are the project's own layers (ARCHITECTURE.md §2-§7).

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Automation peer tree, patterns, AutomationProperties | Core object model (`uno-element`) | C ABI (`uno-capi`, generated) | D-05: walkable in Rust, exposed only through generated bindings. The OS bridge is Phase 8 host work |
| Peer creation hook (`OnCreateAutomationPeer`) | Class model (`uno-props` ClassVTable) | `uno-element` | Every element type overrides it. It belongs in the generic vtable, not a per-class overrides table (Pitfall 6) |
| Scroll input (wheel, drag, touch inertia, keyboard) | Core input (`uno-element` input manager + `uno-input` recogniser) | Host (raw events via `window_input`) | D-03: one input path. Hosts only deliver raw events |
| Scroll animation timing (fling, wheel smoothing) | Core frame pipeline (`composition_target::prepare_frame`, pump `now_ns`) | Host pump | The core never reads a clock. Uno drives fling and wheel from CompositionTarget frame timestamps |
| EffectiveViewport / BringIntoView | Core layout (`layout_manager.rs`, `ui_element.rs`, `framework_element.rs`) | ScrollViewer (registers as viewport provider) | WinUI runs it as a layout-manager pass (`uielement.cpp:4645-4745`, `LayoutManager.h:97,158`) |
| Virtualising panels, ItemContainerGenerator | Core controls (`uno-element`) | ItemsControl generator host | WinUI panels talk to the owner through `IGeneratorHost` on `ItemsControl_Partial` |
| ItemsRepeater, Layouts, RecyclePool | Core controls (`uno-element`, `repeater/` module dir) | EffectiveViewport + Rendering + BuildTree phase | `ViewportManagerWithPlatformFeatures` subscribes to all three |
| Frame/Page navigation, back stack, cache | Core controls (`uno-element`) | Activation (`activation.rs`), metadata provider (06-10) | Navigating means activating a page by type, including foreign subclass types |
| Stress harness timing and allocation counting | Host / tool layer (outside `crates/*/src` purity scan) | Core (`uno_base::live_objects`) | `core-purity` forbids `Instant::now` in core sources. Allocation counting needs `unsafe impl GlobalAlloc` |
| Template-contract suite | Test tier (`crates/uno-theme-fluent/tests`) + `xtask` extraction | Fluent corpus (Phase 6) | Data-driven over the real XAML (Pitfall 2 of PITFALLS.md) |

## Standard Stack

No new crates (D-18). Everything uses the workspace pins already in `Cargo.toml`.

### Core
| Component | Version | Purpose | Why |
|-----------|---------|---------|-----|
| Rust stable | 1.100.1 (`rust-toolchain.toml`) | All code | `[VERIFIED: rust-toolchain.toml]` `channel = "1.100.1"`. `cargo 1.100.1` is installed at `~/.cargo/bin` (not on the Git Bash PATH by default) |
| `uno-element` | workspace | Home for all Phase 7 types | Phases 3-6 put every control here (button.rs is planned there by 06-09). Splitting out an `uno-controls`/`uno-automation` crate now would create a dependency cycle (controls need their peer constructors and peers need control internals) |
| `uno-input` | workspace | `GestureRecognizer`, `Manipulation`, `InertiaProcessor` (Uno source of truth, Phase 5 D-12) | Already ported. `inertia_processor.rs` runs on a 30 Hz `DispatcherTimer` on the pump clock |
| `uno-anim` `time_manager` | workspace | Pump-driven `now_ns` | `prepare_frame` ticks it first |
| `uno_base::live_objects()` | workspace | Live object count for the stress record | `[VERIFIED: crates/uno-base/src/refcount.rs:64-69]` "Incremented on allocation and decremented when the value is dropped" |
| `serde` / `serde_json` | already pinned (`serde = "=1.0.230"`) | Stress JSON record, template-contract JSON | Already a workspace dependency for oracle readers |

### Supporting
| Tool | Purpose | When to Use |
|------|---------|-------------|
| `cargo xtask port-status --capture` / `--check --test-log` | Inventory capture (local) and CI check | Every plan that ports tests. Capture reads pinned blobs via `git show` |
| `cargo xtask stub-gate`, `core-purity` | CI gates | Every plan |
| `cargo run -p api-gen -- check` | Drift check for `uno-api.json`, `ids.lock`, generated tables, `uno.h` | After the API-model batch |
| `cargo xtask capi-header-check` | Regenerated `bindings/c/uno.h` | After the API-model batch |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Controls in `uno-element` | ARCHITECTURE.md's `uno-controls` + `uno-automation` crates | Cleaner, and allows a size feature, but needs a crate graph refactor and breaks the per-class `create` pattern. Defer |
| WinUI ModernCollectionBasePanel for ItemsStackPanel | Uno `VirtualizingPanelLayout.managed.cs` (1,524 lines, works under a plain `ItemsControl`) | About 10x less code. But it is Uno's own algorithm, not a WinUI port, so choosing it needs a D-01-style deviation. See Open Question 1 |
| Counting `#[global_allocator]` for peak bytes | OS working set (`GetProcessMemoryInfo`) | The OS figure needs `windows-sys` + unsafe in a host crate and measures the process, not allocations. The counting allocator is portable and stdlib-only |

**Installation:** none.

## Package Legitimacy Audit

No external packages are installed in this phase (D-18).

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| *(none)* | — | — | — | — | — | — |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Architecture Patterns

### System Architecture Diagram

```
 host (headless / Win32)
   |  raw events                       |  now_ns per frame
   v                                   v
 window_input(root, event) ----+   prepare_frame(root, now_ns)
   |                           |     1. time_manager::tick(now_ns)
   v                           |     2. update_layout(root)
 pointer state machine         |          measure -> arrange -> [EffectiveViewport walk: NEW]
   |                           |          -> SizeChanged -> LayoutUpdated
   +--> [managed DirectManip   |     3. CompositionTarget.Rendering [NEW]  (WinUI: after layout,
   |     handlers: NEW]        |          then re-layout if listeners)       xcpcore.cpp ~6176-6189)
   |      ScrollContentPresenter (offsets, fling, wheel sim, snap, chaining)
   |                           |     4. [BuildTree / phased work: Repeater] (xcpcore.cpp ~6196)
   +--> routed events -------> |     5. visual sync -> record -> commit
        (wheel, keys, manip)   |
                               v
 ScrollViewer ---- offsets ---> ScrollContentPresenter.arrange(-offset)
   |                               |
   |  viewport provider            v
   +--------------------> EffectiveViewportChanged ---> ItemsRepeater ViewportManager
                                                    \--> virtualising panels (ItemsStackPanel ...)
                                                          |
                         ItemsControl (IGeneratorHost) <--+  realize / recycle containers
                         ItemsSourceView / ItemCollection    RecyclePool / ElementFactory

 element tree --(on_create_automation_peer slot)--> AutomationPeer tree
   walk from window root: Peer.GetChildren -> FrameworkElementAutomationPeer children
   GetPattern(Scroll|Window|Text|...) -> provider or null; AutomationProperties.* attached DPs
```

### Recommended Module Structure (inside `crates/uno-element/src`)
```
automation/            # 07-01: automation_peer.rs, framework_element_automation_peer.rs,
                       #        automation_properties.rs, ui_a_pattern_provider? (core), peers/<control>.rs
scroll_viewer/         # 07-06: mod.rs (ScrollViewer.cs), managed.rs, snap_points.rs,
                       #        scroll_chaining.rs, anchoring.rs, focus.rs
scroll_content_presenter/  # existing file becomes mod.rs (WinUI layout math) + managed.rs
                       #        (Uno ScrollContentPresenter.Managed.cs) + fling/wheel/velocity sims
direct_manipulation.rs # Uno UI/Xaml/Internal/DirectManipulation.cs (+ ManagedDirectManip partial)
scroll_bar.rs, thumb.rs, repeat_button.rs, range_base.rs
modern_collection_base_panel/  # 07-07: one file per WinUI MCBP_*.cpp (D-09)
items_stack_panel.rs, items_wrap_grid.rs, virtualizing_stack_panel.rs,
oriented_virtualizing_panel.rs, virtualizing_panel.rs, item_container_generator.rs
repeater/              # 07-08: one file per controls/dev/Repeater/*.cpp
frame.rs, page.rs (06-10 creates the minimal vtable), navigation_history.rs,
navigation_cache.rs, page_stack_entry.rs
icon_element.rs (core icon.cpp), font_icon.rs, symbol_icon.rs, path_icon.rs, bitmap_icon.rs,
image_icon.rs, icon_source_element.rs
```
The Uno host binary for the stress harness lives in `crates/uno-host-headless/src/bin/stress.rs` (see Pattern 6).

### Pattern 1: Peer creation through a generic vtable slot
**What:** add `on_create_automation_peer: Option<fn(&Strong<DependencyObject>) -> Option<Strong<DependencyObject>>>` to `ClassVTable`, next to `hit_test_local`, with a `find_*` walker. Do not use the `overrides` slot.
**Why:** `overrides` holds exactly one `&dyn Any` per class, and readers filter it by type. `[VERIFIED: crates/uno-props/src/class_vtable.rs:159-164]`: "A class's own table of overridables that are not generic hooks (for example `ItemsControl.GetContainerForItemOverride` or `DataTemplateSelector.SelectTemplateCore`). The crate that defines the class owns the table type and reads it with [`ClassVTable::overrides_chain`], so the generic vtable gains one slot, not one per overridable." An `ItemsControl` subclass already uses that slot for `ItemsControlOverrides` (`[VERIFIED: crates/uno-element/src/items_control.rs:128-138]` `overrides: Some(&DEFAULT_OVERRIDES),`), so it could not also carry a peer-creation table. New slots are added by editing `ClassVTable::EMPTY` in this one file (`class_vtable.rs:172-197`: "Static literals name only their non-`None` slots and finish with `..ClassVTable::EMPTY`, so a new slot is added in this one file").
**AutomationPeer's own `*Core` methods** do go in a crate-owned `AutomationPeerOverrides` table on the peer classes' `overrides` slot (`get_name_core`, `get_pattern_core`, `get_children_core`, ...). Peers never carry a second table, so that is safe.

### Pattern 2: Template contract keyed to C++ literals, checked against the corpus
**What:** for each control, a checked-in JSON file (for example `crates/uno-theme-fluent/tests/contract/ScrollBar.json`) lists the expected parts and states with upstream citations. A local-only xtask step extracts candidates from the pinned C++ (`git show 14364e6c:<file>`, `STR_LEN_PAIR(L"...")` and `GoToState(..., L"...")` literals) and a person curates the list. The Rust test loads the real Fluent style, applies it, and asserts:
(a) each part exists with the right type
(b) each state exists in a `VisualStateGroup`
(c) driving each state changes the setter or storyboard targets
**Why:** the API model only carries `template_parts` for 4 types (`ComboBox`, `CommandBar`, `ContentDialog`, `MediaPlayerElement`; `[VERIFIED: python over api/model/uno-api.json this session]`). It cannot supply the expectations for Tier 1 controls. This mirrors the `port-status --capture`/`--check` split: CI never reads upstream clones.
**Extracted this session** (`git show 14364e6c:src/dxaml/xcp/dxaml/lib/<X>_Partial.cpp`, literal strings only, curated list still required):
- ScrollBar: `HorizontalRoot VerticalRoot HorizontalLargeIncrease HorizontalLargeDecrease HorizontalSmallIncrease HorizontalSmallDecrease HorizontalThumb VerticalLargeIncrease VerticalLargeDecrease VerticalSmallIncrease VerticalSmallDecrease VerticalThumb HorizontalPanningRoot HorizontalPanningThumb VerticalPanningRoot VerticalPanningThumb`; states `Normal PointerOver Disabled TouchIndicator MouseIndicator NoIndicator Expanded Collapsed ExpandedWithoutAnimation CollapsedWithoutAnimation`
- ScrollViewer: `Root ScrollContentPresenter HorizontalScrollBar VerticalScrollBar ScrollBarSeparator`; states `NoIndicator TouchIndicator MouseIndicator MouseIndicatorFull ScrollBarSeparatorCollapsed ScrollBarSeparatorExpanded ScrollBarSeparatorCollapsedWithoutAnimation ScrollBarSeparatorExpandedWithoutAnimation`. These match Uno's `Resources/PriorityDefault/ScrollViewer_themeresources.xaml` `x:Name` set exactly, which is the Fluent corpus D-14 keys to.
- Thumb: `Normal PointerOver Pressed Disabled Focused Unfocused`
- RepeatButton: `Normal PointerOver Pressed Disabled Focused Unfocused PointerFocused`

### Pattern 3: Scroll engine = WinUI layout math + Uno managed scrolling
`crates/uno-element/src/scroll_content_presenter.rs` already ports WinUI's measure, arrange and offset coercion. Its header says what is left: "Scrolling input, snap points, `IScrollInfo`/ScrollViewer coupling, `BringIntoView`, headers and zoom are LAYT-05 (Phase 7)" `[VERIFIED: scroll_content_presenter.rs:24-25]`. Keep that file as the layout half. Add Uno's `ScrollContentPresenter.Managed.cs` (1,333 lines), `ScrollFlingSimulation.cs` (186), `ScrollVelocityTracker.cs` (220) and `ScrollWheelSimulation.cs` (103) as sibling modules. Uno drives fling and wheel from CompositionTarget frame timestamps (`ScrollContentPresenter.Managed.cs:708-726`, `ScrollWheelSimulation.cs:73-79`). That fits "the core never reads a clock" once `Rendering` supplies pump time. Snap-point and indicator timers use `DispatcherQueueTimer` (`ScrollViewer.cs:1336, 1661`), which already exists on the pump.

### Pattern 4: EffectiveViewport as a layout-manager pass (WinUI)
The slot already exists. `[VERIFIED: crates/uno-element/src/layout_manager.rs:13-16]`: "measure the root when it requires measure, else arrange it when it requires arrange, else run the effective-viewport pass (LAYT-05, Phase 7 — an empty slot here), else raise the queued `SizeChanged` events". Port `CUIElement::EffectiveViewportWalkCore` / `ComputeEffectiveViewportChangedEventArgsAndNotifyLayoutManager` (`uielement.cpp:4645-4745`), `CLayoutManager::EnqueueForEffectiveViewportChanged` / `RaiseEffectiveViewportChangedEvents` (`LayoutManager.h:97, 158, 222-253`) and the registration counting at `uielement.cpp:1889-1920`, where the walk only runs while some element listens. The `EffectiveViewportChangedEventArgs` model properties are `BringIntoViewDistanceX`, `BringIntoViewDistanceY`, `EffectiveViewport`, `MaxViewport` `[VERIFIED: api/model/uno-api.json, type id 546, properties 3034-3037]`. There is **no public `FrameworkElement.EffectiveViewport` property** in the model, only the event. D-02's "EffectiveViewport" therefore means the event plus an internal value.

### Pattern 5: Exact public names from the model (D-02)
- `UIElement.StartBringIntoView()` and the `StartBringIntoViewWithOptions(BringIntoViewOptions)` overload (method ids 4356, 4357), the `BringIntoViewRequested` event and the `OnBringIntoViewRequested` overridable `[VERIFIED: api/model/uno-api.json]`. The public name is `StartBringIntoView`, not `BringIntoView`.
- `ScrollViewer` methods: `ChangeView` (2 overloads), `InvalidateScrollInfo`, `ScrollToHorizontalOffset`, `ScrollToVerticalOffset`, `ZoomToFactor`. Events: `AnchorRequested`, `DirectManipulationCompleted`, `DirectManipulationStarted`, `ViewChanged`, `ViewChanging` `[VERIFIED: api/model/uno-api.json]`.
- `Frame.Navigate` takes `Windows.UI.Xaml.Interop.TypeName` (method id 1382) `[VERIFIED: api/model/uno-api.json]`.

### Pattern 6: Stress harness as a host-crate binary
Put it in `crates/uno-host-headless/src/bin/stress.rs` (run as `cargo run -p uno-host-headless --release --bin stress -- --record baseline/stress-07.json`) and keep the page builder in a shared module that both the binary and a small-count `tests/stress_small.rs` import.
- `core-purity` excludes host crates: `[VERIFIED: tools/xtask/src/core_purity.rs]` `const EXCLUDED_CRATES: [&str; 3] = ["uno-host-headless", "uno-host-win32", "uno-skia-sys"];`. It also forbids `"Instant::now"` elsewhere in `crates/*/src`. Wall-clock frame timing therefore has to live in a host crate.
- Host crates are where unsafe is allowed (CLAUDE.md pattern). The counting `#[global_allocator]` needs `unsafe impl GlobalAlloc`, and `uno-host-headless/src/lib.rs:12` has `#![forbid(unsafe_code)]`, which applies only to the lib target, not to a `src/bin` target. **Flag for review:** a bin with unsafe in a host crate is within the stated rule, but the owner may prefer a waiver note.
- The workspace includes `crates/*` by glob (`members = ["tools/xtask", "tools/api-gen", "apps/hello", "crates/*"]` `[VERIFIED: Cargo.toml:3]`). A new `apps/stress` would edit the root `Cargo.toml`, which the comment there says parallel plans avoid.
- Record schema: reuse the Phase 1 field names so the later comparison is a diff. `baseline/results.json` entries carry `frame_p50_median_ms`, `frame_p95_median_ms`, `frame_max_ms`, `os`, `cpu` `[VERIFIED: baseline/results.json keys]`. Phase 1 recorded **no memory metric** and **no list-scrolling scenario**, so the comparison D-11 anticipates still needs a C# counterpart page (Open Question 5).

### Anti-Patterns to Avoid
- **A second scroll input path** (for example handling wheel in the presenter and again in ScrollViewer). D-03 forbids it. Uno routes wheel through `sv.PointerWheelChanged += PointerWheelScroll` (`ScrollContentPresenter.Managed.cs:251`).
- **Reading time in core** for Repeater's `BuildTreeScheduler` budget. WinUI uses `QPCTimer` with `m_budgetInMs = 40.0` (`BuildTreeScheduler.cpp:6-27`). Use the pump's `now_ns` and record a deviation.
- **Holding a `RefCell` borrow across a peer, factory or layout callback** (ADR 0003). The Repeater's `ElementFactory.GetElement` and `Layout.MeasureOverride` call app code.
- **Each control plan editing `overrides.json`/`ids.lock`/`activation.rs` in parallel.** These are append-only, shared files and will conflict between worktrees.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Touch inertia / fling physics | New deceleration curves | `uno-input` `InertiaProcessor` (Phase 5) + Uno `ScrollFlingSimulation` port | Phase 5 D-12 made Uno the source of truth. Feel constants must match Uno |
| Frame timing | `Instant::now` in core | `prepare_frame(now_ns)` + `CompositionTarget.Rendering` | D-18 / core-purity gate |
| Peer tree walk | Ad-hoc visual tree recursion | `AutomationPeer.GetChildren` → `FrameworkElementAutomationPeer::GetChildrenCore` (WinUI walks the visual tree, skipping elements without peers) | Matches UIA semantics and what Phase 8 forwards |
| Live object counting | Custom counters | `uno_base::live_objects()` | Already maintained by refcounting |
| Template expectations | Hand-typed lists without citations | Extract from C++ literals + corpus check (Pattern 2) | PITFALLS Pitfall 2 |
| API-model types for Repeater | Hand-picked members | `add_type` patches transcribed from `src/controls/dev/Repeater/ItemsRepeater.idl` at `14364e6c` with a `reason` each | D-16; XamlOM does not cover `controls/dev` |
| Navigation history/cache | Own back-stack structure | Port `NavigationHistory.cpp` (1,081) / `NavigationCache.cpp` (328) / `PageStackEntryTrackerCollection.cpp` (287) | Uno has 1:1 `.mux.cs` ports of each to guide |

**Key insight:** every one of these subsystems has a ported, tested counterpart upstream. The risk in this phase is drift between parallel plans, not missing algorithms.

## Runtime State Inventory

Not a rename or migration phase. Omitted.

## Common Pitfalls

### Pitfall 1: Uno cannot guide three of the four LAYT-03 types
**What goes wrong:** plans assume Uno's C# shows the way for ItemsWrapGrid, VirtualizingStackPanel and ItemContainerGenerator.
**Evidence:** `[VERIFIED: X:/src/uno src/Uno.UI/Generated/3.0.0.0/Microsoft.UI.Xaml.Controls/ItemsWrapGrid.cs:5-8]` `#if __SKIA__` / `[global::Uno.NotImplemented]` / `public partial class ItemsWrapGrid`. ItemContainerGenerator.cs has 34 and VirtualizingStackPanel.cs has 17 `NotImplemented` markers. The only hand-written VSP file is `VirtualizingStackPanel.mux.partial.cs` (36 lines, `ComputeLayoutBoundary`). Uno also has no ItemsStackPanel/ItemsWrapGrid/VSP/ICG test files.
**How to avoid:** use WinUI-only sources for those three and write tests from WinUI behaviour. SC3's materialise and recycle assertions are the main gate. Size the work honestly (Open Question 1).

### Pitfall 2: The managed direct-manipulation seam is unported
**What goes wrong:** porting `ScrollContentPresenter.Managed.cs` stalls because it implements `IDirectManipulationHandler` (`ManipulationModes IDirectManipulationHandler.OnStarting(...)`, `Managed.cs:911`) and registers through `InputManager.RegisterDirectManipulationHandler` (`InputManager.Pointers.ManagedDirectManip.cs:57`). That layer gets contacts ahead of routed events and hands inertia between handlers (scroll chaining depends on it: `ScrollViewer.ScrollChaining.cs:65,107`).
**Evidence:** no `DirectManipulation`/`ManagedDirectManip` code in `crates/` except the two WinUI no-op methods (`ui_element.rs:863-873`). The Phase 5 deviation `05-10-no-system-direct-manipulation.md` covers *system* DM only.
**How to avoid:** add a task, early in the scroll work, that ports `UI/Xaml/Internal/IDirectManipulationHandler.cs` (83), `DirectManipulation.cs` (570), `DirectManipulationCollection.cs` (63) and `InputManager.Pointers.ManagedDirectManip.cs` (564) into the Phase 5 input manager. This is Uno's in-process path, consistent with D-03 and Phase 5 D-12. Write a deviation entry noting it is Uno-sourced.

### Pitfall 3: Template parts cannot come from the API model
**What goes wrong:** the generator reads `template_parts` and finds nothing for Tier 1 controls, so the suite passes vacuously.
**How to avoid:** use Pattern 2, and fail the suite when a control's contract JSON is empty.

### Pitfall 4: CompositionTarget.Rendering does not exist
**What goes wrong:** Uno fling and wheel animations and WinUI's `ViewportManagerWithPlatformFeatures::OnCompositionTargetRendering` (`ViewportManagerWithPlatformFeatures.cpp:560-584`) have nothing to subscribe to.
**Evidence:** the generated constant `EVENT_COMPOSITIONTARGET_RENDERING: u32 = 3849` exists, but no Rust code raises it. `prepare_frame` is tick → `update_layout` → key tips → focus overlay → sync `[VERIFIED: crates/uno-element/src/composition_target.rs:46-76]`.
**WinUI order** `[CITED: winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp ~6176-6197]`: `UpdateLayout` → `CallPerFrameCallback(m_pTimeManager->GetLastTickTime())` → `UpdateLayout` again ("User could have changed layout in the callback") → `PhasedWorkDistributor_PerformWork` (BuildTree). `CallPerFrameCallback` (`xcpcore.cpp:4181`) schedules another frame while listeners remain.
**How to avoid:** add Rendering (and a BuildTree/phased-work hook the Repeater can use) to `prepare_frame` in the foundation wave. While handlers exist, ask for the next frame through `time_manager::next_tick_ns`-style folding.

### Pitfall 5: ItemsRepeater needs three platform features before it can virtualise
`ViewportManagerWithPlatformFeatures.cpp` subscribes to `LayoutUpdated` (:227), `EffectiveViewportChanged` (:330) and `CompositionTarget.Rendering` (:561), and looks for an `IScrollAnchorProvider` ancestor (:806). Plan 07-08 depends on the EffectiveViewport walk (Pattern 4), Rendering (Pitfall 4) and ScrollViewer anchoring (Uno `ScrollViewer.Anchoring.cs`, 642 lines). It cannot run in parallel with 07-06.

### Pitfall 6: AutomationPeer `*Core` overridables are missing from the model
**Evidence:** model `AutomationPeer` overridables are exactly `['GetChildrenCore', 'GetControlledPeersCore', 'GetDescribedByCore', 'GetFlowsFromCore', 'GetFlowsToCore', 'GetPeerFromPointCore', 'ShowContextMenuCore']` `[VERIFIED: api/model/uno-api.json]`. The IDL `runtimeclass AutomationPeer` (`microsoft.ui.xaml.coretypes.idl:4634`) declares 47 `overridable` members, including `GetNameCore`. The cause: XamlOM models them as `public virtual GetX()` (`XamlOM/Model/Microsoft.UI.Xaml.Automation.Peers.cs`) and the IDL generator synthesises the `*Core` forms, while `tools/xamlom-extract/Program.cs:439` keeps only `Modifier.Protected && (IsVirtual || IsAbstract)`.
**How to avoid:** in 07-01, add `set_member` patches (or teach the extractor the IDL synthesis rule and regenerate `xamlom.json`) so the 47 `*Core` overridables exist. D-04 promises the full model, and the milestone-two projection must be able to override `GetNameCore`/`GetPatternCore`. Decide once, because `ids.lock` is append-only.

### Pitfall 7: `TypeName` is not a `Value`
**Evidence:** `[VERIFIED: crates/uno-element/src/framework_template.rs:212-214]` "`ControlTemplate.TargetType` (kept in class data like `Style.TargetType`: the model's `TypeName` is a struct the value system does not model)." `Frame.SourcePageType`, `CurrentSourcePageType`, `PageStackEntry.SourcePageType` and `Frame.Navigate(TypeName, ...)` all use it.
**How to avoid:** follow the precedent and keep `Option<TypeIndex>` in class data. Activate pages with `activation::activate_type(type_index)` (`activation.rs:280`), which already walks dynamic (foreign) types to their nearest static vtable. `GetNavigationState`/`SetNavigationState` serialise the type by its full name (`uno_meta::type_by_name`).

### Pitfall 8: Phase 7 awaiting rows that are really Phase 8
At least the Given_ElementTheme rows (CheckBox, ComboBox, NumberBox, TextBox, Button), Given_InputManager (ComboBoxItem, SwipeControl/ListView, ToggleSwitch), `When_FocusChanged_PreventScroll` (ToggleSwitch) and the TextBox/RichEditBox rows need Tier 2 controls. Button is CTRL-02 (Tier 2). `port-status --check` only flags awaiting tokens that name a **completed plan** (`port_status.rs:748`: "awaiting:{token} names a completed plan ({token}-SUMMARY.md exists)"), so `awaiting:phase7:*` rows will **not** fail CI automatically after the phase. Add a phase-gate check that no `awaiting:phase7` remains, and re-disposition each row with a reason grounded in the upstream body.

### Pitfall 9: Shared generated files collide across parallel plans
`overrides.json`, `ids.lock`, `uno-api.json`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h`, the sorted `VTABLES` in `activation.rs` and `lib.rs` `pub mod` lines are touched by every plan that adds a type. Batch all Phase 7 `add_type`/`set_member` patches into one task and regenerate once, so control plans only implement.

### Pitfall 10: Upstream checkout is on a different branch
`X:\src\microsoft-ui-xaml` is checked out at `winui3/release/1.8-stable` `61382c07e`, not the pin. Every citation and every read must use `git show 14364e6c:<path>`. The pin commit is present locally (`git cat-file -t 14364e6c` → `commit`). Reading the working tree will silently port 1.8 code.

### Pitfall 11: No Tier 1 control implements the Grid pattern
`IGridProvider` implementers at the pin are `CalendarViewAutomationPeer_Partial.cpp` in dxaml/lib and `ScrollPresenterAutomationPeer` in controls/dev (deferred by D-01). SC5's "Grid ... where the Tier 1 controls support them" is therefore satisfied by the declared pattern returning null. Verification must not invent a Grid provider.

## Automation pattern map (Tier 1, WinUI 14364e6c)

| Pattern | Tier 1 implementer | Source |
|---------|--------------------|--------|
| Scroll | `ScrollViewerAutomationPeer` (600 lines) | `ScrollViewerAutomationPeer_Partial.cpp` |
| Window | `PopupAutomationPeer` (230) | `PopupAutomationPeer_Partial.cpp`. **Type missing from model** (needs `add_type`) |
| Text | `TextBlockAutomationPeer` → `TextAdapter`/`TextRangeAdapter` | core `textadapter.cpp` (698) + `textrangeadapter.cpp` (2,355) + dxaml partials (663). The largest single peer task |
| RangeValue | `ScrollBarAutomationPeer` via `RangeBaseAutomationPeer` (324) | ScrollBar derives from RangeBase |
| Invoke | `RepeatButtonAutomationPeer` (113) via `ButtonBaseAutomationPeer` | |
| Grid, Toggle, Selection, Value, ExpandCollapse | none in Tier 1 | Declared, `GetPattern` returns null (D-04) |
| — | `ImageAutomationPeer` (98), `ThumbAutomationPeer` (73), `ToolTipAutomationPeer` (34), `PopupRootAutomationPeer` (209), `RepeaterAutomationPeer` (controls/dev) | Peers without these patterns |

Core automation sources to port in 07-01: `core/core/elements/AutomationPeer.cpp` (2,009), `FrameworkElementAutomationPeer.cpp` (347), `UIAPatternProvider.cpp` (2,467); `dxaml/lib/AutomationPeer_Partial.cpp` (4,127), `FrameworkElementAutomationPeer_partial.cpp` (883), `AutomationProperties.cpp` (900). Uno guide: `Automation/Peers/AutomationPeer*.cs` (about 2,100 lines), `FrameworkElementAutomationPeer.cs` (653), `AutomationProperties.cs` (605). `AutomationProperties` already has 29 attached properties in the model, from `AcceleratorKey` to `SizeOfSet`.

## Upstream Source Map (line counts at the pins, `git show` / `wc -l` this session)

| Plan | WinUI 14364e6c | Uno 2644c82a6f |
|------|----------------|----------------|
| 07-03 content | core `ContentControl.cpp` 649, `ContentPresenter.cpp` 1,435, `Border.cpp` 963, `Viewbox.cpp` 339, `icon.cpp` 1,556; dxaml `ContentControl_Partial` 455, `ContentPresenter_Partial` 213, `UserControl_Partial` 75, `SymbolIcon_Partial` 54, `*IconSource_Partial` ~300; controls/dev `ImageIcon.cpp` 36 | `Controls/Icons/*`, `ContentPresenter/*`, `ContentControl/*` |
| 07-04 shapes/image | `core/native/elements/image.cpp` 312, `Image_Partial` 72, `ImageAutomationPeer` 98 | 48 `image-surface-release` rows are queued here |
| 07-05 navigation | `Frame_Partial` 948, `Page_Partial` 916, `NavigationHistory` 1,081, `NavigationCache` 328, `PageStackEntry_Partial` 207, `PageStackEntryTrackerCollection` 287 | `Frame/Frame.partial.mux.cs` 729, `Page/Page.mux.cs` 199, `Navigation/NavigationHistory.mux.cs`, `NavigationCache.mux.cs`, `PageStackEntryTrackerCollection.cs` |
| 07-06 scroll | `ScrollBar_Partial` 1,752, `Thumb_Partial` 696, `RepeatButton_Partial` 578, `ScrollViewerAutomationPeer` 600, core `uielement.cpp` EV walk, `LayoutManager.cpp` | `ScrollViewer/ScrollViewer.cs` 1,975, `.Managed` 197, `.SnapPoints` 429, `.ScrollChaining` 147, `.Anchoring` 642, `.focus` 166, `.MuxInternal` 224; `ScrollContentPresenter/*.Managed` 1,333 + sims 509; `ScrollBar/ScrollBar.mux.cs` 1,300; `Primitives/Thumb.mux.cs` 482; `RepeatButton.mux.cs` 377; `FrameworkElement.EffectiveViewport.cs` 385; `UIElement.BringIntoView.cs`; `Internal/*DirectManip*` 1,280 |
| 07-07 virtualisation | `ModernCollectionBasePanel_*.cpp` 15,947 total (Partial 3,839; WindowManagement 3,095; IICG2 2,423; ContainerMapper 1,736; ViewportManagement 1,332; CacheManager 1,049; StickyHeaders 617; Interaction 426; SnapPoints 347; ICTCP 322; ItemsLookup 230; CollectionIterator 179; CCIterator 172; LayoutDataInfoProvider 133; IICM 79); `StackingLayoutStrategyImpl.cpp` 1,533, `WrappingLayoutStrategyImpl.cpp` 1,983, `LayoutStrategyBase.cpp` 223, `Stacking/WrappingLayoutStrategy_Partial` 793; `ItemsStackPanel_Partial` 282, `ItemsWrapGrid_Partial` 341; `ItemContainerGenerator_Partial` 2,825; `VirtualizingStackPanel_Partial` 2,301; `OrientedVirtualizingPanel_Partial` 4,705; `VirtualizingPanel_Partial` 381; plus `ItemsControl_Partial.cpp` (4,037) `IGeneratorHost` surface | Only ItemsStackPanel (via Uno's own `VirtualizingPanelLayout.managed.cs` 1,524 + `VirtualizingPanelGenerator.managed.cs` 348) |
| 07-08 repeater | `ItemsRepeater` 862, `ViewManager` 1,036, `ViewportManagerWithPlatformFeatures` 1,077, `FlowLayoutAlgorithm` 812, `ElementManager` 507, `FlowLayout` 454, `ItemsRepeaterScrollHost` 435, `StackLayout` 383, `UniformGridLayout` 350, `Phaser` 234, `Layout` 204, `RecyclePool` 140, `VirtualizingLayoutContext` 127, `RecyclingElementFactory` 125, `ItemTemplateWrapper` 114, `ItemsSourceView` 102, plus the State/Context/Adapter files | `Controls/Repeater/*` (156 files, `.mux.cs` ports) |
| 07-09 popup/tooltip | `PopupAutomationPeer` 230, `PopupRootAutomationPeer` 209, `ToolTipAutomationPeer` 34 | `tool_tip.rs` header defers "`TemplateSettings` ... `OnApplyTemplate`'s `LayoutRoot` shadow, visual states (`Opened`/`Closed` transitions) and the automation peer" to 07-09 |

**Public Repeater types at the pin** (`git show 14364e6c:src/controls/dev/Repeater/ItemsRepeater.idl`): `ItemsSourceView`, `ItemsRepeater`, `ElementFactory`, `LayoutContext`, `NonVirtualizingLayoutContext`, `VirtualizingLayoutContext`, `Layout`, `NonVirtualizingLayout`, `VirtualizingLayout`, `ItemsRepeaterScrollHost` (public, so it is in scope by D-08), `ItemsRepeaterElementPreparedEventArgs`/`ClearingEventArgs`/`IndexChangedEventArgs`, `UniformGridLayoutState`/`StackLayoutState`/`FlowLayoutState`, `UniformGridLayout`, `StackLayout`, `FlowLayout`, `RecyclePool`, `RecyclingElementFactory`, `SelectTemplateEventArgs`, enums `ElementRealizationOptions`, `IndexBasedLayoutOrientation`, `FlowLayoutLineAlignment`, `UniformGridLayoutItemsJustification`, `UniformGridLayoutItemsStretch`, interface `IKeyIndexMapping`. The same IDL also declares `LinedFlowLayout` (8,116 lines of C++), `SelectionModel`, `IndexPath` and `ItemCollectionTransition*` (Open Question 2). `ElementFactoryGetArgs`, `ElementFactoryRecycleArgs` and `IElementFactory` are already in the model (ids 547, 548, 587). `DataTemplate`/`DataTemplateSelector` implement `IElementFactory` (`DataTemplate_Partial.cpp:41,121`, `DataTemplateSelector_Partial.cpp:21,47`) and are not yet ported in `data_template.rs` (2 `element-factory` awaiting rows).

## Upstream test map (candidates to capture with `port-status --capture`)

| Area | Files (TestMethod count) |
|------|--------------------------|
| Automation | `RuntimeTests/.../Automation/Given_AutomationPeer.cs` (57), `Given_AccessibleScrollViewer.cs` (22), `Given_AutomationPropertiesDefaults.cs` (4), `_AutomaticProperties` (1), `_InvalidatePeer` (1); `UnitTests/Windows_UI_Xaml/Given_AutomationProperties.cs` (1), `Windows_UI_Xaml_Automation/Given_AutomationPeerProviderTargets.cs` (2) |
| Scroll | `Given_ScrollViewer.cs` (71), `ScrollViewerTests/Given_ScrollViewer_Anchoring.cs` (19), `_ScrollChaining.cs` (13), `_AnchoringAllocations.cs` (2), `Given_ScrollViewer_Zoom.cs` (15: zoom is likely n/a/deferred), `Primitives/Given_ScrollBar.cs` (9), `Given_FrameworkElement_EffectiveViewport.cs` (21), `Given_UIElement.BringIntoView.cs` (1); `ScrollPresenter/*.mux.cs` and `Repeater/EffectiveViewportScrollPresenterTests.mux.cs` → `n/a:scrollpresenter-deferred (D-01)` |
| Repeater | `Repeater/Given_ItemsRepeater.cs` (33), `_FastScroll` (16), `_Leak` (11), `RepeaterTests.mux.cs` (17), `FlowLayoutTests.mux.cs` (36), `FlowLayoutCollectionChangeTests.mux.cs` (15), `RecyclePoolTests.mux.cs` (4), `RepeaterFocusTests.mux.cs` (1), `EffectiveViewportScrollViewerTests.mux.cs` (5), `UniformGridLayout/Given_UniformGridLayout.cs` (2) |
| Navigation | `UnitTests/Windows_UI_XAML_Controls/Frame/Given_Frame.cs` (12), `RuntimeTests/.../Controls/Given_Frame.cs` (16), plus 7 Given_FocusManager page-navigation rows |
| Content/icons | `Given_ContentControl.cs` (12), `Given_ContentPresenter.cs` (22), `Given_Viewbox.cs` (1), `Icons/Given_FontIcon` (8), `Given_SymbolIcon` (9), `Given_PathIcon` (4), `Given_BitmapIcon` (9), `Given_IconSourceElement` (1), `ImageIcon/ImageIconTests.mux.cs` (1), `IconSource/IconSourceApiTests.mux.cs` (11) |
| Popup/ToolTip | `Primitives/Given_Popup.cs` (25), `Given_ToolTip.cs` (46), `Given_Popup_LightDismiss_UITest` (7), `Given_Popup_HVAlign_UITest` (1) |

The HotReload `HRApp/Tests/*` files are not ports. Disposition them `n/a:hot-reload`.

## Code Examples

### ClassVTable slot addition (shape only)
```rust
// crates/uno-props/src/class_vtable.rs: add beside hit_test_local, and add
// `on_create_automation_peer: None,` to ClassVTable::EMPTY (the one place new slots are added).
/// `UIElement.OnCreateAutomationPeer`: returns the element's peer, or `None` (WinUI default).
pub type OnCreateAutomationPeerFn = fn(&Strong<DependencyObject>) -> Option<Strong<DependencyObject>>;
```
The slot and type names are new proposals `[ASSUMED]`. Only `hit_test_local`, `overrides` and `ClassVTable::EMPTY` are existing names.

### Rendering hook placement (order per xcpcore.cpp)
```rust
// composition_target::prepare_frame. Existing lines 48-49 shown; the NEW steps are commented.
uno_anim::time_manager::tick(now_ns);
update_layout(root)?;
// NEW: raise CompositionTarget.Rendering (RenderingTime = last tick time) if listeners exist,
//      then update_layout(root)? again (xcpcore.cpp "User could have changed layout").
// NEW: run phased BuildTree work (ItemsRepeater BuildTreeScheduler) with a pump-time budget.
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| WinUI ScrollViewer over DirectManipulation | Uno managed ScrollViewer over an in-process recogniser (D-01) | Uno 5+ Skia | No ScrollPresenter. Feel follows Uno |
| `VirtualizingStackPanel` + `ItemContainerGenerator` | `ItemsStackPanel` (ModernCollectionBasePanel) | Windows 8.1 | VSP/ICG are legacy but public. Both are required by LAYT-03 |
| `rustybuzz`-style deps | n/a | — | No new dependencies |

**Deprecated/outdated:** `ItemContainerGenerator` methods are documented as legacy in WinUI. They still need to work because they are public API and LAYT-03 names them.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | MCBP files needed for ItemsStackPanel/ItemsWrapGrid in a plain ItemsControl exclude Interaction (drag reorder), StickyHeaders (grouped headers) and ICTCP/ContainerContentChanging (ListViewBase phasing), which can be deferred to Phase 8 with ListView | Open Question 1 | If tests need them, 07-07 grows by about 1,500 lines |
| A2 | A `src/bin` target with `unsafe impl GlobalAlloc` in `uno-host-headless` is acceptable under the host-crate unsafe rule | Pattern 6 | Owner may want the harness elsewhere. Peak bytes would then come from OS APIs |
| A3 | `LinedFlowLayout`, `SelectionModel`, `IndexPath`, `ItemCollectionTransition*` are outside D-08's "ItemsRepeater/Layout" scope | Open Question 2 | If inside, about 9k more lines plus tests (`Given_LinedFlowLayout` 7, `SelectionModelTests`) |
| A4 | Proposed slot name `on_create_automation_peer` and module layout | Code Examples, Structure | Naming only |
| A5 | Zoom (`ZoomMode`, `ZoomToFactor`, `Given_ScrollViewer_Zoom`) is out of Phase 7 scope apart from storing properties | Upstream test map | ZoomToFactor is a public model method. If zoom must work, 07-06 grows |
| A6 | Frame navigation transitions (`NavigationThemeTransition`) can use the Phase 4 transition infrastructure or be deferred with a deviation | Discretion | Visual difference only |
| A7 | 06-10's `page.rs` minimal vtable lands before 07-05 | Dependencies | 07-05 would have to create it |

## Open Questions

1. **ItemsStackPanel / ItemsWrapGrid source: WinUI MCBP or Uno managed?**
   - What we know: D-13 makes WinUI the default. The WinUI path is about 20k lines of C++ (MCBP + strategies) plus an `IGeneratorHost` retrofit of `items_control.rs`, which today is "the minimal non-virtualizing items host" with "no virtualization, recycling or `ItemContainerGenerator`" (`items_control.rs:1-13`). Uno's ItemsStackPanel uses its own 1.9k-line `VirtualizingPanelLayout` and has no ItemsWrapGrid.
   - Recommendation: keep WinUI (consistent with D-07/D-13), port MCBP one file per upstream file, defer the ListView-only files per A1, and split 07-07 into at least three plans (ItemsControl generator host + ICG; MCBP core + StackingLayoutStrategy + ItemsStackPanel; WrappingLayoutStrategy + ItemsWrapGrid; OVP + VSP). **Ask the owner** before planning whether a D-01-style Uno exception is preferred for ItemsStackPanel.
2. **Do `LinedFlowLayout`, `SelectionModel`, `IndexPath`, `ItemCollectionTransitionProvider` fall under D-08?** They are public in the same IDL. LAYT-04 names only Stack/UniformGrid/Flow. Recommendation: exclude them and record a deviation. Confirm with the owner.
3. **LAYT-05's wording includes ScrollPresenter**, which D-01 excludes. Recommendation: close LAYT-05 with a `tracking/deviations/07-06-no-scroll-presenter.md` entry and a REQUIREMENTS note. Planner should include that task.
4. **Peer `*Core` overridables: `set_member` patches or an extractor fix?** An extractor fix regenerates `xamlom.json` and may add overridables to other types too (a larger `ids.lock` diff). Recommendation: extractor fix, scoped to the `IsExcludedFromCore` public-virtual pattern, reviewed diff.
5. **Phase 1 baseline has no list-scrolling or memory metric.** D-11's comparison needs an Uno C# counterpart page (100k items in ItemsStackPanel/ItemsRepeater) measured with `baseline/run.ps1`. Recommendation: record field names compatible with `results.json` now, and capture the C# counterpart as a follow-up (not gated, D-12).
6. **Execution order vs Phase 6.** Phase 6 is unexecuted and Phase 5 has 05-27 open. Plans can be written now, but every plan's `depends_on` should name the Phase 6 artefacts it uses (`crates/uno-xaml`, `crates/uno-theme-fluent`, `template_contract.rs`, `page.rs`, `button.rs`, `window.rs`).

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust toolchain | all | ✓ (`~/.cargo/bin`, add to PATH in Git Bash) | cargo/rustc 1.100.1 | — |
| WinUI source at pin | ports, capture | ✓ `X:\src\microsoft-ui-xaml` (checkout on 1.8-stable; pin commit present) | 14364e6c | `git show 14364e6c:` only |
| Uno source at pin | ports, capture | ✓ `X:\src\uno` HEAD `2644c82a6f` | 2644c82a6f | — |
| Fluent corpus crate | template contract | ✗ (Phase 6 06-09 not executed) | — | Blocks 07-02 and every contract test until Phase 6 lands |
| XAML loader | templates from XAML | ✗ (06-01..06-04 not executed) | — | Blocks |
| `cbindgen` | header check | ✓ `~/.cargo/bin/cbindgen.exe` | (CI pins 0.29.4) | — |
| Skia prebuilt | goldens / Win32 visual mount | per `tools/fetch-skia.ps1` | — | Headless correctness tests do not need goldens |

**Missing dependencies with no fallback:** the Phase 6 deliverables (loader, Fluent corpus, template-contract base, Page/Button/Window). Phase 7 execution must wait for Phase 6.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[test]` (integration tests in `crates/*/tests/*.rs`) |
| Config file | none. CI: `.github/workflows/ci.yml` |
| Quick run command | `cargo test -p uno-element --test <file>` (a cached single target ran in about 4 s this session: `manipulations`, 13 passed) |
| Full suite command | `cargo test --workspace --no-fail-fast 2>&1 \| tee target/test.log && cargo xtask port-status --check --test-log target/test.log` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| A11Y-01 | Peer tree walk from root; patterns; AutomationProperties | integration | `cargo test -p uno-element --test automation` | ❌ Wave 0 |
| CTRL-04 | Template contract per Tier 1 control on real Fluent XAML | integration (data-driven) | `cargo test -p uno-theme-fluent --test template_contract` | ❌ (06-09 creates the base) |
| CTRL-01 | Content/icons/shapes/image/popup/tooltip behaviour + ported Uno tests | integration | `cargo test -p uno-element --test content_controls` / `icons` / `shapes` / `image` / `popup` / `tool_tip` | partial (shapes, image, popup, tool_tip exist) |
| LAYT-05 | Wheel, drag, keyboard, touch inertia, snap, chaining, BringIntoView, EffectiveViewport | integration via `window_input` + `prepare_frame(now_ns)` | `cargo test -p uno-element --test scroll_viewer` / `effective_viewport` | ❌ Wave 0 |
| LAYT-03 | Visible-only materialisation + recycling (small counts) | integration | `cargo test -p uno-element --test virtualizing_panels` | ❌ |
| LAYT-04 | Repeater layouts, recycle pool, element factory | integration | `cargo test -p uno-element --test items_repeater` | ❌ |
| LAYT-03/04 SC3 | 100k stress, record JSON | tool run (not gated, D-12) + small-count test (gated) | `cargo run -p uno-host-headless --release --bin stress -- --record baseline/stress-07.json` | ❌ |
| APP-02 | Navigate/back/forward, back stack, cache modes, state round-trip | integration | `cargo test -p uno-element --test frame_navigation` | ❌ |

### Sampling Rate
- **Per task commit:** the touched test target(s) + `cargo xtask stub-gate` + `cargo clippy -p uno-element --all-targets -- -D warnings`
- **Per wave merge:** full suite + `port-status --check` + `cargo run -p api-gen -- check` + `cargo xtask capi-header-check`
- **Phase gate:** full suite green, no `awaiting:phase7` rows left (`grep -rc 'awaiting:phase7' tracking/upstream-tests` returns all zeros), stress record committed

### Wave 0 Gaps
- [ ] API-model batch (Repeater family, `ImageIcon`, `PopupAutomationPeer`, AutomationPeer `*Core` overridables) + regeneration
- [ ] `on_create_automation_peer` ClassVTable slot
- [ ] `CompositionTarget.Rendering` + phased-work hook in `prepare_frame`
- [ ] EffectiveViewport walk in `layout_manager.rs`
- [ ] Uno managed direct-manipulation seam in the input manager
- [ ] Test files listed above; stress page builder shared module
- [ ] Phase-gate check for leftover `awaiting:phase7` rows

## Security Domain

`security_enforcement: true`, ASVS level 1. This is a UI core with a C ABI. No auth, sessions or crypto.

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | no | — |
| V5 Input Validation | yes | `InputEvent::validate()` before dispatch (existing, T-05-08); `ClassVTable::validate_set` for DP writes; NaN/inf offset handling (SCP precedent "NaN is treated as 0", `scroll_content_presenter.rs:22`); `SetNavigationState` string parsing must reject malformed input with a typed error, never panic |
| V6 Cryptography | no | — |

### Known Threat Patterns for this stack
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Malformed `SetNavigationState` payload (crafted type name or length) | Tampering / DoS | Bounded parser, unknown type → `NavigationFailed`/error status, no `unwrap` |
| Non-finite `ChangeView`/offset/zoom arguments through the C ABI | Tampering | Validate in `validate_set`/method entry, return `UNO_ERR_INVALID_ARGUMENT` |
| Unbounded growth: RecyclePool, realised containers, peer cache | DoS | Recycle-pool and cache limits as upstream (`CacheSize`, `NavigationCacheMode`), assertions in the stress run |
| Re-entrancy from app callbacks (factory, layout, peer, Navigating handlers) | Tampering (UB / borrow panic) | ADR 0003: no `RefCell` borrow across callouts; queue re-entrant requests (items_control.rs T-04-36 precedent) |
| Peer tree cycles or very deep trees | DoS | Iterative walk or depth guard; peers derive from the visual tree, which already rejects cycles (`PropertyError::Cycle`) |
| Layout cycle through EffectiveViewportChanged handlers | DoS | Existing 250-iteration `MaxLayoutIterations` guard reports `LayoutError::Cycle` |

## Project Constraints (from CLAUDE.md)

- Rust only. Source of truth is WinUI 3 C++ (MIT) with Uno C# as guide. One upstream file per Rust file. Upstream tests ported with the code. No `todo!()`.
- "Done" means it builds and the relevant tests pass, with results shown. Failures and skips are stated.
- Conventional Commits. No pushes or PRs without asking. No new dependencies without asking (D-18). Match repo conventions. Keep diffs minimal.
- Binary-size rules from the first file: no per-type startup registration (static vtables, sorted `VTABLES`), function pointers over closures, thin generics, optional subsystems behind features.
- `forbid(unsafe_code)` except `uno-base`, `uno-capi`, FFI and host crates. Core never reads a clock or spawns a thread (`core-purity`).
- GSD workflow: implementation runs through `/gsd-execute-phase` executors in worktrees `X:\src\uno-rust-wt\NN-NN`. `gsd_run` lives at `C:\Users\steve\.claude-personal\gsd-core\bin` (on this machine it resolved under `C:\Users\SteveBilogan\.claude-personal\gsd-core\bin`).
- Generated outputs are checked in and drift-checked. `ids.lock` is append-only.

## Sources

### Primary (HIGH confidence, read this session)
- `X:\src\uno-rust`: `crates/uno-props/src/class_vtable.rs:80-209`, `crates/uno-element/src/{items_control.rs:1-140, layout_manager.rs:1-30, composition_target.rs:1-100, scroll_content_presenter.rs:1-40, framework_template.rs:205-221, input_manager.rs:140-199, activation.rs}`, `crates/uno-input/src/inertia_processor.rs`, `crates/uno-base/src/refcount.rs:64-69`, `tools/xtask/src/{core_purity.rs, port_status.rs}`, `tools/xamlom-extract/Program.cs:427-445`, `api/model/uno-api.json` (queried with Python), `api/sources/{overrides.json, SOURCES.md}`, `tracking/upstream-tests/**`, `baseline/results.json`, `Cargo.toml`, `rust-toolchain.toml`, `.github/workflows/ci.yml`, `.planning/phases/06-*/06-0{1..10}-PLAN.md` headers
- `X:\src\microsoft-ui-xaml` via `git show 14364e6c:`: `src/controls/dev/Repeater/*` (IDL, BuildTreeScheduler, ViewportManagerWithPlatformFeatures), `src/dxaml/xcp/dxaml/lib/*_Partial.cpp` (sizes and part/state literals), `src/dxaml/xcp/core/dll/xcpcore.cpp:4170-4215, 6150-6215`, `src/dxaml/xcp/core/core/elements/uielement.cpp` EV walk, `src/dxaml/xcp/core/inc/LayoutManager.h`, `microsoft.ui.xaml.coretypes.idl:4634`, XamlOM `Microsoft.UI.Xaml.Automation.Peers.cs`
- `X:\src\uno` @ 2644c82a6f: `src/Uno.UI/UI/Xaml/Controls/{ScrollViewer,ScrollContentPresenter,ScrollBar,Primitives,ItemsStackPanel,ListViewBase,VirtualizingStackPanel,Repeater,Frame,Page}/*`, `UI/Xaml/Internal/*DirectManip*`, `UI/Xaml/Automation/*`, `Generated/3.0.0.0/.../{ItemsWrapGrid,ItemContainerGenerator,VirtualizingStackPanel}.cs`, `Uno.UI.FluentTheme/Resources/PriorityDefault/ScrollViewer_themeresources.xaml`, test directories

### Secondary
- `.planning/research/{ARCHITECTURE.md, PITFALLS.md}` (project research, cited for crate layout and Pitfalls 2/15)

### Tertiary
- None. No web sources were needed. All findings come from local pinned sources.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH. No new dependencies. Existing crates verified.
- Architecture/seams: HIGH for the missing seams (verified absent), MEDIUM for proposed placements.
- Scope sizing and plan splits: MEDIUM. Line counts are verified. What can be deferred is assumed (A1, A3, A5).
- Pitfalls: HIGH. Each one is backed by a file read or a command this session.

**Research date:** 2026-12-18
**Valid until:** 2027-01-17 (pins are fixed. Revalidate if Phase 6 execution changes the crate layout or the template-contract base)

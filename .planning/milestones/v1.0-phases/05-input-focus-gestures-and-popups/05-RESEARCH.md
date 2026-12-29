# Phase 5: Input, Focus, Gestures and Popups - Research

**Researched:** 2026-12-17
**Domain:** WinUI pointer/keyboard/focus/gesture/manipulation/popup/IME subsystems, ported into the existing Rust core, plus the pump-driven host contract (ABI-05)
**Confidence:** HIGH for existing-code seams, API-model contents and upstream file map (read this session); MEDIUM for the crate split, `HostServices` shape and plan sequencing (recommendation); LOW only where tagged `[ASSUMED]`

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Win32 pointer source and test input
- **D-01:** **All pointer input on Win32 comes through a `WM_POINTER` hook on the winit window.** The host subclasses the winit `HWND` with `windows-sys` (already a dependency), calls `EnableMouseInPointer(true)`, and reads `WM_POINTER*` / `WM_POINTERWHEEL` / `WM_POINTERHWHEEL` plus `GetPointerPenInfo` / `GetPointerTouchInfo`, as Uno's `Win32WindowWrapper.Pointers.cs` does. Mouse, wheel, touch and pen arrive as one ordered stream with real device type, pressure, tilt, eraser, barrel button and contact rect. winit keeps the window, keyboard, resize and the pump; its `CursorMoved`/`MouseInput`/`Touch` events are not used for pointers (winit 0.30 reports pen as `Touch` with pressure only). — **Reversibility:** reversible — host-internal; the core only sees `window_input` events.
- **D-02:** **Headless tests drive input through a test-support helper over `window_input`.** A `Finger`/`Mouse`/`Pen`/keyboard helper mirrors the names of Uno's `InputInjectorExtensions` and feeds the same `window_input` entry the Win32 host uses, so tests exercise the real host contract. The public `Windows.UI.Input.Preview.Injection.InputInjector` type does not enter the API model in this phase.
- **D-03:** **Live Win32 touch and pen are verified by an OS-injection integration test plus one hardware UAT.** The test drives the real window with `InjectSyntheticPointerInput` (touch and pen) through `windows-sys` and asserts the routed events. One human pass on real touch/pen hardware happens at end of phase (existing `human_verify_mode: end-of-phase`). Whether the injection test can run on the CI runner's desktop session is a research item; if it cannot, it runs locally and the gap is stated, not hidden.
- **D-04 [informational]:** **The `window_input` contract stays platform-neutral.** macOS and Linux hosts are milestone-one targets (owner decision 2026-12-16), so no Win32 type or message semantic appears in the core's input events. A winit-event mapping for those hosts is not built here (no host crate exists for them yet).

#### IME route and text-input target
- **D-05:** **Win32 IME uses IMM32, handled in the same window hook** (`WM_IME_STARTCOMPOSITION` / `WM_IME_COMPOSITION` / `WM_IME_ENDCOMPOSITION`, `ImmGetCompositionString`, candidate-window placement), using `windows-sys` only, following Uno's `Win32ImeTextBoxExtension.cs` and `Win32ImeCaretManager.cs`. winit's `WindowEvent::Ime` is not used (preedit text and cursor range only, no clause attributes). No new dependency; the full `windows` crate is not added.
- **D-06:** **The core defines an internal text-input client seam** that a focused element implements to take text input: host to core is composition start / update (text, clause attributes, caret range) / commit / cancel plus plain character input; core to host is IME on/off, caret rectangle and input scope through `HostServices`. Phase 5 proves it with a small test/sample edit element that renders through the existing `TextBlock` with an underlined composition run. It is not public API and not `TextBox`; `TextBox` implements the same seam in Phase 8. — **Reversibility:** costly — `TextBox`, `PasswordBox`, `RichEditBox`, every host's IME mapping and a later TSF text store all build on this seam.
- **D-07:** **IME verification:** headless tests send synthetic composition events through `window_input`; the Win32 hook is unit-tested with recorded `WM_IME_*` message sequences for Japanese, Korean (Hangul ends compositions in a different order) and Chinese; the owner types with the Japanese IME once at end of phase, as success criterion 5 names.
- **D-08 [informational]:** **TSF moves to v2.** TREE-09 and plan 05-09 currently say "TSF"; they are to be amended to IMM32, and a TSF requirement (reconversion, surrounding-text queries) added to v2 next to TREE-11, through a GSD phase-edit command. That edit is a follow-up, not done in this discussion. Until then, read "TSF" in ROADMAP.md §Phase 5 and REQUIREMENTS.md TREE-09 as "IMM32" per D-05.

#### Popup layer split
- **D-09:** **Behaviour now, control pass later.** Phase 5 ports in full: `Popup`, `PopupRoot`, light dismiss, `FlyoutBase` (open/close lifecycle, `ShowAt`, placement and edge flipping) and `ToolTipService`. It also ports the open/close/placement members of `ToolTip`, `Flyout` and `MenuFlyout`, hosted in code-built presenters. Automation peers, `TemplateSettings`, visual states, default styles and the menu item types (`MenuFlyoutItem`, sub-items, separators, toggle/radio items) are recorded in the tracker as awaiting Phase 7 or 8 and are not stubbed. How a partially ported file is counted by the port-tracker gate is for research and planning to settle within the existing tracker rules.
- **D-10:** **Popups are in-window only, as in Uno.** Every popup is a visual child of the popup root on the window's one surface and is clipped to the window. `ShouldConstrainToRootBounds = false` is accepted but has no effect and `IsConstrainedToRootBounds` reports true; this is logged in `tracking/deviations` as a deviation from WinUI desktop with citations.
- **D-11:** **Phase 5 does not depend on Phase 4.** No `ControlTemplate` and no theme transitions (`PopupThemeTransition`, tooltip fades) are used: presenters in tests are built in code and popups open and close without transitions. Templated presenters and open/close transitions are tracked as awaiting the Phase 7-8 control pass. The same rule applies to the rest of the phase (for example focus visuals): nothing in Phase 5 may require Phase 4 code.

#### Gesture and inertia reference
- **D-12:** **Uno recognises, WinUI routes.** Uno's `GestureRecognizer`, `GestureRecognizer.Manipulation` and `InertiaProcessor` are the source of truth for recognition, thresholds and inertia. This is a standing, recorded exception to the "WinUI C++ wins" rule, because WinUI delegates recognition and inertia to closed Windows components (InteractionContext, DirectManipulation) and has no portable source. Which element receives each gesture event, the raise order and `Handled` behaviour follow WinUI's `InputServices.cpp`; where Uno's routing differs, the difference is logged as a deviation. — **Reversibility:** costly — every scrolling control's feel, the ported tests and the oracle traces depend on these constants and curves.
- **D-13:** **Inertia reference values come from ported tests plus a Uno trace oracle.** Port Uno's 71 unit tests in `Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs`. Add a small C# oracle under `tools/oracles` (same pattern as `layout-oracle`, `text-oracle`, `uno-capture`) that runs Uno's recogniser on a few scripted flicks, pinches and rotations and writes per-tick delta, cumulative and velocity values as JSON. Rust replays the same scripts on the fake clock and compares within a stated, recorded tolerance.
- **D-14:** **The recogniser is an internal engine.** Only the types `UIElement`'s events need enter the API model: `PointerRoutedEventArgs`, `PointerPoint` and its properties, the `Tapped`/`DoubleTapped`/`RightTapped`/`Holding` args and the `Manipulation*` args (plus the keyboard, focus and popup types the other plans need). The public `Microsoft.UI.Input.GestureRecognizer` class is not added.

#### Tracker hygiene
- **D-15:** **Triage the stray text entries.** 20 tracker entries in `Given_TextBlock.cs.json` and `Given_TextBlock_ShapingCache.skia.cs.json` are tagged `awaiting:phase5:*` for text features outside this phase (text highlighters, trimmed state, paragraph/per-run/layered flow direction, rich-edit format, spell check, segments, baseline offset, custom text layout, XamlRoot on inlines). One Phase 5 task reviews each: tests that only needed input, hit testing or `XamlRoot` are ported here; the rest are re-tagged to the phase that owns the feature (Phase 7-8 text controls, or v2 for RichEdit) with a reason. No text feature is added to Phase 5.

#### Carried forward (not re-decided)
- **D-16 [informational]:** WinUI C++ at `winui3/release/1.6-stable` `14364e6c` wins on disagreement except where D-12 says otherwise; Uno `2644c82a6f` guides; differences go to `tracking/deviations` with citations (Phase 2 D-13, Phase 3 D-02).
- **D-17 [informational]:** Uno's unit and runtime tests are the upstream tests; tests that build their tree from XAML are translated to code-built trees with citations (Phase 3 D-11/D-12). The `awaiting:phase5:*` entries are the work queue: 16 `input`, 5 `flyout`, 1 `popup`, 1 `hit-testing`, plus the 20 of D-15.
- **D-18 [informational]:** The Win32 host stays on `winit` 0.30.13 confined to `uno-host-win32`; the headless host is single-threaded on the fake clock; the core never owns a loop, blocks, reads the clock or spawns a thread (Phase 3 D-04/D-07/D-18). Holding timers, tooltip delays and inertia ticks take time from the pump.
- **D-19 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22). A name search on 2026-12-17 found `Popup`, `ToolTip`, `XamlRoot` and `KeyboardAccelerator` in `api/model/uno-api.json`, and did not find `FlyoutBase`, `MenuFlyout`, `FlyoutPresenter`, `ToolTipService`, `FocusManager`, `PointerRoutedEventArgs` or `ManipulationDeltaRoutedEventArgs`; the researcher confirms the full list.
- **D-20 [informational]:** Dependencies are approved as a set per phase (Phase 1 D-13/D-15). No new crate is anticipated: the hook, IMM32 and injection use more `windows-sys` 0.101.0 features, and the oracle is a C# tool. The full `windows` crate, or anything else unanticipated, is asked about before adding.

### Claude's Discretion
- The `window_input` wire shape (one tagged `repr(C)` event by pointer, or per-kind functions) within the existing rule of scalars, pointers and `f64` only, no struct by value; and the exported names. Existing exports are `uno_init` / `uno_pump`; the roadmap's `core_*` / `window_*` names describe roles, not required symbols.
- Which `HostServices` entries complete ABI-05 in this phase (cursor, IME state, frame and wake are needed; clipboard belongs to APP-05 in Phase 6).
- Hit-testing structure, cursor resolution, and the mapping from winit key events to `VirtualKey` and `CharacterReceived`.
- Focus visuals without the Fluent theme: follow WinUI's `FocusRect` component and its C++ fallback values.
- Tab and XY navigation, access keys and keyboard accelerators: port WinUI's C++ (`components/focus`, `AccessKeys`, `KeyboardAccelerator`) under D-16.
- Crate layout for input, focus, gestures and popups within ARCHITECTURE.md's structure.
- Inertia tick source on the pump, the oracle's script set and its tolerance value (recorded with the oracle).
- Which Uno test files are ported per plan, and the plan order inside the phase.

### Deferred Ideas (OUT OF SCOPE)
- **TSF text store on Win32** (reconversion, surrounding-text queries) — v2 requirement next to TREE-11. Follow-up: amend TREE-09 and plan 05-09 wording to IMM32 through a GSD phase-edit command (D-08).
- **Public `Windows.UI.Input.Preview.Injection.InputInjector`** in the API model — later, if apps or the C# projection need it.
- **Public `Microsoft.UI.Input.GestureRecognizer`** in the API model — same.
- **Public `Windows.UI.Text.Core` (`CoreTextEditContext`)** as an app-facing text-input API — not planned.
- **Windowed (out-of-window) popups on desktop** — would need multi-window host support.
- **Popup open/close theme transitions, templated presenters, automation peers, menu item types** — Phase 7-8 control passes.
- **winit-event input mapping for macOS and Linux hosts** — with those host crates.
- **Composition `InteractionTracker`** — not needed by the Phase 7-8 controls.
- **Recording the macOS/Linux milestone-one scope change in ROADMAP.md and REQUIREMENTS.md** (Linux is still v2 `APP-09`; macOS is absent) — needs its own GSD command.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| TREE-04 | Pointer input — mouse/touch/pen, capture, enter/exit/move/pressed/released/wheel, cursor | §Pattern 2 (pointer pipeline), §Pattern 3 (host contract), §Hit-testing §Pattern 1; WinUI `InputServices.cpp` + Uno `UIElement.Pointers*.cs` / `Win32WindowWrapper.Pointers.cs` |
| TREE-05 | Gestures (Tapped, DoubleTapped, RightTapped, Holding) and manipulation with inertia | §Pattern 4 (recogniser, 1:1 from Uno), §Pattern 5 (manipulation/inertia); Uno `GestureRecognizer*.cs` + `Given_GestureRecognizer.cs` (72 methods) + gesture oracle |
| TREE-06 | Keyboard input, `KeyboardAccelerator`, access keys, `FocusManager`, tab and XY focus, `FocusState` | §Pattern 6 (keyboard/accelerators/access keys), §Pattern 7 (FocusManager, focus visuals); WinUI `focusmgr.cpp`, `components/focus`, `AccessKeys`, `KeyboardAccelerator`, `components/FocusRect` |
| TREE-07 | Hit testing — `IsHitTestVisible`, clip- and transform-aware, shape geometry | §Pattern 1; existing `UIElement::transform_to_visual`, `Geometry::fill_contains`, composition clips; WinUI `shape.cpp:1447-1513`, `uielement.cpp` hit-test visibility |
| TREE-08 | Popup layer — `Popup`, `XamlRoot`, light dismiss, `ToolTip`, `Flyout`/`MenuFlyout` placement | §Pattern 8 (popup layer); WinUI `popup.cpp`, `ToolTipService_Partial.cpp`, Uno `PopupPanel.Placement.cs`, `FlyoutBase.Placement.mux.cs` |
| TREE-09 | Text input / IME on Win32 (read IMM32 per D-05/D-08) | §Pattern 9 (IMM32 hook + text-input seam); Uno `Win32ImeTextBoxExtension.cs`, `Win32ImeCaretManager.cs`; windows-sys `Win32_UI_Input_Ime` |
| ABI-05 | Pump-driven host contract — `core_init`, `core_pump(now)`, `core_next_wake`, `core_post`, per-window input/frame calls, `HostServices` vtable; core never owns a loop, blocks or spawns a thread | §Pattern 3; existing `uno-host` `Dispatcher`/`HostCallbacks`, `uno-capi` `uno_init`/`uno_pump`, `core-purity` gate |
</phase_requirements>

## Project Constraints (from CLAUDE.md)

Global (`~/.claude-personal/CLAUDE.md`) and project (`.claude/CLAUDE.md`) directives the planner must honour:

- **Done means it builds and the relevant tests pass**; show results; never claim done with red tests or skipped steps.
- **No new dependencies without asking.** D-20: none anticipated; the only change is adding `windows-sys` 0.101.0 feature names (already an approved dependency).
- **One upstream file to one Rust file**, header citing upstream files and SHA (`Port of:` / `Implements:` / `Tests:`), upstream tests ported with the code, **no `todo!()`/`unimplemented!()`/unwaived `#[ignore]`** (clippy deny + `cargo xtask stub-gate`).
- **Source of truth:** WinUI C++ `winui3/release/1.6-stable` `14364e6c` wins; Uno `2644c82a6f` guides; D-12 is the recorded exception (gesture/inertia from Uno). Deviations go in `tracking/deviations/<plan>-<slug>.md`.
- **Conventional Commits**; no push / force-push / PR without asking. Executors work in `X:\src\uno-rust-wt\NN-NN` worktrees on a branch per plan.
- **Binary-size rules from the first file:** no per-type startup registration, thin generics over one non-generic core, function pointers over stored closures, one type-erased observer, optional subsystems behind Cargo features.
- **`forbid(unsafe_code)`** everywhere except `uno-base`, `uno-capi`, `uno-skia-sys` and host crates; the Win32 hook/IMM32/injection `unsafe` lives only in `uno-host-win32`.
- **Core purity:** `cargo xtask core-purity` rejects `thread::spawn`, `thread::Builder`, `thread::sleep`, `Instant::now` and `SystemTime` in every core crate (host crates and `uno-skia-sys` excluded). Holding/tooltip/inertia timers must take time from the pump.
- **No borrow across a callback** (ADR 0003): every input handler, focus event and gesture callback runs after the state mutation borrow ends.
- **A ported upstream test counts only if it exists, asserts something and passes in the same run**; `cargo xtask port-status --check --test-log target/test.log` is a CI gate.

## Summary

Phase 5 is nine plans across seven requirements. The good news from reading the tree is that the **foundation is already in place and the API model is nearly complete**: `api/model/uno-api.json` already carries `PointerRoutedEventArgs`, `Pointer`, `TappedRoutedEventArgs`, `DoubleTappedRoutedEventArgs`, `RightTappedRoutedEventArgs`, `HoldingRoutedEventArgs`, all `Manipulation*` args, `KeyRoutedEventArgs`, `CharacterReceivedRoutedEventArgs`, `GettingFocusEventArgs`/`LosingFocusEventArgs`, `FocusManager`, `KeyboardAccelerator`, `AccessKeyManager`, `Popup`, `FlyoutBase`, `Flyout`, `MenuFlyout`, `FlyoutPresenter`, `ToolTip`, `ToolTipService` and `XamlRoot` — with their properties, events and methods. The D-19 note that several of these were absent is stale (verified against the checked-in model this session). The missing API-model types are a small, bounded set: `Microsoft.UI.Input.PointerPoint`, `PointerPointProperties` and `PointerUpdateKind`, plus three collection types referenced by properties (`KeyboardAcceleratorCollection`, `PointerCollection`, `InputScopeNameCollection`). Everything else the phase needs in the model is there.

The existing core already has the seams Phase 5 builds on: the routed-event engine with API-model `EventIndex` constants (`EVENT_UIELEMENT_POINTERPRESSED = 177` etc.), `UIElement::transform_to_visual`, layout offsets/sizes, composition visuals and clips, `Geometry::fill_contains` (`sk_path_contains` in the Skia backend), `DispatcherTimer` on the pump fake clock, `ContentRoot`/`XamlRoot`, and two working hosts (headless and Win32). What is missing is the input/focus/popup layer itself and the **host contract**: `uno-host` has only `HostCallbacks { ctx, wake, request_frame }`, `uno-capi` exports only `uno_init`/`uno_pump`, and neither host has a `window_input` or `window_frame` entry or a `HostServices` vtable.

**Primary recommendation:** put the element-facing subsystems (hit testing, pointer state/routing, keyboard, focus, popups, text-input seam) in `uno-element` modules; put the pure, tree-agnostic engines (gesture recogniser, manipulation/inertia processor, focus-navigation algorithms, popup placement math, key/accelerator matching) in a new `uno-input` crate with no `uno-element` dependency (depends on `uno-types`, `uno-gfx`, `uno-dispatch`); add an append-only `HostServices` vtable and a platform-neutral `InputEvent` to `uno-host`; wire `window_input`/`window_frame`/`core_next_wake`/`core_post` through `uno-capi`; implement the `WM_POINTER` + `WM_IME_*` WndProc subclass and winit key mapping in `uno-host-win32`; add a synthetic `Finger`/`Mouse`/`Pen`/`Keyboard` helper to `uno-host-headless`; and add `tools/oracles/gesture-oracle` (C#) with committed JSON traces for inertia.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Hit testing (TREE-07) | Core element tree (`uno-element`) | Host supplies window-space coordinates | Needs element layout offset/size, transforms, clip, visibility, shape geometry and z-order — all owned by the element/composition layers |
| Pointer capture, enter/exit, routed pointer events, cursor resolution (TREE-04) | Core (`uno-element`) | Host translates raw input to `window_input` and sets the OS cursor | Platform-neutral contract (D-04); capture state and routing live with the tree |
| `window_input` / `window_frame` / pump / `HostServices` (ABI-05) | `uno-host` + `uno-capi` | `uno-host-win32`, `uno-host-headless` implement the host side | One contract crate with no platform code; hosts are clients |
| Win32 pointer stream (`WM_POINTER*`) and OS injection | `uno-host-win32` | — | Win32 messages, device rects, coordinate scaling are host concerns (D-01) |
| Gesture recognition and inertia (TREE-05) | `uno-input` pure engine | `uno-element` raises the routed gesture/manipulation events; pump timers tick inertia | D-12: recogniser constants/curves are Uno's; engine is tree-agnostic and fake-clock testable |
| Keyboard routing, accelerators, access keys (TREE-06) | `uno-element` + `uno-input` matcher | Host maps winit keys → `VirtualKey`/`CharacterReceived` | Focused-element routing is tree state; matching is pure |
| FocusManager, tab/XY navigation, FocusState, focus visuals (TREE-06) | Core (`uno-element`/`uno-input`) | Host reports activation and input device | Focus is UI-tree state; host has no focus policy |
| Popup layer — PopupRoot, light dismiss, Flyout/ToolTip placement (TREE-08) | Core (`uno-element`) on `ContentRoot` | Host supplies window bounds/scale | In-window popups are visual children of the popup root on the one surface (D-10) |
| Win32 IME (IMM32) | `uno-host-win32` | Core text-input client seam (`uno-element`) + `HostServices` for IME on/off, caret rect, input scope | IMM32 messages and HIMC are Win32; the seam is platform-neutral (D-05/D-06) |
| Cursor | Core resolves via hit test | `HostServices.set_cursor` → host calls `SetCursor` | Cursor follows the element under the pointer; only the OS call is host-side |

## Standard Stack

### Core (existing — no new crates)

| Library / crate | Version | Purpose | Why Standard |
|-----------------|---------|---------|--------------|
| `windows-sys` | `=0.101.0` (already a dep of `uno-host-win32`) | `WM_POINTER*`, IMM32, `InjectSyntheticPointerInput`, `SetWindowLongPtrW`/`CallWindowProcW`, capture, caret | D-01/D-05/D-20: approved dependency; no full `windows` crate |
| `uno-element` | workspace | Element tree, routed events, layout/transform/clip, shapes, composition sync, `ContentRoot`/`XamlRoot` | Phase 2/3 foundation |
| `uno-props` | workspace | `ClassVTable`, `DependencyObject`, event lists (`EventIndex`, `RoutedEventArgs`) | Phase 2 foundation |
| `uno-dispatch` | workspace | `DispatcherTimer` on the pump fake clock (Holding 800 ms, tooltip delays, inertia 30 Hz ticks) | Phase 2/3; core never reads a clock |
| `uno-composition` | workspace | Visuals, `ContainerVisual::children_in_render_order`, clips, transforms | Phase 3 foundation; popup root attaches as a visual |
| `uno-gfx` | workspace | `PathData`, `Geometry::fill_contains`, `get_stroke_fill_geometry`, `StrokeStyle` | Phase 3 foundation; hit-test geometry |
| `uno-host` | workspace | `Dispatcher`, `HostCallbacks`, `Poster`; **will gain `HostServices` and `InputEvent`** | The one contract crate |
| `uno-capi` | workspace | `extern "C"` exports + cbindgen header; **will gain the ABI-05 entry points** | ABI-01/03 boundary |
| `uno-host-win32` | workspace | `winit` 0.30.13 host; `ElementHost`; render thread | D-01/D-18 |
| `uno-host-headless` | workspace | Deterministic single-threaded fake-clock host | D-02/D-18 |
| `tools/oracles` (C# / .NET SDK 11.0.101) | pinned by `global.json` | New `gesture-oracle` beside `layout-oracle`, `text-oracle`, `uno-capture` | D-13 |

### Supporting — `windows-sys` 0.101.0 features to add to `uno-host-win32`

Existing features in `crates/uno-host-win32/Cargo.toml`: `Win32_Foundation`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Dwm`. Add (verified present in the registry crate this session):

| Feature | Symbols used | Why |
|---------|--------------|-----|
| `Win32_UI_Input_Pointer` | `EnableMouseInPointer`, `GetPointerInfo`, `GetPointerType`, `GetPointerPenInfo`, `GetPointerTouchInfo`, `GetPointerDeviceRects`, `InjectSyntheticPointerInput` | D-01 pointer stream; D-03 injection |
| `Win32_UI_Controls` | `CreateSyntheticPointerDevice`, `DestroySyntheticPointerDevice`, `HSYNTHETICPOINTERDEVICE`, `POINTER_TYPE_INFO` | Required by `InjectSyntheticPointerInput` |
| `Win32_UI_Input_Ime` | `ImmGetContext`, `ImmReleaseContext`, `ImmGetCompositionStringW`, `ImmSetCompositionWindow`, `ImmSetCandidateWindow`, `ImmNotifyIME` | D-05 IMM32 |
| `Win32_UI_Input_KeyboardAndMouse` | `GetAsyncKeyState` (modifiers), `SetCapture`, `ReleaseCapture`, `GetCapture` | Pointer capture / key modifiers |
| `Win32_Graphics_Gdi` | `ScreenToClient` | Client-space pointer coordinates |
| `Win32_UI_WindowsAndMessaging` (existing) | `SetWindowLongPtrW`, `CallWindowProcW`, `GetMessageTime`, `CreateCaret`, `SetCaretPos`, `DestroyCaret`, `SetTimer` | WndProc subclass, timestamps, system caret |

All symbols were confirmed in the `windows-sys-0.101.0` source (`src/Windows/Win32/UI/Input/{Pointer,Ime,KeyboardAndMouse}/mod.rs`, `UI/Controls/mod.rs`, `UI/WindowsAndMessaging/mod.rs`, `Graphics/Gdi/mod.rs`).

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| New `uno-input` crate (pure engines) | Put all modules in `uno-element` | No new crate, but `uno-element` already has ~80 modules and the engines become harder to test without a tree; `uno-input` with no `uno-element` dep gives fast unit tests and keeps layering visible. Either is within Claude's discretion. |
| IMM32 via WndProc hook (D-05) | winit `WindowEvent::Ime` | winit 0.30 gives preedit + cursor range only, no clause attributes (D-05) — rejected by owner |
| `windows-sys` | full `windows` crate | D-05/D-20 forbid adding it |
| `WM_KEYDOWN`/`WM_CHAR` in the hook | winit keyboard events (D-01) | D-01 says winit keeps keyboard; winit has no `VirtualKey` so a `KeyCode → VirtualKey` table is needed (Claude's discretion). Note the Win32 host loses Win32's `WM_CHAR`/Alt+numpad quirks; record as a deviation if observed. |
| `winit` 0.30 pen as Touch | Use winit pointer events | winit reports pen as Touch with pressure only; `WM_POINTER` gives real pen data (D-01) |

**Installation:** none — no new crate or NuGet package. Only Cargo feature names added to `crates/uno-host-win32/Cargo.toml` (and any new workspace members `crates/uno-input` added to `Cargo.toml` `members = ["crates/*"]`, which already globs).

## Package Legitimacy Audit

**No external packages are installed in this phase.** D-20 approves no new crate; the Win32 work adds `windows-sys` 0.101.0 features to an already-pinned dependency (`Cargo.lock` already resolves `windows-sys 0.101.0` via `uno-host-win32`). The gesture oracle is a C# console tool built with the pinned .NET SDK 11.0.101 and references Uno's existing local sources, following `tools/oracles/layout-oracle`.

| Package | Registry | Verdict | Disposition |
|---------|----------|---------|-------------|
| `windows-sys` 0.101.0 | crates.io (already pinned) | OK (existing, Phase 1 set) | Approved — feature additions only |
| *(no other packages)* | — | — | — |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Architecture Patterns

### System Architecture Diagram

```
Host (uno-host-win32 / uno-host-headless)
  │  raw OS input (WM_POINTER*, WM_IME_*, winit keys)  ──► platform-neutral InputEvent
  │  calls uno_* exports or the Rust API:
  │      init(host_services) · pump(now) · next_wake() · post(fn, ctx)
  │      window_input(win, InputEvent) · window_frame(win, target, ts)
  ▼
uno-capi (guard/catch_unwind, handle table, validate scalars) ──► uno-host (Dispatcher, HostServices, InputEvent)
  ▼
uno-element · InputManager (per-window, UI thread)
  │  InputEvent::Pointer{Down|Move|Up|Enter|Leave|Wheel|Cancel}
  │      ├─► HitTest (IsHitTestVisible, Visibility, clip, transform, shape geometry, popup root first)
  │      ├─► pointer state: capture / entered element / pressed set
  │      ├─► raise PointerEntered/Exited/Moved/Pressed/Released/WheelChanged/CaptureLost
  │      │      via event_manager::raise_routed_event (bubble, Handled, handledEventsToo)
  │      ├─► feed uno-input GestureRecognizer → Tapped/DoubleTapped/RightTapped/Holding
  │      ├─► feed uno-input Manipulation + InertiaProcessor → ManipulationStarting/Delta/Completed
  │      │      (inertia ticks from DispatcherTimer on the pump clock)
  │      ├─► focus on press (FocusManager) → GettingFocus/LosingFocus → GotFocus/LostFocus
  │      └─► cursor resolution → HostServices.set_cursor
  │  InputEvent::Key{Down|Up} → focus route → KeyDown/Up → KeyboardAccelerator / AccessKey
  │  InputEvent::Character → focused text-input client
  │  InputEvent::Ime{Start|Update|Commit|Cancel} → focused text-input client
  ▼
element tree mutations → layout dirty / render dirty → HostServices.request_frame
  ▼
uno-element::popup_root (visual child above content) · FocusRect overlay · composition → frame snapshot
```

### Recommended Project Structure

```
crates/
├── uno-input/                      # NEW: pure engines, no uno-element dependency
│   └── src/
│       ├── gesture.rs              # GestureRecognizer (1:1 Uno), thresholds
│       ├── manipulation.rs         # Manipulation + InertiaProcessor (1:1 Uno)
│       ├── focus_nav.rs            # tab order + XY focus algorithm (WinUI components/focus)
│       ├── accelerators.rs         # KeyboardAccelerator / AccessKey matching
│       └── placement.rs            # Flyout/ToolTip placement + edge flipping math
├── uno-element/src/
│   ├── hit_test.rs                 # TREE-07: HitTest, IsHitTestVisible, clip/transform/shape
│   ├── pointer.rs                  # Pointer, PointerPoint, PointerPointProperties, PointerRoutedEventArgs
│   ├── pointer_input.rs            # InputManager: window_input → hit test → routed events → recognizer
│   ├── keyboard.rs                 # key routing, CharacterReceived, KeyboardAccelerator, AccessKeyManager
│   ├── focus.rs                    # FocusManager, FocusState, Getting/LosingFocus, FocusRect visuals
│   ├── popup.rs / popup_root.rs    # Popup, PopupRoot, light dismiss
│   ├── flyout.rs / flyout_base.rs / menu_flyout.rs / tooltip.rs / tooltip_service.rs
│   └── text_input.rs               # D-06 internal text-input client seam
├── uno-host/src/
│   ├── lib.rs                      # existing Dispatcher/HostCallbacks
│   ├── services.rs                 # HostServices vtable (append-only, ABI-05)
│   └── input_event.rs              # platform-neutral InputEvent wire type
├── uno-capi/src/
│   └── host_contract.rs            # core_next_wake, core_post, window_input, window_frame, host services
├── uno-host-win32/src/
│   ├── wndproc_hook.rs             # SetWindowLongPtrW subclass, WM_POINTER*/WM_IME_* dispatch
│   ├── pointer_map.rs              # Win32 pointer → InputEvent, coordinate scaling
│   ├── ime.rs                      # IMM32 composition + candidate window
│   └── key_map.rs                  # winit KeyCode/Key → VirtualKey + character
├── uno-host-headless/src/
│   └── input.rs                    # Finger / Mouse / Pen / Keyboard helpers over window_input
tools/oracles/gesture-oracle/       # C# oracle (D-13)
tests/oracle/gesture/*.json         # committed per-tick traces
```

Crate dependency direction: `uno-input` (→ `uno-types`, `uno-gfx`, `uno-dispatch`) is depended on by `uno-element`; `uno-element` stays the owner of `UIElement`/`FrameworkElement`/popup classes; `uno-host` stays platform-free; `uno-capi` depends on `uno-element`/`uno-host`/`uno-dispatch`; hosts depend on `uno-host`, `uno-element`, `uno-capi` (or the Rust API directly, as they do today).

### Pattern 1: Hit testing (TREE-07) — `uno-element/src/hit_test.rs`

**What:** A reverse-z-order walk of the visual tree from the popup root first (if any popup is open) then the content root, transforming the point into each element's local space, rejecting hidden/invisible/non-hit-test-visible elements and points outside clip, and asking shape elements to test their geometry.

**Rules verified from upstream:**
- WinUI `CUIElement::IsEnabledAndVisibleForHitTest` (`uielement.cpp:2226-2230`): `IsHitTestVisible(canHitInvisibleElements) && (canHitDisabledElements || IsEnabled())` — for pointer input the default is `canHitDisabledElements = false`, so disabled elements do not hit-test. Uno mirrors this with `HitTestability` (`UIElement.Pointers.Managed.cs:91-119`): `Collapsed` when `!IsHitTestVisible || Visibility != Visible || !IsEnabledOverride()`, propagated to children.
- Shape (`shape.cpp:1447-1513`): **fill only when `m_pFill != nullptr`** (`HitTestFill`), then **stroke when `m_Stretch`-transformed pen hits** (`HitTestStroke`) if `!hitShape && stroke`; a shape with no Fill is only hit on its stroke. `InvisibleHitTestMode` treats null fill as solid (not used for pointer input).
- Clips: element `UIElement.Clip` (a `Geometry` → `CompositionGeometricClip`), the layout clip when `UIElement::needs_clip` is true, and `CornerRadius` clips on `Border` (WinUI `GetHitTestBounds` / `HitTestLocalInternal`). Transforms come from `UIElement::transform_to_visual(element, Some(root))` (already implemented in Phase 3, includes layout offset, render transform + origin, FlowDirection mirroring, layout transforms).
- Z-order: `ContainerVisual::children_in_render_order` and the element tree's child order; last child is on top.

**Existing primitives to reuse (verified):**
- `UIElement::transform_to_visual(&Strong<DependencyObject>, Option<&Strong<DependencyObject>>) -> Matrix` — `crates/uno-element/src/ui_element.rs:649`.
- `Geometry::fill_contains(&self, point: PointF) -> bool` — `crates/uno-gfx/src/geometry.rs` trait; Skia impl `sk_path_contains` (`crates/uno-gfx-skia/src/skia_geometry_factory.rs:99-107`). `PathData` itself has no `fill_contains`; either build a `Geometry` via the drawing factory or add a pure `PathData::fill_contains` (even-odd/non-zero) in `uno-gfx` (recommended — no Skia dependency for headless unit tests).
- `Geometry::get_stroke_fill_geometry(&StrokeStyle)` for stroke hit-testing, and `Geometry::path`/`filled_path`/`bounds` in `crates/uno-element/src/geometry.rs:106-129`.
- `CompositionClip` (`InsetClip`, `RectangleClip`, `CompositionGeometricClip`) in `crates/uno-composition/src/composition_clip.rs`.
- `UIElement::layout_offset`, `render_size`, `layout_slot`, `needs_clip` (`ui_element.rs:559-583`).

**Element hook:** add a `hit_test_local` slot to `ClassVTable` (WinUI `HitTestLocalInternal`) so `Shape` (and later `Border`, `TextBlock`, `Image`) can override local hit testing without a type switch. Adding a slot to `ClassVTable` is safe: every literal uses `..ClassVTable::EMPTY` (`crates/uno-props/src/class_vtable.rs:63-135`).

### Pattern 2: Pointer pipeline (TREE-04) — `uno-element/src/pointer_input.rs`

**What:** `InputManager` owns per-window pointer state: `HashMap<PointerId, PointerState { device_type, entered_element, capture_element, pressed, last_position }>`. Every `window_input` pointer event runs: hit test → enter/exit update → capture-aware target selection → routed event raise → gesture recogniser feed.

**Verified routing facts:**
- Pointer capture semantics (Uno `UIElement.Pointers.cs:1557-1566` comment): when a pointer is captured, events bubble from the capturing element, `OriginalSource` stays the inner element; capture is exclusive, first come first served. `CapturePointer`/`ReleasePointerCapture`/`IsCaptured` are explicit `UIElement` APIs (WinUI surface).
- Pressed state is per pointer, not per button (`UIElement.Pointers.cs:1518-1521`): left-down + right-down + right-up + left-up yields one `PointerPressed` and one `PointerReleased`.
- Enter/exit: WinUI `InputServices.cpp:483-708` (`ProcessPointerExitedEventByPointerEnteredElementStateChange`) raises `PointerExited` on the old entered element and `PointerEntered` on the new one when the hit element changes, walking ancestors for the common parent; it also handles the tree-change cases (element collapsed/removed while entered → exit async). The initial port can implement the hit-change path and record the tree-change path as a follow-up if it is not exercised by ported tests.
- Wheel: `PointerWheelChanged` with `MouseWheelDelta`; horizontal wheel is `WM_POINTERHWHEEL` or Shift+wheel (Uno treats Shift+vertical as horizontal by convention; see `Win32WindowWrapper.Pointers.cs:234-238`).
- Cursor: hit test returns the element; resolve the cursor from the element chain (WinUI `UIElement.ProtectedCursor` / `CoreCursor`; Uno's `SetCursor` maps `CoreCursorType` to `IDC_*` — `Win32WindowWrapper.Pointers.cs:46-72`), send `HostServices.set_cursor(cursor_kind)`; host calls `SetCursor`/`LoadCursor`.

**Routed event order (WinUI `InputServices.cpp`, Uno `UIElement.Pointers.cs`):** for a press: `PointerEntered` (if newly entered) → `PointerPressed` (bubbling from hit/captured element) → gesture recognition (`Holding` timer starts, `ManipulationStarting`/`Started` when thresholds crossed) → on release `PointerReleased` → `Tapped`/`RightTapped`/`DoubleTapped` after the release (Uno `RaiseTappedAfterPointerReleased`, `UIElement.Pointers.cs:403-457`) → `PointerExited` when the pointer leaves. `Handled` stops bubbling to ordinary handlers but not `AddHandler(..., handledEventsToo: true)` (already implemented in `event_manager::raise_routed_event`).

**Event IDs already exist** in `crates/uno-meta/src/generated.rs` (`EVENT_UIELEMENT_POINTERPRESSED = 177`, `EVENT_UIELEMENT_POINTERMOVED = 176`, `EVENT_UIELEMENT_TAPPED = 179`, `EVENT_UIELEMENT_KEYDOWN = 173`, `EVENT_UIELEMENT_GETTINGFOCUS = 4317`, `EVENT_UIELEMENT_MANIPULATIONDELTA = 4324`, …) — no new IDs needed for these events.

### Pattern 3: Host input contract (ABI-05) — `uno-host`, `uno-capi`, both hosts

**What exists (verified this session):**
- `uno-host/src/lib.rs:18-24` — `#[repr(C)] pub struct HostCallbacks { pub ctx: *mut c_void, pub wake: extern "C" fn(*mut c_void), pub request_frame: extern "C" fn(*mut c_void) }`; `Dispatcher::pump(now_ns) -> PumpResult { needs_frame, next_wake_ns }`, `next_wake() -> Option<u64>`, `poster()`/`Poster::post`, `add_timer`/`remove_timer`. The core never blocks/threads/reads a clock.
- `uno-capi/src/exports.rs:363` — `uno_init(wake, request_frame, ctx) -> i32`; `exports.rs:391` — `uno_pump(now_ns, out_next_wake_ns) -> i32` (writes `u64::MAX` when nothing scheduled). There are **no** `window_input`, `window_frame`, `core_next_wake`, `core_post` exports and **no** `HostServices` vtable yet.
- `uno-host-win32/src/host.rs` uses winit 0.30.13 and `ElementHost` with a `FrameCallback`; `uno-host-headless/src/headless_host.rs` has `HeadlessHost::new/set_content/run_until_idle/pixels/write_png`.
- Phase 4 D-02 said "through `HostServices`", but its actual plan (04-05) implemented `install_system_settings(Arc<dyn SystemSettingsProvider>)` thread-locally in `uno-styling`, leaving `HostServices` untouched. **So Phase 5 is free to introduce the `HostServices` vtable without a merge conflict** — but keep it additive and documented so Phase 4 can later move the provider into it if desired.

**Recommended shape (Claude's discretion):**
- Add to `uno-host`: `#[repr(C)] HostServices` with `ctx` + function pointers for the entries this phase needs: `request_wake`, `request_frame(win)`, `set_cursor(kind)`, `set_ime_state(enabled, caret_rect*, input_scope)`, `get_hover_time_ms()` (WinUI `SPI_GETMOUSEHOVERTIME`, default 400 ms), and a reserved tail / `size` field for append-only growth. Callbacks are `extern "C"` fn pointers + context (binary-size rule); no structs by value on the wire.
- Add `InputEvent` as a `#[repr(C)]` tagged struct passed by pointer, or per-kind `extern "C"` functions, obeying the existing "scalars, pointers and f64 only" rule (no struct-by-value; cbindgen exports functions and constants only — `crates/uno-capi/cbindgen.toml` sets `item_types = ["functions", "constants"]`). A tagged struct passed by pointer with a `kind: u32`, scalar fields and pointer/length pairs for text is the cleanest fit.
- Add exports `uno_window_input(window: u64, event: *const InputEvent) -> i32`, `uno_window_frame(window: u64, now_ns: u64, target: *mut FrameTargetOut) -> i32` (or keep the Rust `ElementHost::frame` path and expose a minimal `uno_window_frame` returning `needs_frame`), `uno_next_wake() -> u64` (0 = work ready, `u64::MAX` = idle), and `uno_post(f: Option<extern "C" fn(*mut c_void)>, ctx: *mut c_void) -> i32` (any thread; enqueue + `wake`). Keep `uno_init`/`uno_pump` signatures unchanged; add `uno_host_services_install(abi_version, *const HostServices) -> i32` or a new `uno_init_v2` — decide at plan time; append-only is mandatory because Phase 4 runs in parallel.
- Every export stays inside `guard(...)` (catch panics → `UNO_ERR_PANIC`), validates pointers/lengths/enum ranges/finite `f64`, and requires the UI thread except `uno_post` and the read-only queries (matches existing `require_ui_thread`).
- Hosts call the same Rust entry points: `uno-host-win32`'s WndProc hook produces `InputEvent` and calls `window_input`; its `RedrawRequested` calls `window_frame` (via `ElementHost::frame` + render thread); `uno-host-headless`'s `Finger`/`Mouse`/`Pen`/`Keyboard` helpers push `InputEvent` into the same `window_input` function.
- D-02 helper names mirror Uno's `InputInjectorExtensions`: `Finger(id = 42)`, `Mouse()`, `Pen(id = 1)` with `down/move/up` style methods (`GetFinger`, `GetMouse`, `GetPen` in Uno). Keep it in `uno-host-headless` test support (or a public `uno_host_headless::input` module).

**Win32 hook mechanics (D-01):** subclass the `HWND` winit creates with `SetWindowLongPtrW(hwnd, GWLP_WNDPROC, my_proc)` and forward unhandled messages through `CallWindowProcW(prev_proc, ...)`; call `EnableMouseInPointer(TRUE)` once. Map `WM_POINTERDOWN/UP/UPDATE/ENTER/LEAVE/WHEEL/HWHEEL/CAPTURECHANGED` and the `WM_NCPOINTER*`/`WM_NC*` cases as Uno does (`Win32WindowWrapper.Pointers.cs:258-289`); read `GetPointerInfo`, `GetPointerType`, `GetPointerTouchInfo`/`GetPointerPenInfo` (pressure, tilt, contact rect, eraser/barrel), `GetPointerDeviceRects` + himetric conversion for touch/pen (`Win32PointerCoordinateMath.cs`, 58 lines), and scale by `XamlRoot.RasterizationScale`. `GetMessageTime()` → microseconds timestamp. `WM_POINTERCAPTURECHANGED` → `PointerCaptureLost`. For capture, call `SetCapture(hwnd)`/`ReleaseCapture()` when the core's capture state changes (the host tracks the request, not the policy).

**winit keyboard mapping (Claude's discretion):** map `winit::keyboard::PhysicalKey::Code(KeyCode)` to `Windows.System.VirtualKey` (a static match table, no per-type registration) and `KeyEvent.text`/`logical_key` to `CharacterReceived`, suppressing characters while an IME composition is active (Uno `Win32WindowWrapper.Keyboard.cs:37-43` discards `WM_CHAR` during composition and for Tab/control chars). Winit keeps window/resize/pump per D-01; record any winit-vs-WM_CHAR difference (Alt+numpad, dead keys) as a deviation if a ported test hits it.

### Pattern 4: Gesture recogniser (TREE-05) — `uno-input/src/gesture.rs`

**What:** a 1:1 port of Uno's `GestureRecognizer.cs` (363), `GestureRecognizer.Gesture.cs` (464) and `GestureRecognizer.Manipulation.cs` (1,035) plus the inertia processor. `Microsoft.UI.Input.GestureSettings` flags drive which recognisers are active; `ManipulationMode` on `UIElement` selects the system/manipulation set (`ManipulationModes.System` default).

**Constants verified in Uno (must be carried over exactly, D-12):**
- Tap slop: `TapMaxXDelta = 10`, `TapMaxYDelta = 10` px (`GestureRecognizer.cs:26-27`).
- Multi-tap delay: `MultiTapMaxDelayMicroseconds = 500000` (500 ms) (`:29`).
- Hold delay: `HoldMinDelayMicroseconds = 800000` (800 ms) (`:31`); `HoldMinPressure = .75f` (`:32`).
- Drag-with-touch delay: `DragWithTouchMinDelayMicroseconds = 300000` (300 ms) (`:34`).
- Manipulation thresholds (`GestureRecognizer.Manipulation.cs:34-49`):
  - `StartTouch`/`StartPen` `{ TranslateX=10, TranslateY=10, Rotate=5, Expansion=10 }`; `StartMouse` `{4,4,1,4}`.
  - `DeltaTouch`/`DeltaPen` `{2,2,.1,1}`; `DeltaMouse` `{1,1,.1,1}`.
  - `InertiaTouch/Pen/Mouse` `{15/1000,15/1000,5/1000,15/1000}`.
  - `VelocitiesTouch/Pen` `{3,3,.1,1}`; `VelocitiesMouse` `{1,1,.1,1}`.
- Velocity sample window: `_maxLength = 10`, `_maxDurationMicroSec = 100_000` (100 ms) (`Manipulation.cs:844-847`).

**Recogniser shape:** `ProcessDownEvent(pointer, position, properties)`, `ProcessMoveEvents`, `ProcessUpEvent`, `ProcessMouseWheelEvent`, `CompleteGesture`, plus `CanBeDoubleTap(point)`. Gestures are per-pointer; `Tapped`, `DoubleTapped`, `RightTapped`, `Holding` are raised as callbacks/event records from the engine, then `uno-element` raises the routed XAML events. `Holding` state (`HoldingState.Started` after 800 ms, `Completed`/`Canceled`) is driven by a `DispatcherTimer` on the pump clock, never a thread.

**Tests / oracle (D-13):** port Uno's `Given_GestureRecognizer.cs` (72 `[TestMethod]`s, verified count from the file: 71 + helper; list includes Tapped/DoubleTapped/RightTapped duration and delta, Manipulation begin/delta/end/translate/rotate/scale/mixed, inertia translate/rotate, drag). Add `tools/oracles/gesture-oracle` (C# console using Uno's `GestureRecognizer` via `X:\src\uno`) that replays scripted flicks/pinches/rotations on a deterministic clock and writes `tests/oracle/gesture/<script>.json` with per-tick delta/cumulative/velocity. The Rust test replays the same script on the fake clock and compares within a tolerance recorded in the oracle README (recommend `1e-6` relative for f64 math; pick after the first run).

### Pattern 5: Manipulation and inertia (TREE-05) — `uno-input/src/manipulation.rs`

**What:** the `Manipulation` state machine from `GestureRecognizer.Manipulation.cs` (start/delta/end, translate/rotate/expand, multi-pointer, rails, `ManipulationStarting/Started/Delta/Completed/InertiaStarting`), plus `InertiaProcessor` (`GestureRecognizer.Manipulation.InertiaProcessor.cs`, 370 lines).

**Inertia constants verified:** `DefaultDesiredDisplacementDeceleration = .001`, `DefaultDesiredRotationDeceleration = .0001`, `DefaultDesiredExpansionDeceleration = .001`, `DefaultFramePerSeconds = 30d` (`InertiaProcessor.cs:65-67, 316`). The inertia processor ticks through a `DispatcherTimer` at 30 Hz (`Interval = 1/30 s`), computing exponential decay from initial velocities; `ManipulationInertiaStarting` lets a handler adjust `InertiaTranslationBehavior`/`RotationBehavior`/`ExpansionBehavior` (`DesiredDeceleration`, `DesiredDisplacement`, `InitialVelocity`) — port those three behavior types' fields as part of the engine.

**Tick source (Claude's discretion, D-18):** `uno-dispatch`'s `DispatcherTimer` on the pump fake clock. Headless tests advance the clock in `HeadlessHost::run_until_idle` steps (`FRAME_STEP_NS = 16_666_667`, 60 Hz — note 30 Hz inertia ticks align every 2 frames); a test may also drive the dispatcher directly with exact timestamps. The core must not call `Instant::now` (`core-purity` gate).

**WinUI routing (D-12 second half):** `ManipulationStarting` bubbles from the element with `ManipulationMode != None`; `ManipulationDelta`/`Completed` route to that element and bubble; `Handled` stops bubbling but not handledEventsToo. Follow WinUI `InputServices.cpp` raise order; log any Uno routing difference in `tracking/deviations`.

### Pattern 6: Keyboard, KeyboardAccelerator, access keys (TREE-06) — `uno-element/src/keyboard.rs`

**What:**
- **Key routing:** a `KeyDown`/`KeyUp` `window_input` event goes to the focused element (or the root when nothing is focused) and raises the routed `KeyDown`/`KeyUp` events, bubbling to the root. `PreviewKeyDown`/`PreviewKeyUp` are the tunneling previews (WinUI raises them root→focused before the bubble); port the WinUI order from `core/input/InputServices.cpp` / `UIElement.Keyboard.cs`. `CharacterReceived` goes to the focused element after the key event when a character was produced. `KeyRoutedEventArgs` carries `Key` (`VirtualKey`), `OriginalKey`, `KeyStatus` (`CorePhysicalKeyStatus`), `Ctrl`/`Shift`, `Handled`, `DeviceId` — all in the model.
- **KeyboardAccelerators:** `UIElement.KeyboardAccelerators` is a `KeyboardAcceleratorCollection` (needs `add_type`); each `KeyboardAccelerator` has `Key`, `Modifiers`, `IsEnabled`, `ScopeOwner` and `Invoked`. Matching walks from the focused element up the tree (and `ScopeOwner` scopes), calls `ProcessKeyboardAccelerators` routed event and `OnKeyboardAcceleratorInvoked`, then `KeyboardAccelerator.Invoked`; an accelerator marked handled stops the key from raising `KeyDown` on the focused element. Port WinUI `CKeyboardAccelerator.cpp` / `KeyboardAccelerator_Partial.cpp`; the matcher itself is pure and lives in `uno-input/src/accelerators.rs`.
- **Access keys:** `UIElement.AccessKey` (string), `IsAccessKeyScope`, `AccessKeyScopeOwner`, `ExitDisplayModeOnAccessKeyInvoked`, `AccessKeyManager` static (`EnterDisplayModeForAccessKey`/`ExitDisplayModeForAccessKey` + `AccessKeyDisplayRequested/Dismissed/Invoked` events). Holding Alt enters display mode; pressing the key invokes the matching element's `AccessKeyInvoked`. Port WinUI `components/AccessKeys` / `AccessKeyManager_partial.cpp` and Uno's `AccessKeyManager` tests.
- **`VirtualKey` mapping:** static `KeyCode → VirtualKey` table in `uno-host-win32/src/key_map.rs` (winit `KeyCode` has no `VirtualKey`). Modifiers from winit `ModifiersState` or `GetAsyncKeyState`; test with a table-driven unit test.

### Pattern 7: FocusManager, navigation and focus visuals (TREE-06) — `uno-element/src/focus.rs`

**What:**
- **Focus state:** `FocusManager` (static in WinUI: `GetFocusedElement()`, `TryFocusAsync`, `TryMoveFocus`, `FindNextElement`, `FindFirstFocusableElement`, `FindLastFocusableElement`, plus `GettingFocus`/`GotFocus`/`LosingFocus`/`LostFocus` events — 13 methods and 4 events verified in the model). `UIElement.FocusState` (`Unfocused`/`Pointer`/`Programmatic`/`Keyboard`), `IsTabStop`, `TabIndex`, `TabFocusNavigation`, `XYFocusKeyboardNavigation`, `XYFocus{Up,Down,Left,Right}` and their `*NavigationStrategy` properties, `AllowFocusOnInteraction`, `AllowFocusWhenDisabled` — all already in the model (verified).
- **Focus transfer sequence (WinUI `focusmgr.cpp`, 3,490 lines):** `GettingFocus` (routed, cancellable/redirectable via `TryCancel`/`TrySetNewFocusedElement`) → `LosingFocus` → move focus → `GotFocus`/`LostFocus` → `FocusState` set from the input device (pointer press → `Pointer`, key/Tab → `Keyboard`, programmatic → `Programmatic`). `GettingFocus`/`LosingFocus` args already in the model with `Direction`, `InputDevice`, `CorrelationId`, `NewFocusedElement`/`OldFocusedElement`.
- **Tab navigation:** visual-tree order (with `TabIndex` within a container, `TabFocusNavigation` cycle/local, `IsTabStop`), following WinUI `FocusSelection`/`FocusMovement` in `components/focus`. Port `components/focus/{FocusSelection,FocusMovement,FocusProperties}`.
- **XY navigation:** port `components/focus/XYFocus/{XYFocus,XYFocusAlgorithms,ProximityStrategy,TreeWalker,Bubbling,AlgorithmHelper}` and `XYFocusKeyboardNavigationMode` (`Auto`/`Enabled`/`Disabled`) / `XYFocusNavigationStrategy` (`Auto`/`Projection`/`NavigationDirectionDistance`/`RectilinearDistance`). The algorithm (`AlgorithmHelper.cpp`) is pure geometry over focusable-element rects and is the right candidate for `uno-input/src/focus_nav.rs`; the tree walk stays in `uno-element`.
- **Focus visuals without the Fluent theme (D-11):** follow WinUI's `components/FocusRect` fallback values. `CFocusRectManager::GetDefaultFocusOptions` (`FocusRectManager.cpp:391-412`) builds a **black outer brush `0xFF000000`** and a **white inner brush `0xFFFFFFFF`**, `firstThickness = 1.0`, `secondThickness = 1.0` (the legacy dotted-line/high-visibility focus rectangle); `FrameworkElement` focus-visual DPs default to `FocusVisualSecondaryThickness = 1`, `FocusVisualPrimaryThickness = 2`, `FocusVisualMargin = 0` (verified in `api/model/uno-api.json` and Uno `FrameworkElement.cs:504-522`). Use the FocusRect fallback (black/white 1 px) for the Phase 5 focus visual, drawn as a visual overlay on the popup root / top layer (no theme, no `ControlTemplate`), and render the element's own `FocusVisual*` DPs when set. Log the choice in the plan/SUMMARY since D-11 leaves it to research.
- **Accessibility:** do not add `AutomationPeer` hooks yet (Phase 7); `FocusManager` tests from Uno `Given_FocusManager.cs`, `Given_FocusManagerDirection_UITest.cs`, `Given_XYFocusTreeWalker.cs`, `Given_XYFocusBubbling.cs`, `Given_FrameworkElement_FocusVisuals.cs` are the upstream work queue.

### Pattern 8: Popup layer (TREE-08) — `uno-element/src/popup*.rs`

**What:**
- **Popup root:** one `PopupRoot` visual per `ContentRoot`, above content in the visual tree and hit-tested first (ARCHITECTURE §3). A `Popup` (`FrameworkElement` subclass, already in the model with `Child`, `IsOpen`, `IsLightDismissEnabled`, `PlacementTarget`, `HorizontalOffset`/`VerticalOffset`, `ShouldConstrainToRootBounds`, `IsConstrainedToRootBounds`, `LightDismissOverlayMode`, `ActualPlacement`/`DesiredPlacement`, `Opened`/`Closed`/`ActualPlacementChanged`) adds its `Child` to the popup root when open and removes it on close. In-window only (D-10): `ShouldConstrainToRootBounds=false` accepted with no effect; `IsConstrainedToRootBounds` always true; log deviation.
- **Light dismiss:** port WinUI `popup.cpp` (`CPopupRoot` pointer-pressed handler at `popup.cpp:5191`, `m_fIsLightDismiss`, `IsLightDismissEnabled`, overlay layer); an outside press on the popup root dismisses open light-dismiss popups top-down, before the press reaches content. `LightDismissOverlayMode` (`Auto`/`On`/`Off`) controls the overlay visual; without the Fluent theme the overlay brush can be transparent (Uno falls back to `SolidColorBrushHelper.Transparent` when no resource is resolved — `Popup.cs:361-363`).
- **FlyoutBase/Flyout/MenuFlyout placement:** port Uno's `FlyoutBase.Placement.mux.cs` (240 lines) and `PopupPanel.Placement.cs` (423 lines) and WinUI `FlyoutBase.cpp`/`FlyoutBase_partial.cpp`: `ShowAt(placementTarget)` / `ShowAt(point)`, `Placement` (`Top/Bottom/Left/Right/Full` + `*EdgeAligned*`), available-space calculation against the window/root bounds, flipping to the side with more space when the preferred side cannot fit (min control size check), `Target`/`TargetProperty` attached properties, `Hide()`, `IsOpen`, `Closed` (with `FlyoutBaseClosingEventArgs`). `Flyout`/`MenuFlyout` open/close/placement members only; presenters built in code (D-09/D-11). `MenuFlyoutItem`/sub-items/separators/toggle/radio are tracked awaiting Phase 7-8.
- **ToolTipService/ToolTip:** `ToolTipService.ToolTip`, `Placement`, `PlacementTarget` attached properties (3 props in the model); `ToolTip` open/close/placement members (`Placement`, `PlacementTarget`, `PlacementRect`, `HorizontalOffset`, `VerticalOffset`, `IsOpen`, `TemplateSettings` tracked later). Show delay: WinUI reads `SPI_GETMOUSEHOVERTIME` (fallback 400 ms, `ToolTipService_Partial.h:18`) and scales ×2 mouse, ×2 keyboard, ×1 touch (`ToolTipService_Partial.cpp:1744-1783`); show duration and re-show timer follow `ToolTipService_Partial.cpp`. Uno's defaults are 1000 ms show delay / 5000 ms duration (`FeatureConfiguration.cs:423-425`). Because the core may not read OS parameters, supply hover time through `HostServices.get_hover_time_ms()` (headless uses 400 or 1000 — pick WinUI's 400 fallback and record it) and use the pump for the timers.

**Placement math** (anchor rect vs visible bounds, flip, clamp, offset) is pure and belongs in `uno-input/src/placement.rs` so the popup/Flyout/ToolTip tests can run without a tree.

### Pattern 9: Win32 IME (IMM32) and the text-input seam (TREE-09) — `uno-host-win32/src/ime.rs` + `uno-element/src/text_input.rs`

**What:**
- **Host side (IMM32, D-05):** in the same WndProc hook handle `WM_IME_STARTCOMPOSITION`, `WM_IME_COMPOSITION` (`lParam` flags `GCS_COMPSTR`, `GCS_RESULTSTR`, `GCS_COMPATTR`, `GCS_CURSORPOS`), `WM_IME_ENDCOMPOSITION`; call `ImmGetContext(hwnd)` → `ImmGetCompositionStringW` for the composition/result text, attribute array and cursor position → `ImmReleaseContext`. Follow Uno's `Win32ImeTextBoxExtension.cs` (403 lines) state machine: `_isComposing`, `_pendingResultText`, partial results (when `GCS_RESULTSTR` and `GCS_COMPSTR` both present), `GetResolvedLength` from `GCS_COMPATTR` (leading non-`ATTR_INPUT` chars), and `Win32ImeCaretManager.cs` (116 lines): `CreateCaret(hwnd, null, 1, 1)` + `SetCaretPos` + `ImmSetCompositionWindow(CFS_POINT)` + `ImmSetCandidateWindow(CFS_CANDIDATEPOS)` for candidate placement; `ImmNotifyIME(NI_COMPOSITIONSTR, CPS_COMPLETE, 0)` to end a session.
- **Core text-input client seam (D-06):** `uno-element/src/text_input.rs` defines an internal `TextInputClient` trait/callback table that a focused element implements: host→core `composition_started`, `composition_updated { text, clauses, caret }`, `composition_committed { text }`, `composition_canceled`, `character_received(ch)`; core→host `set_ime_enabled(bool)`, `set_caret_rect(rect)`, `set_input_scope(scope)` through `HostServices`. The platform-neutral `InputEvent` carries `ImeStart`, `ImeUpdate { text_utf8, clause_attrs, caret }`, `ImeCommit { text }`, `ImeCancel`, `CharacterReceived`. Prove it with a small test edit element rendering through `TextBlock` with an underlined composition run (no public API, not `TextBox`).
- **Korean/Japanese/Chinese sequences (D-07):** recorded `WM_IME_*` message sequences as unit-test fixtures (no live IME): Japanese preedit → convert → commit; Korean Hangul where `WM_IME_COMPOSITION` (with result) arrives **after** `WM_IME_ENDCOMPOSITION`; Chinese candidate/commit. Unit-test the pure hook handler with recorded `(msg, wParam, lParam, composition-buffer)` sequences rather than a real HIMC.

### Anti-Patterns to Avoid

- **Holding a borrow while raising a pointer/focus/gesture event:** every handler may capture/release, remove elements, open/close popups. Snapshot state, drop the borrow, then call (ADR 0003).
- **Putting Win32 message numbers or `POINTER_INFO` in `InputEvent`:** D-04 requires a platform-neutral contract. Map to `PointerDeviceType`, pressure, tilt, contact rect, etc.
- **Using `Instant::now` / timers / threads in `uno-input` or `uno-element`:** `core-purity` gate fails CI; all time comes from the pump.
- **Calling `GestureRecognizer` from WinUI semantics instead of Uno's (D-12):** recognition thresholds/curves are Uno's; only routing is WinUI's.
- **Adding per-control input code to the core in Phase 5:** only the sample edit element and the framework layer; controls come in Phases 7-8.
- **Relying on Phase 4 styles/templates for focus visuals or popups (D-11):** code-built presenters, WinUI `FocusRect` fallback values.
- **A second Skia or a new dependency:** not needed.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Gesture recognition thresholds/curves | A new recogniser | 1:1 port of Uno's `GestureRecognizer*.cs` (`uno-input`) | D-12; 72 ported tests + oracle pin it |
| Inertia decay | A new physics model | Uno's `InertiaProcessor` constants (.001/.0001/.001, 30 Hz) | D-12/D-13; oracle traces |
| Focus visuals | A new rectangle drawer | WinUI `FocusRect` fallback (`0xFF000000`/`0xFFFFFFFF`, 1 px) + `FrameworkElement.FocusVisual*` DPs | D-11; WinUI fallback values |
| Flyout edge flipping | Ad-hoc clamping | Uno `FlyoutBase.Placement.mux.cs` / `PopupPanel.Placement.cs` rules | Ported tests pin placement |
| Hit-test path containment | A rasterizing hit test | `uno-gfx` `Geometry::fill_contains` / pure `PathData` containment | Matches Skia/WinUI fill rules (even-odd/non-zero) |
| Pointer coordinate scaling | Ad-hoc DPI math | Uno `Win32PointerCoordinateMath` (himetric touch/pen, client px, `RasterizationScale`) | WinUI/Uno behaviour on high-DPI + precision touch |
| Timers for Holding/tooltip/inertia | `std::thread::sleep`/wall clock | `uno-dispatch::DispatcherTimer` on the pump | D-18; `core-purity`; deterministic headless tests |
| Win32 pointer/key/IME FFI | Hand-written `extern "system"` declarations | `windows-sys` 0.101 features | Already pinned; avoids hand-declared ABI |
| Pointer event IDs / event plumbing | New event registry | Existing `EVENT_*` constants + `event_manager::raise_routed_event` | Phase 2 already generates and routes them |
| C# gesture reference traces | Hand-computed expected numbers | `tools/oracles/gesture-oracle` on Uno's recogniser | D-13 |

## Common Pitfalls

### Pitfall 1: API model says the types are there, but the members are the old XamlOM subset
**What goes wrong:** assuming `PointerRoutedEventArgs`/`FlyoutBase`/`FocusManager` need `add_type` because D-19's earlier search missed them, or assuming `PointerPoint` is present because `GetCurrentPoint` returns it.
**Why it happens:** D-19's search was stale; `Microsoft.UI.Input.*` is outside the XamlOM extraction scope (only `Microsoft.UI.Xaml*`/`Microsoft.UI.Dispatching` are extracted).
**How to avoid:** verified this session — the XAML-side types are present with full members; add only `Microsoft.UI.Input.PointerPoint`, `PointerPointProperties`, `PointerUpdateKind` and the referenced collections (`KeyboardAcceleratorCollection`, `PointerCollection`, `InputScopeNameCollection`) via `overrides.json` `add_type` patches (Uno's generated stubs in `src/Uno.WinRT/Generated/3.0.0.0/Microsoft.UI.Input/` are the citation). `Microsoft.UI.Input.PointerDeviceType`, `ManipulationDelta`, `ManipulationVelocities` and `HoldingState` are already present.
**Warning signs:** `api-gen check` drift; a `GetCurrentPoint` return type resolving to id 0.

### Pitfall 2: Hit test order and visibility mismatch
**What goes wrong:** a disabled element still captures the pointer, or an element with `IsHitTestVisible=false` blocks its children, or a `Shape` with `Fill=null` is hit in its interior.
**Why it happens:** WinUI's `IsEnabledAndVisibleForHitTest` and `CShape::HitTestLocalInternalImpl` have specific rules.
**How to avoid:** port the rules quoted in §Pattern 1; propagate `HitTestability.Collapsed` down the subtree; fill only when `Fill != null`, stroke when `Stroke != null`; popup root first.
**Warning signs:** ported `Given_Border.cs` / `Given_TextBlock.cs` input rows fail; a click passes through a Button.

### Pitfall 3: Borrow panic in a pointer/focus/gesture callback
**What goes wrong:** a handler calls `CapturePointer`, opens a popup, or removes the element while the input manager holds a `RefCell` borrow.
**Why it happens:** ADR 0003 re-entrancy — the same trap as property callbacks.
**How to avoid:** follow the existing `event_manager` pattern (copy handlers/state out, drop borrow, call). Add a re-entrancy test that removes the element inside `PointerPressed` and inside `GettingFocus`.
**Warning signs:** "already borrowed" panic under `Tapped` handler that closes a popup.

### Pitfall 4: Timers driven by wall clock
**What goes wrong:** Holding (800 ms), tooltip delay (400/1000 ms) and inertia (30 Hz) use `Instant::now` or a thread, so headless tests are flaky and `core-purity` fails.
**Why it happens:** the natural implementation on desktop is a wall-clock timer.
**How to avoid:** all timers go through `DispatcherTimer` on the pump; tests step the fake clock; the headless host's `run_until_idle` advances 16.67 ms per frame (30 Hz inertia ticks every 2 frames).
**Warning signs:** `cargo xtask core-purity` finding; a test that sleeps.

### Pitfall 5: Win32 pointer hook and winit fighting over the window
**What goes wrong:** subclassing the `HWND` without forwarding unhandled messages breaks winit's close/resize/keyboard; `EnableMouseInPointer` not called means mouse arrives as `WM_MOUSEMOVE` not `WM_POINTERUPDATE`; `SetCapture`/`ReleaseCapture` desync with the core's capture state.
**Why it happens:** winit owns the WndProc; the hook must be a transparent subclass.
**How to avoid:** store the previous WndProc with `SetWindowLongPtrW`, forward everything not handled via `CallWindowProcW`; call `EnableMouseInPointer(TRUE)` once after window creation; drive `SetCapture`/`ReleaseCapture` only from the core's capture request; never process winit's `CursorMoved`/`MouseInput`/`Touch` for pointers (D-01).
**Warning signs:** window stops closing; mouse events duplicate; capture lost events missing.

### Pitfall 6: IME composition order and text encoding
**What goes wrong:** Korean Hangul commits after `WM_IME_ENDCOMPOSITION`; `ImmGetCompositionStringW` returns UTF-16 bytes (length in bytes, not chars); partial results arrive with both `GCS_RESULTSTR` and `GCS_COMPSTR`; control chars from Ctrl+letter get inserted as text.
**Why it happens:** Win32 IMM32 semantics differ per IME and Uno's state machine already handles the ordering.
**How to avoid:** port Uno's `Win32ImeTextBoxExtension.cs` state machine exactly (pending result text, partial results, resolved length); convert UTF-16 with `String::from_utf16_lossy`; discard control chars except CR/LF on key-down and suppress characters while composing; test recorded Japanese/Korean/Chinese sequences.
**Warning signs:** missing commit on Hangul; garbage characters; composition text not underlined.

### Pitfall 7: `HostServices` / ABI changes colliding with Phase 4
**What goes wrong:** Phase 5 edits `HostCallbacks` or `uno_init` in a way that conflicts with Phase 4's parallel branch (Phase 4 D-02 touched `uno-host` conceptually and `uno-styling` in practice).
**Why it happens:** both phases are allowed to run in parallel and both touch `crates/uno-host` / `crates/uno-host-win32`.
**How to avoid:** keep additions append-only: new structs/functions/fields at the end, never reorder or change existing `HostCallbacks`/`uno_init`/`uno_pump` signatures; check the 04-05 plan (it added `uno-styling` to the hosts' manifests). Rebase before finalising.
**Warning signs:** merge conflict in `uno-host/src/lib.rs` or `host.rs`.

### Pitfall 8: Port-tracker partial files (D-09)
**What goes wrong:** `FlyoutBase`/`ToolTip`/`MenuFlyout` are only partially ported (behaviour now, control pass later), and `cargo xtask port-status --check` counts missing members/tests as violations.
**Why it happens:** D-09 deliberately splits the files.
**How to avoid:** settle the disposition within existing tracker rules before writing those files: mark unported members/tests `awaiting:phase7:<reason>` / `awaiting:phase8:<reason>` in the tracker inventory, and record a `tracking/deviations` entry if the member count needs a waiver. Do not stub with `todo!()`.
**Warning signs:** `port-status --check` listing `FlyoutBase` members as missing.

### Pitfall 9: Popups interacting with hit testing and focus order
**What goes wrong:** a press inside a popup hits content behind it; light dismiss fires on the popup's own content; Tab escapes a popup; focus stays on an element behind an open popup.
**Why it happens:** the popup root must be hit-tested first and treated as the focus scope root while open.
**How to avoid:** hit test the popup root before the content root (reverse order of open popups); light dismiss only on a press whose hit result is outside the popup's subtree; route focus within the open popup's tree; close on Esc for light-dismiss popups (WinUI `popup.cpp:3492`).
**Warning signs:** clicking a button inside a Flyout closes it; Tab moves behind the popup.

### Pitfall 10: winit keyboard vs Win32 virtual keys
**What goes wrong:** `KeyDown` reports a `VirtualKey` that does not match the character; dead keys and Alt+numpad differ from Win32 `WM_CHAR`.
**Why it happens:** winit 0.30 exposes physical/logical keys, not `VirtualKey` (D-01 keeps winit for keyboard).
**How to avoid:** explicit `KeyCode → VirtualKey` table + unit tests; use `KeyEvent.text` for characters; suppress during composition; record any Win32-vs-winit deviation in `tracking/deviations`.
**Warning signs:** Shift+1 produces `1` not `!`; Enter not mapping to `VirtualKey::Enter`.

## Code Examples

### Existing routed-event raise (verified in Phase 2/3)
```rust
// crates/uno-element/src/event_manager.rs (re-exported by uno-element)
// Raises a bubbling routed event from `source`; honours Handled and handled_events_too.
use uno_element::{raise_routed_event, EventIndex, RoutedEventArgs};
use uno_meta::tables::EVENT_UIELEMENT_POINTERPRESSED;

let mut args = RoutedEventArgs::new();
args.set_original_source(Some(hit_element.clone()));
raise_routed_event(
    &hit_element,
    EventIndex(EVENT_UIELEMENT_POINTERPRESSED),
    &mut args,
);
```
*(Signature verified from `crates/uno-element/src/event_manager.rs` and `crates/uno-props/src/events.rs`; the exact argument order is in `event_manager.rs` — read it before writing the plan.)*

### Existing transform for hit testing (verified signature)
```rust
// crates/uno-element/src/ui_element.rs:649
pub fn transform_to_visual(
    element: &Strong<DependencyObject>,
    other: Option<&Strong<DependencyObject>>,
) -> Matrix;
```
Mapping a window point into element-local space is the inverse of `transform_to_visual(element, None)`; `Matrix` is `uno_types::Matrix { m11, m12, m21, m22, offset_x, offset_y }`.

### Existing geometry hit primitive (verified trait method)
```rust
// crates/uno-gfx/src/geometry.rs — Geometry trait
fn fill_contains(&self, point: PointF) -> bool;
// Skia backend: sk_path_contains(self.path.raw(), point.x, point.y)
```

### Existing pump contract (verified from `uno-host/src/lib.rs`)
```rust
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostCallbacks {
    pub ctx: *mut c_void,
    pub wake: extern "C" fn(*mut c_void),
    pub request_frame: extern "C" fn(*mut c_void),
}
// Dispatcher::pump(now_ns) -> PumpResult { needs_frame, next_wake_ns }
// Dispatcher::next_wake() -> Option<u64>  (Some(0) = work ready, None = idle)
```

### Existing C ABI exports (verified from `uno-capi/src/exports.rs`)
```rust
#[unsafe(no_mangle)]
pub extern "C" fn uno_init(
    wake: Option<extern "C" fn(*mut c_void)>,
    request_frame: Option<extern "C" fn(*mut c_void)>,
    ctx: *mut c_void,
) -> i32;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_pump(now_ns: u64, out_next_wake_ns: *mut u64) -> i32;
```

### Gesture constants to carry over (verified in Uno, D-12)
```text
TapMaxXDelta = 10, TapMaxYDelta = 10
MultiTapMaxDelayMicroseconds = 500000
HoldMinDelayMicroseconds = 800000
HoldMinPressure = .75f
DragWithTouchMinDelayMicroseconds = 300000
StartTouch/StartPen { TranslateX 10, TranslateY 10, Rotate 5, Expansion 10 }
StartMouse            { 4, 4, 1, 4 }
DeltaTouch/DeltaPen   { 2, 2, .1, 1 }; DeltaMouse { 1, 1, .1, 1 }
Inertia*              { 15/1000, 15/1000, 5/1000, 15/1000 }
VelocitiesTouch/Pen   { 3, 3, .1, 1 }; VelocitiesMouse { 1, 1, .1, 1 }
DefaultDesiredDisplacementDeceleration = .001
DefaultDesiredRotationDeceleration = .0001
DefaultDesiredExpansionDeceleration = .001
DefaultFramePerSeconds = 30
```

### FocusRect fallback values (verified in WinUI, D-11)
```text
GetDefaultFocusOptions: firstBrush = 0xFF000000 (black), secondBrush = 0xFFFFFFFF (white),
                        firstThickness = 1.0, secondThickness = 1.0
FrameworkElement defaults: FocusVisualSecondaryThickness = 1, FocusVisualPrimaryThickness = 2,
                           FocusVisualMargin = 0
```

### Windows-sys features to add (verified in `windows-sys-0.101.0`)
```toml
windows-sys = { workspace = true, features = [
    "Win32_Foundation",
    "Win32_UI_WindowsAndMessaging",
    "Win32_Graphics_Dwm",
    "Win32_Graphics_Gdi",
    "Win32_UI_Controls",
    "Win32_UI_Input_Pointer",
    "Win32_UI_Input_Ime",
    "Win32_UI_Input_KeyboardAndMouse",
] }
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| WinUI pointer/gesture via DirectManipulation/InteractionContext (closed Windows) | Uno's managed `GestureRecognizer` + `InertiaProcessor` | D-12 (standing) | Portable, testable, oracle-backed; WinUI routing still followed |
| WinUI IME via TSF text store | IMM32 for Phase 5; TSF moves to v2 | D-05/D-08 | `WM_IME_*` + `ImmGetCompositionStringW`; simpler, matches Uno's Win32 host |
| `winit` 0.30 `WindowEvent::Ime` (preedit + range only) | IMM32 hook with clause attributes/candidate window | D-05 | Real CJK composition; no new dependency |
| `winit` 0.30 pointer/touch (pen as Touch) | `WM_POINTER` stream (mouse/touch/pen, pressure/tilt/contact rect) | D-01 | One ordered stream with device metadata |
| Per-platform `HostServices` proposals in ARCHITECTURE | One `uno-host` contract crate with append-only `HostServices` vtable | ABI-05 | Both hosts and future platforms share the same contract |
| WinUI focus rects via Fluent `FocusVisual*` theme resources | WinUI `FocusRect` C++ fallback values (black/white 1 px) until Phase 4/8 | D-11 | Phase 5 is independent of styling/templating |

**Deprecated/outdated:**
- D-19's "not found in API model" list is stale — verified all those types exist with members in the checked-in model; only `Microsoft.UI.Input.PointerPoint` (+ properties/update kind) and three collections are missing.
- "TSF" wording in TREE-09 / plan 05-09: read as IMM32 (D-08); a v2 TSF requirement follows separately.
- `InputServices.cpp` is 15,112 lines; do not attempt a line-for-line port — port the routing order and entry points (pointer, gesture, focus, keyboard) as separate Rust files, citing WinUI file:line.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `windows-sys` 0.101 features listed cover every Win32 symbol needed for pointer/IME/capture/injection | Standard Stack | Missing feature causes compile error; add the feature (no new crate) — low risk |
| A2 | WinUI's hit-test rule "fill only when Fill != null, stroke when Stroke != null" applies to all shapes in the ported tests | Pattern 1 | Ported shape hit tests may expect interior hit with null fill; check `shape.cpp` + Uno tests during 05-01 |
| A3 | Phase 4 did not add a `HostServices` vtable (it used `install_system_settings`), so Phase 5 can introduce it additively | Pattern 3 / Pitfall 7 | If Phase 4 lands one concurrently, keep Phase 5's additions append-only and merge |
| A4 | CI's `windows-latest` runner can (or cannot) run `InjectSyntheticPointerInput` in its desktop session | Open Question 1 | If it cannot, the OS-injection test runs locally and the gap is stated (D-03) — not blocking |
| A5 | `HeadlessHost::run_until_idle` 16.67 ms frame step is sufficient to drive 30 Hz inertia ticks deterministically | Pattern 5 | If a ported test needs exact 30 Hz timing, drive the dispatcher directly with `pump(t_ns)` timestamps |
| A6 | Tooltip show delay should use WinUI's 400 ms fallback through `HostServices` rather than Uno's 1000 ms | Pattern 8 | Ported Uno ToolTip tests may expect 1000 ms; record the choice/deivation in the plan |
| A7 | `winit` 0.30 keyboard events plus a `KeyCode → VirtualKey` table are enough for the ported keyboard tests (no `WM_CHAR` path) | Pattern 3 / Pattern 6 | Alt+numpad/dead-key tests may fail; record a deviation and revisit hooking `WM_KEYDOWN` |
| A8 | `PointerPoint`/`PointerPointProperties`/`PointerUpdateKind` and the three collections are the complete missing-type set for the model | Summary / Pitfall 1 | Another missing referenced type surfaces at `api-gen` time; add via `add_type` with citation |
| A9 | Uno's `GestureRecognizer` can be driven from a small C# oracle without the full Uno UI thread | Pattern 4 | If it needs a dispatcher, reuse the `uno-capture` headless host pattern |

**If this table is empty:** not applicable — the above items need confirmation or will be confirmed during planning/implementation.

## Open Questions (RESOLVED)

1. **Can the CI Windows runner run `InjectSyntheticPointerInput`?**
   - What we know: `windows-sys` exposes `CreateSyntheticPointerDevice`/`InjectSyntheticPointerInput`; GitHub `windows-latest` runs the job in a session that may or may not have an interactive desktop; D-03 says test it, and if it cannot run, run locally and state the gap.
   - What's unclear: whether the injected events reach a window owned by a non-foreground process on the runner.
   - Recommendation: write the test so it skips with an explicit `#[ignore = "reason"]`/runtime skip when `GetDesktopWindow`/session check fails, attempt it in CI, and record the outcome; add the manual hardware UAT regardless.
   - **RESOLVED by plan 05-09 (Task 3, D-03):** `crates/uno-host-win32/tests/pointer_injection.rs` attempts touch and pen injection, prints `SKIPPED:` with the Win32 error and returns when device creation/injection fails for a non-interactive session or missing privilege, fails on any other error, and the SUMMARY records a skip as a gap (never a pass).

2. **Exact `HostServices` vtable layout and whether to extend `uno_init` or add a new install export.**
   - What we know: `uno_init(wake, request_frame, ctx)` and `uno_pump(now, out_next_wake)` exist; ABI-05 requires `core_init`/`core_pump`/`core_next_wake`/`core_post`/per-window input/frame/`HostServices`; only scalars/pointers/f64 cross; cbindgen emits functions+constants only.
   - What's unclear: whether to change `uno_init` (breaking) or add `uno_host_services_install(abi_version, size, ptr)` (append-only) and a `size` field for future growth.
   - Recommendation: append-only `uno_host_services_install` + `HostServices` struct with `abi_version`/`size`; keep `uno_init` unchanged; document the versioning rule.
   - **RESOLVED by plan 05-08 (Task 1):** keep `uno_init`/`uno_pump` signatures unchanged; add append-only `uno_host_services_install(*const UnoHostServices)` (null clears), `UnoHostServices` mirroring `uno_host::HostServices`, and a leading `size` field on the `#[repr(C)]` wire structs (`UnoInputEvent`, `UnoHostServices`); exports are `uno_next_wake`, `uno_post`, `uno_window_create/destroy/set_content/input/frame`.

3. **Focus visual style without the Fluent theme.**
   - What we know: D-11 forbids Phase 4 dependency; WinUI `FocusRect` fallback is black/white 1 px, while `FrameworkElement.FocusVisual*` DPs default 2 px primary / 1 px secondary; `FocusVisualKind` (DottedLine vs HighVisibility) is an `Application` setting not in Phase 5's model? (check: `FocusVisualKind` exists in the model as an enum, `Application` comes in Phase 6).
   - What's unclear: which visual (legacy dotted-line vs high-visibility) a test expects without a theme.
   - Recommendation: implement `GetDefaultFocusOptions` (black/white 1 px) as the fallback, honor `FrameworkElement.FocusVisual*` DPs when set, and record the default in the plan/SUMMARY; port `Given_FrameworkElement_FocusVisuals.cs` rows that do not need templates.
   - **RESOLVED by plan 05-15 (Task 3, D-11):** `crates/uno-element/src/focus_rect.rs` uses WinUI's `GetDefaultFocusOptions` fallback (outer `0xFF000000`, inner `0xFFFFFFFF`) with `FrameworkElement` defaults primary thickness 2, secondary thickness 1, margin 0, drawn as root-owned composition visuals (no template/theme); reveal focus is not ported.

4. **Tooltip delay source.**
   - What we know: WinUI reads `SPI_GETMOUSEHOVERTIME` (fallback 400 ms, ×2 mouse/keyboard, ×1 touch); Uno uses `FeatureConfiguration.ToolTip.ShowDelay = 1000` / `ShowDuration = 5000`.
   - What's unclear: which number the ported Uno ToolTip tests expect; D-16 says WinUI wins unless a deviation is recorded.
   - Recommendation: host-provided hover time via `HostServices` (Win32 reads `SystemParametersInfo`; headless installs a fixed value, default 400 ms), record the choice; adjust if a ported test asserts 1000 ms and log a deviation.
   - **RESOLVED by plan 05-21 (Task 1/3, A6):** the show delay is `uno_host::services::hover_time_ms()` (400 ms when the host supplies none), scaled ×2 for mouse/keyboard and ×1 for touch as `ToolTipService_Partial.cpp` does, on the dispatcher clock; Uno's fixed 1000 ms is not used and the difference is recorded in `tracking/deviations/05-21-tooltip-hover-time-source.md`.

5. **Where `Popup`/`PopupRoot` and the text-input seam live given `uno-element`'s `forbid(unsafe_code)` and module count.**
   - What we know: `uno-element` already hosts Border/TextBlock/panels; `uno-input` can hold pure engines.
   - Recommendation: `uno-input` for pure engines; `uno-element` for element classes and the pipeline; confirm at plan time that no `uno-element` visibility (`pub(crate)`) blocks the split.
   - **RESOLVED by plans 05-03, 05-14, 05-17, 05-18, 05-19, 05-20:** `uno-input` holds only the pure gesture/manipulation engines (05-03); tree-walking and element-facing code stays in `uno-element` — XY focus algorithms beside the walker (05-17), accelerator matching beside its caller (05-18), flyout placement math in `uno-element/src/flyout_base_placement.rs` (05-20), `popup.rs`/`popup_root.rs` (05-19) and the text-input seam `text_input.rs` (05-14). No visibility blocker was found.

6. **How `window_frame` interacts with the existing Win32 render thread and `ElementHost`.**
   - What we know: `ElementHost::frame(FrameInfo) -> FrameSnapshot`; `uno-host-win32` submits to a render thread; headless replays on the pumping thread.
   - What's unclear: whether `window_frame` should return a snapshot to the host or drive `ElementHost` internally (per-window handle) for the C ABI.
   - Recommendation: keep the Rust path (`ElementHost::frame`) as the host implementation and expose `uno_window_frame` as a thin wrapper that returns `needs_frame`/`next_wake` and commits through the existing snapshot path; the host owns the surface.
   - **RESOLVED by plan 05-08 (Task 1, scope boundary):** `uno_window_frame(window, now_ns, out_needs_frame)` ticks animations, runs layout and composition sync via `prepare_frame` and reports needs-frame; it draws nothing (no C render export is in ABI-05). The Rust hosts keep drawing through `composition_target::frame` with their drawing factory, and `ElementHost::input` (05-09) forwards input to `uno_element::window_input`.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust stable + clippy | all | ✓ | 1.100.1 (`rust-toolchain.toml`) | — |
| Cargo workspace + `xtask` gates | validation | ✓ | workspace | — |
| `windows-sys` crate (registry) | Win32 hook/IMM32/injection | ✓ | 0.101.0 (in `Cargo.lock`, source in cargo registry) | — |
| .NET SDK | gesture oracle (C#) | ✓ | 11.0.101 (`global.json`) | — |
| libSkiaSharp (`fetch-skia.ps1`) | headless/Win32 rendering tests | ✓ (fetched) | 4.159.0 | — |
| Win32 desktop session (dev box) | live host / OS-injection test | ✓ (Windows 11) | — | OS-injection test may skip on CI |
| Real touch/pen hardware | D-03 manual UAT | owner hardware (end of phase) | — | — |
| Japanese IME (Windows) | D-07 manual UAT | Windows built-in | — | — |
| Upstream clones | reference | ✓ | `X:\src\uno` @ `2644c82a6f`, `X:\src\microsoft-ui-xaml` @ `14364e6c` | — |
| Network search providers | external lookup | ✗ (all false in `config.json`) | — | Not needed; all sources are local/in-repo |

**Missing dependencies with no fallback:**
- None blocking. The only conditional item is the CI desktop session for the OS-injection test (D-03 already allows a local run + stated gap).

**Missing dependencies with fallback:**
- CI interactive desktop for `InjectSyntheticPointerInput` → run locally; manual hardware UAT.
- Real IME on CI → recorded `WM_IME_*` sequences; manual Japanese IME UAT.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `cargo test` (workspace), `cargo xtask` gates, C harness for `uno-capi` |
| Config file | `Cargo.toml` (workspace), `.github/workflows/ci.yml` |
| Quick run command | `cargo test -p uno-input -p uno-element --tests` (plus `cargo test -p uno-host-win32 --lib` for hook unit tests) |
| Full suite command | `cargo test --workspace --no-fail-fast`; then `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo run -p api-gen -- check`, `cargo xtask port-status --check --test-log target/test.log`, `cargo xtask capi-header-check`, `cargo xtask capi-harness` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| TREE-07 | Hit testing: IsHitTestVisible, Visibility, disabled, clip, transforms, shape geometry, z-order | unit/integration | `cargo test -p uno-element --test hit_test` | ❌ Wave 0 |
| TREE-04 | Pointer mouse/touch/pen, capture, enter/exit/move/pressed/released/wheel, cursor, Win32 order | integration (headless) + Win32 unit | `cargo test -p uno-element --test pointer`; `cargo test -p uno-host-headless --test input_pointer` | ❌ Wave 0 |
| TREE-04 | Live Win32 touch/pen via `InjectSyntheticPointerInput` | integration (Win32, skip if no desktop) + manual UAT | `cargo test -p uno-host-win32 --test pointer_injection` | ❌ Wave 0 |
| TREE-05 | Gesture recogniser: Tapped/DoubleTapped/RightTapped/Holding (ported 72 Uno tests) | unit | `cargo test -p uno-input gesture` | ❌ Wave 0 |
| TREE-05 | Manipulation + inertia (ported Uno tests + oracle replay) | unit + oracle | `cargo test -p uno-input manipulation`; `cargo test -p uno-input --test gesture_oracle` | ❌ Wave 0 |
| TREE-06 | Keyboard routing, KeyboardAccelerator, access keys | integration | `cargo test -p uno-element --test keyboard` | ❌ Wave 0 |
| TREE-06 | FocusManager, tab/XY navigation, FocusState, Getting/LosingFocus, focus visuals | integration | `cargo test -p uno-element --test focus` | ❌ Wave 0 |
| TREE-08 | Popup open/popup root, light dismiss, ToolTip, Flyout/MenuFlyout placement/flip | integration | `cargo test -p uno-element --test popup` | ❌ Wave 0 |
| TREE-09 | IME composition seam (headless synthetic events) + recorded WM_IME sequences (JP/KO/ZH) | integration + unit | `cargo test -p uno-element --test text_input`; `cargo test -p uno-host-win32 --lib ime` | ❌ Wave 0 |
| ABI-05 | `uno_init`/`uno_pump`/`uno_next_wake`/`uno_post`/`window_input`/`window_frame`/`HostServices`; core never blocks/threads | unit + C harness | `cargo test -p uno-capi --test host_contract`; `cargo xtask capi-harness` | ❌ Wave 0 |
| TOOL-02 | Tracker entries `awaiting:phase5:*` flipped/re-tagged (D-15, D-17); deviations logged (D-10, D-12) | gate | `cargo xtask port-status --check --test-log target/test.log` | ✅ existing |

### Sampling Rate
- **Per task commit:** `cargo test -p <crate> --tests` (plus `cargo clippy --workspace --all-targets -- -D warnings` for the touched crate)
- **Per wave merge:** `cargo test --workspace --no-fail-fast`
- **Phase gate:** Full suite + `stub-gate`, `core-purity`, `skia-gate`, `api-gen check`, `port-status --check`, `capi-header-check`, `capi-harness`, `image-diff`; then `/gsd-verify-work`

### Wave 0 Gaps
- [ ] `crates/uno-input/` crate + `Cargo.toml` (pure engines: gesture, manipulation, focus_nav, accelerators, placement)
- [ ] `crates/uno-element/tests/hit_test.rs`, `pointer.rs`, `keyboard.rs`, `focus.rs`, `popup.rs`, `text_input.rs`
- [ ] `crates/uno-host-headless/src/input.rs` + tests: `Finger`/`Mouse`/`Pen`/`Keyboard` helper over `window_input`
- [ ] `crates/uno-capi/tests/host_contract.rs` + C harness additions in `tests/c/capi_harness.c` (new exports)
- [ ] `crates/uno-host-win32/tests/pointer_injection.rs` (desktop-gated) + `ime` recorded-sequence fixtures in `crates/uno-host-win32/tests/fixtures/`
- [ ] `tools/oracles/gesture-oracle/` + `tests/oracle/gesture/*.json` + tolerance README
- [ ] API-model `add_type` patches in `api/sources/overrides.json` for `PointerPoint`, `PointerPointProperties`, `PointerUpdateKind`, `KeyboardAcceleratorCollection`, `PointerCollection`, `InputScopeNameCollection`; regenerate `api/model`, `bindings/c`, `crates/uno-meta/src/generated.rs`
- [ ] Tracker triage (D-15/D-17): `Given_TextBlock*.json`, `Given_Border.cs.json`, `Given_FlowDirection.cs.json`, `Given_Transform.cs.json`, `Given_FindName.cs.json` awaiting entries
- [ ] `tracking/deviations` entries for D-10 (in-window popups) and D-12 (Uno gesture/inertia source)

## Security Domain

> `security_enforcement: true`, `security_asvs_level: 1` in `.planning/config.json` — included.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|------------------|
| V2 Authentication | no | No authentication surface in Phase 5 |
| V3 Session Management | no | No sessions |
| V4 Access Control | no | Focus/hit-test are UI behaviour, not a security boundary |
| V5 Input Validation | **yes** | Every new `extern "C"` entry validates pointers, lengths, enum ranges, finite `f64`, handle validity and thread before use (existing `guard`/`require_ui_thread`/`read_utf8` patterns in `crates/uno-capi/src/exports.rs`); `window_input` validates event `kind`, pointer id, device type, button bits, and text buffer length; ignore out-of-range values rather than trusting them |
| V6 Cryptography | no | No cryptography |
| V7 Error Handling & Logging | **yes** | `guard` catches panics at every C entry → `UNO_ERR_PANIC`; no unwinding across FFI; `uno_last_error` message; malformed input returns a status, never crashes the UI thread |
| V8 Data Protection | no | No secrets/data at rest |
| V12 Files/Resources | no | No file I/O in core; IME text stays in memory |
| V13 API & Web Service | no | No network |

### Known Threat Patterns for this stack

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Malformed `window_input` event (bad enum, NaN/Inf coordinates, huge length) from a buggy/hostile host | Tampering | Validate at the `uno-capi` boundary; reject or clamp; never index arrays by unchecked enum |
| Out-of-bounds / dangling pointer in the Win32 hook or IMM32 buffer copy | Information Disclosure / Memory corruption | `unsafe` confined to `uno-host-win32`; `ImmGetCompositionStringW` length queried first, bounded allocation, `from_utf16_lossy`; no pointer escapes the call |
| Panic unwinding across the C ABI | Denial of Service | `guard(|| catch_unwind(...))` on every export; `panic = "abort"` in `dist` |
| Re-entrant pointer/focus handler causing a borrow panic | Denial of Service | ADR 0003 rule: drop borrows before callbacks; re-entrancy tests |
| Unbounded recursion in routed events / focus loops / gesture recursion | Denial of Service | Bounded routes (parent chain), cycle guards where tree walks exist (existing layout/tree patterns), no unbounded event queue |
| Stale/dangling callback context after element removal | Memory corruption (host) | `HandlerToken`/subscription-id pattern (existing `uno-capi` SUBSCRIPTIONS) and release callbacks; never store raw pointers in core |
| Untrusted IME text with invalid UTF-16 | Tampering / crash | `String::from_utf16_lossy`, no `unwrap` on conversion; drop control characters |
| Wrong-thread call mutating UI state | Tampering | `require_ui_thread` on every state-mutating export; only `uno_post`/queries allowed off-thread |
| Capture desync letting a hidden element receive input | Spoofing (UI) | Capture is core state; release raises `PointerCaptureLost`; hit test honours visibility/clip/IsHitTestVisible |

## Sources

### Primary (HIGH confidence — read this session)
- `crates/uno-host/src/lib.rs` — `HostCallbacks { ctx, wake, request_frame }`, `Dispatcher` pump/next_wake/poster/timers, tests.
- `crates/uno-capi/src/exports.rs` — `uno_init`, `uno_pump`, `guard`, handle/thread checks, `read_utf8`, property setters.
- `crates/uno-host-win32/src/host.rs` — winit `ApplicationHandler`, `Core`, `ElementHost` path, `windows-sys` dependency.
- `crates/uno-host-headless/src/headless_host.rs` — `HeadlessHost`, `FRAME_STEP_NS`, `run_until_idle`, `set_content`, `pixels`.
- `crates/uno-element/src/content_root.rs`, `xaml_root.rs`, `event_manager.rs`, `ui_element.rs` (public API), `geometry.rs`, `shapes/shape.rs`.
- `crates/uno-composition/src/{visual,container_visual,composition_clip}.rs`, `crates/uno-gfx/src/{geometry,path_data}.rs`, `crates/uno-dispatch/src/dispatcher_timer.rs`, `crates/uno-props/src/{events,class_vtable}.rs`, `crates/uno-meta/src/generated.rs`.
- `api/model/uno-api.json` — type/member inventory (all input/focus/gesture/popup types present; `PointerPoint`/`PointerPointProperties`/`PointerUpdateKind` and 3 collections absent).
- `api/sources/overrides.json`, `api/sources/SOURCES.md`, `tools/api-gen/src/lib.rs`, `tools/xtask/src/{core_purity,port_status}.rs`, `.github/workflows/ci.yml`.
- `tracking/upstream-tests/README.md`, `tracking/deviations/README.md`, `docs/adr/0003-object-storage.md`, `.planning/{ROADMAP,PROJECT,REQUIREMENTS,STATE,WINDOWS}.md`, `.planning/research/{ARCHITECTURE,PITFALLS,STACK}.md`.
- `windows-sys-0.101.0` registry source — verified symbols/features (`Win32_UI_Input_Pointer`, `Win32_UI_Input_Ime`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_Controls`, `Win32_Graphics_Gdi`, `Win32_UI_WindowsAndMessaging`).
- Local upstream (read via shell this session): Uno `src/Uno.UI/UI/Input/WinRT/GestureRecognizer*.cs`, `Win32WindowWrapper.{Pointers,Keyboard}.cs`, `Win32ImeTextBoxExtension.cs`, `Win32ImeCaretManager.cs`, `UIElement.Pointers*.cs`, `FlyoutBase.Placement.mux.cs`, `PopupPanel.Placement.cs`, `ToolTipService.cs`, `FeatureConfiguration.cs`, `src/Uno.WinRT/UI/Input/PointerPoint*.cs`, `Given_GestureRecognizer.cs`; WinUI `src/dxaml/xcp/core/input/InputServices.cpp`, `core/core/elements/{shape,popup,flyoutbase}.cpp`, `components/FocusRect/FocusRectManager.cpp`, `dxaml/lib/ToolTipService_Partial.{cpp,h}`, `core/core/elements/uielement.cpp`.

### Secondary (MEDIUM confidence)
- `.planning/research/ARCHITECTURE.md` §3/§6/Input flow — design intent; `SUMMARY.md` host naming; `PITFALLS.md` Pitfalls 6/13/15.
- Uno runtime test file listings (`src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/`, `Given_FocusManager*.cs`, `Given_XYFocus*.cs`, `Given_FrameworkElement_FocusVisuals.cs`) — file names and sizes only; individual rows to port are selected per plan.
- Uno `Win32PointerCoordinateMath.cs` (58 lines), `Win32Helper.cs` (183 lines) — names/size; port details at 05-03.

### Tertiary (LOW confidence — validate during implementation)
- CI `windows-latest` desktop-session behaviour for `InjectSyntheticPointerInput` (D-03) — untested here; test and state the gap.
- `KeyCode → VirtualKey` completeness for all winit 0.30 codes — build the table and verify against the ported keyboard tests.
- Exact tolerance for the gesture oracle replay — set after the first run and record with the oracle.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — no new crates; all `windows-sys` features verified in the pinned crate; existing crates read.
- Architecture: MEDIUM — crate split (`uno-input` pure engines vs `uno-element` element layer) and `HostServices`/`InputEvent` wire shape are recommendations within Claude's discretion; existing seams verified.
- Pitfalls: HIGH — sourced from verified upstream code and existing repo patterns (ADR 0003, core-purity, event manager, D-09/D-12).
- API model inventory: HIGH — verified directly against `api/model/uno-api.json`.

**Research date:** 2026-12-17
**Valid until:** 2027-01-16 (30 days; stable upstream pins and a frozen API model; re-check if Phase 4 lands changes to `uno-host`/`api/model` before planning).

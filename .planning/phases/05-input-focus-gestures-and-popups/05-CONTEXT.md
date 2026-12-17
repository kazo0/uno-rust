# Phase 5: Input, Focus, Gestures and Popups - Context

**Gathered:** 2026-12-17
**Status:** Ready for planning

<domain>
## Phase Boundary

Pointer, touch, pen, keyboard, focus and IME input reach elements through hit testing and routed events as in WinUI, with a manipulation engine and a popup layer ready for the controls, and the pump-driven host contract complete.

Scope is fixed by ROADMAP.md §Phase 5: TREE-04..TREE-09 and ABI-05, across plans 05-01..05-09. Styling, templating, animation and binding (Phase 4, running in parallel), the XAML loader, Fluent theme, `Application` lifecycle, clipboard and the rest of APP-05 (Phase 6), the control passes with automation peers (Phases 7-8), and macOS/Linux/WASM hosts are out of scope. Phase 5 wires two hosts only: live Win32 and headless.

</domain>

<decisions>
## Implementation Decisions

### Win32 pointer source and test input
- **D-01:** **All pointer input on Win32 comes through a `WM_POINTER` hook on the winit window.** The host subclasses the winit `HWND` with `windows-sys` (already a dependency), calls `EnableMouseInPointer(true)`, and reads `WM_POINTER*` / `WM_POINTERWHEEL` / `WM_POINTERHWHEEL` plus `GetPointerPenInfo` / `GetPointerTouchInfo`, as Uno's `Win32WindowWrapper.Pointers.cs` does. Mouse, wheel, touch and pen arrive as one ordered stream with real device type, pressure, tilt, eraser, barrel button and contact rect. winit keeps the window, keyboard, resize and the pump; its `CursorMoved`/`MouseInput`/`Touch` events are not used for pointers (winit 0.30 reports pen as `Touch` with pressure only). — **Reversibility:** reversible — host-internal; the core only sees `window_input` events.
- **D-02:** **Headless tests drive input through a test-support helper over `window_input`.** A `Finger`/`Mouse`/`Pen`/keyboard helper mirrors the names of Uno's `InputInjectorExtensions` and feeds the same `window_input` entry the Win32 host uses, so tests exercise the real host contract. The public `Windows.UI.Input.Preview.Injection.InputInjector` type does not enter the API model in this phase.
- **D-03:** **Live Win32 touch and pen are verified by an OS-injection integration test plus one hardware UAT.** The test drives the real window with `InjectSyntheticPointerInput` (touch and pen) through `windows-sys` and asserts the routed events. One human pass on real touch/pen hardware happens at end of phase (existing `human_verify_mode: end-of-phase`). Whether the injection test can run on the CI runner's desktop session is a research item; if it cannot, it runs locally and the gap is stated, not hidden.
- **D-04 [informational]:** **The `window_input` contract stays platform-neutral.** macOS and Linux hosts are milestone-one targets (owner decision 2026-12-16), so no Win32 type or message semantic appears in the core's input events. A winit-event mapping for those hosts is not built here (no host crate exists for them yet).

### IME route and text-input target
- **D-05:** **Win32 IME uses IMM32, handled in the same window hook** (`WM_IME_STARTCOMPOSITION` / `WM_IME_COMPOSITION` / `WM_IME_ENDCOMPOSITION`, `ImmGetCompositionString`, candidate-window placement), using `windows-sys` only, following Uno's `Win32ImeTextBoxExtension.cs` and `Win32ImeCaretManager.cs`. winit's `WindowEvent::Ime` is not used (preedit text and cursor range only, no clause attributes). No new dependency; the full `windows` crate is not added.
- **D-06:** **The core defines an internal text-input client seam** that a focused element implements to take text input: host to core is composition start / update (text, clause attributes, caret range) / commit / cancel plus plain character input; core to host is IME on/off, caret rectangle and input scope through `HostServices`. Phase 5 proves it with a small test/sample edit element that renders through the existing `TextBlock` with an underlined composition run. It is not public API and not `TextBox`; `TextBox` implements the same seam in Phase 8. — **Reversibility:** costly — `TextBox`, `PasswordBox`, `RichEditBox`, every host's IME mapping and a later TSF text store all build on this seam.
- **D-07:** **IME verification:** headless tests send synthetic composition events through `window_input`; the Win32 hook is unit-tested with recorded `WM_IME_*` message sequences for Japanese, Korean (Hangul ends compositions in a different order) and Chinese; the owner types with the Japanese IME once at end of phase, as success criterion 5 names.
- **D-08 [informational]:** **TSF moves to v2.** TREE-09 and plan 05-09 currently say "TSF"; they are to be amended to IMM32, and a TSF requirement (reconversion, surrounding-text queries) added to v2 next to TREE-11, through a GSD phase-edit command. That edit is a follow-up, not done in this discussion. Until then, read "TSF" in ROADMAP.md §Phase 5 and REQUIREMENTS.md TREE-09 as "IMM32" per D-05.

### Popup layer split
- **D-09:** **Behaviour now, control pass later.** Phase 5 ports in full: `Popup`, `PopupRoot`, light dismiss, `FlyoutBase` (open/close lifecycle, `ShowAt`, placement and edge flipping) and `ToolTipService`. It also ports the open/close/placement members of `ToolTip`, `Flyout` and `MenuFlyout`, hosted in code-built presenters. Automation peers, `TemplateSettings`, visual states, default styles and the menu item types (`MenuFlyoutItem`, sub-items, separators, toggle/radio items) are recorded in the tracker as awaiting Phase 7 or 8 and are not stubbed. How a partially ported file is counted by the port-tracker gate is for research and planning to settle within the existing tracker rules.
- **D-10:** **Popups are in-window only, as in Uno.** Every popup is a visual child of the popup root on the window's one surface and is clipped to the window. `ShouldConstrainToRootBounds = false` is accepted but has no effect and `IsConstrainedToRootBounds` reports true; this is logged in `tracking/deviations` as a deviation from WinUI desktop with citations.
- **D-11:** **Phase 5 does not depend on Phase 4.** No `ControlTemplate` and no theme transitions (`PopupThemeTransition`, tooltip fades) are used: presenters in tests are built in code and popups open and close without transitions. Templated presenters and open/close transitions are tracked as awaiting the Phase 7-8 control pass. The same rule applies to the rest of the phase (for example focus visuals): nothing in Phase 5 may require Phase 4 code.

### Gesture and inertia reference
- **D-12:** **Uno recognises, WinUI routes.** Uno's `GestureRecognizer`, `GestureRecognizer.Manipulation` and `InertiaProcessor` are the source of truth for recognition, thresholds and inertia. This is a standing, recorded exception to the "WinUI C++ wins" rule, because WinUI delegates recognition and inertia to closed Windows components (InteractionContext, DirectManipulation) and has no portable source. Which element receives each gesture event, the raise order and `Handled` behaviour follow WinUI's `InputServices.cpp`; where Uno's routing differs, the difference is logged as a deviation. — **Reversibility:** costly — every scrolling control's feel, the ported tests and the oracle traces depend on these constants and curves.
- **D-13:** **Inertia reference values come from ported tests plus a Uno trace oracle.** Port Uno's 71 unit tests in `Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs`. Add a small C# oracle under `tools/oracles` (same pattern as `layout-oracle`, `text-oracle`, `uno-capture`) that runs Uno's recogniser on a few scripted flicks, pinches and rotations and writes per-tick delta, cumulative and velocity values as JSON. Rust replays the same scripts on the fake clock and compares within a stated, recorded tolerance.
- **D-14:** **The recogniser is an internal engine.** Only the types `UIElement`'s events need enter the API model: `PointerRoutedEventArgs`, `PointerPoint` and its properties, the `Tapped`/`DoubleTapped`/`RightTapped`/`Holding` args and the `Manipulation*` args (plus the keyboard, focus and popup types the other plans need). The public `Microsoft.UI.Input.GestureRecognizer` class is not added.

### Tracker hygiene
- **D-15:** **Triage the stray text entries.** 20 tracker entries in `Given_TextBlock.cs.json` and `Given_TextBlock_ShapingCache.skia.cs.json` are tagged `awaiting:phase5:*` for text features outside this phase (text highlighters, trimmed state, paragraph/per-run/layered flow direction, rich-edit format, spell check, segments, baseline offset, custom text layout, XamlRoot on inlines). One Phase 5 task reviews each: tests that only needed input, hit testing or `XamlRoot` are ported here; the rest are re-tagged to the phase that owns the feature (Phase 7-8 text controls, or v2 for RichEdit) with a reason. No text feature is added to Phase 5.

### Carried forward (not re-decided)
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

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions table.
- `.planning/REQUIREMENTS.md` — TREE-04..TREE-09, ABI-05; TREE-11 (v2 IME); CTRL-01/02/04 for what the later control passes own.
- `.planning/ROADMAP.md` §Phase 5 — goal, five success criteria, plans 05-01..05-09; cross-cutting gates at the top. Read "TSF" as IMM32 per D-05/D-08.
- `.planning/STATE.md` — Blockers/Concerns (manipulation engine is a hidden dependency of every scrolling control).

### Prior decisions and evidence
- `.planning/phases/04-styling-templating-animation-and-binding/04-CONTEXT.md` — runs in parallel; D-02 (system-settings provider in `HostServices`), D-06 (diagnostics sink). Phase 5 must not depend on it (D-11).
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-CONTEXT.md` — D-02 (WinUI wins), D-04/D-06/D-07 (winit host, render thread, single-threaded headless), D-11/D-12 (Uno tests, XAML translated), D-13/D-22 (API model `add_type`).
- `.planning/phases/02-object-model-and-api-model/02-CONTEXT.md` — D-13 (WinUI pin), D-15 (day-one rules), routed-event engine scope.
- `docs/adr/0003-object-storage.md` — no borrow held across a callback; applies to every input handler and focus event.
- `spikes/s04-winit-pump/README.md` — winit pump host and the modal-loop `SetTimer` deviation.
- `tracking/upstream-tests/README.md` — disposition rules (`awaiting:<phase>:<reason>`).
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json`, `Given_TextBlock_ShapingCache.skia.cs.json` — the entries D-15 triages.
- `api/sources/SOURCES.md`, `api/sources/overrides.json` — how types not in XamlOM are added.

### Research
- `.planning/research/ARCHITECTURE.md` §3 (routed events, input pipeline, focus, manipulation, IME, popups), §6 (host boundary and pump contract: `window_input`, `HostServices`, per-platform table), "Input flow", "Open Questions and Risks" (manipulation engine).
- `.planning/research/PITFALLS.md` — Pitfall 15 (text, input and accessibility shape the controls), Pitfall 6 (re-entrancy and borrows), Pitfall 13 (deviation logging), Pitfall 11 (render-thread ownership).
- `.planning/research/STACK.md` — windowing and hosting rows, C ABI rules, "What NOT to use".

### Local upstream sources (read-only)
- `X:\src\microsoft-ui-xaml` @ `14364e6c`:
  - `src/dxaml/xcp/core/input/` — `InputServices.cpp` (pointer and gesture routing, D-12), `InteractionManager.cpp`, `PointerEventArgs.cpp`, `ManipulationEventArgs.cpp`, `CKeyboardAccelerator.cpp`, `KeyTipManager.cpp`, focus event args.
  - `src/dxaml/xcp/core/dll/focusmgr.cpp`; `src/dxaml/xcp/components/focus/` (`XYFocus`, `Movement`, `FocusSelection`, `FocusObserver`), `components/FocusRect`, `components/AccessKeys`, `components/KeyboardAccelerator`, `components/input`.
  - `src/dxaml/xcp/core/core/elements/` — `Popup.cpp`, `FlyoutBase.cpp`, `Flyout.cpp`, `MenuFlyout.cpp`.
  - `src/dxaml/xcp/dxaml/lib/` — `Popup_Partial.cpp`, `PopupRoot_Partial.cpp`, `FlyoutBase_partial.cpp`, `Flyout_partial.cpp`, `MenuFlyout_Partial.cpp`, `ToolTip_Partial.cpp`, `ToolTipService_Partial.cpp`, `FocusManager.cpp`, `InputManager.cpp`, `KeyboardAccelerator_Partial.cpp`, `AccessKeyManager_partial.cpp`.
- `X:\src\uno` @ `2644c82a6f`:
  - `src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Pointers.cs`, `Win32WindowWrapper.Keyboard.cs`, `src/Uno.UI.Runtime.Win32/UI/Xaml/Window/Win32WindowWrapper.cs` — the `WM_POINTER` and keyboard mapping D-01 follows.
  - `src/Uno.UI.Runtime.Win32/UI/Xaml/Controls/TextBox/Win32ImeTextBoxExtension.cs`, `Win32ImeCaretManager.cs` — the IMM32 handling D-05 follows.
  - `src/Uno.UI/UI/Input/WinRT/GestureRecognizer.cs`, `GestureRecognizer.Gesture.cs`, `GestureRecognizer.Manipulation.cs`, `GestureRecognizer.Manipulation.InertiaProcessor.cs` — source of truth under D-12.
  - `src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs` (71 tests), `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/` (focus, XY focus, context-requested, gesture tests).
  - `src/Uno.UI.Extras/DevTools/Input/InputInjectorExtensions.cs`, `src/Uno.WinRT/UI/Input/Preview.Injection/InputInjector.cs` — helper names D-02 mirrors.
  - `src/Uno.UI/UI/Xaml/UIElement.Pointers.cs`, `UIElement.Pointers.Managed.cs`, `UIElement.Keyboard.cs`, `UIElement.RoutedEvents.cs`; `src/Uno.UI/UI/Xaml/Input/` (`FocusManager*.cs`, event args); `src/Uno.UI/UI/Xaml/Controls/Popup/`, `Controls/Flyout/`.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/uno-host/src/lib.rs` — the pump contract (`Dispatcher::pump`, `next_wake`, `Poster`, `HostCallbacks { wake, request_frame }`). The input entry and the `HostServices` additions that close ABI-05 land here.
- `crates/uno-capi/src/exports.rs` — `uno_init` and `uno_pump` exist; there are no input or frame exports yet.
- `crates/uno-host-win32/src/host.rs` — the winit `ApplicationHandler`; `window_event` handles only close, resize and redraw today. The `WM_POINTER`/`WM_IME_*` hook and the keyboard mapping land here; `windows-sys` is already a dependency of this crate.
- `crates/uno-host-headless/src/headless_host.rs` — `HeadlessHost` (`set_content`, `run_until_idle`, `pixels`); the synthetic-input entry for D-02 lands here.
- `crates/uno-element/src/routed_event.rs` — the routed-event engine from Phase 2, built without knowledge of pointers and tested with synthetic events.
- `crates/uno-element/src/content_root.rs` — `ContentRoot` with `xaml_root()`, size and rasterization scale; the popup root attaches per content root.
- `crates/uno-element/src/shapes/shape.rs`, `crates/uno-gfx` geometry — shape geometry for hit testing (TREE-07); transforms and clips from Phase 3.
- `crates/uno-dispatch/src/dispatcher_timer.rs` — pump-driven timers on the fake clock, for Holding, tooltip delays and inertia ticks.
- `crates/uno-element/src/text_block.rs`, `crates/uno-text` — what the D-06 test edit element renders through.
- `tools/oracles/{layout-oracle,text-oracle,uno-capture}` — the C# oracle pattern D-13's gesture oracle follows.
- `tools/xtask` — CI gates (stub gate, port tracker, size budget, image diff).

### Established Patterns
- One upstream file maps to one Rust file with a header citing upstream files and SHA; the port tracker and stub gate are CI gates; `todo!()`, `unimplemented!()` and unwaived `#[ignore]` are rejected.
- A ported test counts only if it exists, asserts something and passes in the same run.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi` and the FFI/host crates.
- No `RefCell` borrow is held across a callback.
- Callbacks are `extern "C"` function pointers plus a context pointer, never stored closures; no per-type startup registration.
- Generated outputs are checked in and drift-checked (`api-gen check`).

### Integration Points
- `crates/uno-element/src/ui_element.rs` has no pointer, focus or hit-test members yet; the input properties and events (`IsHitTestVisible`, `IsTabStop`, pointer/key/gesture/manipulation events, `ManipulationMode`, capture) are added here and in the API model.
- `api/model/uno-api.json`, `api/sources/overrides.json`, `ids.lock` gain the input, focus, gesture and popup types (D-14, D-19); `bindings/c/uno.h` regenerates.
- `uno-host` `HostServices` is also being extended by Phase 4 (system-settings provider, 04 D-02). Both phases touch the same vtable in parallel; keep additions append-only so the merges do not conflict.
- `tracking/upstream-tests` `awaiting:phase5:*` dispositions flip to ported, or are re-tagged per D-15; `tracking/deviations` gains D-10 and D-12.
- `tools/oracles` gains the gesture oracle; `.github/workflows/ci.yml` gains the new test jobs.

</code_context>

<specifics>
## Specific Ideas

- Follow Uno's Win32 host closely for the hook: `EnableMouseInPointer(true)`, one `WM_POINTER` stream for every device, IMM32 handled beside it.
- Uno's recogniser constants to carry over exactly: tap slop 10 px in X and Y, multi-tap delay 500 ms, hold delay 800 ms, hold minimum pressure 0.75, drag-with-touch delay 300 ms, displacement and expansion deceleration 0.001, rotation deceleration 0.0001, default inertia tick 30 per second.
- Korean Hangul sends `WM_IME_COMPOSITION` after `WM_IME_ENDCOMPOSITION`; the recorded-sequence tests must include that order.
- The manual checks at end of phase are two: real touch/pen hardware (D-03) and typing with the Japanese IME (D-07).

</specifics>

<deferred>
## Deferred Ideas

- **TSF text store on Win32** (reconversion, surrounding-text queries) — v2 requirement next to TREE-11. Follow-up: amend TREE-09 and plan 05-09 wording to IMM32 through a GSD phase-edit command (D-08).
- **Public `Windows.UI.Input.Preview.Injection.InputInjector`** in the API model — later, if apps or the C# projection need it.
- **Public `Microsoft.UI.Input.GestureRecognizer`** in the API model — same.
- **Public `Windows.UI.Text.Core` (`CoreTextEditContext`)** as an app-facing text-input API — not planned.
- **Windowed (out-of-window) popups on desktop** — would need multi-window host support.
- **Popup open/close theme transitions, templated presenters, automation peers, menu item types** — Phase 7-8 control passes.
- **winit-event input mapping for macOS and Linux hosts** — with those host crates.
- **Composition `InteractionTracker`** — not needed by the Phase 7-8 controls.
- **Recording the macOS/Linux milestone-one scope change in ROADMAP.md and REQUIREMENTS.md** (Linux is still v2 `APP-09`; macOS is absent) — needs its own GSD command.

</deferred>

---

*Phase: 5-Input, Focus, Gestures and Popups*
*Context gathered: 2026-12-17*

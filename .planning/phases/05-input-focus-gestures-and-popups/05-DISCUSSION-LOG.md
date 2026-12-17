# Phase 5: Input, Focus, Gestures and Popups - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-17
**Phase:** 5-Input, Focus, Gestures and Popups
**Areas discussed:** Win32 pointer source, IME route and target, Popup layer split, Gesture/inertia reference, Stray tracker entries

---

## Win32 pointer source

### Where should the Win32 host get touch and pen input from?

| Option | Description | Selected |
|--------|-------------|----------|
| Hook WM_POINTER (Recommended) | Subclass the winit window with windows-sys and read WM_POINTER plus GetPointerPenInfo/GetPointerTouchInfo, as Uno's Win32WindowWrapper.Pointers.cs does. Real device type, pressure, tilt, eraser, barrel button, contact rect. Win32-only code. | ✓ |
| winit events only | Map winit's CursorMoved/MouseInput/Touch. Same code on macOS/Linux, but pen arrives as touch with pressure only. Logged deviation until winit 0.31. | |
| winit mouse, WM_POINTER pen/touch | winit for mouse, wheel and keyboard; hook only for touch and pen. Two sources must agree on ordering, capture and coordinates. | |

**User's choice:** Hook WM_POINTER (Recommended)

### Should the mouse also come through the WM_POINTER hook?

| Option | Description | Selected |
|--------|-------------|----------|
| All pointers via WM_POINTER (Recommended) | EnableMouseInPointer(true); mouse, wheel, touch and pen as one ordered stream, as Uno does. winit keeps window, keyboard, resize, pump. | ✓ |
| Mouse stays on winit | Only touch and pen through the hook; host merges two sources and suppresses synthesised mouse messages. | |

**User's choice:** All pointers via WM_POINTER (Recommended)

### How should headless tests drive pointer and keyboard input?

| Option | Description | Selected |
|--------|-------------|----------|
| Test helper over window_input (Recommended) | Test-support Finger/Mouse/Pen/Keyboard helper mirroring Uno's InputInjectorExtensions names, feeding the same window_input entry as the Win32 host. Public InputInjector stays out of the API model. | ✓ |
| Port public InputInjector now | Add Windows.UI.Input.Preview.Injection types to the API model; Uno tests translate almost line for line, but it becomes a published contract. | |

**User's choice:** Test helper over window_input (Recommended)

### How should touch and pen on the live Win32 window be verified?

| Option | Description | Selected |
|--------|-------------|----------|
| OS injection test + one UAT (Recommended) | Integration test drives the real window with InjectSyntheticPointerInput and asserts routed events; one human pass on real hardware at end of phase. | ✓ |
| OS injection test only | Fully automated; nothing confirms a physical digitizer's values. | |
| Human UAT only | Mapping unit-tested with recorded message parameters; a person checks real touch and pen. | |

**User's choice:** OS injection test + one UAT (Recommended)

---

## IME route and target

### Which Windows IME API should the Win32 host use in Phase 5?

| Option | Description | Selected |
|--------|-------------|----------|
| IMM32 in our window hook (Recommended) | Handle WM_IME_* in the same hook as WM_POINTER, as Uno does, with windows-sys only. Composition text, clause attributes, candidate-window placement. TSF-only features deferred; TREE-09 wording amended. | ✓ |
| IMM32 through winit's Ime events | Least code, same events on macOS/Linux, but only preedit text plus cursor range. | |
| Real TSF now | ITfThreadMgr and an ITextStoreACP text store, matching WinUI and the roadmap wording. Needs COM implementation (likely the `windows` crate) and a document model that does not exist until Phase 8. | |

**User's choice:** IMM32 in our window hook (Recommended)
**Notes:** Scouting found Uno's Win32 host and winit 0.30 both use IMM32; WinUI uses TSF.

### What receives and shows IME text in Phase 5 (TextBox is Phase 8)?

| Option | Description | Selected |
|--------|-------------|----------|
| Internal text-input client seam (Recommended) | Core defines the seam a focused element implements; proven with a small test/sample edit element rendering through TextBlock with an underlined composition run. TextBox implements it in Phase 8. | ✓ |
| Pull TextBox's editing core forward | Port caret, selection and composition parts of Uno's Skia TextBox now; splits TextBox across two phases against CTRL-04. | |
| Public CoreTextEditContext API | Port Windows.UI.Text.Core as the public seam; adds WinRT types to the API model and widens Phase 5. | |

**User's choice:** Internal text-input client seam (Recommended)

### How should IME on Win32 be verified?

| Option | Description | Selected |
|--------|-------------|----------|
| Recorded sequences + Japanese UAT (Recommended) | Synthetic composition events headless; hook unit-tested with recorded WM_IME_* sequences for Japanese, Korean and Chinese; one Japanese IME pass by the owner. | ✓ |
| Recorded sequences + three-language UAT | Same, with a manual pass in Japanese, Korean and Chinese. | |
| Automated only | No manual pass; does not meet the letter of success criterion 5. | |

**User's choice:** Recorded sequences + Japanese UAT (Recommended)

### What should happen to TSF?

| Option | Description | Selected |
|--------|-------------|----------|
| Move TSF to v2 (Recommended) | Amend TREE-09 and plan 05-09 to IMM32; add TSF as a v2 requirement next to TREE-11; the seam leaves room for a TSF text store. | ✓ |
| Revisit TSF with TextBox in Phase 8 | Same amendment, TSF noted as an open question for Phase 8. | |
| Drop TSF, follow Uno | IMM32 for good, logged as a deviation from WinUI. | |

**User's choice:** Move TSF to v2 (Recommended)

---

## Popup layer split

### How much of ToolTip, Flyout and MenuFlyout should be ported in Phase 5?

| Option | Description | Selected |
|--------|-------------|----------|
| Behaviour now, control pass later (Recommended) | Popup, PopupRoot, light dismiss, FlyoutBase placement and ToolTipService in full, plus open/close/placement members of ToolTip, Flyout, MenuFlyout with code-built presenters. Peers, TemplateSettings, visual states, default styles, menu items tracked as awaiting Phase 7 or 8. | ✓ |
| Whole controls now, minus peers | ToolTip, Flyout, FlyoutPresenter, MenuFlyout and presenter completely, with code-built templates. Much larger Phase 5. | |
| Layer only | Popup, PopupRoot, XamlRoot, light dismiss only; criterion 4 would need amending. | |

**User's choice:** Behaviour now, control pass later (Recommended)

### In-window popups or separate native windows?

| Option | Description | Selected |
|--------|-------------|----------|
| In-window only, like Uno (Recommended) | Every popup is a child of the popup root on the one surface, clipped to the window. ShouldConstrainToRootBounds=false has no effect; logged deviation. | ✓ |
| Windowed popups on Win32 | Unconstrained popups get their own native window and render target, as on WinUI desktop. Needs multi-window host support; impossible in the browser. | |

**User's choice:** In-window only, like Uno (Recommended)

### May Phase 5's popup work rely on Phase 4?

| Option | Description | Selected |
|--------|-------------|----------|
| No, stay on Phase 3 only (Recommended) | Phase 5 stays independent and can run alongside Phase 4. Code-built presenters, no transitions; those are tracked for the Phase 7-8 control pass. | ✓ |
| Yes, popup plan waits for Phase 4 | Plan 05-08 sequenced after Phase 4 and uses ControlTemplate and PopupThemeTransition. Roadmap dependency would need amending. | |

**User's choice:** No, stay on Phase 3 only (Recommended)

---

## Gesture/inertia reference

### What is the source of truth for gestures and manipulation?

| Option | Description | Selected |
|--------|-------------|----------|
| Uno recognises, WinUI routes (Recommended) | Uno's GestureRecognizer, Manipulation and InertiaProcessor for recognition, thresholds and inertia, as a standing exception to WinUI-C++-wins. Routing, raise order and Handled follow WinUI's InputServices.cpp. | ✓ |
| Uno for both | Uno's C# for recognition and routing. | |
| Uno maths, tuned to Windows | Uno's code with constants and decay measured from real WinUI; Uno's unit tests would not pass as written. | |

**User's choice:** Uno recognises, WinUI routes (Recommended)
**Notes:** Scouting found WinUI's open source routes gestures but delegates recognition and inertia to closed Windows components.

### Where do the reference values for inertia come from?

| Option | Description | Selected |
|--------|-------------|----------|
| Ported tests + Uno trace oracle (Recommended) | Port Uno's 71 unit tests and add a small C# oracle under tools/oracles writing per-tick values for scripted flicks, pinches and rotations; Rust replays on the fake clock within a stated tolerance. | ✓ |
| Ported unit tests only | No new tool; decay curve checked only where the tests assert numbers. | |

**User's choice:** Ported tests + Uno trace oracle (Recommended)

### Public Microsoft.UI.Input.GestureRecognizer or internal engine?

| Option | Description | Selected |
|--------|-------------|----------|
| Internal engine (Recommended) | Only the types UIElement's events need enter the API model; the recogniser stays internal. | ✓ |
| Public GestureRecognizer now | Add GestureRecognizer, GestureSettings and its args to the API model with append-only IDs. | |

**User's choice:** Internal engine (Recommended)

---

## Stray tracker entries

### What should Phase 5 do with the 20 text-related `awaiting:phase5` entries?

| Option | Description | Selected |
|--------|-------------|----------|
| Triage: port or re-tag (Recommended) | One task reviews each entry; tests that only needed input, hit testing or XamlRoot are ported; the rest are re-tagged to the owning phase with a reason. | ✓ |
| Port all of them in Phase 5 | Implement text highlighters, IsTextTrimmed, per-run flow direction and the rest here; roadmap would need amending. | |
| Leave them tagged | Handle when the tracker gate flags them at phase close. | |

**User's choice:** Triage: port or re-tag (Recommended)

---

## Claude's Discretion

- `window_input` wire shape and exported names.
- Which `HostServices` entries complete ABI-05 in this phase.
- Hit-testing structure, cursor resolution, key mapping.
- Focus visuals without the Fluent theme; tab/XY navigation, access keys and accelerators ported from WinUI's C++.
- Crate layout; inertia tick source; oracle script set and tolerance.
- Which Uno test files are ported per plan, and plan order.

## Deferred Ideas

- TSF text store on Win32 (v2); amend TREE-09 and plan 05-09 wording through a GSD phase-edit command.
- Public `InputInjector`, public `Microsoft.UI.Input.GestureRecognizer`, public `Windows.UI.Text.Core`.
- Windowed popups on desktop.
- Popup transitions, templated presenters, peers and menu item types (Phase 7-8).
- winit-event input mapping for macOS and Linux hosts.
- Composition `InteractionTracker`.
- Recording the macOS/Linux milestone-one scope change in ROADMAP.md and REQUIREMENTS.md.

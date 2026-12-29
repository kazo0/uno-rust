# Phase 7: Controls Wave 1 - Primitives, Scrolling and Items Machinery - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-18
**Phase:** 7-Controls Wave 1 - Primitives, Scrolling and Items Machinery
**Areas discussed:** Scroll engine architecture, Automation peer surface, ItemsRepeater source & API, Stress page & measurement

---

## Scroll engine architecture

| Option | Description | Selected |
|--------|-------------|----------|
| Uno managed engine (Recommended) | Port Uno's managed ScrollViewer over Phase 5's recogniser and inertia; ScrollPresenter out of the API model | ✓ |
| WinUI split: ScrollPresenter + wrapper | Port WinUI's ScrollPresenter primitive + ScrollViewer wrapper | |
| Uno engine + ScrollPresenter stub | Uno engine with a minimal public ScrollPresenter alias | |

**User's choice:** Uno managed engine (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| WinUI placement on base types (Recommended) | BringIntoView on UIElement, EffectiveViewport on FrameworkElement, rest on ScrollViewer | ✓ |
| Confine to ScrollViewer types | All scroll members on the ScrollViewer family only | |

**User's choice:** WinUI placement on base types (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Via Phase 5 input + recogniser (Recommended) | ScrollViewer subscribes to routed manipulation/pointer events + recogniser, direct wheel/keyboard | ✓ |
| Own scroll input state machine | ScrollViewer reads raw window_input itself | |

**User's choice:** Via Phase 5 input + recogniser (Recommended)

**Notes:** No free-text notes provided.

---

## Automation peer surface

| Option | Description | Selected |
|--------|-------------|----------|
| Full peer model in API model (Recommended) | All peer types, 10 pattern interfaces, AutomationProperties, enums as public API-model types | ✓ |
| Minimal public peer surface | Only AutomationPeer, FrameworkElementAutomationPeer, AutomationProperties and four patterns public | |
| Full types, API model deferred | Full Rust types now, API model/C ABI in Phase 8 | |

**User's choice:** Full peer model in API model (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Rust + generated C ABI; host bridge Phase 8 (Recommended) | Tree walkable in Rust/tests; types flow into generated C ABI; UIA host bridge Phase 8 | ✓ |
| Dedicated automation ABI exports now | Add uno_automation_* exports in Phase 7 | |
| Internal only until Phase 8 | Peer tree internal until A11Y-02 | |

**User's choice:** Rust + generated C ABI; host bridge Phase 8 (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Lifecycle + events now (Recommended) | OnCreateAutomationPeer, CreatePeerForElement, PeerFromElement, event raising hooks | ✓ |
| Tree + patterns only | Peer creation and queries only; events in Phase 8 | |

**User's choice:** Lifecycle + events now (Recommended)

**Notes:** No free-text notes provided.

---

## ItemsRepeater source & API

| Option | Description | Selected |
|--------|-------------|----------|
| WinUI C++ Repeater (Recommended) | WinUI src/controls/dev/Repeater at 1.6-stable pin wins; Uno C# guides | ✓ |
| Uno C# port as source | Uno's C# ItemsRepeater/Layout as source of truth | |
| WinUI C++ with Uno fallbacks | WinUI C++ file-by-file with Uno fallbacks for composition parts | |

**User's choice:** WinUI C++ Repeater (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Full WinUI public surface (Recommended) | All public ItemsRepeater/Layout types, contexts, args, RecyclePool | ✓ |
| Minimal public surface | Only ItemsRepeater, three layouts, Layout, ElementFactory | |

**User's choice:** Full WinUI public surface (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Separate ports, shared base only (Recommended) | One-upstream-file-to-one-Rust-file modules sharing existing base pieces | ✓ |
| Shared virtualisation core | One internal virtualisation/recycling core behind both | |

**User's choice:** Separate ports, shared base only (Recommended)

**Notes:** No free-text notes provided.

---

## Stress page & measurement

| Option | Description | Selected |
|--------|-------------|----------|
| Headless stress harness, shared page builder (Recommended) | Rust stress harness builds both 100k pages, fake clock, scripted scroll, assertions; mountable in Win32 host | ✓ |
| Win32 app page, manual run | Stress pages in Win32 app, manual measurement | |
| Defer page to Phase 8 catalog | Catalog page in Phase 8; small-count tests only in Phase 7 | |

**User's choice:** Headless stress harness, shared page builder (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Checked-in JSON record (Recommended) | Per-layout JSON record under baseline/ | ✓ |
| Log output only | Print numbers to test log | |

**User's choice:** Checked-in JSON record (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Gate correctness, record perf (Recommended) | Materialisation/recycling assertions gated; perf informational | ✓ |
| Gate perf too | Frame-time and memory budget gate in CI | |

**User's choice:** Gate correctness, record perf (Recommended)

**Notes:** No free-text notes provided.

---

## Claude's Discretion

- Crate/module layout for peers, the scroll family, items machinery and navigation.
- Which Uno test files are ported per plan, and plan order inside the phase.
- Harness entry point, JSON record schema and scripted scroll script.
- `Page`/`Frame` navigation details: transitions, state serialization, `GetNavigationState`.
- How much of the Phase 3-5 partial types is retrofitted per plan versus extended in place.
- Template-contract suite generator internals and port-tracker counting of partially ported files.

## Deferred Ideas

- OS UIA provider / Win32 host bridge and high-contrast platform pass — Phase 8 (A11Y-02).
- Control catalog on Skia Desktop — Phase 8.
- `ScrollPresenter` public type and WinUI's split — deferred until a Tier 2 control or the projection needs it.
- Dedicated `uno_automation_*` C ABI exports — with the Phase 8 host bridge if needed.
- Perf threshold gate — after a baseline comparison exists.
- Build-time XAML compiler and `x:Bind` — Phase 9.
- WASM host — Phase 10.
- C# projection — milestone two.

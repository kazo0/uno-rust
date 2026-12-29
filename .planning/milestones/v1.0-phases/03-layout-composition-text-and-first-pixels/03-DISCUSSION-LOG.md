# Phase 3: Layout, Composition, Text and First Pixels - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-16
**Phase:** 3-Layout, Composition, Text and First Pixels
**Areas discussed:** Layout numerics, Win32 host shape, Fonts & determinism, Fidelity test sources (+ dependency set)

---

## Layout numerics

| Option | Description | Selected |
|--------|-------------|----------|
| f32 core, f64 API | Matches WinUI C++ (`XFLOAT`); convert at the property→layout boundary | ✓ |
| f64 everywhere | Matches Uno (pixel reference); no conversions | |
| You decide | Claude picks after research | |

| Option (sub-pixel disagreement) | Description | Selected |
|--------|-------------|----------|
| WinUI value, log Uno diff | Assert WinUI numbers; Uno divergence → deviations register | ✓ |
| Exact match required | No epsilon | |
| Pixels decide | Image diff gates, numbers advisory | |

| Option (DPI set) | Description | Selected |
|--------|-------------|----------|
| 100/125/150/175 | As in the roadmap | ✓ |
| Add 200% and 225% | More scales | |

**Notes:** Verified first: WinUI uses `typedef float XFLOAT` (`minxcptypes.h:39`), `CUIElement::LayoutRound(XFLOAT)`; Uno uses `double LayoutRound(double)`; `uno-types` is already f64.

---

## Win32 host shape

| Option (base) | Description | Selected |
|--------|-------------|----------|
| winit 0.30 | Proven by SPIKE-04; cross-platform | ✓ |
| Raw Win32 | Mirrors Uno's host; Windows-only | |

| Option (contexts) | Description | Selected |
|--------|-------------|----------|
| Software + GL now, Vulkan later | | ✓ |
| All three now | | |
| Software only now | | |

| Option (render thread) | Description | Selected |
|--------|-------------|----------|
| Same thread, seam only | UI-thread replay from a frozen snapshot | |
| Real render thread now (Win32 only) | Host-owned render thread, as in Uno; headless stays single-threaded | ✓ |
| Later, with a Send guard now | Compile-time `Send` check only | |

**User's choice:** Real render thread now, Win32 only.
**Notes:** The owner first asked for an explanation (record vs replay, which thread replays), then asked "wouldn't a real render thread be needed eventually anyway?". Claude confirmed: yes on desktop, no for WASM/headless. It laid out now-vs-later trade-offs and the `Send` guard middle ground. The owner chose now.

---

## Fonts & determinism

| Option (golden fonts) | Description | Selected |
|--------|-------------|----------|
| Committed fonts only | OpenSans + SPIKE-05 Noto set; reproducible on Linux/Windows CI | ✓ |
| System fonts (Segoe UI) | Windows-only goldens | |

| Option (runtime fonts) | Description | Selected |
|--------|-------------|----------|
| System via fontique + Uno default | Tests inject committed collection | ✓ |
| Bundled only | Deterministic, larger binary | |

| Option (ms-appx app fonts) | Description | Selected |
|--------|-------------|----------|
| Yes, same resolver as images | | ✓ |
| No, later phase | | |

---

## Fidelity test sources

| Option (XAML-markup tests) | Description | Selected |
|--------|-------------|----------|
| Translate to code-built trees | Same asserts, cite original lines | ✓ |
| Mark awaiting:phase6:xaml | | |

| Option (expected numbers) | Description | Selected |
|--------|-------------|----------|
| C++ result, deviation logged | | ✓ |
| Uno number within epsilon | | |

| Option (composition depth) | Description | Selected |
|--------|-------------|----------|
| Public WinUI types | In API model with ids.lock IDs | ✓ |
| Internal-only for now | | |

| Option (golden scenes) | Description | Selected |
|--------|-------------|----------|
| Per feature + combined scene | At 100% and 150% | ✓ |
| Combined scene only | | |

**Notes:** Finding surfaced first: the public WinUI repo has no dxaml tests (0 files under `src/dxaml/test`), so the ported tests are all Uno's, and "WinUI value" means the value derived from the C++.

---

## Dependencies

| Option | Description | Selected |
|--------|-------------|----------|
| Approve as a set | fontique, winit, glutin + glutin-winit, raw-window-handle, softbuffer; images via sk_codec | ✓ |
| Ask per crate | | |

## Claude's Discretion

- Frame-pacing source, GL loader details, crate boundaries, damage granularity, layout-cycle guard limit, per-plan test file selection.

## Deferred Ideas

- Vulkan context on Win32 (APP-03 remainder).
- Scales beyond the four.
- WASM fonts (Phase 10).

# uno-rust

A Rust port of Uno Platform's UI framework: a native core that implements WinUI's
object model, built from Microsoft's WinUI 3 C++ sources (MIT) with Uno's C# as
the behavioural guide. It renders with Skia on Windows desktop and, through
WebAssembly, in the browser. Linux, macOS, Android and iOS come next. After that, a C#
projection over the same core will let the same apps be written in C#.

**The measure of success is behavioural fidelity**: the port behaves like
WinUI/Uno — same object model, same template parts, same visual states, same
layout results — verified by tests ported from upstream and a control catalog
compared pixel-for-pixel against Uno's own output.

## Status

Version 1.0 closed in December 2026: the Rust core, the controls and one control
catalog on Windows and in the browser. Seven requirements shipped only in part; the
open points are listed in [v1.0-CARRYOVER.md](.planning/research/v1.0-CARRYOVER.md).
Today the repo delivers:

| | |
|---|---|
| **5,900+ tests** | heavily ported from WinUI's and Uno's own suites, all passing |
| **84/84 golden images** | catalog pages match references captured from Uno, at multiple scales, themes and High Contrast |
| **Real Fluent theme** | Uno's Fluent XAML ported and rendered, with a theme-trimming compiler (494 KB saved, measured) |
| **Two XAML back ends** | runtime loader and ahead-of-time compiler produce byte-identical renders (65/65 goldens) |
| **28 workspace packages** | object model, styling, XAML, binding, animation, input, text, hosts, C ABI, tooling |

## Architecture

One rule shapes everything: **the core knows nothing about windows or
platforms.** Hosts own the event loop; the core is tick-driven through a small
C ABI; Skia is the only renderer.

```
┌────────────────────────────────────────────────────────────┐
│ apps: catalog (Fluent control catalog) · hello             │
├────────────────────────────────────────────────────────────┤
│ hosts (own the event loop)                                 │
│   uno-host-win32 (Windows) → uno-host-winit (desktop)      │
│   uno-host-headless (CI + goldens) · uno-host-wasm (web)   │
├────────────────────────────────────────────────────────────┤
│ C ABI seam: uno-capi + api-gen                             │
│   property-bag + handle surface, generational IDs,         │
│   panics caught at the boundary — the only boundary        │
│   the milestone-two C# projection crosses                  │
├────────────────────────────────────────────────────────────┤
│ framework core (host-agnostic, fully testable)             │
│   uno-element (tree, controls, VSM)                        │
│   uno-xaml (loader) + uno-xamlc (AOT compiler)             │
│   uno-styling + uno-theme-fluent (real Fluent XAML)        │
│   uno-binding · uno-anim · uno-input · uno-composition     │
│   uno-text (UnicodeText port: HarfRust, ICU4X, bidi)       │
│   uno-gfx (renderer traits)                                │
├────────────────────────────────────────────────────────────┤
│ rendering: uno-gfx-skia → uno-skia-sys →                   │
│   libSkiaSharp (Skia m159) — the process's single Skia     │
└────────────────────────────────────────────────────────────┘
```

### The frame loop

[uno-host-winit](crates/uno-host-winit/README.md) runs the desktop loop, commits
frames and manages the render thread and surfaces. [uno-host-win32](crates/uno-host-win32/README.md)
provides Windows services and passes the Windows platform table to that loop.

The host always owns the event loop — Win32 message pump, browser
`requestAnimationFrame`, or a .NET-owned loop later. The contract is deliberately
small:

- **host → core**: `uno_init(host_vtable)` once, then `uno_post_input(event)`,
  `uno_tick(now_ns)` (runs dispatcher, animations, layout; returns "needs frame"
  and the next deadline) and `uno_render(window, surface)`.
- **core → host**: `wake(ctx)` (thread-safe "call me on the UI thread") and
  `request_frame(ctx)`.

This shape is why the same core runs under Win32 and in a browser tab today, and can
run on Linux, macOS, Android and iOS later. Browsers and phones do not let a core run
its own loop.

### Wire discipline

Scalars, pointers and `f64` only across the C ABI — no struct-by-value, no
`i128` — because Mono's WASM P/Invoke table needs a known signature per call.
Handles are 64-bit generational IDs (`slotmap`), so use-after-free is a checked
error, not UB. Rust panics never unwind across the boundary: every entry point
catches and returns a status code plus `uno_last_error()`.

### Text

A general Rust text engine would not reproduce WinUI's line breaking, trimming
or inline elements, so `Uno.UI`'s `UnicodeText` (3,247 lines + ~1,300 lines of
ICU/shaping glue) was ported onto Rust primitives: HarfRust shaping, ICU4X
segmentation, `unicode-bidi`, glyph IDs drawn through Skia `TextBlob` — the same
HarfBuzz-shapes / Skia-draws split Uno uses.

## Getting started

Windows is the primary development platform.

```sh
git clone https://github.com/kazo0/uno-rust.git
cd uno-rust
./tools/fetch-skia.ps1        # materialize the pinned native Skia (libSkiaSharp 4.159.0)

cargo run -p catalog --release          # the Fluent control catalog
cargo test --workspace                  # 4,700+ ported tests
```

The toolchain (Rust 1.100.1, pinned in `rust-toolchain.toml`) installs itself
via rustup on first build. See [CONTRIBUTING.md](CONTRIBUTING.md) for the full
setup, the porting rules and the verification gates.

## Repository layout

| Path | Contents |
|------|----------|
| `crates/` | The framework: one upstream file maps to one Rust file, ported tests included |
| `apps/catalog/` | The Fluent control catalog — the fidelity proof and the golden-image subject |
| `apps/hello/` | Minimal app, the size-budget subject |
| `api/` | The API model (`uno-api.json`), stable IDs and its pinned upstream inputs |
| `tests/golden/` | Reference PNGs + provenance sidecars captured from Uno (Git LFS) |
| `tools/` | `xtask` (gates: `port-status`, `image-diff`, `size`, `stub-gate`, `core-purity`, …), `api-gen`, oracles |
| `spikes/` | Phase 1 spike evidence: question, verdict, reproduction command |
| `baseline/` | Measured Uno size/startup numbers the port is judged against |
| `docs/adr/` | Architecture decision records |
| `.planning/` | The development roadmap: phases, plans, verification reports (how the port is managed, not part of the framework) |

## How fidelity is proven

Every claim reduces to a gate that runs in CI
([.github/workflows/ci.yml](.github/workflows/ci.yml)):

- **Ported upstream tests** — including exact focus-order tests checked against
  WinUI C++ source line by line.
- **Golden images** — every catalog page rendered headlessly and compared
  pixel-for-pixel against references captured from Uno, across themes, scales
  and High Contrast.
- **Compiled parity** — the XAML compiler's output must render byte-identical
  to the runtime loader.
- **Tracker** — `xtask port-status` keeps a per-file ledger of upstream
  coverage; `stub-gate` fails the build on unported surface, `core-purity` on
  platform leakage.
- **Size** — `xtask size` enforces the budget against the measured baseline each
  night.

## Roadmap

Planning lives in `.planning/` ([ROADMAP.md](.planning/ROADMAP.md)): each phase
has reviewed plans and a goal-backward verification report. Version 1.0 (11 phases:
spikes/baseline, object model, layout/text/pixels, styling/templating/binding,
input/focus, XAML loader + Fluent, controls waves 1–2, XAML compiler/theme
trimming, the browser host, and fixes) is archived in
[.planning/milestones/](.planning/milestones/). Version 2.0 comes next: the open points
of 1.0, then Linux and macOS, Android, and iOS. A C# projection follows after that.

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md) — it covers setup, the porting
rules that make this project work, and the gates every change must pass.

## License

Licensed under the [Apache License, Version 2.0](LICENSE) — the same license as
Uno Platform. Ported WinUI 3 C++ sources are MIT; see [NOTICE](NOTICE) for the
attribution details.

# Uno Platform Rust Port

## What This Is

A Rust port of Uno Platform's UI framework: a native core that implements WinUI's object model, built from Microsoft's WinUI 3 C++ sources with Uno's C# as the reference implementation, and running on Skia Desktop first and WebAssembly second. A C# projection over the same core is the second front end (milestone two), so cross-platform apps can be written in Rust or in C# against one native core.

## Core Value

**WinUI behavioural fidelity.** The port behaves like WinUI/Uno — same object model, same template parts, same visual states, same layout results — verified by ported upstream tests and a control catalog. Size and speed are claims to be earned later against a measured baseline, not the measure of this milestone.

## Requirements

### Validated

(None yet — ship to validate)

### Active

- [ ] A Rust framework implements WinUI's object model: class model, property system, logical/visual tree, routed events, styling and resources, layout.
- [ ] Controls ported from WinUI's C++ sources, one upstream file to one Rust file, with the upstream unit tests ported alongside.
- [ ] A control catalog app runs on Skia Desktop using the ported WinUI theme.
- [ ] The same core builds and runs on WebAssembly (Emscripten), driven by the Rust host.
- [ ] The core exposes a stable, language-neutral C ABI with an API model (stable IDs, fingerprint, generated bindings) used by both front ends.
- [ ] A build-time XAML compiler turns WinUI-style markup into Rust, honouring `Style`, `ControlTemplate`, `VisualStateManager`, `ThemeResource` and template part names.
- [ ] A runtime XAML loader can load app-supplied resource dictionaries and markup.
- [ ] Hosts exist for Skia Desktop and WASM; Android, iOS and Linux follow.
- [ ] `Uno.UWP` / `Uno.WinRT` (the non-UI `Windows.*` APIs) are ported.
- [ ] A measured baseline exists: a trimmed, published Uno app with startup and frame-time traces, against which the port is judged.
- [ ] Milestone two: a C# projection lets C# apps run on the same core on all five platforms.

### Out of Scope

- **Toolkit, Themes and Extensions ported to Rust** — they are written against the WinUI API and run through the C# projection. Their XAML (410 control templates in Themes alone) is an input the core must consume, not a port target.
- **Hot Reload / Hot Design** — both assume managed code; a separate tooling effort if ever attempted.
- **Size or speed claims before the baseline** — no published numbers until a trimmed Uno app has been measured.
- **Rust and C# mixed inside one process** — one front end per app; mixing pays for both runtimes.
- **Compiling WinUI's C++ as-is** — its own README states it cannot be built outside Microsoft.
- **FerroUI's object model** — Avalonia-based, and the mismatch is the specific thing that breaks a C# projection (§9.3 of the handoff).

## Context

The starting point is `HANDOFF.md` and `conversation-extract.md` in this directory, written 2026-12-13. They record one investigation session's findings about Uno, WinUI and FerroUI, with every claim tagged [M] measured, [D] documented, [I] inferred, [U] unverified or [K] general knowledge. Read `HANDOFF.md` before planning any phase.

Key facts that shape the work:

- **Uno's size:** `Uno.UI` is 2,824 C# files / 492,902 lines; the three composition projects are ~42,000 lines. 923 files under `src/Uno.UI` carry a "MUX Reference" marker naming the WinUI C++ file they were translated from — those are the porting candidates.
- **FerroUI is the prior art:** a Rust port of Avalonia, 14,297 `.rs` files, 99.8% name coverage of its in-scope upstream (names, not behaviour). Its value here is the *method* — `docs/porting/PORTING-GUIDE.md`, `TRACKING.md`, `DEVIATIONS.md`, the Roslyn/port-status tooling, the binary-size rules — plus its language-neutral API model and C ABI shape.
- **A native framework is not automatically smaller:** FerroUI's hello world is 71.5 MB on Windows; WinUI's native framework is 22.3 MB; Uno's managed framework is 17.6 MB untrimmed.
- **If C# apps remain, .NET remains:** in the measured WASM build, the runtime, native code and base libraries are 48 of 102.6 MB.
- **No baseline exists.** No trimmed, published Uno app has been measured and no startup or frame-time trace taken on Uno or FerroUI. `X:\src\uno.chefs` and `X:\src\uno.gallery` are available for one.
- **Local sources:** Uno `X:\src\uno` @ `2644c82a6f` (Apache-2.0); WinUI `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` (MIT); FerroUI `X:\src\FerroUI` @ `ef5a56e4e`, v0.6.0 (MIT). FerroUI pins a newer WinUI (`winui3/main` `7e4b0c2096be402f51cc8f7d203ebf67cff183d0`).
- **Uno docs** are available through the Uno Docs MCP server; Microsoft Learn through its MCP server.
- **Licensing lineage:** WinUI is MIT, Uno is Apache-2.0. FerroRibbon/FerroBoard cite Uno-derived code, so provenance is already an accepted practice in this space; record it per file.

## Constraints

- **Language:** Rust. C# exists only in the milestone-two projection.
- **Source of truth:** WinUI 3's C++ (MIT), with Uno's C# as the guide for behaviour and edge cases. One upstream file to one Rust file, upstream tests ported with the code, nothing stubbed with `todo!()`.
- **Platform order:** Skia Desktop → WebAssembly → Android / iOS / Linux.
- **Repository:** separate code repo (path TBD, proposed `X:\src\uno-rust`); planning artifacts stay in this directory. Planning docs are local to this handoff folder.
- **FerroUI is reference only** — method, API-model shape, C ABI design, WinUI-port docs. Not its code, not its object model, not its delivery rules.
- **Skia binding is undecided** — `rust-skia`, FerroUI's vendored bindings, or `libSkiaSharp`'s C API. The C-API route is the only one that shares a single Skia instance with SkiaSharp; its coverage of Uno's paint calls is unverified and needs a spike.
- **WASM linking is unverified** — linking Rust into .NET's Emscripten runtime is plausible but nobody has done it. This is the riskiest single assumption and needs an early spike.
- **Agent rules:** `C:\Users\steve\.agents\AGENTS.md` — Conventional Commits, no pushes or PRs without asking, "done" means it builds and relevant tests pass, no new dependencies without asking, match repo conventions.
- **Binary size is a design input, not an afterthought** — FerroUI's rules (no per-type startup registration, thin generics over one non-generic core, function pointers over stored closures, one type-erased observer, optional subsystems behind Cargo features) apply from the first file.

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| New Rust framework on WinUI's object model, not FerroUI | The C# projection needs WinUI's cross-language machinery; Avalonia's model is the mismatch §9.3 warns about. C++ is the source of truth, so FerroUI's Rust controls are second-hand. | — Pending |
| C# projection in scope, built in milestone two | It buys compatibility, not size: .NET stays in the process. Rust-only apps deliver the size goal; the projection keeps C# apps alive. | — Pending |
| WinUI 3 C++ as source of truth | It is the original, MIT-licensed, and the best reference for behaviour; Uno's C# guides the translation. | — Pending |
| Scope: `Uno.UI` + composition + hosts + XAML generator + `Uno.UWP`/`Uno.WinRT` + runtime XAML loader | These are the framework itself. Toolkit/Themes/Extensions ride on the projection; Hot Reload is managed-code tooling. | — Pending |
| Skia Desktop first, WASM second | Desktop gives the fastest debug loop; WASM is the primary target and the strongest size story. | — Pending |
| Dual front end, one core: .NET hosts C# apps, Rust hosts Rust apps | C# apps need .NET to own the process on every platform; Rust apps need no .NET. One C ABI serves both. | — Pending |
| Core value is WinUI behavioural fidelity | The port's value is behaving like Uno/WinUI. Size and speed get measured against a baseline later. | — Pending |
| FerroUI used as method and reference only | Its porting guide, tracking tooling, API model and C ABI shape are proven; its object model is not the one the projection needs. | — Pending |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition** (via `/gsd-transition`):
1. Requirements invalidated? → Move to Out of Scope with reason
2. Requirements validated? → Move to Validated with phase reference
3. New requirements emerged? → Add to Active
4. Decisions to log? → Add to Key Decisions
5. "What This Is" still accurate? → Update if drifted

**After each milestone** (via `/gsd-complete-milestone`):
1. Full review of all sections
2. Core Value check — still the right priority?
3. Audit Out of Scope — reasons still valid?
4. Update Context with current state

---
*Last updated: 2026-12-14 after initialization*

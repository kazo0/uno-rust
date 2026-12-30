# Uno Platform Rust Port

## What This Is

A Rust port of Uno Platform's UI framework: a native core that implements WinUI's object model, built from Microsoft's WinUI 3 C++ sources with Uno's C# as the reference implementation, and running today on Windows and in the browser. Linux, macOS, Android and iOS come next (v2). A C# projection over the same core is the second front end (the milestone after that), so cross-platform apps can be written in Rust or in C# against one native core.

## Core Value

**WinUI behavioural fidelity.** The port behaves like WinUI/Uno — same object model, same template parts, same visual states, same layout results — verified by ported upstream tests and a control catalog. Size and speed are claims to be earned later against a measured baseline, not the measure of this milestone.

## Current State

v1.0 shipped on 2026-12-29: the Rust core with all Tier 1 and Tier 2 controls, NavigationView and TabView, the Fluent theme and one control catalog on Windows and in the browser. Seven requirements are shipped only in part. See `MILESTONES.md`; the open points are in `research/v1.0-CARRYOVER.md`.

## Current Milestone: v2.0 Every platform

**Goal:** The same core and the same control catalog run on Linux, macOS, Android and iOS too, usable by touch, keyboard, input methods and screen readers.

**Target features, in this order:**
- The faults of v1.0 that every new host would copy: the gaps of phases 4, 5, 7 and 8, three memory and hang faults, and the touch faults
- One shared host layer, taken out of the Windows host
- A Linux host (X11 and Wayland) and a macOS host (Metal)
- An Android host, then an iOS host (Metal shared with macOS)
- Text input methods, clipboard, launcher, app data, theme and display information on every host
- Screen reader support on every platform

## Requirements

### Validated

- ✓ A measured baseline exists: a trimmed, published Uno app with startup and frame-time traces, against which the port is judged — Phase 1 (Chefs trimmed at `d3591606`, Uno.Sdk 6.6.42, both D-10 configurations, 20 LFS traces; Gallery recorded untrimmed as a size ceiling by owner override — `baseline/BASELINE.md`)
- ✓ Object model core: runtime type metadata and activation, `DependencyObject`/`DependencyProperty` with the full precedence stack, property metadata, attached and inherited properties, value types and converters, observable collections, dispatcher, lifetime model (OBJM-01..09) — Phase 2
- ✓ Logical and visual trees with WinUI's Loaded/Unloaded ordering, name scopes, routed events (TREE-01..03) — Phase 2
- ✓ C ABI with opaque handles, stable IDs, API model JSON with fingerprint and generated bindings; host-defined custom DPs with a boxed `Value` that holds host objects (ABI-01, ABI-03) — Phase 2
- ✓ Upstream tests ported with each file and per-file port tracking with a `todo!`/`#[ignore]` gate and deviations register (TOOL-01, TOOL-02) — Phase 2
- ✓ Layout (Measure/Arrange, rounding, core panels), transforms/clips, shapes, brushes, images, composition visuals with damage, and Skia-rendered text matching Uno oracles; headless raster goldens and a live Win32 window (software + GL with a measured GPU tolerance, display-paced) driven only by the pump (LAYT-01/02/06-10, REND-01..03, APP-03, APP-04) — Phase 3
- ✓ Runtime XAML pipeline: parser front end, markup extensions, conditional XAML, runtime loader with the full type registry, positioned diagnostics, deferred instantiation (`x:Load`, `ElementStub`), `Application`/`Window` lifecycle, the `Uno.UWP`/`Uno.WinRT` subset, the Fluent control theme consumed as XAML data (vendored 114-file corpus) and the C ABI readiness gate (XAML-01..04, XAML-07, RES-06, RES-07, TMPL-06, APP-01, APP-05, ABI-02, ABI-04) — Phase 6 (SC2 scope narrowed to the landed corpus by owner override; every corpus unknown is attributed in `tracking/xaml-unknowns-baseline.txt`)
- ✓ Tier 1 controls and items machinery: ContentControl/ContentPresenter/UserControl/Page/Frame, Border, TextBlock, Image, shapes, Panel family, Popup, ToolTip, icon controls, Viewbox; ScrollViewer, ScrollBar, Thumb, RepeatButton and the managed scroll family (ScrollPresenter recorded as not ported); ItemsStackPanel, ItemsWrapGrid, VirtualizingStackPanel, ItemContainerGenerator; ItemsRepeater with StackLayout/UniformGridLayout/FlowLayout/LinedFlowLayout, ElementFactory and RecyclePool; the automation peer tree with control patterns; Frame/Page navigation with back stack and NavigationCacheMode; a 100k-item stress page with a recorded baseline (CTRL-01, CTRL-04, LAYT-03, LAYT-04, LAYT-05, A11Y-01, APP-02) — Phase 7 (SC1 ToolTip states exception accepted by owner override, `tracking/deviations/07-09-sc1-tooltip-override.md`)
- ✓ The same core and the same control catalog run on Skia Desktop and in the browser from a Rust-owned wasm module: one Skia, a requestAnimationFrame frame source, no threads; browser images match approved per-backend browser references; size and load times recorded in CI beside the Phase 1 baseline without a claim; the staticlib links into a .NET app in CI (APP-06, TOOL-03) — Phase 10
- ✓ A build-time XAML compiler shares one front end with the loader and turns the catalog into Rust with `x:Bind`, events and themes linked by use; its images match the loader build (XAML-05, XAML-06, BIND-03) — Phase 9

- ✓ Styles, resources, themes, templates, visual states, storyboards and `{Binding}` (RES-01..05, TMPL-01..05, BIND-01, BIND-02, BIND-04, ANIM-01, ANIM-02, ANIM-04) — v1.0, Phase 4
- ✓ Pointer, touch, keyboard, focus, gestures, popups, Win32 input methods and the complete host contract (TREE-04, TREE-05, TREE-07..09, ABI-05) — v1.0, Phases 5 and 11
- ✓ NavigationView and TabView, and light, dark and high contrast with text scale (CTRL-03, A11Y-02) — v1.0, Phases 8 and 11
- ✓ WinUI's object model in Rust with controls ported file by file with their tests, and one C ABI with an API model for both front ends — v1.0

### Active

- [ ] The parts of v1.0 requirements that are still missing (ANIM-03, TREE-06, LAYT-05, CTRL-01, CTRL-02, XAML-03)
- [ ] Hosts for Linux, macOS, Android and iOS, with text input, clipboard and screen readers
- [ ] The `Windows.*` services on every host. (A subset shipped in v1.0.)
- [ ] After v2: a C# projection lets C# apps run on the same core on all platforms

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
- **Baseline (Phase 1).** Chefs at `d3591606` (Uno.Sdk 6.6.42) is the trimmed baseline — default 560.8 MB, aggressive 268.2 MB, first frame ~1.3 s, frame interval ~31 ms p50, 20 EventPipe traces. Gallery stays an untrimmed size ceiling (646.3 MB) by owner override — the Uno 7 trimmed publish stalls in ILLink (dotnet/runtime #136766). See `baseline/BASELINE.md`.
- **Local sources:** Uno `X:\src\uno` @ `2644c82a6f` (Apache-2.0); WinUI `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` (MIT); FerroUI `X:\src\FerroUI` @ `ef5a56e4e`, v0.6.0 (MIT). FerroUI pins a newer WinUI (`winui3/main` `7e4b0c2096be402f51cc8f7d203ebf67cff183d0`).
- **Uno docs** are available through the Uno Docs MCP server; Microsoft Learn through its MCP server.
- **Licensing lineage:** WinUI is MIT, Uno is Apache-2.0. FerroRibbon/FerroBoard cite Uno-derived code, so provenance is already an accepted practice in this space; record it per file.

## Constraints

- **Language:** Rust. C# exists only in the later projection.
- **Source of truth:** WinUI 3's C++ (MIT), with Uno's C# as the guide for behaviour and edge cases. One upstream file to one Rust file, upstream tests ported with the code, nothing stubbed with `todo!()`.
- **Platform order:** Windows and WebAssembly (shipped) → Linux and macOS → Android → iOS, all before the C# projection.
- **Repository:** `X:\src\uno-rust`, GitHub `kazo0/uno-rust` (public). The planning files live in the same repo.
- **FerroUI is reference only** — method, API-model shape, C ABI design, WinUI-port docs. Not its code, not its object model, not its delivery rules.
- **Skia binding: decided** — the `libSkiaSharp` C API behind a `uno-skia` wrapper (ADR 0001, SPIKE-01: 1,120 call sites, 372 members, 0 unexported among Uno's reached paint calls; Verdict GO). `skia-safe` 0.159.0 stays the recorded fallback.
- **WASM linking: proven** — a Rust `staticlib` links into a .NET 11 browser-wasm app from a clean machine (SPIKE-02, ADR 0002; dotnet/runtime #132858 does not reproduce), and a Rust host draws Skia frames on `wasm32-unknown-emscripten` (SPIKE-03).
- **Agent rules:** `C:\Users\steve\.agents\AGENTS.md` — Conventional Commits, no pushes or PRs without asking, "done" means it builds and relevant tests pass, no new dependencies without asking, match repo conventions.
- **Binary size is a design input, not an afterthought** — FerroUI's rules (no per-type startup registration, thin generics over one non-generic core, function pointers over stored closures, one type-erased observer, optional subsystems behind Cargo features) apply from the first file.

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| New Rust framework on WinUI's object model, not FerroUI | The C# projection needs WinUI's cross-language machinery; Avalonia's model is the mismatch §9.3 warns about. C++ is the source of truth, so FerroUI's Rust controls are second-hand. | ✓ Good — v1.0 |
| C# projection in scope, built in milestone two | It buys compatibility, not size: .NET stays in the process. Rust-only apps deliver the size goal; the projection keeps C# apps alive. | — Pending; after the platform hosts (owner, 2026-12-22) |
| WinUI 3 C++ as source of truth | It is the original, MIT-licensed, and the best reference for behaviour; Uno's C# guides the translation. | ✓ Good — v1.0 |
| Scope: `Uno.UI` + composition + hosts + XAML generator + `Uno.UWP`/`Uno.WinRT` + runtime XAML loader | These are the framework itself. Toolkit/Themes/Extensions ride on the projection; Hot Reload is managed-code tooling. | ✓ Good — v1.0 |
| Skia Desktop first, WASM second | Desktop gives the fastest debug loop; WASM is the primary target and the strongest size story. | ✓ Good — v1.0 |
| Dual front end, one core: .NET hosts C# apps, Rust hosts Rust apps | C# apps need .NET to own the process on every platform; Rust apps need no .NET. One C ABI serves both. | — Pending |
| Core value is WinUI behavioural fidelity | The port's value is behaving like Uno/WinUI. Size and speed get measured against a baseline later. | ✓ Good — v1.0 |
| FerroUI used as method and reference only | Its porting guide, tracking tooling, API model and C ABI shape are proven; its object model is not the one the projection needs. | ✓ Good — v1.0 |
| Skia binding: the `libSkiaSharp` C API behind `uno-skia` | Only route sharing one Skia instance with SkiaSharp; SPIKE-01 found 0 unexported members among Uno's paint calls | ✓ Decided — ADR 0001, Phase 1 |
| Milestone-one WASM includes .NET-hosted linking | SPIKE-02 proved the clean-machine link both directions; #132858 does not reproduce | ✓ Proven — ADR 0002, Phase 1 |
| Object storage: the ADR-0003 design | Re-entrancy torture test passes with zero "already borrowed" panics; cross-language cycles freed via the tracker hook | ✓ Proven — ADR 0003, Phase 1 |
| Bidi source: the ADR-0004 choice | Multi-script corpus (Latin/Arabic/Devanagari/Thai/CJK/emoji) diffs exact against HarfBuzz+ICU | ✓ Proven — ADR 0004, Phase 1 |
| Baseline: Chefs on Uno 6.6 is the trimmed baseline; Gallery stands untrimmed as a size ceiling | Uno 7 + ILLink trim does not complete (dotnet/runtime #136766); owner-accepted override | ✓ Measured — Phase 1, `baseline/BASELINE.md` |
| Crate graph `uno-types` ← `uno-base`/`uno-meta` ← `uno-props` ← `uno-element`, with `uno-dispatch` and `uno-capi` on top; `forbid(unsafe_code)` everywhere except `uno-base` and `uno-capi` | Keeps `unsafe` in the ADR-0003 storage crate and the ABI boundary only | ✓ Decided — Phase 2 (02-01) |
| API model generated from WinUI XamlOM at `14364e6c`, checked against the public IDL; defaults checked against WinUI C++ and Uno sources | XamlOM is what WinUI itself reads; the IDL and Uno cross-checks catch internal types and wrong defaults | ✓ Decided — Phase 2 (02-06, 02-08) |
| C ABI uses typed scalar getters/setters (`uno_set_f64`, `uno_get_string`, ...), no struct-by-value | Mono WASM P/Invoke needs a fixed scalar signature per call; cbindgen then emits functions and constants only | ✓ Decided — Phase 2 (02-14) |
| Handles come from one process-wide slotmap keyed by owning thread; posted releases are drained only by the owning thread's `uno_pump` | Two UI threads must never mint the same handle value, foreign handles must read as stale, and a release frees only its own object (CR-02) | ✓ Decided — Phase 2 (02-18) |
| No `RefCell` borrow is held across a callback; `ObservableVector` drops displaced values after the items borrow ends and before `VectorChanged`, and re-entrant notifications are delivered in mutation order | Re-entrant release callbacks and handlers must see post-mutation state without "already borrowed" panics (UAT G-02-1, CR-01) | ✓ Decided — Phase 2 (02-11, 02-21) |
| Property validation runs in a `ClassVTable::validate_set` slot before the store mutation | `on_property_changed` runs after the write and cannot refuse it | ✓ Decided — Phase 2 (02-17) |
| Loaded/Unloaded ordering follows WinUI's C++ (`EnterImpl`, `Tick`), not a simplified registration order | Behavioural fidelity; WinUI raises Loaded children-first with Unloaded drained before Loaded | ✓ Decided — Phase 2 (02-13) |
| A ported upstream test counts only when its mapped Rust test exists, asserts something, and passes in the same run | Stops name-only coverage of the kind FerroUI reports | ✓ Decided — Phase 2 (02-01, 02-20) |
| `apps/hello` does not link the object model in Phase 2; the size budget stays at 108544 | Nothing draws yet; revisit when hello draws in Phase 3 | ✓ Superseded — it draws since Phase 3, the budget follows the measured size |
| Fluent theme is a vendored 114-file corpus; SC2 is scoped to it and every unknown XAML name is attributed to a phase or deferred-v2 | The full upstream corpus is far larger; the gate (`cargo xtask corpus-unknowns --check`) keeps the scope honest | ✓ Decided — Phase 6, G-06-01 owner override (`tracking/deviations/06-11-sc2-scope-override.md`) |
| `roxmltree =0.21.3` is the only new crate added by Phase 6 | XAML parsing needs source positions; owner-approved 2026-12-18 | ✓ Decided — Phase 6 (`TOOLCHAIN.md`) |
| Windows size budget raised to the measured size (`max_bytes = 4290048`) after attributing growth to toolset (0) and Phase 6 code (27,648) | Measure first, then raise; no trimming in the gap plan | ✓ Decided — Phase 6, G-06-03 |
| `xaml-strict` stays on four checked-in unresolved fixtures; materializing the Fluent merged dictionary's lazy entries (~1,900 findings) is not scheduled | Owner accepted the current gate 2026-12-19 | ✓ Accepted — Phase 6, WR-08 |
| Attribute-value prefixes resolve against the first document-wide xmlns; node-model refactor not scheduled | Known limitation accepted by owner 2026-12-19 | ✓ Accepted — Phase 6, WR-05 |
| ToolTip's contract lists no visual states until the XAML loader accepts `*ThemeAnimation` as a Storyboard child; SC1 exception accepted for ToolTip only | Loader defect is real and stays open; no later phase owns it, owner accepted the exception 2026-12-19 | ✓ Accepted — Phase 7, `tracking/deviations/07-09-sc1-tooltip-override.md` |
| Unported repeater focus pinning (6 rows) and `FrameworkElement.DataContextChanged` (1 row) are tracked `awaiting:phase8` rather than `n/a` | `n/a` hid real missing WinUI behaviour from port-status; owner decided 2026-12-19 | ✓ Decided — Phase 7, 07-UAT test 3 |
| The Win32 stress page example draws the page on a white backdrop and redraws continuously; the measured headless page is unchanged | Rows are black text with no background on a black clear; the example is a visual check only | ✓ Decided — Phase 7, commit 060727b |
| Platform hosts come before the C# projection, with screen readers in scope | C# apps need these hosts anyway | ✓ Decided — owner, 2026-12-22 |
| Order of v2: fixes from v1.0, shared host code, Linux and macOS, Android, iOS | Every new host would copy the open faults; macOS and iOS share Metal | ✓ Decided — owner, 2026-12-29 |
| v1.0 closed with gaps in phases 4, 5, 7 and 8 recorded as open | They do not block the hosts, and the first phase of v2 closes them | ✓ Decided — owner, 2026-12-29 |
| AccessKit carries the accessibility tree to Windows, Linux, macOS, Android and iOS; the browser gets our own ARIA layer | One shared bridge instead of about 30,000 ported lines. It leaves out Scroll, Grid, ItemContainer and Drag on Windows | ✓ Decided — owner, 2026-12-29 |
| Android host: a small part in plain Java without Gradle, and the pinned nightly compiler for Android builds | The on-screen keyboard, TalkBack and back need Java; the core has more thread-locals than Android allows on stable | ✓ Decided — owner, 2026-12-29 |
| v2.0 builds run on the owner's own devices; stores, TestFlight and notarisation come later | Keeps signing and store work out of this milestone | ✓ Decided — owner, 2026-12-29 |
| v2.0 has one resizable window, no iPad windows, file dialogs, drag and drop or Vulkan; typing in Japanese, Chinese and Korean; touch text selection; Uno's `Windows.*` extras stay | Recommended answers of `research/SUMMARY.md`, decisions 1, 2 and 7 to 12 | ✓ Decided — owner, 2026-12-29 |
| Build and core tests must pass on every system before a merge; the full picture comparison and the size check run each night | The full test run did not stop a merge in v1.0, and the size check is too slow for every pull request | ✓ Decided — owner, 2026-12-29 |
| The roadmap of v2.0 (phases 12 to 32) is approved | 21 phases, 54 requirements | ✓ Decided — owner, 2026-12-29 |
| Animated images are decoded one frame at a time, as in WinUI, in phase 12.1 right after phase 12 | Uno keeps all frames in memory without a limit; the limit of 512 MB from phase 12 stays until then | ✓ Decided — owner, 2026-12-29 |
| The two tests that fail on the Mac are repaired at their cause (plan 12-10): native colour order for software drawing, underline compared with the text advance | No tolerance and no own values for macOS | ✓ Decided — owner, 2026-12-29 |
| The browser keeps the colour order BGRA for software drawing, unlike the other systems | In its native order (RGBA) 3 of its 65 software pages differ from the references by more than the policy allows | ✓ Decided — owner, 2026-12-30 |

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
*Last updated: 2026-12-29, start of milestone v2.0*

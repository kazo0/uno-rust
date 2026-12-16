# Phase 2: Object Model and API Model - Context

**Gathered:** 2026-12-15
**Status:** Ready for planning

<domain>
## Phase Boundary

A single non-generic object model — class model, value-precedence property store with the animation level, logical/visual trees, routed events, pump-driven dispatcher — generated from one API model, with the projection day-one rules built in, a thin generated C ABI slice proven by a C harness, and port-tracking tooling (TOOL-01/02) guarding every ported file from plan 02-01 onward.

Scope is fixed by ROADMAP.md §Phase 2: OBJM-01..09, TREE-01..03, ABI-01, ABI-03, TOOL-01, TOOL-02, across plans 02-01..02-10. Layout, rendering, styling, input and controls belong to later phases.

</domain>

<decisions>
## Implementation Decisions

### API model source
- **D-01:** The API model's primary source is **XamlOM** (`microsoft-ui-xaml/src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model` + `Modules/`), read by a **small C# extractor in `tools/`** (same pattern as `tools/oracles`) that reflects over the built XamlOM assembly and writes `api/sources/*.json`. This closes the STATE.md blocker "API-model source of truth is unestablished". — **Reversibility:** costly — `ids.lock` IDs, the fingerprint and every generated table/header key off what the extractor emits; switching source later means re-reconciling every type against the append-only lock.
- **D-02:** Hand overrides live in a **separate source file** under `api/sources/`, never edited into extractor output. The extractor output is regenerated, not hand-edited.
- **D-03:** Private/internal DPs that XamlOM marks (`[DependencyPropertyModifier(Modifier.Private)]`, internal) are **filtered out of the ABI surface**; the IDL is used only as a check of the public surface (in XamlOM but not in IDL ⇒ internal).
- **D-04:** **Default values come from WinUI's core C++** (field initialisers, `GetDefaultValue` overrides in `dxaml/lib/*_Partial.cpp`) and are **checked against Uno's `PropertyMetadata` / `[GeneratedDependencyProperty(DefaultValue=...)]`**. Disagreements are logged in the deviations register. SPIKE-08's hand-typed defaults must not ship unchecked.
- **D-05:** SPIKE-08's `ids.lock` stays authoritative: existing IDs (e.g. `UIElement`=1, `UIElement.Opacity`=1) are kept when the extractor replaces `types.json`; the append-only/tombstone/refusal rules apply unchanged.

### Dependencies
- **D-06:** The Phase 2 dependency set is **approved as a set**: `slotmap` (ABI handle table), `smallvec` (sparse property store), `rustc-hash` (name-to-type lookup), `bitflags` (property/object flags) as runtime crates; `cbindgen`, `serde`/`serde_json` **tools only, never in core crates**. Anything else follows Phase 1's D-15 rule (Claude's discretion, recorded in the phase report).

### Defaults adopted (proposed by Claude, owner raised no objection)
- **D-07:** Value precedence follows **WinUI's levels** (Animation > Local > TemplatedParent/Style setter > BuiltInStyle > Inherited > Default). Uno's extra `Coercion` level is not added unless a ported test requires it, and then as a logged deviation.
- **D-08:** WinUI's **core (`CDependencyObject`) / DXaml (`DependencyObject`) split is collapsed** into one Rust type per class; each Rust file's header cites every upstream file it ports (both layers where both exist), with source SHA.
- **D-09:** "Upstream tests" for this phase = **WinUI tests where they exist, plus Uno's `Uno.UI.Tests` unit tests** for the object model. Uno RuntimeTests that need a live window or host are recorded in the tracker as "awaiting host (Phase 3)", not ported as stubs and not silently dropped.
- **D-10:** The port tracker counts **"members present" against the API model** (not parsed C++), plus upstream tests ported and passing per file. It is a **CI gate**, not report-only.
- **D-11:** The only allowed ignore form is `#[ignore = "waiver: <reason> <link>"]`; CI rejects `todo!()`, `unimplemented!()` and any other `#[ignore]`.
- **D-12:** Crates are created **per layer as needed** following ARCHITECTURE.md's structure (`uno-base`, `uno-meta`, `uno-props`, `uno-dispatch`, `uno-element`, `uno-capi`, …) and folded into the root workspace; spike crates no longer referenced are pruned (Phase 1 D-03). `tools/api-gen` graduates from a spike-output generator to the real generator (output path moves from `spikes/s08-api-model/src/api_tables.rs` into the metadata crate).
- **D-13:** WinUI pin stays **`winui3/release/1.6-stable` `14364e6c`** for everything in this phase. Taking a newer upstream (FerroUI pins `winui3/main` `7e4b0c20`) for any file is a logged deviation with reason.

### Carried forward (not re-decided)
- **D-14 [informational]:** Object storage per ADR 0003 — intrusive single-thread refcount, `Cell`/`UnsafeCell` fields, weak parent, generational `u64` handle table only at the ABI, `unsafe` confined to the refcount module with Miri in CI.
- **D-15 [informational]:** ARCHITECTURE.md §1 decisions and §7.7 day-one rules (static const tables, no startup registration, `ClassVTable` with base chaining, one non-generic `Value` with `Foreign`/`Object` kinds, dynamic IDs above `DYNAMIC_BASE`, no borrow across a callout, no thread/clock in core).

### Claude's Discretion
- Exact crate boundaries and names within D-12.
- Extractor implementation details (reflection vs. Roslyn over XamlOM sources), JSON shape of `api/sources/*.json`.
- Tracker output format and deviations register file layout (FerroUI's `TRACKING.md`/`DEVIATIONS.md` as method reference).
- Which unreferenced spike crates to prune, decided by reference.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions table.
- `.planning/REQUIREMENTS.md` — OBJM-01..09, TREE-01..03, ABI-01, ABI-03, TOOL-01, TOOL-02.
- `.planning/ROADMAP.md` §Phase 2 — goal, five success criteria, plans 02-01..02-10; cross-cutting gates at the top.
- `.planning/STATE.md` — Blockers/Concerns (API-model source, WinUI pin) resolved by D-01/D-13.

### Phase 1 decisions and evidence
- `docs/adr/0003-object-storage.md` — storage design (D-14).
- `SPIKE-REPORT.md` — gate record; "Source-of-truth precedence" section; dependency table.
- `spikes/s08-api-model/README.md` — ID scheme, fingerprint, "Source of truth" recommendation, "Not covered" list (uno_generic.h drift, no real storage, enums/structs not modelled).
- `api/sources/SOURCES.md` — per-type XamlOM/IDL citations and the "what each source provides" table.
- `spikes/s06-reentrancy/README.md`, `spikes/s07-lifetime/README.md` — re-entrancy script and object header/tracker hook to carry into `uno-props`/lifetime code.
- `.planning/phases/01-spikes-baseline-and-tooling/01-CONTEXT.md` — D-03 (spike survivors), D-13..D-15 (dependency rules).

### Research
- `.planning/research/ARCHITECTURE.md` §"Recommended Project Structure", §1 (class model/property system), §2 (trees, live tree, name scopes), §3 (routed events), §7 (C ABI seam, values, foreign classes, lifetime, day-one rules).
- `.planning/research/STACK.md` — approved crate versions (D-06).
- `.planning/research/PITFALLS.md` — Pitfall 6 (borrow panics), Pitfall 13 (deviation logging).
- `HANDOFF.md` §6.5 (FerroUI API model/ABI shape), §8.1–8.2 (projection problems, overrides interface).

### Local upstream sources (read-only)
- `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` — XamlOM model (`src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model`, `Modules/`), IDL (`src/dxaml/xcp/dxaml/idl/winrt/`), core C++ defaults (`dxaml/lib/*_Partial.cpp`, `core/`).
- `X:\src\uno` @ `2644c82a6f` — `DependencyObjectStore`, `DependencyPropertyDetails`, DP registrations (default-value check), `Uno.UI.Tests` (object-model unit tests).
- `X:\src\FerroUI` @ `ef5a56e4e` — `docs/porting/PORTING-GUIDE.md`, `TRACKING.md`, `DEVIATIONS.md`, port-status tooling: method only.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `tools/api-gen` (SPIKE-08): generator with `ids.lock`, fingerprint, Rust tables, C header, drift `check`, 9 tests — becomes the real generator.
- `api/model/uno-api.json`, `api/model/ids.lock`, `bindings/c/uno.h`, `bindings/c/uno_generic.h` — existing IDs must be preserved (D-05).
- `tests/c/header_smoke.c` — seed for the 02-10 C harness.
- `spikes/s06-reentrancy` (design b) and `spikes/s07-lifetime` (header, tracker hook) — code to graduate into core crates.
- `crates/uno-host` (pump contract from SPIKE-04) — the dispatcher in 02-07 is driven through it.
- `tools/oracles/*` — existing C# tool pattern the XamlOM extractor follows.
- `tools/xtask` — home for the tracker gate and `todo!`/`#[ignore]` checks in CI.

### Established Patterns
- Root `Cargo.toml` excludes `spikes`, `crates`, `tools/api-gen` etc.; Phase 2 folds survivors in (comment in `Cargo.toml`).
- `dist` profile (opt-level z, fat LTO, panic=abort) with size-budget CI — must stay green.
- Generated outputs are checked in and drift-checked in CI; `uno_generic.h` is currently outside `api-gen check` and needs adding.

### Integration Points
- Generator output moves from `spikes/s08-api-model/src/api_tables.rs` into the metadata crate.
- `.github/workflows/ci.yml` gains tracker, stub-gate, Miri and C-harness jobs.

</code_context>

<specifics>
## Specific Ideas

- The extractor follows the Phase 1 oracle pattern (C# in `tools/`, nothing ships).
- Default-value disagreements between WinUI C++ and Uno are deviations entries, not silent picks.

</specifics>

<deferred>
## Deferred Ideas

- Uno RuntimeTests needing a live window — ported with the Phase 3 headless/Win32 hosts (tracked, not dropped; D-09).
- Moving to a newer WinUI pin per control — case by case, as a logged deviation (D-13).

</deferred>

---

*Phase: 2-Object Model and API Model*
*Context gathered: 2026-12-15*

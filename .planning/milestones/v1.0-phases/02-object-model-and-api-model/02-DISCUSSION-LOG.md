# Phase 2: Object Model and API Model - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-15
**Phase:** 2-Object Model and API Model
**Areas discussed:** API model source, Dependencies

Four gray areas were offered (API model source & scope, Upstream mapping & tests, Port tracker & gates, Crates/spikes/deps). The owner asked whether anything actually needed discussing; Claude proposed defaults for the rest and asked only the two owner-level decisions below.

---

## API model source

| Option | Description | Selected |
|--------|-------------|----------|
| XamlOM extractor | C# tool reflects over built XamlOM, writes api/sources/*.json, hand overrides separate | ✓ |
| Keep hand-transcribed JSON | Extend SPIKE-08's types.json by hand per ported type | |
| Parse the IDL | Rust MIDL 3 parser; lacks inherits/attached flags | |

**User's choice:** XamlOM extractor (Recommended)

---

## Dependencies

| Option | Description | Selected |
|--------|-------------|----------|
| Approve as listed | slotmap, smallvec, rustc-hash, bitflags; cbindgen, serde tools-only | ✓ |
| Approve, but minimise | slotmap only, hand-roll the rest | |
| Ask me per crate | No pre-approval | |

**User's choice:** Approve as listed (Recommended)

---

## Claude's Discretion

Proposed as defaults, no objection raised: WinUI precedence levels; core/DXaml split collapsed per class; upstream tests = WinUI + Uno.UI.Tests, RuntimeTests needing a host tracked for Phase 3; tracker counts against API model and is a CI gate; waiver-only `#[ignore]`; per-layer crates as needed with spike pruning; WinUI pin stays 1.6-stable `14364e6c`.

## Deferred Ideas

- Host-dependent Uno RuntimeTests → Phase 3.
- Newer WinUI pin per control → case-by-case deviation.

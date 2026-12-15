# ADR 0004: Bidi source — `unicode-bidi` with ICU4X property data

## Status

Accepted, 2026-12-15 (Phase 1 gate, plan 01-11). Evidence: SPIKE-05 (PROVEN).

## Context

Uno's text stack runs HarfBuzz for shaping and ICU for line breaks, grapheme breaks and bidi (`ubidi_*`).
ICU4X 2.4 has no bidi crate, so STACK.md listed `unicode-bidi` 0.3.18 as a LOW-confidence candidate (last
release 2024-12), with ICU4C over FFI as the last resort. ROADMAP lets SPIKE-05 pick the bidi source.

## Decision

Use **`unicode-bidi` 0.3.18 driven by ICU4X `BidiClass` data** through `icu_properties` 2.4.0's
`unicode_bidi` feature (`CodePointMapData<BidiClass>` implements `unicode_bidi::BidiDataSource`). Keep it
behind one module so it can be replaced. Alongside it: `harfrust` 0.16.2 for shaping and `icu_segmenter`
2.4.0 for line and grapheme breaks. No ICU4C FFI and no `harfbuzz-sys` escape hatch.

## Consequences

- Bidi matches the standard on 91,706 of 91,707 `BidiCharacterTest.txt` lines and all 37 hand-authored
  scenes match ICU exactly (levels and visual order); the one residual is a Unicode-version difference.
- ICU4X ships Unicode 18 data against ICU 77's Unicode 16, so the port will differ from Uno on a few
  conformance lines (90 line-break, 1 grapheme, 1 bidi) where the newer Unicode rules apply. These are
  classified `version`; none are `bug`. ICU's own level convention for explicit controls differs from the UCD
  on 31 lines (`tailoring`); where the port must match Uno exactly on those, Phase 3 decides with a logged
  deviation.
- No ICU C data (several MB) is carried for bidi alone, which matters for the size budget and WASM.
- Maintenance risk: `unicode-bidi` is quiet (last release 2024-12) but small and stable; the adapter module
  isolates it.
- Uno's trimmed `icudt.dat` lacks character-break rules, so grapheme parity was established against the UCD
  directly; Uno only opens word and line iterators, so this does not affect fidelity.

## Evidence

- [`spikes/s05-text/README.md`](../../spikes/s05-text/README.md) (match rates, residual classes,
  recommendations) and [`spikes/s05-text/evidence/diff.md`](../../spikes/s05-text/evidence/diff.md) (every
  residual with its class), [`spikes/s05-text/evidence/oracle.json`](../../spikes/s05-text/evidence/oracle.json).
- Oracle: [`tools/oracles/text-oracle/`](../../tools/oracles/text-oracle/) (HarfBuzzSharp 15.0.0.1, ICU 77.4.1,
  Uno's pins).
- [`SPIKE-REPORT.md`](../../SPIKE-REPORT.md), row SPIKE-05.

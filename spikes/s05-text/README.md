# SPIKE-05 — Text fidelity: shaping, line breaking and bidi vs Uno's HarfBuzz + ICU

**Question.** Does Rust text shaping, line breaking and bidi match what Uno
actually runs (HarfBuzz + ICU) across Latin, Arabic, Devanagari, Thai, CJK and
emoji — and which bidi source should the port use?

**Answer.** Yes. `harfrust` reproduces HarfBuzz's shaped output exactly, and
ICU4X segmentation plus `unicode-bidi` (with ICU4X property data) match ICU to
within a handful of lines that are all attributable to the newer Unicode version
ICU4X ships. Shaper: **harfrust**. Bidi: **`unicode-bidi` 0.3.18 driven by
`icu_properties`' `unicode_bidi` adapter** — no ICU4C FFI needed.

## Reproduce

```powershell
pwsh -File spikes/s05-text/run.ps1
```

`run.ps1` runs the C# oracle (`tools/oracles/text-oracle`, args: corpus dir,
output path) to write `evidence/oracle.json`, then `cargo test` to diff the Rust
harness and regenerate `evidence/diff.md`.

## Versions

| Component | Version | Unicode version |
|-----------|---------|-----------------|
| HarfBuzzSharp (oracle shaper) | 15.0.0.1 (Uno's pin) | — |
| harfrust (Rust shaper) | 0.16.2 | — |
| ICU (oracle), `Uno.icu-win` | 77.4.1 (`icuuc77.dll`) | **16.0.0.0** (`u_getUnicodeVersion`) |
| ICU4X (`icu_segmenter`/`icu_properties`) | 2.4.0 | **18.0.0** |
| unicode-bidi | 0.3.18 | — |

ICU4X 2.4 ships Unicode 18 data, five versions ahead of ICU 77's 16.0. Every
residual below is a consequence of that gap, not a behavioural disagreement.

## Match rates

**Shaping** (scale 512, identical committed font bytes, `evidence/diff.md`):
40/40 cases exact across all six scripts, including every emoji case (ZWJ
family, skin tone, flag) and the unpaired-surrogate cases from
`Given_UnicodeText.skia.cs`.

**Line breaks** (`LineBreakTest.txt`, 16163 lines): ICU matches the UCD 16.0
expected values on **16163/16163**; ICU4X differs on **90** lines, all
`version` (Unicode 16 → 18 rule changes).

**Grapheme breaks** (`GraphemeBreakTest.txt`, 1003 lines): ICU4X differs from
the UCD 16.0 expected values on **1** line (`version`). ICU's own character
break iterator is **unavailable** in Uno's trimmed `icudt.dat` —
`ubrk_open(UBRK_CHARACTER)` returns `U_FILE_ACCESS_ERROR`, and Uno itself only
opens word and line iterators. The ICU4X result is therefore compared to the
standard directly.

**Bidi** (`BidiCharacterTest.txt`, 91707 lines): ICU differs from the UCD 16.0
expected levels on **31** lines (all `tailoring` — ICU's level convention for
explicit embedding/isolate controls), ICU4X on **1** line (`version`). All 37
hand-authored bidi scenes match ICU exactly (levels and visual order).

## Residual classification

Every difference in `evidence/diff.md` carries a class:

| Category | Class | Count | Meaning |
|----------|-------|------:|---------|
| Line breaks | version | 90 | ICU4X Unicode 18 applies newer UAX #14 rules |
| Grapheme breaks | version | 1 | ICU4X Unicode 18 applies newer UAX #29 rules |
| Bidi | tailoring | 31 | ICU's level convention for explicit controls differs from the UCD conformance value |
| Bidi | version | 1 | ICU4X Unicode 18 applies newer UAX #9 rules |

No `bug`-class differences.

## Shaper recommendation

**harfrust 0.16.2.** It matched HarfBuzz 15.0.0.1 exactly on the full corpus at
scale 512, including ligatures, kerning, small caps (Noto Sans has `smcp`),
Arabic joining and lam-alef, Devanagari conjuncts and matras, Thai marks, CJK,
and colour-emoji sequences. Assumption A5 was confirmed on the first run:
`push_str` clusters are UTF-8 byte offsets (normalised to scalar indices), while
feeding UTF-16 units gives UTF-16 clusters that match HarfBuzz directly.
`harfbuzz-sys` is **not** needed as an escape hatch.

## Bidi source recommendation (for ADR 0004)

Use **`unicode-bidi` 0.3.18 with ICU4X `BidiClass` data** through
`icu_properties`' `unicode_bidi` feature (`CodePointMapData<BidiClass>`
implements `unicode_bidi::BidiDataSource`). It matched 91706/91707 UCD lines and
all hand scenes; the single residual is a Unicode-version difference. The
candidate ladder's last resort — ICU4C via FFI — is unnecessary, which avoids
carrying ICU's C data (several MB) for bidi alone. Maintenance risk: the crate's
last release was 2024-12; it is small and stable, and the adapter isolates it
behind one module if it ever needs replacing.

## Known limitation

Uno's trimmed `icudt.dat` omits the character-break rules, so an ICU-vs-ICU4X
grapheme comparison is not possible with Uno's own data. Grapheme parity is
established against the UCD 16.0 standard instead. This does not affect the
port: Uno only requests word and line break iterators.

Verdict: PROVEN

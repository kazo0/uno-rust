# SPIKE-05 corpus manifest

40 shaping cases across six scripts, all shaped by the C# HarfBuzz oracle and
the Rust `harfrust` harness from the same committed font bytes. UCD
line/grapheme/bidi files are added by the segmentation step and listed in the
"UCD test data" section below.

## Case counts

| Script | Cases | Font | Source |
|--------|------:|------|--------|
| latin | 14 | `NotoSans-Regular.ttf` | 7 hand-authored, 7 from `Given_UnicodeText_BreakIterator.cs` |
| arabic | 5 | `NotoSansArabic-Regular.ttf` | 3 hand-authored, 1 from `Given_UnicodeText_BreakIterator.cs`, 1 empty |
| devanagari | 4 | `NotoSansDevanagari-Regular.ttf` | 2 hand-authored (conjuncts, matras), empty, single |
| thai | 4 | `NotoSansThai-Regular.ttf` | 2 hand-authored (words, marks), empty, single |
| cjk | 4 | `NotoSansSC-VF.ttf` | 2 hand-authored (mixed Latin, Han), empty, single |
| emoji | 9 | `NotoColorEmoji-Regular.ttf` | 3 hand-authored (ZWJ, skin tone, flag), 4 from `Given_UnicodeText.skia.cs`, empty, single |

Every script has an `-empty` and a `-single` case. `latin-liga0`,
`latin-kern0` and `latin-smcp` exercise Uno's `HarfBuzzShapingOptions`
feature list (`liga=0`, `kern=0`, `smcp=1`).

## Hand-authored cases

| Case | Why |
|------|-----|
| `latin-hello` | Smoke case; first tracer string |
| `latin-ligature` | `ffi`/`ffl` ligatures present |
| `latin-kerning` | `AV`/`AT`/`To`/`Yo` kern pairs |
| `latin-liga0`, `latin-kern0`, `latin-smcp` | Feature plumbing matches Uno |
| `arabic-joining`, `arabic-lam-alef` | Joining forms, lam-alef ligature |
| `devanagari-conjunct`, `devanagari-matra` | Conjuncts and matra reordering |
| `thai-words`, `thai-marks` | Thai base + mark clusters |
| `cjk-mixed`, `cjk-hanzi` | CJK with and without Latin |
| `emoji-zwj`, `emoji-skin`, `emoji-flag` | ZWJ family, skin tone, regional-indicator flag |

## Imported from Uno tests

| Case | Source | Literal |
|------|--------|---------|
| `emoji-uno-lone-high` | `X:/src/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Documents/Given_UnicodeText.skia.cs:17,35` | `'\uD83D'` |
| `emoji-uno-lone-low` | same file `:18,36` | `'\uDE00'` |
| `emoji-uno-high-between` | same file `:37` | `"a\uD83Db"` |
| `emoji-uno-valid-pair` | same file `:19,38,87` | `"😀"` |
| `latin-uno-breakiterator-longtext` | `X:/src/uno/src/Uno.UI.UnitTests/Text/Given_UnicodeText_BreakIterator.cs:19` | `LongText` |
| `latin-uno-breakiterator-warmup` | same file `:25` | `"warm-up paragraph"` |
| `latin-uno-breakiterator-paragraph` | same file `:30` | `$"Paragraph {i} wraps across several lines because it is long enough"` (i=0) |
| `latin-uno-breakiterator-czech` | same file `:31` | `"Příliš žluťoučký kůň úpěl ďábelské ódy"` (index suffix dropped) |
| `latin-uno-breakiterator-short` | same file `:44` | `"short"` |
| `latin-uno-breakiterator-loadicu` | same file `:80` | `"load ICU"` |
| `arabic-uno-breakiterator-sentence` | same file `:46` | `"مرحبا بالعالم، هذا نص عربي طويل بما يكفي ليلتف"` |

The unpaired-surrogate literals cannot be carried as UTF-8 JSON strings, so
they are stored as `utf16` code-unit arrays in `scenes.json` and fed to both
engines through their UTF-16 entry points (`Buffer.AddUtf16` /
`Buffer::push_utf16`).

## UCD test data

Added by the segmentation step; see the section appended below when present.

# Fonts

Every font here is used by **both** sides of the SPIKE-05 diff — the C# oracle
(`tools/oracles/text-oracle`) and the Rust harness (`spikes/s05-text`) read the
same committed bytes, so a shaping difference can never come from a different
font. Each file is SIL Open Font License 1.1; the licence text sits beside it.

Downloaded into `.cache/` first (gitignored), checked for a TrueType/OpenType
header (`0x00010000` or `OTTO`), then copied here. SHA-256 is of the copied
file.

| File | Family | Source | SHA-256 |
|------|--------|--------|---------|
| `NotoSans-Regular.ttf` | Noto Sans Regular | [notofonts/latin-greek-cyrillic NotoSans-v2.015](https://github.com/notofonts/latin-greek-cyrillic/releases/download/NotoSans-v2.015/NotoSans-v2.015.zip) — `NotoSans/hinted/ttf/NotoSans-Regular.ttf` | `478c558ea716033cd60c03438f628dfa75694dcf6b5f6d505a2f05fd2b4f3823` |
| `NotoSansArabic-Regular.ttf` | Noto Sans Arabic Regular | [notofonts/arabic NotoSansArabic-v2.013](https://github.com/notofonts/arabic/releases/download/NotoSansArabic-v2.013/NotoSansArabic-v2.013.zip) — `NotoSansArabic/hinted/ttf/NotoSansArabic-Regular.ttf` | `bdff3e5659d67e67def05b33f749683b9376ae819d65d3dd62ac4640b3aaef48` |
| `NotoSansDevanagari-Regular.ttf` | Noto Sans Devanagari Regular | [notofonts/devanagari NotoSansDevanagari-v2.007](https://github.com/notofonts/devanagari/releases/download/NotoSansDevanagari-v2.007/NotoSansDevanagari-v2.007.zip) — `NotoSansDevanagari/hinted/ttf/NotoSansDevanagari-Regular.ttf` | `4e3c66638958c3e2ab5d37f47a8deb89fffeb7be9985c665a519bbc7ba762313` |
| `NotoSansThai-Regular.ttf` | Noto Sans Thai Regular | [notofonts/thai NotoSansThai-v2.002](https://github.com/notofonts/thai/releases/download/NotoSansThai-v2.002/NotoSansThai-v2.002.zip) — `NotoSansThai/hinted/ttf/NotoSansThai-Regular.ttf` | `61cf814eec46b294d6ea4401ac295d0cecd5207bd2331dcc5a15e7301d30ee44` |
| `NotoSansSC-VF.ttf` | Noto Sans SC (variable, default instance) | [google/fonts `ofl/notosanssc/NotoSansSC[wght].ttf`](https://raw.githubusercontent.com/google/fonts/main/ofl/notosanssc/NotoSansSC%5Bwght%5D.ttf) | `a3041811a78c361b1de50f953c805e0244951c21c5bd412f7232ef0d899af0da` |
| `NotoColorEmoji-Regular.ttf` | Noto Color Emoji | [google/fonts `ofl/notocoloremoji/NotoColorEmoji-Regular.ttf`](https://raw.githubusercontent.com/google/fonts/main/ofl/notocoloremoji/NotoColorEmoji-Regular.ttf) | `4d82a18d8d95f60ba883ce242bbadbf84a576e987745dd7ba38d71c67cff2d73` |

Licence texts: `OFL-NotoSans.txt`, `OFL-NotoSansArabic.txt`,
`OFL-NotoSansDevanagari.txt`, `OFL-NotoSansThai.txt`, `OFL-NotoSansSC.txt`,
`OFL-NotoColorEmoji.txt` (all OFL 1.1).

## Shaping notes

- The Noto Sans SC file is a variable font; both engines shape at its default
  instance, matching what Uno does for a default typeface (no variation set).
- Noto Sans has no `smcp` feature, so the small-caps case is a no-op on both
  sides. It is kept because Uno's `HarfBuzzShapingOptions` emits `smcp=1` and
  the diff must prove the feature plumbing matches.

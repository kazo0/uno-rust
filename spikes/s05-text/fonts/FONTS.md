# Fonts

Every font here is used by **both** sides of the SPIKE-05 diff — the C# oracle
(`tools/oracles/text-oracle`) and the Rust harness (`spikes/s05-text`) read the
same committed bytes, so a shaping difference can never come from a different
font. Each file is SIL Open Font License 1.1; the licence text sits beside it.

Downloaded into `.cache/` first (gitignored), checked for a TrueType/OpenType
header (`0x00010000` or `OTTO`), then copied here. SHA-256 is of the copied
file.

| File | Family | Source (release) | SHA-256 |
|------|--------|------------------|---------|
| `NotoSans-Regular.ttf` | Noto Sans Regular | [notofonts/latin-greek-cyrillic NotoSans-v2.015](https://github.com/notofonts/latin-greek-cyrillic/releases/download/NotoSans-v2.015/NotoSans-v2.015.zip) — `NotoSans/hinted/ttf/NotoSans-Regular.ttf` | `478c558ea716033cd60c03438f628dfa75694dcf6b5f6d505a2f05fd2b4f3823` |

Licence texts: `OFL-NotoSans.txt` (OFL 1.1).

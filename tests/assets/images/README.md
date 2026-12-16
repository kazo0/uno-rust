# Image fixtures

Committed decode fixtures for `uno-gfx-skia` image tests (`crates/uno-gfx-skia/tests/images.rs`,
LAYT-09). They are copied verbatim from Uno Platform's SamplesApp at the pinned Uno revision
`2644c82a6f`.

| File | Upstream path (uno@2644c82a6f) | sha256 |
|------|--------------------------------|--------|
| `uno-overalls.jpg` | `src/SamplesApp/SamplesApp.Samples/Assets/Formats/uno-overalls.jpg` | `048b979ae30a750193f8acddc2e4e0eaf839d051efca1eec35073082fac4d6fa` |
| `uno-overalls.webp` | `src/SamplesApp/SamplesApp.Samples/Assets/Formats/uno-overalls.webp` | `340d8edc6f7c698569c20350be1a1ce3fd58c895a3afc2894452a209dd16b14a` |
| `uno-overalls.gif` | `src/SamplesApp/SamplesApp.Samples/Assets/Formats/uno-overalls.gif` | `49d126ba97e00ecd4befb74daaf8491bcfef11f206ea8189d75706f447905c49` |
| `animated.gif` | `src/SamplesApp/SamplesApp.Samples/Assets/Formats/animated.gif` | `378d9bfee7c62bebe0d66fac3e8adfac96ad9b3c7a4015a999580b205878d108` |
| `InvalidImage.jpg` | `src/SamplesApp/SamplesApp.Samples/Assets/InvalidImage.jpg` | `3270ee8103df3fdc2960b85e440f0de1a57ff6da2535a437f3f467e2d3ecfd62` |

License: Apache-2.0 (Uno Platform `License.md` at `2644c82a6f`). The plan text said "MIT"; the
repository's actual license is Apache-2.0 and is recorded here as found.

PNG fixtures are not committed: the PNG round-trip test encodes a 4x4 software target through
`SkiaSoftwareTarget::encode_png` and decodes it back.

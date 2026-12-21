---
status: complete
task: 261220-q7n
---

# Validate isolated renderer provenance for catalog captures

Plan `b692ff59` preceded implementation `6d206379e1bc3bd0dafebe4b54ef17857a50597f`.
Only `apps/catalog/tests/goldens_catalog.rs` changed outside this quick directory.

The catalog test requires all 14 named captures and rejects `uno_renderer` on
every other stem, including both HighContrast RangeProgress cases. Both base
fields must match Uno `2644c82a6f5ab02a9693c756fb7183c38c9b3217`. The test compares
the entire four-field renderer object and requires a nonzero, 64-character
lowercase hexadecimal DLL digest shared within each patch group. Three focused
tests exercise missing, misplaced, extra, incorrect and inconsistent values in
memory. No reference, policy, separate sidecar test or dependency changed.

| Capture group | Count | Reviewed commit | SHA-256 of patch |
| --- | ---: | --- | --- |
| Lists (pn2) | 5 | `80b7effddce800f9b46924445c1ecf318cc04b94` | `5d34ff0dd30c34fc31b3f3d48f35050b42314b8ca1491f3f21b916b847280b21` |
| NavigationView (q5k) | 4 | `28a0ff7a9eb5db38f9199a1db7b71a27d4556a87` | `515abfec38e1920f99c12cd5554f1d7b460e5101780f159ff408be54e64323ce` |
| RangeProgress (q2d) | 5 | `c241b7702959d892000fc419eedbe611d734b746` | `aed37b94eb673601dfe9e5c673afd83d2f130d030858c16c1403577f42d69ad5` |

## Verification

- Before editing, the strict test failed on `catalog-lists-dark-ts100-100.json`
  with unexpected key `uno_renderer`. On this branch after editing, the three
  focused tests pass and the strict test correctly fails on the old
  `catalog-navigationview-dark-ts100-100.json` with missing `uno_renderer`.
  The parent integrates the nine additional pairs.
- Ran `cargo clippy --locked -p catalog --test goldens_catalog -- -D warnings`
  successfully on the branch.
- Used a temporary ignored export under `target/q7n-export` with the committed
  test and the official NavigationView and RangeProgress pairs from `007a59f2`
  and `f1a74910`. Verified all 14 JSON blob IDs and PNG LFS SHA-256 values
  against the branch for Lists, `d7fe6742` for NavigationView and `be37616c`
  for RangeProgress. The export contained 65 pairs and 14 renderer records.
- In that export, `cargo build --locked -p catalog --profile test --tests`
  passed. `cargo test --locked -p catalog --test goldens_catalog --test golden_sidecars --test progress_ring_bounds -- --test-threads=1`
  passed all 17 tests (11 + 5 + 1), including the full rendering matrix.
  Used the worktree's private target, two jobs, incremental and debug info
  disabled, test optimization level 1 and the cached Windows Skia 4.159.0 DLL.
- Scope was the Windows headless catalog tests. No image-diff, WebAssembly
  or workspace-wide run was performed in this task.

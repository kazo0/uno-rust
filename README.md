# uno-rust

A Rust port of Uno Platform's UI framework: a native core implementing WinUI's
object model, ported from WinUI 3's C++ with Uno's C# as the behavioural guide.
Skia Desktop first, WebAssembly second. Planning lives outside this repo.

Phase 1 delivers evidence, not product: spike verdicts, a measured Uno baseline,
size-budget CI and an image-diff harness.

## Layout

Directories are created by the plan that fills them; only what Phase 1 needs exists.

| Directory | Contents | Populated by |
|-----------|----------|--------------|
| `api/` | API model (`model/`: `uno-api.json`, `ids.lock`, fingerprint) and its inputs (`sources/`) | 01-09 (SPIKE-08) |
| `tools/` | `xtask` (size, image-diff, API drift), `api-gen`, `oracles/` (C# oracle and capture tools), `skia-bindgen` | 01-01 (`xtask`), 01-02, 01-06, 01-08, 01-09, 01-11 |
| `crates/` | Survivor crates named up front: `uno-skia-sys`, `uno-host` | 01-02 (SPIKE-01), 01-05 (SPIKE-04) |
| `apps/` | `hello`, the size-budget subject (TOOL-05) | 01-01 |
| `tests/` | `golden/`: reference PNGs plus `.json` provenance sidecars (TOOL-06, LFS) | 01-11 |
| `spikes/` | One `sNN-*` directory per spike | 01-02 to 01-09 |
| `baseline/` | Uno Chefs/Gallery size and startup numbers, flags, traces (TOOL-04, LFS) | 01-10 |
| `docs/adr/` | ADRs for decisions that reshape later phases, next to `SPIKE-REPORT.md` | 01-11 |

## Workspace layout rule

The root workspace has exactly two members, `tools/xtask` and `apps/hello`.
`spikes/`, `crates/`, `tools/oracles`, `tools/api-gen` and `tools/skia-bindgen`
are excluded. Every Phase 1 spike and crate carries its own empty `[workspace]`
table and its own `Cargo.lock`, so parallel work never edits a shared manifest.
Run them with `cargo <cmd> --manifest-path <dir>/Cargo.toml`. Phase 2 folds the
survivors into the root workspace.

## Spikes: evidence first

No timebox: a spike is proven or refuted on the merits. Each `spikes/sNN-*/` holds:

- `README.md`: the question, the exact command, toolchain versions, the verdict
- `run.ps1`: the one command that reproduces the result
- `evidence/`: raw logs, tables, PNGs, traces

A refuted spike exercises its fallback far enough to prove the fallback works.

## Size budget

```
cargo xtask size [--features F] [--target T]
```

Builds `apps/hello` with `--profile dist` and compares it with `size-budget.toml`.
Exit 0 within budget, 1 over budget, 2 no entry for the target, 3 error.
CI also builds the `size-canary` feature and requires it to fail.

Toolchain versions: see `TOOLCHAIN.md`.

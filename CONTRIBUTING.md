# Contributing to uno-rust

Thanks for looking at this project. It is a port with one non-negotiable goal —
**WinUI behavioural fidelity** — and that goal dictates everything below: how the
code is written, how it is tested, and what a contribution has to include.

## What this project is

A Rust reimplementation of the WinUI/Uno UI framework: the object model,
templates, visual states, layout, input, text and the Fluent theme, rendering
through Skia. It is **not** a Rust UI toolkit with WinUI-inspired APIs — the
point is that existing WinUI/Uno behaviour is reproduced exactly, verified by
ported tests and pixel-compared catalog pages.

## Setup

### Prerequisites

1. **Windows** is the primary platform (the golden-image pipeline and the live
   Win32 smoke tests assume it).
2. **Rust 1.100.1** — pinned in `rust-toolchain.toml`; rustup installs it
   automatically on first build. Clippy and rustfmt come with the pinned
   profile.
3. **Git LFS** — the golden reference PNGs and baseline artifacts are stored in
   LFS. Without it you get pointer files, not images:

   ```sh
   git lfs install
   git lfs pull
   ```

4. **Native Skia** — the port binds the libSkiaSharp C API (Skia m159), no Skia
   build needed. Materialize the pinned binaries:

   ```sh
   ./tools/fetch-skia.ps1
   ```

   Tests that load Skia explicitly accept `UNO_SKIA_LIB`; the fetch script and
   the test harness agree on the default location under `.cache/`.

### Build and run

```sh
cargo build --workspace          # everything compiles
cargo run -p catalog --release   # the Fluent control catalog
```

The catalog is the fastest way to see what exists: it renders the real Fluent
theme, supports themes and High Contrast, and every page doubles as a
golden-image test case.

### Test

```sh
cargo test --workspace           # 4,700+ tests, most ported from upstream
cargo xtask image-diff --all     # pixel-compare catalog pages against Uno references
```

## The porting rules

These are the rules that make the project work. A PR that ignores them cannot be
merged, however correct the code looks.

1. **One upstream file, one Rust file.** `NavigationView.cpp` maps to
   `navigation_view.rs`; `CheckBox.xaml` (the Fluent template) is ported into the
   theme crate with the same property values. Name and file layout follow
   upstream, so a reader can diff the port against the source.
2. **Port the tests with the code.** Upstream tests for a file are ported in the
   same change. A port without its tests is incomplete.
3. **No `todo!()`, no stubs.** `xtask stub-gate` fails the build on unported
   surface. If you cannot port something completely, port the part you can and
   leave the rest unstarted rather than faked.
4. **WinUI 3 C++ is the source of truth; Uno's C# is the behavioural guide.**
   When they disagree, WinUI wins; when the port must choose, record why.
   Cite upstream file paths (and line ranges where useful) in commit messages
   and tests.
5. **No new dependencies without discussion.** Every dependency ends up in the
   WASM binary; additions need a written justification in the PR.
6. **Binary size is a design input.** No per-type startup registration, thin
   generics over one non-generic core, function pointers over stored closures,
   optional subsystems behind Cargo features.
7. **The core stays host-agnostic.** No platform APIs below the host/ABI seam.
   `xtask core-purity` enforces this.

## The gates

Every change passes the same gates CI runs
([.github/workflows/ci.yml](.github/workflows/ci.yml)). Locally, the ones that
matter for most contributions:

```sh
cargo clippy --workspace --all-targets -- -D warnings   # zero warnings
cargo xtask stub-gate                                   # no stubbed surface
cargo xtask core-purity                                 # no platform leakage in the core
cargo xtask xaml-strict                                 # XAML port strictness
cargo xtask port-status --check                         # upstream coverage ledger
cargo test --workspace
```

If your change affects rendering: `cargo xtask image-diff --all` must pass with
frozen thresholds. **Never change a golden reference or a threshold to make a
comparison pass** — if rendering genuinely changed, the reference was wrong, and
that is a discussion, not a side effect. Same for the frozen provenance sidecars.

## Finding work

Planning lives in `.planning/` and is the source of truth for what is done and
what is next:

- [.planning/ROADMAP.md](.planning/ROADMAP.md) — the ten phases and their
  success criteria
- `.planning/phases/<phase>/` — reviewed plans and verification reports
- `xtask port-status` — a per-file ledger of upstream porting coverage

Good first contributions: port a not-yet-ported upstream test, close a fidelity
gap in a control's Fluent template, or port a small upstream file end-to-end
(code + tests + golden evidence). For anything larger — a new control, an ABI
change, a dependency — open an issue describing the upstream source files first.

## Commit and PR conventions

- **Conventional Commits** (`feat(text): …`, `fix(range): …`, `docs(08): …`),
  atomic: one logical change per commit, tests in the same commit as the code
  they exercise.
- PRs: describe the upstream source being ported (files, revision) and the
  evidence that the behaviour matches. Evidence is not optional — "it renders"
  is not fidelity; the goldens and ported tests are.

## A note on `.planning/`

The `.planning/` directory documents how the port is managed (phases, plans,
verification). It is versioned here so the project's history is auditable, but
framework contributions should not need to touch it.

## License

The repository is licensed under the [Apache License, Version 2.0](LICENSE) —
the same license as Uno Platform. WinUI 3's C++ sources are MIT; ported files
derive from both. See [NOTICE](NOTICE) for attributions, and do not copy code
from sources with incompatible terms.

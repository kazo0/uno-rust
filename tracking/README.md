# Port tracking (TOOL-01, TOOL-02)

Every Rust file ported from WinUI or Uno carries a header at the top of the file naming
the upstream sources it ports, the API-model type(s) it implements, and the upstream test
files that cover it. `cargo xtask port-status` reads those headers and enforces the gates
in CI (D-10).

## Per-file header

```rust
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DependencyObject.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//! Implements: Microsoft.UI.Xaml.DependencyObject
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs
```

- `//! Port of:` opens the header. One indented `//!   <repo>@<sha> <path>` line per upstream
  file ported (WinUI core and DXaml layers both, when both exist — D-08).
- `//! Implements: <qualified>[, <qualified>...]` lists the API-model types the file
  implements. Optional: internal ports with no API-model type omit it and the report shows `-`.
- `//! Tests: <repo>@<sha> <path>` lists the upstream test file(s) that cover the port.
  Optional: some upstream files have no unit tests.
- A file with no `//! Port of:` line is not a ported file and is ignored.

### Pins (D-13)

- WinUI pin: `winui@14364e6c` (`winui3/release/1.6-stable`).
- Uno pin: `uno@2644c82a6f`.

Any other cited SHA fails `--check` unless a file under `tracking/deviations/` lists the
Rust file path on a `files:` line. See `tracking/deviations/README.md`.

## Upstream test inventories

`tracking/upstream-tests/<repo>/<path>.json` holds the full test list of each cited upstream
test file, with one disposition per test. See `tracking/upstream-tests/README.md`.
An upstream test file is inventoried in full even when only some of its tests are ported:
every test needs a disposition, so nothing is silently dropped (D-09).

### Disposition vocabulary

| Disposition | Meaning |
|---|---|
| `ported` | The test has an equivalent Rust test of the mapped name (CamelCase -> `snake_case`) in the crate that owns the citing file, with a real assertion, and that test passes in the same `cargo test` run. |
| `awaiting:<phase-or-plan>:<reason>` | Deferred to a later phase or plan. Examples: `awaiting:phase3:host` for Uno tests that need a live window (D-09); `awaiting:phase4:binding` for binding/propagation tests; `awaiting:phase6:xaml` for XAML-backed name-scope tests. |
| `n/a:<reason>` | Does not apply to the Rust port. Example: `n/a:uno-only` for Uno-internal tests such as coercion (`When_CoerceValueCallback_*`), which WinUI has no equivalent for. |
| `undecided` | Not yet triaged. `--check` fails on `undecided`; the disposition must be chosen before merge. |

An empty reason (e.g. `awaiting:phase3:` or `n/a:`) and any unknown disposition fail
`--check`. `--check` also fails when a `ported` test has no Rust test of the mapped name in
the owning crate, asserts nothing, or is not `ok` in the test log. An `awaiting:<token>`
disposition fails when `<token>` names a plan that has completed (a `<token>-SUMMARY.md`
exists under `.planning/phases/`, or under `.planning/milestones/*-phases/` for a closed milestone): an awaiting disposition must not point at finished work —
port the test or re-disposition it with a reason grounded in the upstream body.

### Where XAML-page tests live

Upstream tests that need XAML-loaded pages (`XamlReader.Load`, page markup) or the Fluent theme
(`XamlControlsResources`, default templates) live in `crates/uno-theme-fluent/tests`, which can
depend on uno-xaml, uno-element, the Fluent theme and the headless host together. Load a page
with `support::load_page(xaml, size)` (or `support::load_page_wrapped`) from
`crates/uno-theme-fluent/tests/support/mod.rs`; see `tests/xaml_pages.rs`. uno-element's own
suite cannot load XAML (uno-xaml depends on uno-element).

## Running the tracker

```text
cargo xtask port-status                       # report only (runs the workspace tests for the passing column)
cargo xtask port-status --check               # CI gate: runs `cargo test --workspace --no-fail-fast` itself
cargo xtask port-status --check --test-log target/test.log   # CI gate against a captured test log
cargo xtask port-status --capture             # local only: read pinned WinUI/Uno blobs via git
cargo xtask port-status --capture --winui DIR --uno DIR      # override clone paths
```

`--capture` defaults to `X:/src/microsoft-ui-xaml` and `X:/src/uno`; `WINUI_REPO` and
`UNO_REPO` environment variables override the defaults, as do `--winui` and `--uno`.
It reads every cited path at the cited commit with `git show`/`git cat-file` (never the
working tree — Pitfall 1) and fails when a cited path does not exist at that commit.

`--check` reads only checked-in files (no WinUI or Uno clones in CI — Pitfall 8); it writes
`target/port-status/PORTING.json` (not checked in). Each row reports:

```text
file | members present/total | tests ported/total | ported passing/ported
```

- **members present**: for each `Implements:` type, a property counts when a citing file
  references its generated ID constant (`PROP_<TYPE>_<MEMBER>`) or defines
  `fn <snake_member>`; an event counts when `EVENT_<TYPE>_<MEMBER>` is referenced; a
  method/overridable counts when `fn <snake_member>` is defined. A type absent from
  `api/model/uno-api.json` prints a `not in model` warning (it becomes an error once the
  full model lands).
- **tests ported/total**: upstream tests with disposition `ported` over all inventoried tests.
- **ported passing/ported**: `ported` tests whose mapped Rust test is `ok` in the test log.

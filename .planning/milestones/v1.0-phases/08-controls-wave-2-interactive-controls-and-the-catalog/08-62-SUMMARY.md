---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 62
subsystem: catalog
tags: [fluent, dialog, keyboard, accessibility, visual-states, xaml]
requires:
  - phase: 08-49
    provides: Catalog shell, keyboard and reference checks
provides:
  - Page-owned dialog launcher and routed modal interaction coverage
  - Owner-aware visual state setters for single parenthesized attached properties
affects: [08-verification, 09-15]
actuals:
  tokens: 4546
  tasks: 2
  commits: 6
plan_head_before: 14abd6cd54587f9391b890371ea83f426356819b
plan_head_after: 3128f46e5a8a4fe82b4f5f651839ea40add249a5
tech-stack:
  added: []
  patterns: [page resource as NavigationView header, host input and Skia region assertions]
key-files:
  created: []
  modified:
    - apps/catalog/pages/FlyoutsDialogs.xaml
    - apps/catalog/src/shell.rs
    - apps/catalog/tests/catalog_pages.rs
    - crates/uno-element/src/visual_state_manager.rs
key-decisions:
  - "Resolve the named Button among the actual header children so both resource builders work."
  - "Use the existing animation property path resolver for owner-qualified attached setters."
requirements-completed: [CTRL-02, CTRL-03, A11Y-02]
coverage:
  - id: D1
    description: "Enter opens the live SampleDialog, its title and text render, and Escape restores the launcher"
    requirement: CTRL-02
    verification:
      - {kind: automated_ui, ref: "apps/catalog/tests/catalog_pages.rs#dialog::flyouts_dialog_keyboard", status: pass}
    human_judgment: false
  - id: D2
    description: "Space, forward and reverse modal focus, independent mouse hit targets, results and navigation"
    requirement: CTRL-03
    verification:
      - {kind: automated_ui, ref: "apps/catalog/tests/catalog_pages.rs#dialog::flyouts_dialog_modal_and_pointer", status: pass}
    human_judgment: false
  - id: D3
    description: "Named Invoke peer, visible focus, unclipped label and working launcher across nine settings"
    requirement: A11Y-02
    verification:
      - {kind: automated_ui, ref: "apps/catalog/tests/catalog_pages.rs#dialog::flyouts_dialog_header_settings", status: pass}
    human_judgment: false
duration: 20min
completed: 2026-12-20
status: complete
---

# Phase 08 plan 62 — FlyoutsDialogs interaction

The catalog header now presents **Show dialog** beside the family title. Its Click handler opens the current page's existing SampleDialog. Navigation replaces the header, and stale senders and duplicate opens are ignored. The page body and its two flyouts are unchanged.

## TDD and task commits

- **RED** `61ac9020` and `090aaaa2` added both tasks' tests before changing production code at `14abd6cd`. Each exact test in `cargo test --locked -p catalog --test catalog_pages dialog::flyouts_dialog_<suffix> -- --exact` ran once and failed with `ShowDialogButton in the live catalog header` (Cargo exit 101). The live tree lacked the button. All three Node TAP records wrapping the Rust commands passed GSD's `tdd-red-evidence` classifier.
- **GREEN** `c5408a25` added the page resource and shell wiring. The three tests passed. Visual inspection of actual Skia frames then showed Save under Don't save despite successful keyboard traversal.
- **RED** `bd07cfbf` added distinct bounds and a real Save mouse tap. The modal test failed with `dialog actions overlap: 377 + 93 > 377` (exit 101, `RED_EVIDENCE_OK`). Both buttons started at the same x coordinate.
- **GREEN** `7f56d5eb` fixed the owner lookup. All three tests passed and the rendered frame showed three separate choices. Host clicks at their transformed centers returned Primary, Secondary and None. Enter on Save returned Primary. Each cycle raised one Opened and one Closed and restored focus.
- **Compiled check** `3128f46e` fixed resource lookup and strengthened the assertions for body text, visible Tab changes, events and launcher clicks at every setting. All three tests passed on the runtime and temporary generated paths.

## Scope adjustment

The parent approved a change to `crates/uno-element/src/visual_state_manager.rs` after the overlap was reproduced. Fluent's AllVisible setter targets `SecondaryButton.(Grid.Column)`. Removing the owner made the resolver look for Column on Button. The shared resolver now retains the owner for a single parenthesized step, following WinUI `14364e6c` TargetPropertyPath.cpp:419–452. No template, reference, guard, policy, dependency or compiler changes.

## Compiled page check for 09-15

Generated and verified with the current compiler using the private target directory.

```sh
cargo run --locked -p uno-xamlc -- gen --xaml apps/catalog/pages/FlyoutsDialogs.xaml --out target/08-62-page
cargo run --locked -p uno-xamlc -- check --xaml apps/catalog/pages/FlyoutsDialogs.xaml --out target/08-62-page
```

For a local probe only, the shell included the generated module, installed `uno_theme_fluent::install_compiled(uno_theme_fluent::compiled::ALL)`, navigated to `generated::flyouts_dialogs::register()` and let its generated initializer populate the page. Other pages still loaded normally. The probe ran with the following command.

```sh
cargo test --locked -p catalog --features uno-theme-fluent/compiled --test catalog_pages flyouts_dialog_ -- --nocapture
```

All three initially failed at navigation because the generated resource registered `ShowDialogButton` on the child itself (`helpers::register_name(&obj3, "ShowDialogButton", &obj3)`). The loader registered it on the panel. Matching the child by type and Name and checking its actual parent on Click works on both. The Light 100% open popup PNG from Space matched byte for byte across both paths (SHA-256 `ec834ceec1b59411b43c73170d4604017bf604ca36c4e6b8307fa33e29043518`).

The temporary module and shell substitutions were removed. The feature flag alone enables the theme crate's compiled API. Once 09-15 supplies the catalog feature, repeat with `cargo test --locked -p catalog --features compiled --test catalog_pages flyouts_dialog_`.

## Verification

- `cargo build --locked -p catalog` passed. Strict `cargo clippy --locked -p <crate> --all-targets -- -D warnings` passed for catalog and uno-element.
- `cargo test --locked -p catalog --test catalog_pages --test catalog_a11y --test catalog_focus --test goldens_catalog` passed 20 + 8 + 2 + 11 tests.
- `cargo test --locked -p uno-element --test flyouts --test automation_tier2 --test state_change --test visual_state_manager` passed 40 + 4 + 6 + 38 tests.
- `cargo test --locked -p uno-theme-fluent --features compiled --test compiled_theme` passed 4 tests.
- The private target used two jobs, incremental compilation off, dev and test debug info off, test opt-level 1 and the requested SkiaSharp 4.159.0 DLL.

## Limitations and handoff

These checks use the real catalog shell and Skia raster output with synthetic host events. Physical Win32 input, the full workspace and CI gates, and the 84-image comparison remain with the parent. The compiled probe covered this generated page and the whole compiled theme. The full by-use catalog build belongs to 09-15. No shared planning state was edited.

## Self-check: PASSED

All four implementation and test files and the six local task commits are present. The staged scope excludes local captures, generated probe output and TDD records.

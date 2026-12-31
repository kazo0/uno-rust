---
phase: 14-text-keys-and-theme-animations
plan: 02
subsystem: xaml
tags: [xaml, platform-prefixes, uno-xamlc, webassembly]

requires: []
provides:
  - "PLATFORMS in uno-xaml: one row for each platform (target_os, prefix, profile)"
  - "PlatformProfile::Android and Ios, for_target_os, prefix, keeps; current() follows the target"
  - "uno-xamlc writes a folder for each platform that differs, and mod.rs picks one with cfg"
  - "uno-xamlc --profile android and ios; without the option the target decides"
  - "uno_diag_platform in diagnostic browser packages"
affects: [14-08, 14-09, 15-06, 28]

actuals:
  tokens: 34375
  tasks: 3
  commits: 8
  plan_head_before: d60063acbcf1042c706b2a604346650b47b0124f
  plan_head_after: 0ae2d247d5a585740b8ebbb73e46a01ea9f77581

tech-stack:
  added: []
  patterns:
    - "A XAML job has no fixed platform unless its tests need one"
    - "The compiler asks PlatformProfile::keeps for a prefix; no list of prefixes exists elsewhere"

key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/platforms/Platforms.xaml
    - crates/uno-xamlc/tests/fixtures/platforms/PlatformsOptOut.xaml
    - crates/uno-xamlc/tests/generated/platforms/
    - tracking/deviations/14-02-removed-prefix-warning.md
    - tracking/upstream-tests/uno/src/SourceGenerators/Uno.UI.SourceGenerators.Tests/XamlCodeGeneratorTests/Given_Parser.RemovedPrefixes.cs.json
  modified:
    - crates/uno-xaml/src/namespace.rs
    - crates/uno-xaml/src/parser.rs
    - crates/uno-xaml/tests/conditional.rs
    - crates/uno-xamlc/src/lib.rs
    - crates/uno-xamlc/src/main.rs
    - crates/uno-xamlc/src/coverage.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/theme/mod.rs
    - crates/uno-xamlc/src/theme/graph.rs
    - crates/uno-xamlc/src/theme/reachable.rs
    - crates/uno-xamlc/tests/build_modes.rs
    - crates/uno-xamlc/tests/emit_pages.rs
    - crates/uno-xamlc/tests/ir_equivalence.rs
    - tools/xtask/src/xaml_gen.rs
    - apps/catalog/src/browser.rs
    - tools/wasm/build.ps1
    - tools/wasm/scenarios/catalog.mjs

key-decisions:
  - "A platform shares the files of desktop when all files but the coverage report are equal"
  - "mod.rs has one module with a cfg_attr path for each platform, named with a capital letter, so no page can hide it"
  - "The two lists of prefixes for each platform are gone; one rule computes the answer from the table"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "The loader and the compiler use the XAML part of the platform that rustc builds for"
    verification:
      - kind: unit
        ref: "cargo test -p uno-xaml --test conditional"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-xamlc --test build_modes the_compiled_variants_show_what_the_loader_shows"
        status: pass
      - kind: e2e
        ref: "node tools/wasm/test.mjs catalog --case live --timeout-ms 1800000"
        status: pass
    human_judgment: false
  - id: D2
    description: "The files of pages without a platform prefix do not change"
    verification:
      - kind: integration
        ref: "cargo xtask xaml-gen && cargo xtask xaml-check, then git diff --exit-code"
        status: pass
    human_judgment: false

duration: 75 min
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 02: XAML parts for the platform that the app runs on Summary

**The target that rustc builds for now decides which XAML part with a platform prefix is used, in the loader and in pages that are compiled once and checked in; a real browser build shows the `wasm:` part.**

## Commits

| Commit | What |
| --- | --- |
| 426909c4 | test: a part with a platform prefix belongs to the target of the build (red) |
| 1f9b1afd | feat: the table, two new profiles, the inventory and the deviation |
| 2c77dc34 | test: a page has files for each platform that differs (red); `Job.profile` is optional |
| 3c498ba8 | feat: the compiler writes the variants |
| 0ed5d5b9 | refactor: compare the variants without a copy of their text |
| dde0d03e | test: the diagnostic export and the check in the browser |
| b96643fa | docs: this summary and two deferred items |
| 0ae2d247 | refactor: the whole path of `PlatformProfile::current()` in coverage.rs; the output is the same |

## What changed

- **One table.** `PLATFORMS` in namespace.rs has a row for `emscripten`, `android` and `ios`. Every other target is desktop. The prefix in the row is also the name for `--profile`, the label in the coverage report and the folder of the output.
- **The compiler** compiles for desktop first. When a platform prefix decided something, it compiles for the others too. Platforms whose files are equal to those of desktop share them; the others get a folder.
- **`mod.rs`** then only picks one folder with `cfg_attr(target_os = ..., path = ...)` and hands on its names.
- **An opted-out page** has `PlatformProfile::current()` in its code, unless the job has a fixed platform.
- **`check` and `generate`** look into the four folders of the platforms and into no other. `generate` removes old files of ours there, and the folder when it is empty.

## Acceptance criteria

| Criterion | Evidence |
| --- | --- |
| The mapping from target to platform is in one place | `PLATFORMS`; `for_target_os`, `prefix` and `keeps` read it |
| `win:` is left out on Windows and `not_win:` is kept | `every_target_keeps_the_parts_of_its_platform`, target `windows`, with both ways to declare the prefix |
| Files under apps/catalog/src/generated and crates/uno-theme-fluent/src/compiled are unchanged | `git diff --stat d60063ac` over both is empty; under crates/uno-xamlc/tests/generated only the new folder `platforms` was added |
| The test of the variants fails when the choice in `mod.rs` is swapped | `the_target_of_the_build_picks_the_checked_in_variant`: left `["Parts - wasm", "Wasm wasm -", "Everywhere everywhere -"]`, wanted the desktop parts |
| The browser check is red when `current()` answers desktop | `FAIL live.diagnostic.raster.platform_parts parts=6` (2: the loader has the desktop part; 4: the compiled page is right, because rustc picks it) |
| The Release package has no such export | `live.release.raster.no_test_exports` and `live.release.webgl.no_test_exports` pass |
| No folder of the output has a name from an input file | `a_page_without_a_platform_prefix_has_the_files_of_desktop`, last part: `wasm/Main.xaml` gives `desktop/main.rs` and `wasm/main.rs` |
| No golden, browser picture or Cargo.lock changed | `git diff --stat 967c93ac -- tests/golden tests/golden-browser tests/golden-browser-linux Cargo.lock` is empty |

## Red runs

| Test | Message before the change |
| --- | --- |
| conditional.rs | `error[E0599]: no variant, associated function, or constant named 'Android'`, the same for `Ios` and `for_target_os` |
| `every_target_keeps_the_parts_of_its_platform`, with a stub that says desktop for every target | `emscripten`, left `SkiaDesktop`, right `WebAssembly` |
| `when_current_conditional_prefixes_are_used`, with the same stub | `android`, left without and right with `"android:TextBlock"` |
| `only_the_platforms_that_differ_get_files_of_their_own` | left `([], [])`, right `(["desktop", "wasm"], ["emscripten"])` |
| `a_part_with_an_unknown_type_fails_for_the_platform_that_keeps_it` | the compile succeeds with the desktop files only |
| `an_opted_out_page_asks_for_the_platform_at_run_time` | the code has `PlatformProfile::SkiaDesktop` |
| `check_and_generate_know_the_folders_of_the_platforms` | `assertion failed: !out("main.rs").exists() && ...`: the files are still beside `mod.rs`, in no folder |
| `cli_compiles_for_one_platform_or_for_the_target_of_the_build`, with the old main.rs | exit code 2 for `--profile android` |
| The browser check, with `current()` forced to desktop | `parts=6`, wanted 5 |

Four of the five ported tests of Given_Parser.RemovedPrefixes.cs were green from the start: the port already treated the removed prefixes as Uno does. They check the content; the warning that Uno's tests check is the deviation.

## Checks

| Check | Result |
| --- | --- |
| Size of apps/hello | 6,963,200 bytes before the first change and 6,963,200 after; 0 of the 4 KB of this plan; limit 7,119,974 |
| `cargo test --workspace --no-fail-fast` | 6159 passed, 0 failed, 1 ignored (a doc example, there before) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0; namespace.rs 5/5 |
| xaml-check, stub-gate, core-purity, skia-gate | exit 0 |
| Browser scenario `catalog --case live` | `CATALOG_OK assertions=345`, raster and WebGL, `platform_parts parts=5` |
| `build.ps1 -Mode Adapter` | `ADAPTER_SMOKE_OK groups=5` on the console, `ADAPTER_OK 5` in target/wasm/evidence/adapter/adapter.log |

The last refactor of coverage.rs came after the workspace tests and the browser run. All suites of uno-xamlc, `xaml-check` and clippy for uno-xamlc and xtask ran again after it; the compiler is not in the browser package.

apps/hello has no XAML loader, so the size of the loader's change is not in this number.

## Deviations from Plan

**1. [Rule 3] More files than the plan lists.** `Job` is built in four more tests (markup.rs, templates.rs, xbind.rs, xbind_templates.rs), one word each. parser.rs asked for the two lists that are gone. theme/graph.rs and theme/reachable.rs now get the platform, so that a theme with platform parts would be selected for the right one.

**2. The capture of the inventory needed help.** `port-status --capture` stops at `Port of:` lines with more than one line range in four files of other plans. They were shortened for the one run and restored. The run also reordered 52 other inventories, with the same names and dispositions; they were restored too. Both are in deferred-items.md. The capture runs no tests.

**3. The first commit of Task 2 also makes `Job.profile` optional,** with desktop as the answer, because the tests cannot be built without it.

## Known limits

- An error in a part for another platform has the position of the part, and does not name the platform.
- Android and iOS variants are built and run by a test on the desktop. No Android or iOS target was built.
- The usage text of uno-xamlc lists the names of the platforms by hand.

## For later plans

- **14-08, 14-09:** nothing to generate again. `git diff` after `cargo xtask xaml-gen` stays empty for the catalog and the theme.
- **15-06:** `apps/catalog/src/browser.rs` got one block at its end, `tools/wasm/build.ps1` one entry at the end of `$DiagnosticExports`, `tools/wasm/scenarios/catalog.mjs` one check in `liveRun`.
- **28 and every new job:** `Job.profile` is an `Option`; use `None`. After a merge run `cargo xtask xaml-gen`, do not merge generated files by hand.
- **After a merge of another branch:** `Job { profile: PlatformProfile::... }` no longer compiles, and `included_prefixes` and `excluded_prefixes` are gone. `cargo check -p uno-xamlc -p xtask --all-targets` shows both.
- **New hosts:** one value in the enum `PlatformProfile` and one row in `PLATFORMS`. A build script that compiles XAML for one target passes `CARGO_CFG_TARGET_OS` to `for_target_os`.

## Self-Check: PASSED

The files of this summary exist and the commits are in the branch.

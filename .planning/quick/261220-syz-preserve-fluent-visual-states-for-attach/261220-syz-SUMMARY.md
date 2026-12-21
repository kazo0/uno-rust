---
phase: quick-261220-syz
plan: 01
subsystem: animation
tags: [fluent, visual-states, attached-properties]
plan_head_before: 0840ecd5f58925a5e6efd8088201588fa31cc6cd
completed: 2026-12-20
status: complete
---

# Preserve Fluent visual states for attached property paths

Plan `547f075d`, regression coverage `bb3e2085`, production fix `991cb118`.

## Cause and repair

The isolated compiled-feature build reproduced the merged gate failures. The expanded Expander stayed at NormalOff. Both template backends reported unchanged targets for CheckedPointerOver and IndeterminatePointerOver on CheckBox.

08-62 correctly sent single parenthesized setters to the shared property path resolver to preserve the declaring owner of `SecondaryButton.(Grid.Column)`. The resolver shortened dotted names but kept the XAML prefix in `controls:AnimatedIcon`. That missed both the target type chain and the framework owner lookup. The focused regression passed for the plain icon owner and Button column, then failed for the prefixed icon with an empty state instead of PointerOverOn.

WinUI at `14364e6c` resolves xmlns prefixes through its service provider before parsing the target path (TargetPropertyPath.cpp lines 427–431 and 578–586). The Rust resolver receives a path string without that service. It now matches the local owner name after either a dot or a colon using the existing type lookup. This retains the existing limitation that short names cannot disambiguate custom types in different namespaces.

## Verification

Windows, private `target/quick-syz`, three jobs, incremental compilation and debug information disabled, test optimization level 1, SkiaSharp 4.159.0. All 152 selected tests passed.

- `cargo test --locked -p uno-theme-fluent --features compiled --test commands_fluent --test template_contract --no-fail-fast` passed 6 commands and 13 contracts, including the loader and compiled backends.
- `cargo test --locked -p uno-element --test visual_state_manager` passed 40 tests.
- `cargo test --locked -p catalog --test catalog_pages flyouts_dialog_` passed 3 tests, including separate pointer hits for all three modal actions, keyboard operation and header settings.
- `cargo test --locked -p uno-anim` passed 90 tests.
- `cargo build --locked -p uno-anim`, `cargo clippy --locked -p uno-anim --all-targets -- -D warnings` and `git diff --check` passed.

The parent owns the full merged gate and image comparison and requested no duplicate 84-image run here. Catalog input used the headless Windows test harness. No physical input or WebAssembly run. No shared planning, compiler, template, guard, dependency or reference changes.

---
phase: quick
plan: 261220-nye
subsystem: source-tracking
tags: [provenance, winui, uno]
requires: []
provides: [verified pinned source citations]
affects: [phase-09]
tech-stack:
  added: []
key-files:
  created: [261220-nye-PLAN.md, 261220-nye-SUMMARY.md]
  modified: [crates/uno-props/src/markup_service.rs, crates/uno-imaging/src/package_provider.rs, crates/uno-element/src/xy_focus/algorithm_helper.rs]
key-decisions:
  - Cite separate implementations for markup services and extension dispatch.
  - Expand both globs to all four matching files each.
duration: 4 min
completed: 2026-12-20
status: complete
---

# Quick 261220-nye · Correct stale pinned source citations

Replaced all 32 listed occurrences in 28 Rust files. The 41 replacement citations resolve to 38 distinct blobs. The two globs, geometry helpers and package lookup each span multiple files.

| Commit | Old → new | Evidence at the pins |
| --- | ---: | --- |
| `1d034b2` | 10 → 11 | WinUI's PropertyPath listener reconnects downstream steps and notifies its owner. BindingExpression detaches from target and source. Uno implements both ProvideValue overloads, GetService and the XAML exception constructors. |
| `a5a6e2f` | 17 → 22 | Generated navigation and tab properties implement accessors. StackPanel exposes snap points. XYFocus checks candidate eligibility and uses rectangle and polygon tests. Uno matches cursor values, peer behavior, list containers, chrome layers, ViewBox scaling and container event data. |
| `5809d77` | 4 → 4 | IsActive and adaptive threshold changes reevaluate triggers. CVisualStateManager2 calls RefreshAllAppliedPropertySetters on theme change. VisualStateManagerActuator implements the refresh for applied groups. |
| `e675072` | 1 → 4 | Uno's fallback entry points, coverage lookup, codepoint maps and Noto service supply the script fallback analogs. |

## Scope of the matches

- WinUI splits the missing MarkupExtension reference across behaviors. ParserServiceProvider supplies target, root and resolver services. XamlNativeRuntime calls ProvideValue with the context. Rust combines services in a trait and dispatches through a function pointer.
- Uno's XamlFilePathHelper resolves package paths and ResourceResolver registers and retrieves dictionary factories. No exact counterpart was found for Rust's ordered first-hit string and byte callbacks.
- RepeaterAutomationPeer.mux.cs filters realized peers and sorts by index. The plain partial only declares the class. Uno's container event args cover data and Handled. The existing WinUI references cover phased callbacks.
- Uno's XamlParseException supplies the exception type and message. The existing WinUI parser reference covers positions. The Rust font tests use bundled faces, while Uno's Noto service can fetch fonts.

## Verification

Git cat-file batch checks returned blobs for all 18 WinUI citations at `14364e6c` and 23 Uno citations at `2644c82a6f`. Reconstructing the 28 files from `361468f` with only the listed path substitutions reproduced every byte. All changed Rust lines were pinned source comments. Git diff --check passed. The parent owns integrated builds, tests and tracker capture.

## Self-Check: PASSED

Both quick documents exist and all four source commits are ancestors of HEAD.

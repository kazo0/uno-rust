---
phase: 04-styling-templating-animation-and-binding
plan: 15
subsystem: uno-styling / theme resources
tags: [gap-closure, CR-01, theme, visual-state]
requires: []
provides:
  - "AnimatedBinding.listener_token: the registry-issued theme listener token, used by clear_theme_resource_animated"
  - "theme_resource_setter_cycles_keep_actual_theme_listeners regression test"
affects: [RES-02, RES-05, SC2]
tech-stack:
  added: []
  patterns: ["store the token the registry returns; never unregister by a locally minted id"]
key-files:
  created: []
  modified:
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-element/tests/state_change.rs
decisions:
  - "CR-01 fixed in theme_resource.rs only; theming.rs token counter and listener API unchanged"
metrics:
  duration: ~15m
  completed: 2026-12-17
status: complete
actuals:
  tokens: 2200
  tasks: 2
  commits: 2
plan_head_before: 1807cfd5d622f9a03c6dd3e2ca207caa2124902c
plan_head_after: eb08677
---

# Phase 4 Plan 15: CR-01 animated ThemeResource listener token fix Summary

`clear_theme_resource_animated` now unregisters the theme listener by the token `theming::register_theme_changed_listener` returned (stored as `AnimatedBinding.listener_token`), not by the animated-binding ctx token. CR-01 is fixed in commit `eb08677`.

## Tasks

| Task | Name | Commit |
|------|------|--------|
| 1 (tracer) | RED regression test | `3c56e41` test(state-change): regression for ThemeResource setter listener tokens (CR-01) |
| 1 (tracer) | GREEN fix | `eb08677` fix(theme-resource): unregister the animated listener by its own token (CR-01) |
| 2 | Suites and gates | no changes needed |

## RED evidence (before the fix)

`cargo test -p uno-element --test state_change -- theme_resource_setter_cycles_keep_actual_theme_listeners --exact` on unfixed code:

```
panicked at crates\uno-element\tests\state_change.rs:551:9:
assertion `left == right` failed: part ActualTheme is Dark
  left: 1
 right: 2
test result: FAILED. 0 passed; 1 failed
```

The Active/Normal cycles had unregistered the part's own `ActualTheme` writer. After the fix the test passes (1 passed). The test sweeps the animated-token counter past a horizon token taken from the part's listener registry, so it does not depend on the fixture's token values.

## Task 2 results

- `cargo test -p uno-styling`: model_surface 4, resource_dictionary 33, resource_resolver 6, style 37, theme_resource 13 passed, 0 failed
- `cargo test -p uno-element --test theme_flip --test state_change --test strict_diagnostics`: theme_flip **46**, state_change **6**, strict_diagnostics **8** passed, 0 failed
- `cargo clippy -p uno-styling -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`: exit 0; `cargo xtask core-purity`: exit 0
- `git diff 279bbd5 -- crates/uno-props/src/theming.rs`: empty

## Deviations from Plan

None. The plan executed as written. The test's ActualThemeChanged handler pattern was copied locally from theme_flip.rs, as the plan asked.

## Known Stubs

None.

## Self-Check: PASSED

- crates/uno-styling/src/theme_resource.rs: FOUND (`listener_token` count 4)
- crates/uno-element/tests/state_change.rs: FOUND
- 3c56e41, eb08677: FOUND in HEAD history

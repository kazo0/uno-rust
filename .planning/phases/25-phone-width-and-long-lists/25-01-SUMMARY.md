---
phase: 25-phone-width-and-long-lists
plan: 01
subsystem: uno-props
status: complete
tags: [performance, namescope, catalog, ci, measurement]

requires: []
provides:
  - "A name registry whose cost grows with the number of controls, not with its square"
  - "The program page_open: the time to open each catalog page, and the check against the owner's number"
  - "page-open-budget.toml, without a number, and the nightly CI job page-open"
affects: [25-09]

actuals:
  tokens: 11094
  tasks: 3
  commits: 4
  plan_head_before: abe1d8ad4488b269373c594d145c511eea1161fd
  plan_head_after: 5316b6193ba76cdda405fb98d60e083ad48e9674

tech-stack:
  added: []
  patterns:
    - "A cost test counts work with a counter that exists only with debug_assertions; it reads no clock"
    - "What an example decides without a window is in a file of its own, which a test of the crate includes"

key-files:
  created:
    - crates/uno-element/tests/namescope_cost.rs
    - apps/catalog/examples/page_open/main.rs
    - apps/catalog/examples/page_open/budget.rs
    - apps/catalog/tests/page_open.rs
    - page-open-budget.toml
  modified:
    - crates/uno-props/src/namescope/name_scope_root.rs
    - crates/uno-props/src/namescope/mod.rs
    - .github/workflows/ci.yml

key-decisions:
  - "The shell is laid out before the clock starts, so the time is the one of the page, as in the research"
  - "Dead entries are dropped in place: they hold weak references only, so no code can run there"

requirements-completed: []
---

# Phase 25 Plan 01: The name registry sweeps rarely, and CI can see how long a page needs Summary

A page with four times the controls costs 4.2 times the work in the name registry (before: 16 times), and a nightly job prints the time of each catalog page and can fail as soon as the owner sets a number.

## What changed

**The registry.** A sweep runs only when an insert finds twice the entries that were alive after the last sweep, plus 64. Each other operation looks at its own entry and treats it as absent when its owner is dead. `name_of` passes dead tables over, `scope_count` still sweeps first.

**The program.** `cargo run --release -p catalog --example page_open -- --check` measures each page in seven fresh processes and compares the smallest time with `max_ms`. There is no number, so it says so and ends with 0.

**CI.** The new job `page-open (<os>)` runs on Windows and Linux, each night and on demand.

## The red runs

`namescope_cost` on the old registry, with only the counter added:

```text
visited entries: 1101500 for 100 controls, 17606000 for 400 controls
400 controls visit 17606000 entries, 100 controls visit 1101500
test four_times_the_controls_cost_about_four_times_the_work ... FAILED
test a_scope_of_a_dead_owner_is_not_found ... FAILED   (the sweep of each call removed the entries: 1 left, 5 expected)
test result: FAILED. 3 passed; 2 failed
```

After: `visited entries: 3904 for 100 controls, 16448 for 400 controls`, 5 passed.

The other three tests passed on the old code too, because it swept before each answer. To see that they can fail, each check of the new code was taken out once, and a test went red each time: the check in the table lookup, in `name_of`, of the member, in `remove_name_scope`, and the sweep itself.

`page_open` (test): red because `budget.rs` was not there (`couldn't find file ... budget.rs`), then 8 passed.

## The times

Smallest of 21 fresh starts, in ms, Windows PC, release, loader build. **Other builds ran on the PC.** Both programs ran in turn, three rounds of seven. "Before" is the same program with the registry of the start commit.

| Page | Before | Now | Research: before, now |
|------|-------:|----:|----------------------:|
| Buttons | 26.8 | 11.0 | 29, 16 |
| Toggles | 111.6 | 24.3 | 119, 37 |
| RangeProgress | 52.7 | 16.9 | 94, 24 |
| TextInput | 110.5 | 42.8 | 158, 67 |
| Lists | 73.1 | 24.7 | 127, 38 |
| Dropdowns | 39.5 | 15.3 | 45, 22 |
| FlyoutsDialogs | 23.7 | 10.4 | 41, 15 |
| CommandsLayout | 97.0 | 28.3 | 184, 38 |
| NavigationView | 105.6 | 29.1 | 155, 29 |
| TabView | 42.3 | 16.1 | 45, 16 |
| Settings | 44.5 | 14.0 | 44, 14 |

The allocations and the numbers of elements are those of the research (Lists: 75,890 and 225), so both measured the same work. Before and after have the same count of allocations within 0.01 %.

The compiled build needs 10.3 to 43.0 ms, with a third fewer allocations (one table, under load). CI does not check it.

## Checks

| Check | Result |
|-------|--------|
| Tests of the workspace | 6,493 passed, 0 failed, 1 ignored (an old doc example) |
| `uno-theme-fluent` and `catalog`, both with `compiled` | 552 and 120 passed, 0 failed |
| clippy, Windows and Linux target | exit 0, both |
| port-status, stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | 83 goldens, 0 failed; 1 more not rendered in this run (`s01-scene.png`, as before) |
| The 84 candidates against those of the start commit | the same, byte for byte |
| `cargo xtask size` | 7,011,840 bytes before and after, growth 0 |
| `size-report --check` | exit 0 |
| `build.ps1 -Mode Adapter` | exit 0, `ADAPTER_SMOKE_OK groups=5`; the script itself requires the line `ADAPTER_OK 5` |
| `page_open` for `wasm32-unknown-emscripten` | `cargo check` exit 0 |
| `--check` without a number, with 0.001, with `max_ms = fast` | exit 0, 1 and 2 |
| Goldens, policies, `size-budget.toml`, Cargo.lock | no change |

- **Skipped:** `synthetic_touch_and_pen_streams_arrive_as_input_events` ran alone and printed `SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied`. The desktop session is disconnected.
- **Not checked:** the job `page-open` itself. The file is valid YAML with ten jobs, and the script of the canary step ran here with the same shell options; the rest needs a run on GitHub.

## The manual run after the push

Start `gh workflow run ci.yml --ref <branch>` (the input stays `none`). It starts the whole workflow; the two jobs to look at are `page-open (windows-latest)` and `page-open (ubuntu-latest)`. Each should be green, with:

- in the step "Time to open each page" and in the summary of the job: a table with 11 rows, from Buttons to Settings, then `no number set: the file has no max_ms, so nothing was compared`
- in the step "A small number must fail the check": `limit for the smallest time of each page: 0.001 ms` and 11 lines `over the limit: <page> took <n> ms, the limit is 0.001 ms`; the step is green because the program ended with 1
- an artifact `page-open-<os>` with the table

On a pull request the job is shown as skipped, like `size`. No required check changed.

## Deviations from Plan

**1. Dead entries are dropped while the registry is borrowed.** The plan asked to take them out first, because a released table may drop objects that call the registry again. It cannot: a table holds only names and weak references, and a link holds two weak references. The last weak reference only frees memory, because the value was dropped before. So the code of the start commit does not have this fault either. The reason is written at `prune_dead`.

**2. The shell is laid out before the clock starts.** The plan names the theme and the shell, but not this layout. Without it each page paid for the first layout of the shell too (Buttons: 110,036 allocations and not 33,147), and the numbers did not fit those of the research.

**3. No file in `tracking/deviations/`.** WinUI removes an entry in the destructor of the owner, we sweep; nothing can be seen from outside. The header of the file says it, as the plan asks.

## For the plans that follow

- After a large page closes, its dead entries stay until the next insert that is due for a sweep. They keep the memory of the dead objects (the object itself, not what it owned), at most about as many as were alive at the last sweep, plus 64.
- 25-09: the program is ready for a second table. Compare only tables of the same machine, best of several runs in turn.
- When the owner sets `max_ms`, the test `the_file_of_the_repo_can_be_read_and_has_no_number_yet` changes with it. From then on a page above the number makes the nightly run red, not a pull request.

## For the owner's list

- The number `max_ms` in `page-open-budget.toml`, after three nightly runs. Suggestion: three times the slowest page on the slower system, rounded up.

## Known Stubs

None. The missing number is a decision of the owner (D-02).

## Self-Check: PASSED

All created files exist. Commits 611f121a, d9c4ed37, d8cb5c36 and 5316b619 are in the history.

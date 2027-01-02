---
phase: 28-app-faults-that-end-or-hang-the-app
fixed_at: 2027-01-02
review_path: .planning/phases/28-app-faults-that-end-or-hang-the-app/28-REVIEW.md
iteration: 3
findings_in_scope: 6
fixed: 6
skipped: 0
status: fixed
---

# Phase 28 review fixes

The original review covered `37227b19`. The last code change here is `f71f90ed`. Each row links a finding to a change and a bounded regression. A separate security follow-up covers the last collection reset.

| Finding | Commit | Evidence |
|---|---|---|
| CR-01 | `6fd77031` | One round counter now covers both queues during a repeater flush. Alternating inserts and removes and mutually replacing layouts both hit the test cutoff before the fix. The control now reports once after releasing the flush, reconciles its items and processes the next edit. A finite 500-edit batch still drains. |
| CR-02 | `d0b81412` | An observer creating a new vector each time reached 320 calls. Vector notifications now enter the shared nesting guard. The regression checks recovery and a later independent edit. |
| CR-03 | `f880d30f`, `b58fb5f4`, `3b0d286c` | Nested listeners share a recovery budget. The queue coalesces changes to a waiting listener and allows later corrections once it has returned. See the two ordering tests below. |
| CR-04 | `37d5e8da` | Direct recursive raises through both the application slot and a subscriber reached 320 calls. Both routes now use the guard. The tests cover a raise inside the error report and a later independent exception. |
| WR-01 | `f02d8e3c` | Arrange and source resets use the layout that owns the initialized context until the deferred layout takes over. The regressions check both a held change and a source change followed by a layout change. |
| WR-02 | `aadde1bc` | The period and initial cap are computed once per stroke. A small multi-figure pattern with zero entries left nine steps instead of five before the fix. Endpoint traversal now consumes the shared budget from the first step. |

## Binding recovery

The four-listener test makes 500 writes per transfer. The earlier version called the leaf 11,972 times before the safety cutoff. It now makes 255 calls. A second test queues the leaf before its parent, which later corrects the leaf. Before `3b0d286c` the cached value stayed at 255 while the source reached 256. The test now checks equality, one report and fresh writes to all four sources.

## Security follow-up on T-28-23

An observer of a ListView's Items changed its source while the list copied the final Reset. The displayed list retained edit 250 and the source held edit 251. `8ec7d5e7` separated app observers from control listeners on ItemCollection. The public BindingSource route reproduced the same failure. `f71f90ed` distinguishes those registrations at the collection interface and routes indexer bindings and control listeners through the framework path.

Both routes now check realized containers, the repeater, the first indexer's value and the next independent edit. The source still delivers its final Reset. During the copy into Items only framework listeners run.

## Verification

The local logs under `target/` are build outputs. `28-recovery-red.log` records both follow-up failures. `28-recovery-indexer.log` records 100 passing debug tests across property paths, handler loops, direct handlers and registration checks.

The locked workspace build and all-target Clippy with warnings denied passed on the revised source. The release run covered all 40 original targets plus five more. `28-reviewed-focused.log` records 584 passes in 37 harnesses and `28-reviewed-extra.log` adds 216 in eight other harnesses. None were ignored or filtered. The plan, stub, core purity, Skia and strict XAML checks passed. Windows `hello` measured 7,050,240 bytes with 69,734 bytes left under the unchanged limit.

The full local workspace rerun started on `b58fb5f4` before the last two regressions were added. It excludes live pointer injection and still encounters unreadable Windows surfaces. CI must cover the new source without that exclusion. The Windows screen checks and the hands-on owner checklist remain open. T-28-36 still needs a decision about stack reserve and event cost.

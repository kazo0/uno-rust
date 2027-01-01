---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 02
subsystem: drawing
tags: [dashes, skia, effects, composition, dependents]

requires: []
provides:
  - "A dash array or an offset that is NaN or infinite gives a solid line"
  - "The walk to the end of a dashed line always ends"
  - "Numbers for effect programs in the size that Skia reads, checked before a filter is made"
  - "SkiaDrawingFactory::try_create_effect_filter, which says why there is no filter"
  - "A list of dependents that is as long as the number of living users"
affects: [28-06, 28-10]

actuals:
  tokens: 11053
  tasks: 3
  commits: 4
  plan_head_before: 087226e29e14a1754fafa801864e08e35de1963a
  plan_head_after: 810734206579a42afae6d275ce431ac3b74373aa

tech-stack:
  added: []
  patterns:
    - "A setter of uno-composition that replaces an object calls CompositionObject::release_dependent with the old object and with what the other slot of the same kind holds"

key-files:
  created:
    - crates/uno-gfx-skia/tests/dashes.rs
    - crates/uno-composition/tests/dependents.rs
    - tracking/deviations/28-02-dashes-that-are-not-finite.md
    - .planning/phases/28-app-faults-that-end-or-hang-the-app/deferred-items.md
  modified:
    - crates/uno-gfx-skia/src/skia_geometry_factory.rs
    - crates/uno-gfx-skia/src/skia_effect_filter.rs
    - crates/uno-gfx-skia/src/skia_drawing_factory.rs
    - crates/uno-gfx-skia/src/skia_handles.rs
    - crates/uno-gfx-skia/tests/effects.rs
    - crates/uno-composition/src/composition_object.rs
    - crates/uno-composition/src/composition_shape.rs
    - crates/uno-composition/src/composition_clip.rs
    - crates/uno-composition/src/sprite_visual.rs
    - crates/uno-composition/src/shape_visual.rs
    - crates/uno-composition/src/visual.rs

key-decisions:
  - "The walk over the dashes ends after 2,000,000 steps, not 1,000,000, because Skia itself draws up to 1,000,000 dashes and each is two steps"
  - "The reason of a failed effect comes through a new method; the trait method keeps its type, because the pinned test must stay unedited"

patterns-established: []

requirements: [OBJM-10]
requirements-completed: []

duration: about 200min, with the checks run twice
completed: 2027-01-01
status: complete
---

# Phase 28 Plan 02: Dashes, Effects and Dependents Summary

**Tiny, huge and not finite dashes come back at once, effect numbers have 4 bytes and a failed effect has a message, and a shared brush lists only the elements that live. One more way to hang the drawing with dashes was found; it is not repaired and needs a decision.**

OBJM-10 is not ticked; the orchestrator does that.

## Open: many dashes that overlap can still hang the drawing

The sentence "no dash array of an app can hang the drawing" is **not yet true**, so the `done` line of Task 1 and the success criterion of the plan about dashes are not met. The truths of the plan about tiny, huge and not finite dashes are met. The loop of CO-47 is repaired, but behind it there is a second cause that the research did not name.

When the cap of the dashes is not flat and differs from the cap at the end of the line, `cut_half_plane` cuts the last dash cap away. It gives the path of all dashes to Skia's `sk_pathop_op`. With a few thousand overlapping dashes this one call takes very long. Uno makes the same call (`SkiaGeometrySource2D.Stroke.cs:255, 288`). Measured with thickness 4, round dashes and a square end, debug build of the port, release build of Skia:

| Line | Dashes | Time |
|------|--------|------|
| 200 px, [0.1, 0.1] | 1,000 | 0.25 s in the call |
| 200 px, [0.02, 0.02] | 5,000 | 14.5 s in the call |
| 5,000 px, [0.2, 0.2] | 12,500 | 3.1 s in the call |
| 1,000 px, [0.03, 0.03] | 16,667 | not back after 60 s |
| The same lines with a round end | | less than 0.5 s |

The time does not grow evenly with the number: some larger numbers come back at once. So a limit cannot be read from the table, and Skia's own limit of 1,000,000 dashes does not help. Each repair changes pictures of such lines or needs a number that somebody chooses. That is why nothing was done. Options:

1. **No cut above a chosen number of dashes, for example 1,000 (recommended).** A few lines. Above the number the cap of the last dash stays: nothing extra shows under a square end, and at most half the thickness shows at a flat or triangular end. Pictures below the number stay as they are.
2. **Cut only the dashes that reach behind the end.** Right for every number of dashes, but more code. The pictures of ordinary dashes could move, and hundreds of dashes that lie over each other at the end would still be slow.
3. **Leave it as Uno has it**, and say in the phase's criterion that it covers tiny and not finite numbers only.

It is also in `deferred-items.md`.

## Commits

| Commit | What |
|--------|------|
| 81800873 | fix: dashes that are tiny or not finite (Task 1) |
| 2492bb09 | fix: effect numbers and the message (Task 2) |
| 9b447297 | fix: the list of dependents (Task 3) |
| 81073420 | fix: the browser build knows the new Skia function (Task 2, found by the adapter build) |

## Red runs

**Task 1**, `dashes.rs` on the base, each pattern with a limit of 5 s:

```
[1e-30, 1e-30] with offset 0 did not end within 5s
[1e-12, 0.0] with offset 0 did not end within 5s
[1.1754944e-38, 1.1754944e-38] with offset 0 did not end within 5s
[3.4028235e38, 3.4028235e38] with offset -1 did not end within 5s
[1e-6, 1e-6] with offset 0 did not end within 5s
[NaN, 2.0] with offset 0 is not the solid line
[2.0, inf] with offset 0 is not the solid line
[-inf, 2.0] with offset 0 is not the solid line
[4.0, 2.0] with offset NaN is not the solid line   (also inf and -inf)
```

The pattern of two very large numbers with a negative offset was not in the plan: their sum is infinite, so the walk began at minus infinity. Green: both tests together take 0.2 to 0.3 s.

**Task 2**, the unit tests of `skia_effect_filter.rs`:

```
bytes written, and bytes that Skia reads   left: 14  right: 28
Skia takes the numbers: NullHandle("sk_shader")
the message names the fault: "an effect shader failed to compile: "
```

`a_failed_effect_says_why` in `effects.rs` did not compile before, because the method did not exist.

**Task 3**, `dependents.rs`, the lengths of the lists:

```
("fill of a shape", 10000), ("stroke of a shape", 20000), ("brush of a sprite", 30000), ("geometry of a shape", 10000), ("geometry of a clip", 20000),
("clip of a visual", 10000), ("clip of the children of a visual", 20000), ("view box of a visual", 10000), ("shape of a visual", 10000)
replaced objects: 9999 entries in the old ones, for each of the eight setters
```

After the change the longest list has 1 entry and the old objects have 0. Without the check of the other slot, `a_brush_in_two_slots_stays_registered_until_the_last_one_lets_go` is red: the stroke keeps its old colour.

## Callers of `add_dependent`

| Caller | Replaces | Covered by |
|--------|----------|------------|
| `CompositionSpriteShape::set_geometry`, `set_fill_brush`, `set_stroke_brush` | yes | `users_that_are_gone_leave_the_list`, `a_replaced_object_forgets_its_user`, for fill and stroke also `a_brush_in_two_slots_...` |
| `CompositionGeometricClip::set_geometry` | yes | the first two |
| `SpriteVisual::set_brush` | yes | the first two |
| `Visual::set_clip`, `set_children_clip` | yes | the first two and `a_brush_in_two_slots_...` |
| `ShapeVisual::set_view_box` | yes | the first two and `the_same_object_stays_registered_and_none_unregisters` |
| `ShapeCollection::add` | no; `remove` and `clear` unregister since before | `users_that_are_gone_leave_the_list` |

## Ordinary dashes did not change

- `the_walk_over_ordinary_dashes_gives_what_it_gave` compares the walk with a copy of the old one for 1,000 patterns from a fixed seed, and checks that they reach each of the three results.
- Outside of the repository: the pixels of 1,000 patterns with each of the 64 combinations of start, end and dash cap, drawn with the base and with the change. The 64,000 check sums are the same.

## Checks

On 81073420, the last commit with code:

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast` | 6245 passed, 0 failed, 1 ignored (a documentation example in `control_template.rs`, as before) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the log, phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `image-diff --all` | 83 pictures pass, 0 failed; one more was not rendered in this run |
| `cargo test -p uno-theme-fluent --features compiled` | 540 passed, 0 failed |
| `cargo test -p catalog --features compiled` | 110 passed, 0 failed |
| `cargo xtask size` | passes, see below |
| `build.ps1 -Mode Adapter` | exit 0, `ADAPTER_OK 5` in adapter.log |
| The 84 and 65 (compiled) pictures against those of the base | all the same, byte for byte |
| `git diff --stat BASE -- tests image-diff-policy.toml size-budget.toml Cargo.lock` | empty |

BASE is 087226e2.

## Size

| State | Bytes |
|-------|-------|
| Before (BASE) | 6,970,368 |
| After | 6,971,904 (+1,536) |

`max_bytes` is 7,119,974 and did not change.

## Deviations from Plan

**1. The walk ends after 2,000,000 steps, not 1,000,000.** Skia draws up to 1,000,000 dashes, and a dash with its gap is two steps. With the smaller number a line that Skia still draws with dashes could get another end than today.

**2. [Rule 3] `crates/uno-gfx-skia/src/skia_handles.rs` changed by one line.** The browser build knows only the Skia functions that are listed there, and `sk_runtimeeffect_get_uniform_byte_size` was missing. The adapter build found it. The desktop checks the same list when it loads the library, and the function is in it.

**3. Some tests are inside the crate.** The walk and the writer of the numbers are private, so their tests are unit tests. They run with `cargo test -p uno-gfx-skia --lib`, which the commands of the plan do not name.

**4. `CompositionViewBox` has `composition_object()`** like the other types of the crate; the test needs it. `CompositionObject::dependents()` is hidden from the documentation.

**5. The "known colour" test draws through a shader, not a colour filter.** See the second finding.

**6. The key link `remove_dependent`.** The setters call `release_dependent`, which calls `remove_dependent`. So `composition_shape.rs` does not contain the name that the plan gives as the pattern.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: denial of service | crates/uno-gfx-skia/src/skia_geometry_factory.rs, `cut_half_plane` | A few thousand overlapping dashes with another cap at the end keep the drawing busy. Older than the plan and not in its register. T-28-07 covers only the walk, so it must not be read as closing this |

## Findings

1. The hang with overlapping dashes, at the top.
2. The four effects of D-09 need more than a new text. The port compiles them as shader programs, and this Skia makes no colour filter of a shader program even with numbers of the right size. They need `sk_runtimeeffect_make_for_color_filter`.
3. A line with flat dash caps and more than 1,000,000 dashes draws nothing; with other caps it is solid. This was so before, and it does not hang. It stayed, because each pattern has to look as it did.

## Notes for later plans

- A new setter in uno-composition that replaces an object calls `release_dependent`.
- The list is cleaned when somebody registers or unregisters, not when a user goes. After many users went, their entries stay until the next one comes.
- The reason of a failed effect can be read from `SkiaDrawingFactory`, not through `&dyn DrawingFactory`, which the acrylic brush has.

## Not checked

- The injection test for touch and pen was left out (`--skip synthetic_touch_and_pen_streams_arrive_as_input_events`), because the desktop session is disconnected.
- macOS, Linux and arm64: only CI can run them. Nothing in the tests depends on the platform, but the limit of 5 s for a pattern was only tried here.
- The browser scenarios were not run; the plan asks only for the adapter build.

## Self-Check: PASSED

The created files exist, and the four commits are in the branch. The open point at the top is no part of this line.

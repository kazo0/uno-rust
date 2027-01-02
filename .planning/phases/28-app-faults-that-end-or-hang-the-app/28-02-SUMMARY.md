---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 02
subsystem: drawing
tags: [dashes, skia, effects, composition, dependents]

requires: []
provides:
  - "A dash array or an offset that is NaN or infinite gives a solid line"
  - "The walk to the end of a dashed line always ends"
  - "The cut at the ends of a dashed stroke and the union of two such strokes have a limit, so many dashes do not hang the drawing"
  - "Numbers for effect programs in the size that Skia reads, checked before a filter is made"
  - "SkiaDrawingFactory::try_create_effect_filter, which says why there is no filter"
  - "A list of dependents that is as long as the number of living users"
affects: [28-06, 28-10]

actuals:
  tokens: 17535
  tasks: 3
  commits: 9
  plan_head_before: 087226e29e14a1754fafa801864e08e35de1963a
  plan_head_after: 455c1a0505655ddb929c4efc8340e2d78f4079a3

tech-stack:
  added: []
  patterns:
    - "A setter of uno-composition that replaces an object calls CompositionObject::release_dependent with the old object and with what the other slot of the same kind holds"

key-files:
  created:
    - crates/uno-gfx-skia/tests/dashes.rs
    - crates/uno-composition/tests/dependents.rs
    - tracking/deviations/28-02-dashes-that-are-not-finite.md
    - tracking/deviations/28-02-no-cut-of-many-dashes.md
    - tracking/deviations/28-02-dashes-too-fine-to-see.md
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
  - "Above a limit the dash cap at the end of a line is not cut away (decision of the coordinator); the limit looks at how the dashes lie over each other, because their number alone says little about the time"
  - "Dashes that are on average below a thousandth of the thickness give a solid line (not confirmed by the coordinator yet)"
  - "The reason of a failed effect comes through a new method; the trait method keeps its type, because the pinned test must stay unedited"

patterns-established: []

requirements: [OBJM-10]
requirements-completed: []

duration: about 200min, with the checks run twice
completed: 2027-01-01
status: complete
---

# Phase 28 Plan 02: Dashes, Effects and Dependents Summary

**Tiny, huge, not finite and very many dashes come back, effect numbers have 4 bytes and a failed effect has a message, and a shared brush lists only the elements that live.**

OBJM-10 is not ticked; the orchestrator does that.

## Many dashes that lie over each other

The loop of CO-47 was repaired first. Behind it was a second cause that the research did not name: when the cap of the dashes differs from the cap at the end of the line, `cut_half_plane` gives the path of all dashes to Skia's `sk_pathop_op`, and this call could take minutes. The coordinator chose to skip the cut above a limit. Uno makes the call at any number (`SkiaGeometrySource2D.Stroke.cs:255, 288`).

**The number of dashes is no usable limit.** Measured in a release build with a thickness of 4, one call, on a PC that also did other work ("not back in time" is 12 s for all four numbers together):

| Dashes | Stand apart | Round, overlap | Square, overlap |
|--------|-------------|----------------|-----------------|
| 100 | below 3 ms | up to 0.4 s | not back in time |
| 300 | 2 to 8 ms | up to 3.6 s | not back in time |
| 1,000 | 12 to 105 ms | not back in time | not back in time |
| 3,000 | 70 to 820 ms | not back in time | not back in time |

Triangular caps are harmless, because Skia draws them flat (1,000 dashes: 23 to 190 ms). Square ones are the worst: 25 square dashes that all lie over each other took 7.8 s. So a limit of 1,000 dashes would have kept the hang, and a limit of 20 would have changed ordinary lines. The port now looks at the boxes of the dashes and computes a cost: for each dash the cube of the number of boxes that it touches, and for dashes that stand apart the square of their number, divided by 120. Each of the two cuts of a line may cost 5,000. That is

- 774 dashes that stand apart,
- 185 dashes that each touch the next one,
- 8 dashes on one place.

With this limit 23,000 allowed calls on random curves, lines and zigzags were measured. Seven took 0.1 to 0.22 s, all others less. All cuts of one stroke share the limit, so more open figures in a path lower it. The worst sum found is a stroke of 100 figures: 0.2 s alone, 0.4 s while the PC was busy.

Above the limit the dash caps stay, and the caps of the line are drawn over them. The caps of Uno turn against the outlines of Skia's dashes, so over an uncut dash they would have made a hole. They turn the other way there. 6,048 strokes (14 shapes, all caps) were compared point by point with "dashes or cap": no difference.

**Other calls that get all dashes:**

| Call | State |
|------|-------|
| `combine(Union)` for a trim that goes over the end of a figure (`trimmed_stroke`) | Was a second hang. Now the same check; above the limit both paths go into one path. Slowest allowed union: 23 ms |
| The walk to the end, once for each figure | With tiny dashes on 20,000 figures it was a third hang. The 2,000,000 steps are now for all figures of a stroke |
| Filling the path, when it is drawn | See below |
| Skia's dasher, outline, bounds, transform, `fill_contains` | Linear. 1,000,000 px with [8, 8] (62,500 dashes): 58 ms to make, 19 ms to draw, 29 ms for a hit test. 500,000 dashes: up to 0.8 s to make |
| Hit test of a shape (`shape.rs`) | Uses the figure without dashes |

**Dashes that are too fine to see (second change of behaviour, not in the coordinator's list).** Skia also needs long to fill a path with dashes that are much finer than a pixel, when the line is thick: 1,000 px with thickness 200 and [0.01, 0.01] was not back after 30 s, with thickness 40 and [0.005, 0.005] it took 3 to 15 s, for each frame and with any cap. A pattern whose dashes and gaps are on average below a thousandth of the thickness now gives a solid line. With flat caps such a line was half transparent before, or gone when it had more than 1,000,000 dashes. This is commit 58476c84 and its own deviation record. To take it back: remove the condition on `total` in `get_stroke_fill_geometry`, the test `dashes_too_fine_to_see_give_a_solid_line` and the record.

**What is true now.** No dash array keeps the cut, the union or the walk busy. The time to draw is bounded for each length of line, not in all: the slowest 1,000 px found just above the limit are 1.2 s (thickness 0.7, 707,000 dashes) and 0.8 s (thickness 200, flat caps). A figure that goes over the screen many thousand times can still take long. Measured with the software target only.

## Commits

| Commit | What |
|--------|------|
| 81800873 | fix: dashes that are tiny or not finite (Task 1) |
| 2492bb09 | fix: effect numbers and the message (Task 2) |
| 9b447297 | fix: the list of dependents (Task 3) |
| 81073420 | fix: the browser build knows the new Skia function (Task 2, found by the adapter build) |
| 33ca3a70 | fix: the limit for the cut, the union and the walk (follow-up of Task 1) |
| 58476c84 | fix: dashes too fine to see (follow-up of Task 1) |
| 455c1a05 | test: an ordinary line keeps the cut; no change of behaviour |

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

**Follow-up of Task 1**, each case in a thread with a limit of 5 s, on the code before it. Both tests, for the cut and for the union, named all nine cases:

```
5,000 dashes on 200 px, 12,500 dashes on 5,000 px, 16,667 dashes on 1,000 px   (the three lines of the old table)
80 dashes of a thick line, 50,000 triangles, 62,500 dashes on a very long line,
2,000 figures, one dash that crosses itself, tiny dashes on 20,000 figures
```

Green: the three lines take 3, 5 and 6 ms, all nine below 50 ms.

- `a_cap_over_the_dashes_leaves_no_hole`, with caps that turn as in Uno: `no paint at [1008, 1009]`.
- `dashes_too_fine_to_see_give_a_solid_line`, before 58476c84: six patterns did not end within 5 s, and [0.0004, 0.0004] with flat caps was not the solid line.
- `an_ordinary_line_keeps_the_cut_at_its_end`, with a limit of 0: paint behind the end.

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
- Outside of the repository: the pixels of 1,000 random patterns on lines of 10 to 110 px with each of the 64 combinations of start, end and dash cap, thickness 4, drawn with the base and with the change. 63,666 of 64,000 are the same. **334 differ**; they belong to 12 patterns whose dashes lie over each other:

| Pattern (px, thickness 4) | Strokes that differ |
|---|---|
| [0.5] on two lines, [1] | 26, 24, 30 |
| [0.5, 0.5] on two lines, [1, 0.5] | 26, 24, 24 |
| [0.5, 0], [2, 0], [1, 0, 1, 0] | 45, 30, 30 |
| [1, 0, 0], [2.5, 0, 0], [3, 0.5, 0] | 27, 24, 24 |

Two things differ, both compared pixel by pixel. At the ends the dash cap is no longer cut away (at most 2 px). In the middle of the line the port now draws what the same pattern draws when no cut is needed (the same pixels for round and square caps, within 4 of 255 for triangles); before, Skia's call damaged the line there. With [2.5, 0, 0] and round dashes half of the line was missing. The 15 strokes with triangular dash caps differ only by such damage, by at most 34 of 255.

An ordinary pattern reaches the limit only on a long line. Thickness 1 with the array "1 1" and round or square dash caps: about 370 px. Dots "0 2" of thickness 1: about 1,550 px. There half a pixel of the dash cap shows behind a flat end.

## Checks

On 455c1a05, the last commit with code:

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast` | 6250 passed, 0 failed, 1 ignored (a documentation example in `control_template.rs`, as before) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| The same with `--target x86_64-unknown-linux-gnu` | clean |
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
| After the three tasks (81073420) | 6,971,904 (+1,536) |
| After the follow-up (455c1a05) | 6,974,976 (+4,608) |

`max_bytes` is 7,119,974 and did not change.

## Deviations from Plan

**1. The walk ends after 2,000,000 steps, not 1,000,000.** Skia draws up to 1,000,000 dashes, and a dash with its gap is two steps. With the smaller number a line that Skia still draws with dashes could get another end than today.

**2. The cut has a limit, and dashes too fine to see are solid.** See above, and the two deviation records.

**3. [Rule 3] `crates/uno-gfx-skia/src/skia_handles.rs` changed by one line.** The browser build knows only the Skia functions that are listed there, and `sk_runtimeeffect_get_uniform_byte_size` was missing. The adapter build found it. The desktop checks the same list when it loads the library, and the function is in it.

**4. Some tests are inside the crate.** The walk and the writer of the numbers are private, so their tests are unit tests. They run with `cargo test -p uno-gfx-skia --lib`, which the commands of the plan do not name.

**5. `CompositionViewBox` has `composition_object()`** like the other types of the crate; the test needs it. `CompositionObject::dependents()` is hidden from the documentation.

**6. The "known colour" test draws through a shader, not a colour filter.** See the second finding.

**7. The key link `remove_dependent`.** The setters call `release_dependent`, which calls `remove_dependent`. So `composition_shape.rs` does not contain the name that the plan gives as the pattern.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: denial of service | crates/uno-gfx-skia/src/skia_geometry_factory.rs | **T-28-07 (numbers of an app in the dash pattern) is mitigated in three places now:** the walk (one budget of 2,000,000 steps for a stroke), the calls of `sk_pathop_op` (`path_op_is_fast`) and the filling of very fine dashes (a solid line). The register names only the walk. What stays is the time for a very long figure on the screen, which an app can also have without dashes |

## Findings

1. The hang with overlapping dashes had three causes, not one (see the top). Uno has all of them.
2. The four effects of D-09 need more than a new text. The port compiles them as shader programs, and this Skia makes no colour filter of a shader program even with numbers of the right size. They need `sk_runtimeeffect_make_for_color_filter`.
3. A line with flat dash caps and more than 1,000,000 dashes draws nothing; with other caps it is solid. This stays for patterns that are not below a thousandth of the thickness, for example [8, 8] on 17,000,000 px.
4. When all caps are round or square and the line ends where a gap ends, Uno adds two caps there that turn against the dash before them. If they lie over it, a hole stays. The port draws the same hole.
5. When the cap of the dashes and the cap of the line are both triangles, the ends of the line have no triangle, because Uno adds a cap only when the two differ and Skia knows no triangle. The port does the same.

## Notes for later plans

- A new setter in uno-composition that replaces an object calls `release_dependent`.
- The list is cleaned when somebody registers or unregisters, not when a user goes. After many users went, their entries stay until the next one comes.
- The reason of a failed effect can be read from `SkiaDrawingFactory`, not through `&dyn DrawingFactory`, which the acrylic brush has.

## Not checked

- The injection test for touch and pen was left out (`--skip synthetic_touch_and_pen_streams_arrive_as_input_events`), because the desktop session is disconnected.
- macOS, Linux and arm64: only CI can run them. Nothing in the tests depends on the platform, but the limit of 5 s for a pattern was only tried here.
- The browser scenarios were not run; the plan asks only for the adapter build.

## Self-Check: PASSED

The created files exist, and the seven commits are in the branch.

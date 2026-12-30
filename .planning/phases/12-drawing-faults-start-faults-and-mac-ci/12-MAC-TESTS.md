# The two tests that failed on macOS: cause, decision, result

**Open decision:** none

Both tests now pass on macOS and on arm64 Linux. No failure with another cause is left in the logs.

## The runs

| | Before the repair | After the repair |
|---|---|---|
| CI run | [52654139617](https://github.com/kazo0/uno-rust/actions/runs/52654139617) | [52684202873](https://github.com/kazo0/uno-rust/actions/runs/52684202873) |
| Commit | `510e9ec6` | `bc44b1a0` |
| Jobs | 17 of 18 green, `tests (macos-26)` red | 18 of 18 green |
| `tests`, macOS arm64 | 5,934 passed, **2 failed**, 1 ignored | 5,940 passed, 0 failed, 1 ignored |
| `tests`, arm64 Linux | 5,936 passed, 0 failed, 1 ignored | 5,940 passed, 0 failed, 1 ignored |
| `tests`, x64 Linux | no log saved, job green | 5,940 passed, 0 failed, 1 ignored |
| `tests-compiled`, macOS and arm64 Linux | 496 passed, 0 failed, each | 496 passed, 0 failed, each |

The numbers are the sums of all `test result:` lines of a log. The ignored test is an example in a comment (`control_template.rs`, line 13).

**Two Macs.** The first diagnosis (12-MAC-FINDINGS.md) ran on an Apple M2 with macOS 27.2.1 and SkiaSharp 4.158.1. CI has macOS 26.7.3 on arm64
and the pinned SkiaSharp 4.159.0. Both gave the same two failures, with the same messages at the same lines.

## `ellipse_stroke_edge_does_not_bleed_fill` (uno-element, `shapes`)

**Message before, macOS** (`before/mac-tests.log`), at `crates/uno-element/tests/shapes.rs:347`:

```
assertion `left == right` failed: outer band pixel
  left: [245, 245, 245, 131]
 right: [245, 245, 245, 130]
```

**Before, arm64 Linux:** passed.

**Size of the difference:** 1 of 255 in alpha, at pixel x = 11, y = 21. On the M2 the next pixel was off too: (90,90,90,37), expected (92,92,92,36).
CI does not show that one, because the test stops at the first difference.

**Cause:** the software target always drew in BGRA. The native order of Skia on macOS is RGBA. Skia uses its older 8-bit blending code only for the
native order, so on macOS another code path with other rounding ran.

- Measured on the M2: with RGBA the same pixels are 130 and 36, as expected. A C program without Rust gives the same values.
- Measured in CI with 4.159.0: the native order is RGBA on macOS and BGRA on Linux. The test `target_has_the_native_order_of_the_library` passes on
  macOS, arm64 Linux and x64 Linux. The ellipse test passes on macOS since the target draws in RGBA.
- Conclusion: that the choice of the blending code is what changes the rounding. It comes from reading Skia's source and fits all measurements.

**Decision of the owner, 2026-12-29:** correct the cause. The software target uses Skia's native colour type, and the test stays as it is.

**Decision of the owner, 2026-12-30:** the browser keeps BGRA. In its native RGBA, 3 of its 65 software pages differ from the browser references by more
than the policy allows (12-10-SUMMARY.md).

**Repair:** `0aa743f9`. The test file did not change.

**Result:**

```
after/mac-tests.log, line 4659: test ellipse_stroke_edge_does_not_bleed_fill ... ok
after/arm-tests.log, line 4581: test ellipse_stroke_edge_does_not_bleed_fill ... ok
```

## `composition_underline_golden` (uno-host-headless, `text_input`)

**Message before, macOS** (`before/mac-tests.log`), at `crates/uno-host-headless/tests/text_input.rs:249` of commit `510e9ec6`:

```
the underline is present under the composition run only (left 18, ab ends 18)
```

**Before, arm64 Linux:** passed.

**Size of the difference:** one column. The underline started in column 18. The last ink of "ab" was in column 18 too, and the test wanted it in 17 or
earlier.

**Cause:** the test, not the drawing. The font smoothing of macOS makes the "b" slightly wider, and the test counted any alpha above 0 as ink. The
underline was in the right place.

- Measured on the M2: the outline of "b" ends at x = 17.936. Smoothing adds one pixel in column 18, with alpha 7 of 255. Without hinting that column is
  empty and the old test passes.
- Calculated: the underline starts at x = 18.8125, so in column 18. 12-MAC-FINDINGS.md says 18.816, the value before the text engine rounds each letter.
  Plan 12-10 corrected it.
- Conclusion: that the cause is the same with SkiaSharp 4.159.0. CI gives the same message with the same numbers, but the alpha of the pixel was not read
  there. The new test does not depend on it.

**Decision of the owner, 2026-12-29:** correct the test. It compares the start of the underline with the text advance, without a tolerance.

**Repair:** `7f96ccb4`. The test now checks the first and the last column of the underline exactly.

**Result:**

```
after/mac-tests.log, line 5870: test composition_underline_golden ... ok
after/arm-tests.log, line 5793: test composition_underline_golden ... ok
```

## Side effects of the repair

- Linux: the 299 pictures of the artifact `image-diff-ubuntu-latest` are byte-identical in the two runs. The orchestrator compared them.
- Windows: 85 pictures are byte-identical before and after (12-10-SUMMARY.md).
- No golden, reference, tolerance, policy or size budget changed.

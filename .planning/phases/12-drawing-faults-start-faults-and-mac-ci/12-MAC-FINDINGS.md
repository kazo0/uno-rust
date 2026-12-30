# The two tests that fail on the Mac: result of the separate task

Input for plan 12-09, which writes `12-MAC-TESTS.md`. Diagnosis only: nothing was fixed or changed.

**Run:** 2026-12-29, commit `b603eabb`, Apple M2, macOS 27.2.1, Rust 1.100.1. **SkiaSharp 4.158.1 and not the pinned 4.159.0**: no macOS copy of
4.159.0 was on the machine. 4.158.1 lacks only the `sk_mesh*` functions, which no test needed. CI must confirm the result with 4.159.0.

**Whole workspace:** 5846 passed, 2 failed, 1 ignored, in 15 min 55 s. No build failure. Only the two known tests fail.

Both causes were confirmed by a throwaway change of one setting that made the real test pass on that Mac. Neither comes from arm64, from floating
point in our Rust code, from the font or from underline metrics.

## `ellipse_stroke_edge_does_not_bleed_fill` (uno-element, `shapes`)

```
assertion `left == right` failed: outer band pixel
  left: [245, 245, 245, 131]
 right: [245, 245, 245, 130]
```

It failed 3 of 3 times, at `shapes.rs:347`. The next pixel would fail too: (90,90,90,37), expected (92,92,92,36).

**Cause:** our software target is always BGRA (`skia_software_target.rs`). The native 32-bit order of the macOS build of Skia is RGBA. Skia uses its
older 8-bit blending code only for the native order (`UseLegacyBlitter`), so on macOS another path with other rounding runs.

| Build and surface | Alpha at x = 11 / 12 |
|---|---|
| Expected, and the Windows reference | 130 / 36 |
| macOS arm64, BGRA (today) | 131 / 37 |
| macOS x86_64, BGRA | 132 / 38 |
| macOS arm64 and x86_64, RGBA | 130 / 36 |

`sk_colortype_get_default_8888` gives RGBA on macOS and BGRA in the Windows and Linux x64 builds. A C program without Rust gives the same pixels.

**Possible fixes:** the native colour type for the software target, with a conversion on readback; or 1 to 2 units of tolerance in the assertion; or
own expected values for macOS.

## `composition_underline_golden` (uno-host-headless, `text_input`)

```
the underline is present under the composition run only (left 18, ab ends 18)
```

It failed 3 of 3 times, at `text_input.rs:249`.

**Cause:** the font smoothing of macOS makes the "b" slightly wider, and the test counts any alpha above 0 as ink. The outline of "b" ends at
x = 17.936, so its last pixel should be column 17. Smoothing adds one pixel with alpha 7 of 255 in column 18. The underline correctly starts at
x = 18.816, in column 18. With hinting `NONE`, column 18 is empty and the test passes. Edging, colour order, arm64 or x86_64 make no difference.

**Possible fixes:** compare the start of the underline with the text advance and not with the edge of the ink; or ignore very faint alpha; or
hinting `NONE` on macOS, which changes all text there and departs from Uno.

**Confidence:** very high for 4.158.1, high for 4.159.0. Other values of `AppleFontSmoothing` were not tried.

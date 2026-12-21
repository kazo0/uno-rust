---
phase: quick-261220-s6a
plan: 01
subsystem: textblock
tags: [selection, high-contrast, grippers, skia]
plan_head_before: 82a8314916f570410c4dee96cbedc68d322d696c
completed: 2026-12-20
status: complete
---

# Resolve TextBlock selection and gripper contrast

Confirmed WR-05 and the selection portion of the Phase 08-43 deferred item. Plan `3a2a3dea` preceded the probe and implementation.

## Reproduction

Before modifying production code, a touch tap selected four 32 DIP capitals on a focused TextBlock with the committed fonts. I inspected software Skia frames at 1× and counted RGBA samples inside the selection, columns 25 through 94 and rows 15 through 39.

- With a white local highlight and white system Highlight and black HighlightText, all 1,750 pixels were opaque white. No letters were visible. Switching to navy Highlight and light blue HighlightText on the same Light base theme left all 1,750 white.
- Clearing the property in the second palette produced 1,268 ordinary blue pixels (`#FF0078D4`) and 285 white pixels in the sample, plus antialiasing. The handles retained blue rings (`#FF0078D7`) and white centers throughout.
- The automated probe failed on the original code because it found no black glyph pixels. The committed regression reads the frames directly and writes no files.

## Source and change

- WinUI `14364e6c`, `src/dxaml/xcp/core/text/common/TextSelectionManager.cpp` lines 1999–2007 and 2073–2085, overrides a local selection brush in high contrast. `core/dll/xcpcore.cpp` lines 1778, 1827 and 1995 resolve Window, Highlight and HighlightText. `core/text/common/Gripper.cpp` lines 381–436 use opaque Highlight for both the stroke and pole.
- Uno `2644c82a6f`, `src/Uno.UI/UI/Xaml/Controls/TextBlock/TextSelectionManager.cs` lines 936–945 and 969–990, follows the same selection policy. The separate draw path in `TextBlock.cs` lines 1890–1895 and `Primitives/CaretWithStemAndThumb.cs` lines 55–74 explain the ordinary colors retained here.
- `d406d1d2` reuses the TextBlock system color resolver. The selection now reads the high contrast pair at paint time. Forced theme refreshes invalidate visible selection and update both popups' shared stroke and fill brushes in place. If either selection color is unavailable, use the default blue and white pair together. If Window is absent, use the selected foreground for the center.
- The regression checks exact selection, ring and center pixels, the collapsed stems' fill brushes and the original open popups through both palettes and a return to ordinary custom and default colors. UnicodeText already prioritizes highlighter foreground. No changes to caret behavior, opacity adjustment, shared tracking, goldens or image policy.

## Verification

Windows software SkiaSharp 4.159.0, private target `X:/src/uno-rust/target/quick-s6a`, two jobs, incremental compilation and debug information disabled, test optimization level 1.

- `cargo build --locked -p uno-element` passed.
- `cargo test --locked -p uno-element --test theme_flip --test text_input --quiet` passed 52 theme and 171 text input tests with no failures or ignored tests.
- `cargo clippy --locked -p uno-element --all-targets -- -D warnings` and `git diff --check` passed.

Verification used synthetic system settings and touch input on the Windows test root. Native OS interaction and WebAssembly were outside this run. The parent owns full workspace and image comparisons.

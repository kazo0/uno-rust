# 08-45 Lists golden hand-off

**Closed in [08-60](08-60-SUMMARY.md).** The measurements below describe the original captures. The reviewed Uno renderer generates three headers, and all five Lists comparisons pass.

08-49 owns the four failing pairs below. The shared palette fix belongs to 08-58.
The policy still uses T=4 and F=0.0001 across 737,280 pixels per image.
High contrast at 100% passes with 49 differences (0.0066%).

The ListView indicator and selected GridView border use the same accent shade.
The headless provider falls back to derive_system_color. In Light, Dark1 is RGB
(0, 96, 170) against (0, 90, 158). In Dark, Light2 is (102, 174, 229) against
(118, 185, 237). Recompare after the provider supplies the pinned palette.
The other differences are confined to antialiased GridView corners and, where
visible, 14 pixels at the top corners of the FlipView. Text aligns at all scales.

Pair | Root-cause file | Diagnosis | Closure
--- | --- | --- | ---
catalog-lists-dark-ts100-100.png | crates/uno-styling/src/framework_theming.rs | Derived Light2 on both selection marks, 421 pixels (0.0571%). | closed by 41fec493
catalog-lists-dark-ts200-100.png | crates/uno-styling/src/framework_theming.rs | Derived Light2 on both selection marks, 508 pixels (0.0689%). | closed by 41fec493
catalog-lists-light-ts100-100.png | crates/uno-styling/src/framework_theming.rs | Derived Dark1 on both selection marks, 422 pixels (0.0572%). | closed by 41fec493
catalog-lists-light-ts150-100.png | crates/uno-styling/src/framework_theming.rs | Derived Dark1 on both selection marks, 466 pixels (0.0632%). | closed by 41fec493

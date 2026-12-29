# Phase 4 — Deferred Items

Out-of-scope issues discovered during execution, not fixed by the discovering plan.

## From plan 04-06 (ANIM-02 animation types)

- **`cargo xtask port-status --capture` fails on pre-existing invalid upstream citations in
  unrelated files.** The tool validates every cited `Port of:`/`Tests:` path against the pinned
  commits before writing any inventory, and these citations do not exist at the pinned SHA:
  - `crates/uno-binding/src/property_path_listener.rs`: `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp` and `.h`
  - `crates/uno-binding/tests/property_path.rs`: same `.cpp`
  - `crates/uno-element/src/variable_sized_wrap_grid_occupancy_map.rs`: `winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.h:33-230`
  - `crates/uno-element/src/viewbox.rs`: `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Viewbox/Viewbox.cs` and `.Properties.cs`
  - `crates/uno-element/src/wrap_grid.rs`: `winui@14364e6c src/dxaml/xcp/dxaml/lib/WrapGrid_Partial.cpp:1249-1305`
  - `crates/uno-text/tests/corpus_metrics.rs`: `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs:1680-1708`
  - `crates/uno-text/tests/fonts.rs`: `uno@2644c82a6f src/Uno.UI.Composition.Drawing/FontFallback*.cs`
  - `crates/uno-props/src/diagnostics.rs`: `uno@2644c82a6f src/Uno.UI/UI/Xaml/VisualStateManager.cs (permissive missing state)`
  Workaround used by 04-06: the new inventories were generated with the same JSON format and
  the same `[TestMethod]` extractor; `--check --test-log` is clean. Fix the citations so
  `--capture` runs again.

- **`port-status` `members present/total` column only counts the last `Implements:` line of a
  file.** `parse_header` assigns `h.implements = list...` instead of extending, so a file that
  declares one `Implements:` per type reports only its last type's members (e.g.
  `key_frame.rs` reports 0/0). Coverage display only; no violations. Fix `parse_header` to
  extend.

- **`Given_ObjectAnimationUsingKeyFrames.cs` inventory captures 2 of 8 upstream rows.** The
  extractor stops at the first non-`[`/non-`//` line after `[TestMethod]`, so methods guarded
  by `#if RUNTIME_NATIVE_AOT` / `#if __SKIA__` between the attribute and the method signature
  are skipped. The ported Rust tests for the other six rows (`when_animate`, `when_stop`,
  `when_pause_resume`, `when_repeat_count`, `when_repeat_duration`, `when_repeat_forever`)
  exist in `crates/uno-anim/tests/key_frames.rs` but have no inventory row to mark `ported`.
  status: acknowledged

## From plan 04-07 (binding expressions and diagnostics)

- **38 binding rows in uno-props-cited inventories cannot be ported where they are cited.**
  `Given_DependencyProperty{,.ManualPropagation,.Propagation,.TypeDefaultValue,.Weak}.cs` are
  cited by `crates/uno-props/src/*.rs`, and `port-status` looks for a ported row's Rust test in
  the citing file's crate. uno-props sits below uno-binding, so those tests cannot use the
  binding engine there. They are dispositioned `awaiting:04-14:binding-host:...`. Fix options:
  a `[dev-dependencies] uno-binding` on uno-props (a dev-dependency cycle, which cargo allows)
  with the ports in `crates/uno-props/tests/`, or a citation in a uno-binding/uno-element test
  file plus removing these inventories from the uno-props headers.
- **BindingFailed message text is not WinUI's string table** (research A2): messages follow
  the `TEXT_BINDINGTRACE_*` shape but the resource strings were not located.
  status: acknowledged

## From plan 04-08 (styles, setters and default styles)

- **7 style rows in `Given_DependencyProperty.cs` cannot be marked `ported` where they are
  cited.** The inventory is cited by `crates/uno-props/src/*.rs` and
  `crates/uno-props/tests/*.rs`; `port-status` looks for a ported row's Rust test in the citing
  file's crate, and uno-props sits below uno-styling, so the tests cannot use `Style`/`Setter`
  there. They are dispositioned `awaiting:04-14:style-host-uno-props-citation`. The behaviours
  are covered by code-built ports in `crates/uno-element/tests/default_style.rs`
  (`when_set_style_property`, `when_set_style_multiple_property`,
  `when_set_style_property_precedence_in_context`,
  `when_set_style_property_precedence_in_context_no_local`,
  `when_set_style_property_from_callback_precedence_in_context_no_local`,
  `when_set_with_both_style_and_local_value`, `when_set_within_style_application`). The
  inventory is not cited from `default_style.rs` because citing it from uno-element would also
  require every other `ported` row of that inventory to exist in uno-element. Fix options are
  the same as the 04-07 binding-host note above.
- **`Given_StyleHelper.cs` rows are not applicable in Phase 4.** Both rows toggle Fluent/UWP
  style dictionaries (`XamlControlsResources`); Fluent `Generic.xaml` data is Phase 6 (RES-06).
  status: acknowledged

## From plan 04-14 (phase close: awaiting:04-14 rows resolved)

- **Structural citation rows (`Given_DependencyProperty*.cs`, 46 rows).** The 38 `binding-host`,
  7 `style-host-uno-props-citation` and 1 `template-host-uno-props-citation` rows cannot be
  `ported` where the inventory is cited (uno-props sits below uno-binding/uno-styling/uno-element).
  Re-dispositioned to `n/a:` with the citation-boundary reason: the 7 style rows are ported in
  `crates/uno-element/tests/default_style.rs` under the same test names; the template-host row is
  covered by `crates/uno-element/tests/state_change.rs` and `visual_state_manager.rs`; the binding
  rows' behaviours are covered across `crates/uno-binding/tests/*`. A future re-homing of the
  `Tests:` citation (or a uno-props dev-dependency on uno-binding) can make them `ported` again.
- **`cargo xtask size` is over the Phase 1 budget after Phase 4.** `hello` dist binary is
  4,011,008 bytes against `max_bytes = 3,801,088` (`delta +209,920`; Phase 3 D-20 measured
  3,735,552). The growth comes from the Phase 4 styling/templating/animation/binding crates
  linked through uno-element, not from the 04-14 test suites. Per the plan's prohibition the
  budget was NOT re-baselined; the owner should decide whether to record a justified
  `size-budget.toml` update (D-xx) or a size-trimming follow-up. Resolved by 04-17 (owner decision G-01): windows max_bytes raised to 4,011,008. G-01 extension (2026-12-17): raised to the post-fix measured 4,012,544.
- **`Given_ElementTheme.cs` (95 rows queued for the 04-14 theme suite).** 17 rows were ported in
  `crates/uno-element/tests/theme_flip.rs` (pure theme propagation, app/element flips, the
  ActualThemeChanged ordering row, and the handler-time ThemeResource resolution row); the rest
  are re-dispositioned with body-grounded reasons: `awaiting:phase6:xaml` (XamlReader trees),
  `awaiting:phase6:fluent-theme-resources` (Fluent default foreground styles),
  `awaiting:phase5:popups` (Popup/Flyout/MenuFlyout hosts), `awaiting:phase7:controls`
  (Button/ComboBox/CheckBox/Slider/NumberBox/TextBox/ToolTip) and two `n/a:` (Uno-only
  `IsThemeSetExplicitly` / `ActualElementTheme` APIs).
  status: acknowledged

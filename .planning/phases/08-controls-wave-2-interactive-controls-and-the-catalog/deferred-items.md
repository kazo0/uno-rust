# Phase 8 deferred items (out of scope for the plan that found them)

## Found by 08-03 (range family)

- **`cargo xtask port-status --capture` aborts on a pre-existing citation.**
  `crates/uno-binding/src/property_path_listener.rs` cites
  `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp` (and `.h`), which do not exist
  at 14364e6c, so the capture's path pre-check fails before any inventory is written. 08-03 wrote
  its six inventories with a byte-identical replica of `run_capture` (verified by re-running it on
  `Given_ToolTip.cs.json` with no diff). Owner: whoever fixes the uno-binding header (Phase 4/6).
- **XAML loader: `{StaticResource}` inside a template cannot see the template root's
  `Grid.Resources`.** The Fluent Slider template defines `SliderThumbStyle` in its root Grid's
  resources and its thumbs use `Style="{StaticResource SliderThumbStyle}"`; the loader reports
  "cannot find a resource with the key 'SliderThumbStyle'", so the Fluent Slider thumbs fall back
  to the generic Thumb style (still 18x18 from the template). Owner: uno-xaml (Phase 6 loader).
- **Storyboards do not realize `x:DeferLoadStrategy="Lazy"` targets.** WinUI realizes a deferred
  element a VisualState animation targets; here the timeline resolves the `ElementStub`, so the
  Fluent Slider `Disabled` storyboard (whose first animation targets the lazy
  `HeaderContentPresenter`) changes nothing. Owner: uno-anim / VSM (Phase 4).
- **The template-contract suite runs without a system settings provider**, so accent-derived
  brushes (`AccentFillColor*Brush` -> `SystemAccentColor*`) stay unresolved and state checks that
  differ only in accent brushes cannot pass (Slider's CommonStates). Owner: the suite (07-02) /
  CTRL-04; `range_fluent.rs` installs `FixedSystemSettings::light()` for its Slider state test.

kind: deferred-subsystem
files: crates/uno-element/src/buttons/check_box.rs, crates/uno-theme-fluent/tests/template_contract.rs
upstream: uno@2644c82a6f src/Uno.UI.FluentTheme/Resources/PriorityDefault/CheckBox_themeresources.xaml:605; winui@14364e6c src/dxaml/xcp/dxaml/lib/CheckBox_Partial.cpp:74-101
reason: The pinned Fluent CheckBox template's `CheckGlyph` is a `controls:AnimatedIcon`. AnimatedIcon is deferred to v2 (REND-05, `tracking/xaml-unknowns-baseline.txt`), so the corpus loader drops `DefaultCheckBoxStyle` as an entry with an unknown type, and a CheckBox under the Fluent theme gets no template. The CheckBox control, its peer and its states are ported and tested over a code-built template with the WinUI state names; `crates/uno-theme-fluent/tests/contract/CheckBox.json` is not checked in because the template-contract suite cannot apply a dropped style. The same drop affects every Fluent style with an AnimatedIcon element (DropDownButton, SplitButton, ...). Owner decision needed: promote a minimal AnimatedIcon (static fallback icon, no Lottie) into v1, or keep CheckBox unstyled under Fluent until v2.
evidence: `cargo test -p uno-theme-fluent --test template_contract` with a CheckBox contract fails "the Fluent template did not apply"; `uno_xaml::take_deferred_errors()` reports `cannot find a resource with the key 'DefaultCheckBoxStyle'` and `uno_theme_fluent::dropped_entries()` lists `unknown type 'controls:AnimatedIcon'` for the CheckBox template.

## Update 2026-12-19 (quick 261219-oaa): static AnimatedIcon v1 landed

Owner decision 2026-12-19 promoted a minimal static `AnimatedIcon` into v1: it renders its
`FallbackIconSource` through the existing icon-source path, stores the attached `State` and
propagates it from the nearest ancestor on load, and stores `MirroredWhenRightToLeft` only.
`DefaultCheckBoxStyle` now loads with a real `AnimatedIcon` `CheckGlyph` (its `animatedvisuals:`
source child is recorded as a deferred REND-05 unknown and skipped), so
`crates/uno-theme-fluent/tests/contract/CheckBox.json` is checked in and passing. The
`Given_ElementTheme` CheckBox rows now fail only on the storyboard `ThemeResource` theme walk
(they are `awaiting:08-21`), not on a dropped CheckBox style. Still deferred to v2 (REND-05):
`Source` / `IAnimatedVisualSource2`, `AnimatedIconSource`, the `animatedvisuals:*` visual
sources, `AnimatedVisualPlayer`, and state-transition animation.

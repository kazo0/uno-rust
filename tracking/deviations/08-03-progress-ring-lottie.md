kind: deferred-subsystem
files: crates/uno-element/src/range/progress_ring.rs
upstream: winui@14364e6c src/controls/dev/ProgressRing/ProgressRing.cpp:13
upstream: winui@14364e6c src/controls/dev/ProgressRing/ProgressRing.cpp:212
upstream: winui@14364e6c src/controls/dev/ProgressRing/ProgressRing.cpp:305
upstream: winui@14364e6c src/controls/dev/ProgressRing/ProgressRing.idl:28
upstream: uno@2644c82a6f src/Uno.UI.FluentTheme/Resources/PriorityDefault/ProgressRing.xaml:31
reason: WinUI's ProgressRing draws its ring with the `LottiePlayer` part, an `AnimatedVisualPlayer` playing the generated `ProgressRingDeterminate`/`ProgressRingIndeterminate` Lottie visuals (`SetAnimatedVisualPlayerSource`, `UpdateLottieProgress`, the Foreground/Background colour hooks, ProgressRing.cpp:54-140 and :212-325, and the preview `DeterminateSource`/`IndeterminateSource` properties, ProgressRing.idl:28-35). `AnimatedVisualPlayer` (Lottie) is REND-05, a v2 requirement, and is not in the API model; `tracking/xaml-unknowns-baseline.txt` lists `controls:AnimatedVisualPlayer` as deferred-v2. The ProgressRing control logic is ported (IsActive/IsIndeterminate states, AccessibilityView, the range coercion, TemplateSettings, the RangeValue peer), but the embedded Fluent ProgressRing style is dropped at load because its template names the unknown player, so the template-contract suite cannot apply it and no `crates/uno-theme-fluent/tests/contract/ProgressRing.json` is checked in until REND-05 lands. The Uno rows that need the player (`When_NoProgress_IsIndeterminate_Toggle`, `When_HalfProgress_IsIndeterminate_Toggle`, `When_Stretch_Fill`, `When_Foreground_Brush_Colour_Mutated`, `When_Background_Brush_Colour_Mutated`, `When_Custom_Source_Keeps_Its_Colours`) are `awaiting:v2:rend-05-lottie`.
evidence: crates/uno-element/tests/range.rs when_progress_ring_collapsed, when_sized_template_settings_follow_width, when_peer_class_name_is_fully_qualified, progress_ring_coerces_its_range, progress_ring_states_follow_is_active

## Update 2026-12-19 (quick 261219-oaa): static AnimatedIcon v1 landed

A minimal static `AnimatedIcon` (fallback icon rendering, attached `State` storage and ancestor
propagation, `MirroredWhenRightToLeft` stored only) is now in v1. ProgressRing is unaffected:
its Fluent template has no `AnimatedIcon` and draws with `controls:AnimatedVisualPlayer`, which
is still a deferred-v2 REND-05 unknown. `cargo xtask template-contract --extract ProgressRing`
cannot run because it looks for `src/dxaml/xcp/dxaml/lib/ProgressRing_Partial.cpp`, while
ProgressRing lives at `src/controls/dev/ProgressRing/ProgressRing.cpp` at the pin, and the
template's `LottiePlayer` is an unknown placeholder, so no `ProgressRing.json` contract is
checked in. `Source` / `IAnimatedVisualSource2`, `AnimatedIconSource`, `animatedvisuals:*`
sources, `AnimatedVisualPlayer` and state-transition animation stay deferred to v2 (REND-05).

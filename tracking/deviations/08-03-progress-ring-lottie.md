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

## Update 2026-12-20 (08-38): ring pixels excluded from the RangeProgress goldens

Orchestrator ruling (binding, owner away), recorded with the oracle side in
`tracking/deviations/08-31-catalog-oracle.md` (3): Uno draws both catalog ProgressRings through
`AnimatedVisualPlayer` and LottieGen code, `AnimatedVisualPlayer` stays v2 (REND-05), and the
port has no branch that draws a ring. So every `catalog-rangeprogress-*` golden excludes only the
pixels inside the two ring bounds (`RingDeterminate`, `RingIndeterminate`), which the oracle
computes at capture and records in the sidecar's `diagnostics`. There is no AVP port and no
fallback drawing in Rust.

- **The Fluent template now applies.** The earlier text above, which says the embedded ProgressRing
  style is dropped at load, is out of date. The theme loader turns the unknown
  `controls:AnimatedVisualPlayer` into a placeholder `ContentControl` with no content that keeps
  `x:Name="LottiePlayer"`. The implicit Fluent style therefore applies its template:
  `LayoutRoot` is a Grid, the `LottiePlayer` slot is there but holds no player and draws nothing,
  and `UpdateStates` moves through `CommonStates` `Inactive` / `DeterminateActive` / `Active`,
  with `Inactive` hiding `LayoutRoot`.
  Evidence: `crates/uno-theme-fluent/tests/range_fluent.rs`
  `fluent_progress_ring_template_contract_without_player`.
- **The excluded regions cover exactly the Rust rings.** For every RangeProgress sheet (Light,
  Dark and HighContrast, pointer-over, and text scale 150%), the Rust catalog lays out both rings
  within 1 px (scaled by DPI) of the oracle's recorded bounds. Evidence:
  `apps/catalog/tests/progress_ring_bounds.rs` `catalog_progress_ring_bounds_match_rust_layout`,
  plus `apps/catalog/tests/golden_sidecars.rs`, which checks that the excludes equal those
  bounds.
- **Not ported (open):** the Inactive setter `LottiePlayer.(AutomationProperties.AccessibilityView)
  = Raw` does not reach the placeholder slot, which keeps `Content` (2). It has no visible effect
  because the slot is not a player and has no peer content. The fix belongs to the VSM setter's
  attached-property target path, not to `progress_ring.rs`, which sets the ring's own
  AccessibilityView as WinUI does.
- `ProgressRing.json` is still not checked in. The template-contract suite needs every state to
  change something its path resolver can see, and `DeterminateActive` and `Active` are empty in
  the Fluent template. The `range_fluent.rs` test above asserts the parts and states instead.

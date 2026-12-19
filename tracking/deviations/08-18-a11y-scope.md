kind: behaviour
files: crates/uno-styling/src/framework_theming.rs, crates/uno-styling/src/resource_resolver.rs, crates/uno-host-win32/src/host.rs
upstream: uno@2644c82a6f src/Uno.UI.Runtime.Skia.Win32/Accessibility/Win32Accessibility.cs
reason: A11Y-02 in Phase 8 is the peer tree, keyboard-only catalog operation, high contrast and text scaling; the OS UI Automation provider bridge for the Win32 host (Uno's Win32 UIA bridge, about 5.5k lines, Win32 only) is deferred to v2 A11Y-03 with the other platform bridges (ARIA on WASM, AT-SPI, NSAccessibility). Without it, UIA clients (Narrator, Inspect, UIA test drivers) cannot see the Win32 catalog until v2.
evidence: plan 08-18 checkpoint:decision auto-selected `peer-tree-scope` (2026-12-19); REQUIREMENTS.md places platform accessibility bridges in v2 A11Y-03; no Phase 8 success criterion needs the OS bridge (SC2 and SC4 are checked through the peer tree, keyboard-only runs, theme/text-scale flips and headless tests).

# 08-18 A11Y-02 scope: OS UIA bridge deferred to v2 A11Y-03

## Decision

A11Y-02 (Phase 8) covers:

- the automation peer tree (Phase 7 D-04..D-06), walked from the window root in headless tests;
- keyboard-only operation of the control catalog (plan 08-21);
- high contrast: built-in system colors, provider override, HighContrast theme dictionaries
  updated in place at runtime (`framework_theming::notify_system_settings_changed`,
  `resource_resolver::update_system_color_and_brush_resources`);
- text scaling at runtime (`uno_text::set_text_scale_factor` + the text-scale invalidation walk).

The OS UIA provider and host bridge (`IRawElementProviderSimple` and friends on the Win32 host)
is **not** ported in Phase 8. It moves to v2 **A11Y-03** together with the WASM/Linux/macOS
bridges.

## Conflict resolved

Phase 7 D-05 said "the OS UIA host bridge is Phase 8", and 08-CONTEXT D-08 repeats that as
informational. REQUIREMENTS.md, which is the scope authority, puts every platform accessibility
bridge in v2 A11Y-03. This record supersedes the Phase 7 D-05 wording: the bridge is v2 work.
The peer model and the generated C ABI surface it would sit on are unchanged, so the move is
reversible: a later plan can add the Win32 bridge without touching the peer tree.

## Consequence

- No `uno_automation_*` exports and no UIA COM objects exist in v1.
- The catalog accessibility pass (08-21) checks keyboard operation, focus visuals, themes and
  text scale headlessly; it does not drive the app through UIA.

---
phase: quick-261220-pfs
plan: 01
type: execute
wave: 1
depends_on: []
files_modified: [.planning/quick/261220-pfs-isolate-the-navigationview-width-setter-/261220-pfs-SUMMARY.md]
autonomous: true
requirements: []
---

<objective>
Measure how the active ListSizeCompact width bindings affect the four NavigationView captures and distinguish that effect from remaining 08-60 pixel differences.
</objective>

<tasks>
<task type="auto">
  <name>Reproduce the pinned captures and isolate the two width setters</name>
  <action>Copy the 261220-p3n harness under ignored target/pfs. Compile only the probe against existing assemblies. Reproduce all four originals before running a separate control that reads each active width setter's own internal bound value, applies it at the state precedence and settles layout. Inspect both NavigationViews before and after.</action>
  <verify>Check decoded RGBA and parsed provenance against tracked pairs. Verify state, source, target, precedence and geometry. Measure full-frame and regional counts and bounds. Check copied Rust candidates against the supplied T4 counts before comparing with the control.</verify>
  <done>Commit the measurements, reproduction method and limitations in the matching summary. Leave tracked sources, references, shared state, external checkouts and existing assemblies untouched.</done>
</task>
</tasks>

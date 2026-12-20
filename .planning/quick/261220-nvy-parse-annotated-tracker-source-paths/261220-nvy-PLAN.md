---
phase: quick-261220-nvy
plan: 01
type: execute
wave: 1
depends_on: []
files_modified: [tools/xtask/src/port_status.rs]
autonomous: true
requirements: []
---

<objective>
Let port-status capture validate annotated Port of citations against the pinned upstream files.
</objective>

<tasks>
<task type="auto">
  <name>Recognize source notes and line references</name>
  <files>tools/xtask/src/port_status.rs</files>
  <action>Preserve literal paths and Tests references. Support parenthetical notes, including wrapped notes, and numeric line or range suffixes. Cover valid and invalid citations with Git fixtures.</action>
  <verify>Build and test xtask, run strict Clippy, capture against both pins in an ignored copy, compare inventories, and check the tracked data with the merged test log.</verify>
  <done>Annotated file references resolve, missing files still fail and the tracked headers and inventories stay unchanged. Record any independent capture errors or drift.</done>
</task>
</tasks>

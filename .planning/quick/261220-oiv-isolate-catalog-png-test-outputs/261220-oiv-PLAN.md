---
phase: quick-261220-oiv
plan: 01
type: execute
wave: 1
depends_on: []
files_modified: [apps/catalog/tests/goldens_catalog.rs]
autonomous: true
requirements: []
---

<objective>
Prevent the Buttons tracer and tiered matrix from truncating the same PNG during parallel tests.
</objective>

<tasks>
<task type="auto">
  <name>Write the shared Buttons candidate once per test process</name>
  <files>apps/catalog/tests/goldens_catalog.rs</files>
  <action>Identify the exact tracer case and synchronize only its PNG write. Keep both renders, independent assertions, canonical paths and all other matrix cases unchanged.</action>
  <verify>Build the test target, run the tracer and matrix separately, run them together and run the full target with default parallelism. Check the standalone PNG and all 65 candidate names and headers. Run strict Clippy.</verify>
  <done>Either test can produce the canonical Buttons PNG alone. Parallel readers see a completed file and the matrix retains every candidate.</done>
</task>
</tasks>

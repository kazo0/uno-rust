---
phase: quick-261220-pjf
plan: 01
type: execute
wave: 1
depends_on: []
files_modified: [crates/uno-element/src/text_editing/text_selection.rs, crates/uno-element/tests/text_input.rs, tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json]
autonomous: true
requirements: []
---

<objective>
Port the seven single-finger Given_TextBlock cases from quick 261220-ovl on b80fd57e. Use Uno 2644c82a6f and WinUI 14364e6c for selection and gripper behavior.
</objective>

<tasks>
<task type="auto">
  <name>Implement and test touch selection</name>
  <action>Dispatch real press, move and release input. Select a word, drag and tap the end thumb, disable selection and scroll handles out of view and back. Exercise both 300 DIP pans with wrapped text and check exact ranges, visibility and Skia paint.</action>
  <verify>Build uno-element, run the affected tests including mouse and menu regressions, strict Clippy and stub-gate.</verify>
  <done>Seven passing equivalents use single-contact input with actual scrolling and handle hit testing.</done>
</task>
<task type="auto">
  <name>Reconcile the nine missing inventory rows</name>
  <action>Compare the pinned blob and capture-2bcf3bf metadata. Mark passing ports and defer only the two ProtectedCursor cases to v2 per owner decision.</action>
  <verify>Check the exact inventory delta, diff whitespace and port-status against the parent merged-p26 log combined with fresh affected results.</verify>
  <done>Record results and local commits in the task summary. Leave shared planning state to integration.</done>
</task>
</tasks>

---
quick: 261220-syz
type: execute
base: 0840ecd5
---

# Preserve Fluent visual states for attached property paths

1. Reproduce the Expander and CheckBox failures from the merged gate with the locked compiled Fluent suite. Compare target resolution against c9546c62 and the 08-62 dialog evidence. Check the upstream path semantics.
2. Add focused regression coverage for the failing resolution mechanism and the attached Grid.Column case. Repair the shared production path while keeping existing tests and templates intact.
3. Run commands_fluent, template_contract on both backends, visual_state_manager and the catalog flyouts_dialog_ tests. Run image-diff --all with fresh private candidates if feasible. Record results, commit IDs and limitations in the quick summary.

Acceptance requires the expanded chevron to be NormalOn, both CheckBox pointer states to change their targets, and all three dialog actions to remain separately clickable. Keep reference images, guards, dependencies and shared planning files unchanged. The parent owns the merged workspace gate.

kind: behaviour
files: crates/uno-element/src/wrap_grid.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/WrapGrid_Partial.cpp
reason: LAYT-02 named the class. The owner deferred it to v2 as LAYT-11 on 2026-12-26.
evidence: `<WrapGrid/>` reports "type is not activatable".

# WrapGrid is not ported in milestone one

LAYT-02 named `WrapGrid`. Phase 3 D-21 moved the class to Phase 7, and no Phase 7 plan ported it. The owner deferred it to v2 as LAYT-11 on 2026-12-26.

- `<WrapGrid/>` reports "type is not activatable".
- `ItemsWrapGrid` covers items hosts, and `VariableSizedWrapGrid` covers panels.
- Uno has no tests for `WrapGrid` at `2644c82a6f`.
- `crates/uno-element/src/wrap_grid.rs` keeps the alignment helper that `VariableSizedWrapGrid` uses.

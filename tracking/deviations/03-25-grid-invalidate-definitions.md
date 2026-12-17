# Plan 03-25 Grid definition invalidation (B-CR-01)

kind: behaviour
files: crates/uno-element/src/grid.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/Grid.h.cs:278-284
reason: The port follows WinUI (winui@14364e6c src/dxaml/xcp/core/inc/Grid.h:215-218, src/dxaml/xcp/components/Collection/GridDefinitionCollections.cpp:19-75) and always invalidates measure on a definition change. Uno invalidates measure only when DEFINITIONS_CHANGED is newly set, which leaves the flag stuck after all definitions are removed (B-CR-01); the Grid is then never re-measured and arranges nothing after definitions are re-added.
evidence: `grid_relayouts_after_definitions_cleared_and_readded` and `grid_relayouts_on_height_change_after_readd` in crates/uno-element/tests/panels_grid.rs.

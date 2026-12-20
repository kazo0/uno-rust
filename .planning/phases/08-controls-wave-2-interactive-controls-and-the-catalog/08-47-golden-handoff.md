# 08-47 Lists golden hand-off

The five unmasked captures use the same XAML, source groups and items as the
catalog. Each sidecar records three groups, six ListViewItems and zero
ListViewHeaderItems in the grouped list. Uno's managed Skia layout leaves
group headers unimplemented at lines 187, 357 and 685. The Rust render has
three named headers. The headings and the items below them account for the
differences in the lower right (x >= 408, y >= 225). Counts below come from
the red pixels in the image-diff output. All comparisons used T=4, F=0.0001
and 737,280 pixels. No exclusions were added.

The four light and dark pairs also retain the 08-45 selection color difference
in `crates/uno-styling/src/framework_theming.rs`. High contrast has 63 pixels
outside the grouped area, within the per-image limit on their own.
08-60 should recompare after the shared palette work and resolve the
oracle limitation before the 08-49 gate. Preserve actual header generation.

Pair | Root-cause file | Diagnosis
--- | --- | ---
catalog-lists-dark-ts100-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift the item labels (2160 pixels). With selection and edges, 2595 differ (0.3520%).
catalog-lists-dark-ts200-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift scaled labels (6238 pixels). With selection and edges, 6774 differ (0.9188%).
catalog-lists-highcontrast-ts100-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift opaque row backgrounds and labels (64701 pixels). With edges, 64764 differ (8.7842%).
catalog-lists-light-ts100-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift the item labels (2160 pixels). With selection and edges, 2596 differ (0.3521%).
catalog-lists-light-ts150-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift scaled labels (4122 pixels). With selection and edges, 4602 differ (0.6242%).

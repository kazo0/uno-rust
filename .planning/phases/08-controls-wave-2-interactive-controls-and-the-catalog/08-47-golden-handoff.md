# 08-47 Lists golden hand-off

**Closed in [08-60](08-60-SUMMARY.md).** The measurements below describe the original captures. The reviewed Uno renderer generates three headers, and all five Lists comparisons pass.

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

## Independent check after 08-59

The 2026-12-20 run at `a5abbe9` reproduced all five pixel counts below.
The sample sets both a group style and a grouped collection view. WinUI
enables grouped layout under those conditions, generates each header, and
assigns the group object and its header template. See `winui@14364e6c`
under `src/dxaml/xcp/dxaml/lib/` in
`ModernCollectionBasePanel_CacheManager_Partial.cpp:135-153`,
`ModernCollectionBasePanel_Partial.cpp:1170-1193` and
`ItemsControl_Partial.cpp:2047-2062`.

At `uno@2644c82a6f`, `git grep -n 'GetGroupHeaderContainer(' 2644c82a6f -- src/Uno.UI`
finds the three declarations and no calls. The managed generator prepares
ordinary items in `src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelGenerator.managed.cs:115-125`.
Even the smallest measured difference in the grouped region alone exceeds
the current allowance of 73 pixels. Verify the header theme resources
separately against `generic.xaml`. Keep these rows open pending a verified
reference resolution or an explicit owner decision on the acceptance criteria.

## Comparisons

Pair | Root-cause file | Diagnosis | Closure
--- | --- | --- | ---
catalog-lists-dark-ts100-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift the item labels (2160 pixels). With selection and edges, 2595 differ (0.3520%). | closed by 41fec493
catalog-lists-dark-ts200-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift scaled labels (6238 pixels). With selection and edges, 6774 differ (0.9188%). | closed by 41fec493
catalog-lists-highcontrast-ts100-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift opaque row backgrounds and labels (64701 pixels). With edges, 64764 differ (8.7842%). | closed by 41fec493
catalog-lists-light-ts100-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift the item labels (2160 pixels). With selection and edges, 2596 differ (0.3521%). | closed by 41fec493
catalog-lists-light-ts150-100.png | uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs | Missing Uno headers shift scaled labels (4122 pixels). With selection and edges, 4602 differ (0.6242%). | closed by 41fec493

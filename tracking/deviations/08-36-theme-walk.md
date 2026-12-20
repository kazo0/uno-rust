kind: behaviour
files: crates/uno-props/src/text_formatting.rs, crates/uno-props/src/inherited_properties.rs, crates/uno-props/src/class_vtable.rs, crates/uno-props/src/expression.rs, crates/uno-styling/src/framework_theming.rs, crates/uno-styling/src/theme_resource.rs, crates/uno-styling/src/style.rs, crates/uno-anim/src/storyboard.rs, crates/uno-anim/src/timeline.rs, crates/uno-anim/src/parallel_timeline.rs, crates/uno-element/src/framework_element.rs, crates/uno-element/src/visual_state_manager.rs, crates/uno-xaml/src/object_writer.rs, crates/uno-xaml/src/markup_extensions.rs, crates/uno-binding/src/binding_expression.rs, apps/catalog/tests/catalog_a11y.rs, apps/catalog/tests/catalog_pages.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:3299-3520, src/dxaml/xcp/core/dll/xcpcore.cpp:7701-7805, src/dxaml/xcp/components/DependencyObject/Theming.cpp:165-399, src/dxaml/xcp/components/theming/ThemeResource.cpp:64-170, src/dxaml/xcp/core/animation/Timeline.cpp:654-700, src/dxaml/xcp/core/animation/animation.cpp:1030-1050, src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp:433-446, src/dxaml/xcp/dxaml/themes/generic.xaml
reason: 08-36 closes the engine half of verifier gap G4 (live HighContrast/Light/Dark switches left invisible text). Running the catalog accessibility pass without the blanket HighContrast KnownGap showed that the default text brush was only one of several causes; each cause found was ported where it lives instead of being worked around in the catalog.
evidence: crates/uno-element/tests/theme_flip.rs (live_high_contrast_switch_updates_default_text_foreground, requested_theme_subtree_freezes_its_own_default_text_foreground, checked_check_box_survives_light_dark_light, visual_state_setter_theme_resource_reresolves, theme_walk_lookup_miss_clears_stale_value); crates/uno-styling/tests/high_contrast.rs (navigation_view_pane_background_leaves_high_contrast_value); crates/uno-styling/tests/theme_resource.rs (style_and_built_in_style_theme_resources_both_reresolve); apps/catalog/tests/catalog_a11y.rs (themes_leave_no_invisible_text_on_any_page, no HighContrast gap); apps/catalog/tests/catalog_pages.rs (high_contrast_page_background_is_window_color).

# 08-36 theme walk: what was ported and what changed from the plan

## Ported (plan scope)

- **Default text brush refreeze.** `CCoreServices::NotifyThemeChange` runs
  `NotifyThemeChangedForInheritedProperties(theme, freeze = true)` on the visual root before the
  walk, and `CFrameworkElement::NotifyThemeChangedCore` does the same on every element with a
  `RequestedTheme`; clearing `RequestedTheme` unfreezes. The frozen `Foreground` is the
  `TextFormatting` slot at that level (`text_formatting::freeze_foreground`), the inherited walk
  stops at it, and every descendant whose effective Foreground changed is notified
  (`MarkInheritedPropertyDirty`), so a TextBlock re-lays out its baked run colours. The
  `GetDefaultTextBrush` lookup now also passes the high-contrast state.
- **Visual states survive a walk.** WinUI keeps the current state through two mechanisms, both
  ported: a filling state storyboard's animations request a tick for the pending theme change
  (`RequestTickForPendingThemeChange`) so they write their re-resolved key-frame values again,
  and `RefreshAllAppliedPropertySetters` re-applies the applied states' setters after the walk.
  The storyboards and key frames live in class data here, so the group collection and the
  storyboard forward the walk to them explicitly.
- **Lookup miss.** A `ThemeResource` the new theme does not define clears the value it wrote at
  its base level (and an animated setter's value) instead of keeping the previous theme's value;
  the reference stays attached.

## Found and fixed on the way (Rule 1/3, same gap)

- **Theme walk did not reach most control templates.** `children_of` read `for_each_child` only
  from the object's own class vtable; controls that do not set one (ToggleSwitch, TextBox,
  ComboBox, ...) kept their template subtree in the theme it was built in. It now resolves the
  slot through the base chain (`ClassVTable::find_for_each_child`), which also makes inherited
  property propagation reach those templates.
- **One ThemeResource reference per property.** An implicit style's and a built-in style's
  `{ThemeResource}` setters for the same property replaced each other in the expression map, so
  the effective (Style-level) value was never re-resolved. References of different base levels
  now chain; unapplying a style removes only its level (`clear_theme_resource_at`).
- **generic.xaml system brushes.** The Fluent HighContrast dictionaries alias
  `SystemControl*Brush` keys and a few control keys (`TextControlForegroundDisabled`,
  `TextControlHeaderForeground`, ...) that only WinUI's generic.xaml defines; they resolved to
  null, so control text had no brush in HighContrast. The 62 referenced `SystemControl*Brush`
  entries and 27 control aliases are ported as the built-in system-dictionary fallback (after
  every app dictionary misses, as Uno does), and XAML `StaticResource` aliases fall back to it
  too. The SplitView template contract's two expected-unresolved framework keys now resolve.
- **Binding TargetNullValue/FallbackValue ThemeResources.** `{ThemeResource}` inside a Binding
  (the ComboBox `PlaceholderTextBlock`) was a one-shot value; it is now a live reference on the
  Binding object that the binding expression re-resolves on a walk
  (`RefreshExpressionsOnThemeChange`).

## Task 3: the HighContrast page background (plan premise corrected)

The 08-20 note said the Uno HighContrast reference paints the page/ScrollViewer background
`SystemColorWindowColor`. The committed references do not: the empty page area of every
`catalog-*-highcontrast-*` reference is transparent (94-99% of pixels on most pages), and the
opaque black pixels start at the StackPanel margin (24, 24) in per-text rectangles — the
TextBlock backplates. The bare catalog `Page` sets no `Background`, and the Rust side already
leaves it unpainted. What does resolve to the window colour is the page background brush:
`ApplicationPageBackgroundThemeBrush` in HighContrast is `{ThemeResource SystemColorWindowColor}`,
which `high_contrast_page_background_is_window_color` pins (and its live re-resolution both ways).
No engine change was needed for the page background. The remaining HighContrast golden
difference is the TextBlock backplate (`CTextBlock::RenderBackplateIfRequired`), recorded in
deferred-items for the HighContrast page plans.

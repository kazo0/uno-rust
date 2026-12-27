kind: behaviour
files: crates/uno-props/src/theming.rs, crates/uno-element/src/popup.rs, crates/uno-element/src/popup_root.rs, crates/uno-element/src/flyout_base.rs, crates/uno-element/src/tool_tip.rs, crates/uno-element/src/text_block.rs, crates/uno-props/src/text_formatting.rs, crates/uno-props/src/inherited_properties.rs, crates/uno-props/src/class_vtable.rs, crates/uno-props/src/expression.rs, crates/uno-styling/src/framework_theming.rs, crates/uno-styling/src/theme_resource.rs, crates/uno-styling/src/style.rs, crates/uno-anim/src/animation.rs, crates/uno-anim/src/storyboard.rs, crates/uno-anim/src/time_manager.rs, crates/uno-anim/src/timeline.rs, crates/uno-anim/src/parallel_timeline.rs, crates/uno-element/src/framework_element.rs, crates/uno-element/src/visual_state_manager.rs, crates/uno-xaml/src/object_writer.rs, crates/uno-xaml/src/markup_extensions.rs, crates/uno-binding/src/binding_expression.rs, apps/catalog/tests/catalog_a11y.rs, apps/catalog/tests/catalog_pages.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:3299-3520, src/dxaml/xcp/core/dll/xcpcore.cpp:7701-7805, src/dxaml/xcp/components/DependencyObject/Theming.cpp:165-399, src/dxaml/xcp/components/theming/ThemeResource.cpp:64-170, src/dxaml/xcp/core/animation/Timeline.cpp:654-700, src/dxaml/xcp/core/animation/animation.cpp:1030-1050, src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp:433-446, src/dxaml/xcp/dxaml/themes/generic.xaml
reason: 08-36 closes the engine half of verifier gap G4 (live HighContrast/Light/Dark switches left invisible text). Running the catalog accessibility pass without the blanket HighContrast KnownGap showed that the default text brush was only one of several causes; each cause found was ported where it lives instead of being worked around in the catalog.
evidence: crates/uno-element/tests/theme_flip.rs (live_high_contrast_switch_updates_default_text_foreground, requested_theme_subtree_freezes_its_own_default_text_foreground, checked_check_box_survives_light_dark_light, visual_state_setter_theme_resource_reresolves, theme_walk_lookup_miss_clears_stale_value); crates/uno-styling/tests/high_contrast.rs (navigation_view_pane_background_leaves_high_contrast_value); crates/uno-styling/tests/theme_resource.rs (style_and_built_in_style_theme_resources_both_reresolve); apps/catalog/tests/catalog_a11y.rs (themes_leave_no_invisible_text_on_any_page, no HighContrast gap); apps/catalog/tests/catalog_pages.rs (high_contrast_page_background_is_window_color). For the popups: apps/catalog/tests/popup_lifecycle.rs (an_open_popup_follows_the_theme, a_reopened_popup_matches_a_fresh_one, a_page_without_a_popup_follows_the_theme), crates/uno-element/tests/popup_theme.rs, apps/catalog/tests/compiled_popups.rs (popups_reopen_and_recolour_like_the_loader). For the animated brushes: crates/uno-theme-fluent/tests/brush_animations.rs, crates/uno-xamlc/tests/ported_events.rs (an_animated_themed_fill_of_a_compiled_page_survives_a_theme_change).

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

## Popups (added by 11-04)

The walk above starts at the content roots, and an open popup without a parent is not below one.

- **Open popups.** A theme, application or high-contrast change first refreshes the open popups
  without a parent, by force, and then the roots (`CPopupRoot::NotifyThemeChanged`,
  Popup.cpp:5284-5318; xcpcore.cpp:7752-7757). A popup with a parent hears it from the parent.
- **Popups that open later.** Once the theme or the settings have ever changed, a popup without a
  parent is refreshed as it opens (`CompleteAdditionToOpenPopupList`, Popup.cpp:4243-4247). WinUI
  does this after the child entered the tree, the port before it, so that the content is notified
  once.
- **The theme of the owner.** A flyout, a menu, a sub-menu and a tooltip take the nearest
  `RequestedTheme` above their owner when they open, and follow its `ActualThemeChanged` while
  they are open (`popup::forward_requested_theme`). WinUI does the second part for flyouts only;
  for tooltips the port follows Uno, and for sub-menus it is the choice of 11-04.
- **No walk through properties into live elements.** The page does not write its theme over the
  content of an open flyout (Theming.cpp:215-226, 246-252).
- **Default text.** The first switch to high contrast left text with a default `Foreground` in the
  old colour, because the frozen brush already read the new value. A TextBlock now also listens
  for the walk and draws again.

What differs from WinUI: a popup that was never notified and opens in a themed tree raises
`ActualThemeChanged` on its content once. A gap shared with WinUI: when the `RequestedTheme` of a
region changes but its actual theme does not, an open popup in it hears nothing until it opens
again.

## Animated brushes (added by quick task 261227-f75)

An animation of `(Shape.Fill).(SolidColorBrush.Color)` writes to a private copy of the brush. The
copy sits on the property, and the property keeps its theme or template expression, which writes a
new brush when the theme changes. The first tick after the change moves the animation to a copy of
that new brush (`animation::follow_replaced_brush`), so the animated color stays, as in WinUI and
Uno. A brush that the app sets is never replaced. What differs or is limited:

- **After the state is left.** The property follows the theme, because the expression is kept. By
  reading, WinUI's write of the copy clears the theme reference (`ClearThemeResource`,
  PropertySystem.cpp), so there the property keeps the color of the old theme.
- **`From` and `To`.** They are read again when the animation moves to the new brush. By reading,
  WinUI reads them only at begin, so a `{ThemeResource}` in them stays at the old theme until the
  next start. The Error and Paused states of ProgressBar would then keep the old theme's color.
- **Only a SolidColorBrush is copied.** WinUI also copies the other brushes and a transform on the
  first step of a path (xcpcore.cpp:2299-2354).
- **Name lookup.** A storyboard from XAML outside a template has the root of its document as its
  parent, on loaded and on compiled pages, and finds a `TargetName` there. One built in code has no
  parent and needs `Storyboard.SetTarget`.
- **A theme change that the storyboard does not hear.** When `RequestedTheme` changes on the
  animated element itself, or on an element between it and the one with the state groups, the walk
  does not reach the storyboard. The animated color is then lost until the state is entered again.
  A temporary test showed it. By reading, WinUI keeps the color.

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

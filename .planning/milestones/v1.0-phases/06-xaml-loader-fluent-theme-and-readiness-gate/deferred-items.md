# Phase 06 deferred items

Out-of-scope findings logged during execution. These were not fixed in the plan that found them.

## From 06-04

- `cargo xtask port-status --capture --uno X:/src/uno --winui X:/src/microsoft-ui-xaml` fails before it writes anything.
  - The cause is `crates/uno-binding/src/property_path_listener.rs`, which cites `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp`. That path does not exist at the WinUI pin.
  - This was already broken and is unrelated to 06-04. The seven inventories 06-04 edited already existed, and only their `disposition` fields changed.
  - `port-status --check` passes.
- `uno_imaging::ms_appx::percent_decode` refuses a valid `%XX` escape at the very end of a path (`index + 2 >= len` should be `>`). Escapes in the middle of a path are not affected.
  status: acknowledged

## From 06-05

- `cargo xtask port-status --check --test-log <log>` reports 2 violations that were already there at the 06-05 base, so 06-05 did not fix them:
  - `Given_Flyout.cs.json` `When_PlacementTarget_Binding`
  - `Given_MenuFlyout.cs.json` `When_MenuFlyout_DataContext_Changes_In_Opening`
  - Both are `awaiting:06-04`, and 06-04 is complete. They were added by `44e2e13` (phase 05). The two inventories 06-05 edits report no violations.
- A VisualState `Setter.Value` that is a `{Binding ...}` is applied as data, not as a live binding, and the same goes for `DoubleAnimation.To`. Two Given_VisualStateManager rows wait on this as `awaiting:phase7:xaml-binding-in-*`.
  status: acknowledged

## From 06-07

- The 06-04 `percent_decode` note was wrong. `index + 2 >= len` correctly refuses a truncated escape, and `ms-appx:///a%41` decodes to `aA`. Changing it to `>` would index out of bounds. A regression test now covers this: `ms_appx::tests::a_percent_escape_at_the_very_end_of_the_path_decodes`.
- `BitmapImage` still loads only through the asynchronous host `AssetLoader`, as D-18 requires. To show images embedded in the package, a host loader has to answer from `uno_imaging::package_provider::lookup_bytes`, which is what the 06-07 tests do. Fonts already read the package provider synchronously.
- The two `awaiting:06-04` flyout rows logged by 06-05 still fail `port-status --check`.
  status: acknowledged

## From 06-08

- `cargo xtask port-status --check --test-log <log>` reports 6 violations, none in inventories 06-08 edits (the `Given_Image` `When_Loaded_From_AppData_LocalFolder` row is now `ported` and reports none):
  - the 2 known `awaiting:06-04` flyout rows (`Given_Flyout`, `Given_MenuFlyout`);
  - 4 `Given_ResourceDictionary.cs.json` rows marked `awaiting:06-07` (`When_Created_From_Local_Source_In_Codebehind`, `..._Ensure_Lazy`, `When_External_Source_Miscased`, `When_Resource_In_Merged_Source_Xaml_Check_Source`). 06-07 is complete, so they need porting or a new disposition.
- (Resolved in 06-10) The C ABI's `UnoHostServices` mirror (`crates/uno-capi/src/host_contract.rs`) does not carry the Phase 6 `HostServices` slots yet: `uno_host_services_install` installs a first-version-sized table, so a C host's clipboard/launcher/app-data/display entries read as absent. 06-10 (C readiness gate) should append them and regenerate `uno_generic.h`.
- The Win32 clipboard (`CF_UNICODETEXT`) and `ShellExecuteW` launcher entries have no automated test; a unit test would change the developer's real clipboard or open a browser. The data-root and display entries are tested.
  status: acknowledged

## From 06-09

- `cargo xtask port-status --check --test-log <log>` reports 9 violations, none in the inventories 06-09 edits: the 6 already listed above, plus 3 `Given_Flyout.cs.json` rows marked `awaiting:06-08` (`When_AttachedFlyout_Popup_XamlRoot`, `When_Flyout_Popup_XamlRoot`, `When_Opening_XamlRootIsSet`) that went stale when 06-08 completed.
- The XAML front end trims every text run (`parser.rs` `collapse_whitespace`), so mixed inline content loses the spaces next to elements (`<Span>Where <Italic>did</Italic>` gives the Run "Where"), and `xml:space="preserve"` is not honoured. Three TextBlock rows wait on this as `awaiting:phase9:xaml-whitespace`.
- An unstyled control's `Foreground` has no default brush: WinUI's `CCoreServices::GetDefaultTextBrush` (`DefaultTextForegroundThemeBrush` from the theme resources, xcpcore.cpp:1740) and the theme-change refreeze (framework.cpp:3433) are not ported. `Given_ThemeResource.When_Theme_Changed_ContentControl` waits on it as `awaiting:phase7:default-text-brush`.
- WinUI framework theme resources that Uno defines outside `Uno.UI.FluentTheme` are not embedded (`ContentControlThemeFontFamily` is the one the Fluent Button style uses). Its `FontFamily` setter stays unresolved; the template-contract suite lists it in `framework_keys`.
- `crates/uno-element/src/popup.rs:803` and `popup_root.rs:343` compare a stored enum value with `ENUM_LIGHTDISMISSOVERLAYMODE_ON` (1573), which is the member id in the generated tables, not the value (`On` = 1). Code that sets `Popup::LIGHT_DISMISS_OVERLAY_ON` and code that compares it agree, but a value converted from XAML (`On` = 1) would not match. 06-09's Button uses local `CLICK_MODE_*` values for this reason.
- `cargo xtask size` on the 06-09 tree: see the 06-09 SUMMARY for the measured numbers against the base.
  status: acknowledged

## From 06-10

- `cargo xtask port-status --check --test-log <log>` reports 21 violations, all "names a completed plan", none in rows 06-10 owns (its two `awaiting:06-10` Given_ResourceDictionary rows are now `ported`): the 9 listed above, plus 12 rows marked `awaiting:06-09` that went stale when 06-09 completed (Given_MenuFlyout, Given_ToolTip, Given_ElementTheme flyout-theme rows, Given_ResourceDictionary `When_Enumerated_With_StaticResource_Alias` and `When_XamlControlsResources`, and others in the same report).
- The first frame of a window with Control content creates 7-8 thread-lifetime framework objects (style/theme resolution caches); a second identical frame creates none. The C readiness gate and its Rust counterpart therefore take the live-object baseline after one warm-up frame. Which caches these are was not identified.
- Foreign classes: callbacks set with `uno_class_set_callback` apply to instances created afterwards (each set re-registers a leaked vtable; `ponytail:` in `foreign_class.rs`). A foreign subclass of a foreign class that fills the same chained slot (`on_property_changed`, `validate_set`, `on_apply_template`, `on_enter_tree`, `on_created`) skips its foreign base's callback.
- `uno_create_foreign_bindable` values cross as null/F64/I32/BOOL/STRING only; an object-valued view-model property (a nested view-model) has no wire shape yet.
  status: acknowledged

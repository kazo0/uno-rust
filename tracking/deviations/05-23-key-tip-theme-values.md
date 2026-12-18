kind: default-value
files: crates/uno-element/src/key_tip_manager.rs
upstream: winui@14364e6c src/dxaml/xcp/core/input/KeyTipManager.cpp:943-975
upstream: winui@14364e6c src/dxaml/xcp/core/input/KeyTipManager.cpp:785-862
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:21
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:111
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:182
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:183
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:1010-1012
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:3946
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:4036
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:4107
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:4108
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:4936-4938
reason: WinUI's KeyTipManager resolves the seven KeyTip* theme values at show time through core->LookupThemeResource (VisualProperties::EnsureInitialized, KeyTipManager.cpp:943-975), so app overrides of those keys, HighContrast dictionary values and live theme switches are honoured. Phase 5 code does not consult theme dictionaries (D-11), so key_tip_manager.rs holds the values generic.xaml resolves to in the Light and Default dictionaries as constants selected by the owner's ActualTheme. HighContrast values and app overrides of the KeyTip* keys are not honoured. Phase 6 (XAML Loader, Fluent Theme and Readiness Gate; ROADMAP.md 06-09 "Fluent theme as XAML data - generic.xaml, *_themeresources.xaml, tokens") owns the theme-resource lookup that replaces these constants.
evidence: crates/uno-element/src/key_tip_manager.rs LIGHT_VISUAL_PROPERTIES/DEFAULT_VISUAL_PROPERTIES with the generic.xaml line citations for each key (Light: KeyTipForeground :4936 -> SystemControlBackgroundChromeWhiteBrush :4169 -> SystemChromeWhiteColor #FFFFFFFF :4148; KeyTipBackground :4937 -> SystemControlForegroundChromeGrayBrush :4200 -> SystemChromeGrayColor #FF767676 :4149; KeyTipBorderBrush :4938 -> SystemControlForegroundTransparentBrush :4203; BorderThemeThickness :4107 = 1; ThemePadding :4108 = 4; FontFamily :3946 = XamlAutoFontFamily; ContentThemeFontSize :4036 = 12. Default: :1010-1012, :244/:273/:276, :223/:224, :182, :183, :21, :111); crates/uno-element/tests/key_tips.rs tracer_display_mode_shows_key_tip_popup_beside_each_owner_and_exit_removes_them (Light background #FF767676) and dark_theme_owner_uses_default_dictionary_constants.

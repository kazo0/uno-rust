kind: behaviour
files: crates/uno-styling/src/application.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkApplication_Partial.cpp:984-991
reason: Setting Application.RequestedTheme at runtime is allowed and drives the theme walk, matching Uno; WinUI returns E_NOT_SUPPORTED once app.xaml has loaded. Owner decision D-13 (CONTEXT.md), used by success criterion 2's app-level flip test.
evidence: uno@2644c82a6f src/Uno.UI/UI/Xaml/Application.cs:200-330 (SetExplicitRequestedTheme) and :647 (OnRequestedThemeChanged) allow a runtime RequestedTheme set and force a full theme re-notification; winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkApplication_Partial.cpp:984-991 returns E_NOT_SUPPORTED when m_isRequestedThemeSettable is false. Tested by application_requested_theme_runtime_set in crates/uno-styling/tests/theme_resource.rs.

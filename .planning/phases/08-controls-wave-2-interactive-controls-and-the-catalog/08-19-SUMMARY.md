---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 19
subsystem: catalog app
status: complete
tags: [A11Y-02, catalog, xaml-pages, navigationview, frame, high-contrast, text-scale]
requires: [08-02, 08-03, 08-04, 08-05, 08-06, 08-07, 08-08, 08-09, 08-10, 08-11, 08-12, 08-13, 08-14, 08-15, 08-16, 08-17, 08-18]
provides:
  - apps/catalog workspace member (Win32 window + headless PNG mode, --page/--theme/--text-scale/--scale)
  - embedded pages/*.xaml table served as ms-appx:///catalog/pages/<Name>.xaml
  - one dynamic Page subclass per family (catalog.<Name>Page) for Frame.Navigate
  - NavigationView + Frame shell with a settings item
  - settings::apply (D-04) over uno_host_headless::apply_system_settings
  - eleven XAML pages and the catalog_pages suite (15 tests)
affects: [08-20, 08-21, phase-09 compiled catalog, phase-10 WASM catalog]
tech-stack:
  added: []
  patterns:
    - "Frame.Navigate(registered dynamic type) then Application.LoadComponent(page, uri) as InitializeComponent"
    - "get-only collection properties exposed through the class default_value hook"
key-files:
  created:
    - apps/catalog/Cargo.toml
    - apps/catalog/build.rs
    - apps/catalog/src/main.rs
    - apps/catalog/src/shell.rs
    - apps/catalog/src/settings.rs
    - apps/catalog/src/pages.rs
    - apps/catalog/pages/{Buttons,Toggles,RangeProgress,TextInput,Lists,Dropdowns,FlyoutsDialogs,CommandsLayout,NavigationView,TabView,Settings}.xaml
    - apps/catalog/tests/catalog_pages.rs
  modified:
    - Cargo.toml
    - crates/uno-props/src/theming.rs
    - crates/uno-props/src/lib.rs
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-element/src/content_control.rs
    - crates/uno-element/src/tabs/tab_view.rs
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/commands/command_bar.rs
    - crates/uno-element/src/menu_flyout.rs
    - crates/uno-element/src/menu_flyout_sub_item.rs
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md
decisions:
  - "The shell is code-built (shell.rs); pages are XAML. NavigationView SelectionChanged -> Frame.Navigate(type) -> LoadComponent(page, uri)."
  - "Settings use the host path uno_host_headless::apply_system_settings, the one the Win32 host calls on WM_SETTINGCHANGE; the catalog builds no second provider."
  - "Toggle controls moved from Buttons.xaml to Toggles.xaml so each family has one page; Buttons holds Button/RepeatButton/HyperlinkButton."
  - "Template contracts are checked only on page-authored controls (no templated parent): template parts wear their owner's style."
metrics:
  duration: ~3h
  completed: 2026-12-19
estimate:
  tokens: 140000
  tasks: 3
actuals:
  tokens: 17700
  tasks: 3
  commits: 6
plan_head_before: e4b5a9378459f94f3d06a83a380fa6c82552198a
plan_head_after: 41117fa86fa32357fc051e934bb3af2ad00ee3e0
---

# Phase 08 Plan 19: Catalog app, shell, settings and family pages Summary

`apps/catalog` is a Rust app with eleven plain-WinUI XAML pages. `build.rs` embeds the pages, and the Phase 6 loader loads them under the embedded Fluent theme. A NavigationView/Frame shell navigates to registered `Page` subclasses. Its settings page switches Light/Dark/HighContrast and 100/150/200% text scale through the same host path the Win32 host and the golden runner use. Every page loads headlessly, shows its control families and passes the template contracts of its page-authored controls.

## What was built

**Task 1 (7751e30), tracer.**
- `apps/catalog` joins the workspace members. It uses workspace crates only.
- `build.rs` writes a sorted `catalog/pages/<file>` -> `include_str!` table.
- `pages.rs`:
  - registers that table as a package provider (`ms-appx:///catalog/pages/...`);
  - registers `catalog.<Name>Page` through `register_type(.., TYPE_PAGE)`;
  - validates page names against the registry;
  - `load_into` runs `Application::load_component_into(page, uri)`.
- `shell.rs`:
  - installs Fluent and merges it into `Application.Resources`;
  - builds the NavigationView with one item per family (`Tag` = page name) and a `Frame` as its content;
  - on `SelectionChanged` it calls `Frame::navigate(frame, type)`, loads the XAML and sets the header.
- `main.rs` takes `--headless PATH`, `--scale`, `--page`, and runs the Win32 window otherwise.

**Task 2 (605f141).**
- `settings.rs` defines `CatalogSettings`. `apply()` builds a `FixedSystemSettings` (HighContrast uses Windows' High Contrast Black palette) and calls `uno_host_headless::apply_system_settings`. That call installs the provider, runs `notify_system_settings_changed` and then `set_text_scale_factor`.
- `Settings.xaml` holds radio buttons. `settings::wire` checks the ones that match the current settings and hooks their `Checked` events from shell code, so the page has no code-behind.
- `--theme` and `--text-scale` go through the same `apply`.

**Task 3 (41117fa).**
- Ten family pages with persistent states in markup: checked, indeterminate, disabled, error/paused, expanded/collapsed, empty, long text, selection.
- `FAMILIES` registers all of them, and the shell adds one item per family.
- `catalog_pages.rs` has 15 tests:
  - the tracer;
  - three settings tests;
  - eleven page tests. Each asserts the family's controls are present (button flyouts included), checks the CTRL-04 contract parts and states on every templated page-authored control that has a contract, and asserts the page is not blank.

## Verification

- `cargo test -p catalog --test catalog_pages`: 15 passed.
- `cargo test -p uno-element -p uno-theme-fluent -p uno-xaml --no-fail-fast`: all 114 test binaries pass, including `template_contract`. This ran after the last core change.
- `cargo test -p uno-props -p uno-styling`, `-p uno-host-headless` and `-p hello` pass.
- `cargo clippy -p catalog -p uno-element -p uno-props -p uno-styling --all-targets -- -D warnings` is clean.
- `cargo xtask stub-gate` and `cargo xtask core-purity` exit 0.
- Headless PNGs of Buttons, Lists, CommandsLayout and TabView were rendered and inspected.
- **Not done:** the Win32 window path (`catalog` with no `--headless`) builds but was not launched. HostConfig has no frame limit exposed through the catalog flags, and an interactive window would block the agent.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] HighContrast flips did not re-resolve theme references** (63b3b80)
- **Issue:** HighContrast keeps the Dark base theme, so the theme walk skipped every node and Dark -> HighContrast rendered identical pixels.
- **Fix:** Added `uno_props::notify_theme_changed_force_refresh`. `notify_system_settings_changed` now walks with it, as WinUI's `CCoreServices::NotifyThemeChange` does (`xcpcore.cpp:7745-7786`, `fForceRefresh = true`).

**2. [Rule 1 - Bug] Content inside SplitView never re-laid out, and the pane overlapped it** (0acbf60)
- **Issue:** SplitView's template hosts Content through `<Border Child="{TemplateBinding Content}"/>`. `sync_content_parent` kept SplitView as the content's parent, so measure invalidation went straight to SplitView and skipped the template path. As a result, text-scale changes and text edits inside a NavigationView never re-measured, and the content was laid out under the pane.
- **Fix:** A host now becomes the parent when the content's current parent is the host's templated parent, which is the case `validate_content` already allowed. Found while debugging the text-scale test.

**3. [Rule 3 - Blocking] Get-only collection properties read as Null** (de70934)
- **Issue:** `TabView.TabItems`, `NavigationView.MenuItems`/`FooterMenuItems`, `CommandBar.PrimaryCommands`/`SecondaryCommands`, `MenuFlyout.Items` and `MenuFlyoutSubItem.Items` live in class data, so XAML could not add items to them.
- **Fix:** Each class's `default_value` hook now returns its collection.

**4. [Rule 3 - Blocking] Loader gaps worked around with equivalent XAML**
- There is no string -> IconElement or string -> Uri conversion. The pages write `<X.Icon><SymbolIcon/></X.Icon>` and leave out `NavigateUri`.
- The API model has no ContentProperty for MenuFlyout, MenuFlyoutSubItem or SplitView. The pages use explicit property elements.
- All of these are logged in `deferred-items.md`. Fixing the API model needs an `overrides.json` regeneration batch, which collides across parallel plans.

**5. Settings item before layout**
- The NavigationView settings item is a template part. `shell::navigate("Settings")` calls `Control::apply_template` first when the shell has not been laid out yet.

**6. Page split and acceptance grep**
- The toggle controls moved from Buttons.xaml to Toggles.xaml.
- The acceptance grep `grep -c 'Page' apps/catalog/src/pages.rs` returns 3, not >= 10. `FAMILIES` registers all 11 pages by name without the word "Page". The intent (>= 10 registered pages) is met, and `-- --list` shows 15 tests.

**7. Test dependency**
- `serde_json` became a dev-dependency of `catalog` so the tests can read the contract JSON. It is already a workspace dependency (uno-theme-fluent's suite), so this adds no new crate (D-10).

### Not asserted
- The theme test does not require Light -> Dark -> Light to return the Light frame pixel-exact. Two pre-existing gaps break that (both in deferred-items):
  - checked CheckBox visuals are lost on a theme walk;
  - the AcrylicBrush pane background (deferred-v2) keeps its HighContrast value.

## Known Stubs

None in the catalog. Fidelity gaps the renders show (unfilled Button/ToggleButton backgrounds, CommandBar buttons not drawn, InfoBar text missing, ListView selection invisible, GridView items clipped, TabView content not shown, ProgressRing unstyled) are recorded in `deferred-items.md` for the owning control plans and 08-20's goldens.

## Threat Flags

None. Pages are embedded at build time. `page_type`/`load_into` reject names outside the registry, and loader errors carry file:line:column (T-08-23). No package was installed (T-08-SC).

## Self-Check: PASSED
- FOUND: apps/catalog/{Cargo.toml,build.rs,src/main.rs,src/shell.rs,src/settings.rs,src/pages.rs,tests/catalog_pages.rs}, 11 pages/*.xaml
- FOUND commits: 7751e30, 63b3b80, 0acbf60, 605f141, de70934, 41117fa

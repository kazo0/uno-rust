---
phase: 02-object-model-and-api-model
plan: "08"
subsystem: api-model
tags: [defaults, winui-cpp, uno-cross-check, api-gen, deviations, csharp-tool, d-04]

requires:
  - phase: 02-object-model-and-api-model
    plan: "06"
    provides: api/model/uno-api.json (949 types, 2325 properties), api/sources/xamlom.json, tools/api-gen defaults overlay (defaults.json, computed list), generated uno-meta tables
  - phase: 02-object-model-and-api-model
    plan: "02"
    provides: api-gen default-string parser (parse_default by declared value type)

provides:
  - tools/defaults-extract/defaults.cs (file-based C# app, BCL only): WinUI GetDefaultValue + inherited defaults extraction and Uno cross-check
  - api/sources/defaults.json — 362 WinUI literal defaults each citing winui@14364e6c file:line, 66 computed entries with owner phases; zero SPIKE-08 hand entries remain
  - api/sources/defaults-check.md — summary, Agree 160 / Disagree 15 / Unchecked 26 / Not in Uno 161, unresolved KnownPropertyIndex names
  - tracking/deviations/02-08-default-values.md — 15 WinUI-vs-Uno default-value disagreements
  - api-gen parse_default accepts numeric enum sentinel values (TAB_NAVIGATION_NOTSET = 3) with a test
  - regenerated api/model/uno-api.json, bindings/c/uno.h, crates/uno-meta/src/generated.rs (66 DefaultValue::Computed, UIElement.Opacity = F64(1.0))

affects: [02-09, 02-11, 02-12, 02-13, 02-14, 02-15, 02-16, 03, 04, 07, 08]

actuals:
  tokens: 139975   # chars/4 over the realized diff (559,898 chars; generated output dominates: uno-api.json, generated.rs, defaults.json)
  tasks: 3
  commits: 3        # measured: git rev-list --count 2c08497f2a2d5cbb1229a9d227cac45587219503..8643aa9c26e0566af5f13b6cd79f314598bd115e
  plan_head_before: 2c08497f2a2d5cbb1229a9d227cac45587219503
  plan_head_after: 8643aa9c26e0566af5f13b6cd79f314598bd115e

tech-stack:
  added: []
  patterns:
    - "File-based C# app (dotnet run file.cs) with BCL only; AOT publish is on by default so JSON is written with Utf8JsonWriter (NewLine \"\\n\") not JsonSerializer"
    - "Pinned upstream reads go through `git show <sha>:<path>` (WinUI) and `git archive <sha>` into .cache/uno-<sha>/ (Uno); never the working tree"
    - "KnownPropertyIndex::<Short>_<Prop> resolves to the model property whose declaring type short name is <Short> and name is <Prop>"
    - "Computed defaults carry the phase that ports the control: Phase 3 text/layout, Phase 4 animation/binding, Phase 7/8 controls"
    - "Uno cross-check is a report, not a gate (RESEARCH Pitfall 4); unresolved/unevaluable expressions are counted, never silently dropped"

key-files:
  created:
    - tools/defaults-extract/defaults.cs
    - tools/defaults-extract/README.md
    - api/sources/defaults-check.md
    - tracking/deviations/02-08-default-values.md
  modified:
    - api/sources/defaults.json
    - tools/api-gen/src/lib.rs
    - tools/api-gen/tests/model.rs
    - api/model/uno-api.json
    - bindings/c/uno.h
    - crates/uno-meta/src/generated.rs

key-decisions:
  - "Open Question 2 (Claude's discretion): Uno is checked by a text scan of Uno's sources at 2644c82a6f exported with git archive into .cache/uno-2644c82a6f, not by reflecting over a NuGet Uno.WinUI build (cached packages 7.1/7.2-dev do not match the pin, reflection needs platform init, and no package is added)"
  - "src/Uno.UWP does not exist at 2644c82a6f; the tool archives the paths that exist among src/Uno.UI, src/Uno.UWP and src/Uno.Foundation (Uno.UI + Uno.Foundation) and records the skip in README"
  - "Uno's [GeneratedDependencyProperty] appears on property declarations and on attached-property Getter methods (Get<Name>(...)), not on Get<Name>Value members; the scanner handles property, expression-bodied property and Get<Name>/Get<Name>Value method forms"
  - "TAB_NAVIGATION_NOTSET is a C++ macro cast to KeyboardNavigationMode(3), a sentinel outside the public enum; the value is parsed from uielement.h as the numeric literal 3 and api-gen accepts numeric enum values (tested) rather than guessing a named member"
  - "WinUI's type-inferred fallback switch is the zero-of-type rule (plus BindingMode OneWay, which the main switch already sets); properties absent from defaults.json and computed use DefaultValue::Zero"
  - "Uno cross-check matches by declaring-type short name + property name; a property registered on another Uno type (e.g. Control.HorizontalContentAlignment registered on ContentPresenter in Uno) or not yet ported is counted under Not in Uno, not guessed"
  - "default(...) expressions are left unchecked (25 of 26 unchecked entries) per the plan's evaluable list; new Point(1,1) is the remaining constructor-call unchecked entry"

patterns-established:
  - "Every default entry in defaults.json cites winui@14364e6c <path>:<line of the setter>; computed entries cite the peer/theme/flag/branch line and an owner phase"
  - "defaults-check.md is generated alongside defaults.json; the deviation register entry mirrors its Disagree table"
  - "Two runs of the tool are byte-identical (LF newlines, ordinal sorting, deterministic file order)"

requirements-completed: [OBJM-03, ABI-01]

coverage:
  - id: D1
    description: "WinUI GetDefaultValue switch and inherited defaults extracted with citations; UIElement.Opacity = DefaultValue::F64(1.0); no SPIKE-08 hand entries remain"
    requirement: OBJM-03
    verification:
      - kind: other
        ref: "dotnet run tools/defaults-extract/defaults.cs (twice, byte-identical); cargo run -p api-gen -- check; grep DefaultValue::F64(1.0) on UIElement Opacity; grep -c 'spike-08 hand' defaults.json == 0"
        status: pass
    human_judgment: false
  - id: D2
    description: "Computed defaults (peer/theme/feature-flag/type-dependent) carry an owner phase; api-gen accepts numeric enum sentinel values with a test"
    requirement: OBJM-03
    verification:
      - kind: unit
        ref: "cargo test -p api-gen (22 passed, incl. Sentinel -> DefaultValue::Enum(3))"
        status: pass
    human_judgment: false
  - id: D3
    description: "Uno cross-check report and deviation entry: every WinUI literal default has a verdict; 15 disagreements logged"
    requirement: OBJM-03
    verification:
      - kind: other
        ref: "dotnet run tools/defaults-extract/defaults.cs -> Agree 160 + Disagree 15 + Unchecked 26 + Not in Uno 161 = 362; git diff --exit-code HEAD -- defaults.json defaults-check.md; cargo xtask port-status --check"
        status: pass
    human_judgment: false

duration: 42 min
started: 2026-12-16T04:06:00Z
completed: 2026-12-16T04:48:41Z
status: complete
---

# Phase 2 Plan 8: WinUI-sourced property defaults and Uno cross-check Summary

**Every property default now comes from WinUI's core C++ at `14364e6c` with a `file:line` citation — 362 literal defaults (105 inherited), 66 computed entries owned by later phases, 1,897 zero-of-type — and the Uno cross-check at `2644c82a6f` records 160 agree, 15 disagree (logged deviations), 26 unchecked and 161 not in Uno; all SPIKE-08 hand defaults are gone.**

## Performance

- **Duration:** ~42 min
- **Started:** 2026-12-16T04:06:00Z
- **Completed:** 2026-12-16T04:48:41Z
- **Tasks:** 3/3
- **Files modified:** 10 (4 created, 6 modified)

## Open Question 2 decision (recorded per plan output)

The Uno side is checked by a **text scan of Uno's sources at `2644c82a6f`**, exported with `git archive` into `.cache/uno-2644c82a6f/`, not by reflecting over a NuGet `Uno.WinUI` build: the cached NuGet versions (7.1/7.2-dev) do not match the pin, reflection needs platform init, and no package is added. Defaults the scan cannot evaluate are `unchecked` with a reason. The check is a report, not a gate (RESEARCH Pitfall 4). `src/Uno.UWP` does not exist at the pin; the tool archives `src/Uno.UI` and `src/Uno.Foundation` and skips missing paths.

## Counts (winui@14364e6c; reported in `api/sources/defaults-check.md`)

| Metric | Value |
|---|---|
| WinUI literal defaults in `defaults.json` | **362** (105 from inherited functions) |
| Computed defaults (`owner` + `source` each) | **66** (Phase 3: 22, Phase 4: 5, Phase 7: 18, Phase 8: 21) |
| Zero-of-type model properties (not listed) | **1,897** of 2,325 |
| Unresolved `KnownPropertyIndex` names (not in model) | **11** |
| Uno cross-check Agree | **160** |
| Uno cross-check Disagree | **15** (all logged in `tracking/deviations/02-08-default-values.md`) |
| Uno cross-check Unchecked | **26** (25 `default(...)`, 1 `new Point(1, 1)`) |
| Uno cross-check Not in Uno | **161** |
| Cross-check sum | 160 + 15 + 26 + 161 = **362** = literal count |

WinUI switch coverage: `GetDefaultValue` has 323 top-level `case` labels (the plan's "302" was approximate), 315 of which resolve to model properties; `GetDefaultInheritedPropertyValue` adds 76 resolved labels and `InheritedProperties::GetDefaultValue` 43. The 11 distinct unresolved `KnownPropertyIndex` names are internal/private types or properties not in the model.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — UIElement.Opacity from the pinned switch to DefaultValue::F64(1.0)** - `f472246` (feat)
   - `dotnet run tools/defaults-extract/defaults.cs` produced 253 literal entries (simple literal setters) and `UIElement.Opacity = "1.0"` at `DependencyProperty.cpp:156`; `cargo run -p api-gen -- check` exited 0. Tracer verify passed end-to-end (⚡ Tracer verified end-to-end — expanding).
2. **Task 2: Full switch, inherited defaults, computed list, zero-of-type, regenerate** - `730d126` (feat)
   - Full literal extraction (struct constants, string constants, enums, `TAB_NAVIGATION_NOTSET`), inherited defaults, computed classification with owner phases, unresolved list, zero-of-type statement, `defaults-check.md` summary, api-gen numeric enum parser + test, regenerated model/uno.h/generated.rs. Two runs byte-identical.
3. **Task 3: Uno cross-check report and deviation entry** - `8643aa9` (docs)
   - Uno archive + registration/attribute scanner, expression evaluator (literals, enum members, box constants, FontWeights), Agree/Disagree/Unchecked/Not in Uno report, deviation file with the 15 disagreements.

## Files Created/Modified

- `tools/defaults-extract/defaults.cs` — parses `GetDefaultValue`, `GetDefaultInheritedPropertyValue`, `InheritedProperties::GetDefaultValue` at the WinUI pin through `git show`; resolves `KnownPropertyIndex` names against the model; reads struct/string/macro constants from their headers; writes `defaults.json` and `defaults-check.md`; archives Uno at the pin and scans `Register`/`RegisterAttached`/`[GeneratedDependencyProperty]` for the cross-check. Args: `--winui --commit --model --out --uno --uno-commit`.
- `tools/defaults-extract/README.md` — purpose, pin rule, local-only, options, sources parsed, Uno cross-check rules, generated outputs.
- `api/sources/defaults.json` — 362 literal defaults (each `winui@14364e6c path:line`) + 66 computed entries.
- `api/sources/defaults-check.md` — summary, Agree/Disagree/Unchecked/Not in Uno sections, unresolved names.
- `tracking/deviations/02-08-default-values.md` — `kind: default-value`, files, upstream, reason, evidence, 15-row disagreement table.
- `tools/api-gen/src/lib.rs` — `parse_default` accepts a numeric enum value when it is not a named enum member (for `TAB_NAVIGATION_NOTSET = 3`).
- `tools/api-gen/tests/model.rs` — `Sentinel` property with default `"3"` asserting `DefaultValue::Enum(3)`.
- `api/model/uno-api.json`, `bindings/c/uno.h`, `crates/uno-meta/src/generated.rs` — regenerated (66 `DefaultValue::Computed`; `UIElement` Opacity id 1 `DefaultValue::F64(1.0)`).

## SPIKE-08 legacy entries removed (118 total)

- **Replaced by a WinUI literal: 29** — e.g. `UIElement.Opacity`, `Control.FontWeight`, `Control.FontSize`, `TextBlock.FontSize`, `FrameworkElement.Width/MaxWidth`, `ScrollViewer.*`, `Border.*` thicknesses, `Control.IsEnabled`, `UIElement.IsTabStop` (moved to computed, see below).
- **Moved to `computed`: 5** — `Control.FontFamily`, `Control.Foreground`, `TextBlock.Foreground` (inherited font/theme lookups), `Shape.Stretch` (type-dependent switch), `UIElement.IsTabStop` (type-dependent switch).
- **Deleted — WinUI's rule is zero-of-type (84):** `Border.Background`, `Border.BackgroundSizing`, `Border.BorderBrush`, `Border.BorderThickness`, `Border.Child`, `Border.CornerRadius`, `Border.Padding`, `Button.Flyout`, `ContentControl.Content`, `ContentControl.ContentTemplate`, `ContentControl.ContentTemplateRoot`, `ContentControl.ContentTemplateSelector`, `Control.Background`, `Control.BorderBrush`, `Control.BorderThickness`, `Control.CornerRadius`, `Control.Padding`, `Control.Template`, `Grid.Column`, `Grid.ColumnDefinitions`, `Grid.ColumnSpacing`, `Grid.Padding`, `Grid.Row`, `Grid.RowDefinitions`, `Grid.RowSpacing`, `Image.NineGrid`, `Image.Source`, `ItemsControl.DisplayMemberPath`, `ItemsControl.IsGrouping`, `ItemsControl.ItemContainerStyle`, `ItemsControl.ItemTemplate`, `ItemsControl.Items`, `ItemsControl.ItemsPanel`, `ItemsControl.ItemsSource`, `Page.Frame`, `Page.NavigationCacheMode`, `Panel.Background`, `Panel.Children`, `Panel.ChildrenTransitions`, `Panel.IsItemsHost`, `ButtonBase.Command`, `ButtonBase.CommandParameter`, `ButtonBase.IsPointerOver`, `ButtonBase.IsPressed`, `StackPanel.BorderBrush`, `StackPanel.BorderThickness`, `StackPanel.CornerRadius`, `StackPanel.Orientation`, `StackPanel.Padding`, `StackPanel.Spacing`, `TextBlock.IsTextSelectionEnabled`, `TextBlock.IsTextTrimmed`, `TextBlock.LineHeight`, `TextBlock.MaxLines`, `TextBlock.Padding`, `TextBlock.Text`, `TextBlock.TextTrimming`, `DependencyObject.DispatcherQueue`, `FrameworkElement.ActualHeight`, `FrameworkElement.ActualWidth`, `FrameworkElement.Margin`, `FrameworkElement.MinHeight`, `FrameworkElement.MinWidth`, `FrameworkElement.Name`, `FrameworkElement.RequestedTheme`, `FrameworkElement.Style`, `FrameworkElement.Tag`, `Setter.Property`, `Setter.Target`, `Setter.Value`, `SetterBase.IsSealed`, `Rectangle.RadiusX`, `Rectangle.RadiusY`, `Shape.Fill`, `Shape.Stroke`, `Shape.StrokeDashOffset`, `Style.BasedOn`, `Style.IsSealed`, `Style.Setters`, `Style.TargetType`, `UIElement.DesiredSize`, `UIElement.RenderSize`, `UIElement.RenderTransform`, `UIElement.Visibility`.

Every deleted value matches zero-of-type (checked against the model: enum value 0, numeric 0, struct all-zero, or null).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `src/Uno.UWP` does not exist at the Uno pin `2644c82a6f`**
- **Found during:** Task 3 (Uno archive)
- **Issue:** `git archive 2644c82a6f src/Uno.UWP` fails (`path 'src/Uno.UWP' does not exist`); only `src/Uno.UI` and `src/Uno.Foundation` exist at that commit.
- **Fix:** the tool archives each of `src/Uno.UI`, `src/Uno.UWP`, `src/Uno.Foundation` only if `git cat-file -e <sha>:<path>` succeeds; documented in README and SUMMARY.
- **Files modified:** tools/defaults-extract/defaults.cs, tools/defaults-extract/README.md
- **Committed in:** `8643aa9`

**2. [Rule 2 - Missing critical] api-gen rejected the numeric enum sentinel `TAB_NAVIGATION_NOTSET = 3`**
- **Found during:** Task 1 (first `api-gen generate`)
- **Issue:** `UIElement.TabFocusNavigation` / `Control.TabNavigation` default to `static_cast<KeyboardNavigationMode>(3)` from `uielement.h`; 3 is not a named value of the public `KeyboardNavigationMode` enum (Local=0, Cycle=1, Once=2), so `parse_default` errored.
- **Fix:** Task 2 extended `parse_default`'s enum branch to accept an integer when no enum name matches, with a `Sentinel` test (`DefaultValue::Enum(3)`); the tool parses the sentinel from `uielement.h` rather than hardcoding it. Task 1 skipped the two entries until the parser extension landed.
- **Files modified:** tools/api-gen/src/lib.rs, tools/api-gen/tests/model.rs, tools/defaults-extract/defaults.cs
- **Verification:** `cargo test -p api-gen` → 22 passed; `cargo run -p api-gen -- check` exit 0.
- **Committed in:** `730d126`

**3. [Rule 1 - Bug] `defaults-check.md` was written with CRLF on Windows**
- **Found during:** Task 2 (git add warning)
- **Issue:** `StringBuilder.AppendLine` uses `Environment.NewLine`; the file would differ on Linux CI.
- **Fix:** normalise to LF before writing (`Replace("\r\n", "\n")`); `defaults.json` already uses `Utf8JsonWriter` with `NewLine = "\n"`. Two runs are byte-identical.
- **Files modified:** tools/defaults-extract/defaults.cs
- **Verification:** `grep -c $'\r'` = 0; diff of two runs identical.
- **Committed in:** `730d126` (amended within Task 2)

**4. [Rule 3 - Blocking] `JsonSerializer.Serialize` is reflection-disabled in file-based apps**
- **Found during:** Task 1 (first run)
- **Issue:** .NET file-based apps publish AOT by default; `JsonSerializer` threw `Reflection-based serialization has been disabled`.
- **Fix:** write `defaults.json` with `Utf8JsonWriter` (BCL, deterministic, no reflection).
- **Files modified:** tools/defaults-extract/defaults.cs
- **Committed in:** `f472246`

**5. [Rule 1 - Bug] Uno's `[GeneratedDependencyProperty]` placement differs from the plan's wording**
- **Found during:** Task 3 (Uno scan)
- **Issue:** the plan said "on `Get<Name>Value`-style members"; in Uno at `2644c82a6f` the attribute sits on property declarations (`public partial bool IsEnabled { get; set; }`) and on attached-property getter methods (`public static partial int GetRowSpan(FrameworkElement element);`).
- **Fix:** the scanner resolves the following declaration as property, expression-bodied property, or `Get<Name>`/`Get<Name>Value` method.
- **Files modified:** tools/defaults-extract/defaults.cs
- **Verification:** `Grid.RowSpan` / `Grid.ColumnSpan` matched (agree `1`); agree count rose from 138 to 160 after the fix + box constants + string literals.
- **Committed in:** `8643aa9`

---

**Total deviations:** 5 auto-fixed (2 blocking, 2 bugs, 1 missing-critical)
**Impact on plan:** All within the plan's intent; no scope creep. The plan's "302 case labels" was an approximation — the three switches contain 323 top-level labels in `GetDefaultValue` alone.

## Issues Encountered

- `default(...)` expressions in Uno (25 properties, mostly `default(XYFocusNavigationStrategy)` and `default(SnapPointsAlignment)`) are left `unchecked` per the plan's evaluable-expression list; they are counted by reason in `defaults-check.md`.
- `new Point(1, 1)` for `LinearGradientBrush.EndPoint` is a constructor call, not an evaluable literal — `unchecked` (the WinUI value `1.0,1.0` is recorded from `s_gradientEndPoint`).
- `Not in Uno` (161) includes 43 `Typography.*` attached properties (Uno ships only generated stubs at this pin), unported controls (DatePicker, CalendarView, AutoSuggestBox, Hub, ItemsStackPanel/ItemsWrapGrid, ListViewBase presenters, WrapGrid, SemanticZoom), and properties Uno registers on a different type (e.g. `Control.HorizontalContentAlignment` on `ContentPresenter`, `Popup.Child` on `Primitives.Popup`).

## Verification Evidence (all exit 0, run locally 2026-12-16 at final HEAD `8643aa9`)

| Command | Result |
|---|---|
| `dotnet run tools/defaults-extract/defaults.cs` (twice) | identical bytes for `api/sources/defaults.json` and `api/sources/defaults-check.md` |
| `git diff --exit-code HEAD -- api/sources/defaults.json api/sources/defaults-check.md` | exit 0 (fresh run matches committed files) |
| `git ls-files --error-unmatch api/sources/defaults.json api/sources/defaults-check.md` | exit 0 |
| `grep -c 'spike-08 hand' api/sources/defaults.json` | 0 |
| `grep -c 'DependencyProperty.cpp:' api/sources/defaults.json` | > 0 (every default cites WinUI) |
| `cargo run -p api-gen -- check` | exit 0, no drift |
| `cargo test -p api-gen` | 22 passed |
| `cargo test --workspace` | all crates ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 (pre-existing unused-dependency manifest warnings on doc-only crates) |
| `cargo xtask port-status --check` | exit 0 |
| `cargo xtask stub-gate` | exit 0 |
| `crates/uno-meta/src/generated.rs` | `DefaultValue::Computed` x66; `UIElement` Opacity (id 1) `DefaultValue::F64(1.0)` |
| `api/model/ids.lock` | unchanged (no IDs added/removed/renumbered) |

## Next Phase Readiness

- `api/sources/defaults.json` is the authoritative defaults source; `crates/uno-meta/src/generated.rs` exposes `DefaultValue::{Zero, Null, Bool, I32, I64, F64, Str, Enum, Struct, Computed}` with 66 computed entries owned by Phase 3/4/7/8.
- The 15 Uno disagreements are logged in `tracking/deviations/02-08-default-values.md`; 02-09 can test that `DefaultValue::Computed` never panics and falls back to zero-of-type.
- The tool needs local clones of `X:/src/microsoft-ui-xaml` and `X:/src/uno`; CI uses the checked-in outputs (determinism verified).

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

All listed files exist on disk, the three task commits (`f472246`, `730d126`, `8643aa9`) are ancestors of HEAD, and no STATE.md / ROADMAP.md / REQUIREMENTS.md / ids.lock change is in this worktree.

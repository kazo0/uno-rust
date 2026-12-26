---
phase: 09-xaml-compiler-and-theme-trimming
reviewed: 2026-12-25T18:22:17Z
revision: a0c8a0db
depth: standard
files_reviewed: 50
files_reviewed_list:
  - apps/catalog/src/pages.rs
  - apps/catalog/src/shell.rs
  - crates/uno-element/src/activation.rs
  - crates/uno-element/src/page.rs
  - crates/uno-element/src/repeater/item_template_wrapper.rs
  - crates/uno-element/src/repeater/phaser.rs
  - crates/uno-meta/src/dynamic_metadata.rs
  - crates/uno-styling/src/resource_dictionary.rs
  - crates/uno-styling/src/resource_resolver.rs
  - crates/uno-styling/src/theme_resource.rs
  - crates/uno-theme-fluent/build.rs
  - crates/uno-theme-fluent/src/compiled/mod.rs
  - crates/uno-theme-fluent/src/lib.rs
  - crates/uno-xaml/src/front_end.rs
  - crates/uno-xaml/src/lib.rs
  - crates/uno-xaml/src/loader.rs
  - crates/uno-xaml/src/markup_extensions.rs
  - crates/uno-xaml/src/namespace.rs
  - crates/uno-xaml/src/node.rs
  - crates/uno-xaml/src/object_writer.rs
  - crates/uno-xaml/src/parser.rs
  - crates/uno-xamlc/src/bind/bindable.rs
  - crates/uno-xamlc/src/bind/mod.rs
  - crates/uno-xamlc/src/bind/parser.rs
  - crates/uno-xamlc/src/bind/phase.rs
  - crates/uno-xamlc/src/bind/validate.rs
  - crates/uno-xamlc/src/code_behind.rs
  - crates/uno-xamlc/src/coverage.rs
  - crates/uno-xamlc/src/emit/deferred.rs
  - crates/uno-xamlc/src/emit/events.rs
  - crates/uno-xamlc/src/emit/helpers.rs.in
  - crates/uno-xamlc/src/emit/ident.rs
  - crates/uno-xamlc/src/emit/markup.rs
  - crates/uno-xamlc/src/emit/mod.rs
  - crates/uno-xamlc/src/emit/object.rs
  - crates/uno-xamlc/src/emit/page.rs
  - crates/uno-xamlc/src/emit/resources.rs
  - crates/uno-xamlc/src/emit/templates.rs
  - crates/uno-xamlc/src/emit/uid.rs.in
  - crates/uno-xamlc/src/emit/value.rs
  - crates/uno-xamlc/src/front_end.rs
  - crates/uno-xamlc/src/lib.rs
  - crates/uno-xamlc/src/main.rs
  - crates/uno-xamlc/src/theme/graph.rs
  - crates/uno-xamlc/src/theme/mod.rs
  - crates/uno-xamlc/src/theme/reachable.rs
  - crates/uno-xamlc/src/types.rs
  - tools/xtask/src/image_diff.rs
  - tools/xtask/src/size_report.rs
  - tools/xtask/src/xaml_gen.rs
findings:
  critical: 3
  warning: 8
  info: 6
  total: 17
  necessity: 0
status: issues_found
---

# Phase 9: Code Review Report

**Reviewed:** 2026-12-25T18:22:17Z
**Depth:** standard
**Files Reviewed:** 50
**Status:** issues_found

## Summary

The review covers the XAML compiler, x:Bind, theme trimming, the shared front end, and the Phase 9 changes to styling, activation, the catalog and xtask. For the styling and most `uno-xaml` files the Phase 9 diff was read rather than every older line.

There are three blockers:

- Theme trimming leaves out style units for controls the framework itself creates. The compiled catalog already ships without the `FlyoutPresenter` style.
- Two forms of valid XAML that the loader accepts compile without a diagnostic and then panic at run time: a `<Binding/>` property element, and a string resource assigned to a typed property.

Most warnings are further differences between the compiled and loader backends. The common cause is that conversions and fallbacks in the loader's value path have no counterpart in the emitter.

**How the findings were checked.** Every finding is a static trace through the source and the checked-in generated output. Nothing was built or run, because cargo was off limits during this review. No finding has been reproduced. Each one states its confidence.

**What held up:**

- String literals are emitted with `{:?}` and identifiers are validated, so no way to inject code from XAML into the generated Rust was found.
- `Changes::notify` works on a snapshot. `Link` guards re-entrancy, and no borrow is held across a callback.
- ItemsRepeater phasing does not set `DataContext` when a template component exists, so the phases do not run early.
- Passing `TargetNullValue` through the converter matches `binding_expression.rs`.
- `--compare-dirs` rejects empty, mismatched and identical directories. The size report rejects empty unit tables.
- The keys that theme units reference but no corpus file defines are covered by the `framework_theming` fallback, supplied as font families, or belong to `CalendarView` and `CalendarDatePicker`, which are not ported.

Necessity was assessed. No finding qualified.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: Theme trimming drops the styles of controls the framework creates

**File:** `crates/uno-xamlc/src/theme/reachable.rs:67-86`
**Classification:** BLOCKER
**Issue:** `select_type` selects units only for types named in XAML, types listed in the rust-types JSON, and types reached from other units. It returns `true` with no unit and no error for every non-`Control`, and for `ListView` and `GridView`. Nothing records that a `Flyout` creates a `FlyoutPresenter`, or that a tooltip string creates a `ToolTip`.

Evidence in the shipped catalog:

- `apps/catalog/pages/FlyoutsDialogs.xaml:15` uses `<Flyout>`.
- `flyout.rs` `create_presenter` calls `FlyoutPresenter::create()`.
- The implicit `FlyoutPresenter` style is defined only in `PriorityDefault/FlyoutPresenter_themeresources.xaml`.
- `BY_USE_UNITS` in `apps/catalog/src/generated/theme.rs` does not contain that unit.

In the compiled catalog the flyout therefore opens with no background, border, padding or scroll viewer. The loader catalog shows the full style.

The same gap affects other types:

- `ToolTip`: created by `tool_tip_service.rs:806-819` and `range/slider.rs:1058`. The checked-in `byuse_keys` output selects the Slider unit but not the ToolTip unit.
- `FlipViewItem`: this one was found during 09-15 and worked around by adding it by hand to `apps/catalog/xamlc-rust-types.json`.

`ListViewItem` and `GridViewItem` are covered only because the always-linked units happen to reach them.

D-08 defines the JSON list as types the *app's* code references, and says a referenced type without a unit fails the build. An app author cannot be expected to know what the framework creates internally. `compiled_reachability.rs` does not catch this, because it walks the visual tree without opening a flyout. No golden test found references an open `Flyout`.

**Confidence:** High.
**Fix:** Add a table of framework-created types beside `select_type`, and select those types too. Include the attached `ToolTipService.ToolTip` property, which names no type. Extend `compiled_reachability.rs` to open the flyout and a tooltip.

```rust
/// Controls that uno-element creates in Rust for `ty`.
fn created_by(ty: u32) -> &'static [u32] {
    match ty {
        TYPE_FLYOUT => &[TYPE_FLYOUTPRESENTER],
        TYPE_MENUFLYOUT => &[TYPE_MENUFLYOUTPRESENTER],
        TYPE_SLIDER => &[TYPE_TOOLTIP],
        TYPE_FLIPVIEW => &[TYPE_FLIPVIEWITEM],
        TYPE_LISTVIEW => &[TYPE_LISTVIEWITEM],
        TYPE_GRIDVIEW => &[TYPE_GRIDVIEWITEM],
        _ => &[],
    }
}
```

### CR-02: A `<Binding/>` property element compiles, then panics or assigns the Binding object

**File:** `crates/uno-xamlc/src/emit/object.rs:440-462`
**Classification:** BLOCKER
**Issue:** The loader treats `<TextBlock.Text><Binding Path="Name"/></TextBlock.Text>` as `{Binding Name}` and calls `BindingOperations::set_binding` (`object_writer.rs:860-867`). The emitter special-cases only `StaticResource` and `ThemeResource` elements. A `Binding` element falls through to `self.child(...)` and becomes `helpers::set_object(target, prop, binding)`.

`TYPE_BINDING` has a vtable (`uno-binding/src/lib.rs:44`), so the "not activatable" check passes and the build reports nothing. At run time:

- On a typed property such as `Text`, `set_value` returns `TypeMismatch` and `.expect("compiled property")` panics.
- On an `object` property such as `Content`, `Tag` or `DataContext`, the `Binding` object itself becomes the value and nothing is bound.

The construct matrix in `tracking/deviations/09-11-compiler-constructs.md` does not list the element form as unsupported. No compiler fixture uses it.

**Confidence:** High.
**Fix:** Attach the binding as the loader does. `Setter.Value` must keep receiving the object.

```rust
ValueNode::Object(child)
    if child.ty == Some(TypeIndex(TYPE_BINDING)) && prop.0 != PROP_SETTER_VALUE =>
{
    let binding = self.child(child, schema)?.into_object()
        .ok_or_else(|| schema.error(child.pos, "expected a Binding"))?;
    self.line(format!(
        "uno_binding::BindingOperations::set_binding({args}, &{binding})"
    ));
    continue;
}
```

### CR-03: A string resource on a typed property panics in compiled pages

**File:** `crates/uno-xamlc/src/emit/resources.rs:920-922`
**Classification:** BLOCKER
**Issue:** The page version of `helpers::resources::assign` passes the resource straight to `set`, which calls `.expect("compiled property")`. The theme-unit version of the same helper (`resources.rs:43-51`) converts strings first, and its comment names this exact case. The loader also converts.

```xml
<x:String x:Key="PanelWidth">100</x:String>
...
<Border Width="{StaticResource PanelWidth}"/>
```

The loader sets `Width` to 100. The compiled page panics with `TypeMismatch`. `emit/markup.rs:99` emits the call without a type check, so the build gives no warning. Values from `{CustomResource}` and custom markup extensions use the same helper (`markup.rs:93`).

The checked-in output already contains this defect. `tests/fixtures/ported_resources/App/Xaml/Test_Page.xaml:25-29` sets `KeySpline="{StaticResource SplineControlPoints}"` from an `x:String`. `tests/generated/ported_resources/test_page.rs:59` passes that string to the non-converting `assign`. `KeySpline` is an object property of type `KeySpline`, so the `FineSpline` entry should panic when it is first read.

No test reads it, because the entry is lazy. Uno's test for exactly this case, `When_Implicit_Conversion` (`Given_StaticResource.cs:394-403`), reads `FineSpline` and checks its control points. A search of the repository's `.rs`, `.json` and `.md` files found no mention of that test, so it appears to be neither ported nor recorded as skipped.

**Confidence:** High.
**Fix:** Use the converting body in both helpers.

```rust
pub fn assign(obj: &DependencyObject, prop: PropertyIndex, value: Value) {
    let value = match value {
        Value::Str(text) => uno_xaml::front_end::convert_attribute(prop, &text, None)
            .expect("resource conversion"),
        value => value,
    };
    super::set(obj, prop, value);
}
```

Port `When_Implicit_Conversion` with the fix. Its page is already a compiled fixture.

## Warnings

### WR-01: Compiled pages do not resolve `ms-resource:` attribute values

**File:** `crates/uno-xamlc/src/emit/object.rs:530-543`
**Classification:** WARNING
**Issue:** The loader passes every literal attribute through `xuid::resolve_ms_resource` (`object_writer.rs:839`, and the bitmap paths at 608, 622 and 634). The emitter handles `ms-resource` only for dictionary `Source` paths. A compiled `Text="ms-resource:Greeting"` shows the raw URI instead of the localized string, with no build error or diagnostic. `crates/uno-xaml/tests/resources.rs:94` tests this for the loader only.
**Confidence:** High.
**Fix:** When a literal starts with `ms-resource:`, emit a run-time helper that resolves it and then converts the result for the property. If that is out of scope, fail the build with a positioned error, as D-13 requires.

### WR-02: Theme jobs reject system resource keys that resolve at run time

**File:** `crates/uno-xamlc/src/theme/reachable.rs:182-200`
**Classification:** WARNING
**Issue:** `render` fails the build when neither the page nor the Fluent graph defines a key. The only exemptions are the two font-family keys. The runtime also resolves keys through `framework_theming::system_resource` and `built_in_system_resource`. Keys such as `SystemAccentColor`, `SystemBaseHighColor` and `ApplicationForegroundThemeBrush` are not defined in the corpus, so the graph does not know them.

A page with `{ThemeResource SystemAccentColor}` works in the loader but fails to compile with "no local resource or Fluent unit defines 'SystemAccentColor'". The CLI always enables the theme, so every CLI user is affected.
**Confidence:** High.
**Fix:** Before returning the error, accept any key the framework supplies. `built_in_system_resource` covers most of them. Add a `framework_theming::is_system_key` function that also covers the keys needing a provider.

### WR-03: Valid x:Bind function calls fail the build in theme jobs

**File:** `crates/uno-xamlc/src/theme/graph.rs:186-191`
**Classification:** WARNING
**Issue:** `visit_keys` runs the generic markup parser over every attribute that starts with `{`, including `{x:Bind ...}`. That parser does not understand function calls. These shapes fail:

- A quoted literal as the last of several arguments: `{x:Bind Format(Name, 'a')}` gives "unexpected ')'".
- A brace inside such a literal.

A literal as the only argument, or in the middle, still parses. Every x:Bind job in `xaml_gen.rs` sets `theme: None`, so CI never combines the two features. The CLI always does (`main.rs:34`).
**Confidence:** High.
**Fix:** For x:Bind text, use `bind::parse_binding` and visit only its options. Do not skip x:Bind entirely, because `Converter={StaticResource K}` must still be visited. Add a theme job with an x:Bind function call to `xaml_gen.rs`.

### WR-04: An alias with the same name as its target trims the unit it needs

**File:** `crates/uno-xamlc/src/theme/reachable.rs:121-122`
**Classification:** WARNING
**Issue:** `<StaticResource x:Key="K" ResourceKey="K"/>` means "use the outer K", and the run-time `alias` helper supports it by skipping the current dictionary. Reachability sees that the page defines `K` and drops the reference. The Fluent unit that defines `K` is not selected unless something else reaches it. At run time `alias` finds nothing and returns `Null`, with no build error and no diagnostic. `KeyRefs.xaml` does not cover this shape.
**Confidence:** High for the trace. Medium for how often apps will hit it.
**Fix:** When a node is an alias whose `x:Key` equals its `ResourceKey`, record the reference against the enclosing scope, without the current dictionary.

### WR-05: OneTime x:Bind is evaluated before the app can supply its data

**File:** `crates/uno-xamlc/src/emit/page.rs:140-141`
**Classification:** WARNING
**Issue:** OneTime assignments run in the generated `init`, during activation. At that point `code` is still `RefCell::default()` (`bind/bindable.rs:24`). WinUI's generated code evaluates bindings on `Loading` (`CSharpPagePass2.tt:300`, `Loading += bindings.Loading`), so values set after `InitializeComponent` appear.

Here, a value set with `set_title(...)` after activation never reaches a OneTime target. That includes any state set after `Frame::navigate` returns, such as a view model chosen from the navigation parameter. OneTime is the default x:Bind mode. The generated component has no public method that re-runs these assignments, and the 09-12 deviation file does not mention the timing.
**Confidence:** High for the mechanism. Medium for the impact, because `Default` can supply initial data.
**Fix:** Run the initial assignments from a `Loading` handler and generate an `update_bindings()` method, matching `Bindings.Update()`. If the current timing is intended, record it as a deviation.

### WR-06: Plain `Name` values are not unregistered when bound x:Load unloads a subtree

**File:** `crates/uno-xamlc/src/emit/object.rs:320-325`
**Classification:** WARNING
**Issue:** `reserve_name` uses `explicit.or(plain)`, but only an explicit `x:Name` is pushed to `replay_names`. A plain `Name="Inner"` is still registered in the page namescope (lines 612-619). When x:Load becomes false, the generated code unregisters only the names in that list (`bind/mod.rs:241-255`).

If anything still holds the old element when the subtree loads again, `register_name` returns `DuplicateName` and `.expect("compiled name")` panics. Until then, `find_name` can return the removed element. The comment in `bind/mod.rs` already notes that "a real element may outlive removal".
**Confidence:** Medium. The panic needs the old element to be alive.
**Fix:** Push the name in both cases.

```rust
if self.replay && self.context == Context::Entry
    && let Some(name) = explicit.or(plain)
{
    self.reserve_name(node, schema, name)?;
    self.replay_names.push(name.into());
}
```

Then remove the push at line 322.

### WR-07: An unresolved resource aborts a compiled page with no XAML position

**File:** `crates/uno-xamlc/src/emit/markup.rs:83`, `crates/uno-xamlc/src/emit/markup.rs:145`
**Classification:** WARNING
**Issue:** Generated lookups end in `.expect("static resource")` or `assert!(..., "theme resource")`. The loader returns an error with file, line and column, or records a deferred error and keeps building the template.

Theme jobs reject most missing keys at build time, but not all. `render` accepts a key that is defined for only one theme, because `local.contains(&true)` skips the error. A key defined only in the page's `Light` dictionary compiles, then panics when the app runs in Dark. Jobs without a theme have no build-time check. The panic message does not name the key or the file.
**Confidence:** High for the mechanism.
**Fix:** Emit a helper that takes the key and source position, and record the failure through the same diagnostics the loader uses. At minimum, put the key, file and line in the panic message.

### WR-08: A missing or invalid x:Bind converter is ignored silently

**File:** `crates/uno-xamlc/src/bind/mod.rs:424-433`, `crates/uno-xamlc/src/bind/mod.rs:484-504`
**Classification:** WARNING
**Issue:** If the converter key is missing, or the resource is not a `ValueConverterObject`, `Transfer.converter` becomes `Some(None)`. `forward` then returns the fallback value or the property default. Nothing is recorded, so the target is simply blank. Other compiled lookups fail loudly (WR-07), and D-13 asks for visible fallbacks.

Theme jobs reject a missing key at build time. A key that resolves to the wrong kind of object, and any job without a theme, still reach this path.
**Confidence:** High.
**Fix:** Record a `BindingConvertFailed` diagnostic naming the key when the lookup fails or the object is not a converter.

## Info

### IN-01: `xaml-gen` never removes stale output

**File:** `crates/uno-xamlc/src/lib.rs:134-141`
**Issue:** After a page is renamed or deleted, `generate` leaves the old file in place. `check` then reports it as "extra" until someone deletes it by hand.
**Fix:** Delete files in `out_dir` that carry the generated header and are not in the new set.

### IN-02: Generated-code decisions depend on substring checks

**File:** `crates/uno-xamlc/src/emit/templates.rs:115`, `crates/uno-xamlc/src/emit/page.rs:215-228`, `crates/uno-xamlc/src/emit/resources.rs:163-199`
**Issue:** The emitter decides on imports, parameter names and helper sections by searching the generated text for strings such as `"ctx."` and `"helpers::"`. Text from the XAML can match these. The effects found were limited to unused imports or parameters.
**Fix:** Track these needs as flags on `Graph` when the line is emitted.

### IN-03: The size report accepts zero measured data for units outside the by-use set

**File:** `tools/xtask/src/size_report.rs:249-255`
**Issue:** The "no read-only data measured" check applies only to by-use units. If attribution breaks for the others in the whole-theme build, they are recorded as 0 bytes and the report still succeeds.
**Fix:** In the whole-theme build, require data for every unit.

### IN-04: Named page resources are built eagerly, in document order

**File:** `crates/uno-xamlc/src/emit/resources.rs:807-818`
**Issue:** A resource with `x:Name` that refers to a later named resource panics in the compiled page. The loader's lazy entries resolve it. WinUI does not support forward `StaticResource` references either, so this is a backend difference and not a fidelity defect.
**Fix:** Report the forward reference as a build error.

### IN-05: A compiled alias that resolves to nothing records no error

**File:** `crates/uno-xamlc/src/emit/resources.rs:935-946`
**Issue:** `alias` ends in `.unwrap_or(Value::Null)`. The loader records a deferred error in the same case. This is why WR-04 is silent.
**Fix:** Record the unresolved key before returning `Null`.

### IN-06: `image-diff` passes when every pixel is excluded

**File:** `tools/xtask/src/image_diff.rs:300`
**Issue:** `compared == 0 || ...` returns PASS with 0 of 0 pixels compared. Reaching it needs a sidecar exclusion that covers the whole image. The line predates Phase 9 (`7bbcb185`, 2026-12-15).
**Fix:** Use `compared > 0 && ...`.

---

_Reviewed: 2026-12-25T18:22:17Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

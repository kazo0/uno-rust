---
phase: 09-xaml-compiler-and-theme-trimming
reviewed: 2026-12-26T15:44:12Z
depth: standard
files_reviewed: 51
files_reviewed_list:
  - .github/workflows/ci.yml
  - apps/catalog/pages/Settings.xaml
  - apps/catalog/pages/Settings.xaml.rs
  - apps/catalog/src/capture.rs
  - apps/catalog/src/pages.rs
  - apps/catalog/src/settings.rs
  - crates/uno-anim/src/time_manager.rs
  - crates/uno-anim/src/timeline.rs
  - crates/uno-binding/src/binding.rs
  - crates/uno-binding/src/binding_expression.rs
  - crates/uno-capi/src/host_contract.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/layout_manager.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/navigation/navigation_view.rs
  - crates/uno-element/src/popup_root.rs
  - crates/uno-element/src/simple_transitions.rs
  - crates/uno-host-wasm/src/lib.rs
  - crates/uno-props/src/events.rs
  - crates/uno-styling/src/framework_theming.rs
  - crates/uno-styling/src/resource_dictionary.rs
  - crates/uno-xaml/src/deferred.rs
  - crates/uno-xaml/src/front_end.rs
  - crates/uno-xaml/src/lib.rs
  - crates/uno-xaml/src/loader.rs
  - crates/uno-xaml/src/object_writer.rs
  - crates/uno-xaml/src/type_registry.rs
  - crates/uno-xaml/src/xuid.rs
  - crates/uno-xamlc/src/bind/bindable.rs
  - crates/uno-xamlc/src/bind/mod.rs
  - crates/uno-xamlc/src/bind/validate.rs
  - crates/uno-xamlc/src/coverage.rs
  - crates/uno-xamlc/src/emit/deferred.rs
  - crates/uno-xamlc/src/emit/events.rs
  - crates/uno-xamlc/src/emit/markup.rs
  - crates/uno-xamlc/src/emit/mod.rs
  - crates/uno-xamlc/src/emit/object.rs
  - crates/uno-xamlc/src/emit/page.rs
  - crates/uno-xamlc/src/emit/resources.rs
  - crates/uno-xamlc/src/emit/templates.rs
  - crates/uno-xamlc/src/lib.rs
  - crates/uno-xamlc/src/theme/created.rs
  - crates/uno-xamlc/src/theme/graph.rs
  - crates/uno-xamlc/src/theme/mod.rs
  - crates/uno-xamlc/src/theme/reachable.rs
  - crates/uno-xamlc/src/types.rs
  - tools/xtask/src/image_diff.rs
  - tools/xtask/src/xaml_gen.rs
findings:
  critical: 0
  warning: 6
  info: 0
  total: 6
  necessity: 0
status: issues_found
---

# Phase 9: Code Review Report, gap closure

**Reviewed:** 2026-12-26T15:44:12Z
**Depth:** standard
**Range:** `origin/main..5ce38f2a`, branch `chore/verify-phase-9`
**Files Reviewed:** 51 (for most files the diff, for some the whole file)
**Status:** issues_found

## Summary

No Critical finding, six Warnings. All six are in `uno-xamlc`: two in the table of controls that the framework creates, two in the dictionary Source rule, one in Binding arguments and one in x:Bind tracking.

I found no defect in the frame order, the second tick for new timelines, Loading and Loaded, the LostFocus trigger or the loader's event connector. I compared those parts with WinUI at `14364e6c`. Apart from the recorded deviations they match.

How the findings were checked:

| Finding | Evidence |
| --- | --- |
| WR-01, WR-02, WR-04 | Build result: `uno-xamlc gen` run on small pages outside the repository. Run-time effect: read in the source |
| WR-03 | Build error: as above. Run-time support: the existing test in `build_modes.rs`, read but not run |
| WR-05 | Generated code: as above. The refused `set_value` call was run on its own |
| WR-06 | Read in the source and in a generated page. Not run |

No compiled page was run and no test suite was run. `ci.yml` was checked against the CI/CD rubric, with no finding. There are no necessity findings.

The lines at fault in WR-01 to WR-05, and `Link::stop` in WR-06, were added on this branch. None of the six failures is in `tracking/deviations/`, `deferred-items.md` or `09-REVIEW.md`. WR-03 does touch a recorded rule, which it quotes. WR-01 and WR-02 are cases that the fix for CR-01 does not cover.

## Narrative Findings (AI reviewer)

## Warnings

### WR-01: Trimming drops the ToolTip style that AppBarButton needs

**File:** `crates/uno-xamlc/src/theme/created.rs:105-108`, `crates/uno-xamlc/tests/created_controls.rs:12-18`
**Classification:** WARNING
**Issue:** An AppBarButton or AppBarToggleButton with accelerator text sets `ToolTipService.ToolTip` on itself (`crates/uno-element/src/commands/app_bar_button_helpers.rs:366`). `created.rs` selects the ToolTip unit only when the XAML sets that property, or for Slider and InfoBar. The guard test does not catch the gap: it looks for `create` calls, `activate_type` and the listed helpers, and this code uses `set_value`.

**Failure:** `<AppBarButton Label="Save" KeyboardAcceleratorTextOverride="Ctrl+S"/>` in a CommandBar compiles without a diagnostic, and the generated theme has no ToolTip unit. If nothing else in the app selects the unit, the tooltip "Save (Ctrl+S)" has no template. It then shows bare text, without background, border or padding.

**Fix:** Add a row for the two properties, and teach the guard test about a `set_value` of `PROP_TOOLTIPSERVICE_TOOLTIP`. Then regenerate the themes. The simplest way to make the site visible to the test is to call `set_tool_tip` in `update_tool_tip`, if its behaviour is the same there.

```rust
Row {
    by: &[
        By::Property(PROP_APPBARBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE),
        By::Property(PROP_APPBARTOGGLEBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE),
    ],
    sites: &[("commands/app_bar_button_helpers.rs", TYPE_TOOLTIP, 1)],
},
```

A property row does not see an override that Rust code sets. Use `By::Type` for the two buttons if that case must work too, at the cost of linking ToolTip for every AppBarButton.

### WR-02: Trimming does not see a ToolTip that x:Uid supplies

**File:** `crates/uno-xamlc/src/theme/created.rs:105-108`
**Classification:** WARNING
**Issue:** The row for `ToolTipService.ToolTip` matches only XAML that sets the property. `apply_uid` also sets attached properties, from the string resources at run time (`crates/uno-xamlc/src/emit/uid.rs.in:2-51`). Nothing in `src/theme/` looks at `x:Uid`.

**Failure:** Take `<Button x:Uid="Save"/>` with the string resource `Save.[using:Microsoft.UI.Xaml.Controls]ToolTipService.ToolTip`, a normal way to localize a tooltip. The page compiles without a diagnostic and the theme has no ToolTip unit. The same page with `ToolTipService.ToolTip="x"` has it. The localized tooltip is unstyled, as in WR-01.

**Fix:** Select the ToolTip unit when a node of the compile set has an `x:Uid`. This links one unit too many in apps that localize no tooltip. The exact fix is to give the compiler the string resources and to treat each `Uid.Property` entry as an attribute. That also covers the other property that has a row, `TextBlock.IsTextSelectionEnabled`.

### WR-03: A computed dictionary Source makes a valid theme job fail

**File:** `crates/uno-xamlc/src/theme/reachable.rs:374-379`
**Classification:** WARNING
**Issue:** `Scope::extend` skips a Source that comes from a markup extension. `defines` (line 220) then returns `Some(false)`, "not defined", where it should return `None`, "only known at run time". 09-21 supports a computed Source that names a compiled dictionary, and `may_define` in `emit/resources.rs:476` already assumes that any Source can hold any key.

**Failure:** A page merges `<ResourceDictionary Source="{CustomResource Which}"/>` and uses `{StaticResource MyBrush}`. The key is defined only in `Pal.xaml`, which is in the compile set. The build stops with "no local resource or Fluent unit defines 'MyBrush' for Light, Dark, HighContrast", although the lookup works at run time when the extension returns `Pal.xaml`. `a_computed_source_never_reaches_the_loader` covers the run-time half, but not a theme job.

The condition is deliberate. `tracking/deviations/09-11-compiler-constructs.md` says that "a by-use theme job knows all keys at build time" and that an opted-out dictionary turns the check off. That premise is false for a computed Source, and the record does not say that such pages are refused. `xamlc:Compile="False"` avoids the error, but it also lets the Source reach the runtime loader.

**Fix:** Record that the scope has an unknown dictionary, and return `None` for it. Add a theme job with a computed Source to the tests.

```rust
if dictionary && let Some(source) = node.attribute("Source") {
    if is_computed(source) && !opted_out(node) {
        self.unknown = true; // new field; `defines` sets `result = None` when it is set
    } else {
        self.sources.push(package_path(file, source));
    }
}
```

If the refusal is intended, say so in that record and name the computed Source in the error text.

### WR-04: An absolute Source with dot segments is refused

**File:** `crates/uno-xamlc/src/coverage.rs:27-34`
**Classification:** WARNING
**Issue:** For `ms-appx:///` and `ms-resource:///Files/`, `package_path` returns the rest of the URI unchanged. Only relative and rooted paths have `.` and `..` resolved. At run time `Uri::combine` removes dot segments from absolute URIs too (`crates/uno-types/src/uri.rs:187-195`).

**Failure:** `Source="ms-appx:///A/../B/Pal.xaml"` and `Source="ms-appx:///B/./Pal.xaml"` fail the build with "is not a ResourceDictionary in the compile set", although `B/Pal.xaml` is in the set. The relative form `../B/Pal.xaml` is accepted. Writing the path without dot segments avoids the error.

**Fix:** Send the absolute path through the same loop.

```rust
let absolute = source
    .strip_prefix("ms-appx:///")
    .or_else(|| source.strip_prefix("ms-resource:///files/"));
let mut parts: Vec<_> = file.split('/').collect();
parts.pop();
if absolute.is_some() || source.starts_with('/') {
    parts.clear();
}
for segment in absolute.unwrap_or(&source).split('/') {
    match segment {
        // The run-time URI code keeps empty segments of an absolute path.
        "" if absolute.is_none() => {}
        "." => {}
        // the other arms are unchanged
    }
}
```

### WR-05: A Binding with a text Converter compiles, then panics

**File:** `crates/uno-xamlc/src/emit/markup.rs:254-262`
**Classification:** WARNING
**Issue:** The code says that RelativeSource is the only one of these properties with a type of its own, so a text value for any other is emitted with `.expect("literal argument")`. `Binding.Converter` has a type too: `IValueConverter` (`crates/uno-meta/src/generated.rs:17277`). 09-21 found that a Binding takes any object as its Converter. A string is not an object, and `set_value` refuses it.

**Failure:** `Text="{Binding A, Converter=Foo}"`, for example with a forgotten `{StaticResource ...}`, compiles without a diagnostic. The page contains:

```rust
obj2.set_value(PropertyIndex(2754), uno_props::Value::Str("Foo".into())).expect("literal argument");
```

Run on its own, that `set_value` returns `Err(TypeMismatch)`, so the page panics when it is activated. The loader returns an error with a position. 09-21 made the same mistake with `RelativeSource=Self` a recorded error. I rated this as a Warning, like WR-07 in `09-REVIEW.md`, because it is an authoring error that shows the first time the page opens.

**Fix:** Treat both properties as typed and correct the comment. Add the case to `MissingKeys.xaml`, beside `TextSource`.

```rust
// RelativeSource and Converter do not take text.
Arg::Text(_) => !matches!(key, "RelativeSource" | "Converter"),
```

The text is known at build time, so a positioned build error would be better still.

### WR-06: `stop_tracking` called during a refresh does not stop the binding

**File:** `crates/uno-xamlc/src/bind/bindable.rs:354-362`
**Classification:** WARNING
**Issue:** `Link::stop` releases the sources but leaves `pending` set. The loop in `Link::refresh` (lines 393-398) then runs `apply` again, and `link.read` registers the source watches again. The generated `apply` closure does not check `__initialized`.

**Failure:** This needs a specific order of events. A refresh writes the target. A callback of that write changes the observed source, which sets `pending`, and then calls `stop_tracking()`. When the callback returns, the loop runs once more and watches the source again. Later source changes keep updating the target, although the app stopped tracking. Write-back does stop, because `__write_N` checks `__initialized`. This is from reading the code; I did not run it.

**Fix:** Clear the flag in `stop`, and test the sequence above.

```rust
pub fn stop(&self, owner: Option<&dyn uno_binding::BindableObject>) {
    self.pending.set(false);
    // unchanged
}
```

---

_Reviewed: 2026-12-26T15:44:12Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

## Disposition (2026-12-26)

| Finding | Result |
|---|---|
| WR-01, WR-02 | Not a trimming defect today. Tooltips set as a property never register in either build, so no style is missing. The cause is in `deferred-items.md` with the two rules its fix needs |
| WR-03, WR-04, WR-05 | Fixed by 09-27 |
| WR-06 | Fixed by 09-28 |

---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
reviewed: 2026-12-19T01:38:47Z
depth: standard
files_reviewed: 124
files_reviewed_list:
  - .github/workflows/ci.yml
  - Cargo.toml
  - bindings/c/uno.h
  - bindings/c/uno_generic.h
  - crates/uno-appmodel/Cargo.toml
  - crates/uno-appmodel/src/application_data.rs
  - crates/uno-appmodel/src/application_languages.rs
  - crates/uno-appmodel/src/clipboard.rs
  - crates/uno-appmodel/src/data_package.rs
  - crates/uno-appmodel/src/display_information.rs
  - crates/uno-appmodel/src/launcher.rs
  - crates/uno-appmodel/src/lib.rs
  - crates/uno-appmodel/src/resource_loader.rs
  - crates/uno-appmodel/src/resw.rs
  - crates/uno-appmodel/src/storage_file.rs
  - crates/uno-appmodel/src/ui_settings.rs
  - crates/uno-appmodel/tests/appmodel.rs
  - crates/uno-appmodel/tests/resource_loader.rs
  - crates/uno-binding/src/default_value_converter.rs
  - crates/uno-binding/src/dynamic_value_converter.rs
  - crates/uno-capi/Cargo.toml
  - crates/uno-capi/src/exports.rs
  - crates/uno-capi/src/foreign_bindable.rs
  - crates/uno-capi/src/foreign_class.rs
  - crates/uno-capi/src/handles.rs
  - crates/uno-capi/src/host_contract.rs
  - crates/uno-capi/src/lib.rs
  - crates/uno-capi/src/status.rs
  - crates/uno-capi/tests/capi.rs
  - crates/uno-capi/tests/host_contract.rs
  - crates/uno-element/src/activation.rs
  - crates/uno-element/src/button.rs
  - crates/uno-element/src/content_control.rs
  - crates/uno-element/src/content_presenter.rs
  - crates/uno-element/src/control.rs
  - crates/uno-element/src/element_stub.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/framework_template.rs
  - crates/uno-element/src/hit_test.rs
  - crates/uno-element/src/items_panel_template.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/page.rs
  - crates/uno-element/src/selector.rs
  - crates/uno-element/src/visual_state_manager.rs
  - crates/uno-element/src/visual_tree_helper.rs
  - crates/uno-element/src/window.rs
  - crates/uno-element/tests/activation.rs
  - crates/uno-element/tests/application.rs
  - crates/uno-element/tests/button.rs
  - crates/uno-element/tests/element_stub.rs
  - crates/uno-element/tests/hit_test.rs
  - crates/uno-element/tests/input_rows.rs
  - crates/uno-element/tests/manipulations.rs
  - crates/uno-element/tests/pointer_capture.rs
  - crates/uno-element/tests/text_input.rs
  - crates/uno-element/tests/tool_tip.rs
  - crates/uno-host-headless/src/headless_host.rs
  - crates/uno-host-headless/src/input.rs
  - crates/uno-host-headless/src/lib.rs
  - crates/uno-host-headless/tests/window.rs
  - crates/uno-host-win32/Cargo.toml
  - crates/uno-host-win32/src/element_host.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/host_services.rs
  - crates/uno-host-win32/src/lib.rs
  - crates/uno-host/src/lib.rs
  - crates/uno-host/src/services.rs
  - crates/uno-imaging/Cargo.toml
  - crates/uno-imaging/src/bitmap_image.rs
  - crates/uno-imaging/src/lib.rs
  - crates/uno-imaging/src/ms_appdata.rs
  - crates/uno-imaging/src/ms_appx.rs
  - crates/uno-imaging/src/package_provider.rs
  - crates/uno-meta/src/generated.rs
  - crates/uno-meta/tests/meta.rs
  - crates/uno-props/src/class_vtable.rs
  - crates/uno-props/src/diagnostics.rs
  - crates/uno-props/src/lib.rs
  - crates/uno-props/src/markup_service.rs
  - crates/uno-props/tests/diagnostics.rs
  - crates/uno-styling/src/application.rs
  - crates/uno-styling/src/resource_dictionary.rs
  - crates/uno-styling/src/scoped_resources.rs
  - crates/uno-styling/tests/application.rs
  - crates/uno-styling/tests/resource_dictionary.rs
  - crates/uno-text/src/font_details_cache.rs
  - crates/uno-text/tests/fonts.rs
  - crates/uno-theme-fluent/Cargo.toml
  - crates/uno-theme-fluent/build.rs
  - crates/uno-theme-fluent/src/lib.rs
  - crates/uno-theme-fluent/tests/corpus.rs
  - crates/uno-theme-fluent/tests/template_contract.rs
  - crates/uno-xaml/Cargo.toml
  - crates/uno-xaml/src/context.rs
  - crates/uno-xaml/src/deferred.rs
  - crates/uno-xaml/src/error.rs
  - crates/uno-xaml/src/lib.rs
  - crates/uno-xaml/src/loader.rs
  - crates/uno-xaml/src/markup_extensions.rs
  - crates/uno-xaml/src/namespace.rs
  - crates/uno-xaml/src/node.rs
  - crates/uno-xaml/src/object_writer.rs
  - crates/uno-xaml/src/parser.rs
  - crates/uno-xaml/src/scanner.rs
  - crates/uno-xaml/src/type_registry.rs
  - crates/uno-xaml/src/xuid.rs
  - crates/uno-xaml/tests/conditional.rs
  - crates/uno-xaml/tests/deferred.rs
  - crates/uno-xaml/tests/diagnostics.rs
  - crates/uno-xaml/tests/dictionary.rs
  - crates/uno-xaml/tests/loader.rs
  - crates/uno-xaml/tests/markup_extensions.rs
  - crates/uno-xaml/tests/parse.rs
  - crates/uno-xaml/tests/resources.rs
  - crates/uno-xaml/tests/templates.rs
  - tests/c/capi_harness.c
  - tests/c/readiness_gate.c
  - tools/api-gen/src/lib.rs
  - tools/xtask/Cargo.toml
  - tools/xtask/src/capi.rs
  - tools/xtask/src/corpus_unknowns.rs
  - tools/xtask/src/main.rs
  - tools/xtask/src/port_status.rs
  - tools/xtask/src/xaml_strict.rs
findings:
  critical: 2
  warning: 10
  info: 7
  total: 19
  necessity: 1
status: issues_found
---

# Phase 6: Code Review Report

**Reviewed:** 2026-12-19T01:38:47Z
**Depth:** standard
**Files Reviewed:** 124
**Status:** issues_found

## Narrative Findings (AI reviewer)

## Summary

Scope: the 124 files in the phase list (diff base `527fbb9`). I read the new source in full: `uno-xaml`, `uno-appmodel`, `uno-imaging` ms-appx/ms-appdata/package provider, the `uno-capi` exports, host contract, foreign classes and bindable, `uno-host` services, the Win32 and headless host services, `uno-element` window, element stub, button and hit test, `uno-styling` application, `uno-theme-fluent`, and the xtask gates. For the large edited files (`exports.rs`, `host.rs`, `class_vtable.rs`, `diagnostics.rs`, the binding and imaging edits) I reviewed the Phase 6 diff. Test files, the generated tables and the C headers were checked only for test reliability and wire-shape consistency, not line by line. I did not re-report anything already in `deferred-items.md` or `tracking/deviations/06-*.md`.

What looks sound: the scanner limits and DTD refusal, the markup-extension nesting cap, `ms_appx::resolve`, the host-contract input validation, and the guard/catch at the C ABI.

Main concerns:
- Untrusted XAML can crash the process through unbounded recursion in `ResourceLoader::lookup`. A stack overflow aborts; it is not a panic `guard` can catch.
- The core check on `ms-appdata:///` paths (T-06-13) does not refuse backslashes. Only the in-tree hosts' canonical-path re-check stops traversal; a C host that trusts the core is exposed.
- The C ABI host-services install breaks its own append-only contract.
- Several loader and runtime correctness gaps: namespace prefix scoping, ElementStub parent slots, unbounded deferred-error growth, and a strict gate that never materializes the Fluent entries.

## Critical Issues

### CR-01: Unbounded recursion in `ResourceLoader::lookup` lets untrusted XAML overflow the stack

**File:** `crates/uno-appmodel/src/resource_loader.rs:86-93` (reached from `crates/uno-appmodel/src/resource_loader.rs:201-213` and `crates/uno-xaml/src/xuid.rs:97-99`)
**Issue:** `lookup` handles a key that starts with `/` by splitting off the next segment and calling itself on the rest. Nothing limits the depth, and the call is not a tail call because the temporary `ResourceLoader` (a `String`) is dropped after it returns. Each level consumes two characters of a key like `////...`. `resolve_resource_uri("ms-resource:///Map//////...")` returns `ResourceUri::String { key: "/////..." }` (the leading slashes of `key` are never trimmed). `resolve_ms_resource` passes that key to `loader.lookup`. So a single attribute such as `Text="ms-resource:///M/<20k slashes>"` in XAML loaded through `uno_xaml_load` or `XamlReader::load` (both with the untrusted 1 MiB limit) recurses tens of thousands of levels. A stack overflow aborts the process. It is not a panic, so the C-ABI `guard`/`catch_unwind` cannot catch it, and the parser's contract ("hostile input returns a positioned error; it never panics") does not hold.
**Fix:** Iterate instead of recursing, and resolve only one `/File/` level, as Uno's `"/[file]/[name]"` form does:
```rust
pub fn lookup(&self, key: &str) -> Result<Option<String>, ReswError> {
    if let Some(rest) = key.strip_prefix('/') {
        let Some((file, name)) = rest.split_once('/') else { return Ok(None) };
        if name.starts_with('/') || file.is_empty() {
            return Ok(None); // not a valid "/[file]/[name]" key
        }
        return ResourceLoader::new(Some(file)).lookup_in_tables(name);
    }
    self.lookup_in_tables(key)
}
```
Also trim leading `/` from `key` in `resolve_resource_uri`, and add a regression test with a key of about 100k slashes.

### CR-02: `ms_appdata::resolve` accepts backslash traversal (T-06-13 core check incomplete)

**File:** `crates/uno-imaging/src/ms_appdata.rs:67-72, 82-101`
**Issue:** `join_checked` splits the relative part on `/` only and rejects only the segments `""`, `.` and `..`. `ms-appdata:///local/..\..\..\Windows\win.ini` produces one segment, `..\..\..\Windows\win.ini`, which passes. The result is `<root>/LocalState/..\..\..\Windows\win.ini`, which Windows path APIs treat as a traversal. Drive letters (`C:`), control characters and NUL are not refused either. `check_path` (line 105) does normalize `\` before checking, so the two entry points disagree. The path reaches the host's `read_file` from `<Image Source="ms-appdata:///...">` in untrusted XAML (`bitmap_image.rs` `start_load`), from `StorageFile::get_file_from_application_uri_async`, and through `resolve_app_data_uri`. The Win32 and headless hosts re-check the canonical path against the root (`host_services.rs:346-351`, `headless_host.rs:181-185`), which is why the in-tree hosts are safe. The C ABI documents `read_file` as receiving a path "under the application data root" (`host_contract.rs:240-241`, `uno_generic.h`), so a C host that relies on the core's guarantee reads arbitrary files.
**Fix:** Apply the same rules as `ms_appx::resolve`:
```rust
fn join_checked(folder: &str, relative: &str) -> Result<String, AppDataError> {
    let relative = relative.split(['?', '#']).next().unwrap_or("");
    if relative.is_empty()
        || relative.contains('\\')
        || relative.chars().any(char::is_control)
        || relative.split('/').any(|s| matches!(s, "" | "." | "..") || s.contains(':'))
    {
        return Err(AppDataError::Escapes(relative.to_string()));
    }
    Ok(format!("{folder}/{relative}"))
}
```
Percent-decode before the check, as `ms_appx` does. Add tests for the `..\`, `C:` and `%2e%2e` forms.

## Warnings

### WR-01: `uno_host_services_install` rejects first-version tables, breaking the append-only contract

**File:** `crates/uno-capi/src/host_contract.rs:497-505, 517-519`
**Issue:** The Phase 6 slots were appended to `UnoHostServices`, but the C entry point still requires `size >= sizeof(UnoHostServices)` (the new, larger size). A C host built against the Phase 5 header passes the old size with `abi_version == 1` and now gets `UNO_ERR_INVALID_ARGUMENT`, so it loses `request_frame`, cursor and capture as well. This contradicts the module's own rule ("leading `size` for append-only growth") and `uno_host::services`, which accepts `HOST_SERVICES_V1_SIZE` and reads the newer slots as absent. Line 518 also hard-codes `size: HOST_SERVICES_SIZE`, so simply relaxing the check would make the core read past a short host table.
**Fix:** Accept `size >= HOST_SERVICES_V1_SIZE`. Copy `min(size, sizeof)` bytes into a zeroed `UnoHostServices` (all-zero is `None` for each `Option<extern fn>`), and pass the host's real `size` through so `current_phase6()` reads the Phase 6 slots as absent. Replace the `small table` test so that a v1-sized table is accepted, and keep rejection for anything below v1.

### WR-02: `Launcher.LaunchUriAsync` passes drive paths and `file:` URIs to `ShellExecuteW("open")`

**File:** `crates/uno-appmodel/src/launcher.rs:35-42`, `crates/uno-host-win32/src/host_services.rs:296-315`
**Issue:** `is_absolute_uri` accepts any RFC 3986 scheme, including the single letter `C` in `C:\Windows\System32\cmd.exe` and `file:///...`. The Win32 host hands the string to `ShellExecuteW` with the `open` verb, which runs executables and opens arbitrary local files. WinRT's `LaunchUriAsync` refuses `file:` URIs for this reason. Any app that forwards user or remote data (a hyperlink from content, for example) to `Launcher` becomes a local-execution primitive.
**Fix:** In the core, refuse `file` and single-letter schemes (drive paths) with `ApiError::InvalidArgument`, matching WinRT. In the Win32 host, re-check the scheme before calling `ShellExecuteW`.

### WR-03: Win32 clipboard read scans for a NUL with no bound

**File:** `crates/uno-host-win32/src/host_services.rs:252-258` (and 281-290)
**Issue:** `on_clipboard_get` walks `*data.add(len) != 0` over memory another process supplied. The system does not enforce NUL termination of `CF_UNICODETEXT`, so a process that sets an unterminated block makes the host read past the allocation, either crashing or copying adjacent heap. Separately, in `on_clipboard_set`, when `SetClipboardData` fails the `GlobalAlloc` block is never freed.
**Fix:** Bound the scan by `GlobalSize(handle) / 2` (`windows-sys` `Win32_System_Memory` already has `GlobalSize`). In `on_clipboard_set`, call `GlobalFree(block)` when `SetClipboardData` returns null.

### WR-04: `Clipboard` mixes stale and foreign data into `GetContent`

**File:** `crates/uno-appmodel/src/clipboard.rs:31-47`
**Issue:**
1. `set_content` pushes text to the OS only when the package has text. A package with only HTML, a URI or a bitmap leaves the previous OS text in place, and `get_content` then reports that old text as the package's `Text` format.
2. After another app replaces the clipboard, `get_content` still returns this app's in-memory HTML, URI and other formats next to the other app's text.

Uno's Skia clipboard reads the OS state; it does not merge.
**Fix:** In `set_content`, call `clipboard_set("")` when the package has no text. In `get_content`, drop `BUFFER` when the OS text differs from the buffered package's text, because another writer owns the clipboard now.

### WR-05: Prefixes in attribute values resolve against the first document-wide declaration, ignoring XML scoping

**File:** `crates/uno-xaml/src/object_writer.rs:218-246`, `crates/uno-xaml/src/markup_extensions.rs:356-367`, `crates/uno-xaml/src/parser.rs:164`
**Issue:** The parser collects every element's `xmlns` declarations into one flat `doc.namespaces` list. `DocumentInfo::namespace` and `MarkupContext::namespace` take the first entry whose prefix matches. Element names are resolved correctly by `roxmltree`, but prefixes inside attribute values are not:
- `TargetType="local:Foo"` and `{x:Type local:Foo}`
- a custom `{local:MyExtension}`
- `Setter.Property="local:Owner.Prop"`
- `TemplateBinding` owner names
- the default namespace used by `x:Uid` member resolution

All of these resolve against whichever declaration of the prefix came first in the document, not the one in scope. A document that redeclares `local` (or the default namespace) in a subtree, common in merged and generated XAML, silently picks the wrong type or fails with "unknown type".
**Fix:** Record the in-scope namespace map on each `StartObject` (the scanner already has the element's full scope from `node.namespaces()`). Carry it into `ObjectNode` and resolve value prefixes from the node's own map.

### WR-06: `ElementStub::materialize` silently fails outside `Panel` and `Border` parents; the name is lost when placement fails

**File:** `crates/uno-element/src/element_stub.rs:136-155, 212-255`; `crates/uno-xaml/src/deferred.rs:131-142`
**Issue:** `slot_of` recognizes only `Panel.Children` and `Border.Child`. A deferred element whose parent is a `ContentControl`, `UserControl` or `Page` (`Content`), a `ContentPresenter`, a `ScrollViewer`, or any other single-child host never materializes. `FindName` keeps returning the stub and `x:Load="True"` does nothing, with no error or diagnostic. Uno's `SwapViews` replaces the stub among the parent's visual children generically.

Also, when `fill` fails after `replay_deferred` has run, the stub's name has already been unregistered (`deferred.rs:132-141`) and re-registered for the newly built element. That element is not placed (`placed == false`) and is then dropped from the stub, so the namescope points at an orphan element and the stub is no longer findable.
**Fix:** Add slots for the `Content` of `ContentControl`/`UserControl`/`Page`, `ContentPresenter.Content`, and the generic single-child hosts, or swap through `live_tree` children as Uno does. Check `slot_of` before running the builder (already done), and if `fill` fails, re-register the name on the stub.

### WR-07: `DEFERRED_ERRORS` grows without bound in production

**File:** `crates/uno-xaml/src/object_writer.rs:1145-1169` (pushed from lines 506, 1207, 1229, 1332-1336; `deferred.rs:153-157`)
**Issue:** Every failed lazy-entry materialization and every failed template member during replay pushes a `XamlError` (holding several `String`s) onto a thread-local `Vec`. The only drain is `take_deferred_errors`, which only tests call; neither the hosts nor the C ABI drain it, and there is no ABI export for it. A long-running app that keeps instantiating a template with one failing member (an unresolved resource, for example) leaks memory without limit. That breaks the T-06-08 rule that diagnostics are bounded (`MAX_DIAGNOSTIC_RECORDS`). The failures also never surface to a C host.
**Fix:** Cap the list as `diagnostics::push` does, or route these errors through `diagnostics::record_always` with their position, so they share the bounded store. Expose a drain or count through the C ABI.

### WR-08: The `xaml-strict` gate never materializes the Fluent entries, so its "loads clean" check is close to vacuous

**File:** `tools/xtask/src/xaml_strict.rs:85-94`
**Issue:** `check_merged_theme` calls `uno_theme_fluent::install()` and then reads `diagnostics::take_records()`. But `add_entry` (`object_writer.rs:1137-1141`) stores every dictionary entry as a lazy recipe, so `install` builds no style, setter, template or theme-resource reference, and nothing resolves. Failures that would occur on materialization go to `DEFERRED_ERRORS`, which the gate never reads. The module doc's claim that inside the merged dictionary every key resolves is therefore untested by CI.
**Fix:** After `install()`, enumerate every key (top level and each theme dictionary) and look it up so it materializes, ideally under each theme. Apply every `ControlTemplate` found to a fresh control of its `TargetType` when that type is ported. Report `take_deferred_errors()` and the diagnostic records as findings.

### WR-09: The Win32 host holds the `CORE` `RefCell` borrow while app and element-tree callbacks run

**File:** `crates/uno-host-win32/src/host.rs:155-168` (`on_pointer`), `228-274` (`deliver_input`/`on_keyboard_input`, called under `with_core` at lines 540-579), `347-367` (`Window::activate` inside `core.start`)
**Issue:** `with_core` takes `CORE.try_borrow_mut()` and runs input dispatch, which raises routed events into app handlers and foreign callbacks, and `Window.Activate`, which raises `Activated`, all while the borrow is held. Any nested `with_core` silently does nothing because of `try_borrow_mut`, including:
- `HostServices::request_frame` → `on_services_frame` → `on_request_frame`
- the dispatcher's `request_frame` callback
- anything else that needs the core

This breaks the project rule against holding a RefCell borrow across callbacks (ADR 0003). The visible effect is lost frame requests during input: the pointer path covers for it with an explicit `request_redraw`, but the keyboard and focus paths rely on the next `about_to_wait` pump.
**Fix:** Copy what the dispatch needs out of `Core` (the app is the hard part; move it into its own `RefCell` or take it out with `Option::take` for the duration of the call). Release the borrow, dispatch, then re-borrow to request a redraw.

### WR-10: Named arguments of custom markup extensions are not converted for enum, struct or object properties

**File:** `crates/uno-xaml/src/markup_extensions.rs:743-762`
**Issue:** `typed_argument` converts text only for bool, i32, i64 and f32/f64 properties. For an enum (`Mode=Fast`), struct (`Margin=4`), brush or other object-typed property, the raw `Value::Str` reaches `extension.set_value`, which refuses it with `InvalidArgument`, so the load fails. WinUI converts through the member's type converter. The loader already has the right converter in `type_registry::convert_string`.
**Fix:**
```rust
fn typed_argument(value: Value, property: PropertyIndex, key: &str) -> Result<Value, MarkupExtensionError> {
    match &value {
        Value::Str(text) => type_registry::convert_string(property, text)
            .map_err(|m| invalid(format!("{key}: {m}"))),
        _ => Ok(value),
    }
}
```

## Info

### IN-01: `x:Uid` suffixes are applied in nondeterministic order

**File:** `crates/uno-appmodel/src/resource_loader.rs:115-129`, `crates/uno-appmodel/src/resw.rs:45`
**Issue:** `suffixes_for` iterates a `HashMap`, so when two suffixes resolve to the same property (`Title.Text` and `Title.[using:Microsoft.UI.Xaml.Controls]TextBlock.Text`), which value wins changes from run to run.
**Fix:** Store entries in a `BTreeMap`, or keep file order with an index.

### IN-02: A `.resw` `<value>` loses text after a comment or CDATA split

**File:** `crates/uno-appmodel/src/resw.rs:73`
**Issue:** `v.text()` returns only the first text child, so `<value>a<!--x-->b</value>` yields `a`.
**Fix:** Concatenate every text and CDATA descendant of `<value>`.

### IN-03: `map_api_error` collapses `NotFound` and `AccessDenied` into `UNO_ERR_INVALID_ARGUMENT`

**File:** `crates/uno-capi/src/status.rs:899-907`
**Issue:** A host cannot tell a missing file from an access-denied path from a malformed URI without parsing the message string.
**Fix:** Add `UNO_ERR_NOT_FOUND` and `UNO_ERR_ACCESS_DENIED` (append-only status codes) before the APP-05 exports ship.

### IN-04: Impossible-state guard: recipe downcast fallbacks build a placeholder `Border`

**File:** `crates/uno-xaml/src/object_writer.rs:1317-1320`, `crates/uno-xaml/src/deferred.rs:125-128`, `crates/uno-xaml/src/object_writer.rs:1193-1195`; similarly `crates/uno-capi/src/foreign_class.rs:249-251` and the other trampolines' `lookup` `None` arms
**Category:** necessity
**Issue:** `replay_template_ir` and `replay_deferred` are only ever installed with a `TemplateRecipe`/`DeferredRecipe` context (the comments say so: `build_template` and `build_stub` are the only constructors), so the downcast cannot fail. Likewise, a foreign trampoline is put into a vtable only when its slot is filled, and callbacks are never cleared. The fallbacks (an invented `Border`, `Value::Null`, `SizeF::default()`) would hide a real bug instead of reporting it. This rests on judgment: the invariant is enforced by construction, not by type.
**Fix:** Keep the branch, but record a deferred error or `debug_assert!` so a future misuse is visible, or document the invariant at the factory constructor.

### IN-05: `uno_theme_fluent::install` registers a duplicate package provider on retry after a failed load

**File:** `crates/uno-theme-fluent/src/lib.rs:82-90`
**Issue:** The provider is appended before the load. If the load fails, `INSTALLED` stays `None` and the next `install()` appends the same provider again, because registration is append-only.
**Fix:** Track the provider registration separately (a thread-local `bool`), or register it only once the load succeeds.

### IN-06: `ButtonBase` marks every pointer release as handled, even without a tracked press

**File:** `crates/uno-element/src/button.rs:211-228`
**Issue:** A right-button release, or a release that was not preceded by this button's left press, still sets `Handled`. WinUI's `OnPointerReleased` handles only when the left button was down on the button (`m_bIsPointerLeftButtonDown`). Parents then miss releases that WinUI would have bubbled to them.
**Fix:** Call `set_handled(true)` only when `perform` is true, or when the released button is the left button.

### IN-07: `Window::is_window` and `Application::start_with_object` edge cases

**File:** `crates/uno-element/src/window.rs:135-137`, `crates/uno-styling/src/application.rs` (`start_with_object`)
**Issue:** `is_window` compares vtable pointers, so a `Window` subclass (foreign or Rust) is not a window. A second `start_with_object` replaces `WINDOW` and drops the previous window without `Close`, so its `Closed` handlers never run.
**Fix:** Use `is_assignable_from(TYPE_WINDOW, type_index)`. Refuse a second start, or close the old window first.

---

_Reviewed: 2026-12-19T01:38:47Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
fixed_at: 2026-12-19T01:55:40Z
review_path: .planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-REVIEW.md
iteration: 1
findings_in_scope: 12
fixed: 10
skipped: 2
status: partial
---

# Phase 6: Code Review Fix Report

**Fixed at:** 2026-12-19T01:55:40Z
**Source review:** .planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-REVIEW.md
**Iteration:** 1
**Scope:** Critical and Warning (CR-01, CR-02, WR-01..WR-10). Info findings (IN-01..IN-07) are out of scope and stay in REVIEW.md.

**Summary:**
- Findings in scope: 12
- Fixed: 10 (WR-06 and WR-09 are partial; see their notes)
- Skipped: 2 (WR-05, WR-08)

## Fixed Issues

### CR-01: Unbounded recursion in `ResourceLoader::lookup` lets untrusted XAML overflow the stack

**Files modified:** `crates/uno-appmodel/src/resource_loader.rs`, `crates/uno-appmodel/tests/resource_loader.rs`
**Commit:** 633332e
**Applied fix:** `lookup` walks the `/[file]/[name]` prefixes in a loop instead of recursing, so it gives the same result as Uno's recursive form in constant stack. Table search moved into `lookup_in_tables`. The regression test `a_deep_slash_ms_resource_key_does_not_recurse` runs a 200,000-slash `ms-resource:` URI and key on a 256 KiB stack. Without the fix it aborted with `STATUS_STACK_OVERFLOW`; with the fix it passes.

### CR-02: `ms_appdata::resolve` accepts backslash traversal (T-06-13 core check incomplete)

**Files modified:** `crates/uno-imaging/src/ms_appdata.rs`, `crates/uno-appmodel/tests/appmodel.rs`
**Commit:** 877ae70
**Applied fix:** `join_checked` now refuses `\`, `:` (drive letters and alternate streams) and control characters (including NUL), in addition to empty, `.` and `..` segments. `resolve` and `check_path` both go through it. A unit test covers the `..\`, `a/..\x`, `C:`, `a.txt:stream`, NUL and newline forms, and the `resolve_app_data_uri` test also refuses `..\..\..\Windows\win.ini` and `C:/...`. Percent-decoding was not added: `ms_appdata` never decodes, so `%2e%2e` reaches the host as a literal file name and cannot traverse.

### WR-01: `uno_host_services_install` rejects first-version tables, breaking the append-only contract

**Files modified:** `crates/uno-capi/src/host_contract.rs`, `crates/uno-capi/tests/host_contract.rs`, `bindings/c/uno_generic.h` (regenerated with cbindgen)
**Commit:** 2f81367
**Applied fix:** The C entry now accepts `size >= HOST_SERVICES_V1_SIZE`. It copies `min(size, sizeof(UnoHostServices))` bytes into a zeroed table, so entries past an older host's size read as `None`. It passes the host's size (capped at the current size) to `uno_host::services`, which already treats the Phase 6 slots as absent for a v1-sized table. Const assertions tie the C mirror's v1 size and full size to `uno_host::services`. The two "small table" tests now use `V1 - 1`. A new test, `host_services_install_accepts_a_first_version_table`, installs a buffer of exactly v1 size, checks that `request_frame` reaches the host, and checks that `launch_uri` reads as absent. The doc comments were updated and `uno_generic.h` regenerated. `cargo xtask capi-header-check` passes.

### WR-02: `Launcher.LaunchUriAsync` passes drive paths and `file:` URIs to `ShellExecuteW("open")`

**Files modified:** `crates/uno-appmodel/src/launcher.rs`, `crates/uno-appmodel/tests/appmodel.rs`, `crates/uno-host-win32/src/host_services.rs`
**Commit:** e29e947
**Applied fix:** The core `Launcher` refuses `file:` and one-letter schemes (drive paths) with `ApiError::InvalidArgument`. The Win32 `on_launch_uri` checks the scheme again before calling `ShellExecuteW`. The launcher test covers `C:\...`, `c:/...`, `file:///...` and `FILE://...`, and asserts that none of them reached the host. The Win32 check has no automated test: that would mean calling the real `ShellExecuteW`, as already noted in deferred-items.md under 06-08.

### WR-03: Win32 clipboard read scans for a NUL with no bound

**Files modified:** `crates/uno-host-win32/src/host_services.rs`
**Commit:** 3336b87
**Applied fix:** `on_clipboard_get` stops the NUL scan at `GlobalSize(handle) / 2`. `on_clipboard_set` calls `GlobalFree(block)` when `SetClipboardData` fails or `GlobalLock` returns null. No new dependency or feature was needed: `GlobalSize` is in `Win32_System_Memory` and `GlobalFree` in `Win32_Foundation`, both already enabled. **No automated regression test:** a test would have to write an unterminated block to the developer's real clipboard, as deferred-items.md 06-08 notes. Verified by build, clippy and review only.

### WR-04: `Clipboard` mixes stale and foreign data into `GetContent`

**Files modified:** `crates/uno-appmodel/src/clipboard.rs`, `crates/uno-appmodel/tests/appmodel.rs`
**Commit:** cc2589f
**Applied fix:** `set_content` always calls `clipboard_set`, with the package's text or `""`. `get_content` compares the OS text with the buffered package's text. When they differ, another app owns the clipboard: the buffer is dropped and only the OS text is returned. When the host reports no text, the buffer is kept, because a host without a clipboard slot also reports none. The test `clipboard_does_not_mix_stale_or_foreign_formats` covers both scenarios from the review.

### WR-06: `ElementStub::materialize` silently fails outside `Panel` and `Border` parents; the name is lost when placement fails

**Files modified:** `crates/uno-element/src/element_stub.rs`, `crates/uno-element/tests/element_stub.rs`
**Commit:** 7e16abb
**Applied fix:** `Slot::BorderChild` is replaced by a generic `Slot::Content(host, prop)`. It uses the `[ContentProperty]` of the host's type (walking base types): `Border.Child`, `ContentControl`/`UserControl`/`Page.Content`, `ContentPresenter.Content`, `ScrollViewer.Content`, and others. For a templated ContentControl, whose content is the presenter's visual child, the swap is done on the templated parent first, so the presenter's `TemplateBinding` carries the change. When `fill` fails, `restore_name` gives the `x:Name` back to the stub. It uses the template namescope, or the nearest ancestor standard namescope that held the name. The test `a_stub_as_content_control_or_user_control_content_materializes` covers materialize and dematerialize for ContentControl and UserControl.
**Partial / requires human verification:** the templated-ContentControl path and the name-restore path have no dedicated test. With the current hosts, placement does not fail once a slot was found, so the restore path cannot be reached from a test.

### WR-07: `DEFERRED_ERRORS` grows without bound in production

**Files modified:** `crates/uno-xaml/src/object_writer.rs`
**Commit:** a1aa484
**Applied fix:** `record_deferred_error` stops adding errors at `uno_props::diagnostics::MAX_DIAGNOSTIC_RECORDS` (the T-06-08 bound) until the next `take_deferred_errors`. The unit test `deferred_errors_are_bounded_between_takes` covers it. **Not done:** a C ABI drain or count export. It would be a new export on the ABI surface, so the owner should decide on it, together with IN-03's status codes.

### WR-09: The Win32 host holds the `CORE` `RefCell` borrow while app and element-tree callbacks run

**Files modified:** `crates/uno-host-win32/src/host.rs`
**Commit:** cd15fb3
**Applied fix:**
- The native window is kept in its own `REDRAW_WINDOW` thread-local. `on_request_frame` (the dispatcher's `request_frame` and `HostServices::request_frame`) no longer goes through `with_core`, so a frame request raised under the core borrow is not dropped. That was the visible bug.
- `Window.Activate` now runs in `resumed` after `start` returns, with the core borrow released. `start` returns `Ok(true)` only when it created the window, so Activate still runs once.
- The window cell is cleared at teardown.

**Partial / requires human verification:** input dispatch (`app.input`), the dispatcher pump and `app.frame` still run under the `CORE` borrow. Removing those borrows means moving the app and dispatcher out of `Core`, which is a host restructure to plan separately. No automated test: the path needs a live winit event loop. Verified by build, clippy and the existing `uno-host-win32` tests.

### WR-10: Named arguments of custom markup extensions are not converted for enum, struct or object properties

**Files modified:** `crates/uno-xaml/src/markup_extensions.rs`, `crates/uno-xaml/tests/markup_extensions.rs`
**Commit:** 0b23052
**Applied fix:** `typed_argument` converts through `type_registry::convert_string`, the attribute-value converter. A property with no converter metadata keeps the raw string, as before. The test `custom_extension_named_arguments_convert_enum_struct_and_object_values` registers an extension with enum (Visibility), struct (Thickness), Brush and Int32 properties, checks each converted value, and checks that an invalid enum name is an `InvalidArgument`.

## Skipped Issues

### WR-05: Prefixes in attribute values resolve against the first document-wide declaration, ignoring XML scoping

**File:** `crates/uno-xaml/src/object_writer.rs:218-246`, `crates/uno-xaml/src/markup_extensions.rs:356-367`, `crates/uno-xaml/src/parser.rs:164`
**Reason:** The correct fix records each element's in-scope namespace map and resolves value prefixes from it. That changes the public node model: `XamlNode::StartObject`, or a new `XamlDocument` field, plus `ObjectNode`, the template/deferred replay IR, `MarkupContext`, and 18 `namespace()`/`resolve_type_name()` call sites. It is a cross-cutting refactor of the loader's public data model, not a local fix. Per the project rules, a broad refactor is flagged first. A cheaper mitigation, rejecting a redeclared prefix, would break documents that load correctly today. Needs a planned task.
**Original issue:** The flat `doc.namespaces` list makes `TargetType="local:Foo"`, `{x:Type}`, custom extensions, `Setter.Property`, TemplateBinding owners and `x:Uid` resolve against the first declaration of a prefix, not the one in scope.

### WR-08: The `xaml-strict` gate never materializes the Fluent entries, so its "loads clean" check is close to vacuous

**File:** `tools/xtask/src/xaml_strict.rs:85-94`
**Reason:** I tried the suggested fix and reverted it. The trial added a `ResourceDictionary::keys` enumeration, walked the merged, theme and nested dictionaries, looked every key up under Light and Dark, and reported `take_deferred_errors()`. The gate then reported about 1,900 findings. Most are `System*Color` / `SystemAccentColor*` keys that are not resolvable in the xtask environment, plus unresolved `{StaticResource}` aliases such as `AcrylicInAppFillColorDefaultBrush`. Turning the gate on would make `cargo xtask xaml-strict` red until those are triaged and either ported, supplied by a host-side system-resource provider in the gate, or allowlisted. That is a scoping decision with porting work behind it, not a review fix. The review's point stands: the gate does not check the merged dictionary's entries today.
**Original issue:** `install()` stores every entry as a lazy recipe, so the gate's "loads clean" check never builds a style, setter, template or theme reference, and deferred errors are never read.

## Verification

All verification ran in the **main checkout** (`X:/src/uno-rust`, branch `main`, no worktree), so it can be reproduced from this tree.

- `cargo test` (workspace): 2,652 passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo run -q -p api-gen -- check`: ok.
- `cargo xtask capi-header-check`: ok (after regenerating `bindings/c/uno_generic.h` for WR-01).
- `cargo xtask capi-readiness-gate`: ok (`live_handles_zero`, `live_objects_back_to_start`, `stale_handle_after_teardown`).
- `cargo xtask stub-gate`: ok.
- `cargo xtask core-purity`: ok.

Each new regression test was checked to fail without its fix: CR-01 was confirmed by running the test against the old source (stack overflow). For the others, the old code path refuses or mis-handles the tested input.

---

_Fixed: 2026-12-19T01:55:40Z_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_

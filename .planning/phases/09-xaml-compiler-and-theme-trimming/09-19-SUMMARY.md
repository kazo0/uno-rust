---
phase: 09-xaml-compiler-and-theme-trimming
plan: "19"
subsystem: uno-xaml
tags: [xaml, loader, events, xtask, image-diff]
requires:
  - phase: "09-01"
    provides: Shared XAML front end and document information
provides:
  - EventConnector, load_component_with_events and XamlReader::load_into_with_events
  - Event lookup by name along the base types in type_registry
  - image-diff failure when no pixel was compared
affects: ["09-23", "10"]
actuals:
  tokens: 8060
  tasks: 2
  commits: 6
  plan_head_before: adeb4861f3356c701e6b2b76fb7af0ec459d0320
  plan_head_after: 4f6a256a0802f422a9418d79705b0eb923bd2fc1
tech-stack:
  added: []
  patterns: [plain function pointer seam, weak component in shared document information]
key-files:
  created:
    - crates/uno-xaml/tests/loader_events.rs
  modified:
    - crates/uno-xaml/src/loader.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/src/type_registry.rs
    - crates/uno-xaml/src/deferred.rs
    - crates/uno-xaml/src/lib.rs
    - tools/xtask/src/image_diff.rs
key-decisions:
  - The loader connects an element's events before it sets the element's properties, as WinUI does.
  - A missing connector or an x:Bind event inside a template, lazy resource or x:Load subtree fails the load, not the later instantiation.
  - IN-03 is accepted without a code change, because ten whole-theme units correctly hold no data.
requirements-completed: [XAML-05, XAML-06]
coverage:
  - id: D1
    description: A page loaded with a connector connects its event attributes and runs their handlers
    requirement: XAML-05
    verification:
      - kind: integration
        ref: crates/uno-xaml/tests/loader_events.rs#tracer_page_event_attribute_runs_the_connected_handler
        status: pass
    human_judgment: false
  - id: D2
    description: Missing connector, refused handler and x:Bind events are errors with file, line and column
    requirement: XAML-06
    verification:
      - kind: integration
        ref: cargo test -p uno-xaml --test loader_events
        status: pass
    human_judgment: false
  - id: D3
    description: image-diff fails when no pixel was compared
    verification:
      - kind: unit
        ref: tools/xtask/src/image_diff.rs#image_diff_fails_when_every_pixel_is_excluded
        status: pass
    human_judgment: false
status: complete
duration: 16 min
completed: 2026-12-25
---

# Phase 9 Plan 19: Loader event connector Summary

The runtime loader connects event attributes through a function the app supplies, and refuses them with a position otherwise. `image-diff` no longer passes when it compared nothing.

## Task commits

1. Task 1, RED: `9940bd5e` adds the tests, the event lookup and pass-through entry points.
2. Task 1, GREEN: `83defff3` connects events.
3. Task 2, RED: `7230af31` adds the zero-comparison test.
4. Task 2, GREEN: `e880690f` fixes `image-diff`.
5. Follow-up: `4f6a256a` covers event lookup on a type registered at run time and cites the scanner loop. It changes no behaviour.

`39e493ae` is the first commit of this summary, so the measured count is six.

## API for 09-23

```rust
pub type EventConnector = fn(
    component: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    event: EventIndex,
    handler: &str,
) -> bool;

pub fn load_component_with_events(component, uri, connector) -> Result<(), XamlError>;
XamlReader::load_into_with_events(text, base_uri, options, component, connector) -> Result<(), XamlError>;
type_registry::resolve_event(owner, name) -> Option<&'static EventInfo>;
```

The connector and a weak reference to the component live in the document information. Templates, `x:Load` content and lazy resources share it. A `ResourceDictionary.Source` file is a separate document and gets no connector. If a component is already gone, the element is built without its handler.

## RED evidence

- `cargo test -p uno-xaml --test loader_events` exited 101 with 1 passed and 11 failed. The tracer failed with `ms-appx:///Pages/Events.xaml:1:169: unknown member 'Checked' on 'RadioButton'`, the reason the plan gives. The passing test covers a misspelt member, which must not change.
- No evidence record was written, and `gsd_run check tdd-red-evidence` was not run, because it does not read cargo's output format.
- `cargo test -p xtask image_diff` exited 101 with 13 passed and 1 failed. The new test got `compared: 0, pass: true` and expected `pass: false`.

## Decisions

**Order.** WinUI's scanner emits directives, which include `x:ConnectionId`, and events ahead of properties (winui@14364e6c `src/dxaml/xcp/core/Parser/XamlScanner.cpp:408-416` walks the buckets of `src/dxaml/xcp/core/inc/XamlSortedAttributes.h:19-39` in order, and `ObjectWriter.cpp:1611-1622` connects at the directive). So `<CheckBox IsChecked="True" Checked="H"/>` runs H during the load. The loader does the same, and a test covers it.

**No connector.** WinUI reports `AG_E_PARSER2_NO_EVENT_ROOT`, "XamlReader.Load() does not accept event handlers" (winui@14364e6c `src/dxaml/xcp/win/agcore.debug/CommonErrors.rc:52`). The port's message also says that the event needs code-behind.

**IN-03 is accepted, not implemented.** It asks for read-only data in every unit of the whole-theme build. In `baseline/theme-size-09.json`, ten of the 112 units measure zero, and each has an empty generated `build` function. Nine contain only entries for types that are not ported: ColorSpectrum, CommandBarFlyoutCommandBar, InfoBadge, ItemContainer, MenuBarItem, PagerControl, PipsPager, RatingControl and RefreshVisualizer. The tenth, `ItemsView_themeresources`, has three empty theme dictionaries in the corpus itself. The proposed check would fail on a correct build.

## Verification

| Check | Result |
|-------|--------|
| `cargo test -p uno-xaml --test loader_events --test loader --test templates` | exit 0: 12, 23 and 8 passed |
| `cargo test -p uno-xaml`, `-p uno-xamlc --test ir_equivalence`, `-p uno-theme-fluent` | exit 0 |
| `cargo test -p uno-xaml -p uno-theme-fluent -p xtask` at `e880690f` | exit 0: 518 passed |
| `cargo test -p uno-xaml` and clippy again, after `4f6a256a` | exit 0: 228 passed |
| `cargo test -p uno-xamlc` and `-p catalog --test catalog_pages` (extra) | exit 0: 242 passed |
| `cargo test -p xtask image_diff` | exit 0: 14 passed |
| Candidates: uno-host-headless golden, hello combined, catalog goldens_catalog | exit 0: 9, 2 and 13 passed |
| `cargo xtask image-diff --all` | exit 0: 84 goldens, 0 failed |
| `cargo clippy -p uno-xaml -p xtask --all-targets -- -D warnings` | exit 0 |
| `cargo xtask stub-gate`, `core-purity`, `xaml-strict` | exit 0 each |
| `git diff --stat -- Cargo.lock tests/golden image-diff-policy.toml image-diff-policy-gl.toml` | empty |

A manual run with a sidecar that excludes the whole image printed "every pixel is excluded, nothing was compared RESULT=FAIL" and exited 1.

The full workspace suite was not run here. The orchestrator runs it after the merge.

## Deviations from Plan

**1. [Rule 2 - Missing critical functionality] Load-time check for deferred events**
- **Found during:** Task 1
- **Issue:** Template content, dictionary entries and `x:Load` elements apply their members after the load, where errors are only recorded. An event attribute there with no connector would have loaded (T-9-44).
- **Fix:** A loader-only check, `validate_events`, runs beside `validate` in those three places. It is separate because the compiler shares `validate`. It is off for permissive theme loading.
- **Files modified:** `object_writer.rs`, and `deferred.rs`, which is not in the plan's file list
- **Commit:** `83defff3`

**2. [Precondition] Candidate list**
- The plan's `image-diff --all` precondition leaves out `cargo test -p hello --test combined -- golden`. It was run as well, as in ci.yml.

**Total deviations:** 1 auto-fixed, 1 precondition correction. No scope added beyond the plan's truths.

## Open items

1. **The two backends connect events at different times.** Compiled pages connect after `initialize_component`, and compiled templates in attribute order. For markup such as `IsChecked="True" Checked="H"`, the loader runs H during the load and a compiled page does not. The loader matches WinUI. This plan may not change uno-xamlc. The Settings page sets no `IsChecked` in markup, so 09-23 is not affected.
2. **A handler name refused inside a template cannot fail the load**, because its target does not exist yet. It is a positioned error in `take_deferred_errors()` when the template is instantiated. The same applies to lazy resources and `x:Load` content.

## Known Stubs

None.

## Next Phase Readiness

09-23 can pass its connector to `load_component_with_events` in `pages::load_into`, and to `XamlReader::load_into_with_events` in the tests that load page text. The connector runs before the page's `wire` step.

## Self-Check: PASSED

All listed files and commits exist on this branch.

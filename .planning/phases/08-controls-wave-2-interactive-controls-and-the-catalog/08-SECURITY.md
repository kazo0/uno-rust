---
phase: "8"
slug: "controls-wave-2-interactive-controls-and-the-catalog"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-26"
---

# Phase 8 — Security

> Threat register, accepted risks and audit trail for the interactive controls and the catalog.

The gsd-security-auditor wrote this register on 2026-12-26, after the milestone audit found that the phase had none. It holds 95 threats: 85 closed, 3 accepted by their plans and 7 open. None is open at the blocking severity (high). T-08-12 and T-08-90 are medium; T-08-91 to T-08-95 are low. The owner has not decided on the open rows yet.

## Scope and method

- The register covers all 64 plans: 89 declared IDs, T-08-01 to T-08-89 without T-08-22 (never assigned), plus T-08-SC. The audit added T-08-90 to T-08-95.
- No ID is reused for different threats. Only T-08-SC repeats, in all 64 plans, with small wording differences.
- The code is `7ea3b6c1`. Against `5875c8bc` it differs only by one tracking note.
- **Rule for partial mitigations:** a row is closed when the threat itself is stopped at the right place, and the evidence cell names any missing clause. A row is open when the threat is not stopped.
- **Tests the auditor ran on `7ea3b6c1`, all passing** (targeted filters, not whole suites unless noted):
  - `uno-element`: `text_input` (password, edit model, NumberBox, pointer), all of `commands` and `range`, `flyouts` (ContentDialog), `focus` (reentrant), `button`, `element_stub`, `content_controls`, `dropdowns`, `image`, `keyboard_accelerators`, `virtualizing_panels` (group), `collections` (grouped), `selectors` (reorder, reentrant), `frame_navigation` (focus), `text_scale`.
  - `uno-xaml`: `templates`, `loader`. `uno-props`: `value_buffer`. `uno-styling`: `framework_theming`.
  - `uno-theme-fluent`: `keyboard_accelerator_pages`, `text_input_fluent`, `xaml_pages`.
  - `catalog`: `golden_sidecars`, `goldens_catalog`, `catalog_a11y` (`themes_leave_no_invisible_text_on_any_page`, `password_box_live_caret_contrast`), `catalog_focus`.
- Every other test cited was checked by reading only.
- **Probes** ran in a temporary crate outside the repo, with a fake launcher and no real clipboard. Rows marked "probe" rest on these.

**Paths:**

| Short form | Full path |
|---|---|
| `el` | `X:/src/uno-rust/crates/uno-element` |
| `tf` | `X:/src/uno-rust/crates/uno-theme-fluent` |
| `cat` | `X:/src/uno-rust/apps/catalog` |
| `xaml` | `X:/src/uno-rust/crates/uno-xaml` |
| `styling` | `X:/src/uno-rust/crates/uno-styling` |
| `win32` | `X:/src/uno-rust/crates/uno-host-win32` |
| `headless` | `X:/src/uno-rust/crates/uno-host-headless` |
| `dev` | `X:/src/uno-rust/tracking/deviations` |
| `ci.yml` | `X:/src/uno-rust/.github/workflows/ci.yml` |

Other paths are relative to `X:/src/uno-rust`.

## Trust Boundaries

| Boundary | Description | Data crossing |
|---|---|---|
| Clipboard, IME and keyboard to text editors | Outside text enters the edit model | UTF-16 text, offsets |
| PasswordBox secret to its outputs | Display, automation, clipboard, IME, diagnostics and goldens must not carry it | Password |
| `NavigateUri` to the OS launcher | A page or app URI reaches the shell through the host table | URI string |
| App data to controls | Items, groups, ranges, sizes and drag indices drive layout and allocation | Counts, numbers, objects |
| App handlers and commands to control state | Click, Closing, SelectionChanged, ValueChanged and focus events run app code during a change | Callbacks |
| Popup and dialog modality to input routing | Presses, Tab, Escape and accelerators must stay in the right scope | Input events |
| Automation clients to controls | Invoke and SetValue must respect the disabled and masked states | Pattern calls |
| XAML pages, URIs and package files to the loader | Page names, attribute text and package paths | Text, paths |
| OS settings to theming | Accent palette, high contrast, text scale | Registry bytes, numbers |
| Oracle captures to the CI verdict | References, sidecars, exclusions and image policy decide pass or fail | PNG, JSON |
| Tracker, ids and `ci.yml` to the gates | Dispositions and append-only ids | JSON |
| NuGet, crates and fonts to the repo | Third-party files | Binaries |

## Threat Register

Category: T tampering, R repudiation, I information disclosure, D denial of service, E elevation of privilege, S spoofing.

| ID | Plan | Cat. | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|---|
| T-08-01 | 08-01 | T | `overrides.json`, `ids.lock` | high | mitigate | `tools/api-gen/src/lib.rs` 786-814 `check_lock`, 880-882 tombstones; `ci.yml` 111-112, 201-202. `ids.lock` since `7b38e51b`: 0 lines removed | closed |
| T-08-02 | 08-01 | T | `tracking/upstream-tests` | medium | mitigate | `tools/xtask/src/port_status.rs` 281-304 rejects malformed tokens; `ci.yml` 93-94 | closed |
| T-08-03 | 08-02 | T | Button Click and Command | high | mitigate | `el/src/button.rs` 757-762, 401-407, 414-427: handlers and `CanExecute`/`Execute` run with no borrow held. Weak peer: `el/tests/buttons.rs` 316. Probe: Click re-entering, swapping `Command`, disabling, removing or re-templating the button, and `CanExecuteChanged` inside `Execute`, on Button and ToggleButton, gave no panic. The declared queueing does not exist: a nested Click runs nested. No repo test re-enters Click | closed |
| T-08-04 | 08-03 | T | range validation | medium | mitigate | `el/src/scrolling/range_base.rs` 176-240; `el/src/range/tick_bar.rs` 48-118 (4096 cap); `el/tests/scroll_primitives.rs` 495; `el/tests/range.rs` 988, 1026 | closed |
| T-08-05 | 08-04 | T/D | edit offsets, insert, paste | high | mitigate | `el/src/text_editing/mod.rs` 269 (`MAX_PASTE_UTF16`), 272-277, 575-625; `el/tests/text_input.rs` 1636-1679. Probe: 3,000,000 units are cut to 1,000,000. No repo test covers that cap (T-08-93) | closed |
| T-08-06 | 08-04 | T | clipboard content | medium | mitigate | `paste_from_clipboard` takes plain text only, through `insert_str` and the cap; `text_input.rs` 1313-1355, 1507 | closed |
| T-08-07 | 08-05 | I | PasswordBox text | high | mitigate | `el/src/text_editing/password_box.rs` 971 (copy and cut refused); `password_box_automation_peer.rs` `value` returns bullets; IME off, `win32/src/ime.rs` 561-598; Debug redacted, `mod.rs` 287-294; `text_input.rs` 1610, 2265, 2322, 2384, 2476. The peer value shows the length, and the test asserts one bullet per unit. See T-08-91, T-08-92 | closed |
| T-08-08 | 08-05 | T | NumberBox parsing | medium | mitigate | `el/src/text_editing/number_box_parser.rs` 62-78, 184-216; `text_input.rs` 2879, 2915, 3135 | closed |
| T-08-09 | 08-06 | T/D | `parsed_text.rs` | medium | mitigate | `get_index_at` ~92 refuses non-finite points; `text_selection.rs` `floor_units`; `text_input.rs` 3766, 3778, 4148 | closed |
| T-08-10 | 08-07 | D/T | ListViewBase | medium | mitigate | `el/src/selectors/list_view.rs` 43-49 and `grid_view.rs` 43-59 (virtualising panels); queue in `selector.rs` 584-598; `el/tests/selectors.rs` 654, 703, 782 | closed |
| T-08-11 | 08-08 | T | drag reorder, recycling | medium | mitigate | `el/src/virtualization/modern_collection_base_panel_interaction.rs` 224-290 (typed bounds); `selectors.rs` 1657, 1688. One `expect` is noted in T-08-95 | closed |
| T-08-12 | 08-09 | D | ComboBox dropdown list | medium | mitigate | Present: `MaxDropDownHeight` (`el/tests/dropdowns.rs` 431) and close on focus loss (1095). Missing: virtualisation. See open threats | **open (non-blocking)** |
| T-08-13 | 08-10 | D | AutoSuggestBox list | medium | mitigate | `el/src/dropdowns/auto_suggest_box.rs` 655-680; list is a virtualising ListView; `dropdowns.rs` 1712 | closed |
| T-08-14 | 08-11 | T | `menu_flyout_item.rs` | medium | mitigate | `item_invoke` ~587-608 holds no borrow; `el/tests/flyouts.rs` 261, 422, 460 | closed |
| T-08-15 | 08-12 | T | ContentDialog Closing | medium | mitigate | `el/src/dialogs/content_dialog.rs` 230-258, 1395-1420, 1451-1502; `flyouts.rs` 1285, 1361 | closed |
| T-08-16 | 08-13 | T | CommandBar overflow, accelerators | medium | mitigate | `el/src/commands/command_bar.rs` 1171-1187, 1226-1260; `app_bar_button.rs` 199-204; `el/tests/commands.rs` 574, 624, 714, 1046, 1055 | closed |
| T-08-17 | 08-14 | T | SplitView, Expander, InfoBar | low | mitigate | `el/src/layout_controls/split_view.rs` 680-706; `info_bar.rs` 402-420; `expander.rs` 263-272; `el/tests/layout_controls.rs` 628, 854, 1231, 1270 | closed |
| T-08-18 | 08-15 | T | NavigationView invocation | medium | mitigate | `el/src/navigation/navigation_view.rs` ~2500-2517; `el/tests/navigation_view.rs` 642, 758 | closed |
| T-08-19 | 08-16 | T | NavigationView overflow, peers | medium | mitigate | `navigation_view.rs` ~945-1000; tests 1227, 1270, 1673, 1714 | closed |
| T-08-20 | 08-17 | T | TabView drag, tear-out | low | mitigate | `el/src/tabs/tab_view.rs` 1286 `move_tab` bounds, 1345-1410; `el/tests/tab_view.rs` 696, 724, 745, 844 | closed |
| T-08-21 | 08-18 | T | `set_text_scale_factor` | medium | mitigate | `crates/uno-text/src/text_run_properties.rs` 42-50; `el/tests/text_scale.rs` 142 | closed |
| T-08-23 | 08-19 | T | catalog page loading | medium | mitigate | `cat/build.rs` static table; `cat/src/pages.rs` refuses unknown names; `cat/tests/catalog_pages.rs` 280-758 | closed |
| T-08-24 | 08-20 | I/T | password goldens, sidecars | medium | mitigate | `cat/tests/goldens_catalog.rs` 271, 346, 393, 485 | closed |
| T-08-25 | 08-21 | T | `ci.yml` coverage | medium | mitigate | `ci.yml` 270-279, 290-292, 94 | closed |
| T-08-26 | 08-21 | D | keyboard walks | low | mitigate | `cat/tests/catalog_a11y.rs` 137-149, `MAX_TAB_STOPS` | closed |
| T-08-27 | 08-22 | D | template-scope lookup | low | mitigate | `xaml/src/markup_extensions.rs` 380-397 (finite list, then application); `xaml/tests/templates.rs` 166, with a nested template | closed |
| T-08-28 | 08-23 | D | `element_stub.rs` | medium | mitigate | `el/src/element_stub.rs` 262-303, `materializing` flag; `el/tests/element_stub.rs` 79, 375-391 (built once) | closed |
| T-08-29 | 08-24 | T | `drive_state` | medium | mitigate | No `go_to_state` in `cat/src` or the golden test; `goldens_catalog.rs` 161 uses real input | closed |
| T-08-30 | 08-25 | T | `ids.lock` | high | mitigate | As T-08-01 | closed |
| T-08-31 | 08-25 | D | acrylic blur | low | accept | Accepted by 08-25-PLAN; blur is limited to the painted bounds, `crates/uno-composition/src/acrylic_material_brush.rs` 117-141 | closed (accepted) |
| T-08-32 | 08-26 | E | coerced `IsEnabled` | medium | mitigate | `el/src/automation/uia_pattern_provider.rs` 238-245, applied to every action including `set_value` 343; `el/tests/button.rs` 278 (click); `buttons.rs` 507 (Invoke). Probe: parent-disabled Invoke returns `ElementNotEnabled`; the repo tests only the click for that case | closed |
| T-08-33 | 08-26 | D | re-coercion walk | low | mitigate | `el/src/ui_element.rs` 1770-1783 stops at each control; `el/tests/automation.rs` 1542 | closed |
| T-08-34 | 08-27 | D | re-entrant focus | medium | mitigate | `el/src/focus_manager.rs` 723-742 focus lock; `el/tests/focus.rs` 486, 756, 771 | closed |
| T-08-35 | 08-27 | T | async completion | low | mitigate | `el/src/focus_async_operation.rs` 124-146 completes once; `el/tests/focus_async.rs` 429, 486 | closed |
| T-08-36 | 08-28 | T | Uri converter | medium | mitigate | `xaml/src/type_registry.rs` 238-243; `xaml/tests/loader.rs` 259-279. Schemes are not limited here (T-08-90) | closed |
| T-08-37 | 08-28 | T | content-property patches | medium | mitigate | api-gen and header gates, as T-08-01 | closed |
| T-08-38 | 08-29 | D | focus restore on navigation | medium | mitigate | Focus moves before the swap and no reference is kept (`el/src/navigation/frame.rs`; `dev/08-29*`); `el/tests/frame_navigation.rs` 1533-1576; `cat/tests/catalog_focus.rs` 132 | closed |
| T-08-39 | 08-30 | D | ContentPresenter binding loop | medium | mitigate | `el/src/content_presenter.rs` 411; `el/tests/content_controls.rs` ~614-703: 0 DataContext sets over two more layouts | closed |
| T-08-40 | 08-31 | T | `uno-fluentui-assets.ttf` | high | mitigate | SHA-256 `2573f53b…e738b6` recomputed, equal to `dev/08-31-catalog-oracle.md` and `tests/assets/package/README.md` 24; licence recorded | closed |
| T-08-41 | 08-31 | R | references, exclude rects | high | mitigate | `cat/tests/golden_sidecars.rs` 45-125: only the two ProgressRing bounds, equal to measured bounds | closed |
| T-08-42 | 08-32 | T | dependency graph | low | mitigate | `Cargo.lock` registry set identical; purity gate `ci.yml` 66-67 | closed |
| T-08-43 | 08-51 | D | group cache index math | medium | mitigate | `el/src/virtualization/layout_strategy_base.rs` 106-130; `el/tests/virtualizing_panels.rs` 1165-1190, 1273 | closed |
| T-08-44 | 08-33 | T | `ids.lock` | high | mitigate | As T-08-01 | closed |
| T-08-45 | 08-34 | D | GettingFocus redirect | medium | mitigate | `navigation_view.rs` 1124-1188: redirects only from outside, and the search never revisits an item; `navigation_view.rs` test 1837; `catalog_focus.rs` 166 | closed |
| T-08-46 | 08-34 | D | pinned elements | low | mitigate | `el/tests/items_repeater.rs` 2386, 2474, 2601: pin count returns to 0 | closed |
| T-08-47 | 08-35 | R | goldens, policy | high | mitigate | The plan's commits touch neither; policy files last changed before the phase (`5dcf0ac1`, `4c438bdd`) | closed |
| T-08-48 | 08-36 | D | theme walk | medium | mitigate | `styling/src/framework_theming.rs` 211-218 snapshots the roots; `crates/uno-props/src/theming.rs` 183-197 raises listeners after the walk; `el/tests/theme_flip.rs` 1235 | closed |
| T-08-49 | 08-36 | I | invisible high-contrast text | high | mitigate | `catalog_a11y.rs` 577, no blanket gap in 536-543; `ci.yml` 103 | closed |
| T-08-50 | 08-37 | D | Button and Flyout accelerator recursion | high | mitigate | `el/src/flyout_base.rs` 1418-1455; `tf/tests/keyboard_accelerator_pages.rs` 165. That test does not use one flyout shared by its own content; the probe of that shape ends | closed |
| T-08-51 | 08-37 | E | accelerator on a disabled control | medium | mitigate | `el/src/keyboard_accelerator_utility.rs` 420; `el/tests/keyboard_accelerators.rs` 415, 1018 | closed |
| T-08-52 | 08-38 | R | goldens, policy, exclusions | high | mitigate | As T-08-47 | closed |
| T-08-53 | 08-39 | R | goldens, policy | high | mitigate | As T-08-47 | closed |
| T-08-54 | 08-39 | I | PasswordBox rendering | medium | mitigate | As T-08-07; `text_input.rs` 2425, 2492 | closed |
| T-08-55 | 08-40 | R | a11y ratchet, goldens | high | mitigate | `catalog_a11y.rs` 555-573 fails on a stale gap; goldens untouched | closed |
| T-08-56 | 08-41 | R | goldens, policy | high | mitigate | As T-08-47 | closed |
| T-08-57 | 08-42 | R | goldens, policy | high | mitigate | As T-08-47 | closed |
| T-08-58 | 08-43 | R | tracker dispositions | medium | mitigate | `port_status.rs` 914-955: a ported row needs an existing, asserting, passing test; `ci.yml` 94 | closed |
| T-08-59 | 08-44 | R | tracker dispositions | medium | mitigate | As T-08-58 | closed |
| T-08-60 | 08-45 | R | goldens, ratchet | high | mitigate | As T-08-55 | closed |
| T-08-61 | 08-46 | R | bulk re-disposition | high | mitigate | Its commits add no v2 token (`44e6f9e6`, `5a998d0`); gate as T-08-58 | closed |
| T-08-62 | 08-47 | D | grouped index mapping | medium | mitigate | `el/src/selectors/collection_view_source.rs` has no raw indexing; `el/tests/collections.rs` 1144-1232 (empty and trailing groups) | closed |
| T-08-63 | 08-47 | R | Lists references | high | mitigate | `fd0e2a4e`, then `a99d7cfe` and `41fec493`, all from uno-capture; policy untouched | closed |
| T-08-64 | 08-48 | I | bitmap capture scope | low | mitigate | `el/src/render_target_bitmap.rs` `snapshot_subtree`; `el/tests/image.rs` 344: the parent does not show through | closed |
| T-08-65 | 08-48 | D | huge bitmap sizes | medium | mitigate | `render_target_bitmap.rs` 24, 151-159; `image.rs` 344 (0, 4097, `u32::MAX` refused), 397 | closed |
| T-08-66 | 08-49 | T | `ci.yml` coverage | high | mitigate | `ci.yml` 94 covers phase1 to phase9; all gates present | closed |
| T-08-67 | 08-49 | R | policy, references, guard | high | mitigate | Policy identical to `238bbb3`; guard blob `03b17e9f…` equals the value recorded in the 08-57 deviation | closed |
| T-08-68 | 08-50 | R | bulk re-disposition | high | mitigate | One v2 row (`809fda1f`); it names APP-11, a v2 requirement, and the SUMMARY lists it | closed |
| T-08-69 | 08-52 | T | `value_buffer.rs` | medium | mitigate | `crates/uno-props/src/value_buffer.rs` 32-45; `crates/uno-props/tests/value_buffer.rs` 97 | closed |
| T-08-70 | 08-52 | D | KeySpline parse | low | mitigate | `loader.rs` 343 | closed |
| T-08-71 | 08-53 | D | text re-bake | low | mitigate | `el/src/text_block.rs` 795, 980; `el/tests/text_block.rs` 656, 2394 | closed |
| T-08-72 | 08-54 | S | scroll presenter hit test | medium | mitigate | `el/src/scroll_content_presenter.rs` 86-89; `tf/tests/xaml_pages.rs` 142 | closed |
| T-08-73 | 08-55 | T | `ids.lock` | high | mitigate | As T-08-01 | closed |
| T-08-74 | 08-56 | T | `expander.rs` initial state | low | accept | Accepted by 08-56-PLAN; `layout_controls.rs` 854, 885 | closed (accepted) |
| T-08-75 | 08-57 | R | exclude rects | high | mitigate | `golden_sidecars.rs` 64, 91 | closed |
| T-08-76 | 08-59 | T | references, policy | high | mitigate | Every golden commit of the phase maps to an oracle capture. Later ones use a patched Uno renderer, recorded per sidecar and checked by `goldens_catalog.rs` 271-390 | closed |
| T-08-77 | 08-57 | I | oracle accent source | low | mitigate | `golden_sidecars.rs` 127, fixed colours | closed |
| T-08-78 | 08-58 | T | accent palette | low | mitigate | `win32/src/host.rs` 763-785 length check; `styling/tests/framework_theming.rs` (all seven defaults) | closed |
| T-08-79 | 08-58 | E | setter scope | low | mitigate | `tf/tests/text_input_fluent.rs` 323 | closed |
| T-08-80 | 08-59 | R | `golden_sidecars.rs` | high | mitigate | Guard last changed by `57daec79` (08-59); hash as T-08-67 | closed |
| T-08-81 | 08-60 | R | hand-off stamps, guard | high | mitigate | Commits `f1a74910`, `007a59f2`, `4db70df8` exist; guard hash unchanged; 08-60-SUMMARY 163 | closed |
| T-08-82 | 08-61 | T | package loader | low | mitigate | `headless/src/headless_host.rs` 222-233 (canonical root check); `win32/src/element_host.rs` 178-181 | closed |
| T-08-83 | 08-61 | D | live child process | low | mitigate | `cat/tests/catalog_live_win32.rs` 138-145: 120 s, then kill; `--max-frames 30` | closed |
| T-08-84 | 08-61 | I | `root_visual_background` | low | accept | Accepted by 08-61-PLAN; `styling/src/framework_theming.rs` 166-175 reads only the installed provider | closed (accepted) |
| T-08-85 | 08-62 | D | modal focus | medium | mitigate | `el/src/focus_manager.rs` 1849-1870; `content_dialog.rs` 1850-1885; `flyouts.rs` 1361; `catalog_pages.rs` 418-565 | closed |
| T-08-86 | 08-63 | T | shared brush | medium | mitigate | `el/src/text_editing/mod.rs` 246-266 copies the colour; `catalog_a11y.rs` 420-431: original alpha survives | closed |
| T-08-87 | 08-63 | I | password captures | high | mitigate | `goldens_catalog.rs` 485; `catalog_a11y.rs` 402 | closed |
| T-08-88 | 08-64 | T | pointer selection | high | mitigate | `el/src/text_editing/mod.rs` 71, 172, 199; `text_input.rs` 4640-4874 | closed |
| T-08-89 | 08-64 | I | masked text | high | mitigate | Pointer hits use the displayed text only; `text_input.rs` 4874. Keyboard word motion is separate (T-08-91) | closed |
| T-08-SC | all 64 | T | Cargo and NuGet installs | high | mitigate | 271 registry packages at `7b38e51b` and at HEAD, identical; actions pinned by SHA | closed |
| T-08-90 | added by the audit | E/T | `NavigateUri` to the launcher | medium | mitigate | See new threats | **open (non-blocking)** |
| T-08-91 | added by the audit | I | PasswordBox word motion | low | mitigate | See new threats | **open (non-blocking)** |
| T-08-92 | added by the audit | I | Debug output of property values | low | mitigate | See new threats | **open (non-blocking)** |
| T-08-93 | added by the audit | D | paste size | low | mitigate | See new threats | **open (non-blocking)** |
| T-08-94 | added by the audit | D | plain ItemsControl item sync | low | mitigate | See new threats | **open (non-blocking)** |
| T-08-95 | added by the audit | D | app handlers that re-enter | low | mitigate | See new threats | **open (non-blocking)** |

## Open threats by severity

**Critical, high:** none.

**Medium**
- **T-08-12, ComboBox dropdown list.**
  - The Fluent template asks for a `CarouselPanel`, which is not ported. The ComboBox falls back to a `StackPanel` (`el/src/items_control.rs` 648-657; `dev/08-09-combo-box-deviations.md` 38), so every item gets a container when the dropdown opens.
  - Probe with a code-built template and the same fallback panel; opening time grows faster than linearly:

    | Items | Release | Debug |
    |---|---|---|
    | 500 | 45 ms | 0.67 s |
    | 1000 | 196 ms | 3.1 s |
    | 2000 | 1.1 s | 15.1 s |

  - The deviation records the missing panel, not an accepted risk. Fix with a virtualising panel, or accept it with a stated item limit.
- **T-08-90, `NavigateUri`:** below.

**Low:** T-08-91 to T-08-95, below.

## New threats (all added by the audit)

**T-08-90, medium: `NavigateUri` skips the `Launcher` check.**
- `el/src/buttons/hyperlink_button.rs` 163 and `el/src/text_editing/hyperlink.rs` 145 call `uno_host::services::launch_uri` directly. The check that refuses `file:` and drive paths is in `Launcher::launch_uri_async` (`crates/uno-appmodel/src/launcher.rs` 21-31), which they never reach.
- What HyperlinkButton passes to the host (probe). The `Hyperlink` text element has the same call but was only read:

| `NavigateUri` | Reaches the host | `Launcher` accepts |
|---|---|---|
| `https:`, `ms-settings:`, `search-ms:`, `shell:`, `javascript:` | yes | yes |
| `file:///C:/Windows/x.exe`, `file://srv/share/x.exe` | yes | no |
| `C:/x.exe` | yes, as `c:/x.exe` | no |
| `\\srv\share\x.exe` | no, parse refused | not tested |

- It is not high because the Win32 host refuses `file:` and one-letter schemes again (`win32/src/host_services.rs` 306-317). A third-party host on the C ABI gets them unfiltered.
- `shell:` passes both checks. What `ShellExecute` does with it was not tested.
- No repo test asserts what either control launches.
- **Fix:** call `Launcher::launch_uri_async` in both places (`uno-element` already depends on `uno-appmodel`) and add one test with a fake host.

**T-08-91, low: Ctrl+Left/Right and Ctrl+Backspace/Delete show word boundaries in a masked PasswordBox.**
- The port moves by the clear text (`password_box.rs` 922-937). For "correct horse battery" the caret stops at 8, 14 and 21 (probe).
- Uno moves by the displayed bullets (`X:/src/uno/src/Uno.UI/UI/Xaml/Controls/TextBox/TextViewEditor.cs` 67, 185, 243), so this is also a fidelity gap.
- **Fix:** use the display text for word motion while masked.

**T-08-92, low: Debug output of property values includes the password.**
- `Value` prints strings in full (`crates/uno-props/src/value.rs` 283) and `PropertyChange` derives Debug (`dependency_property.rs` 63). Formatting a Password change would print it.
- The audit found no code in the crates that prints one. IME messages in `win32/src/ime.rs` 62-115 also derive Debug, but the IME is off for passwords.

**T-08-93, low: paste size.**
- The 1,000,000-unit cap works per paste, but no test covers it, and repeated pastes without `MaxLength` are unbounded.
- The clipboard text is copied in full before the cap applies.
- The model takes 1,000,000 units in 56 ms (debug). Layout was measured only to 50,000 units (38 ms).

**T-08-94, low: plain ItemsControl.**
- Item matching is quadratic on each change (`items_control.rs` 557, marked in the code), and a `StackPanel` creates every container.
- Adding one item to a 2000-item ComboBox, which shares this code, took 22 ms in release.

**T-08-95, low: handlers that re-enter a control** (by reading only).
- A SelectionChanged handler that always reselects keeps the queue loop running (`selector.rs` 591-597). A ValueChanged handler that always changes the value recurses without a limit. Both need faulty app code.
- During NumberBox ValueChanged, a nested write is stored without coercion or a second event (`number_box.rs` 424-445).
- A ContainerContentChanging handler that calls the public `take_payload` or `set_payload` trips the `expect` at `modern_collection_base_panel_container_content_changing.rs` 155.
- **Suggested:** return the default instead of the `expect`, and accept the rest.

**Checked, no new threat:**
- NumberBox expression parsing is one linear pass with no recursion.
- Extreme numeric ranges are bounded by T-08-04.
- PasswordBox copy, cut, context menu and automation value do not expose the text.

## Accepted risks

| Risk ID | Threat | Rationale | Accepted by |
|---|---|---|---|
| R-8-1 | T-08-31 | Same Skia blur Uno uses; bounded by the element's bounds | 08-25-PLAN |
| R-8-2 | T-08-74 | Control-local state; covered by the expander event and state tests | 08-56-PLAN |
| R-8-3 | T-08-84 | Reads only the installed theming provider; no new OS read | 08-61-PLAN |

## Security Audit Trail

| Audit Date | Threats Total | Closed | Accepted | Open | Run By |
|------------|---------------|--------|----------|------|--------|
| 2026-12-26 | 95 | 85 | 3 | 7 (none high) | gsd-security-auditor on `7ea3b6c1` |

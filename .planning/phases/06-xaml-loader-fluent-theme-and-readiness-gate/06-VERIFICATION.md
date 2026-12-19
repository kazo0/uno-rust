---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
verified: 2026-12-19T06:00:00Z
status: human_needed
score: 5/5 success criteria verified (SC2 via owner override); 12/12 requirement IDs accounted for; all project CI gates green
tree: main @ c21edd5 (uncommitted changes only in .planning/config.json, milestone.lock, state.json; no code)
covered_files: [".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-01-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-01-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-02-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-02-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-03-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-03-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-04-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-04-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-05-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-05-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-06-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-06-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-07-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-07-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-08-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-08-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-09-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-09-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-10-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-10-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-11-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-11-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-12-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-12-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-13-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-13-SUMMARY.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-14-PLAN.md", ".planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-14-SUMMARY.md", "TOOLCHAIN.md", "size-budget.toml", "tools/xtask/src/corpus_unknowns.rs", "tracking/deviations/06-11-sc2-scope-override.md", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs.json", "tracking/xaml-unknowns-baseline.txt"]
covered_digest: "v4:sha256:966c73957fca45e5fbf104bfb0d68ec5fa668711c600a1f187292a6bb7176b52"
behavior_unverified: 0
overrides_applied: 1
overrides:
  - must_have: "Themes (127) and Toolkit (49) corpus parse into the IR; platform prefixes and mc:Ignorable resolve per platform id; every unknown is in a ranked report that contains only deferred v2 controls"
    reason: "Narrowed by owner decision (G-06-01): the parsed corpus is the Fluent corpus as landed (114 Uno.UI.FluentTheme files, the generated merged themeresources.xaml and Material AppBarButton.xaml); the Uno.Themes and Toolkit corpora are not vendored; the unknowns report is fully attributed (deferred-v2 / phase-7..phase-10) and ratcheting, enforced by `cargo xtask corpus-unknowns --check`; see tracking/deviations/06-11-sc2-scope-override.md."
    accepted_by: "Steve Bilogan"
    accepted_at: "2026-12-18T00:00:00Z"
re_verification:
  previous_status: gaps_found
  previous_score: "4/5 success criteria verified (SC2 fails as written)"
  gaps_closed:
    - "G-06-01 SC2 scope: closed by owner override; 142/142 baseline names attributed (deferred-v2 98, phase-7 17, phase-8 27, unscheduled 0) and the gate now rejects unattributed entries"
    - "G-06-02 port-status: `cargo xtask port-status --check` exits 0; no `awaiting:06-*` row remains in tracking/upstream-tests"
    - "G-06-03 size budget: `cargo xtask size` exits 0 (actual 4289536, max 4290048, delta -512); breakdown recorded (toolset 0, Phase 6 code 27648)"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "Review the APP-05 member table and the UNO_ERR_NOT_SUPPORTED list (tracking/deviations/06-08-app05-unsupported-members.md)"
    expected: "Owner accepts the table, including UISettings.GetDisplayRange not implemented (not a real WinRT member) and Launcher.LaunchFileAsync always returning NotSupported"
    why_human: "Decided by the orchestrator under the 06-CONTEXT delegation while the owner was away; scope acceptance is an owner call"
  - test: "Accept or reject the SC5 'live-object counters at zero' reading"
    expected: "Live handles reach 0 (checked by live_handles_zero); live objects return to a post-launch, post-warm-up baseline (live_objects_back_to_start), which includes 7-8 unidentified thread-lifetime framework objects and the launched Application/Window"
    why_human: "Whether a baseline-relative counter satisfies 'at zero' is an interpretation of the criterion"
  - test: "Decide WR-08: should xaml-strict materialize the Fluent merged dictionary's lazy entries?"
    expected: "Owner either accepts the current gate (SC3 met by four checked-in unresolved fixtures) or schedules the ~1,900 findings a materializing trial produced"
    why_human: "Skipped review finding waiting on an owner decision; the corpus-wide 'loads clean' check is close to vacuous today"
  - test: "Schedule WR-05 (attribute-value prefixes resolve against the first document-wide xmlns, not the in-scope one)"
    expected: "A planned node-model refactor is assigned to a phase, or the limitation is accepted"
    why_human: "Skipped review finding; needs planning, not a gate"
---

# Phase 6: XAML Loader, Fluent Theme and Readiness Gate — Verification (re-verification)

**Phase Goal:** Real WinUI XAML (the Fluent `generic.xaml` and the Themes templates) loads at runtime into the Rust object model, a templated Button reacts to input, an application launches, and the C ABI proves it can host a foreign subclass before the control wave starts.
**Verified:** 2026-12-19
**Status:** human_needed
**Re-verification:** Yes, after gap closure (plans 06-11..06-14)

**Verdict.** All three prior gaps are closed against the live tree. SC2 passes under the owner override. Every project CI gate is green on `main`, and the workspace tests pass. The remaining items are four owner decisions carried from the first verification. None of them is a code gap.

## Commands run (main checkout `X:/src/uno-rust` @ c21edd5, this session)

| Command | Result |
|---------|--------|
| `cargo test --workspace --no-fail-fast` (run once) | exit 0; **2653 passed, 0 failed**, 1 ignored. This is +1 over the prior 2652: the new `check_fails_on_an_unattributed_baseline_entry` |
| `cargo xtask port-status --check` | **exit 0**, no violation lines (was exit 1, 21 violations) |
| `cargo xtask corpus-unknowns --check` | exit 0, `142 names, all in tracking/xaml-unknowns-baseline.txt` |
| `cargo xtask size` | **exit 0**, `x86_64-pc-windows-msvc actual=4289536 max=4290048 delta=-512` (was OVER BUDGET by 27136) |
| `cargo xtask stub-gate` / `core-purity` / `xaml-strict` | exit 0 / 0 / 0 |
| `cargo xtask capi-header-check` | exit 0, `ok` |
| `cargo xtask capi-readiness-gate` | exit 0; `live_handles_zero`, `live_objects_back_to_start`, `stale_handle_after_teardown` ok |
| `cargo run -q -p api-gen -- check` | exit 0 |

## Gap closure

| Gap | Status | Evidence in the live tree |
|-----|--------|---------------------------|
| G-06-01 (SC2 scope) | **CLOSED (override)** | Override in this file's frontmatter (accepted_by/at), with a matching record in `tracking/deviations/06-11-sc2-scope-override.md`. `tools/xtask/src/corpus_unknowns.rs:25` `CLASSES = [deferred-v2, phase-7, phase-8, phase-9, phase-10]`. `unattributed()` (line 116) makes `--check` print `unattributed baseline entry` and fail (line 68). The unit test `check_fails_on_an_unattributed_baseline_entry` (line 183) passes in the workspace run. Class tags in the baseline: deferred-v2 98, phase-7 17, phase-8 27, sum 142, with no `unscheduled` left. The Pivot/ScrollView/ScrollPresenter → deferred-v2 call matches 07-CONTEXT D-01/D-19 and 07-06-PLAN, which exclude ScrollPresenter from the API model. |
| G-06-02 (port-status) | **CLOSED** | `port-status --check` exits 0. A grep finds no `"awaiting:06-` row anywhere under `tracking/upstream-tests`. The re-pointed targets exist and are unexecuted: 07-09-PLAN.md, 08-02-PLAN.md and 08-11-PLAN.md are present, with no SUMMARY yet. The phase9 re-points use an existing valid token. |
| G-06-03 (size budget) | **CLOSED** | `size-budget.toml` lines 18-22 record the f44d992 rebuild on 14.52 (4262400, so the toolset share is 0), the Phase 6 measurement (4290048), the breakdown line and the G-01 reason naming G-06-03. `max_bytes = 4290048`. The Linux entry is unchanged. `TOOLCHAIN.md:32,34` records toolset 14.52.37025 and the 0-byte note. The main checkout has no leftover uncommitted TOOLCHAIN.md edit. |

## Success criteria

| # | Criterion | Status | Evidence |
|---|-----------|--------|----------|
| 1 | Material AppBarButton + Fluent Button load via XamlReader.Load / LoadComponent / dictionary-from-URI; templated Button walks visual states with WinUI's part and state names | ✓ VERIFIED | Unchanged since the first verification; no gap plan touched production code. `uno-theme-fluent/tests/corpus.rs` and `template_contract.rs` `button_pointer_input_drives_the_fluent_visual_states` pass in this session's workspace run. Focus is expressed by the template's focus-visual setters, because the pinned Fluent template has no Focused state (deviation 06-09-minimal-button.md). |
| 2 | Corpus parses into the IR; platform prefixes and mc:Ignorable resolve; ranked unknowns report | ✓ PASSED (override) | Override: corpus narrowed to the landed Fluent corpus, and the report is attributed and ratcheting. Accepted by Steve Bilogan on 2026-12-18. Against the narrowed wording: the 114 Fluent files parse (`every_vendored_file_parses_under_the_default_profile`); conditional namespaces are covered by `conditional.rs` and `conditional_namespace_files_keep_the_expected_branch`; and the report is 142/142 attributed and gated. |
| 3 | Positioned XamlParseException; strict mode fails CI on unresolved TargetName/TemplateBinding/ThemeResource/VSM state | ✓ VERIFIED | `diagnostics.rs` and the four `xaml_strict.rs` unit tests pass. `xaml-strict` exit 0. WR-08 caveat routed to human. |
| 4 | Application subclass launches a Window, ms-appx resources, x:Uid from .resw, x:Load on FindName, APP-05 services callable, typed NotSupported | ✓ VERIFIED | `application.rs`, `resources.rs`, `deferred.rs`, `appmodel.rs` and capi `every_unsupported_member_returns_not_supported_naming_type_member` pass. The member table awaits owner review (human item). |
| 5 | C program subclasses Control, foreign property, XAML template, foreign view-model binding, Click, teardown with counters at zero | ✓ VERIFIED | `tests/c/readiness_gate.c` via `capi-readiness-gate`, all checks ok this session. The counter reading goes to human review. |

**Score:** 5/5 (1 by override), 0 present-but-behavior-unverified.

## Requirements coverage

All 12 IDs are claimed by plan frontmatter (06-01..06-10; the gap plans also list XAML-04/07, RES-06/07 and APP-05). None is orphaned. The per-ID evidence from the first verification still holds, since the gap plans changed only xtask, tracking and budget files.

| ID | Status |
|----|--------|
| XAML-01, XAML-02, XAML-03, XAML-04, XAML-07, TMPL-06, RES-07, APP-01, ABI-02, ABI-04 | ✓ SATISFIED |
| RES-06 | ✓ SATISFIED (SC2 via override) |
| APP-05 | ✓ SATISFIED, owner review pending |

REQUIREMENTS.md lines 248-286 still say "Gaps Found" for these 12 IDs. The orchestrator should update them after this verification. This is tracking only.

## Anti-patterns (gap-plan files)

No TBD/FIXME/XXX markers in `corpus_unknowns.rs`, `size-budget.toml` or the deviation record. No production code changed in 06-11..06-14.

| File | Note | Severity |
|------|------|----------|
| `tracking/deviations/06-11-sc2-scope-override.md` | Cites `07-06-no-scroll-presenter.md`, which does not exist yet; 07-06 will create it | Info |
| `tracking/xaml-unknowns-baseline.txt` | CornerRadius*Converter primitives are classed phase-7, but no 07 plan names them. 06-11 flags this for the Phase 7 planner | Info |
| 06-12 rows re-pointed to `phase9` | Phase 9 has no plans yet. These rows can only be revisited once it is planned | Info |

## Human Verification Required

1. **APP-05 member table.** Review `tracking/deviations/06-08-app05-unsupported-members.md`, including GetDisplayRange (not implemented) and LaunchFileAsync (always NotSupported).
2. **SC5 counter reading.** Decide whether a baseline-relative live-object count, with live handles at 0, satisfies "counters at zero".
3. **WR-08.** Decide whether xaml-strict should materialize the lazy Fluent entries (about 1,900 findings in a trial).
4. **WR-05.** Schedule the in-scope xmlns resolution refactor, or accept the limitation.

The first report's WR-09 item (partial) is marked `fixed` in 06-REVIEW-DISPOSITION.md, so it is no longer carried here.

## Gaps Summary

None. The three prior gaps are closed: one by an owner override backed by a stricter gate, and two by changes the gates confirm. The status is human_needed only because the four owner-decision items above are still open.

---

_Verified: 2026-12-19_
_Verifier: Claude (gsd-verifier)_

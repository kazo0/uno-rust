---
phase: "04"
slug: "styling-templating-animation-and-binding"
status: secured
threats_open: 0
asvs_level: 1
created: "2026-12-17"
---

# Phase 04 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| App → core API | App-supplied strings (property paths, resource keys, `Setter.Target` names) | untrusted identifiers |
| App → core callbacks | Converters, `BindableObject` impls, template recipes | app callbacks |
| Host → core | System-settings provider (high contrast, accent, base theme) | host-trusted settings |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-04-01 | Tampering | api-gen / ids.lock | medium | mitigate | append-only ID check, "ID CHANGE REFUSED" (`tools/api-gen/src/lib.rs:738-758`); 17 insertions, 0 removals | closed |
| T-04-02 | DoS | uno-props theming walk | medium | mitigate | iterative stack + visited set (`theming.rs:186-226`) | closed |
| T-04-03 | DoS | uno-props expression map | high | mitigate | snapshot-then-detach, no borrow held (`expression.rs:49-89`; test `expression_map.rs:68`) | closed |
| T-04-04 | Info disclosure | diagnostics | low | mitigate | `target: Weak<DependencyObject>` (`diagnostics.rs:51`) | closed |
| T-04-05 | DoS | ResourceDictionary merges | medium | mitigate | `check_merge_cycle`, `MergeCycle` error (`resource_dictionary.rs:319-340,590-609`) | closed |
| T-04-06 | DoS | ResourceDictionary lookup | medium | mitigate | explicit stack walk, never recursion (`resource_dictionary.rs:567-612`) | closed |
| T-04-07 | Tampering | lazy factories | low | mitigate | plain `fn` pointer, no stored closure (`resource_dictionary.rs:99-100`) | closed |
| T-04-08 | DoS | time manager | medium | mitigate | host-pump driven, `next_tick_ns()` only (`time_manager.rs:78`) | closed |
| T-04-09 | Tampering | storyboard targets | low | mitigate | `StoryboardTargetUnresolved` diagnostic (`animation.rs:193,215`) | closed |
| T-04-10 | DoS | Completed event re-entrancy | medium | mitigate | Completed queued, raised after tick (`timeline.rs:697-698`, `time_manager.rs:67,79`) | closed |
| T-04-11 | Tampering | property path parser | medium | mitigate | typed `PathParseError` with byte offset (`property_path_parser.rs:71-113`) | closed |
| T-04-12 | DoS | property-changed observers | high | mitigate | snapshot-then-call after mutation (`property_system.rs:793-825`; test `binder.rs:259`) | closed |
| T-04-13 | DoS | path listener | low | mitigate | `SmallVec<[PathStep; 4]>` from one parse (`property_path_listener.rs:79`) | closed |
| T-04-14 | Elevation | system settings provider | low | accept | host-trust-level provider (D-02) — see Accepted Risks Log | closed |
| T-04-15 | DoS | theme re-entrancy | medium | mitigate | expression callbacks hold no map/store borrow (`property_system.rs:492`, `expression.rs:79-89`) | closed |
| T-04-16 | Tampering | ThemeResource unresolved | medium | mitigate | `ThemeResourceUnresolved` strict diagnostic (`theme_resource.rs:159`; tests `theme_resource.rs:406`, `strict_diagnostics.rs:336`) | closed |
| T-04-17 | Tampering | KeySpline | low | mitigate | control points validated in [0,1] (`key_spline.rs:37,98-110`) | closed |
| T-04-18 | DoS | key-frame scans | low | accept | bounded by app data, sorted once — see Accepted Risks Log | closed |
| T-04-19 | DoS | TwoWay binding re-entrancy | high | mitigate | own-write guard + snapshot dispatch (`binding_expression.rs:451,628`; test `binding_expression.rs:504`) | closed |
| T-04-20 | Info disclosure | binding diagnostics | low | mitigate | `target: Weak<DependencyObject>` (`binding_expression.rs:123`; test `diagnostics.rs:186`) | closed |
| T-04-21 | Tampering | binding write-back loop | medium | mitigate | `is_own_write` guard (`binding_expression.rs:12,628`) | closed |
| T-04-22 | DoS | Style BasedOn chain | medium | mitigate | explicit walk, `BasedOnCycle` before any write (`style.rs:18,57,205`) | closed |
| T-04-23 | Tampering | Style TargetType | medium | mitigate | `TargetTypeMismatch` + `PropertyError::TypeMismatch` (`style.rs:21-22,58-59`; `control.rs:291-296`) | closed |
| T-04-24 | DoS | Setter post-seal mutation | low | mitigate | `StyleError::Sealed` (`setter.rs:141-193`) | closed |
| T-04-25 | Tampering | theme animation target | low | mitigate | `StoryboardTargetUnresolved` strict diagnostic (`theme_animations.rs:153`) | closed |
| T-04-26 | DoS | animation handoff | low | mitigate | one active animation per (object, property) (`animation.rs:348-405`) | closed |
| T-04-27 | DoS | templated-parent chain | medium | mitigate | cycle returns `PropertyError::InvalidValue` (`control.rs:272-289`) | closed |
| T-04-28 | DoS | TemplateBinding wiring | medium | mitigate | TemplateBindings attach after tree wired (`control.rs:323-328`; test `templates.rs:415`) | closed |
| T-04-29 | Tampering | template recipe root | medium | mitigate | already-parented root refused (`control.rs:316-318`; test `templates.rs:299`) | closed |
| T-04-30 | Tampering | VSM setter Target | medium | mitigate | resolves only via template-root namescope; unresolved records diagnostic (`visual_state_manager.rs:592-610`) | closed |
| T-04-31 | DoS | same-state re-selection | low | mitigate | same-state selections are no-ops (`visual_state_manager.rs:719`) | closed |
| T-04-32 | DoS | VSM event handlers | medium | mitigate | snapshot handler invoke (`visual_state_group.rs:16`, `event_manager.rs:175-181`) | closed |
| T-04-33 | DoS | TransitionTarget lifetime | high | mitigate | released exactly once on Completed/Stop/teardown (`transition_target.rs:19-100,190-192`; tests `layout_transitions.rs:462,514`) | closed |
| T-04-34 | DoS | transitioning elements during layout | medium | mitigate | slots frozen/skipped by slot-diff detection (`layout_transitions.rs:223`) | closed |
| T-04-35 | Tampering | Reposition transition layout | high | mitigate | final slots identical with/without transitions (`layout_transitions.rs:629`) | closed |
| T-04-36 | DoS | ItemsControl re-entrancy | high | mitigate | re-entrant sync queued behind `syncing` flag (`items_control.rs:37-39,156-158,210-211`) | closed |
| T-04-37 | DoS | ItemsPresenter container generation | medium | mitigate | driven by collection changes, fn-pointer recipes (`items_presenter.rs:25-27`, `items_control.rs:396`) | closed |
| T-04-38 | Tampering | container release worklist | medium | mitigate | `clear_container_for_item_override` + drain worklist (`items_control.rs:97-120`, `dependency_object_collection.rs:16`) | closed |
| T-04-39 | Tampering | test hygiene | medium | mitigate | zero `#[ignore]` in crate tests; stub gate clean | closed |
| T-04-40 | Tampering | gate config tampering | medium | mitigate | `size-budget.toml` / `image-diff-policy.toml` untouched by phase-04 commits | closed |
| T-04-SC | Tampering | supply chain | high | accept | no package installs (D-12); only workspace deps `smallvec`/`bitflags` — see Accepted Risks Log | closed |
| T-04-41 | Tampering | animated ThemeResource listener token | high | mitigate | stores `register_theme_changed_listener` token in `AnimatedBinding.listener_token`; unregisters with it (`theme_resource.rs:235,304-312,350`; regression test `state_change.rs:525`) | closed |
| T-04-42 | DoS | DataContext observer leak | medium | mitigate | weak owner ref, `stop_listening_for_data_context` on `disconnect()` from `Drop` (`binding_expression.rs:137,339-353,572,642-650`; test `binding_expression.rs:541`) | closed |
| T-04-43 | Tampering | delete transition unparenting re-added child | medium | mitigate | `TransitionTarget::cancel_leave` from `UIElementCollection::check_child` + owner guard in `release_entry` (`ui_element_collection.rs:157`; `transition_target.rs:84-91`; tests `layout_transitions.rs:619,626`) | closed |
| T-04-44 | DoS | POINTER_UP_LINKS growth | low | mitigate | weak storyboard keys, pruned before push (`theme_animations.rs:424,489-496`; test `theme_animations.rs:474`) | closed |
| T-04-45 | DoS | Storyboard panic on non-timeline object | high | mitigate | `require_timeline` guard on all 14 public mutators, neutral getters, non-timeline child refused (`storyboard.rs:373`; `parallel_timeline.rs:27`; test `storyboard.rs:698`) | closed |
| T-04-46 | DoS | failed Begin leaves storyboard enrolled | low | mitigate | `remove_timeline` on `begin_private` error path (`storyboard.rs:425-427`; test `storyboard.rs:770`) | closed |
| T-04-47 | Tampering | size budget raise | medium | mitigate | exact measured 4012544 with dated rationale + canary CI step still requires exit 1; stop rule fired and owner extended G-01 (`size-budget.toml:10-12`, `04-CONTEXT.md:146`) | closed |
| T-04-48 | Repudiation | review findings marked fixed without evidence | low | mitigate | each fixed row cites SUMMARY + commit SHA (`04-REVIEW-DISPOSITION.md:46-51`) | closed |

*Status: open · closed*
*Severity: critical > high > medium > low*
*Disposition: mitigate · accept · transfer*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-04-01 | T-04-SC | No package installs this phase (D-12); the five phase crates depend only on workspace deps `smallvec`/`bitflags` — verified in Cargo.toml files | plan owner (D-12) | 2026-12-17 |
| R-04-02 | T-04-14 | System-settings provider is host-trust-level by design (D-02); not exposed to app data | plan owner (D-02) | 2026-12-17 |
| R-04-03 | T-04-18 | Key-frame ordering scans are bounded by app-supplied data and sorted once | plan 04-06 disposition | 2026-12-17 |

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-17 | 41 | 41 | 0 | gsd-security-auditor (ASVS L1) |
| 2026-12-17 | 8 | 8 | 0 | gsd-security-auditor (ASVS L1) — gap-closure threats T-04-41..48; T-04-47 budget extended to 4,012,544 by owner G-01 extension after the plan stop rule fired |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed

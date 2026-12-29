---
phase: "07"
slug: "controls-wave-1-primitives-scrolling-and-items-machinery"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-19"
---

# Phase 07 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| Assistive-technology / host calls -> automation peers and UIA pattern dispatch | Peer method calls, pattern arguments, scroll percents | AT inputs, numeric arguments, indices |
| Untrusted XAML / navigation state strings -> Frame and resource code | Serialized navigation state, template part names | App/package data |
| App/package files -> imaging and icon controls | EXIF segments, bitmap data, ms-appx URIs | Untrusted image bytes |
| Host pointer/keyboard/wheel input -> ScrollViewer and direct manipulation | Wheel deltas, drag velocities, zoom factors, offsets | Host input events |
| App layout code -> ItemsRepeater / virtualizing panels / selection model | Layout overrides, element factories, collection changes, indices | App-supplied callbacks and data |
| Build tooling -> API model and tracking | xamlom extractor output, ids.lock, upstream-test inventories, stress record | Repo-controlled data |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-07-01 | Elevation of Privilege | `framework_element_automation_peer.rs` (stale owner) | high | mitigate | Owner held as `Weak`; every method checks upgrade and returns an element-not-available error; tested | closed |
| T-07-02 | Denial of Service | GetChildrenCore walk | medium | mitigate | Walk follows the visual tree, which rejects cycles (`PropertyError::Cycle`); iterative descent with an explicit stack so deep trees do not overflow | closed |
| T-07-03 | Tampering | `tools/xtask/src/template_contract.rs` | low | mitigate | Extraction reads only `git show <pin>:<path>` (never the working tree, RESEARCH Pitfall 10); CI runs `--check` only | closed |
| T-07-04 | Denial of Service | `content_presenter.rs` template/selector callouts | medium | mitigate | No class-data borrow across ContentTemplateSelector or template instantiation (ADR 0003); content re-entrancy queued as items_control.rs T-04-36 does | open — below high threshold (non-blocking) |
| T-07-05 | Denial of Service | EXIF parsing in `crates/uno-imaging` | medium | mitigate | Bounds-checked reads of the APP1/TIFF structure with offset and count limits; malformed EXIF falls back to orientation 1, never panics; a truncated-segment test | closed |
| T-07-06 | Tampering | `navigation_history.rs` SetNavigationState | high | mitigate | Bounded parser with length checks, 1 MiB cap, only Page-assignable types activated, typed `NavigationError::InvalidState`, no unwrap; fuzz-style malformed cases in tests (ASVS V5) | closed |
| T-07-07 | Denial of Service | `navigation_cache.rs`, `frame.rs` re-entrancy | medium | mitigate | Enabled cache bounded by CacheSize with eviction; Navigate called from Navigating/Navigated handlers is queued as WinUI does, no borrow held across handlers (ADR 0003) | closed |
| T-07-08 | Tampering | `scroll_viewer.rs` ChangeView/ScrollTo* | medium | mitigate | NaN/inf rejected with an error at method entry and in `validate_set`; offsets clamped to [0, Scrollable] (ASVS V5) | closed |
| T-07-09 | Denial of Service | `scroll_wheel_simulation.rs` | medium | mitigate | The wheel simulation terminates on its offset threshold and unsubscribes from Rendering when done; huge wheel deltas clamp to the extent; a test asserts the Rendering subscription ends | closed |
| T-07-10 | Tampering | `item_container_generator.rs` re-entrancy | high | mitigate | Realized entries taken out before host callouts and restored after; re-entrant collection changes queued (T-04-36 precedent); re-entrancy test | closed |
| T-07-11 | Tampering | `view_manager.rs`, `layout.rs` re-entrancy | high | mitigate | No class-data borrow across Layout override or ItemsSourceView calls; re-entrant invalidation during measure is deferred as WinUI's ItemsRepeater does (m_isLayoutInProgress); re-entrancy test | closed |
| T-07-12 | Denial of Service | `recycle_pool.rs` | medium | mitigate | Pools hold only elements the repeater recycled; elements cleared from the pool when the owner unloads (Leak tests in 07-30); live-object counts asserted in tests | closed |
| T-07-13 | Elevation of Privilege | `popup_automation_peer.rs` | medium | mitigate | Peer holds the popup weakly; Close on a closed or dropped popup returns ElementNotAvailable; window-state values validated against the enum | closed |
| T-07-14 | Tampering | `api/model/ids.lock` | high | mitigate | Append-only check in acceptance criteria (`git diff` shows no removed lines); `api-gen -- check` drift gate in CI | closed |
| T-07-15 | Tampering | `tools/xamlom-extract/Program.cs` | medium | mitigate | Rule scoped to `Microsoft.UI.Xaml.Automation.Peers`; reviewer diff of xamlom.json must show changes only there | closed |
| T-07-16 | Denial of Service | `composition_target::prepare_frame` | medium | mitigate | Handlers are snapshotted before raising (no borrow across callouts, ADR 0003); the second layout pass is bounded by the existing 250-iteration `MaxLayoutIterations` guard | closed |
| T-07-17 | Repudiation | `tracking/upstream-tests/**` | medium | mitigate | Every moved row carries a reason grounded in the upstream body; `--closed-phase` plus the completed-plan check make a hidden leftover fail CI | closed |
| T-07-18 | Tampering | `direct_manipulation.rs` | medium | mitigate | Events pass `InputEvent::validate()` before dispatch (T-05-08); handler registry drained before callbacks, `Weak` element refs, never-reused ids (no stale-handler call after unregister) | closed |
| T-07-19 | Tampering | `UIElement::start_bring_into_view_with_options` | medium | mitigate | Reject NaN/inf offsets and ratios with an error before raising (ASVS V5) | closed |
| T-07-20 | Denial of Service | `layout_manager` effective-viewport pass | medium | mitigate | Queue drained with `mem::take`, no borrow across handlers; 250-iteration guard returns `LayoutError::Cycle` (tested) | closed |
| T-07-21 | Tampering | `uia_pattern_provider.rs` | medium | mitigate | Every dispatch checks owner liveness and IsEnabled first (ElementNotAvailable / ElementNotEnabled as WinUI), and validates numeric arguments (finite, in range) before calling the peer | closed |
| T-07-22 | Tampering | `range_base.rs`, `range_base_automation_peer.rs` | medium | mitigate | NaN/inf rejected in `validate_set` and in RangeValue.SetValue; coercion keeps Minimum <= Value <= Maximum (ASVS V5) | closed |
| T-07-23 | Denial of Service | `scroll_bar.rs` OnApplyTemplate | low | mitigate | Missing or wrongly typed parts degrade as WinUI (feature disabled) with a strict-mode TemplatePartMissing diagnostic, never a panic; test with a stripped template | closed |
| T-07-24 | Tampering | `scroll_viewer_automation_peer.rs` | medium | mitigate | SetScrollPercent accepts only [0,100] or the NoScroll sentinel, otherwise ArgumentException-equivalent error; non-scrollable axis returns InvalidOperation as WinUI | closed |
| T-07-25 | Tampering | `scroll_viewer.rs` zoom | medium | mitigate | NaN/inf/non-positive zoom factors rejected; factor clamped to [Min, Max]; Min > Max coerced as WinUI (ASVS V5) | closed |
| T-07-26 | Denial of Service | `grid.rs` child added during measure | medium | mitigate | Re-entrant add is queued for the next measure pass under the existing 250-iteration layout guard; no borrow held across the add (ADR 0003) | closed |
| T-07-27 | Denial of Service | `bitmap_icon.rs`, `image_icon.rs` | medium | mitigate | Decoding goes through the existing uno-imaging limits and ms-appx resolution (Phase 3/6 caps); a failed decode leaves the icon empty with ImageFailed semantics, no panic | closed |
| T-07-28 | Denial of Service | `text_range_adapter.rs` Move/FindText | medium | mitigate | Move counts clamp at document bounds (returns the actual count moved, no loop past the text); FindText bounded by text length; offsets validated against the current text on every call because text can change between calls | closed |
| T-07-29 | Denial of Service | uno-imaging surface cache | medium | mitigate | Refcounted release on last user; load/unload cycle tests assert live-object counts return to baseline; release never frees a surface with remaining users (use-after-free prevented by refcount, ADR 0003) | closed |
| T-07-30 | Denial of Service | TextHighlighter ranges in `text_block.rs` | medium | mitigate | Ranges are clamped to the text length in UTF-16 units and empty/negative ranges ignored, as WinUI; out-of-range test case | closed |
| T-07-31 | Denial of Service | `scroll_viewer_anchoring.rs` | medium | mitigate | Anchor candidates held weakly and pruned when dropped; offset correction runs once per arrange under the 250-iteration layout guard; no borrow across AnchorRequested | closed |
| T-07-32 | Denial of Service | `modern_collection_base_panel_window_management.rs` | high | mitigate | Realised count bounded by the visible window plus CacheLength buffer regardless of item count (tested at 1,000 here, 100,000 in 07-32); estimation never iterates all items; no borrow across generator callouts (ADR 0003) | closed |
| T-07-33 | Denial of Service | `modern_collection_base_panel_cache_manager.rs` | high | mitigate | Recycle queue trimmed to WinUI's limits; live-object bound asserted in tests; re-entrant collection changes queued, no borrow across Clear/Prepare callouts (ADR 0003) | closed |
| T-07-34 | Denial of Service | `wrapping_layout_strategy_impl.rs` | medium | mitigate | Zero or non-finite item sizes handled as WinUI (fallback sizing) so row/column counts never divide by zero or loop unbounded; test cases for each | closed |
| T-07-35 | Denial of Service | `oriented_virtualizing_panel.rs` | medium | mitigate | Generation bounded by viewport fill; cancelled cleanups bounded by WinUI's rules; no borrow across generator or handler callouts (ADR 0003) | closed |
| T-07-36 | Denial of Service | `build_tree_scheduler.rs`, `phaser.rs` | medium | mitigate | Work per frame bounded by the 40 ms pump-time budget; remaining work deferred to the next frame; leak tests assert live-object counts return after unload | closed |
| T-07-37 | Denial of Service | `flow_layout_algorithm.rs` | medium | mitigate | Non-finite or negative sizes/spacings rejected or treated as WinUI does; generation loops bounded by item count and the realization rect; zero-size items cannot spin the forward generator (WinUI guard ported and tested) | closed |
| T-07-38 | Tampering | `src/bin/stress.rs` counting allocator | medium | mitigate | Thin wrapper delegating every call to `System` with relaxed atomics only; confined to the bin target (lib keeps `forbid(unsafe_code)`); SAFETY comment states the GlobalAlloc contract is forwarded unchanged | closed |
| T-07-39 | Repudiation | `baseline/stress-07.json` | low | mitigate | Record carries commit, profile, os and cpu; BASELINE.md states it is informational and not a comparison (D-12) | closed |
| T-07-40 | Tampering | `element_manager.rs`, `inspecting_data_source.rs` re-entrancy | high | mitigate | Handlers raised from a snapshot with no class-data borrow held; collection changes during measure deferred as ItemsRepeater does; insert/remove/reset re-entrancy tests | closed |
| T-07-41 | Denial of Service | `unique_id_element_pool.rs` | low | mitigate | Pool emptied at the end of each reset pass as UniqueIdElementPool.cpp does; live-object count asserted in a test | closed |
| T-07-42 | Tampering | `item_template_wrapper.rs`, `recycling_element_factory.rs` | medium | mitigate | No borrow across GetElement/SelectTemplateKey callouts; a SelectTemplateKey returning an unknown key fails with a typed error as WinUI throws, never a panic | closed |
| T-07-43 | Denial of Service | `scroll_fling_simulation.rs` | medium | mitigate | Fling terminates on velocity/offset thresholds and unsubscribes from Rendering when done; huge velocities clamp at the extent; a test asserts the subscription ends | closed |
| T-07-44 | Denial of Service | `modern_collection_base_panel_window_management.rs` window shift | high | mitigate | Each shift realises at most the visible window plus the CacheLength buffer; unlinking runs before realisation so the live count never exceeds the bound; no borrow across generator callouts (ADR 0003); bounded-count test across 10 scroll steps | closed |
| T-07-45 | Denial of Service | `selection_tree_helper.rs` nested traversal | medium | mitigate | Traversal is iterative with an explicit stack and visits only realised child nodes; a ChildrenRequested handler returning its own parent cannot recurse unboundedly (depth bounded by the IndexPath length being resolved); test with a self-referencing source | closed |
| T-07-46 | Tampering | `index_path.rs`, `selection_model.rs` index arguments | medium | mitigate | Negative or out-of-range indices return a typed error as WinUI throws invalid-argument, never panic or index out of bounds; tests | closed |
| T-07-47 | Denial of Service | `lined_flow_layout.rs` line building | medium | mitigate | NaN, negative or zero LineHeight/item widths handled as WinUI validates them (property validation rejects invalid values); line loops bounded by item count; zero-width items cannot spin the line builder (test) | closed |
| T-07-48 | Tampering | `lined_flow_layout_items_info_requested_event_args.rs` setters | high | mitigate | Array lengths checked against the requested length and range start against the item count, as WinUI throws; non-finite or negative ratios/widths rejected; tests for each rejection | closed |
| T-07-49 | Denial of Service | fast-path estimation | medium | mitigate | Estimation never iterates all items (averages over supplied ranges); SnapToPower bounded; 10,000-item test asserts realised count stays at the visible lines | closed |
| T-07-50 | Tampering | `lined_flow_layout.rs` LockItemToLine | medium | mitigate | Out-of-range indices return WinUI's error, never index out of bounds; locking during measure deferred as WinUI does; tests | closed |
| T-07-51 | Repudiation | `tracking/deviations/07-38-lined-flow-layout-test-hooks.md` | low | mitigate | Every unported member is named with its upstream line so the port tracker and reviewers can audit scope | closed |
| T-07-52 | Denial of Service | `transition_manager.rs` element retention | medium | mitigate | A removing element is held only until its transition completes; a provider that never completes is bounded because the repeater's unload clears pending transitions as TransitionManager.cpp does; live-object count test after unload | closed |
| T-07-53 | Tampering | `item_collection_transition_provider.rs` re-entrancy | medium | mitigate | Transitions snapshotted before StartTransitions; no class-data borrow across overrides or the Rendering callback (ADR 0003) | closed |
| T-07-SC | Tampering | Cargo installs | high | mitigate | No new dependency added in any Phase 7 plan (D-18); workspace crates only; `api-gen -- check`, `capi-header-check`, `stub-gate`, `core-purity` green; ids.lock diff in Phase 7 removes 0 lines. | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|

*Accepted risks do not resurface in future audit runs.*

No accepted risks.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-19 | 54 | 53 | 1 (below high threshold) | gsd-secure-phase (L1 grep-depth; ASVS 1; register authored at plan time) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed (no open threat at or above high severity)
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-19

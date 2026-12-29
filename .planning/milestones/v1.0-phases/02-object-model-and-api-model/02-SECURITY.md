---
phase: "02"
slug: "object-model-and-api-model"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-16"
---

# Phase 02 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| crates.io → workspace | new workspace dependencies enter Cargo.lock | pinned crate versions |
| contributor source → CI gate | headers, inventories and ids.lock are hand-edited inputs the gate trusts | port-status inventories, api/model/ids.lock, overrides.json |
| pinned WinUI source → xamlom-extract / defaults-extract | upstream C# extracted and built locally from a pinned commit | WinUI source tree, extracted API model JSON |
| other threads → UI thread | cross-thread posts and release notifications | Send-only handle, generational handles |
| C host → Rust core (C ABI) | raw FFI calls across the generic ABI | pointers, lengths, UTF-8 strings, handles, value kinds, fn pointers |
| untrusted strings → value converters | geometry mini-language and number parsing | arbitrary user text |
| object graph (parent ↔ child, template ↔ page) | ownership, propagation walks and name scopes | object references, names |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-02-SC (02-01) | Tampering | `slotmap`, `smallvec`, `bitflags` workspace deps | high | mitigate | `=`-pinned versions from the RESEARCH package-legitimacy audit (all OK, approved by D-06); Cargo.lock committed; no other new crate | closed |
| T-02-06 | Repudiation | port-status trusting a `ported` disposition | medium | mitigate | `--check` requires a mapped Rust test that exists and passes in the same run; `undecided` and empty reasons fail; a waiver needs a link | closed |
| T-02-07 | Tampering | header claims a pinned SHA while code came from the 1.8 working tree | medium | mitigate | `--capture` checks every cited path at the pinned SHA via `git cat-file -e`; non-pin SHAs need a deviation file | closed |
| T-02-08 | Tampering | `ids.lock` edited so an ID changes or is reused | high | mitigate | existing `check_lock` refusal kept and re-tested (`t5_edited_lock_entry_is_refused`); acceptance gate that the lock diff is additions only | closed |
| T-02-09 | Repudiation | override patch with no rationale | low | mitigate | patches without `reason` fail generation | closed |
| T-02-SC (02-02) | Tampering | serde/serde_json in api-gen | low | accept | tools-only, already in the Phase 1 lock; no new crate | closed — accepted risk |
| T-02-10 | Denial of service | `parse_geometry`, number parsing on very long or malformed strings | medium | mitigate | iterative parser, `Result` everywhere, no-panic corpus test with 10k-character inputs | closed |
| T-02-11 | Tampering | culture-dependent parsing changing values | low | mitigate | invariant ASCII parsing ported from `FloatFromString`; tests use `.` decimals only and reject `,` decimals where WinUI does | closed |
| T-02-12 | Elevation of privilege | use-after-free in `Strong`/`Weak` | high | mitigate | unsafe confined to `refcount.rs`, `SAFETY` comments, Miri in CI on every push | closed |
| T-02-04 | Tampering | `ForeignRef` released twice or inside a borrow | high | mitigate | take-once slot; release called after the take with no borrow held; re-entrant release test | closed |
| T-02-13 | Denial of service | stack overflow freeing a deep tree | medium | mitigate | iterative worklist release; 10k-deep test on a 256 KiB stack | closed |
| T-02-03 | Tampering | cross-thread post touching UI-thread state | high | mitigate | only the `Send` handle crosses threads; it touches a `Mutex` queue; all object work runs inside `pump`; wrong-thread calls return errors (tests) | closed |
| T-02-14 | Denial of service | re-entrant callback panicking on a held borrow | medium | mitigate | callouts after borrows are released in uno-host and uno-dispatch; re-entrancy tests | closed |
| T-02-15 | Tampering | extraction from the wrong commit or working tree | high | mitigate | `git archive <pinned sha>` into a clean `.cache` dir; commit verified with `git cat-file -t`; determinism check | closed |
| T-02-16 | Elevation of privilege | building/running upstream C# locally | low | accept | Microsoft's MIT source at a pinned commit, built locally only, never in CI or shipped; no NuGet packages | closed — accepted risk |
| T-02-SC (02-06) | Tampering | NuGet restore for the tool | low | mitigate | projects reference only each other; no PackageReference added | closed |
| T-02-17 | Spoofing | a dynamic type registered under a static type's name | medium | mitigate | duplicate-name refusal across static and dynamic tables (test) | closed |
| T-02-18 | Denial of service | ID exhaustion of the dynamic range | low | mitigate | `MetaError::Exhausted` when the counter would wrap past `u32::MAX`; no panic | closed |
| T-02-19 | Tampering | a mis-parsed default shipping silently | medium | mitigate | every literal cites file:line; determinism check; Uno cross-check report surfaces disagreements; api-gen parses values by declared type and errors on mismatch | closed |
| T-02-SC (02-08) | Tampering | packages for the tool | low | mitigate | file-based app with no package references | closed |
| T-02-01 | Tampering | type confusion through a mismatched `Value` | high | mitigate | kind and struct/enum type checked against `PropInfo` or the registered kind before mutation; `TypeMismatch` test | closed |
| T-02-02 | Denial of service | re-entrant callback panicking on a held borrow | high | mitigate | callouts after mutation with no borrow held; snapshot observer iteration; create-default callback invoked after its fn pointer is copied out and every borrow released; ported SPIKE-06 torture test | closed |
| T-02-20 | Tampering | Foreign release twice | high | mitigate | `Rc<ForeignRef>` sharing plus take-once release; release-count tests | closed |
| T-02-21 | Denial of service | re-entrant callbacks during animated-value changes | medium | mitigate | all level changes use the single 02-09 callout path (no borrow across callouts); matrix tests include callbacks that set values | closed |
| T-02-22 | Tampering | values bypassing type validation via the style/animation APIs | medium | mitigate | `set_value_with_source` and `set_animated_value` reuse the kind check; a mismatch test per API | closed |
| T-02-23 | Denial of service | out-of-range index or re-entrant mutation panicking | medium | mitigate | `Result` for every indexed operation; snapshot/pending-list dispatch; tests for both | closed |
| T-02-24 | Tampering | non-DO stored in a DependencyObjectCollection | low | mitigate | type check on insert with a test | closed |
| T-02-25 | Elevation of privilege | activating an abstract or internal type by name | medium | mitigate | abstract/static flags and vtable presence checked; internal types are absent from the model (D-03); tests | closed |
| T-02-26 | Denial of service | parent cycle causing infinite walks or leaks | medium | mitigate | ancestor check before insert; already-parented check; tests | closed |
| T-02-27 | Denial of service | handler mutating the tree or handler list during routing | high | mitigate | route and handler snapshots before invocation; no borrow across calls; re-entrancy tests | closed |
| T-02-28 | Denial of service | stack overflow in Enter/Leave of deep trees | medium | mitigate | explicit-stack walks; 10k-deep test on a 256 KiB stack | closed |
| T-02-29 | Tampering | handler `release` called twice | medium | mitigate | take-once on removal or element teardown; release-count test | closed |
| T-02-05 | Denial of service | Rust panic unwinding into C | high | mitigate | `catch_unwind` guard on every export -> `UNO_ERR_PANIC`; dist profile `panic=abort`; panic test | closed |
| T-02-30 | Elevation of privilege | use-after-free through a stale handle | high | mitigate | generational slotmap keys; stale handle -> `UNO_ERR_STALE_HANDLE`; harness check | closed |
| T-02-31 | Tampering | cross-thread call into the `!Send` core | high | mitigate | UI-thread id recorded at `uno_init`; other threads get `UNO_ERR_WRONG_THREAD`; only `uno_post_release` queues across threads | closed |
| T-02-32 | Tampering | null pointers, bad lengths, invalid UTF-8, wrong value kind (ASVS V5) | high | mitigate | null/len/UTF-8 checks before use; kind checked against the property; status codes; tests per case | closed |
| T-02-SC (02-14) | Tampering | cbindgen 0.29.4 install in CI; slotmap | medium | mitigate | `cargo install --version 0.29.4 --locked`; slotmap `=1.1.1` from the D-06 audited set | closed |
| T-02-33 | Denial of service | recursive descendant notification on deep trees | medium | mitigate | explicit-stack walks for propagation and theme; a 10k-deep propagation test | closed |
| T-02-34 | Denial of service | callback re-entrancy during propagation | medium | mitigate | propagation uses the single callout path with no borrow held; a callback that changes an ancestor during propagation is tested | closed |
| T-02-35 | Information disclosure | a template's internal parts visible from the page scope | low | mitigate | per-instance template tables; isolation tests | closed |
| T-02-36 | Denial of service | name tables keeping elements alive (leak) | medium | mitigate | weak registrations; owner-keyed tables pruned on owner death; live-count test | closed |
| T-02-37 | Denial of service | ContentControl/UserControl Content set to self or an ancestor (02-17) | high | mitigate | `validate_content` via `ClassVTable::validate_set` refuses the set before mutation; tests in tree.rs and capi.rs | closed |
| T-02-38 | Denial of service | strong parent cycle leaking the subtree (02-17) | medium | mitigate | same cycle refusal; `is_self_or_ancestor` shared with `UIElementCollection::check_child` | closed |
| T-02-39 | Tampering | collection removal clearing a parent link owned by another host (02-17) | medium | mitigate | owner-guarded `set_parent(None)` in every removal; `collection_removal_clears_parent_only_when_owner` | closed |
| T-02-40 | Tampering | posted release drained by a non-owning UI thread frees an unrelated object (02-18) | high | mitigate | process-unique handles from `OWNERS`; queue entries carry owner ThreadId; `drain_post_release` returns only the caller's; threads.rs tests | closed |
| T-02-41 | Elevation of privilege | handle from thread A resolving to thread B's object (02-18) | high | mitigate | per-thread `SecondaryMap` lookup with globally unique keys; `a_handle_from_another_ui_thread_is_stale` | closed |
| T-02-42 | Denial of service | lock ordering between OWNERS and POST_RELEASE (02-18) | medium | mitigate | the two mutexes are never held together (OWNERS lock scoped out before POST_RELEASE); poisoned locks recovered with `into_inner` | closed |
| T-02-43 | Denial of service | inherited walk over a parent cycle (02-19) | low | transfer | cycles are made impossible by 02-17 (T-02-37); the walk itself is unchanged | closed |
| T-02-44 | Repudiation | stale `awaiting:` dispositions hide untracked work and the gate passes (02-20) | medium | mitigate | `--check` rejects awaiting tokens naming a plan with a SUMMARY; unit test `awaiting_a_completed_plan_is_a_violation` | closed |
| T-02-45 | Tampering | extractor silently dropping tests with long attribute runs (02-20) | low | mitigate | unbounded attribute-skipping scan; unit test with seven attribute/comment lines; re-capture is idempotent | closed |
| T-02-SC (02-17..02-21) | Tampering | npm/pip/cargo installs | high | accept | no package added by any gap-closure plan (Cargo.lock unchanged since 81c84e5) | closed — accepted risk |
| T-02-46 | Denial of service | ObservableVector mutators panic "already borrowed" when a Foreign release re-enters the vector (02-21) | high | mitigate | `observable_vector.rs` set_at/remove_at/remove_at_end/clear/replace_all move the displaced value out of the `items` borrow (`mem::replace`/`mem::take`/block return) and `drop(displaced)` before `raise`; seven `*_drops_displaced_foreign_after_borrow_release` / ordering tests in `tests/collections.rs` | closed |
| T-02-47 | Denial of service | last `Strong<DependencyObject>` whose ForeignSlot release re-enters the collection (02-21) | medium | mitigate | same deferred drop covers `release_box`; `removing_last_object_with_foreign_release_reenters_vector`, `clear_last_objects_…`, DOC and ItemCollection tests | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-01 | T-02-SC (02-02) | serde/serde_json are tools-only and already in the Phase 1 lock; no new crate | plan 02-02 disposition: accept | 2026-12-15 |
| AR-02 | T-02-16 | Building/running Microsoft MIT upstream C# locally at a pinned commit only; never in CI or shipped; no NuGet packages | plan 02-06 disposition: accept | 2026-12-15 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-16 | 41 | 41 | 0 | claude-code (execute-phase verify:post, ASVS L1) |
| 2026-12-16 | 51 | 51 | 0 | claude-code (gap-closure verify:post, ASVS L1) |
| 2026-12-16 | 53 | 53 | 0 | claude-code (02-21 gap-closure verify:post, ASVS L1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-16

## Security Audit 2026-12-16

| Metric | Count |
|---|---|
| Threats found | 10 |
| Closed | 10 |
| Open | 0 |

## Security Audit 2026-12-16

| Metric | Count |
|---|---|
| Threats found | 3 |
| Closed | 3 |
| Open | 0 |

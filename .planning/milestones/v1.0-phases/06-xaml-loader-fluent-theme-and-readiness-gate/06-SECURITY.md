---
phase: "06"
slug: "xaml-loader-fluent-theme-and-readiness-gate"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-19"
---

# Phase 06 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| untrusted XAML text -> uno-xaml parser | App files, dictionary strings and `ms-appx:///` resources | Arbitrary XML |
| untrusted XAML markup-extension text -> uno-xaml | Extension names, arguments and nesting | App/theme XAML |
| untrusted XAML namespace declarations -> conditional evaluator | `xmlns` URIs and `mc:Ignorable` lists | App/theme XAML |
| untrusted XAML + `ms-appx:///` URIs -> loader/object writer | Dictionary Source URIs, element/type names | App/theme XAML |
| untrusted XAML -> diagnostics sink | Error and diagnostic strings | Derived from untrusted XAML |
| untrusted XAML deferral directives -> ElementStub builder | `x:Load` / `x:DeferLoadStrategy` | App/theme XAML |
| untrusted XAML resource URIs + `.resw` files -> resource loader | `ms-appx:///`, `ms-resource:`, `.resw` content | App/package data |
| host/foreign code -> core callbacks; core -> host side effects | `OnLaunched`, `UnhandledException`, `HostServices` | Host-supplied callbacks, OS side effects |
| vendored corpus -> build.rs and parser | Repo-controlled embedded data | Vendored Fluent XAML |
| C host -> core callbacks, foreign vtables, metadata provider | FFI boundary | C pointers, type names, XAML text |
| checked-in text / tracker JSON / local build -> CI gates | Baseline, inventories, size budget | Repo-controlled data |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-06-01 | Denial of Service | `crates/uno-xaml/src/scanner.rs` | high | mitigate | DOCTYPE/entity refused (`allow_dtd: false`); 1 MiB and depth-128 caps in `ParseOptions::untrusted()`; `trusted_embedded()` only for the repo-controlled corpus | closed |
| T-06-02 | Tampering | `crates/uno-xaml/src/parser.rs`, `type_registry.rs` | high | mitigate | `Result`-returning parser, unknown names stay `Unknown`, positioned `XamlParseError` | closed |
| T-06-03 | Denial of Service | `crates/uno-xaml/src/markup_extensions.rs` | medium | mitigate | `MAX_MARKUP_NESTING = 32`; positioned error on unbalanced braces | closed |
| T-06-04 | Tampering | `crates/uno-xaml/src/markup_extensions.rs` | medium | mitigate | Typed `MarkupExtensionError`; no panic or silent misassignment | closed |
| T-06-05 | Spoofing | `crates/uno-xaml/src/namespace.rs`, `parser.rs` | high | mitigate | Keep/skip decided before schema resolution; skipped subtrees never resolved; unknown predicates error | closed |
| T-06-06 | Tampering | `crates/uno-xaml/src/loader.rs`, `crates/uno-imaging/src/package_provider.rs` | high | mitigate | All URIs pass `uno_imaging::ms_appx::resolve` -> `PackagePath` (rejects `..`, backslash, drive letters, UNC, host, control chars) | closed |
| T-06-07 | Tampering | `crates/uno-xaml/src/object_writer.rs`, `type_registry.rs` | high | mitigate | Activation only through `uno_element::activate_type` (rejects abstract/static/unknown); no borrow across callbacks | closed |
| T-06-08 | Denial of Service | `crates/uno-props/src/diagnostics.rs` | medium | mitigate | `MAX_DIAGNOSTIC_RECORDS = 10_000`, `MAX_DIAGNOSTIC_MESSAGE_BYTES = 512`; strict flag host-only, permissive default records nothing | closed |
| T-06-09 | Tampering | `crates/uno-element/src/element_stub.rs`, `crates/uno-xaml/src/deferred.rs` | medium | mitigate | Idempotent materialisation, builder state copied out of `RefCell`, released/stale stub cannot build into dead parent | closed |
| T-06-10 | Tampering | `crates/uno-appmodel/src/resource_loader.rs`, `crates/uno-xaml/src/xuid.rs` | high | mitigate | Resource paths are `PackagePath`; `.resw`/fonts fetched only through the package provider | closed |
| T-06-11 | Denial of Service | `crates/uno-appmodel/src/resw.rs` | medium | mitigate | `MAX_RESW_BYTES = 1 MiB`, DOCTYPE/entity refused, typed `ReswError` | closed |
| T-06-12 | Tampering | `crates/uno-styling/src/application.rs` | high | mitigate | State copied out of `RefCell` before invoking callbacks; callbacks are function pointers + ctx; panic caught and routed to UnhandledException | closed |
| T-06-13 | Spoofing | `crates/uno-host/src/services.rs`, `crates/uno-appmodel/src/*.rs` | medium | mitigate | `HostServices` slots are `Option<extern "C" fn>` + ctx with null checks; handles generational and thread-checked; foreign state release-once | closed |
| T-06-14 | Information disclosure | `crates/uno-capi/src/status.rs` | medium | mitigate | Unsupported members return `UNO_ERR_NOT_SUPPORTED` (-13) with `uno_last_error` naming `type.member`; table-driven test asserts no panic/generic code | closed |
| T-06-15 | Tampering | `crates/uno-theme-fluent/build.rs` | medium | mitigate | Sorted walk confined to corpus root; `symlink_metadata` rejects symlinks/non-files; `rerun-if-changed` names corpus dir | closed |
| T-06-16 | Denial of Service | `crates/uno-xaml/src/parser.rs`, `crates/uno-theme-fluent/src/lib.rs` | medium | mitigate | Parser caps apply to every corpus file; merged dictionary parses with `trusted_embedded()` (8 MiB); per-thread parse cache; bounded unknown maps | closed |
| T-06-17 | Tampering | `crates/uno-capi/src/exports.rs`, `crates/uno-element/src/activation.rs` | high | mitigate | Foreign vtables in process-lifetime arena; trampolines copy state out of `RefCell`; every export wrapped in `guard` (no unwind across C); slot ids/pointers validated | closed |
| T-06-18 | Spoofing | `crates/uno-capi/src/exports.rs` | high | mitigate | `uno_register_class` / `uno_register_type` reject names colliding with static API-model types; property lookup walks base chain | closed |
| T-06-19 | Spoofing | `crates/uno-capi/src/handles.rs` | medium | mitigate | Generational `slotmap` handles return `UNO_ERR_STALE_HANDLE`; foreign state/value released exactly once; per-UI-thread handle tables | closed |
| T-06-20 | Tampering | `tracking/xaml-unknowns-baseline.txt` | low | mitigate | `unattributed()` rejects entries without one of the five classes; `--check` fails on unattributed baseline entry (unit test `check_fails_on_an_unattributed_baseline_entry`) | closed |
| T-06-21 | Repudiation | SC2 override | low | mitigate | Override carries `accepted_by`/`accepted_at` in `06-VERIFICATION.md` plus `tracking/deviations/06-11-sc2-scope-override.md` | closed |
| T-06-22 | Repudiation | `tracking/upstream-tests/*.json` | medium | mitigate | `ported` requires a passing mapped test (port-status enforces); re-points name an existing unexecuted PLAN | closed |
| T-06-23 | Tampering | `size-budget.toml` | low | mitigate | Raise tied to two recorded measurements with SHAs and a reason line; `allow_growth_bytes` unchanged | closed |
| T-06-24 | Repudiation | `tracking/upstream-tests/*.json` (flyout/theme inventories) | medium | mitigate | Same port-status enforcement as T-06-22; SUMMARY table records evidence per row | closed |
| T-06-SC | Tampering | Cargo installs | high | mitigate | Only new crate is `roxmltree =0.21.3`, owner-approved 2026-12-18 (plan 06-01 Task 1, `TOOLCHAIN.md`); no other dependency added; `uno.h` regenerated and drift-checked; C compiled `-Wall -Werror` | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-06-01 | T-06-17 | `crates/uno-capi/src/foreign_class.rs` casts host function pointers back to the slot signature with `transmute_copy`; a host registering the wrong signature is UB. Documented in the C contract; no runtime signature check (threat flag from 06-10-SUMMARY). | Steve Bilogan (phase owner, via /gsd-verify-work acceptance) | 2026-12-19 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-19 | 25 | 25 | 0 | gsd-secure-phase (L1 grep-depth; ASVS 1; register authored at plan time) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-19

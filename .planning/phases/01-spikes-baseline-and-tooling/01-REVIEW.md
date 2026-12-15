---
phase: 01-spikes-baseline-and-tooling
reviewed: 2026-12-15T19:33:17Z
depth: standard
files_reviewed: 66
files_reviewed_list:
  - .cargo/config.toml
  - .github/workflows/ci.yml
  - .github/workflows/wasm-dotnet.yml
  - Cargo.toml
  - apps/hello/src/main.rs
  - baseline/analyze.cs
  - baseline/frame-hook/StartupHook.cs
  - baseline/run.ps1
  - bindings/c/uno.h
  - bindings/c/uno_generic.h
  - crates/uno-host/Cargo.toml
  - crates/uno-host/src/lib.rs
  - crates/uno-skia-sys/src/lib.rs
  - image-diff-policy.toml
  - rust-toolchain.toml
  - size-budget.toml
  - spikes/s01-skia-capi/run.ps1
  - spikes/s01-skia-capi/src/main.rs
  - spikes/s02-dotnet-wasm/.cargo/config.toml
  - spikes/s02-dotnet-wasm/Cargo.toml
  - spikes/s02-dotnet-wasm/host/Program.cs
  - spikes/s02-dotnet-wasm/host/wwwroot/main.js
  - spikes/s02-dotnet-wasm/run.ps1
  - spikes/s02-dotnet-wasm/rust-toolchain.toml
  - spikes/s02-dotnet-wasm/serve.mjs
  - spikes/s02-dotnet-wasm/src/lib.rs
  - spikes/s03-rust-wasm/.cargo/config.toml
  - spikes/s03-rust-wasm/Cargo.toml
  - spikes/s03-rust-wasm/run.ps1
  - spikes/s03-rust-wasm/rust-toolchain.toml
  - spikes/s03-rust-wasm/serve.mjs
  - spikes/s03-rust-wasm/src/main.rs
  - spikes/s03-rust-wasm/web/glue.js
  - spikes/s04-winit-pump/Cargo.toml
  - spikes/s04-winit-pump/run.ps1
  - spikes/s04-winit-pump/src/main.rs
  - spikes/s05-text/Cargo.toml
  - spikes/s05-text/run.ps1
  - spikes/s05-text/src/lib.rs
  - spikes/s05-text/tests/diff.rs
  - spikes/s06-reentrancy/Cargo.toml
  - spikes/s06-reentrancy/src/arena.rs
  - spikes/s06-reentrancy/src/lib.rs
  - spikes/s06-reentrancy/src/rc.rs
  - spikes/s06-reentrancy/src/script.rs
  - spikes/s06-reentrancy/tests/torture.rs
  - spikes/s07-lifetime/Cargo.toml
  - spikes/s07-lifetime/run.ps1
  - spikes/s07-lifetime/src/lib.rs
  - spikes/s07-lifetime/tests/header.rs
  - spikes/s08-api-model/Cargo.toml
  - spikes/s08-api-model/cbindgen.toml
  - spikes/s08-api-model/src/api_tables.rs
  - spikes/s08-api-model/src/lib.rs
  - tests/c/header_smoke.c
  - tools/api-gen/Cargo.toml
  - tools/api-gen/src/lib.rs
  - tools/api-gen/src/main.rs
  - tools/api-gen/tests/model.rs
  - tools/oracles/gc-host/Program.cs
  - tools/oracles/skia-audit/audit.cs
  - tools/oracles/text-oracle/Program.cs
  - tools/oracles/uno-capture/Program.cs
  - tools/skia-bindgen/src/main.rs
  - tools/xtask/Cargo.toml
  - tools/xtask/src/image_diff.rs
  - tools/xtask/src/main.rs
findings:
  critical: 1
  warning: 15
  info: 11
  total: 27
  necessity: 0
status: issues_found
---

# Phase 01: Code Review Report

**Reviewed:** 2026-12-15T19:33:17Z
**Depth:** standard
**Files Reviewed:** 66
**Status:** issues_found

## Summary

I reviewed every file in scope. The permanent infrastructure (`tools/`, `crates/`, `bindings/`, `.github/workflows/`) got the closest reading. I read the spikes for bugs that would make their gate evidence wrong, not for production polish. The generated `bindings_dynamic.rs` and `bindings_static.rs` were excluded as instructed. I reviewed their generator, `tools/skia-bindgen`.

Key concerns:

1. **The text oracle has a memory-safety bug.** `tools/oracles/text-oracle` passes a pinned string pointer to `ubrk_open`, which aliases the text rather than copying it. The iteration then runs after the `fixed` scope ends. A GC compaction during a run can corrupt the ICU line-break evidence that SPIKE-05 is gated on (CR-01).
2. **CI does not exercise most of the permanent tooling.** `cargo test --workspace` only reaches `xtask` and `hello`. No workflow runs the `uno-host` tests, the `api-gen` tests, `api-gen check` (ID/header drift), the s08 fingerprint test or `header_smoke.c` (WR-01). The WASM proof workflow also misses changes to `crates/uno-skia-sys` (WR-02), and no job sets a timeout (WR-03).
3. **Several gates can pass silently or measure the wrong thing:**
   - `xtask size` can measure a stale binary (WR-04).
   - `xtask image-diff` passes when a sidecar excludes the whole image (WR-05).
   - The EH-instruction scanners can report a false zero (WR-13).
   - The skia audit under-approximates virtual dispatch while claiming an upper bound (WR-11).
   - `baseline/run.ps1` mixes runs from different builds into one median (WR-09).

The `necessity-review.md` and `cicd-review-patterns.md` references were read and applied. No finding met the necessity evidence rule, so no necessity findings are reported.

## Critical Issues

### CR-01: ICU break iterator keeps a pointer to an unpinned managed string

**File:** `tools/oracles/text-oracle/Program.cs:343-362`
**Issue:** `ubrk_open` does not copy its text. The iterator keeps a reference to the buffer passed in, and `ubrk_first` and `ubrk_next` read it later. The `fixed (char* p = text)` block closes at line 349, right after `ubrk_open`. The `ubrk_first`/`ubrk_next` loop at lines 350-358 runs after `text` is no longer pinned. If the GC compacts and moves the string during the loop (the UCD runs call this tens of thousands of times), ICU reads freed or relocated memory. The result is wrong break positions written to `oracle.json`, or an access violation. SPIKE-05's line-break residual classification is computed from these values. `Bidi()` (lines 378-401) does this correctly and keeps every ICU call inside `fixed`.
**Fix:** Keep the whole iterator lifetime inside the pinned scope:
```csharp
fixed (char* p = text)
{
    iterator = ubrk_open(breakType, locale, (IntPtr)p, text.Length, out var status);
    Check(status, "ubrk_open");
    try
    {
        for (var at = ubrk_first(iterator); at >= 0; at = ubrk_next(iterator))
            result.Add(Ucd.Utf16ToScalar(text, at));
    }
    finally { ubrk_close(iterator); }
}
```
Then regenerate `spikes/s05-text/evidence/oracle.json` and `diff.md`.

## Warnings

### WR-01: CI never runs the tests or drift check of the permanent tooling outside the root workspace

**File:** `.github/workflows/ci.yml:30`, `Cargo.toml:6`
**Issue:** `Cargo.toml` excludes `crates`, `tools/api-gen`, `tools/skia-bindgen` and `spikes` from the workspace. So `cargo test --workspace` (ci.yml:30) only builds and tests `tools/xtask` and `apps/hello`. No workflow runs any of these:
- `cargo test` for `crates/uno-host` (the pump contract).
- `cargo test` for `tools/api-gen` (ID permanence and determinism tests).
- `api-gen check`, which detects drift between `api/sources`, `ids.lock`, `uno.h` and `api_tables.rs`.
- The s08 `header_fingerprint_matches` test.
- A compile of `tests/c/header_smoke.c`.

Nothing checks that `bindings/c/uno_generic.h` still matches `cbindgen` output. As a result, a hand edit to `uno.h`, an edited `ids.lock`, or a broken dispatcher reaches `main` green.
**Fix:** Add a job, or steps in the `size` job:
```yaml
- run: cargo test --manifest-path crates/uno-host/Cargo.toml
- run: cargo test --manifest-path tools/api-gen/Cargo.toml
- run: cargo run --manifest-path tools/api-gen/Cargo.toml -- check
- run: cargo test --manifest-path spikes/s08-api-model/Cargo.toml
- run: cbindgen --config spikes/s08-api-model/cbindgen.toml --crate s08-api-model spikes/s08-api-model -o target/uno_generic.h && diff -u bindings/c/uno_generic.h target/uno_generic.h
- run: cc -std=c11 -Wall -Werror -Ibindings/c -c tests/c/header_smoke.c -o /dev/null
```

### WR-02: wasm-dotnet path filter misses the crate and SDK pin the spike depends on

**File:** `.github/workflows/wasm-dotnet.yml:9-11`
**Issue:** The workflow only triggers on `spikes/s02-dotnet-wasm/**` and its own file. The spike links `uno-skia-sys` through a path dependency (`spikes/s02-dotnet-wasm/Cargo.toml:16`), and its .NET SDK comes from `global.json`. Two kinds of change never re-run the clean-machine WASM proof:
- Regenerating `crates/uno-skia-sys/src/bindings_static.rs`, which is exactly the file whose link this proves.
- Bumping `global.json`, which changes emsdk and the EH mode.
**Fix:** Add `'crates/uno-skia-sys/**'` and `'global.json'` to `paths`.

### WR-03: No job timeouts, and the CDP driver can hang forever

**File:** `.github/workflows/ci.yml:12,62`, `.github/workflows/wasm-dotnet.yml:18`, `spikes/s02-dotnet-wasm/serve.mjs:112-117`
**Issue:** None of the three jobs sets `timeout-minutes`. In `serve.mjs`, `send()` returns a promise that only resolves when a matching CDP reply arrives. If Chrome crashes or stalls after the WebSocket opens, `await send(...)` never settles. `chrome.on('exit')` only rejects the port promise, so the job holds a runner until GitHub's 6-hour default.
**Fix:** Add `timeout-minutes:` to each job (for example 30 for `size`, 45 for `image-diff` and `s02`). In `send`, race the reply against a timer:
```js
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = ++nextId;
  const t = setTimeout(() => { pending.delete(id); reject(new Error(`${method} timed out`)); }, 30000);
  pending.set(id, (m) => { clearTimeout(t); resolve(m); });
  ws.send(JSON.stringify({ id, method, params }));
});
```

### WR-04: `xtask size` measures `<root>/target` even when Cargo builds somewhere else

**File:** `tools/xtask/src/main.rs:79`
**Issue:** The artefact path is hard-coded as `root/target/<triple>/dist/hello[.exe]`. If `CARGO_TARGET_DIR` or `build.target-dir` is set, `cargo build` writes to that directory. `xtask` then either fails (exit 3) or, worse, stats a stale binary left in `./target` by an earlier build and reports a pass for a binary it did not build.
**Fix:** Ask Cargo where the artefact is. Run `cargo build ... --message-format=json-render-diagnostics` and take `executable` from the `compiler-artifact` message for `hello`. As a minimal alternative, honour `std::env::var_os("CARGO_TARGET_DIR")` before falling back to `root.join("target")`.

### WR-05: image-diff accepts sidecar exclusions that hide the whole image

**File:** `tools/xtask/src/image_diff.rs:202, 369-391`
**Issue:** `compare` returns `pass = compared == 0 || ...`. A sidecar whose `exclude` rect covers the full image (for example `[0,0,99999,99999]`) therefore yields `RESULT=PASS` with 0 pixels compared. Rect parsing also silently drops non-number entries (`filter_map`), so `["a",0,0,10,10]` is accepted as four numbers. Negative and NaN values saturate to 0 through `as u32`, and `left >= right` is not rejected. Every other path in this tool refuses to pass silently ("no goldens ... refusing to pass"), but this one does not.
**Fix:** Validate each rect: exactly four finite, non-negative integers, `left < right`, `top < bottom`, and inside the image. Fail when `compared == 0`, or when excluded pixels exceed a small fraction of the image:
```rust
let pass = compared > 0 && (differing as f64 / compared as f64) <= policy.max_diff_fraction;
```

### WR-06: `uno_skia_sys::load` is a safe function that runs arbitrary library initialisers

**File:** `crates/uno-skia-sys/src/lib.rs:32-36`
**Issue:** `load(path)` is safe, but loading a library runs its `DllMain` or static constructors. The path is caller-controlled, so it can point at any library. The SAFETY comment ("libSkiaSharp has no unsound initialisers") argues about one specific binary, but nothing checks that `path` is that binary. Safe code can therefore cause arbitrary native code execution and UB. This crate is permanent and is the only seam where `unsafe` is meant to live.
**Fix:** Make it `pub unsafe fn load(...)` with a `# Safety` section stating that `path` must name a genuine libSkiaSharp of the pinned version, and move the SAFETY argument to the call sites.

### WR-07: skia-bindgen stamps a hard-coded commit regardless of the headers it was given

**File:** `tools/skia-bindgen/src/main.rs:11, 46-49`
**Issue:** `COMMIT` is a constant, and every regeneration writes "`@ b2cfee47...`" into the generated bindings header, whatever `<root>` actually contains. Regenerating from a different mono/skia checkout produces bindings that claim the old provenance. That defeats the "review the diff per milestone bump" process in CLAUDE.md.
**Fix:** Take the commit as a required argument, or read it with `git -C <root> rev-parse HEAD`. Fail if it differs from the pin recorded in `HEADERS.md` unless an explicit `--bump` flag is passed.

### WR-08: ID permanence relies on hand-edits never deleting a tombstoned lock entry

**File:** `tools/api-gen/src/lib.rs:251-283, 285-292`
**Issue:** `check_lock` compares the lock only against the previous model's live types and members. A tombstoned name is by definition not in the previous model. If someone deletes a tombstoned entry from `ids.lock` (both the `types`/`members` key and the `tombstones` entry) and that entry held the highest ID, `assign` (`max + 1`) hands the same ID to the next new name. That silently reuses an ID, which the module doc forbids ("keep their ID forever"). Nothing checks that every tombstone still has an ID in a map either.
**Fix:** Record the high-water marks in the lock (`next_type_id`, `next_member_id`) and assign from them, never from `max(values)`. In `check_lock`, require every `tombstones` name to exist in `types` or `members`, and require the high-water mark to be above every assigned ID.

### WR-09: baseline/run.ps1 aggregates runs from different SHAs or publishes into one result

**File:** `baseline/run.ps1:120-128, 163-175, 218-222, 296-336`
**Issue:** Existing runs for a cell (`$cell = "$App-$Config"`) are always reloaded from `results.json`. That still happens when `-Sha` checks out a different commit or `-Force` republishes. New runs are appended to the old list. `app_sha`, `publish_bytes` and the medians (`first_frame_median_ms_runs_2_to_n` and the others) are then written as if all runs came from the current build. With `-Force` and `-Runs` not above the existing count, no new run happens at all. The size fields describe the new publish, but the timings describe the old one.
**Fix:** Store `app_sha`/`dotnet_sdk` with each run, and discard existing runs when they differ from the current build or when a republish happened:
```powershell
if ($Force -or $needSize -or $needTraced -or ($results.Contains($cell) -and $results[$cell]['app_sha'] -ne $appSha)) { $runList.Clear() }
```

### WR-10: `run.ps1 -Backend skia-safe` cannot work

**File:** `spikes/s01-skia-capi/run.ps1:6,41`, `spikes/s01-skia-capi/src/main.rs:40-42`
**Issue:** The script advertises `-Backend skia-safe` and passes `--features skia-safe`. `spikes/s01-skia-capi/Cargo.toml` defines no `skia-safe` feature, so `cargo run` fails. Even if the feature existed, `main.rs` returns "unsupported backend" for anything but `capi`. The fallback path named in the Phase 1 decision has no working entry point here.
**Fix:** Remove the `skia-safe` option from `ValidateSet` and the `$features` plumbing, or implement the backend and feature.

### WR-11: The skia audit claims an upper bound but resolves virtual calls only against the root receiver

**File:** `tools/oracles/skia-audit/audit.cs:11-12, 526-531`
**Issue:** For a `callvirt` inside the walk, the override is looked up with `FindOverride(root.TypeName, ...)`, which uses the type of the Uno call site's receiver. It does not use the declaring type of the inner call, or the types that actually derive from it. Some calls are missed entirely:
- A virtual or abstract call on another object (for example a stream or shader held by the receiver) whose override lives on an unrelated type.
- Interface calls (`MethodDefinition` with RVA 0 is skipped at line 514).

The C functions those calls reach never enter `Natives`. `coverage.csv` then under-reports what Uno reaches, while the header says the walk is "an upper bound". SPIKE-01's "is the C API sufficient" gate reads this file.
**Fix:** For virtual or abstract targets, push every override of that method across all loaded `SkiaSharp*` types, matching by name, parameter count and a base-type chain that includes the declaring type. Alternatively, correct the header to say the walk is a lower bound and flag rows with unresolved virtual targets for review.

### WR-12: s07 has a process-global release queue over thread-local object tables

**File:** `spikes/s07-lifetime/src/lib.rs:44-50, 227-248`
**Issue:** `OBJECTS` is `thread_local!`, but `RELEASE_QUEUE` is a process-wide `Mutex`. Handles are `KeyData::as_ffi()`, and two `SlotMap`s on different threads issue identical keys (the first object on every thread gets the same idx/version). Consider an app with two UI threads, as WinUI 3 multi-window allows. A finalizer posts a release for an object of thread A, and thread B pumps first. `uno_pump` on B then releases B's unrelated live object with the same handle and calls its `release_fn`. This is exactly the silent use-after-free the generational handle was meant to turn into `STALE_HANDLE`. The spike's gate conclusion ("a finalizer can safely post releases") inherits this gap.
**Fix:** Make the queue per UI thread (register a queue per thread and have `uno_post_release` take the target dispatcher or thread ID), or encode a thread or table ID in the handle and have `release` reject foreign-table handles. Record the limitation in the spike report if the design is deferred.

### WR-13: The EH-instruction scanners can still report a false zero

**File:** `spikes/s03-rust-wasm/run.ps1:61-74,104`, `spikes/s02-dotnet-wasm/run.ps1:120-125`
**Issue:**
- **s03:** the regex counts `try_table|catch_all|throw_ref|rethrow|delegate|try` but not `catch` or `throw`. Legacy `catch` and exnref `throw` are never counted. Objects that `llvm-objdump` fails on are listed in `EH_SCAN_FAILED` but do not fail the gate. `$ok` only requires `$scanned -gt 0`, so if every `.rlib` failed and only the crate object scanned, `RUST_EH_COUNT=0` passes.
- **s02:** `$native` is never null-checked, and `$fin.Calls` has no control check like the one `$rust.Calls` has (line 118). A renamed or missing `dotnet.native*.wasm` yields all-zero `FINAL_EH` that looks like a real measurement.
**Fix:** In s03, add `catch` and `throw` to the alternation and require `$failed.Count -eq 0` in `$ok`. In s02, `if (-not $native) { Fail 'NO dotnet.native wasm' }` and `if ($fin.Calls -eq 0) { Fail 'EH SCANNER CONTROL FAILED on final wasm' }`.

### WR-14: The uno-host contract is not actually C-ABI shaped, and posted work cannot request a frame

**File:** `crates/uno-host/src/lib.rs:6-8, 30, 34-35, 41-50`
**Issue:** The module doc says callbacks keep "the same shape [that] crosses the C ABI unchanged". `TimerFn` is `extern "C" fn(*mut c_void, &mut TimerCtx)`, though. `TimerCtx` is not `#[repr(C)]`, has a private field, and exposes `request_frame` only as a Rust method, so a C or C# timer callback cannot request a frame. `PumpResult.needs_frame` is documented as "A timer *or posted item* asked for a frame". `WorkFn` gets only `ctx`, so posted items have no way to set it, and `HostCallbacks.request_frame` is never called by `pump`. Milestone two hosts this crate through the C ABI, so this contract mismatch matters.
**Fix:** Make `TimerCtx` `#[repr(C)]` with a public `needs_frame: bool` (or pass `*mut TimerCtx` plus an exported `uno_timer_request_frame`). Give `WorkFn` the same context. Alternatively, correct the docs to say posted items must call `Dispatcher::request_frame` through the host.

### WR-15: The NuGet signature check pins no signer, and cached extracted binaries are never re-verified

**File:** `spikes/s01-skia-capi/run.ps1:20-36`, `spikes/s03-rust-wasm/run.ps1:19-29`, `tools/oracles/skia-audit/audit.cs:185-209`
**Issue:**
- **No pinned signer.** `dotnet nuget verify --all` accepts any valid signature. nuget.org repository-signs every package, so this only proves "came from nuget.org", which HTTPS already gives. It does not prove an author signature from Microsoft/.NET Foundation.
- **Cached binaries are never re-checked.** The check runs on the `.nupkg`, but the extracted `libSkiaSharp.dll`/`.so`/`.a` in `.cache/` is reused when present (`if (-not (Test-Path $dll))`, `if (File.Exists(dest)) return;`) and never re-checked. s03 does not verify at all once `$skiaA` exists. A tampered or stale file in the cache gets loaded into the process (s01 executes it).
**Fix:** Pin the author certificate with `dotnet nuget verify --all --certificate-fingerprint <sha256>`. Re-extract (or compare a recorded SHA-256) every run instead of trusting an existing extracted file.

## Info

### IN-01: The `max_bytes` doc overstates validation, and `allow_growth_bytes` is never read

**File:** `tools/xtask/src/main.rs:112-113`, `size-budget.toml:8,13`
**Issue:** The doc says "anything else in that table is an error", but other keys are silently ignored. `allow_growth_bytes` is never read by `xtask`; it is documentation only.
**Fix:** Correct the comment. Either have `xtask` check `max_bytes` against a recorded measurement plus `allow_growth_bytes`, or turn the key into a comment.

### IN-02: Negative status macros in `uno_generic.h` are not parenthesised

**File:** `bindings/c/uno_generic.h:9-15`
**Issue:** `#define UNO_ERR_UNKNOWN_TYPE -1` expands `x-UNO_ERR_UNKNOWN_TYPE` to `x--1` (a decrement, which is a compile error). This is a classic macro hazard in a public header.
**Fix:** Emit the constants as an enum, or post-process them to `(-1)`. cbindgen has no paren option, so use `[enum]` with `#[repr(i32)] enum UnoStatus`.

### IN-03: api-gen does not detect collisions in generated constant names

**File:** `tools/api-gen/src/lib.rs:185-192, 223-236, 398, 445`
**Issue:** Member uniqueness is checked case-sensitively on qualified names, but the C and Rust constants are uppercased, and `_` is allowed in identifiers. Two cases produce the same macro:
- `Text`/`TEXT` on one type.
- Type `Foo_Bar` member `Baz` against type `Foo` member `Bar_Baz`.

In both cases the C header gets a redefinition, or a silent wrong value in Rust.
**Fix:** In `validate`, collect the generated constant names (`{PREFIX}_{TN}_{MEMBER}`) into a set and reject duplicates.

### IN-04: `add_timer` and the reschedule overflow on huge intervals

**File:** `crates/uno-host/src/lib.rs:118, 142-145`
**Issue:** `self.now_ns + interval_ns` and `t.due_ns += t.interval_ns` panic in debug or wrap in release when `interval_ns` is near `u64::MAX`. When they wrap, the timer becomes due on every pump.
**Fix:** Use `saturating_add`.

### IN-05: The frame hook assumes `NativeDispatcherPriority.High == 0` and spams failures

**File:** `baseline/frame-hook/StartupHook.cs:177, 50-120`
**Issue:** `Enum.ToObject(..., 0)` relies on the enum's numeric layout, not the name `High`. If both subscribe fallbacks fail, `SubscribeFailed` is emitted every 20 ms for 120 s (up to about 6,000 events), which bloats `hook_errors` in `results.json`.
**Fix:** `Enum.Parse(parameters[1].ParameterType, "High")`, and stop retrying after the first failure, or back off.

### IN-06: The s06 rc design allows UB through its safe trait methods

**File:** `spikes/s06-reentrancy/src/rc.rs:237-241, 322-340`
**Issue:** `node(h)` turns any `u64` into `&'static RcNode`. Safe `Store` methods with a stale handle, or with the dangling `parent` left on children by `destroy`, cause use-after-free. `strong` is never incremented, so the "refcount" is cosmetic. The module documents this, but the "zero UB (Miri)" claim in `tests/torture.rs:2` holds only for the scripted path.
**Fix:** Mark the rc `Store` impl's handle-taking methods `unsafe`, or note in the spike report that Miri covered only the happy path.

### IN-07: Tests write evidence into the source tree

**File:** `spikes/s05-text/tests/diff.rs:482`, `spikes/s06-reentrancy/tests/torture.rs:284-306`
**Issue:** `cargo test` rewrites the committed `evidence/diff.md` and `torture.log`. Two s06 tests write the same file concurrently, and plain test runs dirty the working tree.
**Fix:** Write evidence only behind an env var (for example `UNO_WRITE_EVIDENCE=1`), and from a single test.

### IN-08: CI runs only after code reaches `main`

**File:** `.github/workflows/ci.yml:3-6`
**Issue:** There is no `pull_request` trigger, so the size and image-diff gates detect regressions only after they are on `main`.
**Fix:** Add `pull_request: branches: [main]`.

### IN-09: `git ls-remote` failure is not checked

**File:** `baseline/run.ps1:122`
**Issue:** If `ls-remote` fails, `$target` becomes an empty string. The later `git fetch origin ""` fails with a confusing message.
**Fix:** Check `$LASTEXITCODE` and throw "could not resolve upstream HEAD".

### IN-10: Dead return value, and hard-coded residual class in s05

**File:** `spikes/s05-text/src/lib.rs:86-89`, `spikes/s05-text/tests/diff.rs:275, 289`
**Issue:** `make_font` returns an unused `Vec<Feature>`. Every hand-scene line or bidi mismatch is labelled `tailoring` without any classification logic, which contradicts the header's "classified (version / tailoring / bug)".
**Fix:** Drop the tuple. Label hand-scene residuals `unclassified` until real classification exists.

### IN-11: The golden provenance records the Uno SHA but not whether the working tree was dirty

**File:** `tools/oracles/uno-capture/Program.cs:528, 545-551`
**Issue:** `uno_sha` is `git rev-parse HEAD`. A golden captured from a locally modified Uno checkout records a clean-looking SHA.
**Fix:** Append `-dirty` when `git status --porcelain` is non-empty, or refuse to capture.

---

_Reviewed: 2026-12-15T19:33:17Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

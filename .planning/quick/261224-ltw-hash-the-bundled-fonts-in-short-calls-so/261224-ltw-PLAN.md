---
phase: quick-261224-ltw
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/uno-host-wasm/src/assets.rs
autonomous: true
requirements: [APP-06]

estimate:
  tokens: 25000
  raw_tokens: 25000
  tasks: 2
  confidence: low

must_haves:
  truths:
    - "On a cold load of the release package, the median first frame over five loads is under 1.0 s on the development PC (1.9 to 2.0 s before)"
    - "In the release module the work on one block is a separate function with at least two direct call sites"
    - "Every committed font is still hashed before the first layout, with the same digests and the same errors"
    - "No dependency, golden, browser reference, policy, threshold, size budget, exported function or CI timing check changes"
  artifacts:
    - path: "crates/uno-host-wasm/src/assets.rs"
      provides: "the per-block hash function, called from two loops, and known-answer tests around the padding boundary"
  key_links:
    - from: "apps/catalog/src/browser.rs"
      to: "crates/uno-host-wasm/src/assets.rs"
      via: "install_from_fs runs verify, which hashes every font, before the first layout"
---

<objective>
Hash the bundled fonts in many short calls, so the first browser load is not blank for two seconds.

Purpose: the owner saw a white page "for a while" on the first load (test 1 in 10-UAT.md). Most of that time is the font check.
Output: a small change in `sha256`, known-answer tests, and before and after measurements on release packages.

Out of scope: a loading screen, hashing in JavaScript, a different font set, download size, and any change to `tools/wasm/build.ps1` or CI.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@.claude/CLAUDE.md
@.planning/phases/10-webassembly-host/10-UAT.md
@crates/uno-host-wasm/src/assets.rs

## Cause

The browser starts a wasm function in slow baseline code. Optimised code is used only from the next call, so a loop inside one long call stays slow until that call returns.

In the release module nothing but `verify` calls `sha256`, so it is inlined into function 11604. That function is 31,140 bytes with 13,784 instructions and 73 loops. It has no direct caller and no export, which fits the startup path that runs once. All 45 MB are therefore hashed inside one call.

Two earlier assumptions were wrong:

- The compression loop is not unrolled. The round constants are read from a table, and the function is large because it holds other startup code.
- The diagnostic package is quick because its hash function has three direct call sites and stays separate. It is called once per font, and the small first fonts are enough to get the optimised code.

## Prototype

A small wasm module with the same hash and the same eight sizes, in Chrome with a new profile per run, five runs each. It was optimised with the pinned pack's `wasm-opt` and the arguments em++ passes at `-O3`.

| Form | Calls left after `wasm-opt` | Time |
|---|---|---|
| Block function, `#[inline(never)]`, called from one loop | 0 (inlined) | 1381-1422 ms |
| Same function, called from two loops | 2 | 152-190 ms |

Both gave the same result. `#[inline(never)]` alone does not help: it binds LLVM, and `wasm-opt` inlines a function that has one call site. The second call site is what keeps the function separate. This was not tried in the full package; Task 2 does that.

## Test vectors

Input of length n where byte i is `i % 251`. Digests come from Python's `hashlib`.

| n | SHA-256 |
|---|---|
| 0 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| 55 | 463eb28e72f82e0a96c0a4cc53690c571281131f672aa229e0d45ae59b598b59 |
| 56 | da2ae4d6b36748f2a318f23e7ab1dfdf45acdc9d049bd80e59de82a60895f562 |
| 63 | 29af2686fd53374a36b0846694cc342177e428d1647515f078784d69cdb9e488 |
| 64 | fdeab9acf3710362bd2658cdc9a29e8f9c757fcf9811603a8c447cd1d9151108 |
| 65 | 4bfd2c8b6f1eec7a2afeb48b934ee4b2694182027e6d0fc075074f2fabb31781 |
| 119 | da18797ed7c3a777f0847f429724a2d8cd5138e6ed2895c3fa1a6d39d18f7ec6 |
| 120 | f52b23db1fbb6ded89ef42a23ce0c8922c45f25c50b568a93bf1c075420bbb7c |
| 1000 | 4e4c294b331f7a2099a379bec34b9f9fc03dc46ab465d998f4d683da53487e6d |

"abc", the empty input and a 56-byte input are already tested in `apps/catalog/tests/browser_metrics.rs`. That file also hashes all eight real fonts and checks the errors for a missing, corrupt and empty font. It does not need to change.

## Environment

Run from the checkout root in Git Bash:

- `export PATH="$HOME/.cargo/bin:$PATH"`
- `export UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`
- Keep build output on X:.
- A new worktree needs the WebAssembly Skia package in its own `.cache/nuget`. Copy both `skia-wasm-4.159.0` and `skiasharp.nativeassets.webassembly.4.159.0.nupkg` from `X:/src/uno-rust/.cache/nuget`. The build reads the second for its signature check and the notices, and downloads it if it is absent.

"Before" is `X:/src/uno-rust/target/wasm-owner-check`, built from 4019e2b9. `main` at 7d7a80f3 has the same `crates`, `apps`, `tools`, `tests` and Cargo files. The orchestrator serves it on port 8123; leave that server running.

The probe and helpers are in `C:/Users/SteveBilogan/AppData/Local/Temp/claude/631830fcb65265d0/7ba7074c-220e-4829-9e0b-4d032ba49499/scratchpad/serve`: `boot-cold.mjs`, `serve.mjs` (`node serve.mjs <package dir> <port>`) and `hashfn.py`. Copy what you need to your own scratch folder. Commit none of it.

`python -I hashfn.py <catalog.wasm>` finds the function that does the hash rounds and prints its number, size and direct call sites. It takes about 7 seconds. It was tested on these modules:

| Module | Result |
|---|---|
| "Before" release package | function 11604, 31,140 bytes, no direct call |
| Diagnostic package | function 4344, 1,627 bytes, 3 calls |
| Prototype, two loops | 942 bytes, 2 calls from one function |
| Prototype, one loop | 1,391 bytes, no call: inlined |

Do not use `findconst.py` from the same folder on the new module. It searches for the initial hash constants in a form the new code no longer has, and prints nothing.
</context>

<tasks>

<task type="tracer">
  <name>Task 1: Hash each block in its own function, called from two loops</name>
  <files>crates/uno-host-wasm/src/assets.rs</files>
  <read_first>crates/uno-host-wasm/src/assets.rs (`sha256`, `verify`, the tests module)</read_first>
  <action>
Add one test to the tests module of assets.rs that checks every row of the vector table. Run it before changing `sha256`. It must pass before and after, because the digests do not change. No test can fail first here, so this is not a test-first task.

Then move the body of the block loop, unchanged, into a private function that takes the eight-word state and one 64-byte block, and mark it `#[inline(never)]`. In `sha256`, call it from two separate loops: one over the whole blocks, one over the padding blocks. Do not chain the two iterators into one loop.

Put a short comment on the new function. It must say that the browser switches to optimised code only on a new call, that the two call sites stop `wasm-opt` from inlining the function, and that merging the loops brings back a first load of about two seconds.

Leave the signature of `sha256`, `verify`, the error strings and the font table alone. `tools/wasm/build.ps1` reads the font table with a regular expression.

Commit this file before Task 2, with the scope `fix(quick-261224-ltw)`. The packages and the Desktop metrics record the commit they were made from.
  </action>
  <verify>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; export UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll; cargo test --locked -p uno-host-wasm && cargo test --locked -p catalog --test browser_metrics && cargo clippy --locked -p uno-host-wasm --all-targets -- -D warnings</automated>
  </verify>
  <done>The new test passed before and after the change, the real fonts verify, clippy is clean, and only assets.rs is in the commit.</done>
</task>

<task type="auto">
  <name>Task 2: Prove it in the release package</name>
  <files>none (measurement only; nothing is committed)</files>
  <precondition>Task 1 is committed, `git status --short -- crates apps tools tests Cargo.toml Cargo.lock` prints nothing, Chrome is installed, and `X:/src/uno-rust/target/wasm-owner-check/manifest.json` names revision 4019e2b9.</precondition>
  <read_first>the copied probe; tools/wasm/build.ps1 lines 700-785</read_first>
  <action>
Build with `pwsh -File tools/wasm/build.ps1 -Mode Release`. Do not create or edit a file in the checkout until the last browser scenario has finished, because the build records the source digest at its end. Ignored folders such as `target` do not count. When it is done, copy `target/wasm/release` to `target/wasm-after-ltw`, so later rebuilds do not replace the measured package.

Run `hashfn.py` on the module in the copy. The fix holds if it finds one small function (about 1 KB in the prototype) with at least two direct call sites. Record its number and size, and the number of the function that calls it. If it finds nothing, that is a fault in the script, not in the fix: take the wasm function with the highest self time from the profile and count the calls to it with `llvm-objdump` (its path is at the top of the script).

Start `serve.mjs` for the copy on a free port, after the copy exists, because it lists the folder when it starts. If port 8123 no longer answers, serve the "before" folder on another free port. Change your copy of the probe in two ways: take the port as an argument, and print the self time of the function numbers you give it even when they are not in the top three.

Measure five cold loads of each package in one session, alternating before and after, with a new browser profile per load. For each load record the first frame time and the hash time. The hash time before is the self time of function 11604. After, it is the block function plus the function that calls it. Record the block function alone as well. Function 11604 and the caller also do other startup work; say so in the SUMMARY.

About 0.4 to 0.5 s to the first frame is expected. If the block function is inlined, or the median first frame after the change is 1.0 s or more, stop and report the numbers and the module scan. Do not try other variants and do not touch other files.

Then run the browser scenarios in the verify block, from the same commit. `browser_metrics` runs first because `input-fonts` compares against the file it writes and requires the same revision. Run the live case in the background; it can take many minutes.
  </action>
  <verify>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; export UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll; cargo test --locked -p catalog --test browser_metrics && node tools/wasm/test.mjs catalog --case live --timeout-ms 3600000 --rebuild && node tools/wasm/test.mjs input-fonts --timeout-ms 300000</automated>
  </verify>
  <done>The SUMMARY has ten loads (five before, five after) with first frame and hash times and medians, the module scan of both packages, and the measured package's revision. Both scenarios exit 0.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| package files to module | font bytes from the server enter `verify` before the first layout |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-ltw-01 | T | `sha256` / `verify` | high | mitigate | Vectors around the padding boundary, the eight real fonts, and the missing, corrupt and empty cases all pass; `verify` is not edited |
| T-ltw-02 | D | block function inlined again by a later change | low | accept | A comment names the two call sites; a timing check in CI would be flaky on shared runners |
| T-ltw-SC | T | package installs | low | accept | No dependency is added |
</threat_model>

<verification>
Run after Task 2, from the checkout root with the same environment:

1. `cargo clippy --locked --workspace --all-targets -- -D warnings`
2. `cargo xtask stub-gate` and `cargo xtask core-purity`
3. Size gates: `cargo xtask size-report --check`, `cargo xtask size`, and `cargo xtask size --features size-canary`, which must exit 1
4. In the background (about 25 minutes): `cargo test --workspace --no-fail-fast > target/test.log 2>&1`, then `cargo xtask port-status --check --test-log target/test.log` with the `--closed-phase` arguments from `.github/workflows/ci.yml:93`
5. `git diff --stat $(git merge-base HEAD main) -- . ':!.planning'` lists only `crates/uno-host-wasm/src/assets.rs`

If a step fails, run it on the base commit before calling it a regression or a known failure.
</verification>

<success_criteria>
- The median first frame over five cold loads is under 1.0 s, with the "before" package measured in the same session.
- The release module keeps the block function separate, with at least two call sites.
- All digests and errors are unchanged, and one source file changed.
</success_criteria>

<output>
Create `.planning/quick/261224-ltw-hash-the-bundled-fonts-in-short-calls-so/261224-ltw-SUMMARY.md` when everything above is done, not earlier: an untracked file in the checkout changes the source digest and forces a rebuild.

With `status: complete` in its frontmatter, the plan gate needs the exact heading `## Self-Check: PASSED`. Do not commit planning documents.
</output>

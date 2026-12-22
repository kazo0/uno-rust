---
phase: quick-261222-fwy
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - tools/xtask/src/capi.rs
  - tests/c/capi_harness.c
  - tests/c/readiness_gate.c
  - apps/hello/src/main.rs
  - apps/hello/src/scene.rs
  - apps/hello/src/live.rs
  - apps/hello/tests/combined.rs
  - apps/hello/Cargo.toml
  - size-budget.toml
  - tools/xtask/src/main.rs
autonomous: true
requirements: [TOOL-05, ABI-01, ABI-02]

must_haves:
  truths:
    - "The C harness and the C readiness gate both exit 0 on Windows, also when a `cc` that cannot link MSVC libraries is first on PATH"
    - "Clippy with warnings denied is clean for the whole workspace on the Windows and the Linux target"
    - "hello's three tests still exist and compile on Linux, and still pass on Windows"
    - "The Windows size budget passes with 5% headroom, and the canary build still fails it with exit 1"
    - "size-budget.toml states the 5% rule once and records the measurement, its breakdown and both owner decisions"
    - "The SUMMARY says what only CI can show, and that the ubuntu `size` job stays red until its budget entry is re-measured"
  artifacts:
    - path: "tools/xtask/src/capi.rs"
      provides: "compiler candidate order per OS, with a unit test"
    - path: "apps/hello/src/live.rs"
      provides: "the code only the live Win32 window uses"
    - path: "size-budget.toml"
      provides: "Windows max_bytes = 7119974"
  key_links:
    - from: "apps/hello/src/main.rs"
      to: "apps/hello/src/live.rs"
      via: "#[cfg(windows)] mod live"
    - from: "apps/hello/tests/combined.rs"
      to: "apps/hello/src/live.rs"
      via: "#[path] module, compiled on every OS"
    - from: "apps/hello/Cargo.toml"
      to: "size-budget.toml"
      via: "the canary table must be larger than the 5% headroom"
---

<objective>
Fix the causes that keep the ci.yml jobs `capi` and `size` red on both runners.

Purpose: both jobs have failed for days, so they no longer catch anything, and the failing first step hides every later one.
Output: a working C harness and readiness gate, a Linux-clean hello, and a size budget that matches the owner's decisions of 2026-12-22.
</objective>

<context>
@size-budget.toml
@tools/xtask/src/capi.rs
@apps/hello/src/main.rs
@apps/hello/src/scene.rs
@apps/hello/tests/combined.rs

Measured while planning at efa65ab5, no need to rediscover:

- `cargo` is not on PATH in Bash. Start with `export PATH="$HOME/.cargo/bin:$PATH"`. Work only in this checkout.
- `capi-harness` exits 1 with one failure, `not_activatable`. `capi-header-check` exits 0.
- `capi-readiness-gate` also exits 1, with one failure: `live_objects_back_to_start`, 10 objects before and 11 after. CI never got that far. It is a stale warm-up and not a leak: the first TextBlock that is laid out creates the shared `DefaultTextForegroundThemeBrush` in the per-thread `SYSTEM_BRUSHES` cache (crates/uno-styling/src/framework_theming.rs, added by 3ccb88a4 after the gate was written). Laying out three TextBlocks in a row adds 1, 0, 0 objects. With a TextBlock in the warm-up frame the gate exits 0.
- With a non-MSVC `cc.exe` first on PATH, the gate exits 3 at HEAD. This reproduces the windows-latest failure.
- The Linux Rust target is installed, and clippy for it works on this machine. At HEAD, `cargo clippy --workspace --all-targets --keep-going` for Linux has 17 errors, all in apps/hello/src/scene.rs, none in any other crate. Tests cannot be linked or run for Linux here.
- The ubuntu job runs `cargo test --workspace`, and `image-diff` runs hello's golden test on ubuntu. `tests/combined.rs` includes scene.rs by path and uses `recolor`, `RECOLOR`, `owners` and `add_animated_gif` headlessly. Putting `cfg(windows)` on those items in scene.rs would break the ubuntu tests. That is why Task 2 moves them to a file that the app compiles on Windows only and the test compiles everywhere.
- A prototype of Task 2 was clean on both targets, passed the three tests and left the dist build at exactly 6780928 bytes. With a 524288-byte canary table the build is 7305216 bytes.
- libSkiaSharp is already fetched into `.cache/nuget`. If it is missing, run `pwsh -NoProfile -File tools/fetch-skia.ps1`.
- A `cargo::unused_dependencies` warning about uno-host-win32 is printed and does not fail clippy. Leave it alone.

Commit scope for every commit of this task: `quick-261222-fwy`. Stage files by name.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: make the C harness and the readiness gate pass on both runners</name>
  <files>tools/xtask/src/capi.rs, tests/c/capi_harness.c, tests/c/readiness_gate.c</files>
  <behavior>
    One unit test in `capi::tests`, running on every OS:
    - Windows, user profile known: `clang`, then `<profile>\LLVM\LLVM\bin\clang.exe`, then `C:\Program Files\LLVM\bin\clang.exe`; `cc` is not in the list
    - Windows, no user profile: the same without the profile entry
    - not Windows: `cc`, then `clang`
  </behavior>
  <action>
Three commits, one per cause.

1. tools/xtask/src/capi.rs. Move the candidate list out of `find_compiler` into a pure function that takes whether the OS is Windows and the optional user profile, and returns the ordered names. Write its test first. On Windows it never offers `cc`: say in a comment that a `cc` there is MinGW gcc, which cannot link the MSVC-target static library. `$CC` still wins, unchanged. Update the module doc sentence about `cc`, and the "no C compiler found" message so it names the candidates that were tried. Commit as `fix(quick-261222-fwy): ...`.

2. tests/c/capi_harness.c. The `not_activatable` case asks for `Microsoft.UI.Xaml.Controls.CalendarView` instead of Slider. Rename the two local variables to match and update the comment above the Button case to say what crates/uno-capi/tests/capi.rs says: 06-09 gave Button a vtable and 08-03 Slider, CalendarView (Tier 3) is still table-only. Commit as `test(quick-261222-fwy): ...`.

3. tests/c/readiness_gate.c. Create the warm-up content with the file's own `load` helper as a ContentControl that contains a TextBlock with some text, instead of an empty ContentControl from `uno_create`. Extend the comment above it: the first text layout also creates the thread's shared default text brush, which lives as long as the thread. Do not relax the equality check, and do not change the teardown or the core. Commit as `test(quick-261222-fwy): ...` with the cause and 3ccb88a4 in the body.
  </action>
  <verify>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; cargo test --locked -p xtask capi:: && test "$(cargo test --locked -q -p xtask capi:: -- --list | grep -c ': test$')" -ge 1 && cargo clippy --locked -p xtask --all-targets -- -D warnings # [HEAD=0 EXPECT>=1 @efa65ab5]</automated>
    <fails_when>Nonzero exit; a test `FAILED`; no `capi::` test listed; or a clippy `error:` line.</fails_when>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; unset CC; cargo xtask capi-header-check && cargo xtask capi-harness && cargo xtask capi-readiness-gate</automated>
    <fails_when>Nonzero exit, a line that starts with `FAIL `, or `DRIFT`. At HEAD the harness exits 1 and so does the gate.</fails_when>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; unset CC; mkdir -p target/fake-cc && cp /c/Windows/System32/where.exe target/fake-cc/cc.exe && PATH="$PWD/target/fake-cc:$PATH" cargo xtask capi-readiness-gate; got=$?; rm -rf target/fake-cc; test "$got" -eq 0</automated>
    <fails_when>Nonzero exit. Exit 3 with `failed to compile or link` means the `cc` on PATH was still chosen, which is what happens at HEAD.</fails_when>
  </verify>
  <done>All three capi commands exit 0, also with an unusable `cc` first on PATH, and the unit test fixes the order for both kinds of OS.</done>
</task>

<task type="auto">
  <name>Task 2: compile hello's live-window code on Windows only</name>
  <files>apps/hello/src/live.rs, apps/hello/src/scene.rs, apps/hello/src/main.rs, apps/hello/tests/combined.rs</files>
  <action>
Create apps/hello/src/live.rs with a one-line module doc: what only the live Win32 window adds to the combined scene. Move into it, unchanged: `RECOLOR`, `add_animated_gif`, the three `POINTER_*` constants, `PointerInspector` with its impl, the three `on_inspector_*` handlers, `add_pointer_inspector`, `on_focus_on_press`, `label`, `focusable` and `add_ime_sample`. It uses the helpers `append`, `border`, `image`, `place`, `set`, `size` and `solid` from `crate::scene`, so those become `pub` there.

scene.rs: remove the `SharedBrush` struct, whose fields nothing reads on Linux. `combined_scene` returns the root, the shared brush and the array with its two owners as a tuple. Replace the `recolor` method with a public function that sets a SolidColorBrush's color, and let `solid` call it, so it is used on every OS and the duplicate `set_value` goes away. Remove the imports that become unused, and fix the module doc's link to `add_animated_gif` and the doc comments that mention the moved items.

main.rs: declare `live` under `#[cfg(windows)]` next to `mod scene`. In the `window` module hold the brush and the owners as two `App` fields, and take the live additions and `RECOLOR` from `live`. Rename the local bool `live` to `interactive` so it does not read like the module.

tests/combined.rs: include live.rs by path the same way as scene.rs, without a `cfg`, so the recolor and GIF tests keep running on ubuntu. Adapt the calls, not the assertions. The `allow(dead_code)` on a module that a test includes by path is the existing pattern and is fine there. Add none in apps/hello/src.

Nothing that hello draws may change. Commit as `fix(quick-261222-fwy): ...`.
  </action>
  <verify>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; rustup target add x86_64-unknown-linux-gnu && cargo clippy --locked --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings && cargo clippy --locked --workspace --all-targets -- -D warnings</automated>
    <fails_when>Nonzero exit or any `error:` line. At HEAD the Linux run stops with 17 errors in apps/hello/src/scene.rs. A nonzero first command means the target could not be installed, so Linux is unproven.</fails_when>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; cargo test --locked -p hello && python -c "import re; r=lambda p: open('apps/hello/'+p,encoding='utf-8').read(); m,s,l,c=[r(p) for p in ('src/main.rs','src/scene.rs','src/live.rs','tests/combined.rs')]; assert re.search(r'#\[cfg\(windows\)\]\s+mod live;',m); assert 'allow(' not in s+l; assert 'dead_code' not in m; assert '../src/live.rs' in c and 'cfg(' not in c; assert c.count('#[test]')==3; print('ok')"</automated>
    <fails_when>Nonzero exit; a test `FAILED`; or an `AssertionError` or missing file instead of `ok`: live.rs is absent or not Windows-only in the app, a lint exemption was added in the app, or a test was dropped or limited to one OS. At HEAD it fails because live.rs does not exist.</fails_when>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; cargo run --locked -q -p hello -- --frames 3 --committed-fonts --capture target/w32-combined-100.png && cargo xtask image-diff target/w32-combined-100.png tests/golden/combined-basic-100.png && cargo run --locked -q -p hello -- --frames 4 --recolor-at 2 --committed-fonts --capture-before target/w32-before.png --capture target/w32-after.png</automated>
    <fails_when>Nonzero exit, a line that starts with `hello: `, or an image-diff mismatch. All three commands exit 0 at HEAD on this machine (1 differing pixel, within tolerance).</fails_when>
  </verify>
  <done>The Linux and Windows workspace lints are clean, all three hello tests run on every OS, and the Windows window still draws the golden scene and passes its recolor check.</done>
</task>

<task type="auto">
  <name>Task 3: set the Windows budget to the owner's 5% rule and keep the canary effective</name>
  <files>size-budget.toml, apps/hello/Cargo.toml, apps/hello/src/main.rs, tools/xtask/src/main.rs</files>
  <!-- planner-discipline-allow: allow_growth_bytes -->
  <action>
Two commits.

1. Delete `allow_growth_bytes` from both tables in size-budget.toml. No code reads it, and its value contradicts both the old practice and the new rule, so keeping it would keep a false statement. In the parser test string in tools/xtask/src/main.rs replace the key with a neutral one such as `other_key`: the test only needs some key that is not `max_bytes`. Commit as `chore(quick-261222-fwy): ...` with that reason in the body.

2. The budget and the canary go in one commit, because the new headroom alone would let the old canary pass.
- First run `cargo xtask size` and take the `actual` value. Expected: 6780928. If it differs, the limit stays 7119974, because that number is the owner's. Record the number you measured next to it and report the difference.
- size-budget.toml header: add the rule once. `max_bytes` is the measured size plus 5%, rounded down (owner decision 2026-12-22). Entries before that date used the exact measured size. The two existing header rules stay.
- Windows entry, after the existing history and in its style, without changing old lines: the measurement of 6780928 bytes on 2026-12-22 with rustc 1.100.1, the local and the windows-latest build being identical; the history (Phase 6 d3dd441c 4289536, Phase 7 c99792c8 4428288, Phase 8 1d0a3e73 6780928, main 68b5e1a3 6780928); the breakdown of the +2490880 over the old limit: 2012672 is ICU4X's Chinese/Japanese word dictionary, linked by `WordSegmenter::new_dictionary` in crates/uno-text/src/unicode_text_icu.rs and reachable from hello since Phase 8 text selection (a build with `new_for_non_complex_scripts` is 4768256), and 478208 is Phase 7 to 9 growth in crates that were already linked, the largest part being uno-element text with +241293; the reason, with both owner decisions: keep the dictionary, because it makes CJK word selection match Uno, and use 5% headroom from now on. Then `max_bytes = 7119974`.
- Linux entry: keep `max_bytes = 347448` and do not guess a number. Update its comment: the value dates from before hello drew anything, so the ubuntu `size` job is expected to report OVER BUDGET until this entry is set from that job's first `actual=` value with the 5% rule.
- Canary: 524288 bytes in both places in apps/hello/src/main.rs, the comment there says 512 Ki iterations, and the feature comment in apps/hello/Cargo.toml says 512 KiB and that the table must stay larger than the budget's 5% headroom. `long_running_const_eval` is already allowed; the compiler still prints one warning about slow constant evaluation, which is harmless. ci.yml needs no change.

Commit as `build(quick-261222-fwy): ...`. As the file's header requires, the body gives the reason for the raise: old and new limit, the measurement, the breakdown and the two owner decisions.
  </action>
  <verify>
    <automated>python -c "import tomllib; d=tomllib.load(open('size-budget.toml','rb'))['targets']; assert d=={'x86_64-pc-windows-msvc':{'max_bytes':7119974},'x86_64-unknown-linux-gnu':{'max_bytes':347448}}, d; assert 6780928*105//100==7119974; t=open('size-budget.toml',encoding='utf-8').read(); assert all(s in t for s in ['6780928','2012672','478208','241293','4768256','new_dictionary','2026-12-22']); assert '5%' in t.split('[targets.')[0]; print('ok')" && ! git grep -q allow_growth_bytes -- size-budget.toml tools</automated>
    <fails_when>An `AssertionError`, no `ok` line, or a nonzero exit, which after `ok` means the unused key is still in the budget or in xtask.</fails_when>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; cargo test --locked -p xtask reads_only_the_named_table && cargo xtask size && { cargo xtask size --features size-canary; test $? -eq 1; }</automated>
    <fails_when>Nonzero exit; `OVER BUDGET` from the first build; or no `OVER BUDGET` from the canary build. Expected: actual=6780928 delta=-339046, then actual=7305216 delta=+185242. At HEAD the first build is over by 2490880.</fails_when>
  </verify>
  <done>The normal Windows build passes with 5% headroom, the canary build fails with exit 1, and the file and the commit body explain the raise.</done>
</task>

</tasks>

<verification>
Run once more on the final tree, then write the SUMMARY:

- `cargo test --locked -p xtask` and `cargo test --locked -p uno-capi` pass, and `cargo xtask stub-gate` exits 0.
- `git diff --name-only efa65ab5 -- .github tests/golden crates` prints nothing.
- Commit this PLAN.md and the SUMMARY together as `docs(quick-261222-fwy): ...`. Then `cargo xtask plan-gate --base origin/main --head HEAD` exits 0. Before that commit it exits 1, because the gate looks for the plan in the head tree.

What this machine cannot show. The SUMMARY must list it and must not call the jobs green:

- windows-latest `capi`: that clang from the runner's LLVM links the static library. The fake `cc` run proves only that `cc` is no longer chosen.
- ubuntu-latest `capi`: that the readiness gate passes there. It has never run on ubuntu since the harness broke.
- ubuntu-latest `size`: every step after clippy has not run since Phase 3, tests and port status included. More failures there are likely enough to plan for.

Follow-up for the orchestrator, after the owner has approved a push and CI has run:

1. The ubuntu `size` job will be red at `Size budget`, if it gets that far. This is expected. Its log line `size: x86_64-unknown-linux-gnu actual=<n>` is the first measurement.
2. Set the Linux `max_bytes` to `<n> * 105 / 100`, rounded down, with the run id, date and reason in the comment and in the commit body. The owner's 5% decision covers this.
3. Run CI again. Only then do the ubuntu canary and bloat steps run for the first time.
4. A failure in an earlier ubuntu step is a new cause and needs its own plan.
</verification>

<success_criteria>
- All capi commands, both workspace lints, hello's tests and both size runs give the expected exit code locally.
- What hello draws, the goldens, the word dictionary, ci.yml and everything under crates/ are unchanged.
- No new dependency; Cargo.lock unchanged.
- ROADMAP.md and STATE.md untouched; nothing pushed.
</success_criteria>

<output>
Create `.planning/quick/261222-fwy-fix-the-capi-and-size-ci-jobs/261222-fwy-SUMMARY.md` with `status: complete` in the frontmatter and a `## Self-Check: PASSED` heading once every local check above holds. Include the CI-only list and the follow-up steps.
</output>

---
phase: 10-webassembly-host
review: 10-REVIEW.md
dispositioned: 2026-12-24
---

# Phase 10 — Code Review Disposition Ledger

One row per finding in `10-REVIEW.md`. Default disposition is `open`; a finding is `fixed` only when a commit on `main` resolves it and a check covers it.

| ID | Severity | Summary | Disposition | Evidence |
|----|----------|---------|-------------|----------|
| CR-01 | critical | Shift+Insert pastes twice, and the first paste is the core's stale clipboard | fixed | `7bd5f877`; check `page.shift_insert.pastes_once` |
| WR-01 | warning | Changes that only affect rendering never reach the screen when a timer or posted work makes them | fixed | `7013a4a4`; 7 host tests in `crates/uno-host-wasm/src/lib.rs` |
| WR-02 | warning | Resizing the browser window leaves dropdowns and flyouts open | fixed | `02477b00`; test `a_new_size_closes_only_light_dismiss_popups` |
| WR-03 | warning | The keyboard does nothing until the user clicks or taps the app | fixed | `078a53de`; checks `page.focus.at_start`, `page.focus.tab_without_a_click` |
| WR-04 | warning | Right-click opens the browser's context menu on top of the app's flyout | fixed | `8c9dc817`; check `page.context_menu.prevented` |
| WR-05 | warning | Editing keys from on-screen keyboards are dropped | fixed | `40eb865d`; checks `page.no_code.*`, `page.input_only.*`. Not tried on a phone; `deleteWordBackward` is not mapped |
| IN-01 | info | Unclosed parenthesis in the DPR media query | fixed | `971d387a`; check `page.dpr_query.well_formed` |
| IN-02 | info | A failed startup leaves a blank page that keeps running | fixed | `cc0c4311`; three `fonts.control.*` checks |
| IN-03 | info | Committed IME text stays in the hidden textarea | fixed | `3b7465c9`; check `page.ime.textarea_cleared` |
| WR-T1 | warning | The package's source digest is taken after compilation, so an edit during the build is recorded as built | fixed | `e05873ab`; an edit during a build fails with `SOURCE_CHANGED_DURING_BUILD` |
| WR-T2 | warning | "Re-run failed jobs" cannot recover the WebAssembly job chain | fixed | `f32a5be1`; CI run 51701875087 fetched every artifact by the producer job's output name. An actual "Re-run failed jobs" has not been tried |
| WR-T3 | warning | The exception-handling scan ignores disassembler failures | fixed | `b0b276f5`; negative control in every final link (`OBJDUMP_FAILED`) |
| WR-T4 | warning | The first cold run of every measured series includes the test server's own gzip time | fixed | `cc88a645`, `467f15bd`; check `samples.server_compressed_before_listening` |
| WR-T5 | warning | The measurement report can present leftover samples as current | fixed | `f83585d4`; three `completeness` controls |
| WR-T6 | warning | Every browser scenario can leave its Chrome profile behind on Windows | fixed | `02cbbb71`, `e7b85121`; checks `control.profile_removed`, `control.locked_folder_removed` |
| WR-T7 | warning | Outer timeouts kill only the direct child and leave the rest running | fixed | `f67be340`, `e7b85121`; check `control.timeout_kills_tree` |
| WR-T8 | warning | The hide-and-return check passes on Firefox and WebKit without the page ever being hidden | fixed | `6aa700a9`; CI run 51701875087 reports hide and return as NOT COVERED on Firefox and WebKit |
| WR-T9 | warning | Five copies of the package-freshness logic have drifted apart | fixed | `c072ce3c`; a missing `--package` folder fails (`PACKAGE_MANIFEST_MISSING`, `PACKAGE_UNUSED`) |
| WR-T10 | warning | A failing `git diff` makes a modified tree look clean | fixed | `747732c2`; control in `link --case package` |
| WR-T11 | warning | Three CI jobs have no timeout and now run on pull requests | fixed | `78ac781e`; limits of 150, 15 and 20 minutes, and CI run 51701875087 finished inside them |
| IN-T1 | info | Playwright's browser binaries are downloaded without a digest check | accepted | Accepted exception, recorded in `TOOLCHAIN.md` (`e42bd9f7`): fixed revision, TLS, read-only token, no secrets |
| IN-T2 | info | Several assertions cannot fail | fixed | `c3a3240f`; the surface stall control fails with the fix undone |
| IN-T3 | info | `--timeout-ms` is not the limit it says it is | fixed | `c072ce3c`; `provenance --timeout-ms 100` fails with `TIMEOUT` |
| IN-T4 | info | The Desktop metrics export is tied to the commit only | fixed | `904faab5`; check `fonts.desktop_same_source` |
| IN-T5 | info | A publish timeout discards its log, and other failures are mislabelled | fixed | `c093d8d1`; a 6 s publish limit reports `stage: publish` and keeps the log |
| IN-T6 | info | A crash in the engine-matrix check can hide the real failures | fixed | `c3a3240f`; `catalog --case ci` passed in CI run 51701875087 |
| IN-T7 | info | The package can be built with no images | fixed | `554f0f71`; a broken image pattern fails with `PACKAGE_IMAGES` |
| IN-T8 | info | The web scripts are still treated as optional | fixed | `554f0f71`; a missing script fails with `PACKAGE_SCRIPT_MISSING` |

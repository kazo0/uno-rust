---
phase: "12"
slug: "drawing-faults-start-faults-and-mac-ci"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-30"
---

# Phase 12 — Security

> Threat register, accepted risks and audit trail for the drawing faults, start faults and Mac CI.

The gsd-security-auditor wrote this register on 2026-12-30. It holds 27 threats: 22 closed, 3 accepted by their plans and 2 open. The open ones are T-12-21 (medium: the owner's checks are not done) and T-12-26 (low, added by the audit, older than the phase). None is open at the blocking severity (high). The owner has not decided on the open or the accepted ones.

## Scope and method

- The register covers all ten plans: T-12-01 to T-12-25, and T-12-SC, which repeats in every plan. The audit added T-12-26.
- The code is `c343eec9`; outside `.planning` it is identical to `bc44b1a0`. The base of the phase is `11b610e7`.
- **Checked by reading.** The audit ran no test and no cargo command, because another agent worked in the checkout. A claim in a summary or in 12-REVIEW-FIX.md was not taken as evidence.
- **CI logs.** The orchestrator saved logs of the run on `bc44b1a0` in `target/12-ci/after` (not in git). The `tests` logs of macOS arm64, arm64 Linux and x64 Linux each add up to 5,940 passed and 0 failed. Rows marked **[CI]** name tests that were looked up there and pass on all three.
- **Windows only.** The window test `surface_loss_win32` and the tests of `uno-host-win32` were read. The audit has no log of them.
- **One check of its own.** The audit downloaded the macOS package from nuget.org: the SHA-256 equals the pinned one, and `dotnet nuget verify --all` on Windows accepts it (signed by Microsoft and by nuget.org).
- A row is closed when the threat is stopped at the right place; the evidence names any missing clause.
- No summary has a `## Threat Flags` section. New surface without a threat ID is listed below.

**Paths:** `win32` = `crates/uno-host-win32`, `skia` = `crates/uno-gfx-skia`, `el` = `crates/uno-element`, `comp` = `crates/uno-composition`, `capi` = `crates/uno-capi`, `loss` = `apps/catalog/tests/surface_loss_win32.rs`, `ci.yml` = `.github/workflows/ci.yml`. All are relative to `X:/src/uno-rust`.

## Trust Boundaries

| Boundary | Description | Data crossing |
|---|---|---|
| Graphics driver to host | The driver can fail or take the surface away at any time | GL configurations, errors |
| nuget.org to build machine | A downloaded library becomes code in every test and app | Native library |
| File system to process | `UNO_SKIA_LIB` or a fixed path names the library to load | Path |
| Image file to decoder | Size and number of frames come from an untrusted file | Image header, pixels |
| App code to native Skia | Lists and their length cross into C | Colours, positions |
| C host to core | Structures with their size; any two visuals can be put into each other | Structures, handles |
| Files under `target/` to the picture gate | The gate trusts pictures of an earlier step | PNG, time of the file |
| Pull request to CI runner | Code of a stranger runs there | Code |
| Person to record | Later phases rely on the record | Results, decisions |

## Threat Register

Category: T tampering, R repudiation, I information disclosure, D denial of service, E elevation of privilege.

| ID | Plan | Cat. | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|---|
| T-12-01 | 12-01 | D | render thread after a driver fault | medium | mitigate | `win32/src/render_thread.rs` 308: creation, frame and drop of a target run in `catch_unwind`; 256-282 sends one event per job, also without a target. `win32/tests/render_thread.rs` 521-649 (errors and panics in each step). Missing clauses: the `dist` profile aborts on a panic (`Cargo.toml` 79), so there only errors are caught; a driver call that never returns still blocks the UI thread in `detach` (146) | closed |
| T-12-02 | 12-01 | R | software run taken for a GPU run | medium | mitigate | `win32/src/host.rs` 442-448 prints the line for each step. `loss` compares all lines that begin with `GL ` with the expected ones | closed |
| T-12-03 | 12-01 | E | `gl_target` as an injection point | low | accept | `host.rs` 98, 116: a `fn` field. Only `loss` sets it; no variable, argument or file reaches it | closed (accepted) |
| T-12-04 | 12-02 | T | `tools/fetch-skia.ps1` on macOS | high | mitigate | 27-29 stops when a version has no pinned hash; 34-39 compares the SHA-256 on every run, before the package is opened (48), and deletes a wrong package. Hash checked by the audit | closed |
| T-12-05 | 12-02 | D | old or foreign Skia library | medium | mitigate | `skia/src/skia_handles.rs` 297-308 checks version and functions; 300 is the only load in product code. Every `sk_*` and `gr_*` function that the product code calls is in the list. Tests 1435, 1459 **[CI]** | closed |
| T-12-06 | 12-02 | T | hostile library at the loaded path | low | accept | Accepted by 12-02-PLAN. The reason ("who can write that path can replace the app") does not hold for the fixed build path: T-12-26 | closed (accepted) |
| T-12-07 | 12-03 | I | gradient positions | high | mitigate | `skia/src/skia_drawing_factory.rs` 94 and 127 call `check_gradient` (243) before a pointer is made. These are the only two ways to the three Skia functions, and all four callers in `el` and `comp` handle the error. `skia/tests/draw_ops.rs` 218 **[CI]**, 225, 230 | closed |
| T-12-08 | 12-03 | D | `check_image_caps` | high | mitigate | `crates/uno-gfx/src/image_encoder_decoder.rs` 26-40, the product cannot overflow. The only decoder calls it from the header before it allocates (`skia/src/skia_image_decoder.rs` 47, 55, 65, 91), and scaled frames are checked again (`crates/uno-imaging/src/bitmap_image.rs` 868). `skia/tests/images.rs` 181, 195 **[CI]**; `crates/uno-imaging/tests/bitmap_image.rs` 216 **[CI]**. Missing clause: the limit is per image. With `DecodePixelWidth` the original and the scaled frames are in memory together (up to about 1 GB), and several images add up. Phase 12.1 decodes one frame at a time | closed |
| T-12-09 | 12-04 | I | `parse_event` with an older host | medium | mitigate | `capi/src/host_contract.rs` 175-178 (assertion at compile time), 376, 384-387 (comment at the read). The same for the service table: `crates/uno-host/src/services.rs` 51-55, 318. `capi/tests/host_contract.rs` 224 **[CI]** | closed |
| T-12-10 | 12-04 | D | browser host draws without end or sleeps | low | mitigate | One place: `el/src/composition_target.rs` 280. Used by `crates/uno-host-wasm/src/lib.rs` 311, 363 and `input.rs` 352. `el/tests/rendering.rs` 194 **[CI]**, 200-234 (rest, now, later) | closed |
| T-12-11 | 12-05 | R | `image-diff --all` passes on an old picture or the reference | medium | mitigate | `tools/xtask/src/image_diff.rs` 543-556 (canonical paths, age); tests 1411, 1489 **[CI]**. `ci.yml` 379 sets the start time. Missing clauses: without `UNO_ORACLE_STARTED` one line says that the age was not checked; a candidate outside `target/` has no age check and is counted apart (506) | closed |
| T-12-12 | 12-06 | D | surface that fails again and again | medium | mitigate | `host.rs` 271 (steps), 286 (16 ms to 1 s); tests 1317-1371. Missing clause: a presented frame sets the count back (643), so software that fails after each good frame retries every 16 ms and prints a line each time | closed |
| T-12-13 | 12-06 | T | window or context that is gone | medium | mitigate | `win32/src/surfaces.rs` 364, 377 (`abandon`); `host.rs` 460 (`detach` before each change), 1217 (render thread ends before the window is let go). `loss` 163, 247 (`close_order`). Missing clause: nothing ran on a real GL driver yet (points 4 and 5 of the owner's list) | closed |
| T-12-14 | 12-06 | R | check without a GPU counts as a GPU check | medium | mitigate | `loss` 273-275 ends with exit code 1 when the driver gives no GL surface. Missing clause: GL 2.0 or newer drawn in software would pass; the name of the renderer is not shown | closed |
| T-12-15 | 12-07 | D | cycle in the visual tree | high | mitigate | `comp/src/visual_collection.rs` 126-150: refused before anything changes. All four inserts go through it, and no other code adds a child. C: `capi/src/composition_exports.rs` 1198, 1211. `comp/tests/visuals.rs` 571-591 and `capi/tests/composition.rs` 201, 227 (the next frame ends) **[CI]** | closed |
| T-12-16 | 12-07 | D | the guard refuses a visual that the core moves | medium | mitigate | `el/src/composition_target.rs` 553-592 detaches and inserts again; 526 runs `sync_check` in debug builds. `el/tests/panels_composition.rs` 934, 947, 972 **[CI]** | closed |
| T-12-17 | 12-07 | R | refused insert in a dist build leaves no trace | low | accept | Accepted by 12-07-PLAN. `composition_target.rs` 559 stops debug builds | closed (accepted) |
| T-12-18 | 12-08 | E | code of a pull request on a private Mac | high | mitigate | `ci.yml` 40-41, 172-173: GitHub's own runners; no workflow names `self-hosted`. 21-22 `contents: read`, nothing has write access. `pull_request`, not `pull_request_target`. Every action is pinned by SHA, no checkout keeps its token, no secret is used | closed |
| T-12-19 | 12-08 | T | changed Skia package on the macOS runner | high | mitigate | The jobs `tests` and `tests-compiled` run the script of T-12-04 with no condition and no `continue-on-error` (`ci.yml` 107, 212). There is no cache of the package | closed |
| T-12-20 | 12-08 | R | red system taken for green | medium | mitigate | No `continue-on-error` in the two test jobs. The six new conditions only make checks run after a red `Tests` step. The phase adds no ignored test. The informational Linux comparison (`ci.yml` 409) is older | closed |
| T-12-21 | 12-09 | R | check or decision recorded that no person made | medium | mitigate | See open threats | **open (non-blocking)** |
| T-12-22 | 12-09 | I | private data from a CI log in a public note | low | mitigate | 12-MAC-TESTS.md and 12-MAC-FINDINGS.md hold assert messages, result lines, numbers and links to public runs. A search of the notes found no user path | closed |
| T-12-23 | 12-10 | T | red and blue swapped | medium | mitigate | `skia/src/skia_software_target.rs` 30-59: each readout names its order. Test 182 forces both orders and compares fixed bytes; 208 checks the native order **[CI]**. Not checked: that 85 Windows pictures are byte-identical (12-10-SUMMARY) | closed |
| T-12-24 | 12-10 | D | `sk_colortype_get_default_8888` missing | low | mitigate | In the checked list, `skia_handles.rs` 82; so refused at load, see T-12-05 | closed |
| T-12-25 | 12-10 | R | test made weaker to become green | medium | mitigate | `crates/uno-host-headless/tests/text_input.rs` compares the first and last column exactly. `el/tests/shapes.rs`, the goldens and the policies did not change. Not checked: the two trials that must fail (claim of the summary) | closed |
| T-12-SC | all ten | T | package installs | high | mitigate | `Cargo.lock` gets no package and loses `glutin-winit`; the catalog tests now use `windows-sys`, which was there. NuGet: T-12-04 on macOS, signature check elsewhere (`fetch-skia.ps1` 41). Missing clause, older: that check accepts any validly signed package and does not compare its name | closed |
| T-12-26 | added by the audit | E | Skia path fixed at build time | low | mitigate | See new threats | **open (non-blocking)** |

## Open threats by severity

**Critical, high:** none.

**Medium**
- **T-12-21, the owner's checks are not done.** All five results in 12-OWNER-CHECKS.md say `TO FILL`, and there is no 12-09-SUMMARY. So far the record is honest: no file says that the checks were done, and APP-15, APP-16 and TOOL-07 are still pending in REQUIREMENTS.md.
  - The decisions of 2026-12-29 and 2026-12-30 have a date and agree between the notes. The repository cannot prove who made them.
  - **To close:** the owner answers points 1 to 5 with date, device and commit ("not done" is valid), and task 3 of plan 12-09 records it. An answer of an agent does not count.

**Low:** T-12-26, below.

## New threats (added by the audit)

**T-12-26, low: an app on another machine looks for Skia at the path of the build machine** (by reading). Older than the phase.
- `crates/uno-skia-sys/src/lib.rs` 44-63 takes `UNO_SKIA_LIB` or a path under `env!("CARGO_MANIFEST_DIR")`, which the compiler writes into the program. The comment (41) says that apps pass a path of their own, but the Win32 host always uses this function (`win32/src/surfaces.rs` 105, 328; `element_host.rs` 63, 68).
- On a machine without that folder, another user may be able to create it, for example under `C:\`. Their library then runs in the app of the person who starts it. The version check of this phase does not help: the code runs when the library loads.
- **Why low.** Apps run only from the checkout today. For an installed app it would be high.
- **Fix, before the first packaged app:** load the library from the folder of the program, and keep the variable and the build path for development builds only.

## New surface without a threat ID (information, no open threat)

- **`UNO_ORACLE_STARTED`** (`tools/xtask/src/image_diff.rs` 109): only for the picture gate; not a number is an error. Belongs to T-12-11.
- **Window messages:** the phase adds none to the product. The window test finds its own window by a title with its process id, starts itself again and writes one PNG into the temp folder.
- **GL libraries:** `surfaces.rs` 188 asks for WGL, then EGL, as `glutin-winit` did before. glutin looks for `libEGL.dll` only in the default folders, not in the current one.
- **Capture files:** the path comes only from `HostConfig`, so from the command line.
- **Script in 12-OWNER-CHECKS.md:** changes the light or dark setting of the current user ten times and restores it, also after Ctrl+C. It says itself that it was not run as a whole.

## Accepted risks

| Risk ID | Threat | Rationale | Accepted by |
|---|---|---|---|
| R-12-1 | T-12-03 | Only the program itself can set the field | 12-01-PLAN |
| R-12-2 | T-12-06 | Loading a library already runs its code. Does not cover T-12-26 | 12-02-PLAN |
| R-12-3 | T-12-17 | Only a fault of the core can cause it; debug builds and tests stop on it | 12-07-PLAN |

## Before the merge

Nothing blocks by severity. Two points belong to T-12-21:
1. The owner's checks. If the merge does not wait for them, the pull request should say that they are open.
2. `skia/src/skia_gl_target.rs` 102 uses a new function for the GL interface that was never run on a real driver. Plans 12-02 and 12-09 say that this change goes back if point 3 is not ok or not done.

## Security Audit Trail

| Audit date | Threats total | Closed | Accepted | Open | Run by |
|---|---|---|---|---|---|
| 2026-12-30 | 27 | 22 | 3 | 2 (T-12-21 medium, T-12-26 low) | gsd-security-auditor |

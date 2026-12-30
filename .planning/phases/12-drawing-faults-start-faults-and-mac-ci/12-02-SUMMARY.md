---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 02
status: complete
subsystem: skia-loading
tags: [skia, libskiasharp, macos, linux-arm64, nuget, gles]
requires: []
provides:
  - a check of version and functions in SkiaLibrary::load, which every factory, font provider and decoder uses
  - the macOS path in uno_skia_sys::locate_library
  - tools/fetch-skia.ps1 for Windows x64, Linux x64, Linux arm64 and macOS
  - a GL target that assembles its interface for GL and for GLES (not yet proven on a GPU)
affects: [every desktop host, 12-08, 12-09]
actuals:
  tokens: 3664
  tasks: 2
  commits: 3
  plan_head_before: d9234884531d8bf623e88c5d785edf1f420b852f
  plan_head_after: 9d4a3f8710c45427a7fa6e1063fb43e463052c11
tech-stack:
  added: []
  patterns: ["one macro list of the C functions serves the browser forwarding and the desktop check"]
key-files:
  created: []
  modified:
    - crates/uno-gfx-skia/src/skia_handles.rs
    - crates/uno-gfx-skia/src/skia_gl_target.rs
    - crates/uno-skia-sys/src/lib.rs
    - tools/fetch-skia.ps1
key-decisions:
  - The version is judged first. A library of another version is reported by its version only, because its missing functions follow from it.
  - The path is not preceded by a second "libSkiaSharp", because the Display text of GfxError::LibraryLoad already starts with "cannot load libSkiaSharp".
  - Windows on arm64 ends with an error in the fetch script, because the plan names no library for it.
requirements-completed: []
duration: 17 min
completed: 2026-12-29
---

# Phase 12 Plan 02: The Skia library is checked at start Summary

**A libSkiaSharp of a wrong version, one that lacks a function, and a library that is not Skia are now an error with the path when the app starts, and no longer a panic in a frame. The fetch script and the loader know macOS and arm64 Linux.**

APP-15 and TOOL-07 are not complete with this plan: other plans of the phase carry the rest.

## Commits

| Commit | What |
| --- | --- |
| `6ea1faba` | Task 1: the failing test |
| `08823fc4` | Task 1: the check, and the GLES line |
| `9d4a3f87` | Task 2: fetch script and macOS path |

## Task 1: the check when the library loads

The test was red first, on the code of `d9234884`:

```
test skia_handles::tests::foreign_library_is_refused ... FAILED
kernel32.dll was accepted as libSkiaSharp
test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 7 filtered out
```

The test for the wording, `library_check_names_the_fault`, was written with the function that it calls, so it has no red run of its own.

- The list of the browser forwarding is now the macro `skia_functions!`. The browser makes its functions from it, the desktop asks for each name whether the library has it. The three functions that only the desktop calls carry `allow(dead_code)`.
- A search over the crate found no called C function that is missing from the list.
- No name had to be marked as browser only: a scan of the names found all of them in the macOS, Linux x64 and Linux arm64 libraries of 4.159.0, and the check accepts the Windows library.

The `dist` build of `hello` with real libraries (paths shortened here):

| `UNO_SKIA_LIB` | Output | Exit |
| --- | --- | --- |
| SkiaSharp 4.158.1 | `hello: cannot load libSkiaSharp: .../4.158.1/.../libSkiaSharp.dll: version 158.0, expected 159.0` | 1 |
| SkiaSharp 3.119.0 | `... version 119.0, expected 159.0` | 1 |
| `kernel32.dll` | `... kernel32.dll: missing sk_version_get_milestone, sk_version_get_increment, gr_glinterface_assemble_interface, ...` | 1 |
| 4.159.0 | draws 5 frames | 0 |

**Size:** 6,945,792 bytes, budget 7,119,974. The same build with the two files of `d9234884` is 6,931,968 bytes, so the check costs 13,824 bytes. The plan expected about 7 KB; the names are that part, and the rest is probably the code that asks for each function.

**GLES line:** `gr_glinterface_assemble_interface` replaces the function for desktop GL. It is **not proven**. This machine has only OpenGL 1.1 in this session, so `hello --gl` fell back to software. The proof on desktop GL is the owner's GPU check in plan 12-09. If that check does not happen, the line goes back.

## Task 2: macOS and arm64 Linux

| Case | How it was run | Result |
| --- | --- | --- |
| Windows, empty folder | the script in the worktree with `pwsh` | exit 0, the same file as in the main checkout (SHA-256) |
| Windows PowerShell 5, no `$IsMacOS` | the script in the worktree with `powershell.exe` | exit 0, Windows file |
| macOS branch | a copy in a temporary folder, Windows PowerShell 5 with `$IsMacOS = $true` | exit 0, SHA-256 equals the plan, a library for x86_64 and arm64 |
| macOS, changed package | the same, one byte added | exit 1, the package is deleted, nothing is extracted |
| macOS, version 4.158.1 | the same | exit 1, `no pinned SHA-256 for skiasharp.nativeassets.macos 4.158.1` |
| Linux x64 branch | the same with `$IsLinux = $true` | exit 0, signature check passed |

The Linux package has the SHA-256 of the plan and holds the path `runtimes/linux-arm64/native/libSkiaSharp.so`.

Without `UNO_SKIA_LIB`, the tests of both crates pass with the fetched file. With the folder renamed they fail with `libSkiaSharp not found`, so the default path is what they used.

**Not run here:** the script on a real Mac and on arm64 Linux, the macOS branch of `locate_library`, and the foreign-library test with `libc.so.6` and `libSystem.dylib`. The CI jobs of plan 12-08 prove the macOS and arm64 part; the present Linux x64 job runs the test with `libc.so.6`.

## Verify commands

| Command | Result |
| --- | --- |
| `cargo test -p uno-gfx-skia --lib skia_handles` | exit 0, `3 passed; 0 failed` |
| `cargo test -p uno-gfx-skia -p uno-skia-sys --no-fail-fast` | exit 0, 43 passed, 0 failed |
| `cargo check --locked --target wasm32-unknown-emscripten -p uno-gfx-skia` | exit 0, no warning (after each task) |
| `cargo xtask size` | exit 0, `size: x86_64-pc-windows-msvc actual=6945792 max=7119974 delta=-174182` (before Task 2) |
| `pwsh -NoProfile -File tools/fetch-skia.ps1` | exit 0, `libSkiaSharp.dll` under `.cache/nuget` in the worktree |
| `cargo clippy -p uno-skia-sys -p uno-gfx-skia --all-targets -- -D warnings` | exit 0, no warning |
| `cargo xtask skia-gate` | exit 0 |
| `cargo xtask stub-gate`, `cargo xtask core-purity` (not in the plan) | exit 0 |

## Deviations from Plan

**1. Wording of the message.** The plan has `libSkiaSharp <path>: version ...`. The error type already prints `cannot load libSkiaSharp: `, so the message is `<path>: version ...`, as for a file that does not load. The wording is left to the executor in 12-CONTEXT.md.

**2. The version is an `Option`** in the pure function, for a library without the version functions.

No file outside the plan was changed. No golden, reference, tolerance, policy or budget was changed, and no crate was added.

## Open points

- A library that is not Skia gives a long line, because the plan wants the names of all missing functions. The path and the version functions come first.

## Known Stubs

None.

## Self-Check: PASSED

The four changed files and the three commits exist, and `git diff --name-only` from `d9234884` lists only the files of the plan.

# Phase 12: Drawing Faults, Start Faults and Mac CI - Research

**Researched:** 2026-12-29, code at `94337c1d` (branch `ci/required-tests`, quick task 261229-owo merged into it)
**Domain:** fault handling in the Win32 host, the Skia loader, the composition tree and the image caps; CI on macOS and arm64 Linux
**Confidence:** HIGH for the nine faults, MEDIUM for the fallback on a real GPU and for the CI run time, LOW for the cause of the two Mac failures

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### CI
- **D-01:** Build and core tests must pass on every system before a merge. The full picture comparison and the size check run each night.
- **D-02:** Quick task 261229-owo splits the CI job `size` into `tests`, `tests-compiled` and `size` (nightly) for Windows and Linux x64. This
  phase adds macOS and arm64 Linux to it. It does not split the jobs again.
- **D-03:** Branch protection is changed by the orchestrator after a merge, not by a plan.

#### Limits
- **D-04:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one.
- **D-05:** The two tests that fail on the Mac: find the cause and write it down, on arm64 Linux as well as on macOS. What happens with them is the
  owner's decision at the end of the phase. No plan may assume the answer.
- **D-06:** No new crate. A plan that needs one stops and asks.
- **D-07:** WinUI's C++ and Uno's C# are the reference for behaviour. Upstream tests come with the code. Each deviation is written down.

#### Checks by a person
- **D-08:** The owner does check 1 (window and mouse) and check 5 (look of the catalog) on Windows, with date, device and commit written down, before
  host code moves. The plan gives them a short list.

#### Size of the phase
- **D-09:** If planning gives more than ten plans, the Mac and arm64 jobs, the two failing tests and CO-140 become a phase of their own.

### the agent's Discretion
- How a render thread reports and regains a lost surface, the shape of `FrameStatus`, and the wording of error messages.

### Deferred Ideas (OUT OF SCOPE)
- One host driver and one frame scheduler: phase 15. Shared desktop loop: phase 16.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| APP-15 | A window never stays blank: when the GPU surface fails or is lost, it is made again or drawing goes on in software, and a wrong Skia library is reported at start. (CO-68, CO-69, CO-70, CO-72, CO-74) | Items CO-68 to CO-74 below, Patterns 1 to 4. Plans 02, 03, 06 |
| APP-16 | A gradient with too few positions, an animated image that is too large and a visual inside itself can no longer read foreign memory, use up all memory or hang the frame. (CO-77, CO-78, CO-87) | Items CO-77, CO-78, CO-87 below. Plans 04, 07 |
| TOOL-07 | The core tests run in CI on macOS and on arm64 Linux and pass. The cause of the two tests that fail on the Mac is known, and no tolerance was widened without the owner. (CO-140) | "macOS and arm64 Linux CI", "The two Mac tests", item CO-140. Plans 03, 05, 08, 09 |
</phase_requirements>

## How to read the labels

Each claim says how it is known.

- **[read]** I opened the lines in this session. With a path and line range it equals GSD's `[VERIFIED: path:lines]`; the quoted text is verbatim.
- **[run]** I ran it on this Windows machine and saw the result.
- **[CITED: url]** Official documentation.
- **[ASSUMED]** Not checked. Also listed in the Assumptions Log.
- **(proposed)** marks a name that does not exist yet. The planner may change it.

## Summary

All nine items are still true at HEAD. None needs a new crate. Seven are guards or small local changes; CO-68 is the only real design work,
and CO-87 has the widest edit because a public signature changes.

CO-68, CO-69, CO-70 and CO-72 are one cluster: the Win32 host assumes that a surface is made once, always works, and that every frame gives a
picture. Fix them as one change of the contract between host and render thread, not as four patches. The browser host already does what is needed
(`drop_gl`, `context_lost`, `context_restored`), so it is the pattern to copy. Uno has no way to regain a lost context at run time; ours is an
addition, to be written down under D-07.

Two facts change the obvious fixes. First, the `dist` profile, the one we measure for size and mean to ship, has `panic = "abort"`, so `catch_unwind` protects nothing there: every
fault in this phase must become an `Err`, not a caught panic. Second, neither CI nor this machine has a hardware GL driver, so surface loss has
to be injected, and the real GPU path needs one check by the owner.

**Primary recommendation:** Plan nine plans in three waves (ten with the optional input queue) and do not split the phase. Start with the render
thread contract, the frame status and the Skia loader in wave 1, because everything else waits on them.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Choose, lose and regain a surface | Host, UI thread (`uno-host-win32/host.rs`) | Render thread | Only the UI thread may touch the window; the render thread owns the GPU state and only reports |
| Replay and present | Render thread (`render_thread.rs`) | Skia seam (`uno-gfx-skia`) | GPU state lives on one thread |
| "Do I need another frame, and when?" | Core (`uno-element/composition_target.rs`) | Every host | The core already computes it; hosts must not guess |
| Skia version and function check | Skia seam (`uno-gfx-skia/skia_handles.rs`) | Raw bindings (`uno-skia-sys`) | One funnel for all loads; `skia-gate` allows no other user of the bindings |
| Gradient argument check | Skia seam (`skia_drawing_factory.rs`) | none | It is the last place before foreign memory is read |
| Image memory cap | Drawing contract (`uno-gfx`) | Decoder and `uno-imaging` | Both callers already share `check_image_caps` |
| Tree without cycles | Composition (`uno-composition`) | C ABI maps the error | One guard covers the C and the Rust API |
| Skia package per system | `tools/fetch-skia.ps1` | `locate_library` | CI and developers use the same script |

## The nine items

### CO-68: a surface that fails leaves the window blank for good. TRUE

**Where** `crates/uno-host-win32/src/render_thread.rs`, `render_loop` [read]. The target is made once and the thread ends on an error:

```rust
    let mut target = match create_target() {
        Ok(target) => target,
        Err(message) => {
            notify(notify_ctx, RenderEvent::Failed { message });
            return;
        }
    };
```

**What follows** [read, `host.rs:379-421` and `457-465`]:

1. `on_failed` sets `in_flight = false`, prints one line, and asks for no new frame. It ignores `redraw_pending` and `continuous`.
2. The next `redraw` submits a job to a dead thread and sets `in_flight = true`. No answer comes. Every later `redraw` returns early.

**The same root cause covers more than the reported case.** Any failure per frame (`resize`, `replay`, `present`, for example `swap_buffers`
after a driver reset) also reaches `on_failed`, and the GL target is never made again and never replaced. `with_core` (`host.rs:192-200`) drops
its closure when the core is already borrowed; if that happens to `Presented` or `Failed`, `in_flight` also stays set for ever.

**Uno** [read, `Win32WindowWrapper.RenderThread.cs`]: the loop catches the exception, logs `Render thread error` and goes on. The surface is
negotiated once at start. A lost context is not regained.

**Smallest right fix**
- Render thread: stays alive whatever happens. A target is handed over with a command, not at spawn. Pattern 1.
- Host: on a failure, drop the surface, attach the next one (GL once more, then software) and request a frame. Pattern 2.
- `Presented` and `Failed` may not be lost: if the core is borrowed, send the event again through the event loop proxy.
- `max_frames` runs today exit on the first failure (`host.rs:461-464`). Change this to: exit only when the last surface kind (software) failed.
  Otherwise no bounded test can ever see a recovery.

**Test** New injection point needed. See "Injection" under Pattern 2.

### CO-69: no fitting GL configuration ends the app. TRUE

**Where** `crates/uno-host-win32/src/surfaces.rs:182-190` [read]: `.min_by_key(|config| config.num_samples()).expect("a GL config exists")` inside
the picker closure of `DisplayBuilder::build`. The only caller, `Core::start` (`host.rs:308-322`), already falls back to software on `Err`.

**When it happens** [read, glutin 0.32.3 `api/wgl/config.rs`]: only on the path with `wglChoosePixelFormatARB`. It succeeds with zero matches and gives an empty list. The old path with
`ChoosePixelFormat` already returns an error.

**Not a fix: `catch_unwind`.** `Cargo.toml:74-80` [read] has `[profile.dist]` with `panic = "abort"`. The picker type is
`FnOnce(Box<dyn Iterator<Item = Config> + '_>) -> Config` [read, glutin-winit 0.5.0 `src/lib.rs:103-105`], so it cannot return an error either.

**Smallest right fix** Do not use `DisplayBuilder`. On WGL it only does four things [read, same file]: create the window, `Display::new`,
`find_configs`, call the picker. Write these in `surfaces.rs` with glutin directly and return `Err("no GL configuration fits")` on `None`. This
also splits "make the window" from "make GL parts for a window", which CO-68 needs to make GL again on the same window. Today's fallback
creates a second window; with the split, software can use the window that already exists, as long as no pixel format was set on it.

**Uno** [read, `Win32GraphicsContext.cs`]: `ChoosePixelFormat` returns 0, log, `return null`, next kind.

**Test** Put the choice into a function over an iterator (`pick_config`, proposed) and test it with an empty one. `Config` cannot be built by
hand, so make the function generic over the item and pass `num_samples` as a function.

### CO-70: the window goes away before the render thread stops. TRUE

**Where** `host.rs:202-220` [read]: in `struct Core` the field `window` comes before `surface` and `render`, and Rust drops fields in order. At the
end of `run_with_input` (`host.rs:982-1003`) `core` is dropped as a whole. With GL nothing else holds the window, so it is destroyed while the render thread may
still swap.

**Uno** [read, `Win32WindowWrapper.cs:787-806`]: `StopRenderThread()` before `DestroyWindow`.

**Smallest right fix** After `take()` of the core: `drop(core.render.take())` as the first statement, before `REDRAW_WINDOW` is cleared.
`RenderThread::drop` already joins. One line. Do not only reorder the fields: an explicit line survives the next edit.

**Test** A target whose `Drop` records whether the window is still valid (`IsWindow`). It fits into the host test of CO-68.

### CO-72: one empty frame stops continuous drawing. TRUE

**Where** `host.rs:399-404` [read]:

```rust
        let Some(snapshot) = self.app.frame(info) else {
            return;
        };
        if snapshot.size_px.0 == 0 || snapshot.size_px.1 == 0 {
            return;
        }
```

Only `on_presented` asks for the next frame, and here nothing is presented. `ApplicationHost::frame` returns `None` on every layout error
(`host.rs:887-895`), so one `LayoutError::Cycle` freezes the catalog (`continuous: true`, `apps/catalog/src/main.rs:155`).

**Smallest right fix** One helper for "this frame gave nothing" (proposed `retry_frame`), used by these two returns and by `on_failed`. It must
be paced: an immediate `request_redraw` spins one processor core at 100%, because only a present waits for the display. Store `retry_at_ns`
(proposed) and take the earlier of it and `next_wake_ns` in `Handler::pump`, where `control_flow` already turns a time into `WaitUntil`. 16 ms is
enough. Print a repeated error once, not 60 times a second.

Leave the zero window size (`host.rs:390-393`) alone: `Resized` starts drawing again.

**Test** Frame callback that returns `None` for frames 2 to 4; `max_frames` must still be reached, and the time shows the pause.

### CO-74: a wrong Skia library is noticed in the middle of a frame. TRUE

**Where** `crates/uno-skia-sys/src/lib.rs:30-37` [read]: "Symbols the binary does not export stay `Err` in the table; calling one panics." In
a `dist` build that panic is an abort. `locate_library` (`:42-65`) knows the Windows name and uses the Linux name for everything else, also on a Mac.

**Every load goes through one function:** `SkiaLibrary::load`, `crates/uno-gfx-skia/src/skia_handles.rs:247-252` [read]. The factory, the font
provider and the image decoder all call it. Put the check there and return `GfxError::LibraryLoad(String)`.

**What to check**
- Version: `sk_version_get_milestone()` and `sk_version_get_increment()`. The pinned library returns 159 and 0 [run]. The bindings have
  `pub const SK_C_INCREMENT: u32 = 0;` [read, `bindings_dynamic.rs:5`] but no constant for the milestone. Add `159` beside the package version
  `4.159.0`, with a comment that both change together. SkiaSharp makes the same kind of check at start [ASSUMED].
- Functions: only those we call. The bindings declare 980 functions, `uno-gfx-skia` uses 184 on the desktop, and all 980 names are in the
  Windows, macOS, Linux x64 and Linux arm64 libraries of 4.159.0 [run, scan of names], so one list serves every system. A list by hand would go stale. The macro list `forward!` for the browser (`skia_handles.rs:33`) already names all
  used functions except `gr_glinterface_assemble_gl_interface` [run, comparison by script].

**Smallest right fix** Turn that one list into the source for both uses: browser forwarding, and on the desktop a
check `(name, table.name.is_ok())`. The version functions come first: if they are missing, say so. Message (proposed):
`libSkiaSharp <path>: version 158.0, expected 159.0` and `libSkiaSharp <path>: missing sk_canvas_draw_foo, sk_...`.

**Before the first frame?** Yes. `ElementHost::new` loads the factory inside `make_app()` (`host.rs:960`), before the event loop starts, and
`main` prints the error and exits with 1.

**Library names** Needed now: macOS (`libSkiaSharp.dylib`), for the CI of this phase. Not needed: Android and iOS (iOS links statically). Leave them to
the phases that add these hosts.

**Test** Split into a pure function `check(milestone, increment, missing: &[&str]) -> Result<(), String>` for the wording, plus one test that loads a
real library that is not Skia (`kernel32.dll`, `libc.so.6`, `libSystem.dylib`) and expects `LibraryLoad` with a named fault. `desktop_missing_path` (`skia_handles.rs:1348`) is
the neighbour to copy; it passes today [run].

**Size** The names cost about 7 KB [ASSUMED from their length]. The budget leaves 339,046 bytes on Windows and 362,934 on Linux
[read, `size-budget.toml`]. No budget change.

### CO-77: a gradient with too few positions reads foreign memory. TRUE

**Where** `crates/uno-gfx-skia/src/skia_drawing_factory.rs:94-112` (linear) and the shared function `radial_gradient` from `:241` with two Skia calls
(radial and two-point conical) [read]. All pass `colors.len()` as the count and the pointer of `color_positions` without comparing lengths.

**Callers** [read]: `composition_gradient_brush.rs:557,586`, `linear_gradient_brush.rs:90`, `radial_gradient_brush.rs:115`. All four build both lists from the same
stops, so the fault is reachable only through the public drawing API today. Each uses `.ok()`, so an error paints nothing and the app goes on.

**Smallest right fix** One check at the top of both trait methods: positions given and of another length than colours is an `Err`. New variant
`GfxError::InvalidGradient` (proposed) in `crates/uno-gfx/src/lib.rs:69-82`; the only exhaustive match is its own `Display`.

**Reference** SkiaSharp throws an `ArgumentException` when the lengths differ [ASSUMED].

**Test** `crates/uno-gfx-skia/tests/draw_ops.rs`, beside the gradient tests at `:122` and `:152`: linear, radial, and radial with an offset origin.

### CO-78: the image caps look at one frame, not at the sum. TRUE

**Where** `crates/uno-gfx/src/image_encoder_decoder.rs:18-32` [read]. `pub const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;` and
`pub const MAX_GIF_FRAMES: u32 = 1024;` are tested one after the other. The decoder keeps every frame at 4 bytes per pixel, so the limit is 256 GB.

**Callers** [read]: the decoder (`skia_image_decoder.rs:47`) and the scaled copy (`uno-imaging/src/bitmap_image.rs:868`). A fix in
`check_image_caps` covers both.

**Smallest right fix** Compare `width * height * frames` (all as `u64`; it cannot overflow with the frame cap tested first) with `MAX_IMAGE_PIXELS`. The result is at most
256 MB per image. `TooLarge` already becomes `ImageFailed`, which is the "error" of success criterion 3.

**Consequence the owner should know** A real GIF can now be refused: 800 x 600 with 140 frames is 67.2 million pixels, just over the limit of 67.1. WinUI
decodes one frame at a time and never holds them all [read, `WicAnimatedGifDecoder.cpp`]; Uno holds all and has no limit. Decoding one frame at a time is
the real answer and is much larger than this item. Write the limit down as a deviation. Open Question 3.

**Test** Extend `too_large_header_is_rejected_before_allocation` (`uno-gfx-skia/tests/images.rs:159`, passes today [run]): `check_image_caps(1024, 1024, 65)`
is `TooLarge`, `(1024, 1024, 64)` is fine. Its existing line `(16, 16, MAX_GIF_FRAMES)` stays valid. That is 1024 x 1024 x 64 = the limit exactly.

### CO-87: a visual inside itself hangs the frame. TRUE

**Where** `crates/uno-composition/src/visual_collection.rs:116-123` [read]: `insert_at` inserts and sets the parent, with no check. The walk in `compositor.rs`
(`while let Some(action) = stack.pop()`, `:226`) has no guard and grows its memory without end. `Visual::total_matrix` (`visual.rs:398`)
loops upwards in the same way.

**Reachable from** the C functions `uno_visual_children_insert_at_top` and `_bottom` (`uno-capi/src/composition_exports.rs:1184-1208`) and from the four public Rust
methods `insert_at_top`, `insert_at_bottom`, `insert_above`, `insert_below`.

**WinUI** An already parented visual is refused with `E_INVALIDARG`. Evidence is a comment in `HWCompNodeWinRT.cpp:3519-3527` [read]: "it's going to get an
E_INVALIDARG when inserting the swap chain SpriteVisual because the it's already parented in the tree". Uno has no check. No official page found.

**Smallest right fix** Guard in `insert_at`, which all four methods use. Two new variants of `VisualCollectionError` (proposed): `AlreadyParented` and `Cycle`.
- The child has a living parent: `AlreadyParented`. This also covers inserting twice.
- The child is the owner or one of its ancestors: `Cycle`. Walk up from the owner. Skip the walk if the child has no children and is not the owner.
- Both are needed. Without the first, a visual can have two parents, only one is stored, and the walk up misses a cycle.
- C ABI: map both to `UNO_ERR_INVALID_ARGUMENT`, as `status.rs:82-85` does for the property errors of the same names. The C header does not change.

**Two costs to plan for**
1. `insert_at_top` and `insert_at_bottom` return nothing today; `insert_above` and `insert_below` already return `Result`. Changing the first two touches 11 files, nearly all
   tests (`.expect("insert")`). It is mechanical. Do not keep them infallible with a silent skip.
2. The core moves visuals. `reconcile_children` (`uno-element/src/composition_target.rs:520-540`) does `remove_all` and then inserts, and a moved element may still hang on
   its old parent. Detach it from the old parent there, before the insert. If one visual is wanted by two parents in the same pass, they would
   steal it from each other on every frame: the plan must run `sync_check`, `panels_composition`, the popup tests and the goldens.

**Test** `uno-composition/tests/visuals.rs` (self, grandparent, second parent, allowed after removal) and `uno-capi/tests/composition.rs` (status codes, and a frame
that ends afterwards). Upstream `Given_VisualCollection.cs` has no such case.

### CO-140: `image-diff --all` can pass or stop for the wrong reason. TRUE

**Where** `tools/xtask/src/image_diff.rs` [read]:

| Fault | Lines | Fix |
|---|---|---|
| `--all` ignores every argument except `--measure` | 91-94 | Parse the arguments as in pair mode. Honour `--policy`; refuse unknown ones with exit 3 |
| The result line prints T and F, not the file | 260-269 | Print `policy=<file name>` |
| `decode(&cand)?` ends the run at the first missing picture | 397-398 | Print a FAIL line, count it, go on. Only a broken reference is exit 3 |
| An old picture passes as a new one | 397 | See below |

**Old pictures.** CI already sets `UNO_ORACLE_STARTED` in milliseconds before it renders (`ci.yml:362`). If it is set, a candidate older than this time is a
FAIL. If not, print once that the age was not checked. Two traps:
- Apply it only to candidates under `target/`. 83 of the 84 sidecars name such a path; `tests/golden/s01-scene.json` names the committed file
  `spikes/s01-skia-capi/evidence/scene.png` [run], whose time is the time of the checkout.
- Also refuse a candidate that is the reference itself (compare the canonical paths).

No policy value changes (D-04). The file has 14 tests, all pass [run]; add four.

## Extra deliverables in SUMMARY.md

| Deliverable | Needed for a success criterion? | Cost | Recommendation |
|---|---|---|---|
| `FrameStatus` | No, but phase 14 (CO-01) and phase 15 wait for it | S | Plan 01 |
| Input that is queued and not dropped | No. Only the `Presented`/`Failed` part is, and that belongs to CO-68 | M: `InputEvent` borrows its text, so a queue needs an owned copy; six callers of `with_core` | Plan 10, optional. Drop it first if the phase grows |
| Two fixed sizes in the C contract | No | XS | Put into plan 01, which edits `host_contract.rs` anyway |
| macOS file name | Yes (criterion 4) | XS | Plan 03 |
| Android and iOS file names | No | XS | Leave out |
| One-line GLES change | No; the Android host needs it | XS, but its proof needs a real GPU | Plan 03 changes it, plan 09 proves it. If the owner's GPU check does not happen, take the line back out |

**The two sizes** [read]
- `crates/uno-host/src/services.rs:309-311`: `current_phase6` compares with `HOST_SERVICES_SIZE`, which is `size_of::<HostServices>()`. When the table grows, an
  older C host silently loses its clipboard and launcher. Pin it to the last Phase 6 field with `offset_of!`, as `HOST_SERVICES_V1_SIZE` (`:42`) does.
- `crates/uno-capi/src/host_contract.rs:174`: `INPUT_EVENT_V1_SIZE` is `size_of::<UnoInputEvent>()`. When the event grows, older hosts are refused.
  Pin it to the last field in the same way. `parse_event` reads the whole struct; note there that a longer struct needs a partial read.

**GLES line** `crates/uno-gfx-skia/src/skia_gl_target.rs:102`: `gr_glinterface_assemble_gl_interface` becomes `gr_glinterface_assemble_interface`, which is in the bindings
(`bindings_dynamic.rs:1947`). Tested on an Android emulator by the spike, never on desktop GL. The new function chooses between GL and GLES by the version string [ASSUMED].

## macOS and arm64 Linux CI

### State now

261229-owo is merged on this branch. `ci.yml` has the jobs `tests`, `tests-compiled` and `size`, each with a list `os` with one system per line [read]. The comment
there says that the job name is a required-check name. So the job changes of this phase are **two added lines in `tests` and two in `tests-compiled`**, and nothing in `size`: `size-budget.toml` has
no entry for these targets and D-04 forbids adding one. 261229-owo is not in `origin/main` as of the last fetch of this clone [run]. Plan 08 needs it there, or needs a branch that contains it.

### Runners [CITED: docs.github.com/en/actions/reference/runners/github-hosted-runners]

Standard runners are free and without limit for public repositories.

| Use | Label | Machine | Why this label |
|---|---|---|---|
| macOS arm64 | `macos-26` | 3 cores (M1), 7 GB memory, 14 GB disk | Same image as `macos-latest` today; a fixed name does not change under us |
| Linux arm64 | `ubuntu-24.04-arm` | 4 cores, 16 GB memory, 14 GB disk | There is no `-latest` for arm. `ubuntu-26.04-arm` also exists and matches `ubuntu-latest` (26.04) better |

Take `ubuntu-26.04-arm`: then only the processor differs from the x64 job, which is what the two failing tests need. Take 24.04 only if 26.04 gives trouble.

Both images have PowerShell, .NET SDK 11, rustup, git-lfs and clang [CITED: github.com/actions/runner-images]. The check names will be `tests (macos-26)` and `tests (ubuntu-26.04-arm)`.

### What builds there

| | macOS arm64 | Linux arm64 |
|---|---|---|
| All crates except the Win32 host | yes: 4776 tests passed on the owner's Mac on 2026-12-22 [record in 261222-stg] | not tried; x64 Linux passes in CI |
| `uno-host-win32` | empty crate (`#![cfg(windows)]`) | empty crate |
| `catalog_live_win32`, window mode of catalog and hello | empty or an error text | the same |
| clippy, stub-gate, core-purity, api-gen check | passed on that Mac | not tried |

`cargo test --workspace` needs only `UNO_SKIA_LIB` or the cache path, as on the other systems. No system library is needed on macOS.

### Skia packages

`tools/fetch-skia.ps1` [read] knows Linux x64 and takes the **Windows DLL for everything else**, so on a Mac it fetches the wrong file without an error.

| System | Package 4.159.0 | Path in the package | SHA-256 of the package [run] |
|---|---|---|---|
| macOS | `skiasharp.nativeassets.macos` | `runtimes/osx/native/libSkiaSharp.dylib` | `2d726cd3b7745f0d53ac7abd5c9013bac43292d7fde26b3683102b08c2006e8f` |
| Linux arm64 | `skiasharp.nativeassets.linux` | `runtimes/linux-arm64/native/libSkiaSharp.so` | `a2e7613770c2e661581b953f289e238f9756ac1da953cf0836fe1d2c0d923410` |

- `dotnet nuget verify` is "currently not supported on macOS" [CITED: learn.microsoft.com, NuGet signed package verification]. Compare the SHA-256 there instead, and keep the
  signature check on the others. Never skip the check without a replacement.
- The same Linux package serves both processors and extracts to the same path. On one machine that is only a problem if a cache is shared between
  them; put the processor into the folder name only if that happens.
- Choose by `$IsMacOS`, `$IsLinux` and `[Runtime.InteropServices.RuntimeInformation]::OSArchitecture`. Then fix `locate_library` for macOS (plan 03).

### Risks

- **Disk.** 14 GB. Keep `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_INCREMENTAL=0`, which the job sets. The step "Free disk space" runs for Linux only and removes the Android
  SDK; whether that folder is on the arm image is unknown, and `rm -rf` does not mind. First run: read the `df -h .` that the job already prints.
- **Time.** The timeout is 130 minutes; the longest known run on 4 cores is 95. Three cores of an M1 should fit [ASSUMED].
- **Red until the owner decides.** See the next section.

### What the other steps do there

- `port-status --check` treats macOS and arm64 like Linux: it asks only `cfg!(windows)` (`port_status.rs:123`) and reports the tests of the Win32 host as not run [read].
- The steps after `Tests` have no `if: always()`, except the disk report and the upload [read]. As long as the two tests fail, `port-status`, the catalog suites, the api-gen check and the XAML check **do not run** on the Mac.
  A red run says nothing about them. They count as proven only after the first green run; until then run them once by hand in a dispatch of a test branch, or on the owner's Mac.

## The two Mac tests

`composition_underline_golden` (`crates/uno-host-headless/tests/text_input.rs:184`) and `ellipse_stroke_edge_does_not_bleed_fill`
(`crates/uno-element/tests/shapes.rs:322`). Both pass on this Windows machine [run]. They failed on an arm64 Mac on 2026-12-22, already on the
`main` of that day [read, 261222-stg SUMMARY]. **Nobody wrote down the assert messages**, so the causes below are suspects and not findings.

| Test | What it compares | Suspect [ASSUMED] | How to tell |
|---|---|---|---|
| Underline | Where ink ends. The lowest inked row with the underline must be lower than without it, and must start right of "ab" | Text only: off Windows the text edging is `SubpixelAntialias` (`skia_font.rs:16-27`), and on a Mac CoreText draws the glyphs. If a glyph reaches one row lower, the underline is no longer the lowest row | Passes on arm64 Linux: it is macOS text. Print `max_y_ab`, `max_y_b`, `underline_left` |
| Ellipse | Exact RGBA values such as `[245, 245, 245, 130]` and `[92, 92, 92, 36]`, no text | Skia's arithmetic on arm64 (NEON against SSE/AVX), a difference of one unit | Fails on arm64 Linux too: it is the processor. Passes there: it is the macOS build of Skia |

**Method for the plan**
1. Add the systems. The step `Tests` already uses `--no-fail-fast`, so the first run lists every failure with its message, also any new one on arm64 Linux.
2. Copy the exact messages into the phase folder, for both systems.
3. If a message does not decide it, add the numbers to the assert text (the test's meaning stays the same) and run again.
4. Write down cause, size of the difference, and options. The owner decides (D-05).

**The jobs land complete, with no test skipped.** Until the owner decides, `tests (macos-26)` may be red. That blocks nothing, because it is not yet
a required check (D-03). Criterion 4 ("they pass") closes only after the decision. Options to give the owner, without choosing one:

| Option | Cost |
|---|---|
| Correct the test so that it checks the behaviour and not one rasteriser (for example: find the underline by its row and not as the lowest ink) | Changes what the test proves; needs review |
| Expected values per system | Two sets of numbers to maintain; counts as a reference change (D-04) |
| A tolerance of one unit | Widens a tolerance (D-04) |
| `#[ignore]` with a waiver on this system | `stub-gate` needs the waiver; the test proves nothing there |
| Correct our code, if the cause turns out to be a fault of ours | Unknown |

## Standard Stack

No new package. D-06 forbids a new crate, and none is needed.

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| winit | 0.30.13 | Window and event loop | In use |
| glutin | 0.32.3 | GL display, configuration, context, surface | In use. Call it directly instead of through `DisplayBuilder` (CO-69) |
| glutin-winit | 0.5.0 | `DisplayBuilder` | Falls out if nothing else uses it. Removing it is fine, not required |
| softbuffer | 0.4.8 | Software present | In use; the last fallback |
| libSkiaSharp | 4.159.0 (Skia 159, increment 0) | Drawing | Pinned |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| glutin directly | `catch_unwind` around `DisplayBuilder::build` | Does nothing in the `dist` profile, which aborts on panic |
| A guard in `insert_at` | A set of visited nodes in the frame walk | Costs time on every frame and hides the fault from the caller |

**Installation:** none.

## Package Legitimacy Audit

No package from crates.io, npm or PyPI is installed in this phase, so the check for these registries does not apply. Two more files come from NuGet, from the publisher
and version that the project already uses:

| Package | Registry | Source Repo | Check | Disposition |
|---------|----------|-------------|-------|-------------|
| `SkiaSharp.NativeAssets.macOS` 4.159.0 | NuGet | github.com/mono/SkiaSharp | Author (Microsoft) and repository signatures shown by `dotnet nuget verify` on Windows [run, exit code 0]; SHA-256 above | Approved, pin the SHA-256 |
| `SkiaSharp.NativeAssets.Linux` 4.159.0 | NuGet | github.com/mono/SkiaSharp | The same [run, exit code 0]. Already in use for x64 | Approved |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Architecture Patterns

### System Architecture Diagram

```
 OS events --> UI thread: Core::redraw
                 |  frame(now) ---> core: prepare_frame, record, commit
                 |                    |
                 |        no picture? +--> retry at now + 16 ms  (CO-72)
                 |                    |
                 |                    +--> FrameSnapshot (then frame_status: again, wake_at)
                 v
           submit(job), in_flight = true
                 |
                 v
          render thread (lives until close)
             has a target? --no--> Failed
                 | yes
             resize, replay, present --error--> Failed
                 |                                 |
             Presented                             v
                 |                      UI thread: detach (waits until the target is dropped)
                 v                                 |
           UI thread: in_flight = false     next surface: GL again (once) --> software
           software: copy pixels                   |
           to the window                    attach(create), request a frame  (CO-68)

 Start:  make_app --> SkiaLibrary::load --> version and functions right? --no--> message, exit 1  (CO-74)
 Close:  stop and join the render thread --> drop the surface --> drop the window  (CO-70)
```

### Pattern 1: a render thread that outlives its target

**What:** `spawn` starts a thread without a target. `attach(create)` hands over a function that runs on the render thread. `detach()` returns only after the old target is
dropped there. (names proposed)

```rust
// Proposed. `slot`, `notify` and `run_job` are today's.
enum TargetChange { Attach(CreateTarget), Detach }
// render_loop, before it looks at `pending`:
match change {
    Some(TargetChange::Detach) => { target = None; signal_detached(); }
    Some(TargetChange::Attach(create)) => { target = None; target = create().map_err(report).ok(); }
    None => {}
}
// a job without a target is answered, never swallowed:
let Some(target) = target.as_mut() else { notify(ctx, RenderEvent::Failed { message }); continue };
```

Rules: every submitted job gets exactly one event. A failed `attach` sends one `Failed`; make sure that a job already waiting does not send a second one for the
same fault, or the host falls two steps instead of one. Give each target a number and put it into the event; the host ignores events of an older target.

**Lost GL context:** call `SkiaGlTarget::abandon()` before the drop. It exists (`skia_gl_target.rs:153`) and the browser host uses it. Without it `Drop` calls into a dead context.

### Pattern 2: the host walks a list of surfaces

**What:** GL, GL once more, software. Software is always last. One success of the second GL sets nothing back: count the attempts and allow a new one only after,
for example, 60 presented frames, so that a driver that fails on every frame ends in software and not in a loop.

**GL again on the same window:** use the same `Config`. "An application can only set the pixel format of a window one time"
[CITED: learn.microsoft.com/windows/win32/api/wingdi/nf-wingdi-setpixelformat].

**Software after GL on the same window: tested only in part.** I ran a small program that drew GL, then software, then GL, then software on one window and read the
colour from the window each time. All four were right [run]. But this machine offered one configuration, without hardware (`GDI Generic`, GL 1.1), which draws through GDI anyway and which `create_gl_window` refuses.
For a real driver this is [ASSUMED], and the documentation does not promise it: "This flag and PFD_DOUBLEBUFFER are mutually exclusive in the current generic implementation" is said
of `PFD_SUPPORT_GDI`, the flag for GDI drawing [CITED: learn.microsoft.com/windows/win32/api/wingdi/ns-wingdi-pixelformatdescriptor]. Our GL window is double-buffered, and softbuffer draws with GDI.

- Cheap way: `SoftwareSurface` on the same window. Try this first.
- Certain way: a new window, as `start()` does today when GL is not available. It must move the pointer hook, title, position, size and `REDRAW_WINDOW`.
- The owner's GPU check in plan 09 decides. If the cheap way shows nothing there, build the certain way.

**Injection:** add `surface: Option<fn() -> Result<Box<dyn RenderTarget>, String>>` (proposed) to `HostConfig`. It stands in for GL. `HostConfig` derives `Clone` and `Debug`, and a
plain `fn` has both. CI has no GL driver, so a flag on the real GL path cannot be tested there. Do not add a command line switch to the catalog for this.

**One target, the real catalog page.** The catalog has no library; its tests include the sources, as `catalog_live_win32.rs` does (`#[path = "../src/shell.rs"] mod shell;`) [read]. The new test does the same and calls
`run_with_input` with `shell::startup()`, `shell::navigate(PAGE)` and its own `HostConfig`, so the content is the catalog and only the surface is injected.
One process has one event loop, so the target runs itself again (`std::env::current_exe`) with the name of a scenario as argument: fails at creation, fails at frame 4, second attempt works, empty frames.
`main` starts them one after the other with a time limit each, as `Capture::run` in that file does.

### Pattern 3: the core says what it needs next

`prepare_frame` already returns whether another frame is needed, and `frame` throws it away (`composition_target.rs:243`: `prepare_frame(root, now_ns)?;`) [read].
The browser host therefore has its own copy, `needs_another_frame` (`uno-host-wasm/src/lib.rs:571`). It asks in two places [read]: after a frame (`:363`) and in `drain` (`:311`), where **no** frame is drawn.
So the answer must be a question of its own and not only a return value of `frame`.

```rust
// Proposed, in uno-element/src/composition_target.rs. Reads state, changes nothing.
pub struct FrameStatus { pub again: bool, pub wake_at_ns: Option<u64> }
pub fn frame_status(root: &ContentRoot, now_ns: u64) -> FrameStatus
```

- Move the body of `needs_another_frame` there and let the browser host call it in both places. That is the first user and the proof.
- A storyboard tick that is due is `again`; a later one is `wake_at_ns`. `prepare_frame` counts both as "needs a frame" today.
- `prepare_frame` keeps its `bool`, computed as `again || wake_at_ns.is_some()`. The C function `uno_window_frame` depends on this (`host_contract.rs:788`; the comment there says why).
- Ask **after** `frame`, as the browser does: recording and committing run after `prepare_frame`, and a visual marked there would be missed.
- The signature of `frame` stays. 32 files call it [run, grep], nearly all tests.
- The Win32 host does not use the status in this phase. That is the scheduler of phase 15.

### Anti-Patterns to Avoid
- **`catch_unwind` as a fix.** It works in tests and not in a `dist` build.
- **A second surface path in the host.** `start()` and the recovery must use the same function, or they drift apart.
- **`request_redraw` straight after an empty frame.** It spins.
- **A guard at each caller** (four gradient brushes, two C functions, two image paths). Each of these has one shared function below it.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Loss of a GL context | New release logic | `SkiaGlTarget::abandon` | Exists and is used in the browser |
| List of needed Skia functions | A second list | The `forward!` list | One list cannot disagree with itself |
| Paced retry | A thread or a timer | `control_flow` and `WaitUntil` in `Handler::pump` | Already turns a time into a wake |
| Error for a wrong tree | New codes in the C header | `UNO_ERR_INVALID_ARGUMENT` | Used for the same faults of properties |
| Age of a picture | A new stamp file | `UNO_ORACLE_STARTED` | CI sets it already |
| Job for a new system | A copied job | One line in `os` | D-02 |

## Common Pitfalls

### Pitfall 1: a second window test is silently skipped
**What goes wrong:** winit allows one event loop per process. `a_real_window_types_no_letter_for_a_ctrl_key` in `host.rs` uses it, and that test treats an error that starts with "event loop" as
"SKIPPED". A second test in the same file copied from it would always pass without running.
**How to avoid:** a test target of its own with `harness = false`, so that it also runs on the main thread (`with_any_thread` exists only under `#[cfg(test)]` of the host crate). No skip: the Windows runner has a desktop, as `catalog_live_win32` shows.

### Pitfall 2: `--capture` does not prove that the window shows something
**What goes wrong:** the picture is written after `replay` and before `present` (`render_thread.rs`, `run_job`). A window that stays blank gives a perfect file.
**How to avoid:** read a pixel of the window itself: `GetDC(hwnd)` and `GetPixel`, or `PrintWindow`. Both worked here [run]. Reading the screen (`GetDC(NULL)`) gave `CLR_INVALID` for a window that was drawn, which looks like white. Always check a control colour.

### Pitfall 3: bounded runs end before the recovery
**What goes wrong:** `on_failed` exits when `max_frames` is set, so the test of the recovery ends at the injected fault.
**How to avoid:** exit only if the last kind of surface failed.

### Pitfall 4: the core steals its own visuals
**What goes wrong:** after CO-87, moving an element fails with `AlreadyParented`, or two parents take one visual from each other on each frame.
**Warning signs:** a page that never becomes idle; popups or leaving elements that flicker.

### Pitfall 5: a picture from an earlier run passes
**What goes wrong:** `target/golden-candidates` survives between local runs. A render test that fails leaves the old file, and `--all` passes.
**How to avoid:** CO-140. Locally, delete the folder first.

### Pitfall 6: two answers for one fault
**What goes wrong:** the failed `attach` and the waiting job both send `Failed`, and the host goes from GL straight past the retry.
**How to avoid:** the target number of Pattern 1, and a test that counts events.

## Code Examples

### Read a pixel of the window in a test (Windows)
```rust
// Source: run in this session. `hwnd` is the window under test.
let dc = unsafe { GetDC(hwnd) };
let colour = unsafe { GetPixel(dc, 60, 60) }; // 0x00BBGGRR; CLR_INVALID = 0xFFFFFFFF means "not readable"
unsafe { ReleaseDC(hwnd, dc) };
```
`windows-sys` is already in the workspace. If the test lives in `apps/catalog`, it needs a line under the Windows dev-dependencies. That is no new crate, but say so in the plan.

### A target that fails on demand
```rust
// Source: crates/uno-host-win32/tests/render_thread.rs has TestTarget with the same trait. Proposed variant:
struct LostTarget { inner: RasterTarget, frames: u32 }
impl RenderTarget for LostTarget {
    fn present(&mut self) -> Result<(), String> {
        self.frames += 1;
        if self.frames > 3 { Err("surface lost (injected)".into()) } else { Ok(()) }
    }
    // resize, replay, encode_png: forward to `inner`; take_pixels: None
}
```

## Plans, waves and shared files

| # | Plan | Items | Files that others also touch | Wave | Waits for |
|---|---|---|---|---|---|
| 01 | Frame status of the core, two C sizes | (phase 14 needs it) | `composition_target.rs`, `host_contract.rs`, `uno-host-wasm/lib.rs`, `services.rs` | 1 | |
| 02 | Render thread that keeps running | CO-68 (thread) | `render_thread.rs` and its test | 1 | |
| 03 | Skia check, macOS name, fetch script, GLES line | CO-74 | `uno-skia-sys/lib.rs`, `skia_handles.rs`, `fetch-skia.ps1`, `skia_gl_target.rs` | 1 | |
| 04 | Gradient and image limits | CO-77, CO-78 | `uno-gfx/lib.rs`, `skia_drawing_factory.rs`, `image_encoder_decoder.rs` | 1 | |
| 05 | `image-diff --all` | CO-140 | `image_diff.rs` | 1 | |
| 06 | Host: fall back, regain, close, empty frame | CO-68, CO-69, CO-70, CO-72 | `host.rs`, `surfaces.rs`, new catalog test | 2 | 02 |
| 07 | No visual inside itself | CO-87 | `visual_collection.rs`, `composition_target.rs`, `composition_exports.rs`, tests in 11 files | 2 | 01 (same file) |
| 08 | macOS and arm64 jobs, evidence for the two tests | (TOOL-07) | `ci.yml` | 2 | 03, and 261229-owo on `main` |
| 09 | Checks by the owner, GPU check, decision on the two tests | D-05, D-08 | notes only | 3 | all |
| 10 | Optional: queue for input | none | `host.rs` | 3 | 06 |

Plan 07 also edits `crates/uno-host-win32/tests/render_thread.rs`, a user of `insert_at_top`. It runs after plan 02, so there is no conflict.
Plan 08 needs a push and runs of the workflow, which the orchestrator does.

**D-09: do not split.** Nine plans cover every success criterion, ten with the input queue; "more than ten" is not reached. If planning finds an eleventh, drop plan 10 first.

### Short list for the owner (plan 09)

1. **Check 1, window and mouse.** Start the catalog, open FlyoutsDialogs. Open the Flyout and the MenuFlyout twice near a window edge and choose an item. Leave one open and switch Windows between Light, Dark and a contrast theme; do the same with a tooltip open.
   On a long page, drag the scroll bar. Expected: the same place both times, inside the window; the item runs; the popup takes each theme without a flash; the bar goes away about 2 seconds after the last mouse move.
2. **Check 5, look of the catalog**, in a wide and a narrow window. Expected: the back arrow above the menu button (wide) or beside it (narrow), the pane items start 40 px lower, nothing lies over something else.
3. **GPU**, at the machine itself and not over remote desktop, because remote desktop has no GPU driver (`crates/uno-host-win32/README.md`): `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png`, then
   `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png --policy image-diff-policy-gl.toml`. This proves the GLES line only
   if the program did **not** print `GL context unavailable (...); falling back to the software context`. With that line the picture comes from software, the comparison passes and proves nothing.
4. **Lost surface on the GPU.** Run the catalog with `--gl` and reset the graphics driver (Win+Ctrl+Shift+B). Expected: the page comes back. Whether this really loses a GL context depends on the driver [ASSUMED]; the plan should give
   the owner a build where the second GL attempt fails on purpose, so that software on the same window is seen on real hardware.
5. The decision on the two Mac tests.

Write down date, device and commit for each. Checks 1 and 5 record a good state, so do them on the final commit of the phase.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Software drawing shows on a window that a hardware GL driver has already used | Pattern 2 | The window stays blank after a real loss. Then a new window is needed (M). Checked in plan 09 |
| A2 | The underline test fails because of macOS text drawing | The two Mac tests | Other cause; plan 08 finds it |
| A3 | The ellipse test fails because of arm64 arithmetic | The two Mac tests | The same |
| A4 | All other tests pass on arm64 Linux | CI | More failures to explain; the plan grows |
| A5 | The test build fits into 14 GB and 130 minutes on both runners | CI | Remove more preinstalled software or raise the timeout |
| A6 | `gr_glinterface_assemble_interface` gives the same result on desktop GL | Extra deliverables | Wrong picture with `--gl`; checked in plan 09 |
| A7 | SkiaSharp throws when the lengths differ, and checks its version at start | CO-77, CO-74 | Only the reference in a comment changes |
| A8 | The names of the functions cost about 7 KB | CO-74 | `size` job shows it; the reserve is 339 KB |
| A9 | Win+Ctrl+Shift+B loses the GL context | Plan 09 | The check shows nothing; use the build with an injected fault |

## Open Questions (RESOLVED)

1. **Software after GL on real hardware.** Known: it works with Microsoft's software GL. Unclear: a real driver. Recommendation: build the cheap way, decide in plan 09.
   **RESOLVED:** plan 12-06 builds it on the same window; plan 12-09, Task 3, point 4 is the check on a real GPU. A new window is the follow-up if it fails.
2. **The two Mac tests.** Known: which tests, and that they are old failures. Unclear: the messages and causes. Recommendation: plan 08 collects, the owner decides in plan 09. Criterion 4 stays open until then.
   **RESOLVED:** plan 12-08 adds the jobs; plan 12-09 writes down the causes (Task 1) and asks the owner (Task 2). The causes themselves are not known yet.
3. **Limit for animated images.** The sum limit refuses some real GIFs (800 x 600 with 140 frames). Recommendation: take `MAX_IMAGE_PIXELS` for the sum, tell the owner in plan 09, and list "decode one frame at a time" as a new open item.
   **RESOLVED:** plan 12-03 takes 128 Mi pixels for all frames together instead, so the 800 x 600 file still plays. Plan 12-09, Task 3, point 6 asks the owner about decoding one frame at a time.
4. **Extra deliverables.** SUMMARY.md lists the input queue and the Android and iOS names under this phase, but no success criterion needs them. Recommendation: queue as optional plan 10, names to the phases of these hosts. Tell the owner if plan 10 is dropped.
   **RESOLVED:** not planned. 12-CONTEXT.md defers the queue to phase 16 and the names to phases 29 and 31. The macOS name is in plan 12-02.

5. **When the owner does checks 1 and 5.** SUMMARY.md says "By hand, first"; D-08 says "before host code moves", which is phase 15. This file puts them at the end of phase 12, because plan 06 changes how the window draws and an earlier check would
   have to be repeated. If the owner also wants a record from before plan 06, do both checks once more at the start; it costs only their time. Ask.
   **RESOLVED:** plan 12-09, Task 3, on the final code commit of the phase. No plan has a check before 12-06.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust | all | yes [run] | 1.100.1 (pinned) | none needed |
| libSkiaSharp, Windows | tests | yes, in `.cache/nuget` [run] | 159.0 | `tools/fetch-skia.ps1` |
| WinUI and Uno sources | D-07 | yes [run] | `14364e6c`, `2644c82a6f` | none needed |
| Hardware GL driver | proof of CO-68, GLES line | **no**, 1 configuration, 0 with hardware [run] | GDI Generic 1.1 | Injected target; owner at the machine |
| macOS arm64 | TOOL-07 | not here | | `macos-26` runner; the owner's Mac |
| Linux arm64 | TOOL-07 | not here | | `ubuntu-26.04-arm` runner |

**Missing dependencies with no fallback:** none.

**Missing dependencies with fallback:** hardware GL, macOS, arm64 Linux, as in the table.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | `cargo test`, Rust 1.100.1 |
| Config file | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| Quick run command | `cargo test -p <crate> --test <file> <name>` of the plan, from the table below |
| Full suite command | `cargo test --workspace --no-fail-fast` (CI job `tests`) |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| APP-15 | Thread goes on after a failed target; each job gets one event; detach waits (CO-68) | unit | `cargo test -p uno-host-win32 --test render_thread` | File yes (6 tests pass [run]), cases no |
| APP-15 | Catalog page is back in the window after the surface fails at creation and after it is lost; the thread stops before the window goes (CO-68, CO-70) | window | `cargo test -p catalog --test surface_loss_win32` | No, plan 06 (proposed name, `harness = false`) |
| APP-15 | Empty frames 2 to 4 do not stop the run (CO-72) | window | in the same target | No, plan 06 |
| APP-15 | No GL configuration gives an error (CO-69) | unit | `cargo test -p uno-host-win32 --lib pick_config` | No, plan 06 |
| APP-15 | Wrong version, missing function and foreign library give a named fault (CO-74) | unit | `cargo test -p uno-gfx-skia --lib skia_handles` | File yes, cases no |
| APP-16 | Gradient lengths differ (CO-77) | unit | `cargo test -p uno-gfx-skia --test draw_ops gradient` | File yes, case no |
| APP-16 | Sum of the frames too large (CO-78) | unit | `cargo test -p uno-gfx-skia --test images too_large` | Yes, extend |
| APP-16 | Cycle and second parent refused; frame ends (CO-87) | unit, C ABI | `cargo test -p uno-composition --test visuals`; `cargo test -p uno-capi --test composition` | Files yes, cases no |
| TOOL-07 | `--all`: policy, missing, old, same file (CO-140) | unit | `cargo test -p xtask image_diff` | File yes (14 pass [run]), cases no |
| TOOL-07 | Core tests on both new systems | CI | `gh workflow run ci.yml --ref <branch>`, jobs `tests` and `tests-compiled` | No, plan 08 |
| (phase 14) | Status: due now, due later, idle; C answer unchanged | unit | `cargo test -p uno-element --lib frame_status` (proposed name); `cargo test -p uno-capi --test host_contract` | Second file yes |
| D-08 | Checks 1 and 5 | by hand | none: needs eyes and a mouse | List above |

### Sampling Rate
- **Per task commit:** the command of the row, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **Per wave merge:** `cargo test --workspace --no-fail-fast`. After plan 07 also the goldens of the job `image-diff`
- **Phase gate:** CI green on all systems (macOS as the owner decided) before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] Injection field in `HostConfig` and the test target for surface loss. Plan 06 writes them first
- [ ] A failing and a lost target in `render_thread.rs`. Plan 02 writes them first

No framework to install.

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | |
| V3 Session Management | no | |
| V4 Access Control | no | |
| V5 Input Validation | yes | Check at the seam: `check_image_caps`, gradient lengths, `insert_at`, sizes in the C contract |
| V6 Cryptography | yes, only checking | NuGet signature; pinned SHA-256 on macOS |
| V14 Configuration | yes | Actions pinned by SHA, `contents: read`, no self-hosted runner |

### Known Threat Patterns

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| List shorter than its count, read by native code (CO-77) | Information disclosure | Compare lengths before the call |
| Small file that needs huge memory (CO-78) | Denial of service | Limit on the sum, from the header, before any allocation |
| Endless walk through a cyclic tree (CO-87) | Denial of service | Refuse at the insert |
| Foreign or old library loaded (CO-74) | Tampering | Version and function check. It finds a mistake, not an attacker: loading already ran its code |
| Changed package on the macOS runner | Tampering | SHA-256; do not skip the check because `dotnet nuget verify` is missing there |
| Code of a stranger on a private Mac | Elevation of privilege | GitHub's runners only; the owner's Mac is never a runner of this public repository |

## Project Constraints (from CLAUDE.md)

- WinUI's C++ is the source of truth, Uno's C# the guide. Upstream tests come along. No `todo!()`.
- No new dependency without asking. Conventional Commits. No push or pull request without asking.
- "Done" means that it builds and the relevant tests pass.
- Size is a design input: no registration per type at start, thin generics, `fn` pointers instead of stored closures, optional parts behind features.
- No unwinding across the C ABI; status code and last error.
- winit stays in the host crate; Skia bindings stay behind `uno-gfx-skia` (`skia-gate`). Core crates use no thread, clock or sleep (`core-purity`), so the pacing of CO-72 belongs in the host.
- Work goes through a GSD command; one executor per plan in its own worktree; the orchestrator merges and pushes.
- Issue and pull request numbers in messages to the owner are links.

## Sources

### Primary (HIGH confidence)
- This repository at `94337c1d`: the files and lines named above.
- `X:/src/uno` at `2644c82a6f`: `Uno.UI.Runtime.Win32/Rendering/Win32WindowWrapper.RenderThread.cs`, `Win32GraphicsContext.cs`, `UI/Xaml/Window/Win32WindowWrapper.cs`, `Uno.UI.Composition/Composition/VisualCollection.cs`.
- `X:/src/microsoft-ui-xaml` at `14364e6c`: `HWCompNodeWinRT.cpp:3515-3530`, `WicAnimatedGifDecoder.cpp`.
- glutin 0.32.3 and glutin-winit 0.5.0 sources in the Cargo registry.
- Runs of this session: the tests named above, the library version, the scan of function names, the package hashes, the window program (GDI Generic only).

### Secondary (MEDIUM confidence)
- [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) and the READMEs of [runner-images](https://github.com/actions/runner-images), read 2026-12-29.
- [SetPixelFormat](https://learn.microsoft.com/windows/win32/api/wingdi/nf-wingdi-setpixelformat) and [PIXELFORMATDESCRIPTOR](https://learn.microsoft.com/windows/win32/api/wingdi/ns-wingdi-pixelformatdescriptor), read 2026-12-29.
- [NuGet signed package verification](https://learn.microsoft.com/dotnet/core/tools/nuget-signed-package-verification).
- `.planning/quick/261222-stg-*/` SUMMARY: test results on the owner's Mac.

### Tertiary (LOW confidence)
- `.planning/research/PITFALLS.md`, pitfall 9: causes of the two Mac failures, marked there as inference.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - nothing new
- Architecture: HIGH for the thread and host contract; MEDIUM for software after hardware GL
- Pitfalls: HIGH - each was seen in the code or in a run
- CI: MEDIUM - labels and packages checked, nothing has run there yet
- Causes of the two Mac failures: LOW

**Research date:** 2026-12-29
**Valid until:** 2027-01-28; line numbers only until the next change of these files

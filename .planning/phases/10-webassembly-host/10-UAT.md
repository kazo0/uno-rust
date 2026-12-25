---
status: complete
phase: 10-webassembly-host
source: [10-VERIFICATION.md]
started: 2026-12-24T20:39:49Z
updated: 2026-12-25T18:07:31Z
---

## Current Test

[testing complete]

## Tests

### 1. Physical-GPU WebGL2: Release catalog with ?backend=webgl on real GPU hardware (animate, hide and restore the tab, force a context loss and restore, resize, navigate)
expected: Backend recorded before and after. Selection, focus and frame delivery survive. Raster presents during the loss, and WebGL resumes on the same root.
result: pass
  note: |
    Owner's Mac, Edge 159.0.4402.72 on macOS, Release package of revision 4019e2b9 (build 6551046f).
    Renderer: "ANGLE (Apple, ANGLE Metal Renderer: Apple M2, Unspecified Version)".
    Owner's words for the steps after the renderer check: "seems ok, on first load, its white and
    blank for a while before content appears". The backend values during and after the loss were
    not reported. The blank start is recorded as a gap below.

### 2. Physical IME and OS clipboard: compose CJK text in the catalog TextBox at 100% and 200% (commit, cancel, blur), then allow and deny clipboard permission with dummy text
expected: One commit or cancel per composition. Blur closes the composition once. Denial preserves state. Note where the candidate window appears.
result: pass
  note: Owner's words: "all checks pass". Where the candidate window opens was not reported.

### 3. F3 re-check: resize the browser window, move it across monitors with different DPR, and zoom
expected: The catalog fills the viewport and re-rasterizes at the new DPR.
result: pass
  note: Owner's words: "all checks pass". Same machine and browser as test 1; whether a second monitor was used was not reported.

### 4. Native IME repeat on the current build (its code changed in 261224-q85, after test 2)
expected: Committing, cancelling with Escape, pressing Backspace and Enter after a commit, and leaving the box each act once. No text is lost or doubled. Note where the candidate window opens.
result: pass
  note: |
    Requested on the Release package of revision dcb05cf0 (build 62e4cc14). On 2026-12-25 the owner
    wrote "tests pass" and, asked whether that included this check, chose "Yes, I did it and it passed".
    The machine, the browser and where the candidate window opened were not reported.

## Summary

total: 4
passed: 4
issues: 0
pending: 0
skipped: 0
blocked: 0

## Gaps

- truth: "The first load shows content soon after the module has started"
  status: resolved
  reason: "User reported: on first load, its white and blank for a while before content appears"
  severity: minor
  test: 1
  root_cause: "uno_host_wasm::assets::verify hashes about 45 MB of fonts before the first frame. The Release build inlines the whole SHA-256 loop into one function, which runs in V8's baseline code for a full call: 1.6-1.7 s of a 1.9-2.0 s first load (five cold loads, Chrome 159 headless, development PC). A reload spends about 0.15 s there."
  artifacts: [crates/uno-host-wasm/src/assets.rs]
  missing: []
  debug_session: ""
  note: "Fixed by quick task 261224-ltw (2e20af75): median first frame of five cold loads 1888 ms before, 465 ms after. Not re-checked on the owner's Mac."

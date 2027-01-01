---
phase: 13-touch-and-scrolling
plan: 10
subsystem: tools
tags: [touch, browser, server, security, multi-touch, owner-check]

requires:
  - phase: 13-08
    provides: "The zoom that glides out"
  - phase: 13-09
    provides: "The feature touch-page, its page Touch, and the browser entry that opens it"
provides:
  - "build.ps1 -Mode Touch: the public browser package with the page Touch, in target/wasm/touch"
  - "tools/wasm/serve-lan.mjs: gives that package to a phone for 30 minutes, and --check"
  - "Two fingers with two ids tested at the browser boundary and in Chrome"
  - "13-OWNER-CHECKS.md, with an empty table"
affects: [14, 28]

actuals:
  tokens: 10984
  tasks: 2
  commits: 3
  plan_head_before: bad791302fffc444459eda6d24c66cc4fae7b89e
  plan_head_after: 63c1f56b533b723f3d4ffdf5b655f8cc04fb31ca

tech-stack:
  added: []
  patterns:
    - "A server for other devices looks requests up in a list in memory and makes no path from them"

key-files:
  created:
    - tools/wasm/serve-lan.mjs
    - .planning/phases/13-touch-and-scrolling/13-OWNER-CHECKS.md
  modified:
    - tools/wasm/build.ps1
    - tools/wasm/scenarios/input-fonts.mjs
    - crates/uno-host-wasm/tests/input.rs
    - crates/uno-host-win32/tests/pointer_injection.rs
    - .planning/phases/13-touch-and-scrolling/deferred-items.md

key-decisions:
  - "The server looks for the name of the user folder at every start, not only in --check, and does not start when it finds it"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "A phone can open the package with the page; the server gives out nothing else and ends by itself"
    requirement: TREE-14
    verification:
      - kind: other
        ref: "node tools/wasm/serve-lan.mjs --check"
        status: pass
    human_judgment: false
  - id: D2
    description: "Two fingers with two ids reach the core in the browser, and a pinch zooms"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-host-wasm/tests/input.rs#two_touch_packets_zoom_a_scroll_viewer"
        status: pass
      - kind: e2e
        ref: "tools/wasm/test.mjs input-fonts --case routing"
        status: pass
    human_judgment: false
  - id: D3
    description: "Two fingers with two ids reach the core on Windows"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-host-win32/tests/pointer_injection.rs#synthetic_touch_and_pen_streams_arrive_as_input_events"
        status: unknown
    human_judgment: true
    rationale: "SKIPPED here: Windows refused the injection. The case has never run for real"
  - id: D4
    description: "The owner tries the five points with a finger"
    requirement: LAYT-05
    verification: []
    human_judgment: true
    rationale: "Task 3, open: only the owner's own answer counts"

duration: about 2 h
completed: 2027-01-01
status: checkpoint
---

# Phase 13 Plan 10: The check with a finger Summary

**A phone can open the page "Touch" from the PC: `build.ps1 -Mode Touch` makes the package, and `serve-lan.mjs` gives it out on a private address for 30 minutes, without the paths of the PC in it. Two fingers are tested through the browser host. The list for the owner is ready and empty.**

**Open: Task 3, the owner's check.** And the case with two contacts on Windows has not run for real, see below.

## Commits

| Commit | What |
| --- | --- |
| `ddfd94df` | Task 1: the mode `Touch` and the server |
| `4a946e62` | Task 2: the tests with two fingers |
| `63c1f56b` | Task 2: the list for the owner, and one finding |

`4a946e62` stands in 13-OWNER-CHECKS.md as the commit to check. If the merge makes new commits out of these, that hash has to be changed there, in three places.

## The server

`--check` has 103 cases and ends with `SERVE_LAN_OK 103 cases`:

- 5 addresses allowed, 18 refused: the function, and the exit code and message of the command. The command gets a package that does not exist, so nothing can listen.
- Home folder and folder of the repository, with `/`, `\` and doubled `\`, as they are, in capitals and in small letters: overwritten, and the length stays.
- The name of the user folder in three other forms stops the server and is not printed.
- A manifest that lists `..`, a path, or the manifest itself stops the server.
- 15 requests get 404. The files they ask for are really there. 4 methods get 405, 5 wrong Host headers get 421.
- A connection from a public address is closed.
- Each file of the real package comes with its length, every changed byte is an `x`, and no path and no name is left.
- After a lifetime of one second a silent connection and a half request are closed, and the port does not answer.

In the package of today 171 bytes of catalog.js and 2856 of catalog.wasm are overwritten. The name was 136 times in the wasm, always in paths of the crates and of the Rust library.

**Red first.** With the cases in place and a plain file server behind them, 81 cases failed: all 18 refused addresses, 23 messages with the name of the user folder in them, all 18 forms of the two folders, the 3 other forms of the name, the 7 bad manifests, the page itself and HEAD (no headers), and 8 requests that gave out the manifest or a secret file. Then an encoded `%` ended the process.

**Each protection was taken out once** in a copy, and the check run again:

| Taken out | What failed |
| --- | --- |
| the check of the address | 18 |
| the comparison as numbers, text instead | 172.15.0.1 and 172.32.0.1 |
| the rule for the form of an address | 010.0.0.1 and 167772161 |
| the check of the sender | 2 |
| the list: a path is made from the request | 10 |
| the check of the names in the manifest | 7 |
| the Host header | 5 |
| the method | 4 |
| the overwriting | it does not start: `USER_FOLDER_NAME is still in catalog.wasm` |
| capitals and small letters are the same | 12 |
| the length stays | 20 |
| the look for the user name | 3 |
| that a hit does not print the name | 3 |
| that messages do not have it | 5 |
| the end after the lifetime | 2 |
| that open connections are closed too | 1 |
| 30 minutes, 31 instead | 1 |

The command itself, with a lifetime of 3 seconds in a copy, ended by itself with exit 0.

## The phone view

Chrome without a window, 360 x 640, touch on, the package from `serve-lan.mjs` itself: the page "Touch" opens by itself and a drag moves the list from row 1 to row 3. So the overwritten bytes do no harm. Also seen there: the menu opens during the hold and stays, its item changes the text at the top, the page moves by a drag on a line of text, and a pinch on the number 2 enlarges it, without a zoom of the browser's page. Nothing was refused, and the console had no error.

It was done once more under a made-up host name that leads to 127.0.0.1. There the page is no secure context, as on the phone, and it works the same.

## Two fingers

| Test | Result |
| --- | --- |
| Browser packets, `two_touch_packets_zoom_a_scroll_viewer` | pass |
| Chrome, `routing`, 8 layouts: both captured, none refused, both released, no zoom of the page | pass |
| Windows, two injected contacts | **SKIPPED**: `touch: InjectSyntheticPointerInput failed: Access is denied. (os error 5)` |

The desktop session of this PC was disconnected. So the Windows case compiles, and its rules were tried with made-up events, but no injected finger has gone through it. It has to run once in a connected session: `cargo test -p uno-host-win32 --test pointer_injection -- --nocapture` must print no `SKIPPED:`. The window still takes no focus.

The tests were green at once, because the hosts did it already. That they can fail was shown with faults put in:

- Packets: both fingers with one id, or `ZoomMode` Disabled: the zoom stays 1. The cancel left out: the next single finger zooms. The centre of the fingers moves: the point is at 80.4 instead of 75.
- Chrome, with the browser's own gestures allowed: its page zooms to 4.
- The rules of the Windows case: one id for both, a release that is missing, a contact after the release, and no time with both down.

## Checks

On `4a946e62`, the last commit that changes a test or a tool:

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 327 results, 6258 passed, 0 failed, 1 ignored. One of the passed is the Windows injection, which printed SKIPPED |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate`, `size-report --check` | exit 0 each |
| `cargo xtask image-diff --all` | 83 goldens, 0 failed |
| `cargo test -p uno-theme-fluent --features compiled` | 506 passed, 0 failed |
| `cargo test -p catalog --features compiled` | 112 passed, 0 failed |
| `cargo test -p catalog --features touch-page --test touch_page` | 3 passed, 0 failed |
| `build.ps1`, modes Adapter, Release, Touch | `ADAPTER_SMOKE_OK`, `PACKAGE_OK` twice |
| `TouchPageRoot` in catalog.wasm | not in Release, in Touch |
| `serve-lan.mjs --check` | `SERVE_LAN_OK 103 cases` |
| `test.mjs input-fonts --case routing` | `INPUT-FONTS_OK assertions=215`, before 183 |
| `cargo xtask size` | 6982144 of 7119974 bytes, before and after |
| `Cargo.lock`, goldens, policies, size budget, `input.js`, `src/input.rs` | no change against `bad79130` |

In `build.ps1` only the two lists of allowed names changed; all else is added.

## Deviations from Plan

1. **The look for the name of the user folder runs at every start,** not only in `--check`. Otherwise a build of another day could give the name out.
2. **`%5C` before the name counts as the beginning of a word.** Without that an encoded path would pass.
3. **The check against diagnostic exports stands in a line of its own for `Touch`,** because the line of Release must not change.
4. **`deferred-items.md` has a new row,** for the finding below.

5. **Task 1 is one commit.** The red run was made before it and is above; a commit with an open file server was not made.
6. **One sentence in the header of `input-fonts.mjs` was reworded** to name the new case. All else there is added, in `routing`.

The line "the first 10 pixels of a drag do not count" in the owner's list comes from 13-09: its test of the list expects the same.

## Findings

- **A dragged row stays highlighted.** After a list is dragged, the row where the drag began stays light grey until the next drag. A start of a pan raises only PointerCanceled, and list items end their look at PointerExited and PointerCaptureLost, as in WinUI (read, not tried). Not repaired, because it is in the core. The owner will see it, so the list names it under "Known" as a fault that is written down. To decide: keep that line, drop it so that the owner judges for themselves, or repair it before the check.
- **The hidden text field has the focus from the start** and not only after a press. Whether the keyboard of a phone opens is still not known; the list asks for it.

## Not checked

- A real finger, a real phone, and a phone in the network. The server ran on 127.0.0.1 only.
- The commands of the list that need the owner's device: `ipconfig`, the server on the address of the network, `adb`. The window of `cargo run ... --page Touch --gl` was not opened, to take no focus; its release build was made and drew the page without a window. All other commands of the list were run as they stand there.
- macOS, Linux and arm64: only CI can show it.

## For the merge

Phases 14 and 28 change `build.ps1`, and phase 14 `input-fonts.mjs`. Keep both sides, then run the modes Adapter, Release and Touch, and `routing`. After a change of `index.html`, `input.js` or the page, `serve-lan.mjs --check` needs a new package first.

## The output of --check

With the package of `4a946e62`. It has no path of the PC in it.

```text
PASS address "127.0.0.1" is allowed
PASS address "10.0.0.1" is allowed
PASS address "172.16.0.1" is allowed
PASS address "172.31.255.254" is allowed
PASS address "192.168.0.1" is allowed
PASS address "0.0.0.0" is refused
PASS address "::" is refused
PASS address "::1" is refused
PASS address "169.254.1.1" is refused
PASS address "172.15.0.1" is refused
PASS address "172.32.0.1" is refused
PASS address "192.169.0.1" is refused
PASS address "11.0.0.1" is refused
PASS address "100.64.0.1" is refused
PASS address "8.8.8.8" is refused
PASS address "010.0.0.1" is refused
PASS address "10.0.0" is refused
PASS address "10.0.0.1.example.com" is refused
PASS address "::ffff:10.0.0.1" is refused
PASS address "167772161" is refused
PASS address "localhost" is refused
PASS address "" is refused
PASS address none is refused
PASS the home folder with /, as it is, is overwritten and the length stays
PASS the home folder with /, in capitals, is overwritten and the length stays
PASS the home folder with /, in small letters, is overwritten and the length stays
PASS the home folder with \, as it is, is overwritten and the length stays
PASS the home folder with \, in capitals, is overwritten and the length stays
PASS the home folder with \, in small letters, is overwritten and the length stays
PASS the home folder with doubled \, as it is, is overwritten and the length stays
PASS the home folder with doubled \, in capitals, is overwritten and the length stays
PASS the home folder with doubled \, in small letters, is overwritten and the length stays
PASS the folder of the repository with /, as it is, is overwritten and the length stays
PASS the folder of the repository with /, in capitals, is overwritten and the length stays
PASS the folder of the repository with /, in small letters, is overwritten and the length stays
PASS the folder of the repository with \, as it is, is overwritten and the length stays
PASS the folder of the repository with \, in capitals, is overwritten and the length stays
PASS the folder of the repository with \, in small letters, is overwritten and the length stays
PASS the folder of the repository with doubled \, as it is, is overwritten and the length stays
PASS the folder of the repository with doubled \, in capitals, is overwritten and the length stays
PASS the folder of the repository with doubled \, in small letters, is overwritten and the length stays
PASS the name of the user folder in another form stops the server, and is not printed
PASS the name of the user folder in another form stops the server, and is not printed
PASS the name of the user folder in another form stops the server, and is not printed
PASS a longer word with that name in it does not stop it
PASS a manifest that lists "../secret.txt" stops the server
PASS a manifest that lists "folder/secret.txt" stops the server
PASS a manifest that lists "folder\secret.txt" stops the server
PASS a manifest that lists ".." stops the server
PASS a manifest that lists "manifest.json" stops the server
PASS a manifest that lists "Manifest.JSON" stops the server
PASS a manifest that lists "" stops the server
PASS the lifetime is 30 minutes
PASS GET / gives the page
PASS GET /index.html gives the page
PASS GET /?a=b gives the page
PASS HEAD / gives no body
PASS GET /manifest.json gives 404
PASS GET /unlisted.txt gives 404
PASS GET /nothing.txt gives 404
PASS GET /../secret.txt gives 404
PASS GET /%2e%2e/secret.txt gives 404
PASS GET /..%2fsecret.txt gives 404
PASS GET /..%5csecret.txt gives 404
PASS GET /folder/../../secret.txt gives 404
PASS GET /folder gives 404
PASS GET /folder/ gives 404
PASS GET /folder/secret.txt gives 404
PASS GET //secret.txt gives 404
PASS GET /% gives 404
PASS GET /index%2ehtml gives 404
PASS GET http://127.0.0.1:PORT/ gives 404
PASS POST / gives 405
PASS PUT / gives 405
PASS DELETE / gives 405
PASS OPTIONS / gives 405
PASS Host example.com gives 421
PASS Host example.com:PORT gives 421
PASS Host 127.0.0.1 gives 421
PASS Host 127.0.0.1:OTHER gives 421
PASS Host localhost:PORT gives 421
PASS a connection from 8.8.8.8 is closed
PASS a connection from undefined is closed
PASS a connection from 10.0.0.1 is kept
PASS /catalog.data comes with its length, 0 bytes are an x now and all others as they were
PASS /catalog.data has no path of this PC
PASS /catalog.js comes with its length, 171 bytes are an x now and all others as they were
PASS /catalog.js has no path of this PC
PASS /catalog.wasm comes with its length, 2856 bytes are an x now and all others as they were
PASS /catalog.wasm has no path of this PC
PASS /index.html comes with its length, 0 bytes are an x now and all others as they were
PASS /index.html has no path of this PC
PASS /input.js comes with its length, 0 bytes are an x now and all others as they were
PASS /input.js has no path of this PC
PASS /NOTICES.txt comes with its length, 0 bytes are an x now and all others as they were
PASS /NOTICES.txt has no path of this PC
PASS /pump.js comes with its length, 0 bytes are an x now and all others as they were
PASS /pump.js has no path of this PC
PASS /surface.js comes with its length, 0 bytes are an x now and all others as they were
PASS /surface.js has no path of this PC
PASS /manifest.json of the package gives 404
PASS after its lifetime of one second all connections are closed
PASS and the port does not answer any more
SERVE_LAN_OK 103 cases
```

## Self-Check: PASSED

The files are there, the commits are in the branch, no stub is in them, and the numbers were read from the logs of the runs.

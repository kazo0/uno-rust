---
phase: quick-261220-q0d
plan: 01
subsystem: textblock
tags: [selection, focus, context-menu]
plan_head_before: c3020c1fae0fd72c26a1699879ced0de18301486
completed: 2026-12-20
status: complete
---

# Preserve focus moved by TextBlock SelectionChanged

The original test from `ad8b7e93` expected the sibling's public FocusState to equal the request. On `c3020c1f` including touch selection `36c420e7`, the exact case failed at text_input.rs line 4411 (previously 4176) with actual Pointer and expected Programmatic.

## Evidence

Read the pinned Git objects directly. The context menu test sends mouse down and up on Select All. The accelerator identifies the command button without sending a key.

- WinUI `14364e6c301e881c5e2b6b9c39503343c66e53eb` records Mouse in `src/dxaml/xcp/components/ContentRoot/PointerInputProcessor.cpp` line 236. In `src/dxaml/xcp/core/dll/focusmgr.cpp`, lines 1837–1838 compute both states, 2001 retains the request and 2043 updates the UIElement with the coerced state. Lines 3204–3210 and 3226–3247 map Programmatic with Mouse to Pointer through the default branch.
- Uno `2644c82a6f5ab02a9693c756fb7183c38c9b3217` records Mouse in `src/Uno.UI/UI/Xaml/Internal/InputManager.Pointers.Managed.cs` lines 222–227. In `src/Uno.UI/UI/Xaml/Input/FocusManager.mux.cs`, lines 1698–1699, 1835 and 1876 separate the request from the element state. Lines 2947–2954 and 2970–2991 return Pointer for Mouse.
- Phase 08-60 commit `d9dde74e` replaced the pass-through coercion in `focus_manager.rs`. The existing `programmatic_focus_reports_request_but_presents_last_input_device` test separately verifies the requested event state and the displayed state for each supported input device.

## Change

`b00cf4b1` keeps the handler's Programmatic request. After the dispatcher drains, the test now requires the root's focused object to be the sibling button, its state to be Pointer and the TextBlock to be Unfocused. It still checks the full selected text and the absence of highlight in all ten rendered slices. Production code is unchanged.

## Verification

Used the private `target/q0d` directory with two jobs, incremental compilation and debug information disabled, and the supplied Windows SkiaSharp 4.159.0 library.

- `cargo build --locked -p uno-element` passed.
- `cargo test --locked -p uno-element --test text_input text_block_menu_respects_focus_moved_by_selection_changed -- --exact` failed before and passed after the change.
- `cargo test --locked -p uno-element --test text_input --test focus --test focus_async --test focus_visuals --test keyboard --test access_keys` passed all 286 tests (171, 45, 12, 19, 15 and 24 respectively), with none ignored.
- `cargo clippy --locked -p uno-element --all-targets -- -D warnings` passed.
- The parent handles the workspace build. This run covered native Windows only.

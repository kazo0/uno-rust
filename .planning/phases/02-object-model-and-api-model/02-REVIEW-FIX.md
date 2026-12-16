---
phase: 02-object-model-and-api-model
fixed_at: 2026-12-16T00:00:00Z
review_path: .planning/phases/02-object-model-and-api-model/02-REVIEW.md
iteration: 1
findings_in_scope: 3
fixed: 3
skipped: 0
status: all_fixed
---

# Phase 02: Code Review Fix Report

**Fixed at:** 2026-12-16
**Source review:** `.planning/phases/02-object-model-and-api-model/02-REVIEW.md`
**Iteration:** 1

**Summary:**
- Findings in scope: 3 (1 critical, 2 warnings)
- Fixed: 3
- Skipped: 0

Out-of-scope findings (IN-01..IN-04, including the two necessity findings) remain open in `02-REVIEW.md`.

## Fixed Issues

### CR-01: Handle 0 aliases the first issued handle, so a null handle mutates or releases the first live object

**Files modified:** `crates/uno-capi/src/handles.rs`, `crates/uno-capi/tests/capi.rs`
**Commit:** 5cba5de
**Applied fix:** `key_of` now returns `Result<DefaultKey, i32>` and rejects `handle == 0` and any handle that does not round-trip through `KeyData::as_ffi()` with `UNO_ERR_STALE_HANDLE`. `get`/`remove` propagate the error; `push_token`/`remove_token`/`post_release` treat it as a no-op. Added `null_handle_is_stale_and_leaves_first_object_alive` covering `uno_release(0)`, `uno_post_release(0)`, an even-version forged handle, and confirming the live object is unchanged.

### WR-01: Per-thread handle table is a `SecondaryMap` sized by the process-wide slot high-water mark

**Files modified:** `crates/uno-capi/src/handles.rs`
**Commit:** 588aca6
**Applied fix:** Replaced `SecondaryMap<DefaultKey, HandleEntry>` with `SparseSecondaryMap<DefaultKey, HandleEntry>` so each thread's table is proportional to its own live handles.

### WR-02: RichTextBlock is mapped for only one of the eight text-formatting family slots

**Files modified:** `crates/uno-props/src/text_formatting.rs`
**Commit:** f9c04ba
**Applied fix:** Added `PROP_RICHTEXTBLOCK_{CHARACTERSPACING,FONTFAMILY,FONTSIZE,FONTSTRETCH,FONTSTYLE,FONTWEIGHT,FOREGROUND}` to `family_of` and an `is_rich_text_block` arm before `is_control` in each of the seven `corresponding_property` matches. Added `rich_text_block_resolves_all_family_properties` covering all eight families in both directions.

## Verification

Tests ran in the isolated worktree (`X:/src/uno-rust/.claude/worktrees/rf-02-184-1797436157`, branch `gsd-reviewfix/02-184`), not the main checkout.
- `cargo test -p uno-capi` — 13 + 4 tests passed (after CR-01 and again after WR-01).
- `cargo test -p uno-props` — all tests passed, including the new `rich_text_block_resolves_all_family_properties`.
- `cargo test --workspace` — all test binaries passed, 0 failed.

---

_Fixed: 2026-12-16_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_

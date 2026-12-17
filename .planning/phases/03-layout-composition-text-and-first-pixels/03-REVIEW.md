---
phase: 03-layout-composition-text-and-first-pixels
reviewed: 2026-12-17T00:00:00Z
depth: standard
files_reviewed: 3
files_reviewed_list:
  - tools/xtask/src/image_diff.rs
  - image-diff-policy-gl.toml
  - crates/uno-host-win32/README.md
findings:
  critical: 0
  warning: 2
  info: 4
  total: 6
  necessity: 0
status: issues_found
---

# Phase 03: Code Review Report (plan 03-30, GL image-diff tolerance)

**Reviewed:** 2026-12-17T00:00:00Z
**Depth:** standard
**Files Reviewed:** 3
**Status:** issues_found

## Summary

Scope: the diff since `00c697c`. It adds `--policy <file>` to `cargo xtask image-diff`, a frozen GPU tolerance file (`image-diff-policy-gl.toml`, T=6, F=0.0007), and the GL-vs-headless measurements in the `uno-host-win32` README.

I re-added every histogram in the policy header and the README. All of them sum to the stated `compared` totals (70,236 and 157,932). The T=4/5/6/7/16 differing counts match the histogram tails, and T=6 / F=0.0007 follows from the plan's stated rule (0.000342 x 2 = 0.000683, rounded up to 0.0007). The numbers hold up.

The weaknesses are in the tool, not the numbers:
- `--all` silently ignores `--policy`.
- The PASS/FAIL line does not record which policy file produced it, so a pass logged as evidence cannot be traced to the frozen tolerance.

No critical issues.

## Narrative Findings (AI reviewer)

## Warnings

### WR-01: `--all` silently ignores `--policy` (and any other argument)

**File:** `tools/xtask/src/image_diff.rs:88-91`
**Issue:** When `args[0] == "--all"`, the code always loads `image-diff-policy.toml` and only looks for `--measure` in the rest of the arguments. `cargo xtask image-diff --all --policy image-diff-policy-gl.toml` runs with the CPU tolerance and gives no warning. `--all --policy` and `--all foo.png` are both accepted and dropped without notice. Pair mode rejects unknown flags (line 101), so the two modes are inconsistent. A user who runs a GL sweep this way gets FAILs under the wrong tolerance and may "fix" them by editing the wrong file. A user who later points `--all` at a looser file thinks it applied when it did not.
**Fix:** Reject anything after `--all` other than `--measure`, or honour `--policy` there too:
```rust
if args.first().map(String::as_str) == Some("--all") {
    if let Some(bad) = args[1..].iter().find(|a| *a != "--measure") {
        return Err(format!("`--all` accepts only `--measure`, got `{bad}`"));
    }
    let policy = load_policy_file(&root.join(POLICY_FILE))?;
    return all(root, policy, args.len() > 1);
}
```

### WR-02: The result line does not name the policy file, and any file is accepted

**File:** `tools/xtask/src/image_diff.rs:97-99, 105-107, 168-177`
**Issue:** `--policy` accepts any path, and the `IMAGE-DIFF ... T=.. F=.. RESULT=PASS` line prints only T and F, not the file they came from. The "frozen, needs a recorded re-baseline" guarantee in `image-diff-policy-gl.toml:6-9` therefore depends entirely on whoever pastes the output. A pass under an ad-hoc `--policy loose.toml` (exactly what the new test does at line 858) looks the same in a SUMMARY as a pass under the frozen GL file, apart from the T/F numbers. Nothing ties the GL policy to GL captures either, so a software capture can be "passed" with the looser GPU tolerance. This weakens T-03-27-style tamper detection (tolerance widened to make a candidate pass) for the new path.
**Fix:** At minimum, put the policy path in the summary line, for example `policy=image-diff-policy-gl.toml`, and pass the resolved path into `diff_pair`. Optionally, restrict `--policy` to the two checked-in policy files (or files matching `image-diff-policy*.toml` at the repo root) so an untracked file cannot produce an evidence-grade PASS.

## Info

### IN-01: The policy header lists two GPUs but not which one rendered

**File:** `image-diff-policy-gl.toml:11-13` (also `crates/uno-host-win32/README.md:109-112`)
**Issue:** The measuring machine is an Optimus laptop (Intel Iris Xe and RTX 3050 Ti). The header lists both drivers but does not say which adapter the WGL context ran on (`GL_RENDERER`). Ganesh AA and texture-sampling noise is adapter-specific, so a future re-baseline cannot reproduce the measurement or tell whether a regression comes from an adapter switch.
**Fix:** Record the `GL_RENDERER`/`GL_VENDOR` strings the capture reported, and log them from the host when `--gl` is active.

### IN-02: The frozen tolerance rests on one capture per scale

**File:** `image-diff-policy-gl.toml:16-33`
**Issue:** F is "worst measured fraction x 2" from a single run at each scale on one adapter. There is no repeat run to show run-to-run stability, and no second GPU vendor. The x2 margin is therefore untested against driver or adapter variance, while the header asks future changes to carry a recorded re-baseline. Expect the first different machine to force one.
**Fix:** Add two or three repeat measurements (or a second adapter, such as the NVIDIA GPU forced through the Optimus profile) to the header before more evidence relies on this file.

### IN-03: `load_policy` silently takes the last value when a key is duplicated

**File:** `tools/xtask/src/image_diff.rs:423-442`
**Issue:** The file is named `.toml` but is parsed line by line. A duplicated `channel_threshold`/`max_diff_fraction` (for example, a re-baseline that appends new values below the old ones) is accepted, and the last value wins. Real TOML would reject it. TOML syntax such as quoted values or `[section]` headers is also ignored or rejected unpredictably.
**Fix:** Return an error when `t`/`f` is already `Some`, for example `if t.replace(v).is_some() { return Err("duplicate channel_threshold") }`.

### IN-04: The README says "This machine" right after describing a different machine

**File:** `crates/uno-host-win32/README.md:132-134`
**Issue:** "This machine's RDP session exposes only Microsoft GDI Generic OpenGL 1.1" directly follows the physical-GPU-machine paragraph. A reader will take it to mean the Lenovo GPU laptop, but it presumably means the RDP dev box from the "Software vs headless" section (line 99).
**Fix:** Name it: "The RDP dev machine (see Software vs headless) exposes only ...".

---

_Reviewed: 2026-12-17T00:00:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

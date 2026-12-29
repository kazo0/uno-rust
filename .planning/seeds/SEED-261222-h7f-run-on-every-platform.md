---
id: SEED-261222-h7f
status: implemented
planted: 2026-12-22
planted_during: Phase 10 (WebAssembly Host)
trigger_when: when Phase 10 is complete and the next milestone is planned
scope: large
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: dormant
---

# SEED-261222-h7f: Next milestone - run on every platform (Linux, macOS, Android, iOS hosts) before the C# projection

## Why This Matters

The core already runs on Windows desktop and in the browser, but no phase exists for the other platforms. C# apps on all five platforms need these hosts anyway, so the hosts come first.

Owner decisions, 2026-12-22 ("Yes to everything"):

1. Platform hosts come before the C# projection (PROJ-01). PROJECT.md still calls the projection milestone two.
2. Screen reader support (A11Y-03, platform accessibility bridges) is in scope for this milestone.
3. A Mac, an iPhone and an Android phone are available for testing.

## When to Surface

**Trigger:** when Phase 10 is complete and the next milestone is planned with `/gsd:new-milestone`. Do not start it earlier.

## Scope Estimate

**Large** - a full milestone, about five phases. Proposed order, not yet separately confirmed by the owner:

1. Shared desktop layer split out of `uno-host-win32`
2. Linux host (X11/Wayland)
3. macOS host (Metal)
4. Android host (touch, on-screen keyboard, app lifecycle)
5. iOS host

Run short Android and iOS spikes at the start: neither has been tried.

## Breadcrumbs

- `.planning/REQUIREMENTS.md` v2: APP-07 (Android), APP-08 (iOS), APP-09 (Linux), TREE-11 (IME), A11Y-03, PROJ-01. macOS has no requirement yet and needs one.
- `.planning/PROJECT.md` "Platform order" lists Android / iOS / Linux; it needs updating to match these decisions.
- `.planning/milestones/v1.0-research/SUMMARY.md` "Later: Android, iOS, Linux Hosts, then Milestone Two (C# Projection)"
- `.planning/milestones/v1.0-research/STACK.md` windowing and hosting tables
- `crates/uno-host-win32`, `crates/uno-host`, `crates/uno-host-wasm`

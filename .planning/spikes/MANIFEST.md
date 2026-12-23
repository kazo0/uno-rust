# Spike Manifest

## Ideas

### ios-host
Can the real Fluent catalog build and run on iOS, first in the simulator, then on a connected iPhone? Asked for on 2026-12-22 as the iOS part of the next milestone, "run on every platform".

**Requirements:**
- Core changes stay out of the core while Phase 10 runs elsewhere; they are kept as patch files here.
- Signing uses an existing certificate and profile. Nothing in the Apple account changes without asking.

## Spikes

| # | Idea | Name | Type | Validates | Verdict | Tags |
|---|------|------|------|-----------|---------|------|
| 001 | ios-host | ios-core-headless | standard | Given the untouched core, when built for iOS on stable Rust, then every catalog page renders in an iOS process | VALIDATED | ios, skia, tls |
| 002 | ios-host | ios-uikit-host | comparison (CPU / Metal) | Given a UIKit host, when touched, rotated and backgrounded in the simulator, then the catalog responds and survives | VALIDATED | ios, uikit, metal, input |
| 003 | ios-host | ios-device | standard | Given a signed build, when used on an iPhone 14, then it runs, and its real frame rate is known | VALIDATED, heavy pages below 60 fps when scrolling | ios, device, performance, signing |

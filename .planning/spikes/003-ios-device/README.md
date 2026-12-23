---
spike: 003
idea: ios-host
name: ios-device
type: standard
validates: "Given a signed build, when used on an iPhone 14, then it runs, and its real frame rate is known"
verdict: VALIDATED
related: [001, 002]
tags: [ios, device, performance, signing]
---

# Spike 003: iPhone 14, iOS 26.6.1

## What This Validates
The Metal build from 002 on a real phone with a 60 Hz screen. All startup, page-change and memory numbers are for the default release profile with the XAML loader running on the phone, not the catalog's `compiled` pages.

## How to Run
Build and sign with 002's scripts, then:
```sh
xcrun devicectl device install app --device <udid> UnoSpike.app
xcrun devicectl device process launch --console --terminate-existing --device <udid> dev.unorust.spike -- -bench 1 -land 1
```
Signing used an existing wildcard development profile that already listed the phone, by hand with `codesign`. No Apple account access, no new App ID, certificate or profile.

## Results
Runs on stable Rust. First frame about 0.5 s after launch. Memory 124 MB at start, 292 MB after all pages (CPU benchmark: 277 MB).

Frame rate is from the display's own presentation times. "Scrolling" is a simulated drag in landscape; the runs were on USB power. Gaps over 250 ms are left out as pauses, which hides one 280 ms stall in RangeProgress landscape.

| Page | Portrait, redraw only | Landscape, scrolling | One unchanged frame, landscape (CPU + GPU) |
|---|---|---|---|
| Buttons | 60.0 fps | 59.5 (nothing to scroll) | 11.3 ms |
| Toggles | 59.5 | 55.0 | 15.0 ms |
| RangeProgress | 60.0 | 57.0 | 11.0 ms |
| TextInput | 55.0 | 51.6 | 16.7 ms |
| Lists | 59.6 | **28.1** | 16.7 ms |
| Dropdowns | 60.0 | 58.1 | 11.4 ms |
| FlyoutsDialogs | 60.0 | 60.0 (nothing to scroll) | 9.5 ms |
| CommandsLayout | 57.8 | 51.6 | 16.9 ms |
| NavigationView | 60.0 | **39.5** | 17.9 ms |
| TabView | 60.0 | 60.0 (nothing to scroll) | 12.8 ms |
| Settings | 60.0 | 58.1 | 10.5 ms |

The portrait column is a best case. In the hand test the same pages cost more CPU per frame (median): Lists 14.4 ms against 9.4, Toggles 11.9 against 8.3, Settings 7.8 against 4.9. Those sessions had opened the menu, and some had rotated; which one matters was not found out.

Page changes stall: windows with a page change contain one draw of about 100-480 ms (`tour-metal.log`, `hand-test.log`). That is a lower bound, because the page's XAML loads before the timed draw.

About 80-90% of an unchanged frame is the core's layout and snapshot step on the CPU; submitting and running the GPU work takes 2-3 ms. A 4 s simulator profile of a scrolling page puts most CPU samples in metadata lookups (`type_info`, `property_info`, `is_assignable_from`) made while syncing every element each frame.

By hand (the owner): `evidence/hand-test.log` shows the menu, page changes, taps on switches and tabs, slider drags, rotation both ways, and the app back on the same page after 4 s, 11 s and 12 min away. The owner also reports that the Dark theme and landscape scrolling worked; the log has no theme state and shows one vertical drag in landscape but no scroll offset. The log has three fresh starts, which the owner says were them swiping the app away; the phone's crash logs were not read.

## Not tested
Typing and the on-screen keyboard, clipboard, two fingers, dialogs and menus on the phone, iPad, older or 120 Hz phones, low memory, battery and heat, VoiceOver, system dark mode and text size, system fonts, App Store packaging and size, a debug build.

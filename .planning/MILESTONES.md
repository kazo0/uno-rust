# Milestones

## v1.0 Rust core on Windows and the web (Shipped: 2026-12-29)

**Delivered:** A Rust core that follows WinUI's object model and draws the same control catalog, with the real Fluent
theme, in a Windows window and in the browser.

**Phases:** 1-11, 293 plans, 504 tasks, and 55 quick tasks
**Time:** 16 days, 2026-12-14 to 2026-12-29, about 2,500 commits
**Code:** about 213,000 lines of Rust in the crates' `src`, 652,000 with tests, tools and generated code
**Tests:** 5,914 passed, 0 failed, 1 ignored; with the compiled theme 606 passed, 0 failed (at `25829921`)

**Key accomplishments:**

- WinUI's property system, trees, events, layout, styling and templates in Rust, with a C ABI and an API model with stable ids.
- Drawing through one `libSkiaSharp`, text that matches HarfBuzz and ICU, and references made with Uno itself.
- All Tier 1 and Tier 2 controls, NavigationView and TabView, each with its upstream tests and automation peer.
- The Fluent theme used as XAML data, by a loader at run time or by a compiler at build time that links only what is used.
- The same core and catalog in the browser, without threads, and the same library linked into a .NET app in CI.
- Pull requests that must name a plan, and size, image and port-status checks in CI.

**Closed as:** `override_closeout`, by the owner on 2026-12-29. All phases were verified again on that day.

- Passed: 1, 2, 6, 9.
- Need a person: 3, 10, 11.
- Have gaps: 4, 5, 7, 8. The first phase of v2 closes them.

Known verification overrides: 121 newly acknowledged, 0 carried forward from a prior close (see STATE.md, Deferred
Items). 45 of them are marked in their files. The other 76 are rows of tables in `deferred-items.md` files, which the
audit cannot mark, so it will list them again.

### Known Gaps

Seven requirements are shipped only in part: ANIM-03, TREE-06, LAYT-05, CTRL-01, CTRL-02, APP-03 and XAML-03. What is
missing is at the end of [v1.0-REQUIREMENTS.md](milestones/v1.0-REQUIREMENTS.md). The full list of open bugs, gaps and
hands-on checks is [v1.0-CARRYOVER.md](research/v1.0-CARRYOVER.md).

**Archive:** [roadmap](milestones/v1.0-ROADMAP.md), [requirements](milestones/v1.0-REQUIREMENTS.md),
[audit](milestones/v1.0-MILESTONE-AUDIT.md), phases in `milestones/v1.0-phases/`

---

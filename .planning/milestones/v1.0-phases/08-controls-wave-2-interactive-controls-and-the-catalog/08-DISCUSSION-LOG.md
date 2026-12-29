# Phase 8: Controls Wave 2 - Interactive Controls and the Catalog - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-18
**Phase:** 8-Controls Wave 2 - Interactive Controls and the Catalog
**Areas discussed:** Catalog app shape

---

## Area selection

| Option | Description | Selected |
|--------|-------------|----------|
| Text input core | TextBox/PasswordBox/NumberBox/AutoSuggestBox source of truth and shared editing model with UTF-16 index bridge | |
| Catalog app shape | Where/how the Skia Desktop catalog is built, XAML pages vs code-built, shell, state display, theme/text-scale controls | ✓ |
| A11Y-02 scope | OS UIA/Win32 bridge vs peer-tree + keyboard-only verification; high-contrast and text-scaling plumbing | |
| Golden images | Reference render source, matrix, locations, tolerance policy | |

**User's choice:** Catalog app shape only; the other three areas left undiscussed (recorded as open in CONTEXT.md).

---

## Catalog app shape

### Q1: How should the control catalog be built?

| Option | Description | Selected |
|--------|-------------|----------|
| Rust app + XAML pages | New Rust app in apps/catalog on the winit/Win32 host; pages are XAML loaded by the Phase 6 runtime loader with embedded Fluent theme; headless host mounts the same pages for goldens; Phase 9 compiler and Phase 10 WASM consume the same pages | ✓ |
| Rust app, code-built pages | Pages built with the Rust API, no XAML files | |
| XAML catalog + code test scenes | One XAML catalog plus code-built scenes for state/input tests | |

**User's choice:** Rust app + XAML pages
**Notes:** Matches Phase 9 SC1/SC4 (loader vs compiled catalog) and Phase 10 SC3 (same catalog in the browser).

### Q2: What shell should the catalog use to move between pages?

| Option | Description | Selected |
|--------|-------------|----------|
| NavigationView + Frame/Page | Catalog root is a NavigationView hosting a Frame navigating to Page subclasses — WinUI Gallery layout; dogfoods NavigationView (08-08) and Frame/Page (APP-02) | ✓ |
| ListBox sidebar + Frame/Page | Simple code-built sidebar; keeps catalog unblocked until NavigationView lands | |
| TabView shell | Top-level TabView with one tab per control | |

**User's choice:** NavigationView + Frame/Page

### Q3: How should catalog pages show hover, press, focus, disabled and checked states?

| Option | Description | Selected |
|--------|-------------|----------|
| Markup states + synthetic input | Pages lay out persistent states in markup (checked, disabled, expanded, error, empty, long text); golden runner synthesises hover/press/focus through the Phase 5 headless input helper; no special catalog modes | ✓ |
| Catalog state-override mode | Catalog flag forces every control into one visual state for deterministic captures | |
| Default look only | Pages show default appearance only; transient states covered by tests | |

**User's choice:** Markup states + synthetic input

### Q4: How should the catalog expose theme (Light/Dark/HighContrast) and text scaling for the SC2 pass?

| Option | Description | Selected |
|--------|-------------|----------|
| Catalog settings controls | Shell settings area switches Light/Dark/HighContrast and text scale 100%/150%/200%, wired to the same host-supplied settings the Win32 host reads from UISettings; golden runner sets the same values programmatically | ✓ |
| Host settings only | Theme/text scale only from host/OS settings and CLI flags | |
| Keyboard shortcuts only | Shortcuts flip theme and scale, no visible controls | |

**User's choice:** Catalog settings controls

### Check

| Option | Description | Selected |
|--------|-------------|----------|
| More questions | Ask more about the catalog app shape | |
| I'm ready for context | Move on and write CONTEXT.md (no other areas selected) | ✓ |

**User's choice:** I'm ready for context

---

## Claude's Discretion

- Text input core, A11Y-02 scope and golden-image details were not discussed; research/planning should propose and flag owner decisions where behaviour or a contract is locked.
- Crate/module layout, catalog XAML page location and embedding, test file selection and plan order, and retrofit-vs-extend choices for partial types.

## Deferred Ideas

None — discussion stayed within phase scope.

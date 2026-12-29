# Phase 6: XAML Loader, Fluent Theme and Readiness Gate - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-17
**Phase:** 6-XAML Loader, Fluent Theme and Readiness Gate
**Areas discussed:** Theme corpus delivery, App & Windows.* subset

---

## Theme corpus delivery

### How should the Fluent theme XAML reach the runtime loader in Phase 6?

| Option | Description | Selected |
|--------|-------------|----------|
| Embed in binary | Ship Fluent XAML in the crate (include_str!/build-script bundle); Phase 9 by-use linking replaces | ✓ |
| Host asset files | ms-appx:/// asset loader reads from disk / WASM VFS | |
| Subset embedded + test-only corpus | Embed tokens + Button only; parse full corpus from X:\src\uno in tests | |

**User's choice:** Embed in binary
**Notes:** —

### Which Fluent theme XAML is the corpus to ship and parse?

| Option | Description | Selected |
|--------|-------------|----------|
| Uno FluentTheme corpus | Uno's src/Uno.UI.FluentTheme (115 XAML files); WinUI generic.xaml is reference on disagreement | ✓ |
| WinUI generic.xaml at pin | WinUI's themes/generic.xaml + CommonStyles at 14364e6c | |
| Both | Ship Uno's, also parse WinUI's as a corpus target | |

**User's choice:** Uno FluentTheme corpus
**Notes:** —

### How should the embedded Fluent corpus be wired into the binary and the ms-appx:// resolver?

| Option | Description | Selected |
|--------|-------------|----------|
| Build-script static table | Build script walks vendored Themes dir, embeds &'static str per file, path→content table | ✓ |
| Hand-written include_str! list | Hand-list each include_str! in a module | |
| Pre-flattened bundle | Build-time flatten into one merged dictionary resource | |

**User's choice:** Build-script static table
**Notes:** —

### How should the corpus unknown report be gated?

| Option | Description | Selected |
|--------|-------------|----------|
| Checked-in baseline allowlist | xtask ranked report + baseline file; CI fails on new unknown or stale entry | ✓ |
| Rule-based v2 classification | Classify by v2 control list, no baseline file | |
| Count-only ratchet | Only total unknown count may not grow | |

**User's choice:** Checked-in baseline allowlist
**Notes:** —

---

## App & Windows.* subset

### What shape should application launch take?

| Option | Description | Selected |
|--------|-------------|----------|
| WinUI subclass shape | App supplies Application subclass (Rust vtable / foreign class); Application.Start → OnLaunched → Window | ✓ |
| Rust App trait | launch(app) primary entry, ABI subclass path separate | |
| Builder callback | launch(|app| { ... }) builder handle | |

**User's choice:** WinUI subclass shape
**Notes:** —

### How should the launched Application relate to the host's window?

| Option | Description | Selected |
|--------|-------------|----------|
| Window owned by core, host adapts | Core owns Window; Win32 binds HWND, headless binds ContentRoot | ✓ |
| Host owns the window | Core produces root element; each host owns its window | |
| App creates Window in OnLaunched | App creates Window, hands to host-agnostic window manager | |

**User's choice:** Window owned by core, host adapts
**Notes:** —

### Where should the boundary sit between core-owned Windows.* logic and host-supplied platform services?

| Option | Description | Selected |
|--------|-------------|----------|
| Core logic + host side effects | Core owns DataPackage/Clipboard buffer/ResourceLoader/ApplicationData rules/UISettings; host supplies OS side effects via HostServices; headless fake defaults | ✓ |
| All via host vtable | Every member thin call into host vtable | |
| Data-only in core | Pure-data classes in core; OS-side-effect members NotSupported | |

**User's choice:** Core logic + host side effects
**Notes:** —

### What should typed NotSupported mean for Rust core and C ABI?

| Option | Description | Selected |
|--------|-------------|----------|
| Distinct status code | UNO_ERR_NOT_SUPPORTED + Rust variant; model marks unsupported members; uno_last_error names type.member; test asserts code | ✓ |
| Reuse existing status | Generic invalid-argument/failed with message | |
| Omit from model | Unsupported members absent from API model/header | |

**User's choice:** Distinct status code
**Notes:** —

---

## Claude's Discretion

- XML parser choice (roxmltree vs hand-written) and IR shape — not discussed; dependency needs owner approval before adding.
- Exact member list per Windows.* class, x:Uid/.resw details, x:Load/ElementStub details.
- Readiness gate C ABI shape (metadata provider + callbacks) and CI build of the C test program.
- Crate layout for the XAML loader; ported-test selection and plan order.

## Deferred Ideas

- By-use theme linking and per-control theme units — Phase 9.
- Build-time XAML compiler and x:Bind — Phase 9.
- WASM host asset loading for the corpus — Phase 10.
- Toolkit (49-file) XAML corpus — source not located in the checked-out Uno tree.
- Full high-contrast/accent platform pass — Phase 8 (A11Y-02).

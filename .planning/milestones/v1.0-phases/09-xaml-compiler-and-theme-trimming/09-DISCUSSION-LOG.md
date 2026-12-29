# Phase 9: XAML Compiler and Theme Trimming - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-19
**Phase:** 9-XAML Compiler and Theme Trimming
**Areas discussed:** Compiler integration, x:Bind model, Theme by-use linking, Parity proof

---

## Compiler integration

| Option | Description | Selected |
|--------|-------------|----------|
| Checked-in generated Rust + drift gate | Compiler emits tracked Rust; `cargo xtask xaml-check` fails CI on drift (api-gen pattern) | ✓ |
| build.rs at compile time | build.rs invokes compiler into OUT_DIR | |
| Proc-macro (xaml! include) | Compiles XAML during rustc expansion | |

**User's choice:** Checked-in generated Rust + drift gate (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Page struct + InitializeComponent | One Rust struct per page with x:Name fields, InitializeComponent, event wiring | ✓ |
| Free builder functions | One build_<page>() returning the tree | |
| Struct with builder trait impl | Generated IXamlComponent-style trait | |

**User's choice:** Page struct + InitializeComponent (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| uno-xamlc crate + xtask wrapper | Workspace crate (library + CLI), thin xtask xaml-gen/xaml-check wrappers | ✓ |
| xtask subcommand only | Compiler lives in tools/xtask | |
| Extend uno-xaml crate | Compiler backend inside crates/uno-xaml | |

**User's choice:** uno-xamlc crate + xtask wrapper (Recommended)

**Notes:** None.

---

## x:Bind model

| Option | Description | Selected |
|--------|-------------|----------|
| Code-behind struct fields | Compiled page struct is the x:Bind source; typed accessors; bad path = build error with file/line/column; DataTemplate binds via x:DataType | ✓ |
| Property-system paths at runtime | Compiles to existing property-path binding engine | |
| Hybrid: typed fields + DP fallback | Typed fields plus DependencyProperty paths | |

**User's choice:** Code-behind struct fields (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Bindable trait on the page struct | Generated get/set/subscribe/notify methods mirroring INotifyPropertyChanged | ✓ |
| Reuse uno-binding BindableObject | Back code-behind members with existing BindableObject | |
| Plain fields + explicit change callback registration | User wires notify calls by hand | |

**User's choice:** Bindable trait on the page struct (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Pages + DataTemplates with x:DataType | x:Phase gates phased evaluation per item; ControlTemplates keep TemplateBinding/ThemeResource | ✓ |
| Pages/UserControls only | DataTemplate x:Bind and x:Phase deferred | |
| Everything including ControlTemplates | Also x:Bind inside ControlTemplates | |

**User's choice:** Pages + DataTemplates with x:DataType (Recommended)

**Notes:** None.

---

## Theme by-use linking

| Option | Description | Selected |
|--------|-------------|----------|
| Per-control corpus file unit | Each control's corpus file is a unit; shared token files always included | ✓ |
| Per control type extracted from merged dictionary | Split merged dictionary by target control type | |
| Per key | Every key its own unit | |

**User's choice:** Per-control corpus file unit (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Reachability from app's XAML + control types | Compiler derives used control types from compiled XAML + Rust-referenced control types; missing type = build error | ✓ |
| Whole-crate Rust static scan | Scan app Rust source for type names | |
| Per-app manifest file | Hand-declared units list | |

**User's choice:** Reachability from app's XAML + control types (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Default, whole-theme via flag | By-use is normal build; whole-theme kept via flag/feature | ✓ |
| Opt-in feature flag | Whole-theme stays default | |
| By-use only | Remove whole-theme embedding | |

**User's choice:** Default, whole-theme via flag (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Checked-in JSON record + xtask report | `cargo xtask size-report` builds whole-theme vs by-use, records per-unit rodata bytes and totals; test asserts by-use < whole-theme; no claim before Phase 1 baseline comparison | ✓ |
| Test assertion only | Compile-time size assertion, no record | |
| xtask gate with threshold | Fail CI on minimum savings percentage | |

**User's choice:** Checked-in JSON record + xtask report (Recommended)

**Notes:** None.

---

## Parity proof

| Option | Description | Selected |
|--------|-------------|----------|
| Feature-gated builds of one catalog crate | Default loader build; `compiled` feature swaps generated pages + compiled theme units; golden runner renders same matrix in both builds | ✓ |
| Two separate binaries | Separate catalog-compiled binary target | |
| Runtime --backend switch | One binary links both backends | |

**User's choice:** Feature-gated builds of one catalog crate (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Same policy, loader candidates as reference | Compiled candidates diffed against loader candidates with frozen image-diff policy (T=4, F=0.0001 CPU) | ✓ |
| Byte-identical compiled vs loader | Require identical PNGs | |
| Own compiled golden set from Uno reference | Separate compiled golden matrix against Uno | |

**User's choice:** Same policy, loader candidates as reference (Recommended)

| Option | Description | Selected |
|--------|-------------|----------|
| Fail the build; explicit opt-out only | Uncompilable construct fails build with file/line/column; explicit directive opts a page out to loader and is recorded in a deviation/coverage report | ✓ |
| Automatic fallback to loader per page | Silent/warning fallback | |
| Fail hard, no opt-out | No escape hatch | |

**User's choice:** Fail the build; explicit opt-out only (Recommended)

**Notes:** None.

---

## Claude's Discretion

- Exact generated-file layout/module structure; internal generated helpers.
- IR hardening list (XAML-06) and IR comparison test shape.
- Opt-out directive syntax and coverage-report format.
- Theme unit dependency extraction details (transitive resource references, ThemeDictionaries per unit).
- x:Phase mapping onto items machinery; function/event binding method signature typing.
- Compiler supported-construct matrix per plan; which upstream tests are ported; plan order.

## Deferred Ideas

- x:Bind inside ControlTemplates — deferred.
- Per-key theme trimming — deferred.
- Publishing a size claim — only after Phase 1 baseline comparison.

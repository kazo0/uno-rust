# tools/defaults-extract

Extracts WinUI's dependency-property default values from the pinned core C++ and writes
`api/sources/defaults.json` for `tools/api-gen`.

## What it reads

`CDependencyProperty::GetDefaultValue` in
`src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp`, read from the pinned
commit through `git show <commit>:<path>` — never from the working tree, because the local
clone is usually on a newer branch. Every entry carries a `source` of the form
`winui@<commit> <path>:<line>` pointing at the setter that produces the value.

A `KnownPropertyIndex::<Short>_<Prop>` label resolves to the model property whose declaring
type has short name `<Short>` and whose name is `<Prop>` (through `api/model/uno-api.json`).
Labels that do not resolve (internal/private types or properties) are reported in
`api/sources/defaults-check.md`, not silently dropped.

Properties not listed in `defaults.json` use WinUI's zero-of-type rule: *"Native objects
almost always have default values of 0"* (`DependencyProperty.cpp:114`).

## How to run

From the repository root:

```bash
dotnet run tools/defaults-extract/defaults.cs
```

Options: `--winui DIR` (default `X:/src/microsoft-ui-xaml`), `--commit SHA` (default
`14364e6c`), `--model FILE` (default `api/model/uno-api.json`), `--out DIR` (default
`api/sources`), `--uno DIR` (default `X:/src/uno`), `--uno-commit SHA` (default
`2644c82a6f`).

Then regenerate the tables with `cargo run -p api-gen -- generate`.

The tool is a file-based C# app using only the BCL — no package references. It needs local
clones of the upstream repositories, so it is local-only; CI has no clones and relies on the
checked-in `api/sources/defaults.json` and `api/sources/defaults-check.md`.

## Sources parsed

- `CDependencyProperty::GetDefaultValue` in
  `src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp`: literal case groups
  (`SetFloat`, `SetBool`, `SetSigned`, `SetNull`, `SetString`, enum `Set`/`SetEnum`, struct
  `WrapThickness`/`WrapCornerRadius`/`WrapPoint`). Case groups that call
  `GetDefaultValueFromPeer`, read theme resources, consult runtime feature flags, branch on
  the object type or compute from state are recorded under `computed` with the phase that
  owns the control (Phase 3 text/layout, Phase 4 animation/binding, Phase 7 or 8 controls).
- `GetDefaultInheritedPropertyValue` in `src/dxaml/xcp/core/dll/xcpcore.cpp` and
  `InheritedProperties::GetDefaultValue` in
  `src/dxaml/xcp/core/text/common/InheritedProperties.cpp` for inherited defaults.
- Struct constants are read from their declaring headers at the pin (`CDependencyObject.h`,
  `ListViewBaseItemChrome.h`, `uielement.h`); `TAB_NAVIGATION_NOTSET` is parsed from
  `uielement.h` as the numeric sentinel 3.
- Labels whose `KnownPropertyIndex` name does not resolve to a model property (internal or
  private types) are listed in `defaults-check.md`, never dropped.

## Uno cross-check (D-04)

The check is a report, not a gate (RESEARCH Pitfall 4). It reads Uno at the pinned commit
via `git archive` into `.cache/uno-<sha>/` (the paths that exist among `src/Uno.UI`,
`src/Uno.UWP`, `src/Uno.Foundation`; `src/Uno.UWP` does not exist at `2644c82a6f`) and
text-scans for:

- `DependencyProperty.Register(...)` / `RegisterAttached(...)`: property name from
  `nameof(...)` or a string literal, owner from `typeof(...)`, default from the first
  argument of `new PropertyMetadata(...)` / `new FrameworkPropertyMetadata(...)`.
- `[GeneratedDependencyProperty(DefaultValue = ...)]` on a property declaration or an
  attached-property getter method (`Get<Name>(...)` / `Get<Name>Value(...)`).

Evaluated forms: numeric literals, `true`/`false`, `null`, string literals, enum member
access (`Visibility.Visible`), `double.NaN` / `PositiveInfinity`, `new FontWeight(N)`, and
the Uno box constants and `const` values read from their declaring files (`BoolBoxes`,
`IntBoxes`, `DoubleBoxes`, `FontWeights`, `g_ClientCoreFontSize`, ...). Anything else is
reported `unchecked: <expression>` with a reason category. Properties are matched by
declaring type short name and property name; a property registered on a different Uno type
or not yet ported is counted under `Not in Uno`.

## Generated outputs

- `api/sources/defaults.json` — `defaults` (literal value + citation) and `computed`
  (property, citation, owner phase) — do not hand-edit.
- `api/sources/defaults-check.md` — summary, Agree/Disagree/Unchecked/Not in Uno cross-check
  against Uno, and unresolved names — do not hand-edit.

Two runs produce byte-identical output.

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
`api/sources`).

Then regenerate the tables with `cargo run -p api-gen -- generate`.

The tool is a file-based C# app using only the BCL — no package references. It needs local
clones of the upstream repositories, so it is local-only; CI has no clones and relies on the
checked-in `api/sources/defaults.json`.

## Generated outputs

- `api/sources/defaults.json` — `defaults` (literal value + citation) and `computed`
  (property, citation, owner phase) — do not hand-edit.
- `api/sources/defaults-check.md` — the cross-check report against Uno (see below).

Two runs produce byte-identical output.

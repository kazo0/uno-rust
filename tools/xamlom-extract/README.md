# tools/xamlom-extract

Extracts WinUI's public API model from **XamlOM** — the C# model classes under
`microsoft-ui-xaml/src/dxaml/xcp/tools/XCPTypesAutoGen` — and writes it in the
`api-gen` source schema (`api/sources/xamlom.json`). This is the primary API-model
source (D-01, plan 02-06).

## How it works

1. `run.ps1` verifies the pinned commit exists and exports
   `src/dxaml/xcp/tools/XCPTypesAutoGen` (and the WinRT IDL tree) from that commit with
   `git archive` into `.cache/xamlom-<commit>/`.
2. It builds `XamlomExtract.csproj` against that export. The `upstream/*/*.csproj`
   wrappers are SDK-style projects that compile WinUI's own file lists
   (each project's `*.Sources.targets`; a directory glob fails because
   `XamlOM/Builders/DXamlTypeTableBaseType.cs` is a dead file not in the list).
3. The extractor loads `XamlOM.Instant`, `XamlOM.ExCore.Instant`,
   `XamlOM.AutoSuggestBox.Instant` and `XamlOM.Controls.Instant` (the Core run's `-a`
   list in `RunCodeGen/xamlgen.runcodegen.proj`), calls WinUI's own
   `XamlOM.NewBuilders.ModelFactory.Create(assemblies)` and serialises the resulting
   `OM.OMContext`.

It does not reflect over XamlOM attributes itself: `ModelFactory.Create` is the same
builder `XamlGen.exe` runs, so WinUI's interpretation of every attribute is preserved.

## Why the working tree must not be used

The local WinUI clone (`X:/src/microsoft-ui-xaml`, override with `-WinUI` or
`$env:WINUI_REPO`) is checked out at a newer branch (`winui3/release/1.8-stable`), and
XamlOM differs between it and the pin. Everything in this phase is pinned to
`winui3/release/1.6-stable` `14364e6c` (D-13), so the tool only ever reads a
`git archive` of that commit.

## Run

```pwsh
pwsh -File tools/xamlom-extract/run.ps1                       # writes api/sources/xamlom.json
pwsh -File tools/xamlom-extract/run.ps1 -Out target/x.json    # alternate output
```

Parameters: `-WinUI` (clone path), `-Commit` (default `14364e6c`), `-Out` (default
`api/sources/xamlom.json`). Exit code is non-zero on any failure.

It also writes `api/sources/idl-check.md` (same directory as the output): the counts
and the list of XamlOM types excluded because they are absent from the pinned public
IDL (D-03).

Then regenerate the model: `cargo run -p api-gen -- generate`.

## What is extracted

- Public, non-private-projection classes, interfaces, structs and enums of the
  `Microsoft.UI.Xaml*` namespaces, plus `Microsoft.UI.Dispatching` when present.
- Properties whose own modifier is non-public are dropped; public properties with a
  private DP handle (e.g. `FrameworkElement.Resources`) are kept without
  `dp_handle_public` (D-03).
- The transitive closure of structs and enums referenced by any included member.
- Members copied onto a class from an implemented interface (`InterfaceMember != null`)
  are skipped: the interface is its own model type (e.g. `Frame` keeps its own
  `Navigate`, not `INavigate.Navigate`).
- Automation peers (`Microsoft.UI.Xaml.Automation.Peers` only): for each public virtual method
  XamlOM models, a `<Name>Core` overridable is synthesised, matching the IDL generator's rule
  (`coretypes.idl` `runtimeclass AutomationPeer`, 47 overridables) (D-20).
- Overloads: XamlOM names each overload by its unique IDL method name (`DXamlName`) and
  groups them with `OverloadName` (the projected name). The extractor emits the
  projected name as `name` for the whole group and `overload_name = <IDL method name>`
  on the non-default overloads, which is the keying `api-gen` expects.

## Output is generated — never edit it

`api/sources/xamlom.json` and `api/sources/idl-check.md` are rewritten by every run;
do not hand-edit them (D-02). Every correction goes into `api/sources/overrides.json`
with a non-empty `reason`.

The tool never ships and adds no NuGet package: the projects reference only each other.

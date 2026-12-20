---
phase: quick-261220-pn6
plan: 01
status: complete
subsystem: catalog
tags: [uno-headless, navigationview, visual-states]
---

# Bound visual state setter review candidate

**Both compact widths now apply at 48 DIPs and follow alternate parent values on state entry.** The four resulting images match the earlier pfs two-width diagnostic exactly. The patch is isolated for independent review. No tracked renderer, harness, catalog, references, sidecars, thresholds or masks changed. No upstream edits or publication.

## Mechanism and boundary

WinUI `14364e6c301e881c5e2b6b9c39503343c66e53eb` in
`src/controls/dev/NavigationView/NavigationView.xaml` lines 81–84 and Uno
`2644c82a6f5ab02a9693c756fb7183c38c9b3217` in
`src/Uno.UI.FluentTheme/Resources/PriorityDefault/NavigationView.xaml` lines 82–85
bind both widths to the templated parent's CompactPaneLength.

At Uno's `src/Uno.UI/UI/Xaml/Setter.cs` lines 160–175 the old code refreshes
the binding on InternalValueProperty and writes public Value. That getter
reads the provider or backing field, which gives null for these setters.
The patch retains the expression across refresh and reads the dependency
property when the expression exists. Without an expression it uses Value.
The theme resource early return, public getter, style path, animation
precedence and clearing code stay intact. The patch contains no page,
control, target name or dimension. It can affect other bound visual state
setters, including the Expander case identified by p3n.

**Application only.** With ListSizeCompact still active, changing the
parent from 48 to 61 changed the grid setter's internal value to 61.
Immediately after UpdateLayout, patched grid effective and actual widths
were still 48. Returning through ListSizeFull applied 61 on re-entry.
This patch adds no live update subscription. The test does not establish
later dispatcher timing or native WinUI behavior for that case.

## Widths and controls

Both complete Release builds and the final probe build passed with zero
warnings and errors. **16/16 final processes passed** across two renderers,
four captures and two passes. Only Uno.UI.dll differed among the 27 DLLs
in the final run folders. Initial observations followed bitmap encoding.
The probe then drove GoToState without animations, updated layout, checked
clear and re-entry for two alternate lengths and returned to the original
length before a final clear. All values below are effective / actual DIPs.

| State and source | Original grid 100% | Original grid 150% | Original shadow | Patched grid | Patched shadow |
| --- | --- | --- | --- | --- | --- |
| Compact 48, initial and restored | Auto / 88 | Auto / 103 | Auto / 0 | 48 / 48 | 48 / 48 |
| Compact 61 | Auto / 101 | Auto / 116 | Auto / 0 | 61 / 61 | 61 / 61 |
| Compact 77 | Auto / 117 | Auto / 132 | Auto / 0 | 77 / 77 | 77 / 77 |
| Full after each clear | Auto / 320 | Auto / 320 | 320 / 320 | Auto / 320 | 320 / 320 |

- Both active expressions identified NavLeftCompact as DataItem, TemplatedParent as RelativeSource and CompactPaneLength as path. The internal values matched the source. Public Value remained null. NavTop started in ListSizeFull.
- Both targets retained Animations precedence while compact. PaneContentGrid kept an unset local value and no width binding. ShadowCaster kept its original local 320 and the same TemplateSettings.OpenPaneLength binding instance. Full restored DefaultValue and Local precedence respectively.
- The unbound horizontal alignment applied Left and cleared to Stretch. A separate unbound provider ran once, applied a width and restored the local width on clear. An early probe incorrectly required the literal's boxed value to be an enum. The final check accepts its textual representation and checks the effective enum independently.

## Full-frame comparisons

T0 counts any decoded RGBA change. T4 counts a maximum absolute channel
difference strictly greater than four. All comparisons use every pixel at
1024×720 and 96 DPI. Both passes gave identical PNG bytes and width logs
for each variant. All eight original captures matched the tracked PNGs.
The optional comparison used the saved pfs controls and Rust candidates
only after rendering. Candidate SHA-256 prefixes match the pfs summary.

| Theme and scale | Original vs patch T0 / T4 | Original vs Rust T0 / T4 | Patch vs Rust T0 / T4 | Patched PNG SHA-256 prefix |
| --- | ---: | ---: | ---: | --- |
| Dark 100% | 183 / 179 | 186 / 181 | 3 / 2 | `60cb1fe632cbcc22` |
| HighContrast 100% | 124 / 124 | 127 / 126 | 3 / 2 | `7db9fb199405378b` |
| Light 100% | 183 / 175 | 186 / 177 | 3 / 2 | `a2fe6a192a82ad02` |
| Light 150% | 200 / 192 | 203 / 194 | 3 / 2 | `e88dc4772ad844ae` |

Only x64–71 changed, at y102–164 for 100% and y109–174 for 150%
(inclusive bounds). The separate top Overview indicator difference from
pfs remains. No Rust build or new candidate provenance is claimed.

## Reproduction

From the uno-rust root with PowerShell 7.3+, Git, tar, hydrated fonts,
existing SDK and NuGet cache, Python and existing Pillow, use fresh names.

```powershell
$q = '.planning/quick/261220-pn6-fix-bound-setter-application-in-isolated'
& "$q/Review.ps1" -Name pn6-check-file -CheckOnly
& "$q/Review.ps1" -Name pn6-review
```

The full invocation optionally accepts `-Pfs <path-to-target/pfs>` with the
earlier `both` and `rust` folders. It records all diagnostics under ignored
`target/<name>`. It exports the pinned Git tree, checks the original blob,
builds the original, runs `git apply --check` and applies the zero-context
patch inside the archive, checks the result blob and rebuilds. The
disposable capture copy replaces sidecar writing with post-encode checks
to avoid reporting the enclosing repository HEAD as the renderer revision.
Both runtime folders use the same final build output with the respective
verified Uno.UI.dll. The page is copied unchanged and seven fonts are
checked against each sidecar.

The implementation ran these steps in stages under `target/pn6` with
SDK 11.0.101, net10.0 win-x64, Release, headless Skia software,
`-m:1`, `DOTNET_PROCESSOR_COUNT=2` and the local package cache.
The final probe was rebuilt separately with `--no-restore --no-dependencies`
after updating the diagnostic copy's timestamp to avoid stale incremental
output. See `first-build.log`, `patched-build.log`, `probe-build.log`,
`control/{original,patched}-{1,2}` and `control/comparison.log`.
Earlier runs using each build's support assemblies produced the same
pixel report. The assembled script's CheckOnly path ran independently
under `target/pn6-clean`. Its full workflow was exercised in stages.

## Provenance

Harness base `5e0f8c05d67ee2c84224068277a922d8d8baeb82`.
Setter.cs Git blob `7d0caa9d5644b1e98a39d1e68e8b0b62856d6436` →
`371af4876b4874148381c16f997db7d708378ddc`. SHA-256 below identifies
this run. Build hashes may vary with the export path.

| Artifact | SHA-256 |
| --- | --- |
| bound-setter.patch | `515ABFEC38E1920F99C12CD5554F1D7B460E5101780F159FF408BE54E64323CE` |
| Patched source, built and clean check | `D13D5A1D316144A6F74F278DA075B7E833BB47CF4C4EE98A7B759086218FF5E8` |
| Original Uno.UI.dll | `E7A4A7FCFE6070F06FF3AEE30B0A473AAE0E2328EB900AB909276F6821E5AC2D` |
| Patched Uno.UI.dll | `9C2BFF2E944ECE0FA39201B6E6931EC1D7FCB1C2D831BB34B8657C54126FF3DB` |
| UnoCapture.dll with final controls | `9298B88D48EAB2D795989033CD41943CEC01F742E8E13760276ADE91D05D9114` |
| Uno.UI.FluentTheme.dll | `2EB0C6EC2CEA5C86AF84DDC1A21C13CE40E78E80E207B9DD29DF22FBF3AA8582` |
| Uno.UI.Runtime.Headless.dll | `D8712365F6EB66A8EC3510BEE4B9CB8AD252840EA56FACD5257ACE62A62A8D29` |

Scope is settled NavigationView headless rendering and the listed controls.
No other pages, WebAssembly, interactive desktop or full upstream tests ran.
Independent review and any four-pair regeneration remain separate.

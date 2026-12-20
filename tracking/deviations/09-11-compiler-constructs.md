kind: behaviour
files: crates/uno-xaml/src/parser.rs, crates/uno-xaml/src/loader.rs, crates/uno-xamlc/src/emit/mod.rs, crates/uno-xamlc/src/emit/deferred.rs, crates/uno-xamlc/src/coverage.rs
upstream: winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/XamlDomValidator.cs:1313
reason: The Rust compiler shares the loader's front end and deferral rules. A private opt-out preserves navigation identity for pages outside the compiled subset.
evidence: crates/uno-xamlc/tests/build_modes.rs and crates/uno-xamlc/tests/diagnostics.rs

# Compiled XAML construct matrix

This describes 09-11. Compilation stops at the first error with `file:line:column: message`. A failed emission never selects the loader.

| Directive or namespace | Owner | Handling |
| --- | --- | --- |
| `x:Class` | 09-02, 09-10 | Register Page and UserControl subclasses, Application and dictionary factories. Validate Rust identifiers. |
| `x:Name`, `x:FieldModifier` | 09-02, 09-11 | Register names and emit eager page fields. Public and private visibility only. Templates and deferred trees use runtime namescopes. A deferred name moves from stub to instance at realization. |
| `x:Uid` | 09-02 | Apply localized overrides after ordinary assignments. |
| `x:Key`, `x:Shared` | 09-03 | Dictionary keys, implicit type keys and lazy entries. Reject duplicate keys and Shared outside an entry. False creates fresh instances. |
| `x:Type`, `x:Null` | 09-10 | Markup extension forms only. Reject directive attributes. |
| `x:Load`, `x:DeferLoadStrategy` | 09-11 | True and None load normally. False or Lazy schedules a FrameworkElement builder. Load requires a name and is forbidden on document, template and dictionary-entry roots. |
| Bound `x:Load`, `x:Bind` | 09-12 | Positioned errors in 09-11. ControlTemplate binding expressions remain out of scope. |
| `x:Phase` | 09-13 | Positioned error until phased binding. |
| `xamlc:Compile` | 09-11 | Page or UserControl root in `urn:uno-rust:xamlc`. False embeds the source and populates the activated object through the loader. Omitted or True compiles. |
| `mc:Ignorable`, platform prefixes and namespace predicates, `xml:space` | 09-01, 09-11 | Shared parser applies profile and whitespace rules. Coverage records evaluated conditional elements and attributes in source order, including rejected branches. Descendants of skipped nodes are never evaluated. |

| Markup extension | Owner | Handling |
| --- | --- | --- |
| `StaticResource`, `ThemeResource` | 09-03, 09-10 | Scoped lookup, live theme expressions and dictionary aliases, including object forms. |
| `TemplateBinding` | 09-03, 09-10 | Resolve source against template target and bind through template context. Reject direct use outside templates. |
| `Binding`, `RelativeSource` | 09-10, 09-11 | Emit binding options, including nested values. RelativeSource supports Self and TemplatedParent. Missing commas, unknown arguments and unsupported modes fail. |
| `CustomResource`, app markup extensions | 09-10 | Resource provider or registered extension type, named members and ProvideValue. Reject unknown extensions. |
| `{x:Type ...}`, `{x:Null}` | 09-10 | Resolved type name and null value. |

| Member shape | Owner | Handling |
| --- | --- | --- |
| Attribute, attached member, property element, text, implicit content | 09-02 | Metadata lookup, literal conversion, escaped braces, scalar assignment, object activation and collection append. Unknown members and duplicate explicit assignments fail. |
| Intrinsic values, structs and enums | 09-02 | String, Double, Single, Int32, Int64 and Boolean intrinsic elements, typed conversion and positioned failures. |
| Resources, merged and theme dictionaries, Source, styles and setters | 09-03, 09-10 | Scoped recipes, URI registration, target types and setter values. |
| ControlTemplate, DataTemplate, ItemsPanelTemplate, visual states and timelines | 09-03 | Function factories, template namescopes, groups, storyboard children and key frames. DataType metadata is accepted on templates. |
| Events on pages and in recipes | 09-04 | Validate the method and signature against the Rust sidecar, then connect through a weak component owner. |
| Deferred objects | 09-11 | Generated function pointer with resource scope, weak owner and optional handler context. No runtime parse of compiled subtrees. |

## Differences and evidence

- The compiler-specific namespace is a Rust extension for D-13. Declare `xmlns:xamlc="urn:uno-rust:xamlc"` and `mc:Ignorable="xamlc"` so other readers skip it. The loader ignores the directive. The opt-out links the runtime loader and delays loader-specific failures until initialization. It creates no typed content fields or compiled event wiring. Every job checks its own sorted coverage file, including the profile even for unconditional pages.
- Platform prefix precedence follows `uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/XamlFileParser.cs:379`. Predicates use the fixed contract table documented in [06-03](06-03-xaml-conditional-contract-level.md).
- WinUI requires a name for Lazy and validates the target (`winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/XamlDomValidator.cs:1313-1362`). The loader and compiler follow Uno's ElementStub behavior for unnamed Lazy, case-insensitive literals and non-FrameworkElement targets (`uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/XamlFileGenerator.cs:6994-7036`). Use FindName for named deferred content and explicit realization for unnamed stubs.
- The Rust compiler reports the offending assignment or object and returns one error. Uno can aggregate Roslyn diagnostics and uses element positions in some cases. The 18 cases in `uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators.Tests/XamlCodeGeneratorTests/Given_Parser.Errors.cs` use reduced inputs and independent assertions for multiple errors. Duplicate dictionary keys follow `winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/CompileError.cs:484`.

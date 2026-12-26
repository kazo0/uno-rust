kind: behaviour
files: crates/uno-xaml/src/parser.rs, crates/uno-xaml/src/loader.rs, crates/uno-xamlc/src/emit/mod.rs, crates/uno-xamlc/src/emit/deferred.rs, crates/uno-xamlc/src/coverage.rs, crates/uno-xamlc/src/emit/resources.rs, crates/uno-xamlc/src/theme/reachable.rs
upstream: winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/XamlDomValidator.cs:1313
reason: The Rust compiler shares the loader's front end and deferral rules. A private opt-out preserves navigation identity for pages outside the compiled subset.
evidence: crates/uno-xamlc/tests/build_modes.rs, crates/uno-xamlc/tests/diagnostics.rs and crates/uno-xamlc/tests/theme_units.rs

# Compiled XAML construct matrix

This describes the compiler after 09-22. Compilation stops at the first error with `file:line:column: message`. A failed emission never selects the loader.

| Directive or namespace | Owner | Handling |
| --- | --- | --- |
| `x:Class` | 09-02, 09-10 | Register Page and UserControl subclasses, Application and dictionary factories. Validate Rust identifiers. |
| `x:Name`, `x:FieldModifier` | 09-02, 09-11 | Register names and emit eager page fields. Public and private visibility only. Templates and deferred trees use runtime namescopes. A deferred name moves from stub to instance at realization. |
| `x:Uid` | 09-02 | Apply localized overrides after ordinary assignments. |
| `x:Key`, `x:Shared` | 09-03 | Dictionary keys, implicit type keys and lazy entries. Reject duplicate keys and Shared outside an entry. False creates fresh instances. |
| `x:Type`, `x:Null` | 09-10 | Markup extension forms only. Reject directive attributes. |
| `x:Load`, `x:DeferLoadStrategy` | 09-11 | True and None load normally. False or Lazy schedules a FrameworkElement builder. Load requires a name and is forbidden on document, template and dictionary-entry roots. |
| Bound `x:Load`, `x:Bind` | 09-12, 09-22 | Compiled into typed bindings of the component, which initialise on Loading ([09-12](09-12-xbind-modes.md)). Bound `x:Load` requires a named FrameworkElement on a Page or UserControl. `x:Bind` in a ControlTemplate is a positioned error. |
| `x:Bind` on a property inside an `x:Load` or `x:DeferLoadStrategy` subtree, and bound `x:Load` there | not supported | Positioned error: `x:Bind is not supported inside a deferred subtree (x:Load or x:DeferLoadStrategy)`. Put the subtree in a UserControl, which has its own bindings. Event handlers with `x:Bind` do work there. WinUI supports both. |
| `x:DefaultBindMode` | not supported | Positioned error: `unknown member 'x:DefaultBindMode' on 'Page'`, or the type it is on. Write the `Mode` on each `x:Bind`, because OneTime is the default. |
| `x:Phase` | 09-13 | Phased bindings in a DataTemplate. A non-negative integer is required, and the directive is an error anywhere else. |
| `xamlc:Compile` | 09-11, 09-21 | In `urn:uno-rust:xamlc`, in two places. On a Page or UserControl root, False embeds the source and populates the activated object through the loader. On a ResourceDictionary with a Source, False lets that Source reach the loader at run time. Omitted or True compiles. Any other place or value is an error. |
| `mc:Ignorable`, platform prefixes and namespace predicates, `xml:space` | 09-01, 09-11 | Shared parser applies profile and whitespace rules. Coverage records evaluated conditional elements and attributes in source order, including rejected branches. Descendants of skipped nodes are never evaluated. |

| Markup extension | Owner | Handling |
| --- | --- | --- |
| `StaticResource`, `ThemeResource` | 09-03, 09-10, 09-21 | Scoped lookup, live theme expressions and dictionary aliases, including object forms. A named resource cannot use a named one that is declared later. A failure at run time is reported with its position. |
| `TemplateBinding` | 09-03, 09-10 | Resolve source against template target and bind through template context. Reject direct use outside templates. |
| `Binding`, `RelativeSource` | 09-10, 09-11 | Emit binding options, including nested values. RelativeSource supports Self and TemplatedParent. Missing commas, unknown arguments and unsupported modes fail. |
| `CustomResource`, app markup extensions | 09-10 | Resource provider or registered extension type, named members and ProvideValue. Reject unknown extensions. |
| `{x:Type ...}`, `{x:Null}` | 09-10 | Resolved type name and null value. |

| Member shape | Owner | Handling |
| --- | --- | --- |
| Attribute, attached member, property element, text, implicit content | 09-02 | Metadata lookup, literal conversion, escaped braces, scalar assignment, object activation and collection append. Unknown members and duplicate explicit assignments fail. |
| Intrinsic values, structs and enums | 09-02 | String, Double, Single, Int32, Int64 and Boolean intrinsic elements, typed conversion and positioned failures. |
| Resources, merged and theme dictionaries, styles and setters | 09-03, 09-10 | Scoped recipes, URI registration, target types and setter values. |
| Dictionary `Source` | 09-21 | A literal Source must name a dictionary of the compile set, or its ResourceDictionary must have `xamlc:Compile="False"`. |
| ControlTemplate, DataTemplate, ItemsPanelTemplate, visual states and timelines | 09-03 | Function factories, template namescopes, groups, storyboard children and key frames. DataType metadata is accepted on templates. |
| Events on pages and in recipes | 09-04, 09-28 | Validate the method and signature against the Rust sidecar, then connect through a weak component owner, before the properties of the element are set, as the loader does. A `Loading="{x:Bind}"` on the root is connected after the bindings. |
| Deferred objects | 09-11 | Generated function pointer with resource scope, weak owner and optional handler context. No runtime parse of compiled subtrees. |

## Differences and evidence

- The compiler-specific namespace is a Rust extension for D-13. Declare `xmlns:xamlc="urn:uno-rust:xamlc"` and `mc:Ignorable="xamlc"` so other readers skip it. The loader ignores the directive. The opt-out links the runtime loader and delays loader-specific failures until initialization. It creates no typed content fields or compiled event wiring. Every job checks its own sorted coverage file, including the profile even for unconditional pages.
- Platform prefix precedence follows `uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/XamlFileParser.cs:379`. Predicates use the fixed contract table documented in [06-03](06-03-xaml-conditional-contract-level.md).
- WinUI requires a name for Lazy and validates the target (`winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/XamlDomValidator.cs:1313-1362`). The loader and compiler follow Uno's ElementStub behavior for unnamed Lazy, case-insensitive literals and non-FrameworkElement targets (`uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/XamlFileGenerator.cs:6994-7036`). Use FindName for named deferred content and explicit realization for unnamed stubs.
- The Rust compiler reports the offending assignment or object and returns one error. Uno can aggregate Roslyn diagnostics and uses element positions in some cases. The 18 cases in `uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators.Tests/XamlCodeGeneratorTests/Given_Parser.Errors.cs` use reduced inputs and independent assertions for multiple errors. Duplicate dictionary keys follow `winui@14364e6c src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/CompileError.cs:484`.
- A dictionary Source never reaches the runtime loader unless the XAML asks for it (D-20). The compiler matches a literal Source against the package paths of the compile set, without regard to letter case, for a relative path, a rooted path and an `ms-appx:` URI. It reports a Source outside the set at the attribute. A Source from a markup extension is only known at run time; if it names no compiled dictionary, the dictionary stays empty and the failure is reported. `xamlc:Compile="False"` on the ResourceDictionary is the opt-out. The page's coverage entry lists each use under `dictionaries` with its line, column and Source.
- A compiled page cannot return an error from its activation. The loader refuses a whole page for a missing page-level StaticResource or ThemeResource, a value of the wrong type, text that does not convert, or a markup extension that fails. A compiled page records the same failure at the same file, line and column, leaves that one property at its previous value and builds the rest. `uno_xaml::take_deferred_errors` returns the records, and strict diagnostics get one `ResourceUnresolved` or `ThemeResourceUnresolved` record for each missing key. Templates and lazy resources were already handled like this in the loader, with one difference: a lazy resource with an unresolved member becomes null in the loader, and a compiled one keeps its other members. The Fluent theme units report the key and the unit's path, without a line, because their corpus is fixed.
- A by-use theme job knows all keys at build time. A key that neither Fluent nor the framework defines must be defined locally for Light, Dark and HighContrast; high contrast falls back to Dark, and every theme to Default. Inside a theme dictionary, only the themes that read that dictionary count. An opted-out dictionary in scope can define any key, so it turns this check off.
- Resources with `x:Name` on a Page or UserControl are fields, so they are built with the page, in document order. A StaticResource or ThemeResource that is evaluated at that moment and names a later one, or itself, is a build error, also when an outer dictionary has the key, because the loader would give the later entry. The loader builds every resource on demand and accepts the reference; WinUI refuses it. References in templates, in `Setter.Value` theme resources and to resources with only an `x:Key` are resolved later and compile.
- `cargo xtask xaml-gen` removes files with the generated header that it no longer produces. It leaves every other file alone, which `xaml-check` still reports as extra, and does not enter subdirectories.

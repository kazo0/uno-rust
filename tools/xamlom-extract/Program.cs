using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;
using OM;

namespace XamlomExtract;

// XamlOM extractor (D-01): runs WinUI's own model builder (XamlOM.NewBuilders.ModelFactory.Create)
// over the four pinned XamlOM assemblies and writes the result in the api-gen source schema
// (api/sources/xamlom.json). Never shipped, never hand-edited (D-02).
// Usage: xamlom-extract --winui-commit <sha> --out <file> [--idl-dir <dir>]

internal static class Program
{
    private static readonly JsonSerializerOptions Options = new()
    {
        WriteIndented = true,
        NewLine = "\n",
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
    };

    private static readonly string[] AssemblyNames =
    {
        "XamlOM.Instant",
        "XamlOM.ExCore.Instant",
        "XamlOM.AutoSuggestBox.Instant",
        "XamlOM.Controls.Instant",
    };

    private static int Main(string[] args)
    {
        string? commit = null;
        string? outPath = null;
        string? idlDir = null;
        for (var i = 0; i < args.Length; i++)
        {
            switch (args[i])
            {
                case "--winui-commit":
                    if (++i >= args.Length) return Usage("--winui-commit needs a value");
                    commit = args[i];
                    break;
                case "--out":
                    if (++i >= args.Length) return Usage("--out needs a value");
                    outPath = args[i];
                    break;
                case "--idl-dir":
                    if (++i >= args.Length) return Usage("--idl-dir needs a value");
                    idlDir = args[i];
                    break;
                default:
                    return Usage($"unknown argument {args[i]}");
            }
        }
        if (string.IsNullOrEmpty(commit) || string.IsNullOrEmpty(outPath))
        {
            return Usage("both --winui-commit and --out are required");
        }
        if (!commit.All(Uri.IsHexDigit))
        {
            return Usage($"--winui-commit {commit} is not a hex commit id");
        }

        try
        {
            var assemblies = LoadAssemblies();
            OMContext ctx = XamlOM.NewBuilders.ModelFactory.Create(assemblies);
            IdlIndex? idl = null;
            if (!string.IsNullOrEmpty(idlDir))
            {
                if (!Directory.Exists(idlDir))
                {
                    Console.Error.WriteLine($"IDL directory not found: {idlDir}");
                    return 1;
                }
                idl = IdlIndex.Load(idlDir);
            }

            var builder = new ModelBuilder(ctx, idl);
            var (doc, report) = builder.Build();

            var fullOut = Path.GetFullPath(outPath);
            var outDir = Path.GetDirectoryName(fullOut);
            if (!string.IsNullOrEmpty(outDir)) Directory.CreateDirectory(outDir);
            File.WriteAllText(fullOut, JsonSerializer.Serialize(doc, Options) + "\n");

            var counts = report.Counts;
            foreach (var line in counts)
            {
                Console.WriteLine(line);
            }
            if (idl != null && !string.IsNullOrEmpty(outDir))
            {
                File.WriteAllText(Path.Combine(outDir, "idl-check.md"), report.RenderIdlCheck(commit, idl));
            }
            Console.WriteLine($"winui@{commit}: wrote {doc.Types.Count} types to {fullOut}");
            return 0;
        }
        catch (Exception e)
        {
            Console.Error.WriteLine(e);
            return 1;
        }
    }

    private static int Usage(string message)
    {
        Console.Error.WriteLine(message);
        Console.Error.WriteLine("usage: xamlom-extract --winui-commit <sha> --out <file> [--idl-dir <dir>]");
        return 2;
    }

    private static List<Assembly> LoadAssemblies()
    {
        var result = new List<Assembly>();
        foreach (var name in AssemblyNames)
        {
            var path = Path.Combine(AppContext.BaseDirectory, name + ".dll");
            if (!File.Exists(path))
            {
                throw new FileNotFoundException($"missing XamlOM assembly {name}.dll next to the extractor", path);
            }
            result.Add(Assembly.LoadFrom(path));
        }
        return result;
    }
}

/// <summary>Full extraction: public surface of Microsoft.UI.Xaml* + Microsoft.UI.Dispatching,
/// the transitive closure of referenced structs and enums, filtered by the pinned IDL (D-03).</summary>
internal sealed class ModelBuilder
{
    private const string XamlNamespace = "Microsoft.UI.Xaml";
    private const string DispatchingNamespace = "Microsoft.UI.Dispatching";

    private readonly OMContext _ctx;
    private readonly IdlIndex? _idl;

    public ModelBuilder(OMContext ctx, IdlIndex? idl)
    {
        _ctx = ctx;
        _idl = idl;
    }

    public static bool IsIncludedNamespace(string ns) =>
        ns == XamlNamespace || ns.StartsWith(XamlNamespace + ".") || ns == DispatchingNamespace;

    public (SourceDoc Doc, Report Report) Build()
    {
        var report = new Report();


        // 1. Public, non-private-projection classes (including interfaces and structs) and enums
        //    of the included namespaces. Group by FullName: generic instantiations repeat it.
        var included = new Dictionary<string, TypeDefinition>(StringComparer.Ordinal);
        var xamlNames = new HashSet<string>(StringComparer.Ordinal);
        foreach (var ns in _ctx.Namespaces)
        {
            if (!IsIncludedNamespace(ns.Name)) continue;
            var isXaml = ns.Name == XamlNamespace || ns.Name.StartsWith(XamlNamespace + ".");
            foreach (var c in ns.Classes)
            {
                if (c.Modifier != Modifier.Public || c.IsPrivateProjection) continue;
                if (isXaml)
                {
                    report.XamlClassEntries++;
                    xamlNames.Add(c.FullName);
                }
                AddCandidate(c, included, report);
            }
            foreach (var e in ns.Enums)
            {
                if (e.Modifier != Modifier.Public) continue;
                if (isXaml) report.XamlEnumEntries++;
                AddCandidate(e, included, report);
            }
        }
        report.XamlClassUnique = xamlNames.Count;

        // 2. IDL check (D-03): types present in XamlOM but absent from the pinned public IDL are
        //    internal and excluded. Only types in the included namespaces are checked; the
        //    closure below is referenced by included public members by definition.
        if (_idl != null)
        {
            foreach (var name in included.Keys.OrderBy(n => n, StringComparer.Ordinal).ToList())
            {
                if (_idl.PublicNames.Contains(name) || _idl.ReferencedFullNames.Contains(name)) continue;
                var def = included[name];
                included.Remove(name);
                report.Excluded.Add((name, KindOf(def)));
            }
        }

        // 3. Transitive closure of referenced structs and enums (value space of public members).
        var queue = new Queue<TypeDefinition>(included.Values);
        while (queue.Count > 0)
        {
            var def = queue.Dequeue();
            foreach (var tr in ReferencedTypes(def))
            {
                var t = tr?.Type;
                if (t == null || t.IsPrimitive) continue;
                var isStructOrEnum = t is EnumDefinition || (t is ClassDefinition cd && cd.IsValueType);
                if (!isStructOrEnum) continue;
                if (!IsValidTypeName(t.FullName)) continue;
                if (included.ContainsKey(t.FullName)) continue;
                included[t.FullName] = t;
                report.ClosureAdded.Add(t.FullName);
                queue.Enqueue(t);
            }
        }

        // 4. Serialise, sorted by name.
        var doc = new SourceDoc();
        foreach (var def in included.Values.OrderBy(d => d.FullName, StringComparer.Ordinal))
        {
            doc.Types.Add(ToType(def, included));
        }

        foreach (var t in doc.Types)
        {
            switch (t.Kind)
            {
                case "class": report.Classes++; break;
                case "interface": report.Interfaces++; break;
                case "struct": report.Structs++; break;
                case "enum": report.Enums++; break;
            }
            report.Properties += t.Properties.Count;
            report.Attached += t.Properties.Count(p => p.Flags.Contains("attached"));
            report.Events += t.Events.Count;
            report.RoutedEvents += t.Events.Count(e => e.Routed);
            report.Methods += t.Methods.Count;
            report.Overridables += t.Overridables.Count;
            report.TemplateParts += t.TemplateParts.Count;
        }
        return (doc, report);
    }

    private static string KindOf(TypeDefinition def) => def switch
    {
        EnumDefinition => "enum",
        ClassDefinition c when c.IsInterface => "interface",
        ClassDefinition c when c.IsValueType => "struct",
        _ => "class",
    };

    private void AddCandidate(TypeDefinition def, Dictionary<string, TypeDefinition> included, Report report)
    {
        if (!IsValidTypeName(def.FullName))
        {
            report.SkippedInvalidName.Add(def.FullName);
            return;
        }
        included.TryAdd(def.FullName, def);
    }

    private static bool IsValidTypeName(string name) =>
        !string.IsNullOrEmpty(name)
        && !name.StartsWith('.')
        && !name.EndsWith('.')
        && name.All(ch => char.IsAsciiLetterOrDigit(ch) || ch == '_' || ch == '.');

    private static IEnumerable<TypeReference?> ReferencedTypes(TypeDefinition def)
    {
        if (def is EnumDefinition) yield break;
        if (def is not ClassDefinition c) yield break;

        foreach (var p in c.Properties)
        {
            yield return p.PropertyType;
        }
        foreach (var p in c.DeclaredAttachedProperties)
        {
            yield return p.PropertyType;
            yield return p.TargetType;
        }
        foreach (var e in c.Events)
        {
            yield return e.EventHandlerType;
            if (e.EventHandlerType?.Type is DelegateDefinition del)
            {
                foreach (var param in del.Parameters) yield return param.ParameterType;
                yield return del.ReturnType;
            }
        }
        foreach (var m in c.Methods)
        {
            foreach (var param in m.Parameters) yield return param.ParameterType;
            yield return m.ReturnType;
        }
        foreach (var part in c.TemplateParts)
        {
            yield return part.Type;
        }
    }

    private TypeDto ToType(TypeDefinition def, Dictionary<string, TypeDefinition> included)
    {
        if (def is EnumDefinition e)
        {
            var edto = new TypeDto { Name = e.FullName, Kind = "enum" };
            foreach (var v in e.Values)
            {
                edto.EnumValues.Add(new EnumValueDto { Name = v.Name, Value = v.Value });
            }
            edto.EnumValues.Sort((a, b) => string.CompareOrdinal(a.Name, b.Name));
            return edto;
        }

        var c = (ClassDefinition)def;
        var kind = c.IsInterface ? "interface" : c.IsValueType ? "struct" : "class";
        var dto = new TypeDto { Name = c.FullName, Kind = kind };

        if (kind == "class")
        {
            if (c.IsAbstract) dto.Flags.Add("abstract");
            if (c.IsSealed) dto.Flags.Add("sealed");
            if (c.IsStatic) dto.Flags.Add("static");
            if (c.IsActivatable) dto.Flags.Add("activatable");
        }

        if (kind != "struct")
        {
            dto.Base = ResolveBase(c.BaseClass, included);
        }

        if (kind == "struct")
        {
            foreach (var p in c.Properties)
            {
                if (p.Modifier != Modifier.Public || p.IsStatic || p.IsStructHelper || p.IsContentProperty) continue;
                dto.Fields.Add(new FieldDto { Name = p.Name, Type = TypeName(p.PropertyType) });
            }
            dto.Fields.Sort((a, b) => string.CompareOrdinal(a.Name, b.Name));
            return dto;
        }

        // InterfaceMember != null marks members copied onto the class from an implemented
        // interface (XamlOM/NewBuilders/Helper.cs CopyMemberData). The interface itself is a
        // model type with those members; the runtimeclass declares only its own (see Frame vs
        // INavigate.Navigate in the IDL), so the copies are skipped.
        foreach (var p in c.Properties)
        {
            if (p.Modifier != Modifier.Public || p.InterfaceMember != null) continue;
            dto.Properties.Add(ToProperty(p, attached: false));
        }
        foreach (var p in c.DeclaredAttachedProperties)
        {
            if (p.Modifier != Modifier.Public || p.InterfaceMember != null) continue;
            dto.Properties.Add(ToProperty(p, attached: true));
        }
        dto.Properties.Sort((a, b) => string.CompareOrdinal(a.Name, b.Name));

        foreach (var ev in c.Events)
        {
            if (ev.Modifier != Modifier.Public || ev.InterfaceMember != null) continue;
            dto.Events.Add(ToEvent(ev));
        }
        dto.Events.Sort((a, b) => string.CompareOrdinal(a.Name, b.Name));

        AddMethods(c, included, dto);
        AddOverridables(c, included, dto);

        foreach (var part in c.TemplateParts)
        {
            if (string.IsNullOrEmpty(part.Name)) continue;
            dto.TemplateParts.Add(new TemplatePartDto { Name = part.Name, Type = TypeName(part.Type) });
        }
        dto.TemplateParts.Sort((a, b) => string.CompareOrdinal(a.Name, b.Name));

        return dto;
    }

    private static string? ResolveBase(ClassDefinition? baseClass, Dictionary<string, TypeDefinition> included)
    {
        var b = baseClass;
        while (b != null)
        {
            if (included.TryGetValue(b.FullName, out var inc) && inc is ClassDefinition && !inc.IsValueType)
            {
                return b.FullName;
            }
            b = b.BaseClass;
        }
        return null;
    }

    private static PropertyDto ToProperty(PropertyDefinition p, bool attached)
    {
        var dto = new PropertyDto
        {
            Name = p.Name,
            ValueType = TypeName(p.PropertyType),
        };
        if (attached)
        {
            dto.Flags.Add("attached");
            dto.TargetType = TypeName(((AttachedPropertyDefinition)p).TargetType);
        }
        if (p.IsReadOnly) dto.Flags.Add("read_only");
        if (p.XamlPropertyFlags.IsValueInherited) dto.Flags.Add("inherits");
        if (p is DependencyPropertyDefinition dp && dp.IsHandlePublic) dto.Flags.Add("dp_handle_public");
        if (p.XamlPropertyFlags.AffectsMeasure) dto.Flags.Add("affects_measure");
        if (p.XamlPropertyFlags.AffectsArrange) dto.Flags.Add("affects_arrange");
        return dto;
    }

    private static EventDto ToEvent(EventDefinition e)
    {
        var dto = new EventDto
        {
            Name = e.Name,
            Handler = TypeName(e.EventHandlerType),
            Routed = e.IsRouted,
        };
        if (e.EventHandlerType?.Type is DelegateDefinition del && del.Parameters.Count >= 2)
        {
            dto.ArgsType = TypeName(del.Parameters[1].ParameterType);
        }
        return dto;
    }

    private static void AddMethods(ClassDefinition c, Dictionary<string, TypeDefinition> included, TypeDto dto)
    {
        var selected = c.Methods.Where(m => m.Modifier == Modifier.Public && m.InterfaceMember == null).ToList();
        foreach (var m in GroupOverloads(selected))
        {
            dto.Methods.Add(m);
        }
        dto.Methods.Sort(CompareMethods);
    }

    private static void AddOverridables(ClassDefinition c, Dictionary<string, TypeDefinition> included, TypeDto dto)
    {
        var selected = c.Methods.Where(m => m.Modifier == Modifier.Protected && (m.IsVirtual || m.IsAbstract) && m.InterfaceMember == null).ToList();
        foreach (var m in GroupOverloads(selected))
        {
            dto.Overridables.Add(m);
        }
        // D-20: the IDL generator synthesises a protected overridable `<Name>Core` for each public
        // virtual method of an automation peer (coretypes.idl runtimeclass AutomationPeer, 47 names:
        // GetName -> GetNameCore, ...). XamlOM models only the public virtual method, so emit the
        // Core overridable here. Scoped to Microsoft.UI.Xaml.Automation.Peers so no other type's
        // ids.lock entries change (T-07-15).
        if (c.FullName.StartsWith("Microsoft.UI.Xaml.Automation.Peers.", StringComparison.Ordinal))
        {
            var existing = new HashSet<string>(dto.Overridables.Select(o => o.Name), StringComparer.Ordinal);
            foreach (var m in c.Methods.Where(m => m.Modifier == Modifier.Public && m.IsVirtual && m.InterfaceMember == null))
            {
                var name = m.Name + "Core";
                if (!existing.Add(name)) continue;
                var dtoMethod = ToMethod(m);
                dtoMethod.Name = name;
                dtoMethod.DefaultOverload = true;
                dtoMethod.IsStatic = false;
                dto.Overridables.Add(dtoMethod);
            }
        }
        dto.Overridables.Sort(CompareMethods);
    }

    private static int CompareMethods(MethodDto a, MethodDto b)
    {
        var c = string.CompareOrdinal(a.Name, b.Name);
        if (c != 0) return c;
        c = string.CompareOrdinal(a.OverloadName ?? "", b.OverloadName ?? "");
        if (c != 0) return c;
        return string.CompareOrdinal(a.Returns, b.Returns);
    }

    /// <summary>XamlOM names overloads by their unique IDL method name (DXamlName) and groups them
    /// with OverloadName (the projected name). api-gen keys the default overload by the projected
    /// name and the rest by overload_name, so the projected name becomes `Name` and the unique IDL
    /// name becomes `OverloadName` on the non-default overloads.</summary>
    private static IEnumerable<MethodDto> GroupOverloads(List<MethodDefinition> methods)
    {
        var groups = new Dictionary<string, List<MethodDefinition>>(StringComparer.Ordinal);
        var order = new List<string>();
        foreach (var m in methods)
        {
            var key = string.IsNullOrEmpty(m.OverloadName) ? m.Name : m.OverloadName;
            if (!groups.TryGetValue(key, out var list))
            {
                list = new List<MethodDefinition>();
                groups[key] = list;
                order.Add(key);
            }
            list.Add(m);
        }
        foreach (var key in order)
        {
            var list = groups[key];
            var defaultMethod = list.FirstOrDefault(m => m.IsDefaultOverload)
                ?? list.FirstOrDefault(m => m.Name == key)
                ?? list[0];
            foreach (var m in list)
            {
                var dto = ToMethod(m);
                if (ReferenceEquals(m, defaultMethod))
                {
                    dto.Name = key;
                    dto.OverloadName = null;
                    dto.DefaultOverload = true;
                }
                else
                {
                    dto.Name = key;
                    dto.OverloadName = m.Name;
                    dto.DefaultOverload = false;
                }
                yield return dto;
            }
        }
    }

    private static MethodDto ToMethod(MethodDefinition m)
    {
        var dto = new MethodDto
        {
            Name = m.Name,
            DefaultOverload = m.IsDefaultOverload,
            IsStatic = m.IsStatic,
            Returns = TypeName(m.ReturnType),
        };
        for (var i = 0; i < m.Parameters.Count; i++)
        {
            var p = m.Parameters[i];
            var name = string.IsNullOrEmpty(p.ParameterType?.Name) ? $"arg{i}" : p.ParameterType!.Name!;
            dto.Params.Add(new ParamDto { Name = name, Type = TypeName(p.ParameterType) });
        }
        return dto;
    }

    public static string TypeName(TypeReference? tr)
    {
        if (tr == null) return "object";
        if (tr.IsVoid) return "void";
        var t = tr.Type;
        if (t != null)
        {
            return t.IsPrimitive ? PrimitiveName(t.FullName) : t.FullName;
        }
        return string.IsNullOrEmpty(tr.Name) ? "object" : tr.Name;
    }

    private static string PrimitiveName(string name) => name switch
    {
        "Double" => "f64",
        "Float" or "Single" => "f32",
        "Int32" => "i32",
        "Int64" => "i64",
        "Boolean" => "bool",
        "String" => "string",
        "Object" => "object",
        "Void" => "void",
        _ => name,
    };
}

internal sealed class Report
{
    /// <summary>Public, non-private-projection XamlOM ns.Classes entries in Microsoft.UI.Xaml*
    /// namespaces (classes + interfaces + structs): the RESEARCH probe's "843 classes" measure.</summary>
    public int XamlClassEntries;
    public int XamlClassUnique;
    public int XamlEnumEntries;
    public int Classes;
    public int Interfaces;
    public int Structs;
    public int Enums;
    public int Properties;
    public int Attached;
    public int Events;
    public int RoutedEvents;
    public int Methods;
    public int Overridables;
    public int TemplateParts;
    public List<(string Name, string Kind)> Excluded = new();
    public List<string> ClosureAdded = new();
    public List<string> SkippedInvalidName = new();

    public List<string> Counts => new()
    {
        $"classes={Classes} interfaces={Interfaces} structs={Structs} enums={Enums}",
        $"properties={Properties} attached={Attached} events={Events} routed_events={RoutedEvents} methods={Methods} overridables={Overridables} template_parts={TemplateParts}",
        $"public_xaml_class_count={XamlClassEntries} unique={XamlClassUnique} xaml_public_enums={XamlEnumEntries}",
        $"idl_excluded={Excluded.Count} closure_added={ClosureAdded.Count} invalid_names_skipped={SkippedInvalidName.Count}",
    };

    public string RenderIdlCheck(string commit, IdlIndex idl)
    {
        var sb = new StringBuilder();
        sb.AppendLine("# XamlOM vs IDL check (D-03)");
        sb.AppendLine();
        sb.AppendLine($"Generated by `tools/xamlom-extract` from winui@{commit} — do not edit.");
        sb.AppendLine("Source of the check: every `*.idl` under `src/dxaml/xcp/dxaml/idl/winrt/` at the same commit.");
        sb.AppendLine();
        sb.AppendLine("## Counts");
        sb.AppendLine();
        sb.AppendLine("| Kind | Included |");
        sb.AppendLine("|------|----------|");
        sb.AppendLine($"| classes | {Classes} |");
        sb.AppendLine($"| interfaces | {Interfaces} |");
        sb.AppendLine($"| structs | {Structs} |");
        sb.AppendLine($"| enums | {Enums} |");
        sb.AppendLine($"| properties | {Properties} ({Attached} attached) |");
        sb.AppendLine($"| events | {Events} ({RoutedEvents} routed) |");
        sb.AppendLine($"| methods | {Methods} (+ {Overridables} overridables) |");
        sb.AppendLine($"| template parts | {TemplateParts} |");
        sb.AppendLine($"| public XamlOM class count for `Microsoft.UI.Xaml*` (class + interface + struct entries before the IDL check; the RESEARCH probe's 843 measure) | {XamlClassEntries} |");
        sb.AppendLine($"| unique types after grouping generic instantiations | {XamlClassUnique} |");
        sb.AppendLine($"| excluded by the IDL check | {Excluded.Count} |");
        sb.AppendLine($"| types added by the struct/enum closure | {ClosureAdded.Count} |");
        sb.AppendLine($"| public `Microsoft.UI.Xaml*` enums | {XamlEnumEntries} |");
        sb.AppendLine();
        sb.AppendLine("## IDL check");
        sb.AppendLine();
        sb.AppendLine($"- IDL files read: {idl.Files}");
        sb.AppendLine($"- public type names declared in the IDL (runtimeclass, struct, enum, interface, delegate): {idl.PublicNames.Count}");
        sb.AppendLine($"- XamlOM types absent from the public IDL and excluded: {Excluded.Count}");
        sb.AppendLine();
        if (Excluded.Count > 0)
        {
            sb.AppendLine("| Excluded type | Kind |");
            sb.AppendLine("|---------------|------|");
            foreach (var (name, kind) in Excluded)
            {
                sb.AppendLine($"| `{name}` | {kind} |");
            }
            sb.AppendLine();
        }
        if (ClosureAdded.Count > 0)
        {
            sb.AppendLine("## Referenced structs and enums added by the closure");
            sb.AppendLine();
            foreach (var name in ClosureAdded.OrderBy(n => n, StringComparer.Ordinal))
            {
                sb.AppendLine($"- `{name}`");
            }
            sb.AppendLine();
        }
        if (SkippedInvalidName.Count > 0)
        {
            sb.AppendLine("## Skipped: type names that are not valid api-gen identifiers");
            sb.AppendLine();
            foreach (var name in SkippedInvalidName.OrderBy(n => n, StringComparer.Ordinal))
            {
                sb.AppendLine($"- `{name}`");
            }
            sb.AppendLine();
        }
        return sb.ToString();
    }
}

/// <summary>Public type names declared in the pinned WinRT IDL tree. Declarations contracted to
/// PrivateApiContract are internal and do not count as public. `declare { ... }` blocks (generic
/// interface instantiations) are skipped.</summary>
internal sealed class IdlIndex
{
    public int Files;
    public HashSet<string> PublicNames { get; } = new(StringComparer.Ordinal);
    /// <summary>Every dotted identifier token in the IDL text: public interfaces defined outside
    /// this tree (e.g. Automation.Provider.IInvokeProvider) are referenced by full name from
    /// runtimeclass declarations, so a full-name reference counts as present in the IDL.</summary>
    public HashSet<string> ReferencedFullNames { get; } = new(StringComparer.Ordinal);

    private static readonly Regex NamespaceRe = new(@"^namespace\s+([A-Za-z_][\w.]*)", RegexOptions.Compiled);
    // runtimeclass Foo / struct Foo / enum Foo / interface Foo [requires ...] / delegate <ret> Foo(
    private static readonly Regex DeclRe = new(@"^(?:(?:unsealed\s+)?runtimeclass|struct|enum|interface)\s+([A-Za-z_]\w*)|^delegate\s+[^(]*\b([A-Za-z_]\w*)\s*\(", RegexOptions.Compiled);
    private static readonly Regex DottedRe = new(@"\b[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)+\b", RegexOptions.Compiled);

    public static IdlIndex Load(string dir)
    {
        var index = new IdlIndex();
        foreach (var file in Directory.EnumerateFiles(dir, "*.idl", SearchOption.AllDirectories)
                     .OrderBy(f => f, StringComparer.Ordinal))
        {
            index.Files++;
            index.ParseFile(file);
        }
        return index;
    }

    private void ParseFile(string path)
    {
        var lines = File.ReadAllLines(path);
        var nsStack = new Stack<(string Name, int Depth)>();
        var attrs = new List<string>();
        string? pendingNs = null;
        var depth = 0;
        var inDeclare = false;
        var declareDepth = -1;

        foreach (var raw in lines)
        {
            var line = StripComment(raw);
            var trimmed = line.Trim();
            if (trimmed.Length == 0) continue;

            foreach (Match m in DottedRe.Matches(trimmed))
            {
                ReferencedFullNames.Add(m.Value);
            }

            var opens = Count(line, '{');
            var closes = Count(line, '}');

            if (!inDeclare)
            {
                var ns = NamespaceRe.Match(trimmed);
                if (ns.Success)
                {
                    pendingNs = ns.Groups[1].Value;
                    attrs.Clear();
                }
                else if (trimmed.StartsWith('['))
                {
                    attrs.Add(trimmed);
                }
                else
                {
                    var decl = DeclRe.Match(trimmed);
                    if (decl.Success && nsStack.Count > 0)
                    {
                        var simple = decl.Groups[1].Success ? decl.Groups[1].Value : decl.Groups[2].Value;
                        var name = nsStack.Peek().Name + "." + simple;
                        var isPrivate = attrs.Any(a => a.Contains("PrivateApiContract", StringComparison.Ordinal));
                        if (!isPrivate) PublicNames.Add(name);
                        attrs.Clear();
                    }
                    else
                    {
                        if (!trimmed.StartsWith("declare", StringComparison.Ordinal)) attrs.Clear();
                    }
                    if (trimmed.StartsWith("declare", StringComparison.Ordinal) && trimmed.Contains('{'))
                    {
                        inDeclare = true;
                        declareDepth = depth + 1;
                    }
                }
            }

            if (pendingNs != null && opens > 0)
            {
                depth++;
                nsStack.Push((pendingNs, depth));
                pendingNs = null;
                opens--;
            }
            depth += opens - closes;
            while (nsStack.Count > 0 && depth < nsStack.Peek().Depth) nsStack.Pop();
            if (inDeclare && depth < declareDepth)
            {
                inDeclare = false;
                declareDepth = -1;
            }
        }
    }

    private static string StripComment(string line)
    {
        var i = line.IndexOf("//", StringComparison.Ordinal);
        return i >= 0 ? line[..i] : line;
    }

    private static int Count(string line, char ch)
    {
        var n = 0;
        foreach (var c in line) if (c == ch) n++;
        return n;
    }
}

internal sealed class SourceDoc
{
    public List<TypeDto> Types { get; set; } = new();
}

internal sealed class TypeDto
{
    public string Name { get; set; } = "";
    public string Kind { get; set; } = "class";
    public string? Base { get; set; }
    public List<string> Flags { get; set; } = new();
    public List<PropertyDto> Properties { get; set; } = new();
    public List<EventDto> Events { get; set; } = new();
    public List<MethodDto> Methods { get; set; } = new();
    public List<MethodDto> Overridables { get; set; } = new();
    public List<EnumValueDto> EnumValues { get; set; } = new();
    public List<FieldDto> Fields { get; set; } = new();
    public List<TemplatePartDto> TemplateParts { get; set; } = new();
}

internal sealed class PropertyDto
{
    public string Name { get; set; } = "";
    public string ValueType { get; set; } = "object";
    public List<string> Flags { get; set; } = new();
    public string? TargetType { get; set; }
}

internal sealed class EventDto
{
    public string Name { get; set; } = "";
    public string Handler { get; set; } = "";
    public string? ArgsType { get; set; }
    public bool Routed { get; set; }
}

internal sealed class MethodDto
{
    public string Name { get; set; } = "";
    public string? OverloadName { get; set; }
    public bool DefaultOverload { get; set; } = true;
    public bool IsStatic { get; set; }
    public List<ParamDto> Params { get; set; } = new();
    public string Returns { get; set; } = "void";
}

internal sealed class ParamDto
{
    public string Name { get; set; } = "";
    public string Type { get; set; } = "object";
}

internal sealed class EnumValueDto
{
    public string Name { get; set; } = "";
    public long Value { get; set; }
}

internal sealed class FieldDto
{
    public string Name { get; set; } = "";
    public string Type { get; set; } = "object";
}

internal sealed class TemplatePartDto
{
    public string Name { get; set; } = "";
    public string Type { get; set; } = "object";
}

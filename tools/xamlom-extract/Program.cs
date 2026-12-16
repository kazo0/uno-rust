using System.Reflection;
using System.Text.Json;
using System.Text.Json.Serialization;
using OM;

namespace XamlomExtract;

// XamlOM extractor (D-01): runs WinUI's own model builder (XamlOM.NewBuilders.ModelFactory.Create)
// over the four pinned XamlOM assemblies and writes the result in the api-gen source schema
// (api/sources/xamlom.json). Never shipped, never hand-edited (D-02).
// Usage: xamlom-extract --winui-commit <sha> --out <file>
//
// Tracer: serialises only Microsoft.UI.Xaml.UIElement (properties and events) so the pipeline
// can be proven before the full extraction lands.

internal static class Program
{
    private static readonly JsonSerializerOptions Options = new()
    {
        WriteIndented = true,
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

            var uiElement = ctx.Namespaces
                .SelectMany(n => n.Classes)
                .FirstOrDefault(c => c.FullName == "Microsoft.UI.Xaml.UIElement");
            if (uiElement == null)
            {
                Console.Error.WriteLine("Microsoft.UI.Xaml.UIElement not found in the XamlOM context");
                return 1;
            }

            var doc = new SourceDoc();
            doc.Types.Add(ToType(uiElement));

            var fullOut = Path.GetFullPath(outPath);
            var dir = Path.GetDirectoryName(fullOut);
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
            File.WriteAllText(fullOut, JsonSerializer.Serialize(doc, Options) + "\n");
            Console.WriteLine($"winui@{commit}: tracer wrote {doc.Types[0].Properties.Count} properties, {doc.Types[0].Events.Count} events for {uiElement.FullName}");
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
        Console.Error.WriteLine("usage: xamlom-extract --winui-commit <sha> --out <file>");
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

    private static TypeDto ToType(ClassDefinition c)
    {
        var dto = new TypeDto
        {
            Name = c.FullName,
            Kind = "class",
        };
        foreach (var p in c.Properties)
        {
            if (p.Modifier != Modifier.Public) continue;
            dto.Properties.Add(ToProperty(p, attached: false));
        }
        foreach (var p in c.DeclaredAttachedProperties)
        {
            if (p.Modifier != Modifier.Public) continue;
            dto.Properties.Add(ToProperty(p, attached: true));
        }
        foreach (var e in c.Events)
        {
            if (e.Modifier != Modifier.Public) continue;
            dto.Events.Add(ToEvent(e));
        }
        dto.Properties.Sort((a, b) => string.CompareOrdinal(a.Name, b.Name));
        dto.Events.Sort((a, b) => string.CompareOrdinal(a.Name, b.Name));
        return dto;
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

    private static string TypeName(TypeReference? tr)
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

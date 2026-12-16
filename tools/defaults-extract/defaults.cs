// Defaults extractor: WinUI's CDependencyProperty::GetDefaultValue switch -> api/sources/defaults.json
//
//   dotnet run tools/defaults-extract/defaults.cs [-- --winui DIR --commit SHA --model FILE --out DIR]
//
// Run from the repo root. Reads the pinned WinUI C++ through `git show` (never the working tree),
// parses the literal case groups, resolves KnownPropertyIndex names against api/model/uno-api.json
// and writes api/sources/defaults.json. Properties not listed use WinUI's zero-of-type rule
// ("Native objects almost always have default values of 0", DependencyProperty.cpp:114).

using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

const string DpPath = "src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp";

var opts = ParseArgs(args);
string winuiDir = opts.GetValueOrDefault("winui") ?? "X:/src/microsoft-ui-xaml";
string commit = opts.GetValueOrDefault("commit") ?? "14364e6c";
string modelPath = opts.GetValueOrDefault("model") ?? "api/model/uno-api.json";
string outDir = opts.GetValueOrDefault("out") ?? "api/sources";

var model = Model.Load(modelPath);
var dpLines = GitShow(winuiDir, commit, DpPath).Replace("\r\n", "\n").Split('\n');
var consts = ParsePrologueConstants(dpLines);
var strings = ParseStringConstants(dpLines);

var entries = new SortedDictionary<string, DefaultEntry>(StringComparer.Ordinal);
var computed = new SortedDictionary<string, ComputedEntry>(StringComparer.Ordinal);
var unresolved = new SortedDictionary<string, string>(StringComparer.Ordinal);

int funcStart = FindLine(dpLines, "CDependencyProperty::GetDefaultValue(", 0);
if (funcStart < 0) throw new InvalidOperationException($"GetDefaultValue not found in {DpPath}");
int switchStart = FindLine(dpLines, "switch (m_nIndex)", funcStart);
int switchEnd = FindLine(dpLines, "if (GetPropertyType()->IsEnum())", switchStart);
if (switchStart < 0 || switchEnd < 0) throw new InvalidOperationException("GetDefaultValue switch not found");

foreach (var group in ParseCaseGroups(dpLines, switchStart, switchEnd))
{
    var body = string.Join("\n", group.Lines.Select(l => l.Text));
    // Groups that branch, call helpers or compute from state are not single literals.
    if (Regex.IsMatch(body, @"\b(if|switch)\s*\(")) continue;
    if (Regex.Matches(body, "defaultValue->").Count != 1) continue;
    var setter = Regex.Match(body, @"defaultValue->(SetFloat|SetDouble|SetBool|SetSigned|SetString|SetNull|SetEnum|Set|WrapThickness|WrapCornerRadius|WrapPoint|WrapSize|WrapGridLength|SetColor)\s*(?:<[^>]+>)?\s*\(([^;]*)\)\s*;");
    if (!setter.Success) continue;
    string kind = setter.Groups[1].Value;
    string arg = setter.Groups[2].Value.Trim();
    if (kind == "Set") arg = FirstArg(arg);
    int setterLine = group.Lines.First(l => l.Text.Contains($"defaultValue->{kind}")).Line;
    string source = $"winui@{commit} {DpPath}:{setterLine}";

    string? literal = kind switch
    {
        "SetFloat" or "SetDouble" => EvalFloat(arg, consts),
        "SetSigned" => EvalSigned(arg),
        "SetBool" => EvalBool(arg),
        "SetNull" => "null",
        "SetString" => EvalString(arg, strings),
        "Set" when EvalBool(arg) is not null => EvalBool(arg),
        "Set" or "SetEnum" => EvalEnum(arg, consts),
        _ => null,
    };
    if (literal is null) continue;

    foreach (var label in group.Labels)
    {
        var (shortName, propName) = SplitLabel(label);
        if (!model.TryResolve(shortName, propName, out var key, out var valueType))
        {
            unresolved[label] = "not in model";
            continue;
        }
        if (model.IsEnum(valueType) && !model.HasEnumValue(valueType, literal)) continue;
        entries[key] = new DefaultEntry(literal, source);
    }
}

var jsonOpts = new JsonWriterOptions { Indented = true, IndentCharacter = ' ', IndentSize = 2, NewLine = "\n" };
using var ms = new MemoryStream();
using (var w = new Utf8JsonWriter(ms, jsonOpts))
{
    w.WriteStartObject();
    w.WritePropertyName("defaults");
    w.WriteStartObject();
    foreach (var (key, entry) in entries)
    {
        w.WritePropertyName(key);
        w.WriteStartObject();
        w.WriteString("value", entry.Value);
        w.WriteString("source", entry.Source);
        w.WriteEndObject();
    }
    w.WriteEndObject();
    w.WritePropertyName("computed");
    w.WriteStartArray();
    foreach (var c in computed.Values)
    {
        w.WriteStartObject();
        w.WriteString("property", c.Property);
        w.WriteString("source", c.Source);
        w.WriteString("owner", c.Owner);
        w.WriteEndObject();
    }
    w.WriteEndArray();
    w.WriteEndObject();
}
var text = Encoding.UTF8.GetString(ms.ToArray()) + "\n";
Directory.CreateDirectory(outDir);
File.WriteAllText(Path.Combine(outDir, "defaults.json"), text, new UTF8Encoding(false));
Console.WriteLine($"defaults: {entries.Count} entries, computed: {computed.Count}, unresolved: {unresolved.Count}");

// ---------------------------------------------------------------- helpers

static Dictionary<string, string> ParseArgs(string[] args)
{
    var d = new Dictionary<string, string>(StringComparer.Ordinal);
    for (int i = 0; i < args.Length; i++)
    {
        if (!args[i].StartsWith("--") || i + 1 >= args.Length) continue;
        d[args[i][2..]] = args[++i];
    }
    return d;
}

static string GitShow(string repo, string commit, string path)
{
    var psi = new ProcessStartInfo("git")
    {
        RedirectStandardOutput = true,
        RedirectStandardError = true,
        UseShellExecute = false,
        StandardOutputEncoding = Encoding.UTF8,
    };
    psi.ArgumentList.Add("-C");
    psi.ArgumentList.Add(repo);
    psi.ArgumentList.Add("show");
    psi.ArgumentList.Add($"{commit}:{path}");
    using var p = Process.Start(psi) ?? throw new InvalidOperationException("cannot start git");
    string stdout = p.StandardOutput.ReadToEnd();
    string stderr = p.StandardError.ReadToEnd();
    p.WaitForExit();
    if (p.ExitCode != 0) throw new InvalidOperationException($"git show {commit}:{path} failed: {stderr.Trim()}");
    return stdout;
}

static int FindLine(string[] lines, string needle, int from)
{
    for (int i = from; i < lines.Length; i++)
        if (lines[i].Contains(needle)) return i;
    return -1;
}

static Dictionary<string, string> ParsePrologueConstants(string[] lines)
{
    var d = new Dictionary<string, string>(StringComparer.Ordinal);
    var re = new Regex(@"^\s*const\s+[\w:<>]+\s+(\w+)\s*=\s*(.+?);");
    foreach (var line in lines)
    {
        var m = re.Match(line);
        if (!m.Success) continue;
        string value = Regex.Replace(m.Groups[2].Value, @"//.*$", "").Trim();
        d[m.Groups[1].Value] = value;
    }
    return d;
}

static Dictionary<string, string> ParseStringConstants(string[] lines)
{
    var d = new Dictionary<string, string>(StringComparer.Ordinal);
    var re = new Regex(@"DECLARE_CONST_XSTRING_PTR_STORAGE\(\s*(\w+)\s*,\s*L""([^""]*)""\s*\)");
    foreach (var line in lines)
    {
        var m = re.Match(line);
        if (m.Success) d[m.Groups[1].Value] = m.Groups[2].Value;
    }
    return d;
}

static List<CaseGroup> ParseCaseGroups(string[] lines, int start, int end)
{
    var groups = new List<CaseGroup>();
    CaseGroup? cur = null;
    var labelRe = new Regex(@"^    case KnownPropertyIndex::(\w+):");
    for (int i = start; i < end; i++)
    {
        var m = labelRe.Match(lines[i]);
        if (m.Success)
        {
            if (cur is null || cur.Lines.Any(l => l.Text.Trim().Length > 0))
            {
                cur = new CaseGroup();
                groups.Add(cur);
            }
            cur.Labels.Add(m.Groups[1].Value);
        }
        else if (cur is not null)
        {
            cur.Lines.Add((i + 1, lines[i]));
        }
    }
    return groups;
}

static (string, string) SplitLabel(string label)
{
    int i = label.IndexOf('_');
    return i < 0 ? (label, "") : (label[..i], label[(i + 1)..]);
}

static string? EvalFloat(string expr, Dictionary<string, string> consts)
{
    expr = Unwrap(expr.Trim());
    if (expr == "XDOUBLE_NAN" || expr == "NaN") return "NaN";
    if (expr == "XFLOAT_INF" || expr == "CDependencyObject::PositiveInfinity" || expr == "Infinity") return "Infinity";
    if (consts.TryGetValue(expr, out var c)) return EvalFloat(c, consts);
    if (double.TryParse(expr.TrimEnd('f', 'F', 'd', 'D'), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var v))
    {
        string s = v.ToString("R", System.Globalization.CultureInfo.InvariantCulture);
        if (!s.Contains('.') && !s.Contains('e') && !s.Contains('E')) s += ".0";
        return s;
    }
    return null;
}

static string? EvalSigned(string expr)
{
    expr = Unwrap(expr.Trim());
    if (expr == "XINT32_MAX") return "2147483647";
    if (int.TryParse(expr, out var v)) return v.ToString(System.Globalization.CultureInfo.InvariantCulture);
    return null;
}

static string? EvalBool(string expr)
{
    expr = Unwrap(expr.Trim());
    return expr switch
    {
        "TRUE" or "true" => "true",
        "FALSE" or "false" => "false",
        _ => null,
    };
}

static string? EvalString(string expr, Dictionary<string, string> strings)
{
    expr = expr.Trim();
    if (expr == "xstring_ptr::NullString()") return "null";
    var m = Regex.Match(expr, @"^xstring_ptr\(\s*(\w+)\s*\)$");
    if (m.Success && strings.TryGetValue(m.Groups[1].Value, out var s)) return s;
    return null;
}

static string? EvalEnum(string expr, Dictionary<string, string> consts)
{
    expr = Unwrap(expr.Trim());
    if (expr.Contains("CoreFontWeight::"))
    {
        string name = expr[(expr.LastIndexOf("::", StringComparison.Ordinal) + 2)..];
        return name switch
        {
            "Thin" => "100",
            "ExtraLight" => "200",
            "Light" => "300",
            "SemiLight" => "350",
            "Normal" => "400",
            "Medium" => "500",
            "SemiBold" => "600",
            "Bold" => "700",
            "ExtraBold" => "800",
            "Black" => "900",
            "ExtraBlack" => "950",
            _ => null,
        };
    }
    if (expr == "TAB_NAVIGATION_NOTSET") return "3";
    if (consts.TryGetValue(expr, out var c)) return EvalEnum(c, consts);
    int sep = expr.LastIndexOf("::", StringComparison.Ordinal);
    string token = sep >= 0 ? expr[(sep + 2)..] : expr;
    int us = token.LastIndexOf('_');
    if (us >= 0) token = token[(us + 1)..];
    return Regex.IsMatch(token, @"^[A-Za-z_]\w*$") ? token : null;
}

static string FirstArg(string expr)
{
    int depth = 0;
    for (int i = 0; i < expr.Length; i++)
    {
        char c = expr[i];
        if (c == '(') depth++;
        else if (c == ')') depth--;
        else if (c == ',' && depth == 0) return expr[..i].Trim();
    }
    return expr.Trim();
}

static string Unwrap(string expr)
{
    var m = Regex.Match(expr, @"^static_cast<[^>]+>\((.*)\)$");
    if (m.Success) return m.Groups[1].Value.Trim();
    m = Regex.Match(expr, @"^reinterpret_cast<[^>]+>\((.*)\)$");
    if (m.Success) return m.Groups[1].Value.Trim();
    return expr;
}

// ---------------------------------------------------------------- types

sealed class CaseGroup
{
    public List<string> Labels { get; } = new();
    public List<(int Line, string Text)> Lines { get; } = new();
}

sealed record DefaultEntry(string Value, string Source);

sealed record ComputedEntry(string Property, string Source, string Owner);

sealed class Model
{
    private Dictionary<(string, string), (string Key, string ValueType)> _props = new();
    private Dictionary<string, HashSet<string>> _enums = new(StringComparer.Ordinal);

    public static Model Load(string path)
    {
        var m = new Model();
        using var doc = JsonDocument.Parse(File.ReadAllText(path));
        foreach (var t in doc.RootElement.GetProperty("types").EnumerateArray())
        {
            string name = t.GetProperty("name").GetString()!;
            string shortName = name[(name.LastIndexOf('.') + 1)..];
            string kind = t.GetProperty("kind").GetString()!;
            if (kind == "enum" && t.TryGetProperty("enum_values", out var evs))
            {
                var set = new HashSet<string>(StringComparer.Ordinal);
                foreach (var ev in evs.EnumerateArray()) set.Add(ev.GetProperty("name").GetString()!);
                m._enums[name] = set;
            }
            if (t.TryGetProperty("properties", out var ps))
            {
                foreach (var p in ps.EnumerateArray())
                {
                    string pname = p.GetProperty("name").GetString()!;
                    string vt = p.TryGetProperty("value_type", out var vte) ? vte.GetString()! : "";
                    m._props[(shortName, pname)] = (name + "." + pname, vt);
                }
            }
        }
        return m;
    }

    public bool TryResolve(string shortName, string propName, out string key, out string valueType)
    {
        if (_props.TryGetValue((shortName, propName), out var hit))
        {
            key = hit.Key;
            valueType = hit.ValueType;
            return true;
        }
        key = "";
        valueType = "";
        return false;
    }

    public bool IsEnum(string typeName) => _enums.ContainsKey(typeName);

    public bool HasEnumValue(string typeName, string name) =>
        _enums.TryGetValue(typeName, out var set) && set.Contains(name);
}

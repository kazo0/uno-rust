// Defaults extractor: WinUI's dependency-property defaults -> api/sources/defaults.json
//
//   dotnet run tools/defaults-extract/defaults.cs [-- --winui DIR --commit SHA --model FILE --out DIR]
//
// Run from the repo root. Reads the pinned WinUI C++ through `git show` (never the working tree),
// parses the literal case groups of CDependencyProperty::GetDefaultValue plus the inherited
// defaults (GetDefaultInheritedPropertyValue and InheritedProperties::GetDefaultValue),
// resolves KnownPropertyIndex names against api/model/uno-api.json and writes
// api/sources/defaults.json and api/sources/defaults-check.md.
// Properties not listed in `defaults` or `computed` use WinUI's zero-of-type rule
// ("Native objects almost always have default values of 0", DependencyProperty.cpp:114).

using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

const string DpPath = "src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp";
const string CoreDpPath = "src/dxaml/xcp/core/dll/xcpcore.cpp";
const string InheritedPath = "src/dxaml/xcp/core/text/common/InheritedProperties.cpp";
const string DpHdrPath = "src/dxaml/xcp/core/inc/CDependencyObject.h";
const string ListChromePath = "src/dxaml/xcp/core/inc/ListViewBaseItemChrome.h";
const string UiElementHdrPath = "src/dxaml/xcp/core/inc/uielement.h";

var opts = ParseArgs(args);
string winuiDir = opts.GetValueOrDefault("winui") ?? "X:/src/microsoft-ui-xaml";
string commit = opts.GetValueOrDefault("commit") ?? "14364e6c";
string modelPath = opts.GetValueOrDefault("model") ?? "api/model/uno-api.json";
string outDir = opts.GetValueOrDefault("out") ?? "api/sources";

var model = Model.Load(modelPath);
var dpLines = GitShow(winuiDir, commit, DpPath).Replace("\r\n", "\n").Split('\n');
var consts = ParsePrologueConstants(dpLines);
var strings = ParseStringConstants(dpLines);
var structConsts = ParseStructConstants(dpLines);
foreach (var (path, lines) in new[]
{
    (DpHdrPath, GitShow(winuiDir, commit, DpHdrPath).Replace("\r\n", "\n").Split('\n')),
    (ListChromePath, GitShow(winuiDir, commit, ListChromePath).Replace("\r\n", "\n").Split('\n')),
})
{
    foreach (var (k, v) in ParseStructConstants(lines)) structConsts[k] = v;
}
var uiElementLines = GitShow(winuiDir, commit, UiElementHdrPath).Replace("\r\n", "\n").Split('\n');
var tabNav = Regex.Match(string.Join("\n", uiElementLines), @"#define\s+TAB_NAVIGATION_NOTSET\s+\(static_cast<[^>]+>\((\d+)\)\)");
if (tabNav.Success) consts["TAB_NAVIGATION_NOTSET"] = tabNav.Groups[1].Value;

var entries = new SortedDictionary<string, DefaultEntry>(StringComparer.Ordinal);
var computed = new SortedDictionary<string, ComputedEntry>(StringComparer.Ordinal);
var unresolved = new SortedDictionary<string, string>(StringComparer.Ordinal);
int inheritedLiterals = 0;

int funcStart = FindLine(dpLines, "CDependencyProperty::GetDefaultValue(", 0);
if (funcStart < 0) throw new InvalidOperationException($"GetDefaultValue not found in {DpPath}");
int switchStart = FindLine(dpLines, "switch (m_nIndex)", funcStart);
int switchEnd = FindLine(dpLines, "if (GetPropertyType()->IsEnum())", switchStart);
if (switchStart < 0 || switchEnd < 0) throw new InvalidOperationException("GetDefaultValue switch not found");
foreach (var group in ParseCaseGroups(dpLines, switchStart, switchEnd, "^    case KnownPropertyIndex::"))
    ProcessGroup(DpPath, group, inherited: false);

// Inherited defaults: GetDefaultInheritedPropertyValue (xcpcore.cpp).
var coreLines = GitShow(winuiDir, commit, CoreDpPath).Replace("\r\n", "\n").Split('\n');
int coreFn = FindLine(coreLines, "CCoreServices::GetDefaultInheritedPropertyValue", 0);
int coreSwitch = FindLine(coreLines, "switch (nUserIndex)", coreFn);
int coreEnd = FindLine(coreLines, "default:", coreSwitch);
if (coreFn < 0 || coreSwitch < 0 || coreEnd < 0) throw new InvalidOperationException("GetDefaultInheritedPropertyValue switch not found");
foreach (var group in ParseCaseGroups(coreLines, coreSwitch, coreEnd, "^        case KnownPropertyIndex::"))
    ProcessGroup(CoreDpPath, group, inherited: true);

// Inherited-attached storage-group defaults (InheritedProperties.cpp).
var inhLines = GitShow(winuiDir, commit, InheritedPath).Replace("\r\n", "\n").Split('\n');
int inhFn = FindLine(inhLines, "InheritedProperties::GetDefaultValue", 0);
int inhSwitch = FindLine(inhLines, "switch (userIndex)", inhFn);
int inhEnd = FindLine(inhLines, "default:", inhSwitch);
if (inhFn < 0 || inhSwitch < 0 || inhEnd < 0) throw new InvalidOperationException("InheritedProperties::GetDefaultValue switch not found");
foreach (var group in ParseCaseGroups(inhLines, inhSwitch, inhEnd, "^    case KnownPropertyIndex::"))
    ProcessGroup(InheritedPath, group, inherited: true);

// ---------------------------------------------------------------- output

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
Directory.CreateDirectory(outDir);
File.WriteAllText(Path.Combine(outDir, "defaults.json"), Encoding.UTF8.GetString(ms.ToArray()) + "\n", new UTF8Encoding(false));

int zeroOfType = model.PropertyCount - entries.Count - computed.Count;
var md = new StringBuilder();
md.AppendLine("# Defaults check: WinUI vs Uno");
md.AppendLine();
md.AppendLine("Generated by `tools/defaults-extract/defaults.cs` from the pinned upstream sources. Do not edit.");
md.AppendLine();
md.AppendLine("## Summary");
md.AppendLine();
md.AppendLine($"- WinUI literal defaults: **{entries.Count}** (of which inherited: {inheritedLiterals})");
md.AppendLine($"- Computed defaults: **{computed.Count}** (each with an owner phase)");
md.AppendLine($"- Zero-of-type: **{zeroOfType}** model properties not listed (WinUI: \"Native objects almost always have default values of 0\", `{DpPath}:114`)");
md.AppendLine($"- Unresolved KnownPropertyIndex names: **{unresolved.Count}**");
md.AppendLine();
md.AppendLine("## Unresolved KnownPropertyIndex names");
md.AppendLine();
md.AppendLine("| Name | Reason |");
md.AppendLine("|------|--------|");
foreach (var (name, reason) in unresolved) md.AppendLine($"| `{name}` | {reason} |");
md.AppendLine();
File.WriteAllText(Path.Combine(outDir, "defaults-check.md"), md.ToString().Replace("\r\n", "\n"), new UTF8Encoding(false));
Console.WriteLine($"defaults: {entries.Count} entries (inherited {inheritedLiterals}), computed: {computed.Count}, unresolved: {unresolved.Count}, zero-of-type: {zeroOfType}");

// ---------------------------------------------------------------- group processing

void ProcessGroup(string path, CaseGroup group, bool inherited)
{
    var body = string.Join("\n", group.Lines.Select(l => l.Text));
    bool complex = Regex.IsMatch(body, @"\b(if|switch)\s*\(");
    int setterCount = Regex.Matches(body, @"(?:defaultValue|pValue|pDefaultValue)->").Count;

    string? literal = null;
    int setterLine = 0;
    if (!complex && setterCount == 1)
    {
        var m = Regex.Match(body, @"(?:defaultValue|pValue|pDefaultValue)->(SetFloat|SetDouble|SetBool|SetSigned|SetString|SetNull|SetEnum|Set|SetObjectNoRef|WrapThickness|WrapCornerRadius|WrapPoint|WrapSize|WrapGridLength|SetColor)\s*(?:<[^>]+>)?\s*\(([^;]*)\)\s*;");
        if (m.Success)
        {
            string kind = m.Groups[1].Value;
            string arg = m.Groups[2].Value.Trim();
            if (kind == "Set") arg = FirstArg(arg);
            setterLine = group.Lines.First(l => l.Text.Contains($"->{kind}")).Line;
            literal = kind switch
            {
                "SetFloat" or "SetDouble" => EvalFloat(arg, consts),
                "SetSigned" => EvalSigned(arg),
                "SetBool" => EvalBool(arg),
                "SetNull" => "null",
                "SetObjectNoRef" => arg == "nullptr" ? "null" : null,
                "SetString" => EvalString(arg, strings),
                "Set" when EvalBool(arg) is not null => EvalBool(arg),
                "Set" or "SetEnum" => EvalEnum(arg, consts),
                "WrapThickness" or "WrapCornerRadius" or "WrapPoint" or "WrapSize" => EvalStruct(arg, structConsts),
                _ => null,
            };
        }
    }

    string source = literal is not null
        ? $"winui@{commit} {path}:{setterLine}"
        : $"winui@{commit} {path}:{ComputedLine(group)}";

    foreach (var label in group.Labels)
    {
        var (shortName, propName) = SplitLabel(label);
        if (!model.TryResolve(shortName, propName, out var key, out var valueType))
        {
            unresolved[label] = "not in model (internal/private type or property)";
            continue;
        }
        if (literal is not null)
        {
            if (model.IsEnum(valueType) && !model.HasEnumValue(valueType, literal) && !Regex.IsMatch(literal, @"^-?\d+$"))
                throw new InvalidOperationException($"{key}: literal {literal:?} is not a value of enum {valueType} ({path}:{setterLine})");
            entries[key] = new DefaultEntry(literal, source);
            if (inherited) inheritedLiterals++;
        }
        else
        {
            computed[key] = new ComputedEntry(key, source, OwnerFor(key));
        }
    }
}

static int ComputedLine(CaseGroup group)
{
    var marker = new Regex(@"GetDefaultValueFromPeer|GetDefaultSelectionHighlightColor|GetDefaultFocusVisualBrush|GetDefaultTextControl|GetDefaultFontIconFontFamily|SetDateTime|SetObjectAddRef|SetObjectNoRef|CreateDefaultVO|CreateDefaultValueObject|CContentPresenter::Default|CListViewBaseItemChrome::|GetModernDoubleValue|MAKELCID|IsFeatureEnabled|SetString\(strLanguage\)|switch\s*\(");
    foreach (var (line, text) in group.Lines)
        if (marker.IsMatch(text)) return line;
    foreach (var (line, text) in group.Lines)
        if (Regex.IsMatch(text, @"(?:defaultValue|pValue|pDefaultValue)->")) return line;
    foreach (var (line, text) in group.Lines)
        if (text.Trim().Length > 0) return line;
    return group.Lines.Count > 0 ? group.Lines[0].Line : 0;
}

static string OwnerFor(string key)
{
    var segs = key.Split('.');
    string type = segs.Length >= 2 ? segs[^2] : "";
    if (type is "DatePicker" or "TimePicker" or "RangeBase" or "CalendarView" or "CalendarDatePicker" or "Hub"
        or "ToggleSwitch" or "AutoSuggestBox" or "ComboBox" or "Slider" or "ButtonBase" or "Button" or "CheckBox"
        or "RadioButton" or "ListViewBase" or "ListBox" or "ListView" or "GridView" or "FlipView" or "FlyoutBase"
        or "Flyout" or "MenuFlyout" or "ContentDialog" or "CommandBar" or "AppBar" or "AppBarButton"
        or "AppBarToggleButton" or "SplitView" or "NavigationView" or "TabView" or "TextBox" or "PasswordBox"
        or "RichEditBox" or "ProgressBar" or "ProgressRing" or "NumberBox" or "Expander" or "InfoBar"
        or "SemanticZoom" or "Pivot")
        return "Phase 8";
    if (type is "Timeline" or "Storyboard" or "SplineColorKeyFrame" or "SplineDoubleKeyFrame"
        or "SplinePointKeyFrame" or "DynamicTimeline" or "Binding" or "RelativeSource"
        || type.EndsWith("ThemeTransition", StringComparison.Ordinal)
        || type.EndsWith("ThemeAnimation", StringComparison.Ordinal))
        return "Phase 4";
    if (type is "UIElement" or "FrameworkElement" or "TextBlock" or "RichTextBlock" or "TextElement"
        or "ContentPresenter" or "Run" or "Hyperlink" or "Glyphs")
        return "Phase 3";
    return "Phase 7";
}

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

// Brace-initialised numeric constants: `const XTHICKNESS Name = { 2, 2, 2, 2 };`
static Dictionary<string, string> ParseStructConstants(string[] lines)
{
    var d = new Dictionary<string, string>(StringComparer.Ordinal);
    var re = new Regex(@"(\w+)\s*=\s*\{\s*([^{}]*?)\s*\}");
    foreach (var line in lines)
    {
        var m = re.Match(line);
        if (!m.Success) continue;
        var tokens = m.Groups[2].Value.Split(',').Select(t => t.Trim()).ToArray();
        if (tokens.Length == 0 || !tokens.All(t => double.TryParse(t.TrimEnd('f', 'F'), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out _)))
            continue;
        d[m.Groups[1].Value] = string.Join(",", tokens.Select(t => FormatNum(double.Parse(t.TrimEnd('f', 'F'), System.Globalization.CultureInfo.InvariantCulture))));
    }
    return d;
}

static List<CaseGroup> ParseCaseGroups(string[] lines, int start, int end, string labelPrefix)
{
    var groups = new List<CaseGroup>();
    CaseGroup? cur = null;
    var labelRe = new Regex(labelPrefix + @"(\w+):(?<rest>.*)$");
    for (int i = start; i < end; i++)
    {
        var m = labelRe.Match(lines[i]);
        if (m.Success)
        {
            string rest = m.Groups["rest"].Value;
            if (rest.Trim().Length > 0)
            {
                var g = new CaseGroup();
                g.Labels.Add(m.Groups[1].Value);
                g.Lines.Add((i + 1, rest));
                groups.Add(g);
                cur = null;
            }
            else
            {
                if (cur is null || cur.Lines.Any(l => l.Text.Trim().Length > 0))
                {
                    cur = new CaseGroup();
                    groups.Add(cur);
                }
                cur.Labels.Add(m.Groups[1].Value);
            }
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

static string FormatNum(double v)
{
    string s = v.ToString("R", System.Globalization.CultureInfo.InvariantCulture);
    if (!s.Contains('.') && !s.Contains('e') && !s.Contains('E')) s += ".0";
    return s;
}

static string? EvalFloat(string expr, Dictionary<string, string> consts)
{
    expr = Unwrap(expr.Trim());
    if (expr == "XDOUBLE_NAN" || expr == "NaN") return "NaN";
    if (expr == "XFLOAT_INF" || expr == "CDependencyObject::PositiveInfinity" || expr == "Infinity") return "Infinity";
    if (consts.TryGetValue(expr, out var c)) return EvalFloat(c, consts);
    if (double.TryParse(expr.TrimEnd('f', 'F', 'd', 'D'), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var v))
        return FormatNum(v);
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
    if (consts.TryGetValue(expr, out var c))
        return Regex.IsMatch(c, @"^-?\d+$") ? c : EvalEnum(c, consts);
    int sep = expr.LastIndexOf("::", StringComparison.Ordinal);
    string token = sep >= 0 ? expr[(sep + 2)..] : expr;
    int us = token.LastIndexOf('_');
    if (us >= 0) token = token[(us + 1)..];
    return Regex.IsMatch(token, @"^[A-Za-z_]\w*$") ? token : null;
}

static string? EvalStruct(string expr, Dictionary<string, string> structConsts)
{
    var m = Regex.Match(expr, @"&\s*(?:[\w:]+::)?(\w+)");
    if (m.Success && structConsts.TryGetValue(m.Groups[1].Value, out var v)) return v;
    return null;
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

    public int PropertyCount { get; private set; }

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
                    m.PropertyCount++;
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

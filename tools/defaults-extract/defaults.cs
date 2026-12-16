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
using System.Globalization;
using System.IO.Compression;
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
string unoDir = opts.GetValueOrDefault("uno") ?? "X:/src/uno";
string unoCommit = opts.GetValueOrDefault("uno-commit") ?? "2644c82a6f";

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
var propValueTypes = new Dictionary<string, string>(StringComparer.Ordinal);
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

// ---------------------------------------------------------------- Uno cross-check (D-04)

var uno = UnoScan.Scan(unoDir, unoCommit, model);
var agree = new List<(string Key, DefaultEntry Win, string UnoValue, string UnoSource)>();
var disagree = new List<(string Key, DefaultEntry Win, string UnoValue, string UnoSource)>();
var uncheckedRows = new List<(string Key, DefaultEntry Win, string Expr, string UnoSource, string Reason)>();
var notInUno = new List<(string Key, DefaultEntry Win)>();
foreach (var (key, win) in entries)
{
    var segs = key.Split('.');
    string shortKey = segs[^2] + "." + segs[^1];
    if (!uno.Records.TryGetValue(shortKey, out var recs) || recs.Count == 0)
    {
        notInUno.Add((key, win));
        continue;
    }
    var rec = recs[0];
    string unoSource = $"uno@{unoCommit} {rec.File}:{rec.Line}";
    string vt = propValueTypes.GetValueOrDefault(key, "");
    var (val, reason) = UnoScan.Eval(rec.Expr, model, uno);
    if (val is null)
        uncheckedRows.Add((key, win, UnoScan.Clean(rec.Expr), unoSource, reason ?? "not evaluated"));
    else if (UnoScan.Agree(win.Value, val, vt, model))
        agree.Add((key, win, val, unoSource));
    else
        disagree.Add((key, win, val, unoSource));
}
int sum = agree.Count + disagree.Count + uncheckedRows.Count + notInUno.Count;
if (sum != entries.Count) throw new InvalidOperationException($"cross-check sum {sum} != {entries.Count}");

static string Show(string v) => v.Length == 0 ? "\"\" (empty string)" : v;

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
md.AppendLine($"- Uno cross-check: Agree **{agree.Count}**, Disagree **{disagree.Count}**, Unchecked **{uncheckedRows.Count}**, Not in Uno **{notInUno.Count}** (sums to the WinUI literal count, {entries.Count})");
md.AppendLine();
md.AppendLine($"## Agree ({agree.Count})");
md.AppendLine();
md.AppendLine("Every WinUI literal default that Uno registers with the same value (matched by declaring type short name and property name; evaluated literal, enum member, box constant or `new FontWeight(N)`).");
md.AppendLine();
md.AppendLine($"## Disagree ({disagree.Count})");
md.AppendLine();
if (disagree.Count == 0)
{
    md.AppendLine("None.");
}
else
{
    md.AppendLine("| Property | WinUI | Uno |");
    md.AppendLine("|----------|-------|-----|");
    foreach (var (key, win, unoValue, unoSource) in disagree)
        md.AppendLine($"| `{key}` | `{win.Value}` — `{win.Source}` | `{Show(unoValue)}` — `{unoSource}` |");
}
md.AppendLine();
md.AppendLine($"## Unchecked ({uncheckedRows.Count})");
md.AppendLine();
var byReason = uncheckedRows
    .GroupBy(r => UnoScan.ReasonCategory(r.Expr))
    .OrderBy(g => g.Key, StringComparer.Ordinal)
    .ToList();
if (byReason.Count > 0)
{
    md.AppendLine("| Reason | Count |");
    md.AppendLine("|--------|-------|");
    foreach (var g in byReason) md.AppendLine($"| {g.Key} | {g.Count()} |");
    md.AppendLine();
}
if (uncheckedRows.Count == 0)
{
    md.AppendLine("None.");
}
else
{
    md.AppendLine("| Property | WinUI | Uno expression | Reason |");
    md.AppendLine("|----------|-------|----------------|--------|");
    foreach (var (key, win, expr, unoSource, reason) in uncheckedRows)
        md.AppendLine($"| `{key}` | `{win.Value}` — `{win.Source}` | `unchecked: {expr.Replace("|", "\\|")}` — `{unoSource}` | {reason} |");
}
md.AppendLine();
md.AppendLine($"## Not in Uno ({notInUno.Count})");
md.AppendLine();
if (notInUno.Count == 0)
{
    md.AppendLine("None.");
}
else
{
    md.AppendLine("| Property | WinUI |");
    md.AppendLine("|----------|-------|");
    foreach (var (key, win) in notInUno)
        md.AppendLine($"| `{key}` | `{win.Value}` — `{win.Source}` |");
}
md.AppendLine();
md.AppendLine("## Unresolved KnownPropertyIndex names");
md.AppendLine();
md.AppendLine("| Name | Reason |");
md.AppendLine("|------|--------|");
foreach (var (name, reason) in unresolved) md.AppendLine($"| `{name}` | {reason} |");
md.AppendLine();
File.WriteAllText(Path.Combine(outDir, "defaults-check.md"), md.ToString().Replace("\r\n", "\n"), new UTF8Encoding(false));
Console.WriteLine($"defaults: {entries.Count} entries (inherited {inheritedLiterals}), computed: {computed.Count}, unresolved: {unresolved.Count}, zero-of-type: {zeroOfType}");
Console.WriteLine($"uno: agree {agree.Count}, disagree {disagree.Count}, unchecked {uncheckedRows.Count}, not-in-uno {notInUno.Count}");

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
        propValueTypes[key] = valueType;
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
    private Dictionary<string, Dictionary<string, long>> _enums = new(StringComparer.Ordinal);
    private Dictionary<string, int> _structFields = new(StringComparer.Ordinal);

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
                var map = new Dictionary<string, long>(StringComparer.Ordinal);
                foreach (var ev in evs.EnumerateArray())
                    map[ev.GetProperty("name").GetString()!] = ev.GetProperty("value").GetInt64();
                m._enums[name] = map;
            }
            if (kind == "struct" && t.TryGetProperty("fields", out var fs))
                m._structFields[name] = fs.GetArrayLength();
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

    public bool IsStruct(string typeName) => _structFields.ContainsKey(typeName);

    public bool HasEnumValue(string typeName, string name) =>
        _enums.TryGetValue(typeName, out var map) && map.ContainsKey(name);

    public bool TryEnumValue(string typeName, string name, out long value)
    {
        if (_enums.TryGetValue(typeName, out var map) && map.TryGetValue(name, out value)) return true;
        return long.TryParse(name, NumberStyles.Integer, CultureInfo.InvariantCulture, out value);
    }
}

sealed class UnoRecord
{
    public string Owner = "", Prop = "", Expr = "", File = "";
    public int Line;
}

sealed class UnoData
{
    public Dictionary<string, List<UnoRecord>> Records = new(StringComparer.Ordinal);
    public Dictionary<string, string> BoxConsts = new(StringComparer.Ordinal);
    public Dictionary<string, string> PlainConsts = new(StringComparer.Ordinal);
}

/// <summary>Scans Uno's sources at the pin for DP registrations and generated-DP attributes.</summary>
static class UnoScan
{
    public static UnoData Scan(string repo, string commit, Model model)
    {
        var data = new UnoData();
        string cache = Path.Combine(".cache", $"uno-{commit}");
        string marker = Path.Combine(cache, ".complete");
        if (!File.Exists(marker))
        {
            Directory.CreateDirectory(cache);
            foreach (var p in new[] { "src/Uno.UI", "src/Uno.UWP", "src/Uno.Foundation" })
            {
                if (!GitPathExists(repo, commit, p)) continue;
                string tmp = Path.GetFullPath(Path.Combine(cache, ".archive.zip"));
                var psi = new ProcessStartInfo("git") { UseShellExecute = false, RedirectStandardError = true };
                psi.ArgumentList.Add("-C");
                psi.ArgumentList.Add(repo);
                psi.ArgumentList.Add("archive");
                psi.ArgumentList.Add("--format=zip");
                psi.ArgumentList.Add("-o");
                psi.ArgumentList.Add(tmp);
                psi.ArgumentList.Add(commit);
                psi.ArgumentList.Add(p);
                using var proc = Process.Start(psi) ?? throw new InvalidOperationException("cannot start git");
                string err = proc.StandardError.ReadToEnd();
                proc.WaitForExit();
                if (proc.ExitCode != 0) throw new InvalidOperationException($"git archive {commit} {p} failed: {err.Trim()}");
                ZipFile.ExtractToDirectory(tmp, cache, overwriteFiles: true);
                File.Delete(tmp);
            }
            File.WriteAllText(marker, "ok\n");
        }

        var files = Directory.EnumerateFiles(Path.Combine(cache, "src"), "*.cs", SearchOption.AllDirectories)
            .Select(f => f.Replace('\\', '/'))
            .OrderBy(f => f, StringComparer.Ordinal)
            .ToList();
        foreach (var file in files)
        {
            string text = File.ReadAllText(file);
            string masked = Mask(text);
            var types = TypeRanges(masked);
            string cacheNorm = cache.Replace('\\', '/');
            string rel = file.StartsWith(cacheNorm + "/", StringComparison.Ordinal) ? file[(cacheNorm.Length + 1)..] : file;

            CollectConstants(text, masked, types, data);

            foreach (Match m in Regex.Matches(masked, @"GeneratedDependencyProperty\s*\("))
            {
                int close = MatchParen(masked, m.Index + m.Length - 1);
                if (close < 0) continue;
                string args = text.Substring(m.Index + m.Length, close - (m.Index + m.Length));
                string margs = Mask(args);
                var dv = Regex.Match(margs, @"DefaultValue\s*=\s*");
                if (!dv.Success) continue;
                string rest = args[(dv.Index + dv.Length)..];
                string expr = FirstArg(rest, Mask(rest));
                string? prop = PropertyNameAfter(text, masked, close + 1);
                string? owner = Innermost(types, m.Index);
                if (prop is null || owner is null) continue;
                AddRecord(data, owner, prop, expr, rel, LineOf(text, m.Index));
            }

            foreach (Match m in Regex.Matches(masked, @"DependencyProperty\s*\.\s*(Register|RegisterAttached)\s*\("))
            {
                int close = MatchParen(masked, m.Index + m.Length - 1);
                if (close < 0) continue;
                string args = text.Substring(m.Index + m.Length, close - (m.Index + m.Length));
                var parts = SplitArgs(args, Mask(args));
                if (parts.Count < 3) continue;
                string nameArg = Clean(parts[0]);
                var nm = Regex.Match(nameArg, @"^nameof\s*\(\s*(\w+)\s*\)$");
                if (!nm.Success) nm = Regex.Match(nameArg, @"^""([^""]+)""$");
                if (!nm.Success) continue;
                string? owner = TypeofShort(parts[2]);
                if (owner is null) continue;
                string expr = "<no metadata>";
                if (parts.Count >= 4)
                {
                    string md = parts[3];
                    string mmasked = Mask(md);
                    var mm = Regex.Match(mmasked, @"new\s+(?:Framework)?PropertyMetadata\s*\(");
                    if (mm.Success)
                    {
                        int mc = MatchParen(mmasked, mm.Index + mm.Length - 1);
                        if (mc >= 0)
                        {
                            string margs = md.Substring(mm.Index + mm.Length, mc - (mm.Index + mm.Length));
                            var margsList = SplitArgs(margs, Mask(margs));
                            expr = margsList.Count > 0 ? margsList[0] : "";
                        }
                    }
                    else if (Clean(md) == "null")
                    {
                        expr = "null";
                    }
                    else
                    {
                        expr = "<metadata: " + Clean(md) + ">";
                    }
                }
                AddRecord(data, owner, nm.Groups[1].Value, expr, rel, LineOf(text, m.Index));
            }
        }
        foreach (var list in data.Records.Values)
            list.Sort((a, b) =>
            {
                int c = StringComparer.Ordinal.Compare(a.File, b.File);
                return c != 0 ? c : a.Line.CompareTo(b.Line);
            });
        return data;
    }

    private static bool GitPathExists(string repo, string commit, string path)
    {
        var psi = new ProcessStartInfo("git") { UseShellExecute = false, RedirectStandardError = true, RedirectStandardOutput = true };
        psi.ArgumentList.Add("-C");
        psi.ArgumentList.Add(repo);
        psi.ArgumentList.Add("cat-file");
        psi.ArgumentList.Add("-e");
        psi.ArgumentList.Add($"{commit}:{path}");
        using var p = Process.Start(psi)!;
        p.StandardError.ReadToEnd();
        p.WaitForExit();
        return p.ExitCode == 0;
    }

    private static void AddRecord(UnoData data, string owner, string prop, string expr, string file, int line)
    {
        string key = owner + "." + prop;
        if (!data.Records.TryGetValue(key, out var list))
        {
            list = new List<UnoRecord>();
            data.Records[key] = list;
        }
        list.Add(new UnoRecord { Owner = owner, Prop = prop, Expr = expr, File = file, Line = line });
    }

    private static void CollectConstants(string text, string masked, List<(int Start, int End, string Name)> types, UnoData data)
    {
        foreach (Match m in Regex.Matches(masked, @"static\s+readonly\s+object\s+(\w+)\s*="))
        {
            int semi = masked.IndexOf(';', m.Index + m.Length);
            if (semi < 0) continue;
            string expr = text.Substring(m.Index + m.Length, semi - (m.Index + m.Length)).Trim();
            string? owner = Innermost(types, m.Index);
            if (owner is not null) data.BoxConsts[$"{owner}.{m.Groups[1].Value}"] = expr;
        }
        foreach (Match m in Regex.Matches(masked, @"\bconst\s+[\w<>\[\]?.]+\s+(\w+)\s*="))
        {
            int semi = masked.IndexOf(';', m.Index + m.Length);
            if (semi < 0) continue;
            string expr = text.Substring(m.Index + m.Length, semi - (m.Index + m.Length)).Trim();
            data.PlainConsts.TryAdd(m.Groups[1].Value, expr);
        }
        foreach (Match m in Regex.Matches(masked, @"public\s+static\s+FontWeight\s+(\w+)\s*=>"))
        {
            int semi = masked.IndexOf(';', m.Index + m.Length);
            if (semi < 0) continue;
            string body = text.Substring(m.Index + m.Length, semi - (m.Index + m.Length));
            var fw = Regex.Match(body, @"new\s+FontWeight\s*\(\s*(\d+)\s*\)");
            if (fw.Success) data.BoxConsts[$"FontWeights.{m.Groups[1].Value}"] = $"new FontWeight({fw.Groups[1].Value})";
        }
    }

    public static string Clean(string expr)
    {
        string s = Regex.Replace(expr, @"/\*.*?\*/", " ", RegexOptions.Singleline);
        s = Regex.Replace(s, @"//[^\n]*", " ");
        s = Regex.Replace(s, @"\s+", " ").Trim();
        return s;
    }

    public static (string? Value, string? Reason) Eval(string expr, Model model, UnoData data, int depth = 0)
    {
        if (depth > 12) return (null, "constant cycle");
        string s = Clean(expr);
        var named = Regex.Match(s, @"^defaultValue\s*:\s*");
        if (named.Success) s = s[named.Length..].Trim();
        if (s.Length == 0) return (null, "empty expression");
        var strLit = Regex.Match(s, @"^""((?:[^""\\]|\\.)*)""$");
        if (strLit.Success) return (Regex.Unescape(strLit.Groups[1].Value), null);
        switch (s)
        {
            case "true": return ("true", null);
            case "false": return ("false", null);
            case "null": return ("null", null);
            case "string.Empty": return ("", null);
            case "double.NaN":
            case "float.NaN": return ("NaN", null);
            case "double.PositiveInfinity":
            case "float.PositiveInfinity": return ("Infinity", null);
            case "double.NegativeInfinity":
            case "float.NegativeInfinity": return ("-Infinity", null);
            case "int.MaxValue": return ("2147483647", null);
            case "int.MinValue": return ("-2147483648", null);
            case "uint.MaxValue": return ("4294967295", null);
            case "long.MaxValue": return ("9223372036854775807", null);
            case "long.MinValue": return ("-9223372036854775808", null);
        }
        var fw = Regex.Match(s, @"^new\s+FontWeight\s*\(\s*(\d+)\s*\)$");
        if (fw.Success) return (fw.Groups[1].Value, null);
        if (data.BoxConsts.TryGetValue(s, out var be)) return Eval(be, model, data, depth + 1);
        if (Regex.IsMatch(s, @"^[A-Za-z_]\w*$") && data.PlainConsts.TryGetValue(s, out var pe))
            return Eval(pe, model, data, depth + 1);
        var num = Regex.Match(s, @"^([+-]?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)([fFdDmMuUlL]{0,2})$");
        if (num.Success)
        {
            string digits = num.Groups[1].Value;
            string suffix = num.Groups[2].Value.ToLowerInvariant();
            bool isFloat = digits.Contains('.') || digits.Contains('e') || digits.Contains('E')
                || suffix.Contains('f') || suffix.Contains('d') || suffix.Contains('m');
            if (isFloat)
            {
                if (double.TryParse(digits, NumberStyles.Float, CultureInfo.InvariantCulture, out var dv))
                    return (FormatNum(dv), null);
            }
            else if (long.TryParse(digits, NumberStyles.Integer, CultureInfo.InvariantCulture, out var iv))
            {
                return (iv.ToString(CultureInfo.InvariantCulture), null);
            }
        }
        var hex = Regex.Match(s, @"^0[xX]([0-9A-Fa-f]+)[uUlL]{0,2}$");
        if (hex.Success && long.TryParse(hex.Groups[1].Value, NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var hv))
            return (hv.ToString(CultureInfo.InvariantCulture), null);
        if (Regex.IsMatch(s, @"^[A-Za-z_][\w.]*\.[A-Za-z_]\w*$"))
            return (s[(s.LastIndexOf('.') + 1)..], null);
        return (null, ReasonCategory(s));
    }

    public static string ReasonCategory(string expr)
    {
        string s = Clean(expr);
        if (s.StartsWith("default(", StringComparison.Ordinal)) return "default(...) expression";
        if (s.StartsWith("new ", StringComparison.Ordinal)) return "constructor call";
        if (s.Contains('(')) return "method call";
        return "identifier or expression not resolved";
    }

    public static bool Agree(string winui, string uno, string valueType, Model model)
    {
        if (winui == "null" || uno == "null") return winui == uno;
        if (model.IsEnum(valueType))
        {
            if (model.TryEnumValue(valueType, winui, out var a) && model.TryEnumValue(valueType, uno, out var b))
                return a == b;
            return winui == uno;
        }
        if (model.IsStruct(valueType))
        {
            var wa = ParseNums(winui);
            var ub = ParseNums(uno);
            if (wa is not null && ub is not null && wa.Count == ub.Count && wa.Count > 0)
            {
                for (int i = 0; i < wa.Count; i++)
                    if (!NumEq(wa[i], ub[i])) return false;
                return true;
            }
            return winui == uno;
        }
        if (valueType is "f64" or "f32" or "i32" or "i64" or "u32" or "u64" or "i16" or "u16" or "i8" or "u8"
            or "Double" or "Single" or "Int32" or "Int64" or "UInt16")
        {
            var a = ParseNum(winui);
            var b = ParseNum(uno);
            if (a.HasValue && b.HasValue) return NumEq(a.Value, b.Value);
            return winui == uno;
        }
        return winui == uno;
    }

    private static double? ParseNum(string s)
    {
        s = s.Trim();
        return s switch
        {
            "NaN" => double.NaN,
            "Infinity" => double.PositiveInfinity,
            "-Infinity" => double.NegativeInfinity,
            _ => double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out var v) ? v : null,
        };
    }

    private static List<double>? ParseNums(string s)
    {
        var list = new List<double>();
        foreach (var part in s.Split(','))
        {
            var v = ParseNum(part);
            if (!v.HasValue) return null;
            list.Add(v.Value);
        }
        return list;
    }

    private static bool NumEq(double a, double b) => (double.IsNaN(a) && double.IsNaN(b)) || a == b;

    private static string? TypeofShort(string arg)
    {
        var m = Regex.Match(arg, @"typeof\s*\(\s*([\w.]+)\s*\)");
        return m.Success ? m.Groups[1].Value[(m.Groups[1].Value.LastIndexOf('.') + 1)..] : null;
    }

    private static string? PropertyNameAfter(string text, string masked, int pos)
    {
        int end = -1;
        for (int i = pos; i < masked.Length; i++)
        {
            if (masked[i] == '{' || masked[i] == ';')
            {
                end = i;
                break;
            }
        }
        if (end < 0) end = Math.Min(masked.Length, pos + 300);
        string head = masked.Substring(pos, end - pos);
        int arrow = head.IndexOf("=>", StringComparison.Ordinal);
        if (arrow >= 0)
        {
            var am = Regex.Match(head[..arrow], @"(\w+)\s*$");
            if (am.Success) return am.Groups[1].Value;
        }
        int paren = head.IndexOf('(');
        if (paren >= 0)
        {
            var pm = Regex.Match(head[..paren], @"(\w+)\s*$");
            if (!pm.Success) return null;
            string name = pm.Groups[1].Value;
            if (name.StartsWith("Get", StringComparison.Ordinal) && name.Length > 3)
            {
                name = name[3..];
                if (name.EndsWith("Value", StringComparison.Ordinal) && name.Length > 5) name = name[..^5];
                return name;
            }
            return null;
        }
        var prop = Regex.Match(head, @"(\w+)\s*$");
        return prop.Success ? prop.Groups[1].Value : null;
    }

    private static string? Innermost(List<(int Start, int End, string Name)> types, int pos)
    {
        string? best = null;
        int bestLen = int.MaxValue;
        foreach (var (start, end, name) in types)
        {
            if (start < pos && pos < end && end - start < bestLen)
            {
                best = name;
                bestLen = end - start;
            }
        }
        return best;
    }

    private static string Mask(string text)
    {
        var outChars = text.ToCharArray();
        int i = 0, n = text.Length;
        while (i < n)
        {
            char c = text[i];
            if (c == '/' && i + 1 < n && text[i + 1] == '/')
            {
                int j = text.IndexOf('\n', i);
                if (j < 0) j = n;
                for (int k = i; k < j; k++) outChars[k] = ' ';
                i = j;
            }
            else if (c == '/' && i + 1 < n && text[i + 1] == '*')
            {
                int j = text.IndexOf("*/", i + 2, StringComparison.Ordinal);
                j = j < 0 ? n : j + 2;
                for (int k = i; k < j; k++)
                    if (outChars[k] != '\n') outChars[k] = ' ';
                i = j;
            }
            else if (c == '"' && i + 2 < n && text[i + 1] == '"' && text[i + 2] == '"')
            {
                int j = text.IndexOf("\"\"\"", i + 3, StringComparison.Ordinal);
                j = j < 0 ? n : j + 3;
                for (int k = i + 3; k < Math.Min(j - 3, n); k++)
                    if (outChars[k] != '\n') outChars[k] = ' ';
                i = j;
            }
            else if (c == '"')
            {
                bool verbatim = i > 0 && text[i - 1] == '@';
                int j = i + 1;
                while (j < n)
                {
                    if (verbatim)
                    {
                        if (text[j] == '"')
                        {
                            if (j + 1 < n && text[j + 1] == '"')
                            {
                                j += 2;
                                continue;
                            }
                            break;
                        }
                        j++;
                    }
                    else
                    {
                        if (text[j] == '\\')
                        {
                            j += 2;
                            continue;
                        }
                        if (text[j] == '"') break;
                        j++;
                    }
                }
                for (int k = i + 1; k < Math.Min(j, n); k++)
                    if (outChars[k] != '\n') outChars[k] = ' ';
                i = j + 1;
            }
            else if (c == '\'')
            {
                int j = i + 1;
                while (j < n)
                {
                    if (text[j] == '\\')
                    {
                        j += 2;
                        continue;
                    }
                    if (text[j] == '\'') break;
                    j++;
                }
                for (int k = i + 1; k < Math.Min(j, n); k++)
                    if (outChars[k] != '\n') outChars[k] = ' ';
                i = j + 1;
            }
            else
            {
                i++;
            }
        }
        return new string(outChars);
    }

    private static List<(int Start, int End, string Name)> TypeRanges(string masked)
    {
        var events = Regex.Matches(masked, @"\b(?:(?:record\s+(?:struct\s+|class\s+)?)|class\s+|struct\s+)([A-Za-z_]\w*)")
            .Select(m => (Start: m.Index, End: m.Index + m.Length, Name: m.Groups[1].Value))
            .ToList();
        var types = new List<(int Start, int End, string Name)>();
        var stack = new Stack<(string? Name, int Open)>();
        string? pending = null;
        int ei = 0, i = 0, n = masked.Length;
        while (i < n)
        {
            if (ei < events.Count && i >= events[ei].Start)
            {
                pending = events[ei].Name;
                i = events[ei].End;
                ei++;
                continue;
            }
            char c = masked[i];
            if (c == '{')
            {
                stack.Push((pending, i));
                pending = null;
                i++;
            }
            else if (c == '}')
            {
                if (stack.Count > 0)
                {
                    var (name, open) = stack.Pop();
                    if (name is not null) types.Add((open, i, name));
                }
                i++;
            }
            else
            {
                i++;
            }
        }
        return types;
    }

    private static int MatchParen(string masked, int open)
    {
        int depth = 0;
        for (int i = open; i < masked.Length; i++)
        {
            if (masked[i] == '(') depth++;
            else if (masked[i] == ')')
            {
                depth--;
                if (depth == 0) return i;
            }
        }
        return -1;
    }

    private static List<string> SplitArgs(string original, string masked)
    {
        var args = new List<string>();
        int depth = 0, start = 0;
        for (int i = 0; i < masked.Length; i++)
        {
            char c = masked[i];
            if (c == '(' || c == '[' || c == '{') depth++;
            else if (c == ')' || c == ']' || c == '}') depth--;
            else if (c == ',' && depth == 0)
            {
                args.Add(original[start..i].Trim());
                start = i + 1;
            }
        }
        var last = original[start..].Trim();
        if (last.Length > 0) args.Add(last);
        return args;
    }

    private static string FirstArg(string original, string masked)
    {
        var parts = SplitArgs(original, masked);
        return parts.Count > 0 ? parts[0] : "";
    }

    private static int LineOf(string text, int pos)
    {
        int line = 1;
        for (int i = 0; i < pos && i < text.Length; i++)
            if (text[i] == '\n') line++;
        return line;
    }

    private static string FormatNum(double v)
    {
        string s = v.ToString("R", CultureInfo.InvariantCulture);
        if (!s.Contains('.') && !s.Contains('e') && !s.Contains('E')) s += ".0";
        return s;
    }
}

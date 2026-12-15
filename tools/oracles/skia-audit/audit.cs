// SPIKE-01 coverage audit: which libSkiaSharp C functions does Uno's paint code reach through SkiaSharp?
//
//   dotnet run tools/oracles/skia-audit/audit.cs -- --out spikes/s01-skia-capi/evidence [--uno-src X:/src/uno/src]
//
// Run from the repo root. Inputs (BCL only, System.Reflection.Metadata):
//   - Uno.UI.Composition.Skia.dll and Uno.WinUI.Graphics2DSK.dll built from --uno-src (Release, net10.0) with PDBs
//   - SkiaSharp, SkiaSharp.Skottie, SkiaSharp.SceneGraph (4.158.1 and 4.159.0) and HarfBuzzSharp 15.0.0.1 from NuGet (downloaded into
//     .cache/nuget and checked with `dotnet nuget verify --all`)
//   - libSkiaSharp.dll win-x64 exports (llvm-objdump -p from the .NET Emscripten 6.0.2 pack) for both versions
//   - mono/skia include/c and include/xamarin headers at b2cfee47 in .cache/skia-headers (crates/uno-skia-sys/HEADERS.md)
// The IL walk is a transitive closure over call/callvirt/newobj/ldftn inside those assemblies, with virtual calls
// also followed into the override on the receiver type: an upper bound of what a member can reach.
//   - spikes/s01-skia-capi/src/main.rs, to mark which C functions the scene calls
// Writes coverage.csv, coverage.md, exports-4.158.1.txt, exports-4.159.0.txt into --out.

using System.Collections.Immutable;
using System.Diagnostics;
using System.IO.Compression;
using System.Reflection;
using System.Reflection.Emit;
using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;
using System.Reflection.PortableExecutable;
using System.Text;
using System.Text.RegularExpressions;

var opts = ParseArgs(args);
string outDir = opts.GetValueOrDefault("out") ?? "spikes/s01-skia-capi/evidence";
string unoSrc = opts.GetValueOrDefault("uno-src") ?? "X:/src/uno/src";
string cache = opts.GetValueOrDefault("cache") ?? ".cache";
string objdump = opts.GetValueOrDefault("objdump")
    ?? "C:/Program Files/dotnet/packs/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64/11.0.0/tools/bin/llvm-objdump.exe";
string[] versions = ["4.158.1", "4.159.0"];
const string HarfBuzzVersion = "15.0.0.1"; // Uno's pin (src/Directory.Packages.props)
Directory.CreateDirectory(outDir);

var unoAssemblies = new (string Path, string Surface)[]
{
    ($"{unoSrc}/Uno.UI.Composition.Skia/bin/Uno.UI.Composition.Skia/Release/net10.0/Uno.UI.Composition.Skia.dll", "paint"),
    ($"{unoSrc}/AddIns/Uno.WinUI.Graphics2DSK/bin/Uno.WinUI.Graphics2DSK.Crossruntime/Release/net10.0/Uno.WinUI.Graphics2DSK.dll", "app surface"),
};

// --- exports ---
var exports = new Dictionary<string, HashSet<string>>();
foreach (var v in versions)
{
    var nupkg = await Nupkg(cache, "skiasharp.nativeassets.win32", v);
    var dll = Path.Combine(cache, "nuget", $"skiasharp.nativeassets.win32.{v}", "libSkiaSharp.dll");
    Extract(nupkg, "runtimes/win-x64/native/libSkiaSharp.dll", dll);
    var names = ObjdumpExports(objdump, dll);
    File.WriteAllLines(Path.Combine(outDir, $"exports-{v}.txt"), names.Order(StringComparer.Ordinal));
    exports[v] = names.ToHashSet();
}

// --- headers and scene ---
var headerRoot = Path.Combine(cache, "skia-headers", "b2cfee47", "include");
var headerText = string.Join("\n", Directory.GetFiles(Path.Combine(headerRoot, "c"), "*.h")
    .Concat(Directory.GetFiles(Path.Combine(headerRoot, "xamarin"), "sk_*.h")).Select(File.ReadAllText));
var headerFns = Regex.Matches(headerText, @"\b((?:sk|gr|skottie|sksg|skresources)_\w+)\s*\(").Select(m => m.Groups[1].Value).ToHashSet();
var sceneFns = Regex.Matches(File.ReadAllText("spikes/s01-skia-capi/src/main.rs"), @"\.((?:sk|gr)_\w+)\(").Select(m => m.Groups[1].Value).ToHashSet();

// --- libraries per version ---
var libs = new Dictionary<string, Library>();
foreach (var v in versions)
{
    var lib = new Library();
    lib.Add(Extracted(await Nupkg(cache, "skiasharp", v), "lib/net10.0/SkiaSharp.dll", cache, $"skiasharp.{v}"));
    lib.Add(Extracted(await Nupkg(cache, "skiasharp.skottie", v), "lib/net10.0/SkiaSharp.Skottie.dll", cache, $"skiasharp.skottie.{v}"));
    lib.Add(Extracted(await Nupkg(cache, "skiasharp.scenegraph", v), "lib/net10.0/SkiaSharp.SceneGraph.dll", cache, $"skiasharp.scenegraph.{v}"));
    lib.Add(Extracted(await Nupkg(cache, "harfbuzzsharp", HarfBuzzVersion), "lib/net10.0/HarfBuzzSharp.dll", cache, $"harfbuzzsharp.{HarfBuzzVersion}"));
    libs[v] = lib;
}

// --- Uno references ---
var refs = new List<UnoRef>();
foreach (var (path, surface) in unoAssemblies)
{
    if (!File.Exists(path)) { Console.Error.WriteLine($"missing {path}: build it from {unoSrc} (README)"); return 2; }
    refs.AddRange(UnoScanner.Scan(path, surface, unoSrc));
}

// --- rows ---
var rows = new List<string[]>();
var walks = new Dictionary<string, Dictionary<string, WalkResult>>();
foreach (var v in versions) walks[v] = new();
foreach (var r in refs)
{
    var res = new Dictionary<string, WalkResult>();
    foreach (var v in versions)
    {
        if (!walks[v].TryGetValue(r.MemberKey, out var w))
        {
            w = r.DirectImport is { } imp ? new WalkResult([imp], [], 0, false, null) : libs[v].Walk(r);
            walks[v][r.MemberKey] = w;
        }
        res[v] = w;
    }
    var w9 = res["4.159.0"];
    var w8 = res["4.158.1"];
    bool harfbuzz = r.Member.StartsWith("HarfBuzzSharp.");
    string fns = w9.Unresolved ?? (w9.Natives.Count == 0 ? "managed-only" : string.Join(" ", w9.Natives.Order(StringComparer.Ordinal)));
    string Exported(string v, WalkResult w) => harfbuzz ? "n/a (libHarfBuzzSharp)"
        : w.Unresolved is not null ? "?" : w.Natives.Count == 0 ? "n/a"
        : w.Natives.All(exports[v].Contains) ? "Y" : "N: " + string.Join(" ", w.Natives.Where(n => !exports[v].Contains(n)).Order(StringComparer.Ordinal));
    string inHeader = harfbuzz ? "n/a" : w9.Natives.Count == 0 ? "n/a"
        : w9.Natives.All(headerFns.Contains) ? "Y" : "N: " + string.Join(" ", w9.Natives.Where(n => !headerFns.Contains(n)).Order(StringComparer.Ordinal));
    string scene = harfbuzz || w9.Natives.Count == 0 ? "-"
        : w9.Natives.All(sceneFns.Contains) ? "Y" : w9.Natives.Any(sceneFns.Contains) ? "partial" : "N";
    var notes = new List<string>();
    if (r.DirectImport is not null) notes.Add("direct P/Invoke in UnoSkiaApi.skia.cs");
    if (harfbuzz) notes.Add("HarfBuzz shaping, not the Skia C API (harfrust in Rust, SPIKE-05)");
    if (w9.Platform.Count > 0) notes.Add("also calls platform functions: " + string.Join(" ", w9.Platform.Order(StringComparer.Ordinal)));
    if (!w8.Natives.SetEquals(w9.Natives)) notes.Add("4.158.1 reaches: " + string.Join(" ", w8.Natives.Order(StringComparer.Ordinal)));
    if (w9.Natives.Count == 0 && w9.Unresolved is null && w9.IlBytes > 512) notes.Add("REVIEW: managed logic over 512 IL bytes");
    rows.Add([
        r.CallSite, r.Member, fns, Exported("4.158.1", w8), Exported("4.159.0", w9), inHeader,
        w9.Natives.Count == 0 && w9.Unresolved is null ? w9.IlBytes.ToString() : "",
        w9.Callback ? "Y" : "N", scene, string.Join("; ", notes), r.Surface,
    ]);
}
rows = rows.OrderBy(x => x[1], StringComparer.Ordinal).ThenBy(x => x[0], StringComparer.Ordinal).ToList();

string[] header = ["Uno call site", "SkiaSharp member", "sk_* function(s)", "exported 4.158.1", "exported 4.159.0",
    "in header (b2cfee47)", "managed-only IL bytes", "callback needed", "exercised in scene", "gap/notes", "surface"];
var csv = new StringBuilder();
csv.AppendLine(string.Join(",", header.Select(Csv)));
foreach (var row in rows) csv.AppendLine(string.Join(",", row.Select(Csv)));
File.WriteAllText(Path.Combine(outDir, "coverage.csv"), csv.ToString());

// --- markdown: one row per member, call sites joined ---
var members = rows.GroupBy(x => x[1]).ToList();
bool Skia(IGrouping<string, string[]> g) => !g.Key.StartsWith("HarfBuzzSharp.");
var skia = members.Where(Skia).ToList();
int managedOnly = skia.Count(g => g.First()[2] == "managed-only");
int notExported8 = skia.Count(g => g.First()[3].StartsWith("N"));
int notExported9 = skia.Count(g => g.First()[4].StartsWith("N"));
int unresolved = skia.Count(g => g.First()[3] == "?");
int review = skia.Count(g => g.First()[9].Contains("REVIEW"));
int callbacks = skia.Count(g => g.First()[7] == "Y");
var allNatives = skia.SelectMany(g => g.First()[2].Split(' ')).Where(n => n.Contains('_')).ToHashSet();
var md = new StringBuilder();
md.AppendLine("# SPIKE-01 coverage: SkiaSharp members Uno's paint code reaches, resolved to the C API");
md.AppendLine();
md.AppendLine($"Generated by `tools/oracles/skia-audit/audit.cs`. Uno sources: `{unoSrc}` (assemblies built Release net10.0).");
md.AppendLine($"Rows in coverage.csv: {rows.Count} call sites over {members.Count} members ({skia.Count} SkiaSharp/Skottie, {members.Count - skia.Count} HarfBuzzSharp).");
md.AppendLine();
md.AppendLine("| Count | Value |");
md.AppendLine("|-------|-------|");
md.AppendLine($"| distinct C functions reached (4.159.0 IL) | {allNatives.Count} |");
md.AppendLine($"| SkiaSharp members that are managed-only | {managedOnly} |");
md.AppendLine($"| managed-only members over 512 IL bytes (REVIEW) | {review} |");
md.AppendLine($"| members reaching a function not exported in 4.158.1 | {notExported8} |");
md.AppendLine($"| members reaching a function not exported in 4.159.0 | {notExported9} |");
md.AppendLine($"| members not resolved in the SkiaSharp assemblies | {unresolved} |");
md.AppendLine($"| members needing a callback table | {callbacks} |");
md.AppendLine();
md.AppendLine("| " + string.Join(" | ", header) + " |");
md.AppendLine("|" + string.Concat(Enumerable.Repeat("---|", header.Length)));
foreach (var g in members)
{
    var first = g.First();
    var sites = string.Join("<br>", g.Select(x => x[0]).Distinct());
    var surfaces = string.Join(", ", g.Select(x => x[10]).Distinct());
    string[] cells = [sites, first[1], first[2], first[3], first[4], first[5], first[6], first[7], first[8], first[9], surfaces];
    md.AppendLine("| " + string.Join(" | ", cells.Select(c => c.Replace("|", "\\|"))) + " |");
}
File.WriteAllText(Path.Combine(outDir, "coverage.md"), md.ToString());
Console.WriteLine($"coverage: {rows.Count} rows, {members.Count} members, {allNatives.Count} C functions, managed-only {managedOnly}, " +
    $"not exported 4.158.1/4.159.0 {notExported8}/{notExported9}, unresolved {unresolved}, review {review}, callbacks {callbacks}");
return 0;

static string Csv(string s) => s.Contains(',') || s.Contains('"') ? "\"" + s.Replace("\"", "\"\"") + "\"" : s;

static Dictionary<string, string> ParseArgs(string[] a)
{
    var d = new Dictionary<string, string>();
    for (int i = 0; i + 1 < a.Length; i += 2)
    {
        if (!a[i].StartsWith("--")) throw new ArgumentException($"unexpected argument {a[i]}");
        d[a[i][2..]] = a[i + 1];
    }
    return d;
}

static async Task<string> Nupkg(string cache, string id, string version)
{
    var dir = Path.Combine(cache, "nuget");
    Directory.CreateDirectory(dir);
    var path = Path.Combine(dir, $"{id}.{version}.nupkg");
    if (!File.Exists(path))
    {
        using var http = new HttpClient();
        var bytes = await http.GetByteArrayAsync($"https://api.nuget.org/v3-flatcontainer/{id}/{version}/{id}.{version}.nupkg");
        await File.WriteAllBytesAsync(path, bytes);
    }
    var p = Process.Start(new ProcessStartInfo("dotnet", ["nuget", "verify", "--all", path]) { RedirectStandardOutput = true })!;
    await p.StandardOutput.ReadToEndAsync();
    await p.WaitForExitAsync();
    if (p.ExitCode != 0) throw new InvalidOperationException($"signature check failed: {path}");
    return path;
}

static void Extract(string nupkg, string entry, string dest)
{
    if (File.Exists(dest)) return;
    Directory.CreateDirectory(Path.GetDirectoryName(dest)!);
    using var zip = ZipFile.OpenRead(nupkg);
    (zip.GetEntry(entry) ?? throw new FileNotFoundException(entry)).ExtractToFile(dest);
}

static string Extracted(string nupkg, string entry, string cache, string dirName)
{
    var dest = Path.Combine(cache, "nuget", dirName, Path.GetFileName(entry));
    Extract(nupkg, entry, dest);
    return dest;
}

static List<string> ObjdumpExports(string objdump, string dll)
{
    var p = Process.Start(new ProcessStartInfo(objdump, ["-p", dll]) { RedirectStandardOutput = true })!;
    var text = p.StandardOutput.ReadToEnd();
    p.WaitForExit();
    if (p.ExitCode != 0) throw new InvalidOperationException($"llvm-objdump failed on {dll}");
    var names = new List<string>();
    bool inTable = false;
    foreach (var line in text.Split('\n'))
    {
        if (line.StartsWith("Export Table")) { inTable = true; continue; }
        if (!inTable) continue;
        var parts = line.Split(' ', StringSplitOptions.RemoveEmptyEntries);
        if (parts.Length >= 3 && int.TryParse(parts[0], out _) && parts[1].StartsWith("0x")) names.Add(parts[2]);
        else if (names.Count > 0 && line.Trim().Length == 0) break;
    }
    return names;
}

record UnoRef(string CallSite, string Member, string MemberKey, string TypeName, string Name, string Signature, string Surface, string? DirectImport);

/// Natives: P/Invokes into libSkiaSharp/libHarfBuzzSharp. Platform: other P/Invokes (module!name).
record WalkResult(HashSet<string> Natives, HashSet<string> Platform, int IlBytes, bool Callback, string? Unresolved);

/// Type and signature names shared by Uno's references and the library definitions.
sealed class Names : ISignatureTypeProvider<string, object?>
{
    public static readonly Names Instance = new();
    public string GetPrimitiveType(PrimitiveTypeCode c) => c.ToString();
    public string GetTypeFromDefinition(MetadataReader r, TypeDefinitionHandle h, byte k) => Meta.FullName(r, h);
    public string GetTypeFromReference(MetadataReader r, TypeReferenceHandle h, byte k) => Meta.FullName(r, h);
    public string GetTypeFromSpecification(MetadataReader r, object? c, TypeSpecificationHandle h, byte k) => r.GetTypeSpecification(h).DecodeSignature(this, c);
    public string GetSZArrayType(string e) => e + "[]";
    public string GetArrayType(string e, ArrayShape s) => e + "[" + new string(',', s.Rank - 1) + "]";
    public string GetByReferenceType(string e) => e + "&";
    public string GetPointerType(string e) => e + "*";
    public string GetPinnedType(string e) => e;
    public string GetGenericInstantiation(string g, ImmutableArray<string> a) => g + "<" + string.Join(",", a) + ">";
    public string GetGenericMethodParameter(object? c, int i) => "!!" + i;
    public string GetGenericTypeParameter(object? c, int i) => "!" + i;
    public string GetFunctionPointerType(MethodSignature<string> s) => "fnptr";
    public string GetModifiedType(string m, string u, bool req) => u;
}

static class Meta
{
    public static string FullName(MetadataReader r, TypeReferenceHandle h)
    {
        var t = r.GetTypeReference(h);
        var name = r.GetString(t.Name);
        if (t.ResolutionScope.Kind == HandleKind.TypeReference) return FullName(r, (TypeReferenceHandle)t.ResolutionScope) + "/" + name;
        var ns = r.GetString(t.Namespace);
        return ns.Length == 0 ? name : ns + "." + name;
    }

    public static string FullName(MetadataReader r, TypeDefinitionHandle h)
    {
        var t = r.GetTypeDefinition(h);
        var name = r.GetString(t.Name);
        var outer = t.GetDeclaringType();
        if (!outer.IsNil) return FullName(r, outer) + "/" + name;
        var ns = r.GetString(t.Namespace);
        return ns.Length == 0 ? name : ns + "." + name;
    }

    public static string TypeName(MetadataReader r, EntityHandle parent) => parent.Kind switch
    {
        HandleKind.TypeReference => FullName(r, (TypeReferenceHandle)parent),
        HandleKind.TypeDefinition => FullName(r, (TypeDefinitionHandle)parent),
        HandleKind.TypeSpecification => r.GetTypeSpecification((TypeSpecificationHandle)parent).DecodeSignature(Names.Instance, null),
        _ => "?",
    };

    public static string Sig(MethodSignature<string> s) => s.ReturnType + "(" + string.Join(",", s.ParameterTypes) + ")";

    static readonly Dictionary<short, OpCode> OpCodesByValue = typeof(OpCodes)
        .GetFields(BindingFlags.Public | BindingFlags.Static).Select(f => (OpCode)f.GetValue(null)!).ToDictionary(o => o.Value);

    /// Yields (IL offset, opcode, metadata token or 0).
    public static IEnumerable<(int Offset, OpCode Op, int Token)> Instructions(byte[] il)
    {
        int i = 0;
        while (i < il.Length)
        {
            int start = i;
            short v = il[i++];
            if (v == 0xFE) v = (short)(0xFE00 | il[i++]);
            var op = OpCodesByValue[v];
            int token = 0;
            switch (op.OperandType)
            {
                case OperandType.InlineNone: break;
                case OperandType.ShortInlineBrTarget: case OperandType.ShortInlineI: case OperandType.ShortInlineVar: i += 1; break;
                case OperandType.InlineVar: i += 2; break;
                case OperandType.InlineI8: case OperandType.InlineR: i += 8; break;
                case OperandType.InlineSwitch: i += 4 + 4 * BitConverter.ToInt32(il, i); break;
                case OperandType.InlineMethod: case OperandType.InlineField: case OperandType.InlineTok: case OperandType.InlineType:
                    token = BitConverter.ToInt32(il, i); i += 4; break;
                default: i += 4; break;
            }
            yield return (start, op, token);
        }
    }

    public static bool IsCall(OpCode op) => op == OpCodes.Call || op == OpCodes.Callvirt || op == OpCodes.Newobj || op == OpCodes.Ldftn || op == OpCodes.Ldvirtftn;
}

static class UnoScanner
{
    static bool IsLibraryType(string typeName) => typeName.StartsWith("SkiaSharp.") || typeName.StartsWith("HarfBuzzSharp.");

    public static List<UnoRef> Scan(string path, string surface, string unoSrc)
    {
        using var pe = new PEReader(File.OpenRead(path));
        var r = pe.GetMetadataReader();
        MetadataReader? pdb = null;
        MetadataReaderProvider? pdbProvider = null;
        var pdbPath = Path.ChangeExtension(path, ".pdb");
        if (File.Exists(pdbPath))
        {
            pdbProvider = MetadataReaderProvider.FromPortablePdbStream(File.OpenRead(pdbPath));
            pdb = pdbProvider.GetMetadataReader();
        }
        var srcRoot = Path.GetFullPath(unoSrc).TrimEnd('\\', '/') + Path.DirectorySeparatorChar;
        var list = new List<UnoRef>();
        foreach (var th in r.TypeDefinitions)
        {
            foreach (var mh in r.GetTypeDefinition(th).GetMethods())
            {
                var md = r.GetMethodDefinition(mh);
                if (md.RelativeVirtualAddress == 0) continue;
                var il = pe.GetMethodBody(md.RelativeVirtualAddress).GetILBytes()!;
                foreach (var (offset, op, token) in Meta.Instructions(il))
                {
                    if (!Meta.IsCall(op) || token == 0) continue;
                    var h = MetadataTokens.EntityHandle(token);
                    if (h.Kind == HandleKind.MethodSpecification) h = r.GetMethodSpecification((MethodSpecificationHandle)h).Method;
                    UnoRef? found = null;
                    if (h.Kind == HandleKind.MemberReference)
                    {
                        var mr = r.GetMemberReference((MemberReferenceHandle)h);
                        if (mr.GetKind() != MemberReferenceKind.Method) continue;
                        var typeName = Meta.TypeName(r, mr.Parent);
                        if (!IsLibraryType(typeName)) continue;
                        var name = r.GetString(mr.Name);
                        var sig = Meta.Sig(mr.DecodeMethodSignature(Names.Instance, null));
                        var display = $"{typeName}.{name}{sig[sig.IndexOf('(')..]}";
                        found = new UnoRef("", display, display + " -> " + sig, typeName, name, sig, surface, null);
                    }
                    else if (h.Kind == HandleKind.MethodDefinition)
                    {
                        // Uno's own direct P/Invokes (UnoSkiaApi).
                        var target = r.GetMethodDefinition((MethodDefinitionHandle)h);
                        if ((target.Attributes & MethodAttributes.PinvokeImpl) == 0) continue;
                        var import = r.GetString(target.GetImport().Name);
                        var owner = Meta.FullName(r, target.GetDeclaringType());
                        var display = $"(direct P/Invoke) {owner}.{import}";
                        found = new UnoRef("", display, display, owner, import, "", surface, import);
                    }
                    if (found is null) continue;
                    list.Add(found with { CallSite = Site(r, pdb, th, mh, offset, srcRoot) });
                }
            }
        }
        // Direct P/Invokes declared (UnoSkiaApi) but not called in this build still get a row.
        foreach (var th in r.TypeDefinitions)
        {
            foreach (var mh in r.GetTypeDefinition(th).GetMethods())
            {
                var md = r.GetMethodDefinition(mh);
                if ((md.Attributes & MethodAttributes.PinvokeImpl) == 0) continue;
                var import = r.GetString(md.GetImport().Name);
                var display = $"(direct P/Invoke) {Meta.FullName(r, th)}.{import}";
                if (list.Any(x => x.Member == display)) continue;
                list.Add(new UnoRef("(declared, no call site in this build)", display, display, Meta.FullName(r, th), import, "", surface, import));
            }
        }
        pdbProvider?.Dispose();
        return list;
    }

    static string Site(MetadataReader r, MetadataReader? pdb, TypeDefinitionHandle th, MethodDefinitionHandle mh, int offset, string srcRoot)
    {
        if (pdb is not null)
        {
            var info = pdb.GetMethodDebugInformation(mh);
            SequencePoint? best = null;
            foreach (var sp in info.GetSequencePoints())
            {
                if (sp.IsHidden || sp.Offset > offset) continue;
                if (best is null || sp.Offset >= best.Value.Offset) best = sp;
            }
            if (best is { } b)
            {
                var doc = pdb.GetString(pdb.GetDocument(b.Document).Name);
                var full = doc.Replace('/', Path.DirectorySeparatorChar);
                var rel = full.StartsWith(srcRoot, StringComparison.OrdinalIgnoreCase) ? full[srcRoot.Length..] : Path.GetFileName(full);
                return $"{rel.Replace('\\', '/')}:{b.StartLine}";
            }
        }
        return $"{Meta.FullName(r, th)}::{r.GetString(r.GetMethodDefinition(mh).Name)}+IL_{offset:X4}";
    }
}

sealed class Library
{
    sealed class Asm(PEReader pe, MetadataReader r)
    {
        public PEReader Pe = pe;
        public MetadataReader R = r;
        public Dictionary<string, TypeDefinitionHandle> Types = r.TypeDefinitions.ToDictionary(h => Meta.FullName(r, h));
    }

    readonly List<Asm> asms = [];

    public void Add(string path)
    {
        var pe = new PEReader(File.OpenRead(path));
        asms.Add(new Asm(pe, pe.GetMetadataReader()));
    }

    (Asm, TypeDefinitionHandle)? FindType(string name)
    {
        var lt = name.IndexOf('<');
        if (lt >= 0) name = name[..lt];
        foreach (var a in asms) if (a.Types.TryGetValue(name, out var h)) return (a, h);
        return null;
    }

    (Asm, MethodDefinitionHandle)? FindMethod(string typeName, string name, string sig)
    {
        for (var t = FindType(typeName); t is { } tt;)
        {
            var (a, th) = tt;
            var td = a.R.GetTypeDefinition(th);
            foreach (var mh in td.GetMethods())
            {
                var md = a.R.GetMethodDefinition(mh);
                if (a.R.GetString(md.Name) != name) continue;
                if (sig.Length == 0 || Meta.Sig(md.DecodeSignature(Names.Instance, null)) == sig) return (a, mh);
            }
            // Inherited member referenced through a derived type: continue in the base type.
            if (td.BaseType.IsNil) break;
            var baseName = Meta.TypeName(a.R, td.BaseType);
            t = FindType(baseName);
        }
        return null;
    }

    /// Finds an override of `name` (with `paramCount` parameters) on `receiver` or its bases, for virtual dispatch.
    (Asm, MethodDefinitionHandle)? FindOverride(string receiver, string name, int paramCount)
    {
        for (var t = FindType(receiver); t is { } tt;)
        {
            var (a, th) = tt;
            var td = a.R.GetTypeDefinition(th);
            foreach (var mh in td.GetMethods())
            {
                var md = a.R.GetMethodDefinition(mh);
                if (a.R.GetString(md.Name) == name && md.RelativeVirtualAddress != 0
                    && md.DecodeSignature(Names.Instance, null).ParameterTypes.Length == paramCount)
                    return (a, mh);
            }
            if (td.BaseType.IsNil) break;
            t = FindType(Meta.TypeName(a.R, td.BaseType));
        }
        return null;
    }

    static readonly Regex CallbackType = new(@"Delegate$|^System\.(Func|Action)|Proc$|^SkiaSharp\.SK(Abstract)?Managed|^SkiaSharp\.SKDrawable$");

    public WalkResult Walk(UnoRef root)
    {
        var start = FindMethod(root.TypeName, root.Name, root.Signature);
        if (start is null) return new([], [], 0, false, $"unresolved: {root.TypeName}.{root.Name} not found in the SkiaSharp/HarfBuzzSharp assemblies");
        var natives = new HashSet<string>();
        var platform = new HashSet<string>();
        var seen = new HashSet<(Asm, MethodDefinitionHandle)>();
        int ilBytes = 0;
        bool callback = CallbackType.IsMatch(root.TypeName) || root.Signature.Split(',', '(', ')').Any(p => CallbackType.IsMatch(p));
        var stack = new Stack<(Asm, MethodDefinitionHandle)>();
        stack.Push(start.Value);
        while (stack.Count > 0)
        {
            var (a, mh) = stack.Pop();
            if (!seen.Add((a, mh))) continue;
            var md = a.R.GetMethodDefinition(mh);
            if ((md.Attributes & MethodAttributes.PinvokeImpl) != 0)
            {
                var import = md.GetImport();
                var module = a.R.GetString(a.R.GetModuleReference(import.Module).Name);
                var fn = a.R.GetString(import.Name);
                if (module.Contains("SkiaSharp") || module.Contains("HarfBuzzSharp")) natives.Add(fn);
                else platform.Add($"{module}!{fn}");
                continue;
            }
            if (md.RelativeVirtualAddress == 0) continue;
            var il = a.Pe.GetMethodBody(md.RelativeVirtualAddress).GetILBytes()!;
            ilBytes += il.Length;
            foreach (var (_, op, token) in Meta.Instructions(il))
            {
                if (!Meta.IsCall(op) || token == 0) continue;
                var h = MetadataTokens.EntityHandle(token);
                if (h.Kind == HandleKind.MethodSpecification) h = a.R.GetMethodSpecification((MethodSpecificationHandle)h).Method;
                if (h.Kind == HandleKind.MethodDefinition)
                {
                    var target = a.R.GetMethodDefinition((MethodDefinitionHandle)h);
                    stack.Push((a, (MethodDefinitionHandle)h));
                    if (op == OpCodes.Callvirt && (target.Attributes & MethodAttributes.Virtual) != 0)
                    {
                        var n = a.R.GetString(target.Name);
                        var pc = target.DecodeSignature(Names.Instance, null).ParameterTypes.Length;
                        if (FindOverride(root.TypeName, n, pc) is { } ov) stack.Push(ov);
                    }
                }
                else if (h.Kind == HandleKind.MemberReference)
                {
                    var mr = a.R.GetMemberReference((MemberReferenceHandle)h);
                    if (mr.GetKind() != MemberReferenceKind.Method) continue;
                    var tn = Meta.TypeName(a.R, mr.Parent);
                    if (!(tn.StartsWith("SkiaSharp.") || tn.StartsWith("HarfBuzzSharp."))) continue;
                    var sig = Meta.Sig(mr.DecodeMethodSignature(Names.Instance, null));
                    if (FindMethod(tn, a.R.GetString(mr.Name), sig) is { } m) stack.Push(m);
                }
            }
        }
        if (natives.Any(n => n.Contains("_proc") || n.Contains("managed") || n.Contains("assemble"))) callback = true;
        return new(natives, platform, ilBytes, callback, null);
    }
}

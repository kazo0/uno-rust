using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using HarfBuzzSharp;
using HbBuffer = HarfBuzzSharp.Buffer;

namespace TextOracle;

// SPIKE-05 oracle: reproduce Uno's exact HarfBuzz call sequence and ICU 77
// calls, then write shaped glyphs, break boundaries and bidi levels to JSON.
// Usage: text-oracle <corpus-dir> <output-path>

internal static class Program
{
    private static int Main(string[] args)
    {
        if (args.Length != 2)
        {
            Console.Error.WriteLine("usage: text-oracle <corpus-dir> <output-path>");
            return 2;
        }

        var corpusDir = Path.GetFullPath(args[0]);
        var outputPath = Path.GetFullPath(args[1]);
        var fontsDir = Path.GetFullPath(Path.Combine(corpusDir, "..", "fonts"));

        if (Environment.GetEnvironmentVariable("ICU_PROBE") == "1")
        {
            Icu.Initialize();
            Console.WriteLine($"unicode={Icu.UnicodeVersion()} grapheme={Icu.GraphemeAvailable()}");
            return 0;
        }

        Icu.Initialize();
        var graphemeAvailable = Icu.GraphemeAvailable();

        var scenes = JsonSerializer.Deserialize<Scenes>(
            File.ReadAllText(Path.Combine(corpusDir, "scenes.json")),
            JsonOptions.Default)!;

        var oracle = new Oracle { UnicodeVersion = Icu.UnicodeVersion(), GraphemeAvailable = graphemeAvailable };

        // Shaping: one case per scene.
        foreach (var scene in scenes.Cases)
        {
            oracle.Cases.Add(new OracleCase
            {
                Id = scene.Id,
                Font = scene.Font,
                Direction = scene.Direction ?? "ltr",
                Features = scene.Features,
                Text = scene.Text,
                Utf16 = scene.Utf16,
                Glyphs = Shape(Path.Combine(fontsDir, scene.Font), scene),
            });
        }

        // Segmentation and bidi hand scenes: reuse every text scene (UTF-8
        // representable). Unpaired-surrogate scenes cannot be Rust `&str`s and
        // are excluded from these categories.
        foreach (var scene in scenes.Cases)
        {
            if (scene.Text is not { } text)
            {
                continue;
            }

            oracle.Segmentation[scene.Id] = new SegmentationScene
            {
                LineBreaks = Icu.Breaks(text, Icu.UbrkLine),
                GraphemeBreaks = graphemeAvailable ? Icu.Breaks(text, Icu.UbrkCharacter) : null,
            };
            var bidi = Icu.Bidi(text, Icu.UbidiDefaultLtr);
            oracle.Bidi[scene.Id] = new BidiScene
            {
                ParaLevel = bidi.ParaLevel,
                Levels = bidi.Levels,
                Visual = bidi.Visual,
            };
        }

        // UCD standard test data: ICU against the file's expected values. Only
        // the line numbers where ICU disagrees with the standard are recorded;
        // the Rust side compares its own disagreements, so ICU and ICU4X are
        // compared on every line without shipping per-line results.
        var ucdDir = Path.Combine(corpusDir, "ucd");
        oracle.Ucd = new UcdReport
        {
            IcuVersion = oracle.UnicodeVersion,
            LineBreak = UcdLineBreak(Path.Combine(ucdDir, "LineBreakTest.txt")),
            GraphemeBreak = UcdGraphemeBreak(Path.Combine(ucdDir, "GraphemeBreakTest.txt"), graphemeAvailable),
            Bidi = UcdBidi(Path.Combine(ucdDir, "BidiCharacterTest.txt")),
        };

        Directory.CreateDirectory(Path.GetDirectoryName(outputPath)!);
        File.WriteAllText(outputPath, JsonSerializer.Serialize(oracle, JsonOptions.Default));
        Console.WriteLine($"wrote {oracle.Cases.Count} shaping case(s) to {outputPath}");
        return 0;
    }

    private static List<OracleGlyph> Shape(string fontPath, SceneCase scene)
    {
        using var blob = Blob.FromFile(fontPath);
        using var face = new Face(blob, 0);
        using var font = new Font(face);
        font.SetScale(512, 512);
        font.SetFunctionsOpenType();

        using var buffer = new HbBuffer();
        if (scene.Text is { } text)
        {
            buffer.AddUtf16(text);
        }
        else if (scene.Utf16 is { } units)
        {
            buffer.AddUtf16(new string(units.Select(u => (char)u).ToArray()));
        }
        else
        {
            throw new InvalidOperationException($"case {scene.Id} has neither text nor utf16");
        }

        buffer.GuessSegmentProperties();
        buffer.Direction = scene.Direction == "rtl" ? Direction.RightToLeft : Direction.LeftToRight;

        var features = scene.Features.Select(f => new Feature(Tag.Parse(f.Tag), f.Value)).ToArray();
        font.Shape(buffer, features);

        var infos = buffer.GetGlyphInfoSpan();
        var positions = buffer.GetGlyphPositionSpan();
        var glyphs = new List<OracleGlyph>(infos.Length);
        for (var i = 0; i < infos.Length; i++)
        {
            glyphs.Add(new OracleGlyph
            {
                Gid = infos[i].Codepoint,
                ClusterUtf16 = infos[i].Cluster,
                XAdvance = positions[i].XAdvance,
                YAdvance = positions[i].YAdvance,
                XOffset = positions[i].XOffset,
                YOffset = positions[i].YOffset,
            });
        }
        return glyphs;
    }

    private static CatReport UcdLineBreak(string path) =>
        UcdBreaks(path, Icu.UbrkLine);

    private static CatReport UcdGraphemeBreak(string path, bool available) =>
        UcdBreaks(path, Icu.UbrkCharacter, available);

    private static CatReport UcdBreaks(string path, int breakType, bool available = true)
    {
        var report = new CatReport { Available = available };
        var lineNo = 0;
        foreach (var raw in File.ReadLines(path))
        {
            lineNo++;
            var line = raw.Split('#')[0].Trim();
            if (line.Length == 0)
            {
                continue;
            }
            var (text, expected) = Ucd.ParseBreakLine(line);
            if (text.Length == 0 || !Ucd.AllAssigned(text))
            {
                report.FilteredOut++;
                continue;
            }
            report.Lines++;
            if (!available)
            {
                continue;
            }
            var actual = Icu.Breaks(text, breakType);
            if (!actual.SequenceEqual(expected))
            {
                report.MismatchLines.Add(lineNo);
            }
        }
        return report;
    }

    private static CatReport UcdBidi(string path)
    {
        var report = new CatReport();
        var lineNo = 0;
        foreach (var raw in File.ReadLines(path))
        {
            lineNo++;
            var line = raw.Split('#')[0].Trim();
            if (line.Length == 0)
            {
                continue;
            }
            var (text, paraLevel, expectedLevels) = Ucd.ParseBidiLine(line);
            if (text.Length == 0 || !Ucd.AllAssigned(text))
            {
                report.FilteredOut++;
                continue;
            }
            report.Lines++;
            var actual = Icu.Bidi(text, paraLevel).Levels;
            if (!LevelsMatch(actual, expectedLevels))
            {
                report.MismatchLines.Add(lineNo);
            }
        }
        return report;
    }

    private static bool LevelsMatch(List<int> actual, List<int> expected)
    {
        if (actual.Count != expected.Count)
        {
            return false;
        }
        for (var i = 0; i < expected.Count; i++)
        {
            if (expected[i] != -1 && actual[i] != expected[i])
            {
                return false;
            }
        }
        return true;
    }
}

// ---------------------------------------------------------------------------
// ICU 77 interop (versioned symbols in icuuc77.dll from Uno.icu-win 77.4.1).
// ---------------------------------------------------------------------------

internal static class Icu
{
    public const int UbrkCharacter = 0;
    public const int UbrkLine = 2;
    public const byte UbidiDefaultLtr = 0xFE;
    public const byte UbidiDefaultRtl = 0x7F;

    private const string Dll = "icuuc77.dll";

    [DllImport(Dll, EntryPoint = "udata_setCommonData_77")]
    private static extern void udata_setCommonData(IntPtr data, out int errorCode);

    private static IntPtr _data;

    /// <summary>
    /// Load Uno's icudt.dat (the runtime icudt77.dll is a stub). Must run before
    /// any ICU call that touches break/bidi resources. ICU requires 16-byte
    /// alignment and does not copy the buffer, so it is allocated unmanaged and
    /// kept for the process lifetime.
    /// </summary>
    public static void Initialize()
    {
        if (_data != IntPtr.Zero)
        {
            return;
        }
        var bytes = File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "icudt.dat"));
        unsafe
        {
            var ptr = NativeMemory.AlignedAlloc((nuint)bytes.Length, 16);
            bytes.CopyTo(new Span<byte>(ptr, bytes.Length));
            _data = (IntPtr)ptr;
        }
        udata_setCommonData(_data, out var error);
        Check(error, "udata_setCommonData");
    }

    [DllImport(Dll, EntryPoint = "u_getUnicodeVersion_77")]
    private static extern void u_getUnicodeVersion([Out] byte[] versionArray);

    [DllImport(Dll, EntryPoint = "u_charType_77")]
    private static extern sbyte u_charType(int codepoint);

    [DllImport(Dll, EntryPoint = "ubrk_open_77")]
    private static extern IntPtr ubrk_open(int type, [MarshalAs(UnmanagedType.LPStr)] string locale,
        IntPtr text, int textLength, out int status);

    [DllImport(Dll, EntryPoint = "ubrk_first_77")]
    private static extern int ubrk_first(IntPtr bi);

    [DllImport(Dll, EntryPoint = "ubrk_next_77")]
    private static extern int ubrk_next(IntPtr bi);

    [DllImport(Dll, EntryPoint = "ubrk_close_77")]
    private static extern void ubrk_close(IntPtr bi);

    [DllImport(Dll, EntryPoint = "ubidi_open_77")]
    private static extern IntPtr ubidi_open();

    [DllImport(Dll, EntryPoint = "ubidi_setPara_77")]
    private static extern void ubidi_setPara(IntPtr pBiDi, IntPtr text, int length, byte paraLevel,
        IntPtr embeddingLevels, out int errorCode);

    [DllImport(Dll, EntryPoint = "ubidi_getLevels_77")]
    private static extern IntPtr ubidi_getLevels(IntPtr pBiDi, out int errorCode);

    [DllImport(Dll, EntryPoint = "ubidi_getVisualMap_77")]
    private static extern void ubidi_getVisualMap(IntPtr pBiDi, IntPtr indexMap, out int errorCode);

    [DllImport(Dll, EntryPoint = "ubidi_close_77")]
    private static extern void ubidi_close(IntPtr pBiDi);

    [DllImport(Dll, EntryPoint = "u_errorName_77")]
    private static extern IntPtr u_errorName(int code);

    public static string UnicodeVersion()
    {
        var v = new byte[4];
        u_getUnicodeVersion(v);
        return $"{v[0]}.{v[1]}.{v[2]}.{v[3]}";
    }

    public static bool IsAssigned(int codepoint) => u_charType(codepoint) != 0;

    /// <summary>
    /// Uno's trimmed icudt.dat ships line and word break rules but not the
    /// character (grapheme) break rules, so UBRK_CHARACTER reports
    /// U_FILE_ACCESS_ERROR. Detect that once and skip the category honestly.
    /// </summary>
    public static bool GraphemeAvailable()
    {
        try
        {
            Breaks("ab", UbrkCharacter);
            return true;
        }
        catch (InvalidOperationException)
        {
            return false;
        }
    }

    public static List<int> Breaks(string text, int breakType) => Breaks(text, breakType, "en");

    public static List<int> Breaks(string text, int breakType, string locale)
    {
        var result = new List<int>();
        IntPtr iterator = IntPtr.Zero;
        unsafe
        {
            fixed (char* p = text)
            {
                iterator = ubrk_open(breakType, locale, (IntPtr)p, text.Length, out var status);
                Check(status, "ubrk_open");
                try
                {
                    var at = ubrk_first(iterator);
                    while (at >= 0)
                    {
                        result.Add(Ucd.Utf16ToScalar(text, at));
                        at = ubrk_next(iterator);
                    }
                }
                finally
                {
                    ubrk_close(iterator);
                }
            }
        }
        return result;
    }

    public sealed record BidiResult(byte ParaLevel, List<int> Levels, string Visual);

    public static BidiResult Bidi(string text, byte paraLevel)
    {
        if (text.Length == 0)
        {
            return new BidiResult(paraLevel, new List<int>(), string.Empty);
        }
        var bidi = ubidi_open();
        try
        {
            unsafe
            {
                fixed (char* p = text)
                {
                    ubidi_setPara(bidi, (IntPtr)p, text.Length, paraLevel, IntPtr.Zero, out var status);
                    Check(status, "ubidi_setPara");

                    var levelsPtr = ubidi_getLevels(bidi, out status);
                    Check(status, "ubidi_getLevels");
                    var rawLevels = new byte[text.Length];
                    Marshal.Copy(levelsPtr, rawLevels, 0, text.Length);

                    var map = new int[text.Length];
                    fixed (int* mapPtr = map)
                    {
                        ubidi_getVisualMap(bidi, (IntPtr)mapPtr, out status);
                    }
                    Check(status, "ubidi_getVisualMap");

                    var levels = Ucd.LevelsByCodePoint(text, rawLevels);
                    var visual = new string(map.Select(li => text[li]).ToArray());
                    return new BidiResult(paraLevel, levels, visual);
                }
            }
        }
        finally
        {
            ubidi_close(bidi);
        }
    }

    private static void Check(int status, string call)
    {
        if (status > 0)
        {
            var name = Marshal.PtrToStringAnsi(u_errorName(status));
            throw new InvalidOperationException($"{call} failed with ICU error {status} ({name})");
        }
    }
}

// ---------------------------------------------------------------------------
// UCD test-file parsing.
// ---------------------------------------------------------------------------

internal static class Ucd
{
    /// <summary>Parse "× 0020 × 0308 ÷" into text and scalar break indices.</summary>
    public static (string Text, List<int> Breaks) ParseBreakLine(string line)
    {
        var cps = new List<int>();
        // ICU always reports a boundary at 0 (ubrk_first), and the UCD files
        // mark the start with × by LB2/LB1. Seed 0 so the two agree.
        var breaks = new List<int> { 0 };
        foreach (var token in line.Split(' ', StringSplitOptions.RemoveEmptyEntries))
        {
            switch (token)
            {
                case "÷":
                    if (cps.Count > 0)
                    {
                        breaks.Add(cps.Count);
                    }
                    break;
                case "×":
                    break;
                default:
                    cps.Add(Convert.ToInt32(token, 16));
                    break;
            }
        }
        return (FromCodePoints(cps), breaks);
    }

    /// <summary>
    /// Parse a BidiCharacterTest line: field 0 code points, 1 paragraph
    /// direction, 2 resolved paragraph level, 3 resolved levels ('x' = removed),
    /// 4 visual order.
    /// </summary>
    public static (string Text, byte ParaLevel, List<int> Levels) ParseBidiLine(string line)
    {
        var fields = line.Split(';');
        var cps = fields[0].Trim().Split(' ', StringSplitOptions.RemoveEmptyEntries)
            .Select(t => Convert.ToInt32(t, 16))
            .ToList();
        var para = byte.Parse(fields[1].Trim()) switch
        {
            1 => (byte)1,
            2 => Icu.UbidiDefaultLtr,
            _ => (byte)0,
        };
        var expected = fields[3].Trim().Split(' ', StringSplitOptions.RemoveEmptyEntries)
            .Select(t => t == "x" ? -1 : int.Parse(t))
            .ToList();
        return (FromCodePoints(cps), para, expected);
    }

    public static bool AllAssigned(string text)
    {
        foreach (var rune in text.EnumerateRunes())
        {
            if (!Icu.IsAssigned(rune.Value))
            {
                return false;
            }
        }
        return true;
    }

    public static string FromCodePoints(IEnumerable<int> cps) =>
        string.Concat(cps.Select(char.ConvertFromUtf32));

    /// <summary>UTF-16 index -> Unicode scalar index.</summary>
    public static int Utf16ToScalar(string text, int utf16Index)
    {
        var units = 0;
        var scalars = 0;
        foreach (var rune in text.EnumerateRunes())
        {
            if (units >= utf16Index)
            {
                break;
            }
            units += rune.Utf16SequenceLength;
            scalars++;
        }
        return scalars;
    }

    /// <summary>Per-UTF-16-unit levels -> per-code-point levels.</summary>
    public static List<int> LevelsByCodePoint(string text, byte[] utf16Levels)
    {
        var result = new List<int>();
        var offset = 0;
        foreach (var rune in text.EnumerateRunes())
        {
            result.Add(utf16Levels[offset]);
            offset += rune.Utf16SequenceLength;
        }
        return result;
    }
}

// ---------------------------------------------------------------------------
// JSON model.
// ---------------------------------------------------------------------------

internal sealed class Scenes
{
    public List<SceneCase> Cases { get; set; } = new();
}

internal sealed class SceneCase
{
    public string Id { get; set; } = "";
    public string Font { get; set; } = "";
    public string? Direction { get; set; }
    public List<FeatureSpec> Features { get; set; } = new();
    public string? Text { get; set; }
    public ushort[]? Utf16 { get; set; }
}

internal sealed class FeatureSpec
{
    public string Tag { get; set; } = "";
    public uint Value { get; set; }
}

internal sealed class Oracle
{
    public string? UnicodeVersion { get; set; }
    public bool GraphemeAvailable { get; set; } = true;
    public List<OracleCase> Cases { get; set; } = new();
    public Dictionary<string, SegmentationScene> Segmentation { get; set; } = new();
    public Dictionary<string, BidiScene> Bidi { get; set; } = new();
    public UcdReport Ucd { get; set; } = new();
}

internal sealed class SegmentationScene
{
    public List<int> LineBreaks { get; set; } = new();
    public List<int>? GraphemeBreaks { get; set; }
}

internal sealed class BidiScene
{
    public int ParaLevel { get; set; }
    public List<int> Levels { get; set; } = new();
    public string Visual { get; set; } = "";
}

internal sealed class UcdReport
{
    public string IcuVersion { get; set; } = "";
    public CatReport LineBreak { get; set; } = new();
    public CatReport GraphemeBreak { get; set; } = new();
    public CatReport Bidi { get; set; } = new();
}

internal sealed class CatReport
{
    public bool Available { get; set; } = true;
    public int Lines { get; set; }
    public int FilteredOut { get; set; }
    public List<int> MismatchLines { get; set; } = new();
}

internal sealed class OracleCase
{
    public string Id { get; set; } = "";
    public string Font { get; set; } = "";
    public string Direction { get; set; } = "ltr";
    public List<FeatureSpec> Features { get; set; } = new();
    public string? Text { get; set; }
    public ushort[]? Utf16 { get; set; }
    public List<OracleGlyph> Glyphs { get; set; } = new();
}

internal sealed class OracleGlyph
{
    public uint Gid { get; set; }
    public uint ClusterUtf16 { get; set; }
    public int XAdvance { get; set; }
    public int YAdvance { get; set; }
    public int XOffset { get; set; }
    public int YOffset { get; set; }
}

internal static class JsonOptions
{
    public static readonly JsonSerializerOptions Default = new()
    {
        WriteIndented = true,
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
        PropertyNameCaseInsensitive = true,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
    };
}

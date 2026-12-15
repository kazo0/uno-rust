using System.Text.Json;
using System.Text.Json.Serialization;
using HarfBuzzSharp;
using HbBuffer = HarfBuzzSharp.Buffer;

namespace TextOracle;

// SPIKE-05 oracle: reproduce Uno's exact HarfBuzz call sequence and write the
// shaped output to JSON. Usage: text-oracle <corpus-dir> <output-path>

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

        var scenes = JsonSerializer.Deserialize<Scenes>(
            File.ReadAllText(Path.Combine(corpusDir, "scenes.json")),
            JsonOptions.Default)!;

        var cases = new List<OracleCase>();
        foreach (var scene in scenes.Cases)
        {
            var fontPath = Path.Combine(fontsDir, scene.Font);
            var glyphs = Shape(fontPath, scene);
            cases.Add(new OracleCase
            {
                Id = scene.Id,
                Font = scene.Font,
                Direction = scene.Direction ?? "ltr",
                Features = scene.Features,
                Text = scene.Text,
                Utf16 = scene.Utf16,
                Glyphs = glyphs,
            });
        }

        var oracle = new Oracle { Cases = cases };
        Directory.CreateDirectory(Path.GetDirectoryName(outputPath)!);
        File.WriteAllText(outputPath, JsonSerializer.Serialize(oracle, JsonOptions.Default));
        Console.WriteLine($"wrote {cases.Count} case(s) to {outputPath}");
        return 0;
    }

    private static List<OracleGlyph> Shape(string fontPath, SceneCase scene)
    {
        // Same bytes the Rust side reads; face built from the font file.
        using var blob = Blob.FromFile(fontPath);
        using var face = new Face(blob, 0);
        using var font = new Font(face);

        // SkiaFontFace.HarfBuzzFont: SetScale(512, 512); SetFunctionsOpenType().
        font.SetScale(512, 512);
        font.SetFunctionsOpenType();

        using var buffer = new HbBuffer();
        // SkiaFont.FillBuffer: AddUtf16, GuessSegmentProperties, then override.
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
        buffer.Direction = scene.Direction == "rtl"
            ? Direction.RightToLeft
            : Direction.LeftToRight;

        var features = scene.Features
            .Select(f => new Feature(Tag.Parse(f.Tag), f.Value))
            .ToArray();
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
}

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
    public List<OracleCase> Cases { get; set; } = new();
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

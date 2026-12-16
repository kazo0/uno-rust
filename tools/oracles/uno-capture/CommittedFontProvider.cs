using System.Security.Cryptography;
using Uno.UI.Composition.Drawing;
using Uno.UI.Composition.Skia;
using Windows.UI.Text;

namespace UnoCapture;

/// <summary>One committed font file: its bytes, family name and provenance.</summary>
public sealed class CommittedFont
{
	public CommittedFont(string file, string sha256, byte[] bytes, string familyName)
	{
		File = file;
		Sha256 = sha256;
		Bytes = bytes;
		FamilyName = familyName;
	}

	public string File { get; }
	public string Sha256 { get; }
	public byte[] Bytes { get; }
	public string FamilyName { get; }

	public bool Matches(string name)
		=> string.Equals(FamilyName, name, StringComparison.OrdinalIgnoreCase)
			|| string.Equals(Path.GetFileName(File), name, StringComparison.OrdinalIgnoreCase)
			|| string.Equals(Path.GetFileNameWithoutExtension(File), name, StringComparison.OrdinalIgnoreCase);

	public IFont? Create(IFontProvider inner, FontWeight weight, FontStretch stretch, FontStyle style, float fontSize)
		=> inner.CreateFont(Bytes, null, weight, stretch, style, fontSize);
}

/// <summary>
/// Font provider serving only the committed font files (D-08): family lookup, character fallback and
/// the default font all resolve within the committed set, never the system.
/// </summary>
public sealed class CommittedFontProvider : IFontProvider
{
	private readonly IFontProvider _inner;

	public CommittedFontProvider(string repo, IEnumerable<string> files)
	{
		_inner = SkiaBackend.CreateFontProvider(enableFallback: false);
		Fonts = files.Select(relative =>
		{
			var bytes = File.ReadAllBytes(Path.Combine(repo, relative));
			var sha256 = Convert.ToHexStringLower(SHA256.HashData(bytes));
			string family;
			using (var data = SkiaSharp.SKData.CreateCopy(bytes))
			using (var typeface = SkiaSharp.SKTypeface.FromData(data, 0))
			{
				family = typeface?.FamilyName ?? Path.GetFileNameWithoutExtension(relative);
			}

			return new CommittedFont(relative.Replace('\\', '/'), sha256, bytes, family);
		}).ToList();
	}

	public IReadOnlyList<CommittedFont> Fonts { get; }

	public IFont? CreateFont(byte[] data, string? familyNameHint, FontWeight weight, FontStretch stretch, FontStyle style, float fontSize)
		=> _inner.CreateFont(data, familyNameHint, weight, stretch, style, fontSize);

	// SkiaFontProvider caches a fallback family's font per (family, style, size)
	// (_matchedFamilyCache) so a codepoint fallback keeps one IFont instance across a run and
	// shaping does not split at every glyph (which would break Arabic joining). Cache the same
	// way here so the committed-font capture matches Uno's real provider.
	private readonly Dictionary<(CommittedFont Font, FontWeight Weight, FontStretch Stretch, FontStyle Style, float Size), IFont?> _matched = new();

	public IFont? MatchFamily(string familyName, FontWeight weight, FontStretch stretch, FontStyle style, float fontSize)
		=> Find(familyName)?.Create(_inner, weight, stretch, style, fontSize);

	public ValueTask<IFont?> MatchFamilyAsync(string familyName, FontWeight weight, FontStretch stretch, FontStyle style, float fontSize)
		=> new(MatchFamily(familyName, weight, stretch, style, fontSize));

	public ValueTask<IFont?> MatchCharacterAsync(int codepoint, FontWeight weight, FontStretch stretch, FontStyle style, float fontSize)
	{
		foreach (var font in Fonts)
		{
			var key = (font, weight, stretch, style, fontSize);
			if (!_matched.TryGetValue(key, out var created))
			{
				created = font.Create(_inner, weight, stretch, style, fontSize);
				_matched[key] = created;
			}

			if (created is not null && created.ContainsGlyph(codepoint))
			{
				return new(created);
			}
		}

		return new((IFont?)null);
	}

	public IFont GetDefaultFont(FontWeight weight, FontStretch stretch, FontStyle style, float fontSize)
		=> Fonts[0].Create(_inner, weight, stretch, style, fontSize)
			?? throw new InvalidOperationException("The default committed font could not be created.");

	private CommittedFont? Find(string familyName)
	{
		foreach (var font in Fonts)
		{
			if (font.Matches(familyName))
			{
				return font;
			}
		}

		return null;
	}
}

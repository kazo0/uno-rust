using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// Initializes Uno's ICU data from this assembly's embedded icudt.dat before any text scene runs
/// (the same call Uno's source-generated initializer makes in an app head).
/// </summary>
internal static class IcuDataInitializer
{
	[System.Runtime.CompilerServices.ModuleInitializer]
	internal static void Initialize()
	{
		var icuType = Type.GetType("Microsoft.UI.Xaml.Documents.UnicodeText+ICU, Uno.UI");
		icuType?.GetMethod(
				"SetDataAssembly",
				System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Static)
			?.Invoke(null, new object[] { typeof(IcuDataInitializer).Assembly });
	}
}

/// <summary>
/// The SPIKE-05 corpus scenes (plan 03-14, REND-03). One Uno TextBlock per corpus case at FontSize 16,
/// NoWrap, so the oracle records the widths and heights the Rust UnicodeText port must reproduce.
/// </summary>
public sealed class TextCorpusScene : ILayoutScene
{
	public string Name => "text-corpus";

	public string Source => "uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs:1680-1708,1728; Documents/UnicodeText.cs";

	public Size WindowSize => new(800, 600);

	public UIElement Build()
	{
		var panel = new TextMeasurePanel { Name = "root", MeasureWidth = 800 };
		foreach (var testCase in TextCorpusData.LoadCases())
		{
			panel.Add(new TextBlock
			{
				Name = testCase.Id,
				Text = testCase.Text,
				FontFamily = new FontFamily(testCase.FontFamily),
				FontSize = 16,
				TextWrapping = TextWrapping.NoWrap,
			});
		}

		return panel;
	}
}

/// <summary>
/// A fixed set of Latin, Arabic and mixed strings at width 120 with every TextWrapping x TextTrimming
/// combination, MaxLines 2, LineHeight 24 with both line stacking strategies, TextAlignment
/// Center/Right/Justify and RightToLeft flow (plan 03-14, REND-03).
/// </summary>
public sealed class TextWrapTrimScene : ILayoutScene
{
	public string Name => "text-wrap-trim";

	public string Source => "uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs:376-1011";

	public Size WindowSize => new(400, 400);

	private static readonly (string Name, string Text, string Family)[] Strings =
	[
		("latin", "The quick brown fox jumps over the lazy dog", "Noto Sans"),
		("arabic", "مرحبا بالعالم، هذا نص عربي طويل بما يكفي ليلتف", "Noto Sans Arabic"),
		("mixed", "Hello مرحبا world مرحبا 123", "Noto Sans"),
	];

	public UIElement Build()
	{
		var panel = new TextMeasurePanel { Name = "root", MeasureWidth = 120 };

		TextWrapping[] wrappings = [TextWrapping.NoWrap, TextWrapping.Wrap, TextWrapping.WrapWholeWords];
		TextTrimming[] trimmings =
			[TextTrimming.None, TextTrimming.CharacterEllipsis, TextTrimming.WordEllipsis, TextTrimming.Clip];
		foreach (var (name, text, family) in Strings)
		{
			foreach (var wrapping in wrappings)
			{
				foreach (var trimming in trimmings)
				{
					panel.Add(new TextBlock
					{
						Name = $"wrap-{wrapping}-{trimming}-{name}",
						Text = text,
						FontFamily = new FontFamily(family),
						FontSize = 16,
						TextWrapping = wrapping,
						TextTrimming = trimming,
					});
				}
			}

			panel.Add(new TextBlock
			{
				Name = $"maxlines2-{name}",
				Text = text,
				FontFamily = new FontFamily(family),
				FontSize = 16,
				TextWrapping = TextWrapping.Wrap,
				TextTrimming = TextTrimming.CharacterEllipsis,
				MaxLines = 2,
			});

			foreach (var strategy in new[] { LineStackingStrategy.MaxHeight, LineStackingStrategy.BlockLineHeight })
			{
				panel.Add(new TextBlock
				{
					Name = $"lineheight24-{strategy}-{name}",
					Text = text,
					FontFamily = new FontFamily(family),
					FontSize = 16,
					TextWrapping = TextWrapping.Wrap,
					LineHeight = 24,
					LineStackingStrategy = strategy,
				});
			}

			foreach (var alignment in new[] { TextAlignment.Center, TextAlignment.Right, TextAlignment.Justify })
			{
				panel.Add(new TextBlock
				{
					Name = $"align-{alignment}-{name}",
					Text = text,
					FontFamily = new FontFamily(family),
					FontSize = 16,
					TextWrapping = TextWrapping.Wrap,
					TextAlignment = alignment,
				});
			}

			panel.Add(new TextBlock
			{
				Name = $"flow-rtl-{name}",
				Text = text,
				FontFamily = new FontFamily(family),
				FontSize = 16,
				TextWrapping = TextWrapping.Wrap,
				FlowDirection = FlowDirection.RightToLeft,
			});
		}

		return panel;
	}
}

/// <summary>Measures each child at a fixed available width and unbounded height, stacking them vertically.</summary>
public sealed class TextMeasurePanel : Panel
{
	private readonly List<UIElement> _children = new();

	public double MeasureWidth { get; init; } = 800;

	public void Add(UIElement child)
	{
		_children.Add(child);
		Children.Add(child);
	}

	protected override Size MeasureOverride(Size availableSize)
	{
		var height = 0.0;
		var width = 0.0;
		foreach (var child in _children)
		{
			child.Measure(new Size(MeasureWidth, double.PositiveInfinity));
			height += child.DesiredSize.Height;
			width = Math.Max(width, child.DesiredSize.Width);
		}

		return new Size(width, height);
	}

	protected override Size ArrangeOverride(Size finalSize)
	{
		var y = 0.0;
		foreach (var child in _children)
		{
			child.Arrange(new Rect(0, y, MeasureWidth, child.DesiredSize.Height));
			y += child.DesiredSize.Height;
		}

		return finalSize;
	}
}

internal static class TextCorpusData
{
	public sealed record Case(string Id, string FontFamily, string Text);

	public static IReadOnlyList<Case> LoadCases()
	{
		var path = Path.Combine(Program.Repo, "spikes/s05-text/corpus/scenes.json");
		using var document = JsonDocument.Parse(File.ReadAllText(path));
		var cases = new List<Case>();
		foreach (var element in document.RootElement.GetProperty("cases").EnumerateArray())
		{
			var id = element.GetProperty("id").GetString()!;
			var font = element.GetProperty("font").GetString()!;
			string text;
			if (element.TryGetProperty("text", out var textElement))
			{
				text = textElement.GetString()!;
			}
			else
			{
				var units = element.GetProperty("utf16").EnumerateArray().Select(unit => (char)unit.GetInt32()).ToArray();
				text = new string(units);
			}

			cases.Add(new Case(id, FamilyOf(font), text));
		}

		return cases;
	}

	private static string FamilyOf(string file) => file switch
	{
		"NotoSans-Regular.ttf" => "Noto Sans",
		"NotoSansArabic-Regular.ttf" => "Noto Sans Arabic",
		"NotoSansDevanagari-Regular.ttf" => "Noto Sans Devanagari",
		"NotoSansSC-VF.ttf" => "Noto Sans SC",
		"NotoSansThai-Regular.ttf" => "Noto Sans Thai",
		"NotoColorEmoji-Regular.ttf" => "Noto Color Emoji",
		_ => throw new InvalidOperationException($"Unknown corpus font '{file}'."),
	};
}

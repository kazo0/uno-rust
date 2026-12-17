using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace LayoutOracle.Scenes;

/// <summary>
/// The <c>textblock-inlines</c> oracle scene (plan 03-16, REND-03): TextBlocks exercising the
/// inline family (Run, Bold, Italic, LineBreak, Span overrides), a RightToLeft mixed
/// Arabic/English paragraph, a Devanagari + emoji line that needs font fallback, and
/// CharacterSpacing 50. Measured through Uno's TextBlock (TextBlock.cs:1680-1708, UnicodeText).
/// </summary>
public sealed class TextBlockInlinesScene : ILayoutScene
{
	public string Name => "textblock-inlines";

	public string Source => "uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs:1680-1708; src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs; Documents/{Inline,InlineCollection,Run,Span,LineBreak}.cs";

	public Size WindowSize => new(400, 400);

	public UIElement Build()
	{
		var panel = new TextMeasurePanel { Name = "root", MeasureWidth = 300 };

		panel.Add(new TextBlock
		{
			Name = "runs",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
			Inlines =
			{
				new Run { Text = "Plain " },
				new Bold { Inlines = { new Run { Text = "bold" } } },
				new Run { Text = " " },
				new Italic { Inlines = { new Run { Text = "italic" } } },
				new LineBreak(),
				new Run { Text = "second line" },
			},
		});

		panel.Add(new TextBlock
		{
			Name = "span",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
			Inlines =
			{
				new Span
				{
					FontSize = 20,
					Foreground = new SolidColorBrush(Color.FromArgb(0xFF, 0xD3, 0x2F, 0x2F)),
					Inlines = { new Run { Text = "Big red " } },
				},
				new Span
				{
					FontSize = 12,
					Inlines = { new Run { Text = "small" } },
				},
			},
		});

		panel.Add(new TextBlock
		{
			Name = "rtl",
			Text = "Hello مرحبا world مرحبا 123",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
			TextWrapping = TextWrapping.Wrap,
			FlowDirection = FlowDirection.RightToLeft,
		});

		panel.Add(new TextBlock
		{
			Name = "fallback",
			Text = "नमस्ते 😀 ok",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
		});

		panel.Add(new TextBlock
		{
			Name = "spacing",
			Text = "Spaced out",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
			CharacterSpacing = 50,
		});

		return panel;
	}
}

public sealed class TextBlockMultiParagraphScene : ILayoutScene
{
	public string Name => "textblock-multiparagraph";

	public string Source => "uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs:1680-1708; src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs; Documents/UnicodeText.ShapedText.cs:340-380";

	public Size WindowSize => new(400, 400);

	public UIElement Build()
	{
		var panel = new TextMeasurePanel { Name = "root", MeasureWidth = 300 };

		panel.Add(new TextBlock
		{
			Name = "text_newline",
			Text = "café\nbar",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
		});

		panel.Add(new TextBlock
		{
			Name = "inlines_accented",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
			Inlines =
			{
				new Run { Text = "naïve" },
				new LineBreak(),
				new Run { Text = "résumé" },
			},
		});

		panel.Add(new TextBlock
		{
			Name = "inlines_rtl",
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
			FlowDirection = FlowDirection.RightToLeft,
			Inlines =
			{
				new Run { Text = "Hello" },
				new LineBreak(),
				new Run { Text = "مرحبا بالعالم" },
			},
		});

		return panel;
	}
}

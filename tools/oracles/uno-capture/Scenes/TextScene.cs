using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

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
/// The <c>text-basic</c> golden scene (D-14, plan 03-16, REND-03): the textblock-inlines
/// content (Run/Bold/Italic/LineBreak, Span overrides, RTL mixed paragraph, Devanagari + emoji
/// fallback, CharacterSpacing 50) plus wrapping, CharacterEllipsis, MaxLines 2, LineHeight 28
/// and an underlined run. Committed fonts only (D-08), explicit foreground colours.
/// </summary>
public sealed class TextScene : ElementSceneBase
{
	public override string Name => "text-basic";

	public override Size WindowSize => new(320, 240);

	private static readonly SolidColorBrush Ink = new(Color.FromArgb(0xFF, 0x1A, 0x1A, 0x1A));
	private static readonly SolidColorBrush Red = new(Color.FromArgb(0xFF, 0xD3, 0x2F, 0x2F));

	private static TextBlock Block(string name, double x, double y)
	{
		var block = new TextBlock
		{
			Name = name,
			FontFamily = new FontFamily("Noto Sans"),
			FontSize = 16,
			Foreground = Ink,
		};
		Canvas.SetLeft(block, x);
		Canvas.SetTop(block, y);
		return block;
	}

	protected override UIElement Build()
	{
		var root = new Canvas { Name = "root" };

		var runs = Block("runs", 8, 6);
		runs.Inlines.Add(new Run { Text = "Plain " });
		runs.Inlines.Add(new Bold { Inlines = { new Run { Text = "bold" } } });
		runs.Inlines.Add(new Run { Text = " " });
		runs.Inlines.Add(new Italic { Inlines = { new Run { Text = "italic" } } });
		runs.Inlines.Add(new LineBreak());
		runs.Inlines.Add(new Run { Text = "second line" });
		root.Children.Add(runs);

		var span = Block("span", 8, 52);
		span.Inlines.Add(new Span
		{
			FontSize = 20,
			Foreground = Red,
			Inlines = { new Run { Text = "Big red " } },
		});
		span.Inlines.Add(new Span
		{
			FontSize = 12,
			Inlines = { new Run { Text = "small" } },
		});
		root.Children.Add(span);

		var rtl = Block("rtl", 8, 84);
		rtl.Width = 144;
		rtl.Text = "Hello مرحبا world مرحبا 123";
		rtl.TextWrapping = TextWrapping.Wrap;
		rtl.FlowDirection = FlowDirection.RightToLeft;
		root.Children.Add(rtl);

		var fallback = Block("fallback", 8, 146);
		fallback.Text = "नमस्ते 😀 ok";
		root.Children.Add(fallback);

		var spacing = Block("spacing", 8, 174);
		spacing.Text = "Spaced out";
		spacing.CharacterSpacing = 50;
		root.Children.Add(spacing);

		var underline = Block("underline", 8, 202);
		underline.Inlines.Add(new Underline { Inlines = { new Run { Text = "Underlined" } } });
		underline.Inlines.Add(new Run { Text = " text" });
		root.Children.Add(underline);

		var wrap = Block("wrap", 164, 6);
		wrap.Width = 144;
		wrap.Text = "The quick brown fox jumps over the lazy dog";
		wrap.TextWrapping = TextWrapping.Wrap;
		root.Children.Add(wrap);

		var maxLines = Block("maxlines", 164, 78);
		maxLines.Width = 144;
		maxLines.Text = "Wrapping, trimming and MaxLines keep the first two lines and trim the rest with an ellipsis";
		maxLines.TextWrapping = TextWrapping.Wrap;
		maxLines.TextTrimming = TextTrimming.CharacterEllipsis;
		maxLines.MaxLines = 2;
		maxLines.LineHeight = 28;
		root.Children.Add(maxLines);

		var lineHeight = Block("lineheight", 164, 140);
		lineHeight.Text = "First line\nSecond line";
		lineHeight.LineHeight = 28;
		root.Children.Add(lineHeight);

		var trim = Block("trim", 164, 200);
		trim.Width = 144;
		trim.Text = "Character ellipsis on a long single line";
		trim.TextTrimming = TextTrimming.CharacterEllipsis;
		root.Children.Add(trim);

		return root;
	}
}

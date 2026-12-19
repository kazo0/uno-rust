using System.Reflection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The catalog golden scene (A11Y-02, RESEARCH Pattern 5): loads the same
/// <c>apps/catalog/pages/&lt;Page&gt;.xaml</c> file the Rust catalog embeds, under Uno's headless
/// host and Fluent theme, with the requested theme, text scale and state. The page is the single
/// XAML source (D-01); transient states come from <c>VisualStateManager.GoToState</c> as a
/// reference-rendering device only (D-03) — the page itself has no state-override mode.
/// </summary>
public sealed class CatalogScene : ElementSceneBase
{
	/// <summary>The catalog window size in DIPs (<c>apps/catalog/src/shell.rs</c> WINDOW).</summary>
	public const float WindowWidth = 1024f;
	public const float WindowHeight = 720f;

	public override string Name => "catalog";

	public override Size WindowSize => new(WindowWidth, WindowHeight);

	/// <summary><c>catalog-&lt;page&gt;-&lt;theme&gt;-ts&lt;pct&gt;[-&lt;state&gt;]-&lt;dpi&gt;</c>.</summary>
	public override string GoldenStem(float scale)
	{
		var page = Program.Page.ToLowerInvariant();
		var ts = (int)Math.Round(Program.TextScale * 100);
		var state = Program.State == "normal" ? "" : $"-{Program.State}";
		return $"catalog-{page}-{Program.Theme}-ts{ts}{state}-{(int)Math.Round(scale * 100)}";
	}

	protected override UIElement Build()
	{
		EnsureFluentResources();
		ApplyHighContrast();
		Uno.UI.FeatureConfiguration.Font.TextScaleFactor = Program.TextScale;

		var xamlPath = Path.Combine(Program.Repo, "apps", "catalog", "pages", Program.Page + ".xaml");
		var root = (UIElement)XamlReader.Load(File.ReadAllText(xamlPath));
		if (root is FrameworkElement element)
		{
			element.RequestedTheme = Program.Theme == "light" ? ElementTheme.Light : ElementTheme.Dark;
		}

		ApplyState(root);
		return root;
	}

	protected override void ExtendSidecar(Dictionary<string, object> sidecar, CaptureContext ctx)
	{
		sidecar["scene"] = GoldenStem(ctx.Scale);
		sidecar["theme"] = Program.Theme switch
		{
			"dark" => "Dark",
			"highcontrast" => "HighContrast",
			_ => "Light",
		};
		sidecar["text_scale"] = Program.TextScale;
		sidecar["high_contrast"] = Program.Theme == "highcontrast";
		sidecar["state"] = Program.State;
	}

	/// <summary>
	/// <c>App.xaml</c>'s <c>&lt;XamlControlsResources/&gt;</c>: registers the Fluent default styles
	/// and merges the theme dictionaries into the application resources.
	/// </summary>
	private static void EnsureFluentResources()
	{
		var resources = Application.Current.Resources;
		if (resources.MergedDictionaries.OfType<XamlControlsResources>().Any())
		{
			return;
		}
		resources.MergedDictionaries.Add(new XamlControlsResources());
	}

	/// <summary>
	/// High contrast runs on the Dark base theme with Windows' High Contrast Black palette, the
	/// same palette the Rust catalog applies through its settings path (D-04,
	/// <c>apps/catalog/src/settings.rs</c>). The palette and flag are internal test hooks in Uno;
	/// set them through reflection.
	/// </summary>
	private static void ApplyHighContrast()
	{
		if (Program.Theme != "highcontrast")
		{
			return;
		}

		var accessibility = typeof(Uno.WinRTFeatureConfiguration).GetNestedType("Accessibility", BindingFlags.Public | BindingFlags.Static)
			?? throw new InvalidOperationException("Uno.WinRTFeatureConfiguration.Accessibility not found");
		var colorsType = typeof(Uno.WinRTFeatureConfiguration).Assembly.GetType("Uno.Helpers.Theming.HighContrastSystemColors", throwOnError: true)!;
		var palette = HighContrastBlack();
		var colors = Activator.CreateInstance(colorsType, palette)!;
		var colorsOverride = accessibility.GetProperty("HighContrastSystemColorsOverride", BindingFlags.Static | BindingFlags.NonPublic)!;
		colorsOverride.SetValue(null, colors);
		var highContrast = accessibility.GetProperty("HighContrast", BindingFlags.Static | BindingFlags.Public)!;
		highContrast.SetValue(null, true);
	}

	/// <summary>Windows' High Contrast Black palette (the order of <c>HighContrastSystemColors</c>).</summary>
	private static Color[] HighContrastBlack()
	{
		static Color Rgb(uint rgb) => Color.FromArgb(0xFF, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);
		var black = Rgb(0x000000);
		var white = Rgb(0xFFFFFF);
		var gray = Rgb(0x3FF23F);
		return
		[
			black,      // ButtonFaceColor
			white,      // ButtonTextColor
			gray,       // GrayTextColor
			Rgb(0x1AEBFF), // HighlightColor
			black,      // HighlightTextColor
			Rgb(0xFFFF00), // HotlightColor
			black,      // WindowColor
			white,      // WindowTextColor
			black,      // ActiveCaptionColor
			black,      // BackgroundColor
			white,      // CaptionTextColor
			black,      // InactiveCaptionColor
			white,      // InactiveCaptionTextColor
			gray,       // DisabledTextColor
		];
	}

	/// <summary>Drives a transient state for the state sheets (reference-rendering device only).</summary>
	private static void ApplyState(UIElement root)
	{
		// Task 2 adds the per-family state table.
	}
}

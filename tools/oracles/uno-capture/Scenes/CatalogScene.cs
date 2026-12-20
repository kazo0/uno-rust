using System.Reflection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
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
		ApplyTheme();
		EnsureFluentResources();
		ApplyHighContrast();
		Uno.UI.FeatureConfiguration.Font.TextScaleFactor = Program.TextScale;

		var xamlPath = Path.Combine(Program.Repo, "apps", "catalog", "pages", Program.Page + ".xaml");
		return (UIElement)XamlReader.Load(File.ReadAllText(xamlPath));
	}

	/// <summary>
	/// The base theme: Light, or Dark for Dark and HighContrast (matching the catalog settings,
	/// which run HighContrast on the Dark base theme). Sets Uno's ambient system theme override
	/// before the page loads, so its templates and ThemeResources resolve in that theme.
	/// </summary>
	private static void ApplyTheme()
	{
		var assembly = typeof(Uno.WinRTFeatureConfiguration).Assembly;
		var helper = assembly.GetType("Uno.Helpers.Theming.SystemThemeHelper", throwOnError: true)!;
		var themeType = assembly.GetType("Uno.Helpers.Theming.SystemTheme", throwOnError: true)!;
		var theme = Enum.Parse(themeType, Program.Theme == "light" ? "Light" : "Dark");
		helper.GetProperty("SystemThemeOverride", BindingFlags.Static | BindingFlags.NonPublic)!.SetValue(null, theme);
	}

	protected override void OnLaidOut(UIElement root) => ApplyState(root);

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
		var colors = Activator.CreateInstance(
			colorsType,
			BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic,
			binder: null,
			args: palette.Cast<object>().ToArray(),
			culture: null)!;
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

	/// <summary>
	/// The state-sheet target per family: the page element and the VisualState the Rust candidate
	/// drives through synthetic input (D-03). The oracle calls <c>GoToState</c> as a
	/// reference-rendering device only; the page has no state-override mode.
	/// </summary>
	private static readonly Dictionary<(string Page, string State), (string Target, string Vsm)> StateTargets = new()
	{
		[("Buttons", "pointerover")] = ("DefaultButton", "PointerOver"),
		[("Toggles", "checked")] = ("CheckUnchecked", "CheckedNormal"),
		[("RangeProgress", "pointerover")] = ("SliderDefault", "PointerOver"),
		[("TextInput", "focused")] = ("TextFilled", "Focused"),
		[("Dropdowns", "pointerover")] = ("ComboSelected", "PointerOver"),
		[("FlyoutsDialogs", "pointerover")] = ("FlyoutButton", "PointerOver"),
	};

	/// <summary>Drives a transient state for the state sheets (reference-rendering device only).</summary>
	private static void ApplyState(UIElement root)
	{
		if (Program.State == "normal")
		{
			return;
		}

		if (!StateTargets.TryGetValue((Program.Page, Program.State), out var target))
		{
			throw new InvalidOperationException($"no state '{Program.State}' for catalog page '{Program.Page}'");
		}

		var element = ((FrameworkElement)root).FindName(target.Target) as UIElement
			?? throw new InvalidOperationException($"catalog page '{Program.Page}' has no element '{target.Target}'");

		if (element is not Control control)
		{
			throw new InvalidOperationException($"state target '{target.Target}' is not a Control");
		}

		if (!VisualStateManager.GoToState(control, target.Vsm, false))
		{
			throw new InvalidOperationException($"GoToState({target.Vsm}) on '{target.Target}' returned false");
		}
	}

}

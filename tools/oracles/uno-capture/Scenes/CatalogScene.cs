using System.Reflection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Windows.ApplicationModel.Resources;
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
		PinAccentPalette();
		// The headless entry point has no generated App.InitializeComponent to register Uno.UI's
		// localized defaults (including TEXT_TOGGLESWITCH_ON/OFF).
		ResourceLoader.DefaultLanguage = "en-US";
		ResourceLoader.AddLookupAssembly(typeof(Application).Assembly);
		EnsureFluentResources();
		ApplyHighContrast();
		Uno.UI.FeatureConfiguration.Font.TextScaleFactor = Program.TextScale;

		var xamlPath = Path.Combine(Program.Repo, "apps", "catalog", "pages", Program.Page + ".xaml");
		var page = (FrameworkElement)XamlReader.Load(File.ReadAllText(xamlPath));
		if (Program.Page == "Lists")
		{
			var source = (CollectionViewSource)page.Resources["GroupedSource"];
			source.ItemsPath = new PropertyPath(nameof(FoodGroup.Items));
			source.Source = new FoodGroup[]
			{
				new("Fruits", ["Apple", "Pear"]),
				new("Vegetables", ["Carrot", "Pea"]),
				new("Grains", ["Rice", "Oats"]),
			};
			var list = Named<ListView>(page, "GroupedListView");
			list.GroupStyle.Add((GroupStyle)page.Resources["FoodGroupStyle"]);
			list.ItemsSource = source.View;
		}
		return page;
	}

	public sealed record FoodGroup(string Name, string[] Items);

	// Use Uno's exact SystemResources palette, as in Given_Hyperlink. Deriving the shades from
	// the base blue alone gives different colors.
	private static void PinAccentPalette()
	{
		var assembly = typeof(Uno.WinRTFeatureConfiguration).Assembly;
		var helper = assembly.GetType("Uno.Helpers.Theming.AccentColorHelper", throwOnError: true)!;
		var palette = assembly.GetType("Uno.Helpers.Theming.AccentColorPalette", throwOnError: true)!;
		helper.GetMethod("SetOverridePalette", BindingFlags.Static | BindingFlags.NonPublic)!
			.Invoke(null, [palette.GetProperty("Default")!.GetValue(null)]);
	}

	private static string[] ResolvedAccentPalette() =>
		new[] { "", "Dark1", "Dark2", "Dark3", "Light1", "Light2", "Light3" }
			.Select(suffix => (Color)Application.Current.Resources["SystemAccentColor" + suffix])
			.Select(c => $"#{c.A:X2}{c.R:X2}{c.G:X2}{c.B:X2}").ToArray();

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

	/// <summary>The loaded page, kept for the sidecar diagnostics written after the snapshot.</summary>
	private FrameworkElement? _page;
	private int _animatedIconFallbacks;
	private int _settledStoryboards;

	protected override void OnLaidOut(UIElement root)
	{
		_page = (FrameworkElement)root;
		ApplyState(root);
	}

	protected override async Task BeforeSnapshot(UIElement root)
	{
		foreach (var icon in Tree(root).OfType<AnimatedIcon>().ToArray())
		{
			icon.Source = null;
			_animatedIconFallbacks++;
		}

		// The groups are attached to template roots. Finish the transition first, since its
		// Completed handler can start the current state's storyboard (VisualStateGroup.cs).
		foreach (var group in Tree(root).OfType<FrameworkElement>()
			.SelectMany(VisualStateManager.GetVisualStateGroups).ToArray())
		{
			foreach (var transition in group.Transitions)
			{
				if (transition.Storyboard is { } running && running.GetCurrentState() == ClockState.Active)
				{
					Settle(running);
				}
			}
			if (group.CurrentState?.Storyboard is { } storyboard)
			{
				Settle(storyboard);
			}
		}
		root.UpdateLayout();
		await WaitForDispatcherIdle();
		await WaitForRenderedFrame(TimeSpan.FromSeconds(2));
	}

	private void Settle(Storyboard storyboard)
	{
		if (storyboard.RepeatBehavior.Type == RepeatBehaviorType.Forever)
		{
			storyboard.Pause();
			storyboard.SeekAlignedToLastTick(TimeSpan.Zero);
		}
		else
		{
			storyboard.SkipToFill();
		}
		_settledStoryboards++;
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

		var page = _page ?? throw new InvalidOperationException("the catalog page was not laid out");
		var diagnostics = new Dictionary<string, object>
		{
			["AccentPalette"] = ResolvedAccentPalette(),
			["AnimatedIconFallbacks"] = _animatedIconFallbacks,
			["SettledStoryboards"] = _settledStoryboards,
		};
		switch (Program.Page)
		{
			case "Lists":
				// Realized item containers per list (oracle validity, 08-31): an Uno render with an
				// empty ItemsPresenter is not a valid reference.
				diagnostics["ListBoxContainers"] = CountContainers<ListBoxItem>(page, "SampleListBox");
				diagnostics["ListViewContainers"] = CountContainers<ListViewItem>(page, "SampleListView");
				var grouped = Named<ListView>(page, "GroupedListView");
				if (!grouped.IsGrouping || grouped.ItemsSource is not ICollectionView { CollectionGroups.Count: 3 })
				{
					throw new InvalidOperationException("The Lists reference needs three collection groups.");
				}
				diagnostics["GroupedListViewGroups"] = ((ICollectionView)grouped.ItemsSource).CollectionGroups.Count;
				diagnostics["GroupedListViewContainers"] = CountContainers<ListViewItem>(page, "GroupedListView");
				diagnostics["GroupedListViewHeaders"] = CountContainers<ListViewHeaderItem>(page, "GroupedListView");
				diagnostics["GridViewContainers"] = CountContainers<GridViewItem>(page, "SampleGridView");
				diagnostics["FlipViewContainers"] = CountContainers<FlipViewItem>(page, "SampleFlipView");
				break;
			case "TabView":
				diagnostics["TabViewSelectedContentLoaded"] = SelectedTabContentLoaded(page);
				break;
			case "RangeProgress":
				// Orchestrator ruling (08-31, owner away): Uno draws both ProgressRings through
				// AnimatedVisualPlayer + LottieGen code (ProgressRing.xaml's template is a LottiePlayer
				// only; AnimatedVisualPlayer is REND-05, v2), so both rings' laid-out bounds are
				// excluded, computed here from the elements at capture time, never hand-typed.
				var excludes = new List<Dictionary<string, object>>();
				foreach (var name in new[] { "RingDeterminate", "RingIndeterminate" })
				{
					var bounds = WindowPixelBounds(page, name, ctx.Scale);
					diagnostics[name + "Bounds"] = bounds;
					excludes.Add(new Dictionary<string, object>
					{
						["reason"] = $"ProgressRing {name}: Uno draws it through AnimatedVisualPlayer (Lottie, REND-05 v2); tracking/deviations/08-31-catalog-oracle.md",
						["rect"] = new[] { bounds["left"], bounds["top"], bounds["right"], bounds["bottom"] },
					});
				}
				sidecar["exclude"] = excludes.ToArray();
				break;
		}

		sidecar["diagnostics"] = diagnostics;
	}

	private static T Named<T>(FrameworkElement page, string name) where T : class
		=> page.FindName(name) as T
			?? throw new InvalidOperationException($"catalog page '{Program.Page}' has no {typeof(T).Name} '{name}'");

	/// <summary>The <typeparamref name="TContainer"/>s in the visual tree under the named list.</summary>
	private static int CountContainers<TContainer>(FrameworkElement page, string name) where TContainer : DependencyObject
		=> Tree(Named<DependencyObject>(page, name)).OfType<TContainer>().Count();

	private static IEnumerable<DependencyObject> Tree(DependencyObject root)
	{
		var stack = new Stack<DependencyObject>();
		stack.Push(root);
		while (stack.Count > 0)
		{
			var element = stack.Pop();
			yield return element;

			for (var i = VisualTreeHelper.GetChildrenCount(element) - 1; i >= 0; i--)
			{
				stack.Push(VisualTreeHelper.GetChild(element, i));
			}
		}
	}

	/// <summary>Whether the selected TabViewItem's content is in the visual tree under the TabView.</summary>
	private static bool SelectedTabContentLoaded(FrameworkElement page)
	{
		var tabView = Named<TabView>(page, "SampleTabView");
		if ((tabView.SelectedItem as TabViewItem)?.Content is not DependencyObject content)
		{
			return false;
		}

		for (var current = content; current is not null; current = VisualTreeHelper.GetParent(current))
		{
			if (ReferenceEquals(current, tabView))
			{
				return true;
			}
		}

		return false;
	}

	/// <summary>
	/// The named element's laid-out bounds in window pixels at <paramref name="scale"/>, rounded
	/// outward, as <c>{left, top, right, bottom}</c> (the image-diff exclude rect convention:
	/// right and bottom exclusive).
	/// </summary>
	private static Dictionary<string, int> WindowPixelBounds(FrameworkElement page, string name, float scale)
	{
		var element = Named<FrameworkElement>(page, name);
		var bounds = element.TransformToVisual(null).TransformBounds(new Rect(0, 0, element.ActualWidth, element.ActualHeight));
		return new Dictionary<string, int>
		{
			["left"] = (int)Math.Floor(bounds.Left * scale),
			["top"] = (int)Math.Floor(bounds.Top * scale),
			["right"] = (int)Math.Ceiling(bounds.Right * scale),
			["bottom"] = (int)Math.Ceiling(bounds.Bottom * scale),
		};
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
		UseStackPanelForListBox(resources);
	}

	/// <summary>
	/// At the Uno pin <c>VirtualizingStackPanel</c> is not implemented on Skia
	/// (<c>OrientedVirtualizingPanel</c> throws <c>NotSupportedException</c> from layout), and the
	/// Fluent ListBox style's ItemsPanel is a <c>VirtualizingStackPanel</c>. The exception aborts the
	/// whole layout pass, so the ListBox draws empty and the lists after it never realize their
	/// containers. Uno's own overlay keeps a <c>StackPanel</c> for FlipView for the same reason
	/// (<c>UnoFluentOverlay.xaml</c>); the oracle does the same for ListBox, as an implicit style in
	/// the oracle's application resources based on <c>DefaultListBoxStyle</c> (the page is not
	/// touched). A stack panel lays out the page's three items exactly as a VirtualizingStackPanel does
	/// (tracking/deviations/08-31-catalog-oracle.md).
	/// </summary>
	private static void UseStackPanelForListBox(ResourceDictionary resources)
	{
		if (!resources.TryGetValue("DefaultListBoxStyle", out var basedOn) || basedOn is not Style listBoxStyle)
		{
			throw new InvalidOperationException("the Fluent resources have no DefaultListBoxStyle");
		}

		var panel = (ItemsPanelTemplate)XamlReader.Load(
			"<ItemsPanelTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'><StackPanel /></ItemsPanelTemplate>");
		var style = new Style(typeof(ListBox)) { BasedOn = listBoxStyle };
		style.Setters.Add(new Setter(ItemsControl.ItemsPanelProperty, panel));
		resources[typeof(ListBox)] = style;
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

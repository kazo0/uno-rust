// Phase 3 Wave 0 layout oracle: builds a scene's element tree in Uno's headless host at a given
// rasterization scale and dumps per-named-element layout numbers (DesiredSize, LayoutSlot, RenderSize,
// ActualOffset) with provenance. Expected values come from Uno at the pin (D-02, D-03).
//
//   dotnet run --project tools/oracles/layout-oracle -c Release -- --scene <name> --scale <s> --out DIR --repo DIR [--uno X:/src/uno]
//
// The headless host runs on its dedicated dispatcher thread; OnLaunched builds the tree, activates the
// window, forces layout, then records after one dispatcher idle. Fonts come only from committed files
// (D-08) through CommittedFontProvider, never system fonts.

using System.Globalization;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Security.Cryptography;
using System.Text.Json;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Uno.UI.Composition.Drawing;
using Uno.UI.Composition.Skia;
using Uno.UI.Hosting;
using Windows.Foundation;
using Windows.UI.Text;

namespace LayoutOracle;

public static class Program
{
	internal static string Repo = ".";
	internal static string UnoRoot = @"X:\src\uno";
	internal static string OutDir = "tests/oracle/layout";
	internal static float Scale = 1f;
	internal static ILayoutScene Scene = null!;
	internal static IGraphicsProvider Graphics = null!;
	internal static CommittedFontProvider Fonts = null!;
	internal static int ExitCode = 1;

	// D-08: the committed font set (OpenSans + the SPIKE-05 Noto set); no system font is ever consulted.
	internal static readonly string[] FontFiles =
	[
		"spikes/s01-skia-capi/assets/OpenSans-Regular.ttf",
		"spikes/s05-text/fonts/NotoSans-Regular.ttf",
		"spikes/s05-text/fonts/NotoSansArabic-Regular.ttf",
		"spikes/s05-text/fonts/NotoSansDevanagari-Regular.ttf",
		"spikes/s05-text/fonts/NotoSansSC-VF.ttf",
		"spikes/s05-text/fonts/NotoSansThai-Regular.ttf",
		"spikes/s05-text/fonts/NotoColorEmoji-Regular.ttf",
	];

	[STAThread]
	public static int Main(string[] args)
	{
		var scaleText = "1.00";
		string? sceneName = null;
		for (var i = 0; i < args.Length; i++)
		{
			switch (args[i])
			{
				case "--scene": sceneName = args[++i]; break;
				case "--scale": scaleText = args[++i]; break;
				case "--out": OutDir = args[++i]; break;
				case "--repo": Repo = Path.GetFullPath(args[++i]); break;
				case "--uno": UnoRoot = args[++i]; break;
				default:
					Console.Error.WriteLine($"layout-oracle: unknown argument {args[i]}");
					return 3;
			}
		}

		if (!float.TryParse(scaleText, NumberStyles.Float, CultureInfo.InvariantCulture, out Scale)
			|| !float.IsFinite(Scale) || Scale <= 0)
		{
			Console.Error.WriteLine($"layout-oracle: invalid --scale '{scaleText}'");
			return 3;
		}

		var scenes = DiscoverScenes();
		if (sceneName is null || !scenes.TryGetValue(sceneName, out var scene))
		{
			Console.Error.WriteLine(
				$"layout-oracle: unknown scene '{sceneName}'. Known: {string.Join(", ", scenes.Keys.OrderBy(k => k, StringComparer.Ordinal))}");
			return 3;
		}
		Scene = scene;

		Graphics = SkiaBackend.CreateGraphicsProvider(GraphicsContextKind.Software);
		Fonts = new CommittedFontProvider(Repo, FontFiles);

		// Headless WithSize is in raw pixels and logical bounds are raw / scale. Keep the scene's logical
		// window constant across scales so only rounding differs between the four files (D-03).
		var rawWidth = Math.Max(1, (int)Math.Round(Scene.WindowSize.Width * Scale));
		var rawHeight = Math.Max(1, (int)Math.Round(Scene.WindowSize.Height * Scale));

		var host = UnoPlatformHostBuilder.Create()
			.App(() => new OracleApp())
			.GraphicsBackend(Graphics)
			.FontProvider(Fonts)
			.UseHeadless(h => h.WithSize(rawWidth, rawHeight).WithScale(Scale))
			.Build();
		host.Run();
		return ExitCode;
	}

	private static Dictionary<string, ILayoutScene> DiscoverScenes()
	{
		var scenes = new Dictionary<string, ILayoutScene>(StringComparer.Ordinal);
		foreach (var type in typeof(Program).Assembly.GetTypes())
		{
			if (!type.IsClass || type.IsAbstract || !typeof(ILayoutScene).IsAssignableFrom(type)
				|| type.GetConstructor(Type.EmptyTypes) is null)
			{
				continue;
			}

			var scene = (ILayoutScene)Activator.CreateInstance(type)!;
			scenes[scene.Name] = scene;
		}

		return scenes;
	}

	internal static void WriteResult(UIElement root)
	{
		var nodes = new List<object>();
		Walk(root, nodes);

		var fonts = Fonts.Fonts.Select(font => new SortedDictionary<string, object?>(StringComparer.Ordinal)
		{
			["file"] = font.File,
			["sha256"] = font.Sha256,
		}).ToArray();

		var document = new SortedDictionary<string, object?>(StringComparer.Ordinal)
		{
			["scene"] = Scene.Name,
			["source"] = Scene.Source,
			["uno_sha"] = Git("rev-parse HEAD"),
			["scale"] = (double)Scale,
			["window"] = new[] { Scene.WindowSize.Width, Scene.WindowSize.Height },
			["fonts"] = fonts,
			["nodes"] = nodes,
		};

		var outDir = Path.IsPathRooted(OutDir) ? OutDir : Path.Combine(Repo, OutDir);
		Directory.CreateDirectory(outDir);
		var path = Path.Combine(outDir, $"{Scene.Name}@{Scale.ToString("0.00", CultureInfo.InvariantCulture)}.json");
		var json = JsonSerializer.Serialize(document, new JsonSerializerOptions { WriteIndented = true })
			.Replace("\r\n", "\n") + "\n";
		File.WriteAllText(path, json);
		Console.WriteLine($"wrote {path}");
	}

	private static void Walk(UIElement element, List<object> nodes)
	{
		if (element is FrameworkElement fe && !string.IsNullOrEmpty(fe.Name))
		{
			var slot = LayoutInformation.GetLayoutSlot(fe);
			var offset = fe.ActualOffset;
			nodes.Add(new SortedDictionary<string, object?>(StringComparer.Ordinal)
			{
				["name"] = fe.Name,
				["desired"] = new[] { fe.DesiredSize.Width, fe.DesiredSize.Height },
				["layout_slot"] = new[] { slot.X, slot.Y, slot.Width, slot.Height },
				["render_size"] = new[] { fe.RenderSize.Width, fe.RenderSize.Height },
				["actual_offset"] = new[] { (double)offset.X, (double)offset.Y },
			});
		}

		var count = VisualTreeHelper.GetChildrenCount(element);
		for (var i = 0; i < count; i++)
		{
			if (VisualTreeHelper.GetChild(element, i) is UIElement child)
			{
				Walk(child, nodes);
			}
		}
	}

	internal static string Git(string args)
	{
		using var p = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("git", $"-C \"{UnoRoot}\" {args}")
		{
			RedirectStandardOutput = true,
		})!;
		var output = p.StandardOutput.ReadToEnd().Trim();
		p.WaitForExit();
		return p.ExitCode == 0 ? output : throw new InvalidOperationException($"git {args} failed in {UnoRoot}");
	}
}

public sealed class OracleApp : Application
{
	protected override async void OnLaunched(LaunchActivatedEventArgs args)
	{
		try
		{
			var root = Program.Scene.Build();
			CoreWindowLayoutHost.Attach(root, Program.Scene.WindowSize, Program.Scale);

			// A scene with asynchronous content (image decodes) records once that content is in.
			if (Program.Scene is IAsyncLayoutScene asyncScene)
			{
				var ready = asyncScene.StartAsync(root);
				if (await Task.WhenAny(ready, Task.Delay(TimeSpan.FromSeconds(30))) != ready)
				{
					throw new TimeoutException($"scene '{Program.Scene.Name}' did not become ready");
				}

				await ready;
			}

			// One dispatcher idle, then record: layout has settled.
			DispatcherQueue.GetForCurrentThread().TryEnqueue(DispatcherQueuePriority.Low, () =>
			{
				try
				{
					CoreWindowLayoutHost.Layout(root, Program.Scene.WindowSize);
					Program.WriteResult(root);
					Program.ExitCode = 0;
				}
				catch (Exception e)
				{
					Console.Error.WriteLine($"layout-oracle: {e}");
				}
				finally
				{
					Exit();
				}
			});
		}
		catch (Exception e)
		{
			Console.Error.WriteLine($"layout-oracle: {e}");
			Exit();
		}
	}
}

/// <summary>
/// Attaches a scene tree to Uno's CoreWindow content root and lays it out at the given logical window
/// size and rasterization scale.
/// <para>
/// At the pinned Uno commit a headless <c>Window</c> publishes its geometry before registering its
/// XamlRoot, so the first <c>XamlRoot.Changed</c> resolves DisplayInformation through
/// <c>XamlRootMap</c> and throws. This drives the same ContentRoot / VisualTree / RootScale layout path
/// directly, without a native window.
/// </para>
/// </summary>
internal static class CoreWindowLayoutHost
{
	private const BindingFlags Any = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;

	public static void Attach(UIElement root, Size windowSize, float scale)
	{
		EnsureCurrentWindowStub();

		var coreType = typeof(UIElement).Assembly.GetType("Uno.UI.Xaml.Core.CoreServices", throwOnError: true)!;
		var core = coreType.GetProperty("Instance", BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic)!.GetValue(null)!;
		var visualTreeProp = coreType.GetProperty("MainVisualTree", Any)!;
		var visualTree = visualTreeProp.GetValue(core);
		if (visualTree is null)
		{
			coreType.GetMethod("InitCoreWindowContentRoot", Any)!.Invoke(core, null);
			visualTree = visualTreeProp.GetValue(core)!;
		}

		var vtType = visualTree.GetType();
		vtType.GetMethod("GetOrCreateXamlRoot", Any)!.Invoke(visualTree, null);

		var rootScale = vtType.GetProperty("RootScale", Any)!.GetValue(visualTree)!;
		rootScale.GetType().GetMethod("SetTestOverride", Any)!.Invoke(rootScale, new object[] { scale });

		vtType.GetMethod("SetPublicRootVisual", Any)!.Invoke(visualTree, new object?[] { root, null, null });

		Layout(root, windowSize);
	}

	public static void Layout(UIElement root, Size windowSize)
	{
		root.Measure(windowSize);
		root.Arrange(new Rect(0, 0, windowSize.Width, windowSize.Height));
	}

	/// <summary>
	/// The CoreWindow content root's <see cref="XamlRoot"/> reports bounds through
	/// <c>Window.Current</c>. A real Window would run the native (headless) initialization that throws at
	/// this pin, so install an uninitialized Window whose bounds are empty; the layout pass itself does
	/// not read them.
	/// </summary>
	private static void EnsureCurrentWindowStub()
	{
		var windowType = typeof(Window);
		var currentField = windowType.GetField("_current", BindingFlags.Static | BindingFlags.NonPublic)!;
		if (currentField.GetValue(null) is not null)
		{
			return;
		}

		var window = (Window)RuntimeHelpers.GetUninitializedObject(windowType);
		var implType = typeof(UIElement).Assembly.GetType("Uno.UI.Xaml.Controls.CoreWindowWindow", throwOnError: true)!;
		var impl = RuntimeHelpers.GetUninitializedObject(implType);
		windowType.GetField("_windowImplementation", BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(window, impl);
		currentField.SetValue(null, window);
	}
}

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
		// No fallback and no system lookup inside the Skia provider either.
		_inner = SkiaBackend.CreateFontProvider(enableFallback: false);
		Fonts = files.Select(relative =>
		{
			var bytes = System.IO.File.ReadAllBytes(Path.Combine(repo, relative));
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

	internal IReadOnlyList<CommittedFont> Fonts { get; }

	public IFont? CreateFont(byte[] data, string? familyNameHint, FontWeight weight, FontStretch stretch, FontStyle style, float fontSize)
		=> _inner.CreateFont(data, familyNameHint, weight, stretch, style, fontSize);

	// SkiaFontProvider caches a fallback family's font per (family, style, size)
	// (_matchedFamilyCache) so a codepoint fallback keeps one IFont instance across a run and
	// shaping does not split at every glyph (which would break Arabic joining). Cache the same
	// way here so the committed-font oracle matches Uno's real provider.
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

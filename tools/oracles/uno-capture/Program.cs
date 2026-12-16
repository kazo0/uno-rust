// TOOL-06 reference capture (D-11): Uno's own Skia software backend renders golden scenes.
//
//   dotnet run --project tools/oracles/uno-capture -c Release -- [--scene NAME] [--scale S] [--repo .] [--uno X:/src/uno]
//
// Scenes are discovered by reflection from Scenes/*.cs; adding a golden scene is adding one C# file.
// The default scene is s01-scene (tests/golden/s01-scene.png/.json). Fonts load only from committed
// files (D-08). The host runs Uno.UI.Runtime.Headless with SkiaBackend's software graphics provider.

using System.Globalization;
using System.Reflection;
using Microsoft.UI.Xaml;
using Uno.UI.Composition.Drawing;
using Uno.UI.Composition.Skia;
using Uno.UI.Hosting;

namespace UnoCapture;

public static class Program
{
	internal static string Repo = ".";
	internal static string UnoRoot = @"X:\src\uno";
	internal static float Scale = 1f;
	internal static IGraphicsProvider Graphics = null!;
	internal static CommittedFontProvider Fonts = null!;
	internal static ICaptureScene Scene = null!;
	internal static int ExitCode = 1;

	// D-08: committed fonts only (OpenSans + the SPIKE-05 Noto set), never system fonts.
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
		string? sceneName = null;
		var scaleText = "1";
		for (var i = 0; i < args.Length; i++)
		{
			switch (args[i])
			{
				case "--scene": sceneName = args[++i]; break;
				case "--scale": scaleText = args[++i]; break;
				case "--repo": Repo = Path.GetFullPath(args[++i]); break;
				case "--uno": UnoRoot = args[++i]; break;
				default:
					Console.Error.WriteLine($"uno-capture: unknown argument {args[i]}");
					return 3;
			}
		}

		if (!float.TryParse(scaleText, NumberStyles.Float, CultureInfo.InvariantCulture, out Scale)
			|| !float.IsFinite(Scale) || Scale <= 0)
		{
			Console.Error.WriteLine($"uno-capture: invalid --scale '{scaleText}'");
			return 3;
		}

		var scenes = DiscoverScenes();
		sceneName ??= "s01-scene";
		if (!scenes.TryGetValue(sceneName, out var scene))
		{
			Console.Error.WriteLine(
				$"uno-capture: unknown scene '{sceneName}'. Known: {string.Join(", ", scenes.Keys.OrderBy(k => k, StringComparer.Ordinal))}");
			return 3;
		}
		Scene = scene;

		Graphics = SkiaBackend.CreateGraphicsProvider(GraphicsContextKind.Software);
		Fonts = new CommittedFontProvider(Repo, FontFiles);

		// Logical window size * scale = raw pixels (headless WithSize is raw; bounds are raw / scale).
		var rawWidth = Math.Max(1, (int)Math.Round(Scene.WindowSize.Width * Scale));
		var rawHeight = Math.Max(1, (int)Math.Round(Scene.WindowSize.Height * Scale));
		var host = UnoPlatformHostBuilder.Create()
			.App(() => new CaptureApp())
			.GraphicsBackend(Graphics)
			.FontProvider(Fonts)
			.UseHeadless(h => h.WithSize(rawWidth, rawHeight).WithScale(Scale))
			.Build();
		host.Run();
		return ExitCode;
	}

	private static Dictionary<string, ICaptureScene> DiscoverScenes()
	{
		var scenes = new Dictionary<string, ICaptureScene>(StringComparer.Ordinal);
		foreach (var type in typeof(Program).Assembly.GetTypes())
		{
			if (!type.IsClass || type.IsAbstract || !typeof(ICaptureScene).IsAssignableFrom(type)
				|| type.GetConstructor(Type.EmptyTypes) is null)
			{
				continue;
			}

			var scene = (ICaptureScene)Activator.CreateInstance(type)!;
			scenes[scene.Name] = scene;
		}

		return scenes;
	}
}

public sealed class CaptureApp : Application
{
	protected override async void OnLaunched(LaunchActivatedEventArgs args)
	{
		try
		{
			var ctx = new CaptureContext
			{
				Repo = Program.Repo,
				UnoRoot = Program.UnoRoot,
				Scale = Program.Scale,
				Graphics = Program.Graphics,
				Fonts = Program.Fonts,
				Codec = SkiaBackend.CreateImageDecoder(),
				Geometry = SkiaBackend.CreateGeometryFactory(),
			};
			await Program.Scene.Capture(ctx);
			Program.ExitCode = 0;
		}
		catch (Exception e)
		{
			Console.Error.WriteLine($"uno-capture: {e}");
		}

		Exit();
	}
}

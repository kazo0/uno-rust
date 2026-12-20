using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.Json;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Uno.UI.Composition.Drawing;
using Windows.Foundation;
using Windows.Graphics.Display;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;

namespace UnoCapture.Scenes;

/// <summary>
/// Base for element-tree golden scenes: renders a <see cref="UIElement"/> tree as window content on the
/// headless host and writes <c>tests/golden/&lt;Name&gt;-&lt;round(scale*100)&gt;.png</c> with a provenance
/// sidecar whose candidate is <c>target/golden-candidates/&lt;stem&gt;.png</c>. A later plan adds a golden
/// scene by deriving from this class in a new file under <c>Scenes/</c>.
/// </summary>
public abstract class ElementSceneBase : ICaptureScene
{
	public abstract string Name { get; }

	public abstract Size WindowSize { get; }

	/// <summary>Builds the scene's element tree (every recorded element carries a Name).</summary>
	protected abstract UIElement Build();

	/// <summary>
	/// Completes when the scene's asynchronous content is in (e.g. every image opened); the capture waits
	/// for it, bounded, after the window is activated.
	/// </summary>
	protected virtual Task WhenContentReady(UIElement root) => Task.CompletedTask;

	/// <summary>
	/// Runs after the first layout settles and before the snapshot: a scene can drive visual
	/// states on realized template parts here (the catalog's state sheets).
	/// </summary>
	protected virtual void OnLaidOut(UIElement root) { }

	/// <summary>Allows a scene to settle animations after input and layout.</summary>
	protected virtual Task BeforeSnapshot(UIElement root) => Task.CompletedTask;

	public virtual string GoldenStem(float scale) => $"{Name}-{(int)Math.Round(scale * 100)}";

	public virtual string CandidatePath(float scale) => $"target/golden-candidates/{GoldenStem(scale)}.png";

	/// <summary>Adds scene-specific provenance keys to the sidecar before it is written.</summary>
	protected virtual void ExtendSidecar(Dictionary<string, object> sidecar, CaptureContext ctx) { }

	public async Task Capture(CaptureContext ctx)
	{
		var root = Build();
		PrepareHeadlessWindow(ctx);

		var window = new Window { Content = root };
		window.Activate();

		// Layout, then one dispatcher idle, then one rendered frame before the snapshot.
		root.UpdateLayout();
		await WaitForDispatcherIdle();
		var ready = WhenContentReady(root);
		if (await Task.WhenAny(ready, Task.Delay(TimeSpan.FromSeconds(30))) != ready)
		{
			throw new TimeoutException($"scene '{Name}' content did not become ready");
		}

		await ready;
		root.UpdateLayout();
		await WaitForDispatcherIdle();
		root.UpdateLayout();
		await WaitForRenderedFrame(TimeSpan.FromSeconds(2));
		OnLaidOut(root);
		root.UpdateLayout();
		await WaitForDispatcherIdle();
		await BeforeSnapshot(root);

		var rtb = new RenderTargetBitmap();
		await rtb.RenderAsync(root);
		var pixels = await GetPixelsAsync(rtb);

		var stem = GoldenStem(ctx.Scale);
		var goldenDir = Path.Combine(ctx.Repo, "tests/golden");
		Directory.CreateDirectory(goldenDir);
		var pngPath = Path.Combine(goldenDir, stem + ".png");
		using (var png = File.Create(pngPath))
		{
			ctx.Codec.Encode(png, pixels, rtb.PixelWidth, rtb.PixelHeight,
				BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, BitmapEncoderFormat.Png, 100);
		}

		WriteSidecar(ctx, Path.Combine(goldenDir, stem + ".json"));
		Console.WriteLine($"wrote {pngPath} and {stem}.json");
	}

	private static async Task<byte[]> GetPixelsAsync(RenderTargetBitmap rtb)
	{
		var buffer = await rtb.GetPixelsAsync();
		var bytes = new byte[checked((int)buffer.Length)];
		using (var reader = DataReader.FromBuffer(buffer))
		{
			reader.ReadBytes(bytes);
		}
		return bytes;
	}

	protected static Task WaitForDispatcherIdle()
	{
		var tcs = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
		DispatcherQueue.GetForCurrentThread().TryEnqueue(DispatcherQueuePriority.Low, () => tcs.TrySetResult());
		return tcs.Task;
	}

	protected static async Task WaitForRenderedFrame(TimeSpan timeout)
	{
		var tcs = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
		EventHandler<object> handler = (_, _) => tcs.TrySetResult();
		CompositionTarget.Rendering += handler;
		try
		{
			await Task.WhenAny(tcs.Task, Task.Delay(timeout));
		}
		finally
		{
			CompositionTarget.Rendering -= handler;
		}
	}

	/// <summary>
	/// At the pinned Uno commit the headless window wrapper publishes its geometry before registering
	/// its XamlRoot in <c>XamlRootMap</c>, so the first <c>XamlRoot.Changed</c> resolves DisplayInformation
	/// through the map and throws. Pre-seed the window's DisplayInformation with a headless extension
	/// carrying the configured raw size and scale so that lookup succeeds.
	/// </summary>
	private void PrepareHeadlessWindow(CaptureContext ctx)
	{
		var appWindowType = typeof(Microsoft.UI.Windowing.AppWindow);
		var iterator = (ulong)appWindowType.GetField("_windowIdIterator", BindingFlags.Static | BindingFlags.NonPublic)!.GetValue(null)!;
		var windowId = Activator.CreateInstance(typeof(Microsoft.UI.WindowId), iterator + 1)!;

		var diType = typeof(DisplayInformation);
		var di = diType.GetMethod("CreateForWindowIdForTests", BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic)!
			.Invoke(null, [windowId])!;

		var wrapperType = Type.GetType("Uno.UI.Runtime.Headless.UI.HeadlessWindowWrapper, Uno.UI.Runtime.Headless", throwOnError: true)!;
		var extension = RuntimeHelpers.GetUninitializedObject(wrapperType);
		var rawWidth = Math.Max(1, (int)Math.Round(WindowSize.Width * ctx.Scale));
		var rawHeight = Math.Max(1, (int)Math.Round(WindowSize.Height * ctx.Scale));
		wrapperType.GetField("_rawWidth", BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(extension, rawWidth);
		wrapperType.GetField("_rawHeight", BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(extension, rawHeight);
		wrapperType.GetField("_scale", BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(extension, ctx.Scale);
		diType.GetField("_displayInformationExtension", BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(di, extension);
	}

	private void WriteSidecar(CaptureContext ctx, string path)
	{
		var skia = typeof(SkiaSharp.SKCanvas).Assembly.GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion ?? "unknown";
		var sidecar = new Dictionary<string, object>
		{
			["scene"] = Name,
			["candidate"] = CandidatePath(ctx.Scale),
			["host"] = "uno-headless",
			["backend"] = "skia-software",
			["scale"] = ctx.Scale,
			["dpi"] = 96 * ctx.Scale,
			["theme"] = Application.Current.RequestedTheme.ToString(),
			["fonts"] = ctx.Fonts.Fonts.Select(font => new Dictionary<string, string>
			{
				["file"] = font.File,
				["sha256"] = font.Sha256,
			}).ToArray(),
			["uno_sha"] = Git(ctx.UnoRoot, "rev-parse HEAD"),
			["skiasharp"] = skia.Split('+')[0],
			["os"] = RuntimeInformation.OSDescription,
			["cpu"] = $"{RuntimeInformation.ProcessArchitecture} {Environment.GetEnvironmentVariable("PROCESSOR_IDENTIFIER")}".Trim(),
			["exclude"] = Array.Empty<Dictionary<string, object>>(),
		};
		ExtendSidecar(sidecar, ctx);
		File.WriteAllText(path, JsonSerializer.Serialize(sidecar, new JsonSerializerOptions
		{
			WriteIndented = true,
			Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
		}) + "\n");
	}

	private static string Git(string unoRoot, string args)
	{
		using var p = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("git", $"-C \"{unoRoot}\" {args}") { RedirectStandardOutput = true })!;
		var output = p.StandardOutput.ReadToEnd().Trim();
		p.WaitForExit();
		return p.ExitCode == 0 ? output : throw new InvalidOperationException($"git {args} failed in {unoRoot}");
	}
}

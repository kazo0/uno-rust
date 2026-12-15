// TOOL-06 reference capture (D-11): Uno's own Skia software backend draws spikes/s01-skia-capi/SCENE.md.
//
//   dotnet run --project tools/oracles/uno-capture -c Release -- --repo . [--uno X:/src/uno]
//
// Writes tests/golden/s01-scene.png and tests/golden/s01-scene.json (provenance sidecar). The app runs on
// Uno.UI.Runtime.Headless (1024x1024, scale 1) with SkiaBackend's software graphics provider and a font provider
// without fallback; every cell goes through Uno's public IDrawingFactory / IDrawingSession, cell for cell as
// SCENE.md (and spikes/s01-skia-capi/src/main.rs) lists it. Fonts load only from spikes/s01-skia-capi/assets/.

using System.Numerics;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.Json;
using Microsoft.UI.Xaml;
using Uno.UI.Composition.Drawing;
using Uno.UI.Composition.Skia;
using Uno.UI.Hosting;
using Windows.Foundation;
using Windows.Graphics.Imaging;
using Windows.UI;
using Windows.UI.Text;

namespace UnoCapture;

public static class Program
{
	internal const int Size = 1024;
	internal const float Scale = 1f;
	internal static string Repo = ".";
	internal static string UnoRoot = @"X:\src\uno";
	internal static IGraphicsProvider Graphics = null!;
	internal static IFontProvider Fonts = null!;
	internal static int ExitCode = 1;

	[STAThread]
	public static int Main(string[] args)
	{
		for (var i = 0; i < args.Length; i++)
		{
			switch (args[i])
			{
				case "--repo": Repo = Path.GetFullPath(args[++i]); break;
				case "--uno": UnoRoot = args[++i]; break;
				default: Console.Error.WriteLine($"uno-capture: unknown argument {args[i]}"); return 3;
			}
		}

		Graphics = SkiaBackend.CreateGraphicsProvider(GraphicsContextKind.Software);
		Fonts = SkiaBackend.CreateFontProvider(enableFallback: false);
		var host = UnoPlatformHostBuilder.Create()
			.App(() => new CaptureApp())
			.GraphicsBackend(Graphics)
			.FontProvider(Fonts)
			.UseHeadless(h => h.WithSize(Size, Size).WithScale(Scale))
			.Build();
		host.Run();
		return ExitCode;
	}
}

public sealed class CaptureApp : Application
{
	protected override void OnLaunched(LaunchActivatedEventArgs args)
	{
		try
		{
			Scene.Capture();
			Program.ExitCode = 0;
		}
		catch (Exception e)
		{
			Console.Error.WriteLine($"uno-capture: {e}");
		}
		Exit();
	}
}

/// <summary>A minimal software context: negotiation hands exactly this kind to the provider.</summary>
internal sealed class SoftwareContext : IGraphicsContext
{
	public GraphicsContextKind Kind => GraphicsContextKind.Software;
	public void Dispose() { }
}

/// <summary>A CPU framebuffer (BGRA8888 premultiplied), as the headless swapchain hands to the backend.</summary>
internal sealed class Framebuffer : ISoftwareRenderTarget
{
	private GCHandle _pin;
	public Framebuffer(int w, int h)
	{
		(Width, Height, Bytes) = (w, h, new byte[w * h * 4]);
		_pin = GCHandle.Alloc(Bytes, GCHandleType.Pinned);
	}
	public byte[] Bytes { get; }
	public nint Pixels => _pin.AddrOfPinnedObject();
	public int RowBytes => Width * 4;
	public int Width { get; }
	public int Height { get; }
	public GraphicsColorFormat ColorFormat => GraphicsColorFormat.Bgra8888;
	public void Dispose() { if (_pin.IsAllocated) { _pin.Free(); } }
}

internal static class Scene
{
	const string SceneDir = "spikes/s01-skia-capi";
	const string FontFile = SceneDir + "/assets/OpenSans-Regular.ttf";
	const string Text = "Uno Skia 123";

	static Color C(uint argb) => Color.FromArgb((byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);
	static Rect R(float l, float t, float r, float b) => new(l, t, r - l, b - t);
	static RoundRectangle RR(Rect r, Vector2 tl, Vector2 tr, Vector2 br, Vector2 bl) => new() { Rect = r, TopLeft = tl, TopRight = tr, BottomRight = br, BottomLeft = bl };
	static RoundRectangle RRAll(Rect r, float x, float y) => RR(r, new(x, y), new(x, y), new(x, y), new(x, y));

	static readonly float[] Gray =
	[
		0.2126f, 0.7152f, 0.0722f, 0, 0,
		0.2126f, 0.7152f, 0.0722f, 0, 0,
		0.2126f, 0.7152f, 0.0722f, 0, 0,
		0, 0, 0, 1, 0,
	];

	static readonly Vector2[] Star =
	[
		new(56, 8), new(68, 42), new(104, 42), new(75, 63), new(86, 98),
		new(56, 77), new(26, 98), new(37, 63), new(8, 42), new(44, 42),
	];

	public static void Capture()
	{
		var provider = (IGraphicsProvider<IGraphicsContext>)Program.Graphics;
		using var context = new SoftwareContext();
		var factory = (IDrawingFactory<ISoftwareRenderTarget>)provider.CreateGraphics(context);
		var geometry = SkiaBackend.CreateGeometryFactory();
		var codec = SkiaBackend.CreateImageDecoder();

		var fontPath = Path.Combine(Program.Repo, FontFile);
		var fontBytes = File.ReadAllBytes(fontPath);
		var font = Program.Fonts.CreateFont(fontBytes, null, new FontWeight(400), FontStretch.Normal, FontStyle.Normal, 14)
			?? throw new InvalidOperationException($"{FontFile}: CreateFont returned null");

		// Glyph run G (SCENE.md): Uno's HarfBuzz shaping (IFont.Shape), positions x = 4 + sum(advances) + xOffset, y = -yOffset.
		var run = font.Shape(Text, TextDirection.LeftToRight);
		var glyphs = run.Glyphs;
		var positions = new Vector2[run.Count];
		var pen = 4f;
		for (var i = 0; i < run.Count; i++)
		{
			positions[i] = new Vector2(pen + run.Offsets[i].X, -run.Offsets[i].Y);
			pen += run.Advances[i];
		}
		Console.WriteLine($"glyph run G: {run.Count} glyphs [{string.Join(", ", glyphs)}], width {pen:F2}");

		using var target = new Framebuffer(Program.Size, Program.Size);
		using (var s = factory.BeginPresent(target, ReadOnlySpan<Rect>.Empty))
		{
			Draw(s, factory, geometry, codec, font, glyphs, positions);
		}

		var golden = Path.Combine(Program.Repo, "tests/golden");
		Directory.CreateDirectory(golden);
		using (var png = File.Create(Path.Combine(golden, "s01-scene.png")))
		{
			codec.Encode(png, target.Bytes, target.Width, target.Height, BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, BitmapEncoderFormat.Png, 100);
		}
		WriteSidecar(Path.Combine(golden, "s01-scene.json"), fontBytes);
		Console.WriteLine($"wrote {golden}/s01-scene.png and s01-scene.json");
	}

	static void Draw(IDrawingSession s, IDrawingFactory<ISoftwareRenderTarget> f, IGeometryFactory g, IImageEncoderDecoder codec, IFont font, ushort[] glyphs, Vector2[] positions)
	{
		IGeometry Path(Action<IPathBuilder> build)
		{
			var b = g.CreatePathBuilder();
			b.FillRule = GeometryFillRule.NonZero;
			build(b);
			return b.Build();
		}
		IGeometry Poly(Vector2[] pts, bool close) => Path(b =>
		{
			b.MoveTo(pts[0]);
			foreach (var p in pts.AsSpan(1)) { b.LineTo(p); }
			if (close) { b.Close(); }
		});
		IGeometry Primitive(Action<IPrimitiveGeometryBuilder> build)
		{
			var b = g.CreatePrimitiveGeometryBuilder();
			b.FillRule = GeometryFillRule.NonZero;
			build(b);
			return b.Build();
		}
		IGeometry Circle(float x, float y, float r) => Primitive(b => b.AddEllipse(new(x, y), r, r));
		void Bars()
		{
			s.DrawRect(R(16, 16, 96, 96), C(0xFFFFFFFF));
			for (var k = 0; k < 6; k++) { s.DrawRect(R(16 + 12 * k, 16, 22 + 12 * k, 96), C(0xFF000000)); }
		}

		var t = f.CreateTexture(32, 32, Quadrants());
		var n = f.CreateTexture(24, 24, NineSource());
		var d = f.CreateDropShadowFilter(4, 4, 3, 3, C(0x99000000));
		var star = Poly(Star, true);
		var c12 = Circle(0, 0, 12);
		var gray = f.CreateColorMatrixColorFilter(Gray);
		IRenderRecord? record = null;

		s.Clear(C(0xFFFFFFFF));
		for (var cell = 1; cell <= 46; cell++)
		{
			var (col, row) = ((cell - 1) % 8, (cell - 1) / 8);
			var c = s.Save();
			s.Translate(col * 128 + 8, row * 128 + 8);
			switch (cell)
			{
				case 1:
					var (cs, sn) = (MathF.Cos(MathF.PI / 6), MathF.Sin(MathF.PI / 6));
					s.SetMatrix(new Matrix4x4(cs, sn, 0, 0, -sn, cs, 0, 0, 0, 0, 1, 0, 64, 64, 0, 1));
					s.DrawRect(R(-32, -32, 32, 32), C(0xFF0078D4));
					break;
				case 2:
					s.Concat(new Matrix4x4(1, 0, 0, 0, 0.3f, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1));
					s.DrawRect(R(16, 16, 72, 96), C(0xFFD83B01));
					break;
				case 3:
					s.Translate(24, 40);
					s.DrawRect(R(0, 0, 64, 32), C(0xFF107C10));
					break;
				case 4:
					s.Scale(2, 1.5f);
					s.DrawRect(R(8, 8, 40, 48), C(0xFF5C2D91));
					break;
				case 5:
					var before = s.SaveCount;
					var ret = s.Save();
					var inside = s.SaveCount;
					s.Translate(48, 0);
					var m = s.TotalMatrix;
					s.DrawRect(R(0, 16, 48, 64), C(0xFFE81123));
					s.Restore();
					s.DrawRect(R(16, 64, 64, 96), C(0xFF0078D4));
					Console.WriteLine($"cell 5: SaveCount before {before}, Save() returned {ret}, inside {inside}, after {s.SaveCount}; TotalMatrix M41,M42 = {m.M41},{m.M42}");
					break;
				case 6:
					s.Save();
					s.Scale(4, 4);
					s.Restore();
					s.DrawRect(R(16, 16, 96, 96), C(0xFF008575));
					break;
				case 7:
					var k7 = s.Save();
					s.Save();
					s.Translate(100, 100);
					s.Save();
					s.RestoreToCount(k7);
					s.DrawRect(R(16, 16, 96, 96), C(0xFFCA5010));
					break;
				case 8:
					s.SaveLayer();
					s.DrawRect(R(16, 16, 72, 72), C(0x800078D4));
					s.DrawRect(R(40, 40, 96, 96), C(0x80E81123));
					s.Restore();
					break;
				case 9:
					s.SaveLayer(gray);
					s.DrawRect(R(16, 16, 72, 72), C(0xFFE81123));
					s.DrawRect(R(40, 40, 96, 96), C(0xFF0078D4));
					s.Restore();
					break;
				case 10:
					s.ClipRect(R(0, 0, 112, 112));
					s.SaveLayer();
					s.DrawRect(R(16, 16, 96, 96), C(0xFF0078D4));
					s.SaveLayerMask();
					s.DrawPath(Circle(56, 56, 36), C(0xFF000000));
					s.Restore();
					s.Restore();
					break;
				case 11:
					s.SaveLayer(d);
					s.DrawRoundedRect(RRAll(R(16, 16, 88, 88), 12, 12), C(0xFF0078D4));
					s.Restore();
					break;
				case 12:
					s.ClipRect(R(16, 16, 96, 96), ClipOperation.Intersect);
					s.ClipRect(R(40, 40, 72, 72), ClipOperation.Difference);
					s.DrawRect(R(0, 0, 112, 112), C(0xFF0078D4));
					break;
				case 13:
					s.ClipRoundRect(RR(R(16, 16, 96, 96), new(32, 16), new(24, 24), new(24, 24), new(8, 8)), ClipOperation.Intersect);
					s.DrawRect(R(0, 0, 112, 112), C(0xFF107C10));
					break;
				case 14:
					s.ClipPath(star, ClipOperation.Intersect);
					s.DrawRect(R(0, 0, 112, 112), C(0xFF5C2D91));
					break;
				case 15:
					s.ClipRect(R(16, 16, 96, 96));
					s.Clear(C(0xFFFFB900));
					break;
				case 16:
					s.DrawRect(R(16, 16, 96, 96), C(0xFF0078D4));
					break;
				case 17:
					s.DrawRect(R(16, 16, 96, 96), f.CreateLinearGradientShader(new(16, 16), new(96, 16), [C(0xFF0078D4), C(0xFFFFFFFF)], [0, 1], GradientTileMode.Clamp, Matrix3x2.Identity));
					break;
				case 18:
					s.DrawRoundedRect(RR(R(16, 24, 96, 88), new(24, 24), new(8, 8), new(24, 12), new(0, 0)), C(0xFFD83B01));
					break;
				case 19:
					s.DrawRoundedRectBorder(RRAll(R(16, 16, 96, 96), 16, 16), RRAll(R(24, 24, 88, 88), 8, 8), C(0xFF0078D4));
					break;
				case 20:
					s.DrawPath(Path(b =>
					{
						b.MoveTo(new(16, 96));
						b.LineTo(new(56, 16));
						b.LineTo(new(96, 96));
						b.CubicTo(new(76, 72), new(36, 72), new(16, 96));
						b.Close();
					}), C(0xFF008575));
					break;
				case 21:
					s.DrawPaths([new PathInstance(c12, new(28, 56)), new PathInstance(c12, new(56, 56)), new PathInstance(c12, new(84, 56))], C(0xFFE81123));
					break;
				case 22:
					s.DrawGlyphRun(font, glyphs, positions, 60, C(0xFF000000));
					break;
				case 23:
					s.StrokeGlyphRun(font, glyphs, positions, 60, C(0xFF0078D4), 0.75f);
					break;
				case 24:
					s.DrawRect(R(8, 56, 104, 104), C(0xFF202020));
					foreach (var (r, color, sx, sy, add) in new[]
					{
						(R(16, 16, 48, 48), 0x99000000u, 3f, 3f, false),
						(R(64, 16, 96, 48), 0x99000000u, 0f, 4f, false),
						(R(24, 64, 88, 96), 0x990078D4u, 2f, 5f, true),
					})
					{
						s.DrawShadow(Primitive(b => b.AddRectangle(r)), C(color), sx, sy, add);
					}
					break;
				case 25:
					s.StrokePath(Poly([new(16, 88), new(40, 24), new(64, 88), new(88, 24)], false), C(0xFF5C2D91), 6, StrokeJoin.Round);
					break;
				case 26:
					s.DrawLine(new(16, 16), new(96, 96), C(0xFFE81123), 4);
					s.DrawLine(new(16, 96), new(96, 16), C(0xFF000000), 1);
					break;
				case 27:
					s.DrawImage(t, 16, 16, 1);
					s.DrawImage(t, 56, 56, 0.5f);
					break;
				case 28:
					s.DrawImage(t, 40, 40, f.CreateTintColorFilter(C(0xFF107C10)));
					break;
				case 29:
					s.DrawImageTiled(t, R(8, 8, 104, 104), EdgeExtend.Wrap, EdgeExtend.Mirror, 1);
					break;
				case 30:
					s.DrawImageNineSlice(n, R(8, 8, 16, 16), R(8, 8, 104, 56), false);
					s.DrawImageNineSlice(n, R(8, 8, 16, 16), R(8, 64, 104, 104), true);
					break;
				case 31:
					Bars();
					s.ClipRect(R(32, 32, 80, 80));
					// SCENE.md's SKImageFilter.CreateBlur(3, 3) through Uno's public seam: a BlurEffectNode over the
					// backdrop, cropped to the bars square (every sample of the clipped area lies inside it).
					s.DrawEffectBackdrop(f.CreateEffectFilter(new BlurEffectNode(new SourceInput(), 3, false), R(16, 16, 96, 96))
						?? throw new InvalidOperationException("cell 31: blur effect not realized"), 0.5f);
					break;
				case 32:
					var off = f.RenderOffscreen(48, 48, o =>
					{
						o.DrawRoundedRect(RRAll(R(0, 0, 48, 48), 12, 12), C(0xFF0078D4));
						o.DrawLine(new(8, 8), new(40, 40), C(0xFFFFFFFF), 3);
					});
					s.DrawImage(off, 32, 32, 1);
					break;
				case 33:
					s.DrawImage(f.CreateTexture(codec.CreateImage(32, 32, ImageI())), 40, 40, 1);
					break;
				case 34:
					s.DrawImage(t, 40, 40, 1);
					break;
				case 35:
					s.DrawRect(R(16, 16, 96, 96), f.CreateLinearGradientShader(new(16, 16), new(56, 56), [C(0xFFE81123), C(0xFFFFB900), C(0xFF0078D4)], [0, 0.5f, 1], GradientTileMode.Mirror, new Matrix3x2(1, 0, 0, 1, 8, 0)));
					break;
				case 36:
					s.DrawRect(R(8, 8, 104, 52), f.CreateRadialGradientShader(new(56, 30), new(56, 30), 40, 20, [C(0xFFFFFFFF), C(0xFF0078D4)], [0, 1], GradientTileMode.Clamp, Matrix3x2.Identity));
					s.DrawRect(R(8, 60, 104, 104), f.CreateRadialGradientShader(new(56, 82), new(44, 76), 24, 24, [C(0xFFFFB900), C(0xFFE81123)], [0, 1], GradientTileMode.Clamp, Matrix3x2.Identity));
					break;
				case 37:
					s.SaveLayer(f.CreateTintColorFilter(C(0xFFCA5010)));
					s.DrawPath(star, C(0xFF000000));
					s.Restore();
					break;
				case 38:
					s.DrawImage(t, 40, 40, gray);
					break;
				case 39:
					Bars();
					var fx = f.CreateEffectFilter(new ContrastEffectNode(new BlurEffectNode(new SourceInput(), 2, false), 0.8f, true), R(16, 16, 96, 96));
					Console.WriteLine($"cell 39: CreateEffectFilter(Contrast(Blur)) -> {(fx is null ? "null (Uno paints nothing)" : "filter")}");
					if (fx is not null)
					{
						s.ClipRect(R(24, 24, 88, 88));
						s.DrawEffectBackdrop(fx, 1);
					}
					break;
				case 40:
					s.SaveLayer(f.CreateDropShadowFilter(-3, 5, 2, 4, C(0xCC107C10)));
					s.DrawPath(star, C(0xFFFFB900));
					s.Restore();
					break;
				case 41:
					var recorder = f.CreateRecording();
					recorder.DrawRect(R(0, 0, 40, 40), C(0xFF0078D4));
					recorder.DrawPath(Circle(20, 20, 12), C(0xFFFFB900));
					record = recorder.Finish();
					s.Translate(16, 16);
					record.Replay(s);
					s.Translate(40, 40);
					record.Replay(s);
					break;
				case 42:
					using (var small = new Framebuffer(96, 96))
					{
						using (var p = f.BeginPresent(small, [R(0, 0, 96, 40), R(0, 56, 96, 96)]))
						{
							record!.Replay(p);
							p.DrawLine(new(0, 0), new(96, 96), C(0xFFE81123), 4);
						}
						s.DrawImage(f.CreateTexture(96, 96, small.Bytes), 8, 8, 1);
					}
					break;
				case 43:
					var empty = Path(_ => { });
					s.DrawPath(empty, C(0xFF000000));
					s.StrokePath(empty, C(0xFF000000), 4);
					s.DrawPaths([], C(0xFF000000));
					s.DrawRect(R(40, 40, 72, 72), C(0xFF107C10));
					break;
				case 44:
					s.DrawGlyphRun(font, [], [], 60, C(0xFF000000));
					s.StrokeGlyphRun(font, [], [], 60, C(0xFF000000), 1);
					s.DrawRect(R(40, 40, 72, 72), C(0xFF107C10));
					break;
				case 45:
					s.Save();
					s.ClipRect(R(56, 16, 56, 96));
					s.DrawRect(R(0, 0, 112, 112), C(0xFFE81123));
					s.Restore();
					s.DrawRect(R(40, 40, 72, 72), C(0xFF107C10));
					break;
				case 46:
					// C-API-only probe (current SkSL); Uno's session cannot produce it. Excluded in the sidecar.
					Bars();
					break;
			}
			s.RestoreToCount(c);
		}
		Console.WriteLine("scene: 46 cells drawn");
	}

	static byte[] Bgra(uint c) => [(byte)c, (byte)(c >> 8), (byte)(c >> 16), (byte)(c >> 24)];

	static byte[] Quadrants()
	{
		var px = new List<byte>(32 * 32 * 4);
		for (var y = 0; y < 32; y++)
		{
			for (var x = 0; x < 32; x++)
			{
				px.AddRange(Bgra((x < 16, y < 16) switch
				{
					(true, true) => 0xFFE81123,
					(false, true) => 0xFF107C10,
					(true, false) => 0xFF0078D4,
					_ => 0xFFFFB900,
				}));
			}
		}
		return px.ToArray();
	}

	static byte[] NineSource()
	{
		var px = new List<byte>(24 * 24 * 4);
		for (var y = 0; y < 24; y++)
		{
			for (var x = 0; x < 24; x++)
			{
				px.AddRange(Bgra(x is >= 8 and < 16 && y is >= 8 and < 16 ? 0xFFFFB900 : 0xFF5C2D91));
			}
		}
		return px.ToArray();
	}

	static byte[] ImageI()
	{
		var px = new List<byte>(32 * 32 * 4);
		for (var y = 0; y < 32; y++)
		{
			for (var x = 0; x < 32; x++)
			{
				px.AddRange([0, (byte)(x * 8), (byte)(255 - x * 8), 255]);
			}
		}
		return px.ToArray();
	}

	static void WriteSidecar(string path, byte[] fontBytes)
	{
		var skia = typeof(SkiaSharp.SKCanvas).Assembly.GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion ?? "unknown";
		// Cell 46 is the C-API-only probe (SCENE.md): its whole 128 px cell is excluded from the comparison.
		var (col46, row46) = (45 % 8, 45 / 8);
		var sidecar = new Dictionary<string, object>
		{
			["scene"] = $"{SceneDir}/SCENE.md",
			["candidate"] = $"{SceneDir}/evidence/scene.png",
			["host"] = "uno-headless",
			["backend"] = "skia-software",
			["scale"] = Program.Scale,
			["dpi"] = 96 * Program.Scale,
			["theme"] = Application.Current.RequestedTheme.ToString(),
			["fonts"] = new[] { new Dictionary<string, string> { ["file"] = FontFile, ["sha256"] = Convert.ToHexStringLower(SHA256.HashData(fontBytes)) } },
			["uno_sha"] = Git("rev-parse HEAD"),
			["skiasharp"] = skia.Split('+')[0],
			["os"] = RuntimeInformation.OSDescription,
			["cpu"] = $"{RuntimeInformation.ProcessArchitecture} {Environment.GetEnvironmentVariable("PROCESSOR_IDENTIFIER")}".Trim(),
			["exclude"] = new[]
			{
				new Dictionary<string, object>
				{
					["cell"] = 46,
					["rect"] = new[] { col46 * 128, row46 * 128, col46 * 128 + 128, row46 * 128 + 128 },
					["reason"] = "C-API-only probe (current-SkSL colour-filter effect); Uno's session cannot produce it (SCENE.md cell 46)",
				},
			},
		};
		File.WriteAllText(path, JsonSerializer.Serialize(sidecar, new JsonSerializerOptions { WriteIndented = true, Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping }) + "\n");
	}

	static string Git(string args)
	{
		using var p = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("git", $"-C \"{Program.UnoRoot}\" {args}") { RedirectStandardOutput = true })!;
		var output = p.StandardOutput.ReadToEnd().Trim();
		p.WaitForExit();
		return p.ExitCode == 0 ? output : throw new InvalidOperationException($"git {args} failed in {Program.UnoRoot}");
	}
}

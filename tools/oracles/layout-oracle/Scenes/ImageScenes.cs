using System.Reflection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// Image stretch scene (plan 03-22, LAYT-09): an Image with the <c>ms-appx:///Assets/uno-overalls.png</c>
/// source from the test package (<c>tests/assets/package</c>, copied next to the oracle as its app
/// package) in Stretch None/Fill/Uniform/UniformToFill, measured in a fixed 60x30 slot and with an
/// infinite (auto) constraint, then arranged in a 60x30 slot; plus two Images with an explicit
/// Width or Height. Recorded after every image opened. The numbers come from Uno's
/// Image.MeasureOverride/ArrangeOverride and ImageSizeHelper (natural size = decoded pixel size).
/// </summary>
public sealed class ImageStretchScene : IAsyncLayoutScene
{
	public string Name => "image-stretch";

	public string Source => "uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Image/Image.cs:102-232, ImageSizeHelper.cs:10-206";

	public Size WindowSize => new(400, 120);

	public const string Asset = "ms-appx:///Assets/uno-overalls.png";

	public static readonly (string Name, Stretch Stretch)[] Stretches =
	[
		("none", Stretch.None),
		("fill", Stretch.Fill),
		("uniform", Stretch.Uniform),
		("uniformtofill", Stretch.UniformToFill),
	];

	private readonly List<Task> _opened = new();
	private readonly List<Image> _images = new();

	/// <summary>
	/// This oracle host attaches the tree without raising Loaded, and an Uno Image decodes its source
	/// only once loaded (<c>Image.OnLoaded</c> -> <c>InitializeImageSource</c>), so start each decode
	/// the way OnLoaded does.
	/// </summary>
	public async Task StartAsync(UIElement root)
	{
		// The scale-qualifier walk (PlatformImageHelpers.GetScaledPath) asks DisplayInformation for the
		// main window, which this window-less host has none of: register one through Uno's test seam. It
		// reports 100%; the package's only qualified variant (scale-150) is picked at every scale either
		// way (FindApplicableScale(false) probes larger scales).
		var appWindow = typeof(Microsoft.UI.Windowing.AppWindow);
		var mainId = appWindow.GetProperty("MainWindowId", BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic)!.GetValue(null)!;
		typeof(Windows.Graphics.Display.DisplayInformation)
			.GetMethod("CreateForWindowIdForTests", BindingFlags.Static | BindingFlags.NonPublic)!
			.Invoke(null, new[] { mainId });

		var initialize = typeof(Image).GetMethod("InitializeImageSource", BindingFlags.Instance | BindingFlags.NonPublic)!;
		foreach (var image in _images)
		{
			initialize.Invoke(image, new object[] { image.Source });
		}

		// The decoded data reaches an Image through its next measure (TryProcessPendingSource), which
		// raises ImageOpened: lay out until every image opened.
		var all = Task.WhenAll(_opened);
		for (var i = 0; i < 600 && !all.IsCompleted; i++)
		{
			await Task.Delay(50);
			root.Measure(WindowSize);
			root.Arrange(new Rect(default, WindowSize));
		}

		await all;
	}

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };
		var infinite = new Size(double.PositiveInfinity, double.PositiveInfinity);
		for (var s = 0; s < Stretches.Length; s++)
		{
			for (var mode = 0; mode < 2; mode++)
			{
				var auto = mode == 1;
				var image = Create($"image_{Stretches[s].Name}_{(auto ? "auto" : "fixed")}", Stretches[s].Stretch);
				root.Add(image, auto ? infinite : new Size(60, 30), new Rect((s * 2 + mode) * 50, 0, 60, 30));
			}
		}

		var width30 = Create("image_width30", Stretch.Uniform);
		width30.Width = 30;
		root.Add(width30, infinite, new Rect(0, 60, 60, 30));

		var height20 = Create("image_height20_fill", Stretch.Fill);
		height20.Height = 20;
		root.Add(height20, new Size(60, 30), new Rect(100, 60, 60, 30));

		return root;
	}

	private Image Create(string name, Stretch stretch)
	{
		var image = new Image { Name = name, Stretch = stretch, Source = new BitmapImage(new Uri(Asset)) };
		var opened = new TaskCompletionSource();
		image.ImageOpened += (_, _) => opened.TrySetResult();
		image.ImageFailed += (_, e) => opened.TrySetException(new InvalidOperationException($"{name}: {e.ErrorMessage}"));
		_opened.Add(opened.Task);
		_images.Add(image);
		return image;
	}
}

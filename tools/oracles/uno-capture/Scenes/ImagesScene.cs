using System.Reflection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The <c>images-basic</c> golden scene (D-14, plan 03-22, LAYT-09): PNG (the DPI-qualified
/// <c>uno-overalls.png</c>, Stretch None), JPEG (Uniform), WebP (UniformToFill) and GIF (Fill) Images,
/// a NineGrid Image, a rounded Border whose ImageBrush background is Uniform with AlignmentX Left, and a
/// Rectangle filled with an UniformToFill ImageBrush. The sources come from the test package
/// (<c>tests/assets/package</c>, copied next to the executable as its app package).
/// </summary>
public sealed class ImagesScene : ElementSceneBase
{
	public override string Name => "images-basic";

	public override Size WindowSize => new(260, 180);

	private readonly List<Task> _opened = new();

	private static T Place<T>(T element, string name, double left, double top) where T : FrameworkElement
	{
		element.Name = name;
		Canvas.SetLeft(element, left);
		Canvas.SetTop(element, top);
		return element;
	}

	private Image ImageOf(string uri, Stretch stretch, double width = double.NaN, double height = double.NaN)
	{
		var image = new Image { Stretch = stretch, Width = width, Height = height };
		var opened = new TaskCompletionSource();
		image.ImageOpened += (_, _) => opened.TrySetResult();
		image.ImageFailed += (_, e) => opened.TrySetException(new InvalidOperationException($"{uri}: {e.ErrorMessage}"));
		_opened.Add(opened.Task);
		image.Source = new BitmapImage(new Uri(uri));
		return image;
	}

	private ImageBrush BrushOf(string uri, Stretch stretch, AlignmentX alignmentX)
	{
		var source = new BitmapImage(new Uri(uri));
		var brush = new ImageBrush { ImageSource = source, Stretch = stretch, AlignmentX = alignmentX };
		var opened = new TaskCompletionSource();
		brush.ImageOpened += (_, _) => opened.TrySetResult();
		brush.ImageFailed += (_, e) => opened.TrySetException(new InvalidOperationException($"{uri}: {e.ErrorMessage}"));
		_opened.Add(opened.Task);
		return brush;
	}

	protected override UIElement Build()
	{
		// The scale-qualifier walk (PlatformImageHelpers.GetScaledPath) asks DisplayInformation for the main
		// window id, which this capture's window is not registered under: register it through Uno's test
		// seam. It reports 100%; the package's only qualified variant (scale-150) is picked at every scale
		// either way (FindApplicableScale(false) probes larger scales).
		var mainId = typeof(Microsoft.UI.Windowing.AppWindow)
			.GetProperty("MainWindowId", BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic)!.GetValue(null)!;
		typeof(Windows.Graphics.Display.DisplayInformation)
			.GetMethod("CreateForWindowIdForTests", BindingFlags.Static | BindingFlags.NonPublic)!
			.Invoke(null, new[] { mainId });

		var canvas = new Canvas { Name = "root", Background = new SolidColorBrush(Color.FromArgb(0xFF, 0xF5, 0xF5, 0xF5)) };

		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/uno-overalls.png", Stretch.None), "png", 8, 8));
		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/Formats/uno-overalls.jpg", Stretch.Uniform, 60, 40), "jpeg", 64, 8));
		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/Formats/uno-overalls.webp", Stretch.UniformToFill, 60, 40), "webp", 130, 8));
		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/Formats/uno-overalls.gif", Stretch.Fill, 60, 40), "gif", 196, 8));

		var nineGrid = ImageOf("ms-appx:///Assets/test_image_100_150.png", Stretch.Fill, 80, 50);
		nineGrid.NineGrid = new Thickness(10);
		canvas.Children.Add(Place(nineGrid, "ninegrid", 8, 60));

		canvas.Children.Add(Place(new Border
		{
			Width = 120,
			Height = 50,
			CornerRadius = new CornerRadius(6),
			Background = BrushOf("ms-appx:///Assets/colored-ellipse.jpg", Stretch.Uniform, AlignmentX.Left),
		}, "brush_border", 100, 60));

		canvas.Children.Add(Place(new Rectangle
		{
			Width = 90,
			Height = 50,
			Fill = BrushOf("ms-appx:///Assets/colored-ellipse.jpg", Stretch.UniformToFill, AlignmentX.Center),
		}, "brush_rect", 8, 120));

		canvas.Children.Add(Place(ImageOf("ms-appx:///Assets/test_image_100_150.png", Stretch.Uniform, 60, 50), "uniform_tall", 110, 120));

		return canvas;
	}

	protected override Task WhenContentReady(UIElement root) => Task.WhenAll(_opened);
}

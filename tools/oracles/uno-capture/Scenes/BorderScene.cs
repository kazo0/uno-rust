using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The <c>border-basic</c> golden scene (D-14): a Border with a solid background, a solid border
/// brush, a non-uniform corner radius and padding around a smaller translucent Border.
/// </summary>
public sealed class BorderScene : ElementSceneBase
{
	public override string Name => "border-basic";

	public override Size WindowSize => new(200, 120);

	protected override UIElement Build()
	{
		var root = new Border
		{
			Name = "root",
			Background = new SolidColorBrush(Color.FromArgb(0xFF, 0x2E, 0x7D, 0x32)),
			BorderBrush = new SolidColorBrush(Color.FromArgb(0xFF, 0x15, 0x65, 0xC0)),
			BorderThickness = new Thickness(3.5),
			CornerRadius = new CornerRadius(8, 4, 12, 0),
			Padding = new Thickness(4),
		};
		var child = new Border
		{
			Name = "child",
			Background = new SolidColorBrush(Color.FromArgb(0x80, 0xFF, 0x00, 0x00)),
			Margin = new Thickness(6),
		};
		root.Child = child;
		return root;
	}
}

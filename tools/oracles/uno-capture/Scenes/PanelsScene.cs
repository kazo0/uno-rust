using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The <c>panels-basic</c> golden scene (D-14, plan 03-15): a 2x2 Grid (Auto/1* rows and
/// columns) holding a StackPanel of three solid-colored Borders, a Canvas with two positioned
/// solid-colored Borders, and a rounded-corner Border spanning the bottom row. Solid colors
/// only (brush goldens are plan 03-20).
/// </summary>
public sealed class PanelsScene : ElementSceneBase
{
	public override string Name => "panels-basic";

	public override Size WindowSize => new(240, 160);

	protected override UIElement Build()
	{
		var root = new Grid { Name = "root" };
		root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
		root.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
		root.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
		root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

		var stack = new StackPanel { Name = "stack", Spacing = 4 };
		stack.Children.Add(new Border
		{
			Name = "red",
			Width = 40,
			Height = 12,
			Background = new SolidColorBrush(Color.FromArgb(0xFF, 0xE5, 0x39, 0x35)),
		});
		stack.Children.Add(new Border
		{
			Name = "green",
			Width = 40,
			Height = 12,
			Background = new SolidColorBrush(Color.FromArgb(0xFF, 0x43, 0xA0, 0x47)),
		});
		stack.Children.Add(new Border
		{
			Name = "blue",
			Width = 40,
			Height = 12,
			Background = new SolidColorBrush(Color.FromArgb(0xFF, 0x1E, 0x88, 0xE5)),
		});
		Grid.SetRow(stack, 0);
		Grid.SetColumn(stack, 0);
		root.Children.Add(stack);

		var canvas = new Canvas { Name = "canvas" };
		var canvasA = new Border
		{
			Name = "canvas_a",
			Width = 30,
			Height = 18,
			Background = new SolidColorBrush(Color.FromArgb(0xFF, 0xFB, 0x8C, 0x00)),
		};
		Canvas.SetLeft(canvasA, 4);
		Canvas.SetTop(canvasA, 6);
		canvas.Children.Add(canvasA);
		var canvasB = new Border
		{
			Name = "canvas_b",
			Width = 24,
			Height = 22,
			Background = new SolidColorBrush(Color.FromArgb(0xFF, 0x8E, 0x24, 0xAA)),
		};
		Canvas.SetLeft(canvasB, 40);
		Canvas.SetTop(canvasB, 14);
		canvas.Children.Add(canvasB);
		Grid.SetRow(canvas, 0);
		Grid.SetColumn(canvas, 1);
		root.Children.Add(canvas);

		var card = new Border
		{
			Name = "card",
			CornerRadius = new CornerRadius(6),
			Background = new SolidColorBrush(Color.FromArgb(0xFF, 0x37, 0x47, 0x4F)),
		};
		Grid.SetRow(card, 1);
		Grid.SetColumn(card, 0);
		Grid.SetColumnSpan(card, 2);
		root.Children.Add(card);

		return root;
	}
}

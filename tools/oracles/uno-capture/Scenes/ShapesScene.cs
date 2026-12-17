using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
using Windows.UI;

namespace UnoCapture.Scenes;

/// <summary>
/// The <c>shapes-basic</c> golden scene (D-14, plan 03-21, LAYT-07): a filled and stroked Rectangle
/// with RadiusX/RadiusY, a stroked Ellipse, a dashed Line with round dash caps, a Polyline with miter
/// joins, a self-intersecting Polygon filled EvenOdd and the same star filled Nonzero, a Path with
/// arcs and Beziers from markup, a GeometryGroup Path (EvenOdd), and a Path stretched Uniform into a
/// fixed box.
/// </summary>
public sealed class ShapesScene : ElementSceneBase
{
	public override string Name => "shapes-basic";

	public override Size WindowSize => new(260, 180);

	private static Color Argb(uint argb) => Color.FromArgb(
		(byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);

	private static SolidColorBrush Solid(uint argb) => new(Argb(argb));

	private static T Place<T>(T element, string name, double left, double top) where T : FrameworkElement
	{
		element.Name = name;
		Canvas.SetLeft(element, left);
		Canvas.SetTop(element, top);
		return element;
	}

	private static readonly Point[] Star =
	[
		new(20, 0), new(32, 38), new(0, 14), new(40, 14), new(8, 38),
	];

	private static Polygon StarPolygon(FillRule rule)
	{
		var polygon = new Polygon { Fill = Solid(0xFF8E24AA), FillRule = rule };
		foreach (var point in Star)
		{
			polygon.Points.Add(point);
		}

		return polygon;
	}

	protected override UIElement Build()
	{
		var canvas = new Canvas { Name = "root" };

		canvas.Children.Add(Place(new Rectangle
		{
			Width = 60,
			Height = 40,
			RadiusX = 8,
			RadiusY = 8,
			Fill = Solid(0xFF66BB6A),
			Stroke = Solid(0xFF1B5E20),
			StrokeThickness = 3,
		}, "rect", 8, 8));

		canvas.Children.Add(Place(new Ellipse
		{
			Width = 60,
			Height = 40,
			Fill = Solid(0xFF42A5F5),
			Stroke = Solid(0xFF0D47A1),
			StrokeThickness = 2,
		}, "ellipse", 76, 8));

		canvas.Children.Add(Place(new Line
		{
			X1 = 4,
			Y1 = 6,
			X2 = 104,
			Y2 = 6,
			Stroke = Solid(0xFF212121),
			StrokeThickness = 4,
			StrokeDashArray = new DoubleCollection { 2, 1.5 },
			StrokeDashCap = PenLineCap.Round,
		}, "dashed_line", 144, 8));

		var polyline = new Polyline
		{
			Stroke = Solid(0xFFE53935),
			StrokeThickness = 4,
			StrokeLineJoin = PenLineJoin.Miter,
		};
		foreach (var point in new Point[] { new(2, 34), new(18, 4), new(34, 34), new(50, 4), new(66, 34) })
		{
			polyline.Points.Add(point);
		}
		canvas.Children.Add(Place(polyline, "polyline", 144, 22));

		canvas.Children.Add(Place(StarPolygon(FillRule.EvenOdd), "polygon_evenodd", 8, 60));
		canvas.Children.Add(Place(StarPolygon(FillRule.Nonzero), "polygon_nonzero", 56, 60));

		canvas.Children.Add(Place(new Microsoft.UI.Xaml.Shapes.Path
		{
			Data = (Geometry)"M0,20 A20,20 0 0 1 40,20 C40,44 64,44 64,20 Q52,0 40,8 L40,36 Z",
			Fill = Solid(0xFFFFA726),
			Stroke = Solid(0xFFE65100),
			StrokeThickness = 2,
		}, "path_markup", 104, 62));

		var group = new GeometryGroup { FillRule = FillRule.EvenOdd };
		group.Children.Add(new EllipseGeometry { Center = new Point(20, 20), RadiusX = 18, RadiusY = 18 });
		group.Children.Add(new EllipseGeometry { Center = new Point(40, 20), RadiusX = 18, RadiusY = 18 });
		group.Children.Add(new RectangleGeometry { Rect = new Rect(14, 30, 32, 10) });
		canvas.Children.Add(Place(new Microsoft.UI.Xaml.Shapes.Path
		{
			Data = group,
			Fill = Solid(0xFF26A69A),
		}, "geometry_group", 184, 64));

		canvas.Children.Add(Place(new Microsoft.UI.Xaml.Shapes.Path
		{
			Width = 80,
			Height = 50,
			Stretch = Stretch.Uniform,
			Data = (Geometry)"M0,0 L10,0 A5,5 0 0 1 10,10 L0,10 Z",
			Fill = Solid(0xFF5C6BC0),
			Stroke = Solid(0xFF1A237E),
			StrokeThickness = 2,
		}, "path_uniform", 8, 116));

		var ellipseFill = new Ellipse
		{
			Width = 90,
			Height = 50,
			Stretch = Stretch.Uniform,
			Fill = Solid(0xFFFFEE58),
			Stroke = Solid(0xFF827717),
			StrokeThickness = 3,
		};
		canvas.Children.Add(Place(ellipseFill, "ellipse_uniform", 100, 116));

		return new Border
		{
			Name = "root_border",
			Background = Solid(0xFFFFFFFF),
			Child = canvas,
		};
	}
}

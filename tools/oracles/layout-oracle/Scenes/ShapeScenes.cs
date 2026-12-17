using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// Shape stretch scene (plan 03-21, LAYT-07): Rectangle, Ellipse, Line, Polyline, Polygon and Path,
/// each with Stretch None/Fill/Uniform/UniformToFill and StrokeThickness 3.5, measured in a fixed
/// 40x30 slot and with an infinite (auto) constraint, then arranged in a 40x30 slot. The numbers come
/// from Uno's Skia shape layout (Shape.layout.cs MeasureRelativeShape/MeasureAbsoluteShape and
/// Shape.layout.crossruntime.cs ArrangeRelativeShape/ArrangeAbsoluteShape/GetStretchMetrics).
/// </summary>
public sealed class ShapesStretchScene : ILayoutScene
{
	public string Name => "shapes-stretch";

	public string Source => "uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Shape.layout.cs:24-205, Shape.layout.crossruntime.cs:22-165";

	public Size WindowSize => new(400, 240);

	public static readonly string[] Kinds = ["rect", "ellipse", "line", "polyline", "polygon", "path"];

	public static readonly (string Name, Stretch Stretch)[] Stretches =
	[
		("none", Stretch.None),
		("fill", Stretch.Fill),
		("uniform", Stretch.Uniform),
		("uniformtofill", Stretch.UniformToFill),
	];

	public UIElement Build()
	{
		var root = new SlotPanel { Name = "root" };
		for (var row = 0; row < Kinds.Length; row++)
		{
			for (var s = 0; s < Stretches.Length; s++)
			{
				for (var mode = 0; mode < 2; mode++)
				{
					var auto = mode == 1;
					var shape = Create(Kinds[row]);
					shape.Name = $"{Kinds[row]}_{Stretches[s].Name}_{(auto ? "auto" : "fixed")}";
					shape.Stretch = Stretches[s].Stretch;
					shape.Fill = new SolidColorBrush(Colors.Gray);
					shape.Stroke = new SolidColorBrush(Colors.Black);
					shape.StrokeThickness = 3.5;
					var available = auto ? new Size(double.PositiveInfinity, double.PositiveInfinity) : new Size(40, 30);
					var slot = new Rect((s * 2 + mode) * 50, row * 40, 40, 30);
					root.Add(shape, available, slot);
				}
			}
		}

		return root;
	}

	/// <summary>The Path data, converted by Uno's string-to-Geometry conversion (Parsers.ParseGeometry).</summary>
	public const string PathMarkupText = "M2,2 L30,2 A8,8 0 0 1 30,18 Q16,26 2,18 Z";

	private static Geometry PathMarkup => PathMarkupText;

	private static Shape Create(string kind) => kind switch
	{
		"rect" => new Rectangle { RadiusX = 4, RadiusY = 4 },
		"ellipse" => new Ellipse(),
		"line" => new Line { X1 = 2, Y1 = 3, X2 = 30, Y2 = 20 },
		"polyline" => new Polyline { Points = { new Point(2, 2), new Point(15, 25), new Point(30, 5) } },
		"polygon" => new Polygon { Points = { new Point(2, 2), new Point(30, 4), new Point(16, 24) } },
		_ => new Microsoft.UI.Xaml.Shapes.Path { Data = PathMarkup },
	};
}

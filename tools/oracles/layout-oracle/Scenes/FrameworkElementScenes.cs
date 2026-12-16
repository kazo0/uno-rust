using Microsoft.UI.Xaml;
using Windows.Foundation;

namespace LayoutOracle.Scenes;

/// <summary>
/// FrameworkElement layout scenes (plan 03-04, LAYT-01). A custom FrameworkElement whose
/// MeasureOverride returns a fixed fractional size and whose ArrangeOverride returns the final
/// size, centred in a 200x100 window so layout rounding is visible at each scale (D-03).
/// </summary>
public sealed class FeFixedMeasureScene : ILayoutScene
{
	public string Name => "fe-fixed-measure";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:1474-1830";

	public Size WindowSize => new(200, 100);

	public UIElement Build() => new FixedElement
	{
		Name = "fixed",
		MeasuredSize = new Size(33.3, 17.7),
		HorizontalAlignment = HorizontalAlignment.Center,
		VerticalAlignment = VerticalAlignment.Center,
	};
}

/// <summary>A FrameworkElement that reports a fixed measured size and arranges at the final size.</summary>
public sealed class FixedElement : FrameworkElement
{
	public Size MeasuredSize { get; init; }

	protected override Size MeasureOverride(Size availableSize) => MeasuredSize;

	protected override Size ArrangeOverride(Size finalSize) => finalSize;
}

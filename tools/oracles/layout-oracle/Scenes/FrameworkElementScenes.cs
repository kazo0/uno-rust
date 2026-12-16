using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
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

/// <summary>
/// FrameworkElement constraint cases (plan 03-04, LAYT-01): margin, alignment, explicit
/// Width/Height, Min/Max (Min wins), Stretch with an explicit size, and an unclipped desired
/// size. Each child is measured with its own available size and arranged in its own slot by a
/// minimal Panel subclass, so no Grid/Border/StackPanel is involved.
/// </summary>
public sealed class FeMarginAlignmentMinmaxScene : ILayoutScene
{
	public string Name => "fe-margin-alignment-minmax";

	public string Source => "winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:1130-1830";

	public Size WindowSize => new(200, 100);

	public UIElement Build()
	{
		var panel = new SlotPanel { Name = "root" };

		panel.Add(
			new FixedElement
			{
				Name = "margin",
				Width = 40,
				Height = 20,
				Margin = new Thickness(10, 5, 0, 0),
				HorizontalAlignment = HorizontalAlignment.Center,
				VerticalAlignment = VerticalAlignment.Center,
			},
			new Size(200, 100),
			new Rect(0, 0, 200, 100));

		// MinWidth 50, MaxWidth 30: Min wins; available exactly one below, at and one above Min.
		foreach (var available in new[] { 49.0, 50.0, 51.0 })
		{
			panel.Add(
				new FixedElement
				{
					Name = $"min_wins_{available:0}",
					MinWidth = 50,
					MaxWidth = 30,
					Height = 20,
				},
				new Size(available, 20),
				new Rect(0, 0, 50, 20));
		}

		// Width 60 with MaxWidth 40: Max clamps the explicit width.
		panel.Add(
			new FixedElement
			{
				Name = "max_clamps",
				Width = 60,
				MaxWidth = 40,
				Height = 20,
			},
			new Size(200, 100),
			new Rect(0, 0, 200, 100));

		// Default Stretch with an explicit size: WinUI centers the ink inside the slot.
		panel.Add(
			new FixedElement
			{
				Name = "stretch_explicit",
				Width = 60,
				Height = 20,
			},
			new Size(200, 100),
			new Rect(0, 0, 200, 100));

		// Desired size larger than available: unclipped desired kept, render clipped.
		panel.Add(
			new FixedElement
			{
				Name = "unclipped",
				MeasuredSize = new Size(300, 150),
			},
			new Size(100, 50),
			new Rect(0, 0, 100, 50));

		return panel;
	}
}

/// <summary>A minimal Panel that measures each child with a given available size and arranges it in a given slot.</summary>
public sealed class SlotPanel : Panel
{
	private readonly List<(UIElement Child, Size Available, Rect Slot)> _entries = new();

	public void Add(UIElement child, Size available, Rect slot)
	{
		_entries.Add((child, available, slot));
		Children.Add(child);
	}

	protected override Size MeasureOverride(Size availableSize)
	{
		foreach (var (child, available, _) in _entries)
		{
			child.Measure(available);
		}

		return new Size(0, 0);
	}

	protected override Size ArrangeOverride(Size finalSize)
	{
		foreach (var (child, _, slot) in _entries)
		{
			child.Arrange(slot);
		}

		return finalSize;
	}
}

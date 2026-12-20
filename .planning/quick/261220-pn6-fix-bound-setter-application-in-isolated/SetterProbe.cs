using System.Reflection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Media;

namespace UnoCapture.Scenes;

internal static class SetterProbe
{
	private const BindingFlags Instance = BindingFlags.NonPublic | BindingFlags.Instance;
	private static readonly DependencyProperty ValueProperty = (DependencyProperty)typeof(Setter)
		.GetProperty("InternalValueProperty", BindingFlags.Static | BindingFlags.NonPublic)!.GetValue(null)!;

	private static void Check(bool ok, string message)
	{
		if (!ok) throw new InvalidOperationException(message);
	}

	private static IEnumerable<FrameworkElement> Elements(DependencyObject root)
	{
		if (root is FrameworkElement element) yield return element;
		for (var i = 0; i < VisualTreeHelper.GetChildrenCount(root); i++)
		{
			foreach (var child in Elements(VisualTreeHelper.GetChild(root, i))) yield return child;
		}
	}

	private static string Precedence(FrameworkElement target) =>
		typeof(DependencyObject).GetMethod("GetCurrentHighestValuePrecedence", Instance, [typeof(DependencyProperty)])!
			.Invoke(target, [FrameworkElement.WidthProperty])!.ToString()!;

	private static BindingExpression? BindingOf(Setter setter) =>
		(BindingExpression?)typeof(DependencyObject).GetMethod("GetBindingExpressionInternal", Instance)!
			.Invoke(setter, [ValueProperty]);

	private static FrameworkElement TargetOf(Setter setter)
	{
		var subject = setter.Target!.Target!;
		return (FrameworkElement)subject.GetType().GetProperty("ActualElementInstance", Instance)!.GetValue(subject)!;
	}

	// Runs after encoding. Only the initial observations describe the captured frame.
	public static void Verify(FrameworkElement page)
	{
		bool patched = Environment.GetEnvironmentVariable("SETTER_VARIANT") switch
		{
			"original" => false,
			"patched" => true,
			_ => throw new InvalidOperationException("Missing renderer variant")
		};
		var nav = (NavigationView)page.FindName("NavLeftCompact");
		var top = (NavigationView)page.FindName("NavTop");
		static VisualStateGroup Group(NavigationView control) => Elements(control)
			.SelectMany(VisualStateManager.GetVisualStateGroups).Single(g => g.Name == "PaneStateListSizeGroup");
		var group = Group(nav);
		Check(group.CurrentState?.Name == "ListSizeCompact" && Group(top).CurrentState?.Name == "ListSizeFull",
			"Unexpected initial navigation states");
		var setters = group.CurrentState!.Setters.OfType<Setter>().ToArray();
		var widths = setters.Where(s => s.Target?.Path?.Path == "Width").ToDictionary(TargetOf);
		var grid = widths.Keys.Single(e => e.Name == "PaneContentGrid");
		var shadow = widths.Keys.Single(e => e.Name == "ShadowCaster");
		var alignment = setters.Single(s => s.Target?.Path?.Path == "HorizontalAlignment" && TargetOf(s) == grid);
		Check(widths.Count == 2 && BindingOf(alignment) is null && alignment.Value?.ToString() == nameof(HorizontalAlignment.Left),
			"Expected two width bindings and a literal alignment");
		var width = FrameworkElement.WidthProperty;
		var localBinding = shadow.GetBindingExpression(width);
		Check(localBinding?.ParentBinding.Path.Path == "TemplateSettings.OpenPaneLength", "Missing base binding");
		var localWidth = shadow.ReadLocalValue(width);
		Check(localWidth.Equals(nav.OpenPaneLength), "Unexpected base width");

		void Observe(bool compact)
		{
			Check(group.CurrentState?.Name == (compact ? "ListSizeCompact" : "ListSizeFull"), "Wrong state");
			Check(grid.ReadLocalValue(width) == DependencyProperty.UnsetValue && grid.GetBindingExpression(width) is null,
				"Pane acquired a local width");
			Check(Equals(shadow.ReadLocalValue(width), localWidth) && shadow.GetBindingExpression(width) == localBinding,
				"Shadow lost its local value or binding");
			Check(grid.HorizontalAlignment == (compact ? HorizontalAlignment.Left : HorizontalAlignment.Stretch),
				"Literal alignment did not apply or clear");
			foreach (var (target, setter) in widths)
			{
				var expression = BindingOf(setter);
				var bound = setter.GetValue(ValueProperty);
				var precedence = Precedence(target);
				Console.WriteLine($"{group.CurrentState!.Name} {target.Name} source={nav.CompactPaneLength} " +
					$"internal={bound} effective={target.Width} actual={target.ActualWidth} precedence={precedence}");
				Check(expression?.DataItem == nav && expression.ParentBinding.Path.Path == nameof(nav.CompactPaneLength)
					&& expression.ParentBinding.RelativeSource.Mode == RelativeSourceMode.TemplatedParent
					&& setter.Value is null && Equals(bound, nav.CompactPaneLength), "Incorrect binding source or result");
				Check(precedence == (compact ? "Animations" : target == grid ? "DefaultValue" : "Local"),
					"Wrong width precedence");
				if (!compact) Check(target.ActualWidth.Equals(localWidth), "Full size did not return");
				if (compact && patched)
				{
					Check(target.Width == nav.CompactPaneLength && target.ActualWidth == target.Width, "Width not applied");
				}
				else
				{
					Check(compact || target == grid ? double.IsNaN(target.Width) : target.Width.Equals(localWidth),
						"Expected original Auto or restored base width");
				}
			}
		}

		void Enter(bool compact)
		{
			Check(VisualStateManager.GoToState(nav, compact ? "ListSizeCompact" : "ListSizeFull", false),
				"State change failed");
			page.UpdateLayout();
			Observe(compact);
		}

		Observe(true);
		var initial = nav.CompactPaneLength;
		// Distinguish setter application from a live subscription to the source.
		nav.CompactPaneLength = initial + 13;
		page.UpdateLayout();
		Console.WriteLine($"While active source={nav.CompactPaneLength} internal={widths[grid].GetValue(ValueProperty)} " +
			$"effective={grid.Width} actual={grid.ActualWidth}");
		Enter(false);
		foreach (var length in new[] { initial + 13, initial + 29, initial })
		{
			nav.CompactPaneLength = length;
			Check(nav.CompactPaneLength == length, "Unexpected source coercion");
			Enter(true);
			Enter(false);
		}
		CheckProvider(nav);
		Console.WriteLine("Setter controls passed");
	}

	private static void CheckProvider(NavigationView owner)
	{
		var element = new Border { Width = owner.OpenPaneLength };
		var calls = 0;
		var provider = new Setter(FrameworkElement.WidthProperty, () => { calls++; return owner.CompactPaneLength; })
		{
			Target = new TargetPropertyPath(element, new PropertyPath(nameof(element.Width)))
		};
		typeof(Setter).GetMethod("ApplyValue", Instance)!.Invoke(provider, [owner]);
		Check(calls == 1 && element.Width == owner.CompactPaneLength && BindingOf(provider) is null,
			"Unbound provider failed");
		typeof(Setter).GetMethod("ClearValue", Instance, Type.EmptyTypes)!.Invoke(provider, null);
		Check(element.Width == owner.OpenPaneLength, "Provider did not restore local width");
	}
}

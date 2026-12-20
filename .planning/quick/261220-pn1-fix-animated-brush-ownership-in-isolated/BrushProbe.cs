using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Microsoft.UI.Xaml.Shapes;
using Windows.UI;

namespace UnoCapture.Scenes;

// Added only to the disposable capture copy. Run after PNG and diagnostic metadata encoding.
public sealed partial class CatalogScene
{
	private static void Require(bool condition, string message)
	{
		if (!condition) throw new InvalidOperationException(message);
	}

	private static T Part<T>(DependencyObject owner, string name) where T : FrameworkElement =>
		Tree(owner).OfType<T>().Single(e => e.Name == name);

	private static SolidColorBrush Indicator(ProgressBar bar, string name = "DeterminateProgressBarIndicator") =>
		(SolidColorBrush)Part<Rectangle>(bar, name).Fill;

	private static VisualState StateOf(ProgressBar bar) =>
		VisualStateManager.GetVisualStateGroups(Part<Grid>(bar, "LayoutRoot"))
			.Single(g => g.Name == "CommonStates").CurrentState;

	internal void VerifyBrushes(bool patched)
	{
		var resources = Application.Current.Resources;
		var error = (Color)resources["ProgressBarErrorForegroundColor"];
		var paused = (Color)resources["ProgressBarPausedForegroundColor"];
		var bars = Tree(_page!).OfType<ProgressBar>().ToArray();
		Require(bars.Select(b => StateOf(b).Name).SequenceEqual(["Determinate", "Indeterminate", "Error", "Paused"]), "bar states");
		var normal = Indicator(bars[0]);
		var failed = Indicator(bars[2]);
		var held = Indicator(bars[3]);
		var animation = StateOf(bars[2]).Storyboard.Children.OfType<ColorAnimation>().Single();
		var path = Storyboard.GetTargetProperty(animation);
		Require(path.Contains("Shape.Fill)") && path.Contains("SolidColorBrush.Color)"), path);
		Console.WriteLine($"{path} normal={normal.Color} error={failed.Color} paused={held.Color} shared={ReferenceEquals(failed, held)}");
		Require(ReferenceEquals(normal, bars[0].Foreground), "normal fill");
		foreach (var name in new[] { "IndeterminateProgressBarIndicator", "IndeterminateProgressBarIndicator2" })
		{
			Require(ReferenceEquals(Indicator(bars[1], name), bars[1].Foreground), name);
		}
		Require(held.Color == paused, "Paused endpoint");
		Require(ReferenceEquals(failed, bars[2].Foreground) == !patched &&
			ReferenceEquals(held, bars[3].Foreground) == !patched, "target ownership");
		if (Program.Theme == "highcontrast")
		{
			Require(!ReferenceEquals(failed, held) && failed.Color == error &&
				normal.Color == (Color)resources["ProgressBarForeground"], "HC endpoints");
		}
		else
		{
			var accent = (SolidColorBrush)resources["AccentFillColorDefaultBrush"];
			var original = (Color)resources[Program.Theme == "light" ? "SystemAccentColorDark1" : "SystemAccentColorLight2"];
			Require(ReferenceEquals(normal, accent) && bars.All(b => ReferenceEquals(b.Foreground, accent)), "bar aliases");
			Require(Tree(_page!).OfType<ProgressRing>().Count(r => ReferenceEquals(r.Foreground, accent)) == 2, "ring aliases");
			Require(ReferenceEquals(failed, held) == !patched && failed.Color == (patched ? error : paused) &&
				accent.Color == (patched ? original : paused), "shared write vs isolated endpoints");
			foreach (var name in new[] { "SliderDefault", "SliderTicks", "SliderDisabled" })
			{
				var slider = Named<Slider>(_page!, name);
				var suffix = !slider.IsEnabled ? "Disabled" :
					name == "SliderDefault" && Program.State == "pointerover" ? "PointerOver" : "";
				var track = Part<Rectangle>(slider, "HorizontalDecreaseRect");
				var thumb = Part<Ellipse>(Part<FrameworkElement>(slider, "HorizontalThumb"), "SliderInnerThumb");
				Require(ReferenceEquals(slider.Foreground, accent) &&
					ReferenceEquals(track.Fill, resources["SliderTrackValueFill" + suffix]) &&
					ReferenceEquals(thumb.Fill, resources["SliderThumbBackground" + suffix]), name + suffix);
			}
		}

		// Independent targets use the exact qualified path emitted by the Fluent template.
		foreach (var reverse in new[] { false, true })
		{
			CheckOrder(path, error, paused, reverse, patched);
		}

		// A fresh target with no prior color animation exercises the visual state setter alone.
		Require(VisualStateManager.GoToState(bars[0], "UpdatingError", false), "enter UpdatingError");
		Require(Indicator(bars[0]).Color == error && ReferenceEquals(Indicator(bars[0]), normal) == !patched,
			"UpdatingError setter");
		Console.WriteLine($"PASS patched={patched} states, ownership, both orders, reuse, untouched sibling, UpdatingError");
	}

	private static void CheckOrder(string path, Color first, Color second, bool reverse, bool patched)
	{
		var initial = Color.FromArgb(255, 17, 42, 81);
		var shared = new SolidColorBrush(initial) { Opacity = 0.75 };
		var a = new Rectangle { Fill = shared };
		var b = new Rectangle { Fill = shared };
		var sibling = new Rectangle { Fill = shared };
		Storyboard Start(Rectangle target, Color to)
		{
			var animation = new ColorAnimation { To = to, Duration = TimeSpan.FromSeconds(1) };
			Storyboard.SetTarget(animation, target);
			Storyboard.SetTargetProperty(animation, path);
			var storyboard = new Storyboard { Children = { animation } };
			storyboard.Begin();
			return storyboard;
		}

		var left = Start(a, first);
		var right = Start(b, second);
		(reverse ? right : left).SkipToFill();
		(reverse ? left : right).SkipToFill();
		var last = reverse ? first : second;
		Require(ReferenceEquals(sibling.Fill, shared) && shared.Color == (patched ? initial : last), "sibling");
		Require(ReferenceEquals(a.Fill, b.Fill) == !patched && a.Fill.Opacity == shared.Opacity &&
			((SolidColorBrush)a.Fill).Color == (patched ? first : last) &&
			((SolidColorBrush)b.Fill).Color == (patched ? second : last), $"order reverse={reverse}");
		var prior = a.Fill;
		Start(a, second).SkipToFill();
		Require(ReferenceEquals(a.Fill, prior) && ((SolidColorBrush)prior).Color == second &&
			(!patched || shared.Color == initial), "reuse existing clone");
	}
}

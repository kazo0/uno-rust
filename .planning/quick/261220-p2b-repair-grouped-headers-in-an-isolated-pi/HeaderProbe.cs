using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace UnoCapture.Scenes;

// Compiled only into the disposable copy of UnoCapture.
public sealed class HeaderProbe : ElementSceneBase
{
	public override string Name => "headers";
	public override Size WindowSize => new(1200, 620);
	public sealed record Section(string Caption, string[] Entries);

	protected override UIElement Build()
	{
		Application.Current.Resources.MergedDictionaries.Add(new XamlControlsResources());
		var root = new StackPanel { Orientation = Orientation.Horizontal };
		Section[] groups = [new("Before", []), new("North", ["one", "two"]),
			new("Between", []), new("South", ["three"]), new("After", [])];
		Add("Shown", groups, false);
		Add("Hidden", groups, true);
		Add("Empty", [groups[0], groups[2]], false);
		Add("AllHidden", [groups[0], groups[2]], true);
		Add("NoStyle", groups, null);
		var flat = new ListView { Name = "Flat", Width = 200, ItemsSource = new[] { "a", "b" } };
		flat.GroupStyle.Add(new GroupStyle());
		root.Children.Add(flat);
		return root;

		void Add(string name, Section[] data, bool? hide)
		{
			var list = new ListView { Name = name, Width = 200 };
			if (hide.HasValue)
			{
				var style = (GroupStyle)XamlReader.Load("""
					<GroupStyle xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
					  <GroupStyle.HeaderTemplate>
					    <DataTemplate><TextBlock Text="{Binding Caption}" /></DataTemplate>
					  </GroupStyle.HeaderTemplate>
					</GroupStyle>
					""");
				style.HidesIfEmpty = hide.Value;
				list.GroupStyle.Add(style);
			}
			var source = new CollectionViewSource
			{
				IsSourceGrouped = true, ItemsPath = new PropertyPath(nameof(Section.Entries)), Source = data
			};
			list.ItemsSource = source.View;
			root.Children.Add(list);
		}
	}

	protected override void OnLaidOut(UIElement root)
	{
		// Force a second measure of the independent controls before inspecting them.
		foreach (var list in ((StackPanel)root).Children.Cast<ListView>())
			list.Width *= 0.9;
	}

	public static void Verify(UIElement root, byte[] pixels, int width, int height)
	{
		var lists = root is StackPanel panel
			? panel.Children.Cast<ListView>().ToArray()
			: new[] { (ListView)((FrameworkElement)root).FindName("GroupedListView") };
		foreach (var list in lists)
		{
			var groups = (list.ItemsSource as ICollectionView)?.CollectionGroups?.Cast<ICollectionViewGroup>().ToArray() ?? [];
			var style = list.GroupStyle.FirstOrDefault();
			var expected = new List<(object value, bool header)>();
			foreach (var group in groups)
			{
				if (style != null && (!style.HidesIfEmpty || group.GroupItems.Count > 0))
					expected.Add((group.Group, true));
				expected.AddRange(group.GroupItems.Select(item => (item, false)));
			}
			if (list.Name == "Flat") expected.AddRange(new[] { ((object)"a", false), ("b", false) });
			var rows = Tree(list).OfType<ContentControl>()
				.Where(c => (c is ListViewHeaderItem or ListViewItem) && c.Visibility == Visibility.Visible)
				.OrderBy(c => c.TransformToVisual(list).TransformPoint(default).Y).ToArray();
			var headers = rows.OfType<ListViewHeaderItem>().Count();
			Console.WriteLine($"{list.Name} groups={groups.Length} headers={headers} items={rows.Length - headers}");
			Check(rows.Length == expected.Count, "row count");
			Check(list.Name != "GroupedListView" || (groups.Length == 3 && headers == 3 && rows.Length == 9), "catalog counts");
			Check(list.Name is "Flat" or "GroupedListView" || groups.Length == (list.Name is "Empty" or "AllHidden" ? 2 : 5), "probe groups");
			var itemIndex = 0;
			double bottom = 0;
			foreach (var (row, (value, isHeader)) in rows.Zip(expected))
			{
				var point = row.TransformToVisual(list).TransformPoint(default);
				var text = Tree(row).OfType<TextBlock>().FirstOrDefault(t => !string.IsNullOrEmpty(t.Text));
				Console.WriteLine($"  {row.GetType().Name} {point.X},{point.Y} {row.ActualWidth}x{row.ActualHeight} text={text?.Text} dc={row.DataContext}");
				Check(point.Y >= bottom && row.ActualHeight > 0 && row.ActualWidth > 0, "bounds");
				bottom = point.Y + row.ActualHeight;
				Check((row is ListViewHeaderItem) == isHeader && ReferenceEquals(row.Content, value), "row identity");
				if (isHeader)
				{
					var label = value is Section section ? section.Caption : ((CatalogScene.FoodGroup)value).Name;
					Check(ReferenceEquals(row.DataContext, value) && ReferenceEquals(text?.DataContext, value), "group context");
					Check(ReferenceEquals(row.ContentTemplate, style!.HeaderTemplate) && text?.Text == label, "template binding");
					var origin = text!.TransformToVisual(root).TransformPoint(default);
					var painted = 0;
					for (var y = Math.Max(0, (int)origin.Y); y < Math.Min(height, origin.Y + text.ActualHeight); y++)
						for (var x = Math.Max(0, (int)origin.X); x < Math.Min(width, origin.X + text.ActualWidth); x++)
							if (pixels[(y * width + x) * 4 + 3] != 0) painted++;
					Console.WriteLine($"    label at {origin.X},{origin.Y} nontransparent pixels={painted}");
					Check(painted > 0, "empty label bounds in rendered frame");
				}
				else
				{
					Check(ReferenceEquals(list.ContainerFromIndex(itemIndex++), row), "item index");
				}
			}
		}
		Console.WriteLine("PASS");
	}

	private static IEnumerable<DependencyObject> Tree(DependencyObject parent)
	{
		for (var i = 0; i < VisualTreeHelper.GetChildrenCount(parent); i++)
		{
			var child = VisualTreeHelper.GetChild(parent, i);
			yield return child;
			foreach (var nested in Tree(child)) yield return nested;
		}
	}

	private static void Check(bool result, string message)
	{
		if (!result) throw new InvalidOperationException(message);
	}
}

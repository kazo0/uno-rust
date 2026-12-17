using Microsoft.UI.Xaml;
using Windows.Foundation;

namespace LayoutOracle;

/// <summary>
/// A layout scene: an element tree laid out by Uno's headless host. Implementations are discovered by
/// reflection from <c>Scenes/*.cs</c>, so adding a scene is adding one file, never editing Program.cs.
/// </summary>
public interface ILayoutScene
{
	/// <summary>Scene name; also the JSON file stem before <c>@scale</c>.</summary>
	string Name { get; }

	/// <summary>Upstream citation for the expected numbers (e.g. <c>uno@2644c82a6f path:line-range</c>) or <c>phase3-smoke</c>.</summary>
	string Source { get; }

	/// <summary>
	/// Logical window size in DIPs. Kept constant across scales (raw pixels = logical * scale) so the
	/// only difference between scale files is rasterization-scale rounding (D-03).
	/// </summary>
	Size WindowSize { get; }

	/// <summary>Builds the element tree. Every element whose values are recorded carries a non-empty Name.</summary>
	UIElement Build();
}

/// <summary>
/// A scene whose layout depends on asynchronous work (an image decode): the oracle calls
/// <see cref="StartAsync"/> once the tree is attached and records only after it completes.
/// </summary>
public interface IAsyncLayoutScene : ILayoutScene
{
	/// <summary>Starts the scene's asynchronous content (e.g. image decodes) and completes when it is in.</summary>
	Task StartAsync(UIElement root);
}

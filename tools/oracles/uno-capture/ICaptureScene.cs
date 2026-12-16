using Microsoft.UI.Xaml;
using Uno.UI.Composition.Drawing;
using Windows.Foundation;

namespace UnoCapture;

/// <summary>
/// Everything a capture scene needs from the runner. Implementations are discovered by reflection from
/// <c>Scenes/*.cs</c>, so adding a golden scene is adding one C# file, never editing Program.cs.
/// </summary>
public sealed class CaptureContext
{
	public required string Repo { get; init; }
	public required string UnoRoot { get; init; }
	public required float Scale { get; init; }
	public required IGraphicsProvider Graphics { get; init; }
	public required CommittedFontProvider Fonts { get; init; }
	public required IImageEncoderDecoder Codec { get; init; }
	public required IGeometryFactory Geometry { get; init; }
}

/// <summary>A golden-image capture scene.</summary>
public interface ICaptureScene
{
	/// <summary>Scene name, used by <c>--scene</c> and the reflection registry.</summary>
	string Name { get; }

	/// <summary>Logical window size in DIPs (the host's raw pixel size is this times the scale).</summary>
	Size WindowSize { get; }

	/// <summary>Golden PNG stem (no extension) for the given scale.</summary>
	string GoldenStem(float scale);

	/// <summary>Repo-relative path of the Rust candidate PNG this golden is diffed against.</summary>
	string CandidatePath(float scale);

	/// <summary>Runs the capture and writes the golden PNG and provenance sidecar.</summary>
	Task Capture(CaptureContext ctx);
}

// Phase 5 gesture oracle (D-13): runs Uno's GestureRecognizer at the pin on scripted pointer input
// and writes the event stream (per-event time, kind, delta, cumulative, velocities) as committed
// JSON under tests/oracle/gesture/. Expected values come from Uno, never from the Rust port.
//
//   dotnet run --project tools/oracles/gesture-oracle -c Release -- --script <name> --out DIR --repo DIR [--uno X:/src/uno]
//   dotnet run --project tools/oracles/gesture-oracle -c Release -- --all --out DIR --repo DIR [--uno X:/src/uno]
//
// The recogniser runs on the headless host's dispatcher thread (so DispatcherQueue.GetForCurrentThread
// and the dispatcher's thread-access check work). Each script is driven synchronously: the input
// samples are fed in order, then inertia is stepped 40 ms per tick (Uno's RunInertiaSync, 25 fps),
// so no wall-clock timer ever fires and the trace is deterministic.
//
// Uno's PointerPoint constructor, PointerPointProperties setters and the inertia processor's Process
// method are internal, so the oracle reaches them through reflection, as Uno's own unit tests do via
// InternalsVisibleTo.

using System.Globalization;
using System.Reflection;
using System.Text.Json;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Uno.UI.Composition.Drawing;
using Uno.UI.Composition.Skia;
using Uno.UI.Hosting;
using Windows.Devices.Input;
using Windows.Foundation;
using Point = Windows.Foundation.Point;
using PointerDeviceType = Microsoft.UI.Input.PointerDeviceType;

namespace GestureOracle;

public enum SampleKind
{
    Down,
    Move,
    Up,
}

/// <summary>One scripted pointer sample. <see cref="Time"/> is in microseconds.</summary>
public sealed record Sample(
    SampleKind Kind,
    ulong Time,
    uint PointerId,
    double X,
    double Y,
    bool Contact = true,
    float Pressure = 0.5f,
    bool Left = true,
    bool Right = false,
    bool Barrel = false)
{
    /// <summary>Inertia ticks (40 ms each) to step before this sample is fed.</summary>
    public int TicksBefore { get; init; }
}

public sealed class Script
{
    public required string Name { get; init; }
    public required string Device { get; init; }
    public required GestureSettings Settings { get; init; }
    public required IReadOnlyList<Sample> Samples { get; init; }
}

public static class Program
{
    internal static string Repo = ".";
    internal static string UnoRoot = @"X:\src\uno";
    internal static string OutDir = "tests/oracle/gesture";
    internal static string? ScriptName;
    internal static bool All;
    internal static int ExitCode = 1;

    private static readonly GestureSettings TranslationInertia =
        GestureSettings.ManipulationTranslateX
        | GestureSettings.ManipulationTranslateY
        | GestureSettings.ManipulationTranslateInertia;

    // The script table (D-13). Times are microseconds; every script starts at t = 0.
    internal static readonly Script[] Scripts =
    [
        new Script
        {
            Name = "flick-right-touch",
            Device = "touch",
            Settings = TranslationInertia,
            Samples =
            [
                new Sample(SampleKind.Down, 0, 1, 10, 10),
                new Sample(SampleKind.Move, 10_000, 1, 30, 10),
                new Sample(SampleKind.Move, 20_000, 1, 50, 10),
                new Sample(SampleKind.Move, 30_000, 1, 70, 10),
                new Sample(SampleKind.Move, 40_000, 1, 90, 10),
                new Sample(SampleKind.Move, 50_000, 1, 110, 10),
                new Sample(SampleKind.Up, 60_000, 1, 130, 10, Contact: false),
            ],
        },
    ];

    [STAThread]
    public static int Main(string[] args)
    {
        string? scriptName = null;
        var all = false;
        for (var i = 0; i < args.Length; i++)
        {
            switch (args[i])
            {
                case "--script": scriptName = args[++i]; break;
                case "--all": all = true; break;
                case "--out": OutDir = args[++i]; break;
                case "--repo": Repo = Path.GetFullPath(args[++i]); break;
                case "--uno": UnoRoot = args[++i]; break;
                default:
                    Console.Error.WriteLine($"gesture-oracle: unknown argument {args[i]}");
                    return 3;
            }
        }

        if (!all && scriptName is null)
        {
            Console.Error.WriteLine("gesture-oracle: pass --script <name> or --all");
            return 3;
        }

        if (!all && !Scripts.Any(s => s.Name == scriptName))
        {
            Console.Error.WriteLine(
                $"gesture-oracle: unknown script '{scriptName}'. Known: {string.Join(", ", Scripts.Select(s => s.Name).OrderBy(n => n, StringComparer.Ordinal))}");
            return 3;
        }

        ScriptName = scriptName;
        All = all;

        var graphics = SkiaBackend.CreateGraphicsProvider(GraphicsContextKind.Software);
        var fonts = SkiaBackend.CreateFontProvider(enableFallback: false);
        var host = UnoPlatformHostBuilder.Create()
            .App(() => new OracleApp())
            .GraphicsBackend(graphics)
            .FontProvider(fonts)
            .UseHeadless(h => h.WithSize(64, 64))
            .Build();
        host.Run();
        return ExitCode;
    }

    internal static void RunScripts(string? scriptName, bool all)
    {
        foreach (var script in Scripts)
        {
            if (!all && script.Name != scriptName)
            {
                continue;
            }

            RunScript(script);
        }
    }

    internal static void RunScript(Script script)
    {
        var unoCommit = Git("rev-parse HEAD");
        var recorder = new Recorder();
        var sut = new GestureRecognizer { GestureSettings = script.Settings };
        recorder.Attach(sut);

        var deviceKind = script.Device switch
        {
            "touch" => Windows.Devices.Input.PointerDeviceType.Touch,
            "pen" => Windows.Devices.Input.PointerDeviceType.Pen,
            "mouse" => Windows.Devices.Input.PointerDeviceType.Mouse,
            _ => throw new InvalidOperationException($"unknown device '{script.Device}'"),
        };
        var device = new PointerDevice(deviceKind);
        var frameId = 0u;

        var inertiaStartUs = 0UL;
        var tickIndex = 0;
        recorder.InertiaStarted = startUs => inertiaStartUs = startUs;

        var samples = new List<object>();

        void StepTicks(int count)
        {
            for (var i = 0; i < count; i++)
            {
                var inertia = GetInertia(sut);
                if (inertia is null || !IsInertiaRunning(inertia))
                {
                    return;
                }

                tickIndex++;
                recorder.CurrentTimeUs = inertiaStartUs + (ulong)tickIndex * 40_000UL;
                ProcessInertiaTick(inertia, tickIndex * 40.0);
            }
        }

        foreach (var sample in script.Samples)
        {
            if (sample.TicksBefore > 0)
            {
                StepTicks(sample.TicksBefore);
            }

            recorder.CurrentTimeUs = sample.Time;
            frameId++;
            var point = MakePoint(
                frameId,
                sample.Time,
                device,
                sample.PointerId,
                sample.X,
                sample.Y,
                sample.Contact,
                sample.Pressure,
                sample.Left,
                sample.Right,
                sample.Barrel);

            switch (sample.Kind)
            {
                case SampleKind.Down: sut.ProcessDownEvent(point); break;
                case SampleKind.Move: sut.ProcessMoveEvents(new[] { point }); break;
                case SampleKind.Up: sut.ProcessUpEvent(point); break;
            }

            samples.Add(new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["barrel"] = sample.Barrel,
                ["contact"] = sample.Contact,
                ["kind"] = sample.Kind.ToString().ToLowerInvariant(),
                ["left"] = sample.Left,
                ["pointer_id"] = sample.PointerId,
                ["pressure"] = (double)sample.Pressure,
                ["right"] = sample.Right,
                ["time"] = sample.Time,
                ["x"] = sample.X,
                ["y"] = sample.Y,
            });
        }

        // Uno's RunInertiaSync: 25 fps (40 ms per frame) until the inertia stops.
        StepTicks(600);

        var document = new SortedDictionary<string, object?>(StringComparer.Ordinal)
        {
            ["device"] = script.Device,
            ["events"] = recorder.Events,
            ["samples"] = samples,
            ["script"] = script.Name,
            ["settings"] = (uint)script.Settings,
            ["uno_commit"] = unoCommit,
        };

        var outDir = Path.IsPathRooted(OutDir) ? OutDir : Path.Combine(Repo, OutDir);
        Directory.CreateDirectory(outDir);
        var path = Path.Combine(outDir, $"{script.Name}.json");
        var json = JsonSerializer.Serialize(document, new JsonSerializerOptions { WriteIndented = true })
            .Replace("\r\n", "\n") + "\n";
        File.WriteAllText(path, json);
        Console.WriteLine($"wrote {path} ({recorder.Events.Count} events)");
    }

    // ---- Reflection over Uno's internal recogniser seams ----

    private const BindingFlags Any = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;

    private static readonly FieldInfo ManipulationField =
        typeof(GestureRecognizer).GetField("_manipulation", Any)!;

    private static object? GetInertia(GestureRecognizer sut)
    {
        var manipulation = ManipulationField.GetValue(sut);
        return manipulation?.GetType().GetField("_inertia", Any)!.GetValue(manipulation);
    }

    private static bool IsInertiaRunning(object inertia)
        => (bool)inertia.GetType().GetProperty("IsRunning", Any)!.GetValue(inertia)!;

    private static readonly MethodInfo InertiaProcess =
        typeof(GestureRecognizer).Assembly
            .GetType("Microsoft.UI.Input.GestureRecognizer+Manipulation+InertiaProcessor", throwOnError: true)!
            .GetMethod("Process", Any)!;

    private static void ProcessInertiaTick(object inertia, double elapsedMs)
        => InertiaProcess.Invoke(inertia, new object[] { TimeSpan.FromMilliseconds(elapsedMs) });

    private static readonly ConstructorInfo PointerPointCtor =
        typeof(PointerPoint).GetConstructor(
            Any,
            null,
            new[]
            {
                typeof(uint), typeof(ulong), typeof(PointerDevice), typeof(uint),
                typeof(Point), typeof(Point), typeof(bool), typeof(PointerPointProperties),
            },
            null)!;

    private static readonly ConstructorInfo PointerPropertiesCtor =
        typeof(PointerPointProperties).GetConstructor(Any, null, Type.EmptyTypes, null)!;

    private static void SetProperty(object target, string name, object value)
        => target.GetType().GetProperty(name, Any)!.SetValue(target, value);

    private static PointerPoint MakePoint(
        uint frameId,
        ulong timestamp,
        PointerDevice device,
        uint pointerId,
        double x,
        double y,
        bool contact,
        float pressure,
        bool left,
        bool right,
        bool barrel)
    {
        var properties = PointerPropertiesCtor.Invoke(Array.Empty<object>());
        SetProperty(properties, "IsPrimary", true);
        SetProperty(properties, "IsInRange", true);
        SetProperty(properties, "IsLeftButtonPressed", left);
        SetProperty(properties, "IsRightButtonPressed", right);
        SetProperty(properties, "IsBarrelButtonPressed", barrel);
        SetProperty(properties, "Pressure", pressure);
        var position = new Point(x, y);
        return (PointerPoint)PointerPointCtor.Invoke(new object[]
        {
            frameId, timestamp, device, pointerId, position, position, contact, properties,
        });
    }

    internal static string Git(string args)
    {
        using var p = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("git", $"-C \"{UnoRoot}\" {args}")
        {
            RedirectStandardOutput = true,
        })!;
        var output = p.StandardOutput.ReadToEnd().Trim();
        p.WaitForExit();
        return p.ExitCode == 0 ? output : throw new InvalidOperationException($"git {args} failed in {UnoRoot}");
    }

    /// <summary>Captures Uno's recogniser events into the JSON event shape.</summary>
    internal sealed class Recorder
    {
        public List<SortedDictionary<string, object?>> Events { get; } = new();
        public ulong CurrentTimeUs { get; set; }
        public Action<ulong>? InertiaStarted { get; set; }

        public void Attach(GestureRecognizer sut)
        {
            sut.Tapped += (_, e) => Add("tapped", new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["device"] = DeviceName(e.PointerDeviceType),
                ["pointer_id"] = Internal<uint>(e, "PointerId"),
                ["position"] = Position(e.Position),
                ["tap_count"] = e.TapCount,
            });
            sut.RightTapped += (_, e) => Add("right_tapped", new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["device"] = DeviceName(e.PointerDeviceType),
                ["pointer_id"] = Internal<uint>(e, "PointerId"),
                ["position"] = Position(e.Position),
            });
            sut.Holding += (_, e) => Add("holding", new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["device"] = DeviceName(e.PointerDeviceType),
                ["pointer_id"] = Internal<uint>(e, "PointerId"),
                ["position"] = Position(e.Position),
                ["state"] = e.HoldingState.ToString().ToLowerInvariant(),
            });
            sut.Dragging += (_, e) => Add("dragging", new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["device"] = DeviceName(e.PointerDeviceType),
                ["position"] = Position(e.Position),
                ["state"] = e.DraggingState.ToString().ToLowerInvariant(),
            });
            sut.ManipulationStarted += (_, e) => Add("manipulation_started", new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["cumulative"] = Delta(e.Cumulative),
                ["device"] = DeviceName(e.PointerDeviceType),
                ["position"] = Position(e.Position),
            });
            sut.ManipulationUpdated += (_, e) => Add("manipulation_updated", new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["cumulative"] = Delta(e.Cumulative),
                ["delta"] = Delta(e.Delta),
                ["device"] = DeviceName(e.PointerDeviceType),
                ["is_inertial"] = Internal<bool>(e, "IsInertial"),
                ["position"] = Position(e.Position),
                ["velocities"] = Velocities(e.Velocities),
            });
            sut.ManipulationInertiaStarting += (_, e) =>
            {
                // Use the dispatcher-queue timer, not CompositionTarget.Rendering: the oracle steps
                // the inertia synchronously and must not have a frame tick it concurrently.
                e.UseCompositionTimer = false;
                InertiaStarted?.Invoke(CurrentTimeUs);
                Add("manipulation_inertia_starting", new SortedDictionary<string, object?>(StringComparer.Ordinal)
                {
                    ["contact_count"] = e.ContactCount,
                    ["cumulative"] = Delta(e.Cumulative),
                    ["delta"] = Delta(e.Delta),
                    ["device"] = DeviceName(e.PointerDeviceType),
                    ["position"] = Position(e.Position),
                    ["velocities"] = Velocities(e.Velocities),
                });
            };
            sut.ManipulationCompleted += (_, e) => Add("manipulation_completed", new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["cumulative"] = Delta(e.Cumulative),
                ["device"] = DeviceName(e.PointerDeviceType),
                ["is_inertial"] = Internal<bool>(e, "IsInertial"),
                ["position"] = Position(e.Position),
                ["velocities"] = Velocities(e.Velocities),
            });
        }

        private void Add(string kind, SortedDictionary<string, object?> fields)
        {
            var entry = new SortedDictionary<string, object?>(StringComparer.Ordinal)
            {
                ["kind"] = kind,
                ["time"] = CurrentTimeUs,
            };
            foreach (var (key, value) in fields)
            {
                entry[key] = value;
            }

            Events.Add(entry);
        }

        private static T Internal<T>(object args, string property)
            => (T)args.GetType().GetProperty(property, Any)!.GetValue(args)!;

        private static string DeviceName(PointerDeviceType device)
            => device switch
            {
                PointerDeviceType.Touch => "touch",
                PointerDeviceType.Pen => "pen",
                PointerDeviceType.Mouse => "mouse",
                _ => throw new InvalidOperationException($"unknown device {device}"),
            };

        private static double[] Position(Point position) => [position.X, position.Y];

        private static SortedDictionary<string, object?> Delta(ManipulationDelta delta)
            => new(StringComparer.Ordinal)
            {
                ["expansion"] = (double)delta.Expansion,
                ["rotation"] = (double)delta.Rotation,
                ["scale"] = (double)delta.Scale,
                ["translation"] = Position(delta.Translation),
            };

        private static SortedDictionary<string, object?> Velocities(ManipulationVelocities velocities)
            => new(StringComparer.Ordinal)
            {
                ["angular"] = (double)velocities.Angular,
                ["expansion"] = (double)velocities.Expansion,
                ["linear"] = Position(velocities.Linear),
            };
    }
}

public sealed class OracleApp : Application
{
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        try
        {
            Program.RunScripts(Program.ScriptName, Program.All);
            Program.ExitCode = 0;
        }
        catch (Exception e)
        {
            Console.Error.WriteLine($"gesture-oracle: {e}");
            Program.ExitCode = 1;
        }
        finally
        {
            Exit();
        }
    }
}

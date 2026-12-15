#:package Microsoft.Diagnostics.Tracing.TraceEvent@4.0.2
#:property JsonSerializerIsReflectionEnabledByDefault=true
// TOOL-04 trace analyzer. Reads .nettrace files produced by baseline/run.ps1 and
// writes one JSON object per trace:
//   usage: dotnet run baseline/analyze.cs -- <out.json> <trace.nettrace> [more...]
// First-frame is measured from the earliest event the process emitted in the trace
// (the session is enabled before the process launches, so that event is the first
// managed-runtime event of the process, not the OS process-creation instant).

using System.Text.Json;
using Microsoft.Diagnostics.Tracing;

if (args.Length < 2)
{
    Console.Error.WriteLine("usage: analyze.cs <out.json> <trace.nettrace> [more...]");
    return 2;
}

var outputPath = args[0];
var results = new List<Dictionary<string, object?>>();

foreach (var tracePath in args.Skip(1))
{
    var result = Analyze(tracePath);
    results.Add(result);
}

File.WriteAllText(outputPath, JsonSerializer.Serialize(results, new JsonSerializerOptions { WriteIndented = true }));
return 0;

static Dictionary<string, object?> Analyze(string tracePath)
{
    double firstEventMs = double.MaxValue;
    string firstEventProvider = "";
    string firstEventName = "";
    double firstFrameMs = -1;
    string hookMode = "";
    string subscribePath = "";
    double subscribeQueuedMs = -1;
    double subscribedMs = -1;
    var hookErrors = new List<string>();
    var frameTimes = new List<double>();

    using (var source = new EventPipeEventSource(tracePath))
    {
        source.AllEvents += ev =>
        {
            var t = ev.TimeStampRelativeMSec;
            if (t < firstEventMs)
            {
                firstEventMs = t;
                firstEventProvider = ev.ProviderName ?? "";
                firstEventName = ev.EventName ?? "";
            }

            // Matched by GUID + event ID: AllEvents does not resolve EventPipe
            // provider/event names, so names are not reliable here.
            if (ev.ProviderGuid != Ids.UnoBaseline)
            {
                return;
            }

            switch ((int)ev.ID)
            {
                case 1: // FirstFrame
                    firstFrameMs = t;
                    break;
                case 2: // Frame
                    frameTimes.Add(t);
                    break;
                case 5: // SubscribeMode (handler attached, on the UI thread)
                    subscribedMs = t;
                    break;
                case 6: // SubscribePath (subscription queued on the dispatcher)
                    subscribeQueuedMs = t;
                    break;
            }
        };

        // String payloads need the EventPipe metadata, which only the Dynamic parser decodes.
        source.Dynamic.All += ev =>
        {
            if (ev.ProviderGuid != Ids.UnoBaseline)
            {
                return;
            }

            switch ((int)ev.ID)
            {
                case 4:
                    hookErrors.Add(Payload(ev, "reason"));
                    break;
                case 5:
                    hookMode = Payload(ev, "mode");
                    break;
                case 6:
                    subscribePath = Payload(ev, "path");
                    break;
            }
        };

        source.Process();
    }

    var intervals = new List<double>();
    for (var i = 1; i < frameTimes.Count; i++)
    {
        intervals.Add(frameTimes[i] - frameTimes[i - 1]);
    }
    intervals.Sort();

    var hasFirstFrame = firstFrameMs >= 0;
    return new Dictionary<string, object?>
    {
        ["trace"] = Path.GetFileName(tracePath),
        ["first_event_ms"] = firstEventMs == double.MaxValue ? null : Math.Round(firstEventMs, 3),
        ["first_event_provider"] = firstEventProvider,
        ["first_event_name"] = firstEventName,
        ["first_frame_ms"] = hasFirstFrame ? Math.Round(firstFrameMs - firstEventMs, 3) : null,
        ["hook_mode"] = hookMode,
        ["subscribe_path"] = subscribePath,
        ["subscribe_queued_ms"] = subscribeQueuedMs >= 0 ? Math.Round(subscribeQueuedMs - firstEventMs, 3) : null,
        ["subscribed_ms"] = subscribedMs >= 0 ? Math.Round(subscribedMs - firstEventMs, 3) : null,
        ["hook_errors"] = hookErrors,
        ["frame_count"] = frameTimes.Count,
        ["frame_p50_ms"] = intervals.Count == 0 ? null : Math.Round(Percentile(intervals, 50), 3),
        ["frame_p95_ms"] = intervals.Count == 0 ? null : Math.Round(Percentile(intervals, 95), 3),
        ["frame_max_ms"] = intervals.Count == 0 ? null : Math.Round(intervals[^1], 3),
    };
}

static string Payload(TraceEvent ev, string name)
{
    object? value = null;
    try
    {
        value = ev.PayloadByName(name);
    }
    catch
    {
        // payload name may differ between manifests; fall through to index 0
    }

    if (value == null)
    {
        try
        {
            value = ev.PayloadValue(0);
        }
        catch
        {
            // no payload
        }
    }

    return value?.ToString() ?? "";
}

// Nearest-rank percentile over an ascending-sorted list.
static double Percentile(List<double> sorted, double p)
{
    if (sorted.Count == 0)
    {
        return double.NaN;
    }

    var index = (int)Math.Ceiling(p / 100.0 * sorted.Count) - 1;
    return sorted[Math.Clamp(index, 0, sorted.Count - 1)];
}

static class Ids
{
    // EventSource.GetGuid derives the provider GUID from the name, so this equals the hook's GUID.
    public static readonly Guid UnoBaseline = System.Diagnostics.Tracing.EventSource.GetGuid(typeof(UnoBaselineName));
}

[System.Diagnostics.Tracing.EventSource(Name = "Uno-Baseline")]
sealed class UnoBaselineName : System.Diagnostics.Tracing.EventSource { }

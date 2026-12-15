using System;
using System.Diagnostics;
using System.Diagnostics.Tracing;
using System.Reflection;
using System.Threading;

    /// <summary>
    /// External DOTNET_STARTUP_HOOKS assembly. Loaded by name only; no compile
    /// reference to the app or to Uno. Emits an EventSource event per frame and
    /// one at first frame, captured by dotnet-trace in the same EventPipe session.
    /// </summary>
    public static class StartupHook
    {
        private static int _firstFrameEmitted;

        // Opt-in diagnostics for runs where no events arrive (e.g. a trimmed
        // CoreLib that cannot build the EventSource): UNO_BASELINE_HOOK_LOG=<file>.
        private static readonly string DiagPath = Environment.GetEnvironmentVariable("UNO_BASELINE_HOOK_LOG");

        internal static void Diag(string line)
        {
            if (string.IsNullOrEmpty(DiagPath))
            {
                return;
            }

            try
            {
                System.IO.File.AppendAllText(DiagPath, DateTime.UtcNow.ToString("o") + " " + line + Environment.NewLine);
            }
            catch
            {
                // diagnostics only
            }
        }

        public static void Initialize()
        {
            Diag("Initialize; EventSource enabled=" + BaselineEvents.Log.IsEnabled()
                + " ctorEx=" + (BaselineEvents.Log.ConstructionException?.ToString() ?? "none"));
            BaselineEvents.Log.HookInit();
            var poller = new Thread(PollForApplication)
            {
                IsBackground = true,
                Name = "uno-baseline-hook-poller",
            };
            poller.Start();
        }

        private static void PollForApplication()
        {
            var deadline = DateTime.UtcNow.AddSeconds(120);
            var nextDiag = DateTime.UtcNow;
            while (DateTime.UtcNow < deadline)
            {
                if (DateTime.UtcNow >= nextDiag)
                {
                    nextDiag = DateTime.UtcNow.AddSeconds(1);
                    var app = FindType("Microsoft.UI.Xaml.Application");
                    var currentProp = app?.GetProperty("Current", BindingFlags.Public | BindingFlags.Static);
                    Diag("poll: es.enabled=" + BaselineEvents.Log.IsEnabled()
                        + " appType=" + (app != null) + " currentProp=" + (currentProp != null)
                        + " current=" + (SafeGet(currentProp) != null));
                }

                try
                {
                    var appType = FindType("Microsoft.UI.Xaml.Application");
                    if (appType == null)
                    {
                        Thread.Sleep(20);
                        continue;
                    }

                    var current = appType.GetProperty("Current", BindingFlags.Public | BindingFlags.Static)?.GetValue(null);
                    if (current == null)
                    {
                        Thread.Sleep(10);
                        continue;
                    }

                    // Application.Current is set inside the Application.Start callback, after
                    // Uno installed NativeDispatcher.Main.SynchronizationContext on the UI thread,
                    // so posting through it puts us on the UI thread (Rendering's add accessor
                    // calls CheckThreadAccess).
                    if (TryPostThroughUnoDispatcher(() => SubscribeViaEvent()))
                    {
                        return;
                    }

                    // Fallback 1: subscribe directly (works if no thread check fires).
                    try
                    {
                        SubscribeViaEvent();
                        return;
                    }
                    catch (Exception ex)
                    {
                        BaselineEvents.Log.SubscribeFailed("event subscribe: " + ex.GetType().Name + ": " + ex.Message);
                    }

                    // Fallback 2: combine into the private backing field, bypassing the
                    // add accessor (and with it the forced continuous re-render).
                    try
                    {
                        SubscribeViaField();
                        return;
                    }
                    catch (Exception ex)
                    {
                        BaselineEvents.Log.SubscribeFailed("field subscribe: " + ex.GetType().Name + ": " + ex.Message);
                    }
                }
                catch (Exception ex)
                {
                    BaselineEvents.Log.SubscribeFailed("poll: " + ex.GetType().Name + ": " + ex.Message);
                }

                Thread.Sleep(20);
            }

            BaselineEvents.Log.SubscribeFailed("Application.Current did not appear within 120 s");
        }

        private static object SafeGet(PropertyInfo p)
        {
            try
            {
                return p?.GetValue(null);
            }
            catch (Exception ex)
            {
                return "ERR " + ex.GetType().Name;
            }
        }

        private static bool TryPostThroughUnoDispatcher(Action action)
        {
            try
            {
                var ndType = FindType("Uno.UI.Dispatching.NativeDispatcher");
                if (ndType == null)
                {
                    Diag("dispatcher: ndType is null");
                    return false;
                }

                var main = ndType.GetProperty("Main", BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static)?.GetValue(null);
                if (main == null)
                {
                    Diag("dispatcher: main is null");
                    return false;
                }

                Action guarded = () =>
                {
                    try
                    {
                        action();
                    }
                    catch (Exception ex)
                    {
                        BaselineEvents.Log.SubscribeFailed("dispatched subscribe: " + ex.GetType().Name + ": " + ex.Message);
                    }
                };

                // Prefer NativeDispatcher.Enqueue(Action, NativeDispatcherPriority.High): at Normal
                // priority (the SynchronizationContext path) the subscription waits behind all of
                // the app's queued startup work while renders, which use their own queue, already
                // run, so the first frame would be missed.
                var enqueue = main.GetType().GetMethod("Enqueue", BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
                var parameters = enqueue?.GetParameters();
                if (parameters != null && parameters.Length == 2
                    && parameters[0].ParameterType == typeof(Action) && parameters[1].ParameterType.IsEnum)
                {
                    Diag("enqueue subscribe through NativeDispatcher.Enqueue at High priority");
                    enqueue.Invoke(main, new object[] { guarded, Enum.ToObject(parameters[1].ParameterType, 0) });
                    BaselineEvents.Log.SubscribePath("enqueue-high");
                    return true;
                }

                var sc = main.GetType()
                    .GetProperty("SynchronizationContext", BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance)
                    ?.GetValue(main) as SynchronizationContext;
                if (sc == null)
                {
                    Diag("dispatcher: sc is null");
                    return false;
                }

                Diag("posting subscribe through NativeDispatcher SynchronizationContext (Normal priority)");
                sc.Post(_ => guarded(), null);
                BaselineEvents.Log.SubscribePath("synccontext-normal");
                return true;
            }
            catch (Exception ex)
            {
                Diag("dispatcher lookup failed: " + ex.GetType().Name + ": " + ex.Message);
                return false;
            }
        }

        private static void SubscribeViaEvent()
        {
            var ctType = FindType("Microsoft.UI.Xaml.Media.CompositionTarget")
                ?? throw new InvalidOperationException("CompositionTarget type not found");
            var evt = ctType.GetEvent("Rendering", BindingFlags.Public | BindingFlags.Static)
                ?? throw new InvalidOperationException("CompositionTarget.Rendering event not found");
            var handler = Delegate.CreateDelegate(evt.EventHandlerType, typeof(StartupHook), nameof(OnRendering));
            evt.AddEventHandler(null, handler);
            BaselineEvents.Log.SubscribeMode("event");
            Diag("subscribed via event");
        }

        private static void SubscribeViaField()
        {
            var ctType = FindType("Microsoft.UI.Xaml.Media.CompositionTarget")
                ?? throw new InvalidOperationException("CompositionTarget type not found");
            var field = ctType.GetField("_rendering", BindingFlags.NonPublic | BindingFlags.Static)
                ?? throw new InvalidOperationException("_rendering field not found");
            var handler = Delegate.CreateDelegate(typeof(EventHandler<object>), typeof(StartupHook), nameof(OnRendering));
            var existing = (Delegate)field.GetValue(null);
            field.SetValue(null, Delegate.Combine(existing, handler));
            BaselineEvents.Log.SubscribeMode("field");
        }

        private static void OnRendering(object sender, object e)
        {
            if (Interlocked.Exchange(ref _firstFrameEmitted, 1) == 0)
            {
                Diag("first frame");
                BaselineEvents.Log.FirstFrame();
            }
            else
            {
                BaselineEvents.Log.Frame();
            }
        }

        private static Type FindType(string fullName)
        {
            foreach (var assembly in AppDomain.CurrentDomain.GetAssemblies())
            {
                var type = assembly.GetType(fullName, throwOnError: false);
                if (type != null)
                {
                    return type;
                }
            }

            return null;
        }
    }

    [EventSource(Name = "Uno-Baseline")]
    internal sealed class BaselineEvents : EventSource
    {
        public static readonly BaselineEvents Log = new BaselineEvents();

        [Event(1, Level = EventLevel.Informational, Message = "FirstFrame")]
        public void FirstFrame() => WriteEvent(1);

        [Event(2, Level = EventLevel.Informational, Message = "Frame")]
        public void Frame() => WriteEvent(2);

        [Event(3, Level = EventLevel.Informational, Message = "HookInit")]
        public void HookInit() => WriteEvent(3);

        [Event(4, Level = EventLevel.Warning, Message = "SubscribeFailed: {0}")]
        public void SubscribeFailed(string reason)
        {
            StartupHook.Diag("SubscribeFailed: " + reason);
            WriteEvent(4, reason ?? "");
        }

        [Event(5, Level = EventLevel.Informational, Message = "SubscribeMode: {0}")]
        public void SubscribeMode(string mode) => WriteEvent(5, mode ?? "");

        // Which dispatcher path carried the subscription; also marks the moment it was queued.
        [Event(6, Level = EventLevel.Informational, Message = "SubscribePath: {0}")]
        public void SubscribePath(string path) => WriteEvent(6, path ?? "");
    }


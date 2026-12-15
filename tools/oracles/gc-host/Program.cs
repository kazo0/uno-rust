// SPIKE-07 GC side. A C# Wrapper holds a native handle (one strong ref); the
// native object holds a GCHandle to the Wrapper in its foreign slot. That is a
// cycle neither collector can break alone. The tracker hook lets the native
// side say "not rooted", and the C# side downgrades its GCHandle to Weak.
//
//   (no flag)    positive run: expect NATIVE_LIVE=0 MANAGED_ALIVE=false
//   --no-hook    negative control: expect NATIVE_LIVE=1 MANAGED_ALIVE=true
//   --live-tree  IN_LIVE_TREE keeps both alive; clearing it frees both
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace GcHost;

static unsafe class Native
{
    const string Lib = "s07_lifetime";
    public const byte IN_LIVE_TREE = 4;

    [DllImport(Lib)] public static extern int uno_obj_new(ulong* outHandle);
    [DllImport(Lib)] public static extern int uno_obj_set_foreign(ulong h, nuint ud, delegate* unmanaged<nuint, void> release);
    [DllImport(Lib)] public static extern int uno_obj_set_flags(ulong h, byte flags);
    [DllImport(Lib)] public static extern int uno_set_tracker_hook(delegate* unmanaged<nuint, int, void> hook);
    [DllImport(Lib)] public static extern int uno_tracker_sweep();
    [DllImport(Lib)] public static extern int uno_post_release(ulong h);
    [DllImport(Lib)] public static extern int uno_pump();
    [DllImport(Lib)] public static extern long uno_live_count();

    public static void Check(int status, string what)
    {
        if (status != 0) throw new InvalidOperationException($"{what} returned status {status}");
    }
}

/// <summary>Foreign slots: ud -> GCHandle to the wrapper. UI thread only
/// (called from uno_tracker_sweep / uno_pump, never from the finalizer).</summary>
static class Foreign
{
    static readonly Dictionary<nuint, (GCHandle Handle, bool Strong)> Slots = new();
    static nuint _next = 1;

    public static nuint Add(object target)
    {
        var ud = _next++;
        Slots[ud] = (GCHandle.Alloc(target, GCHandleType.Normal), true);
        return ud;
    }

    // Native release_fn: the native object died; drop our handle.
    [UnmanagedCallersOnly]
    public static void Release(nuint ud)
    {
        if (Slots.Remove(ud, out var slot)) slot.Handle.Free();
    }

    // Native tracker hook: rooted = 0 -> Weak, rooted = 1 -> Normal (if still alive).
    [UnmanagedCallersOnly]
    public static void Tracker(nuint ud, int rooted)
    {
        if (!Slots.TryGetValue(ud, out var slot)) return;
        bool wantStrong = rooted != 0;
        if (slot.Strong == wantStrong) return;
        var target = slot.Handle.Target;
        if (target is null) return; // already collected; finalizer has posted the release
        slot.Handle.Free();
        Slots[ud] = (GCHandle.Alloc(target, wantStrong ? GCHandleType.Normal : GCHandleType.Weak), wantStrong);
    }
}

sealed class Wrapper(ulong handle)
{
    public static int FinalizerThread;
    public readonly ulong Handle = handle;

    // Never frees native memory here: only queues the release for the UI thread.
    ~Wrapper()
    {
        FinalizerThread = Environment.CurrentManagedThreadId;
        Native.uno_post_release(Handle);
    }
}

static unsafe class Program
{
    static int Main(string[] args)
    {
        bool noHook = args.Contains("--no-hook");
        bool liveTree = args.Contains("--live-tree");
        string mode = noHook ? "no-hook" : liveTree ? "live-tree" : "positive";
        Console.WriteLine($"MODE={mode} RUNTIME={Environment.Version} GC_SERVER={System.Runtime.GCSettings.IsServerGC}");

        if (!noHook) Native.Check(Native.uno_set_tracker_hook(&Foreign.Tracker), "uno_set_tracker_hook");

        var (weak, handle) = Create(liveTree ? Native.IN_LIVE_TREE : (byte)0);
        Collect();
        bool ok;
        if (liveTree)
        {
            ok = Report("rooted", weak, expectLive: 1, expectAlive: true);
            Native.Check(Native.uno_obj_set_flags(handle, 0), "uno_obj_set_flags");
            Collect();
            ok &= Report("unrooted", weak, expectLive: 0, expectAlive: false);
        }
        else if (noHook)
        {
            ok = Report("leak-expected", weak, expectLive: 1, expectAlive: true);
        }
        else
        {
            ok = Report("cycle", weak, expectLive: 0, expectAlive: false);
        }
        Console.WriteLine($"UI_THREAD={Environment.CurrentManagedThreadId} FINALIZER_THREAD={Wrapper.FinalizerThread}");
        Console.WriteLine(ok ? "RESULT=PASS" : "RESULT=FAIL");
        return ok ? 0 : 1;
    }

    // Separate frame so no JIT-extended local keeps the wrapper alive.
    [MethodImpl(MethodImplOptions.NoInlining)]
    static (WeakReference, ulong) Create(byte flags)
    {
        ulong h;
        Native.Check(Native.uno_obj_new(&h), "uno_obj_new");
        var w = new Wrapper(h);
        Native.Check(Native.uno_obj_set_foreign(h, Foreign.Add(w), &Foreign.Release), "uno_obj_set_foreign");
        if (flags != 0) Native.Check(Native.uno_obj_set_flags(h, flags), "uno_obj_set_flags");
        return (new WeakReference(w), h);
    }

    static void Collect()
    {
        Native.Check(Native.uno_tracker_sweep(), "uno_tracker_sweep");
        GC.Collect();
        GC.WaitForPendingFinalizers();
        GC.Collect();
        Native.Check(Native.uno_pump(), "uno_pump");
    }

    static bool Report(string step, WeakReference weak, long expectLive, bool expectAlive)
    {
        long live = Native.uno_live_count();
        bool alive = weak.IsAlive;
        Console.WriteLine($"[{step}] NATIVE_LIVE={live} MANAGED_ALIVE={(alive ? "true" : "false")}");
        return live == expectLive && alive == expectAlive;
    }
}

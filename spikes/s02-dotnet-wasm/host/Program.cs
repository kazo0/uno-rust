// SPIKE-02 host: C# <-> Rust across the staticlib linked into dotnet.native.wasm.
// Markers go to the console and to the page through [JSImport] (main.js "dom.setResult").
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.JavaScript;

static unsafe partial class Program
{
    struct HostVTable
    {
        public nint Ctx;
        public delegate* unmanaged<nint, int, int> Callback;
    }

    const nint Ctx = 0x5EED;

    [DllImport("libuno_spike")] static extern int uno_spike_add(int a, int b);
    [DllImport("libuno_spike")] static extern int uno_spike_init(HostVTable* vtable);
    [DllImport("libuno_spike")] static extern int uno_spike_call_host(int x);
    [DllImport("libuno_spike")] static extern byte* uno_spike_alloc(nuint len);
    [DllImport("libuno_spike")] static extern int uno_spike_free(byte* ptr, nuint len);
    [DllImport("libuno_spike")] static extern int uno_spike_live_allocs();
    [DllImport("libuno_spike")] static extern int uno_spike_skia_probe();
    [DllImport("libuno_spike")] static extern void uno_spike_panic();

    [JSImport("dom.setResult", "main.js")] static partial void SetResult(string text);

    // Rust-to-C#: called by uno_spike_call_host through the vtable's function pointer.
    [UnmanagedCallersOnly]
    static int OnHost(nint ctx, int x) => ctx == Ctx ? x * 2 : -2;

    static string result = "";

    static void Mark(string m)
    {
        Console.WriteLine(m);
        result += m + " ";
        SetResult(result);
    }

    static void Main(string[] args)
    {
        Mark($"ADD={uno_spike_add(2, 3)}");

        var vt = new HostVTable { Ctx = Ctx, Callback = &OnHost };
        Mark($"INIT={uno_spike_init(&vt)}");
        int r = uno_spike_call_host(21);
        Mark(r == 42 ? "CALLBACK=OK" : $"CALLBACK=FAIL({r})");

        // A Rust allocation crosses to C#, is written and read here, and goes back to Rust to be freed.
        const int len = 64;
        byte* p = uno_spike_alloc(len);
        int sum = 0;
        for (int i = 0; i < len; i++) p[i] = (byte)i;
        for (int i = 0; i < len; i++) sum += p[i];
        Mark($"ALLOC_SUM={sum} ALLOC_LIVE_BEFORE_FREE={uno_spike_live_allocs()}");
        Mark($"FREE={uno_spike_free(p, len)}");
        Mark($"ALLOC_LIVE={uno_spike_live_allocs()}");
        Mark($"DOUBLE_FREE={uno_spike_free(p, len)}"); // -1: rejected, not freed (T-01-08)

        Mark($"SKIA={uno_spike_skia_probe()}");

        if (Array.IndexOf(args, "panic") >= 0)
        {
            Mark("PANIC_CALL");
            uno_spike_panic();
            Mark("PANIC_RETURNED"); // must never print
        }
        Mark("DONE");
    }
}

// 10-07 Mono fixture: managed code calls the production uno-capi exports and libSkiaSharp, both
// linked into dotnet.native.wasm. Markers go to the console and to #result (main.js) and the exit
// code reaches the page through runMain. The page may pass "expect=<hex>" to force a mismatch.
using System;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.JavaScript;
using System.Runtime.Versioning;

[assembly: SupportedOSPlatform("browser")]

static unsafe partial class Program
{
    const string Capi = "libuno_capi";
    const string Skia = "libSkiaSharp";

    [DllImport(Capi)] static extern ulong uno_api_fingerprint();
    // bindings/c/uno_generic.h: scalars and pointers only; callbacks are extern "C" fn(ctx).
    [DllImport(Capi)] static extern int uno_init(delegate* unmanaged<nint, void> wake, delegate* unmanaged<nint, void> requestFrame, nint ctx);
    [DllImport(Capi)] static extern int uno_create(uint typeId, ulong* outHandle);
    [DllImport(Capi)] static extern int uno_release(ulong handle);
    [DllImport(Capi)] static extern int uno_post_release(ulong handle);
    [DllImport(Capi)] static extern int uno_post(delegate* unmanaged<nint, void> work, nint ctx);
    [DllImport(Capi)] static extern int uno_pump(ulong nowNs, ulong* outNextWakeNs);
    [DllImport(Capi)] static extern int uno_next_wake(ulong* outNextWakeNs);

    const int UNO_OK = 0;
    const int UNO_ERR_STALE_HANDLE = -5;

    // Callback state, reached only through the rooted GCHandle token passed as ctx.
    sealed class HostState
    {
        public int Wakes, Frames, Work;
    }
    static nint liveToken;

    static HostState? FromCtx(nint ctx)
    {
        if (ctx == 0 || ctx != liveToken) return null;
        return GCHandle.FromIntPtr(ctx).Target as HostState;
    }

    [UnmanagedCallersOnly]
    static void OnWake(nint ctx) { if (FromCtx(ctx) is { } s) s.Wakes++; else foreignCalls++; }
    [UnmanagedCallersOnly]
    static void OnRequestFrame(nint ctx) { if (FromCtx(ctx) is { } s) s.Frames++; else foreignCalls++; }
    [UnmanagedCallersOnly]
    static void OnWork(nint ctx) { if (FromCtx(ctx) is { } s) s.Work++; else foreignCalls++; }
    static int foreignCalls;

    // Skia C API (include/c/sk_surface.h, sk_canvas.h); sk_imageinfo_t is passed by pointer only.
    struct SkImageInfo
    {
        public nint ColorSpace;
        public int Width;
        public int Height;
        public int ColorType; // RGBA_8888 = 4
        public int AlphaType; // PREMUL = 2
    }
    [DllImport(Skia)] static extern nint sk_surface_new_raster_direct(SkImageInfo* info, void* pixels, nuint rowBytes, nint releaseProc, nint context, nint props);
    [DllImport(Skia)] static extern nint sk_surface_get_canvas(nint surface);
    [DllImport(Skia)] static extern void sk_canvas_clear(nint canvas, uint color);
    [DllImport(Skia)] static extern void sk_surface_unref(nint surface);

    [JSImport("dom.setResult", "main.js")] static partial void SetResult(string text);

    static string result = "";

    static void Mark(string m)
    {
        Console.WriteLine(m);
        result += m + " ";
        SetResult(result);
    }

    static int Main(string[] args)
    {
        int failures = 0;

        // Fingerprint: the production export against the header value compiled in at build time.
        ulong expected = UnoHeader.ApiFingerprint;
        foreach (var a in args)
        {
            if (a.StartsWith("expect=", StringComparison.Ordinal))
            {
                expected = ulong.Parse(a.AsSpan(7), NumberStyles.HexNumber, CultureInfo.InvariantCulture);
                Mark("EXPECT_OVERRIDE");
            }
        }
        ulong actual = uno_api_fingerprint();
        Mark($"FINGERPRINT=0x{actual:x16} EXPECTED=0x{expected:x16}");
        if (actual == expected) Mark("FINGERPRINT_OK");
        else { Mark("FINGERPRINT_MISMATCH"); failures++; }

        // Skia: clear a 4x4 raster surface over managed pixels and read a pixel back.
        uint* pixels = stackalloc uint[16];
        var info = new SkImageInfo { Width = 4, Height = 4, ColorType = 4, AlphaType = 2 };
        nint surface = sk_surface_new_raster_direct(&info, pixels, 16, 0, 0, 0);
        if (surface == 0) { Mark("SKIA_FAIL=surface"); failures++; }
        else
        {
            nint canvas = sk_surface_get_canvas(surface);
            if (canvas != 0) sk_canvas_clear(canvas, 0xFF204080);
            sk_surface_unref(surface);
            byte* p = (byte*)pixels;
            Mark($"SKIA_PIXEL={p[0]:x2}{p[1]:x2}{p[2]:x2}{p[3]:x2}");
            if (canvas != 0 && p[0] == 0x20 && p[1] == 0x40 && p[2] == 0x80 && p[3] == 0xFF) Mark("SKIA_OK");
            else { Mark("SKIA_FAIL=pixel"); failures++; }
        }

        if (!Contract()) failures++;
        return failures == 0 ? 0 : 3;
    }

    // Host contract over the real ABI: one post wakes once, work runs only on pump, a handle queued
    // with uno_post_release is drained by that pump (stale afterwards), and the dispatcher idles.
    static bool Contract()
    {
        var problems = new System.Collections.Generic.List<string>();
        void Expect(bool ok, string what) { if (!ok) problems.Add(what); }

        var state = new HostState();
        var handle = GCHandle.Alloc(state);
        liveToken = GCHandle.ToIntPtr(handle);
        try
        {
            int st = uno_init(&OnWake, &OnRequestFrame, liveToken);
            Expect(st == UNO_OK, $"init={st}");

            ulong border = 0;
            st = uno_create(UnoHeader.TypeBorder, &border);
            Expect(st == UNO_OK && border != 0, $"create={st}/{border}");
            st = uno_post_release(border);
            Expect(st == UNO_OK, $"post_release={st}");
            // Release alone is not the wake proof: measure the post's wake from here.
            int wakesAfterRelease = state.Wakes;
            Mark($"RELEASE_QUEUED wakes={wakesAfterRelease}");

            st = uno_post(&OnWork, liveToken);
            Expect(st == UNO_OK, $"post={st}");
            int postWakes = state.Wakes - wakesAfterRelease;
            ulong next = 123;
            int nw = uno_next_wake(&next);
            Mark($"POSTED wakes={postWakes} work={state.Work} next_wake={next}");
            Expect(postWakes == 1, $"post_wakes={postWakes}");
            Expect(state.Work == 0, $"work_before_pump={state.Work}");
            Expect(nw == UNO_OK && next == 0, $"next_wake_pending={nw}/{next}");

            ulong pumpNext = 123;
            st = uno_pump(0, &pumpNext);
            Expect(st == UNO_OK, $"pump1={st}");
            int stale = uno_release(border);
            Mark($"PUMPED work={state.Work} release_after_pump={stale} pump_next={pumpNext}");
            Expect(state.Work == 1, $"work_after_pump={state.Work}");
            Expect(stale == UNO_ERR_STALE_HANDLE, $"release_after_pump={stale}");

            ulong idle1 = 0;
            nw = uno_next_wake(&idle1);
            Expect(pumpNext == ulong.MaxValue, $"pump_next={pumpNext}");
            Expect(nw == UNO_OK && idle1 == ulong.MaxValue, $"idle1={nw}/{idle1}");

            int wakesBefore = state.Wakes, workBefore = state.Work;
            ulong pumpNext2 = 123, idle2 = 0;
            st = uno_pump(0, &pumpNext2);
            nw = uno_next_wake(&idle2);
            Mark($"IDLE pump_next={pumpNext2} next_wake={idle2} wakes={state.Wakes} work={state.Work} frames={state.Frames}");
            Expect(st == UNO_OK && pumpNext2 == ulong.MaxValue, $"pump2={st}/{pumpNext2}");
            Expect(nw == UNO_OK && idle2 == ulong.MaxValue, $"idle2={nw}/{idle2}");
            Expect(state.Wakes == wakesBefore && state.Work == workBefore, "second_pump_changed_counts");
            Expect(foreignCalls == 0, $"foreign_ctx_calls={foreignCalls}");
        }
        finally
        {
            // Every callback above ran synchronously; nothing can call back after this point.
            liveToken = 0;
            handle.Free();
        }
        if (problems.Count == 0) { Mark("CONTRACT_OK"); return true; }
        Mark($"CONTRACT_FAIL={string.Join(",", problems)}");
        return false;
    }
}

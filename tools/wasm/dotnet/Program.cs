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

        return failures == 0 ? 0 : 3;
    }
}

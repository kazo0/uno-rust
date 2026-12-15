// SPIKE-02 host: C# calls into the Rust staticlib linked into dotnet.native.wasm.
// Results go to the console and to the page through [JSImport] (main.js "dom.setResult").
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.JavaScript;

static partial class Program
{
    [DllImport("libuno_spike")] static extern int uno_spike_add(int a, int b);

    [JSImport("dom.setResult", "main.js")] static partial void SetResult(string text);

    static void Main(string[] args)
    {
        var line = $"ADD={uno_spike_add(2, 3)}";
        Console.WriteLine(line);
        SetResult(line + " DONE");
    }
}

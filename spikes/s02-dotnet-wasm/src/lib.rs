//! SPIKE-02: a Rust staticlib (`libuno_spike.a`) inside .NET 11's browser-wasm module.
//! C# reaches these through `[DllImport("libuno_spike")]`; the SDK's emcc relink resolves them.

/// Tracer: one C#-to-Rust call.
#[unsafe(no_mangle)]
pub extern "C" fn uno_spike_add(a: i32, b: i32) -> i32 {
    a + b
}

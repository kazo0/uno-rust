//! Size subject for TOOL-05. Grows only when the framework it links grows.

#[cfg(feature = "size-canary")]
#[allow(long_running_const_eval)] // bounded 256 Ki-iteration fill
static CANARY: [u8; 262144] = {
    let mut t = [0u8; 262144];
    let mut i = 0;
    while i < t.len() {
        // Non-uniform bytes so the table cannot be folded into .bss.
        t[i] = (i as u32).wrapping_mul(2654435761).rotate_right(13) as u8;
        i += 1;
    }
    t
};

fn main() {
    println!("hello from uno-rust");
    #[cfg(feature = "size-canary")]
    {
        // Runtime-derived index through black_box keeps the whole table alive past LTO and linker GC.
        let table = std::hint::black_box(&CANARY);
        let i = std::hint::black_box(std::env::args().count()) % table.len();
        println!("canary {}", table[i]);
    }
}

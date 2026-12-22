//! The catalog's page table (apps/catalog/build.rs), built from the catalog's own pages.
use std::fmt::Write as _;

fn main() {
    link_emutls();
    let pages = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../../apps/catalog/pages");
    println!("cargo:rerun-if-changed={}", pages.display());
    let mut names: Vec<String> = std::fs::read_dir(&pages)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".xaml"))
        .collect();
    names.sort();
    let mut table = String::from("static PAGES: &[(&str, &str)] = &[\n");
    for name in names {
        let path = pages.join(&name).display().to_string().replace('\\', "/");
        writeln!(table, "    (\"catalog/pages/{name}\", include_str!(\"{path}\")),").unwrap();
    }
    table.push_str("];\n");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("pages_table.rs"), table).unwrap();
}

/// `-Zhas-thread-local=yes` on Android's emulated TLS model calls compiler-rt's
/// `__emutls_get_address`; rustc links with -nodefaultlibs, so name the NDK's archive.
fn link_emutls() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    let ndk = std::env::var("ANDROID_NDK_HOME").expect("ANDROID_NDK_HOME");
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let clang = std::path::Path::new(&ndk).join("toolchains/llvm/prebuilt/windows-x86_64/lib/clang");
    let version = std::fs::read_dir(clang).unwrap().next().unwrap().unwrap().path();
    println!("cargo:rustc-link-arg={}", version.join(format!("lib/linux/libclang_rt.builtins-{arch}-android.a")).display());
}

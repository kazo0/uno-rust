//! The catalog's own pages table (same output as apps/catalog/build.rs), read from apps/catalog.
use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let pages = manifest.join("../../../../apps/catalog/pages").canonicalize().unwrap();
    println!("cargo:rerun-if-changed={}", pages.display());
    let mut files: Vec<String> = std::fs::read_dir(&pages)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".xaml"))
        .collect();
    files.sort();
    let mut table = String::from("static PAGES: &[(&str, &str)] = &[\n");
    for name in &files {
        writeln!(table, "(\"catalog/pages/{name}\", include_str!(\"{}\")),", pages.join(name).display()).unwrap();
    }
    table.push_str("];\n");
    std::fs::write(PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("pages_table.rs"), table).unwrap();
}

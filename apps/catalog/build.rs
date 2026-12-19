//! Embeds the catalog pages (D-01): every `pages/*.xaml`, sorted, as a package-path ->
//! `include_str!` table in `OUT_DIR/pages_table.rs`. The XAML stays XAML: it is loaded at run
//! time by the Phase 6 loader, the same files Phase 9's compiler and Phase 10's WASM build read.

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let pages = manifest.join("pages");
    println!("cargo:rerun-if-changed=pages");

    let mut files: Vec<String> = std::fs::read_dir(&pages)
        .expect("read pages/")
        .map(|entry| entry.expect("pages/ entry").file_name().into_string().expect("UTF-8 file name"))
        .filter(|name| name.ends_with(".xaml"))
        .collect();
    files.sort();

    let mut table = String::from("/// Every embedded page as `(package path, text)`, sorted by path.\n");
    table.push_str("static PAGES: &[(&str, &str)] = &[\n");
    for name in &files {
        let path = pages.join(name);
        let path = path.to_str().expect("UTF-8 path").replace('\\', "/");
        writeln!(table, "    (\"catalog/pages/{name}\", include_str!(\"{path}\")),").expect("write");
    }
    table.push_str("];\n");
    std::fs::write(out.join("pages_table.rs"), table).expect("write pages_table.rs");
}

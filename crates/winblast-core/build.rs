//! Catalog 2.0: stop the build at the file and line of a catalog file (`assets/catalog/*.toml`,
//! compiled in with `include_str!`) that is not valid TOML. Unknown fields and the other schema
//! rules are checked by the catalog tests (`cargo test --test catalog_2`).

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/catalog");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", dir.display());
    let entries = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("catalog folder entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if let Err(e) = text.parse::<toml::Table>() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            panic!("catalog file assets/catalog/{name} is not valid TOML:\n{e}");
        }
    }
}

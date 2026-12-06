use std::io::Write;

fn main() {
    // Embed the application icon and version info into the .exe (Windows only).
    if std::env::var("CARGO_CFG_TARGET_OS").map(|v| v == "windows").unwrap_or(false) {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Manu Store");
        res.set("FileDescription", "Manu Store");
        res.set("CompanyName", "Manu OS");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed resources: {e}");
        }
    }

    // Pre-bundled icons for the curated catalog, so they appear instantly on first launch.
    println!("cargo:rerun-if-changed=assets/icons");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded_icons.rs");
    let mut f = std::fs::File::create(out).unwrap();
    writeln!(f, "pub static EMBEDDED: &[(&str, &[u8])] = &[").unwrap();
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets").join("icons");
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "png").unwrap_or(false) {
                let stem = p.file_stem().unwrap().to_string_lossy().to_string();
                let path = p.to_string_lossy().replace('\\', "/");
                writeln!(f, "    (\"{stem}\", include_bytes!(\"{path}\")),").unwrap();
            }
        }
    }
    writeln!(f, "];").unwrap();
}

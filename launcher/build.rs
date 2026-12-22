fn main() {
    // Make the standalone executable useful offline, even before any app is installed.
    let mut notices = String::from("&[\n");
    let mut files: Vec<_> = std::fs::read_dir("../licenses")
        .unwrap()
        .map(|item| item.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for file in files {
        let name = file.file_name().unwrap().to_str().unwrap();
        let path = out.join(format!("{name}.zlib"));
        let text = std::fs::read_to_string(&file).expect("license must be UTF-8");
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(text.as_bytes(), 9);
        std::fs::write(&path, compressed).unwrap();
        notices.push_str(&format!("({name:?}, include_bytes!({path:?})),\n"));
    }
    notices.push_str("]\n");
    std::fs::write(out.join("licenses.rs"), notices).unwrap();
    println!("cargo:rerun-if-changed=../licenses");
    println!("cargo:rerun-if-changed=../version.json");
    println!("cargo:rerun-if-changed=../THIRD_PARTY_NOTICES.md");
    println!("cargo:rerun-if-changed=../LICENSE");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "ArtCraft Studio");
        res.set("FileDescription", "ArtCraft Studio Launcher");
        if let Err(e) = res.compile() {
            // Icon embedding is cosmetic; never fail the build because of it.
            println!("cargo:warning=could not embed Windows icon: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=../registry.json");
}

fn main() {
    println!("cargo:rerun-if-changed=../assets/kryonweb.ico");
    println!("cargo:rerun-if-changed=../assets/kryonweb.manifest");
    println!("cargo:rerun-if-changed=../assets/logo.png");
    println!("cargo:rerun-if-changed=../assets/icon.png");
    println!("cargo:rerun-if-changed=../src/gfx.rs");
    println!("cargo:rerun-if-changed=../src/theme.rs");
    println!("cargo:rerun-if-changed=../src/svg_icon.rs");
    println!("cargo:rerun-if-changed=../src/brand_ui.rs");
    println!("cargo:rerun-if-changed=../dist/win-x64/KryonWeb.exe");

    // Peringatkan saat build langsung jika dist/win-x64/KryonWeb.exe lebih lama dari source utama.
    if let Ok(exe_meta) = std::fs::metadata("../dist/win-x64/KryonWeb.exe") {
        if let Ok(exe_mtime) = exe_meta.modified() {
            if let Ok(entries) = std::fs::read_dir("../src") {
                let newest_src = entries
                    .flatten()
                    .filter_map(|e| e.metadata().ok().and_then(|m| m.modified().ok()))
                    .max();
                if let Some(src_mtime) = newest_src {
                    if src_mtime > exe_mtime {
                        println!(
                            "cargo:warning=dist/win-x64/KryonWeb.exe is older than src/; rebuild kryonweb via scripts/publish.ps1 before packaging setup"
                        );
                    }
                }
            }
        }
    }

    if cfg!(target_os = "windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("../assets/kryonweb.ico", "1");
        res.set_manifest_file("../assets/kryonweb.manifest");
        res.set("ProductName", "KryonWeb Setup");
        res.set("FileDescription", "KryonWeb Installer & Uninstaller");
        res.set("OriginalFilename", "KryonWeb-Setup.exe");
        res.set("LegalCopyright", "Copyright (c) 2026 Aozora Kenzu / AKZ Team");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed setup resources: {err}");
        }
    }
}

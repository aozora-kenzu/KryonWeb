fn main() {
    println!("cargo:rerun-if-changed=assets/kryonweb.ico");
    println!("cargo:rerun-if-changed=assets/kryonweb.manifest");

    if cfg!(target_os = "windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/kryonweb.ico", "1");
        res.set_manifest_file("assets/kryonweb.manifest");
        res.set("ProductName", "KryonWeb");
        res.set("FileDescription", "KryonWeb — Fast & Secure Web Browser");
        res.set("OriginalFilename", "KryonWeb.exe");
        res.set("LegalCopyright", "Copyright (c) 2026 Aozora Kenzu / AKZ Team");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resources: {err}");
        }
    }
}

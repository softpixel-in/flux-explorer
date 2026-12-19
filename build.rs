// Windows: embed the app icon (resource #1, which GPUI also uses for the window
// and taskbar) and version info into flux.exe.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/windows/flux.ico");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon/windows/flux.ico")
                .set("ProductName", "Flux")
                .set("FileDescription", "Flux file explorer")
                .set("CompanyName", "softpixel")
                .set("LegalCopyright", "MIT License");
            res.compile().expect("embedding Windows resources");
        }
    }
}

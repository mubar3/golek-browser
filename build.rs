fn main() {
    println!("cargo:rerun-if-changed=assets/golek.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/golek.ico");
        res.set("ProductName", "Golek Browser");
        res.set(
            "FileDescription",
            "Golek Browser - Ultra-fast, privacy-first native desktop web browser",
        );
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon resource: {}", e);
        }
    }
}

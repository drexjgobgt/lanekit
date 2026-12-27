//! Puts the icon and the version into lanekit.exe.
fn main() {
    println!("cargo:rerun-if-changed=assets/lanekit.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/lanekit.ico").set("ProductName", "LaneKit").set("FileDescription", "LaneKit").set("LegalCopyright", "MIT License");
        if let Err(e) = r.compile() {
            println!("cargo:warning=no icon in the exe: {e}");
        }
    }
}

//! Puts the icon and the version into lanekit.exe, and asks for the newer heap of Windows.

/// It leaves less room empty between what is in use, and gives more of it back.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <heapType xmlns="http://schemas.microsoft.com/SMI/2020/WindowsSettings">SegmentHeap</heapType>
  </windowsSettings></application>
</assembly>"#;

fn main() {
    println!("cargo:rerun-if-changed=assets/lanekit.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/lanekit.ico").set("ProductName", "LaneKit").set("FileDescription", "LaneKit").set("LegalCopyright", "MIT License").set_manifest(MANIFEST);
        if let Err(e) = r.compile() {
            println!("cargo:warning=no icon in the exe: {e}");
        }
    }
}

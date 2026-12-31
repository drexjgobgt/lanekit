//! Puts the icon and the version into lanekit.exe, asks for the newer heap of Windows, and says
//! that it knows Windows 10 and 11: only then may a window inside another one be see-through.

/// It leaves less room empty between what is in use, and gives more of it back.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <heapType xmlns="http://schemas.microsoft.com/SMI/2020/WindowsSettings">SegmentHeap</heapType>
  </windowsSettings></application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
</assembly>"#;

fn main() {
    println!("cargo:rerun-if-changed=assets/lanekit.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // only the living wallpaper needs these: not in memory without it, and Windows N has no mf*.dll
        for dll in ["mfplat", "mfreadwrite", "d3d11", "d2d1"] {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}.dll");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/lanekit.ico").set("ProductName", "LaneKit").set("FileDescription", "LaneKit").set("LegalCopyright", "MIT License").set_manifest(MANIFEST);
        if let Err(e) = r.compile() {
            println!("cargo:warning=no icon in the exe: {e}");
        }
    }
}

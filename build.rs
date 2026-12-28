fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/mac");
        cc::Build::new()
            .files(["src/mac/App.m", "src/mac/Reader.m", "src/mac/PDFReader.m"])
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .flag("-mmacosx-version-min=12.0")
            .compile("allmedia_ui");
        for framework in ["AppKit", "Foundation", "AVKit", "AVFoundation", "CoreMedia", "PDFKit"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        println!("cargo:rustc-link-lib=archive");
    }
}

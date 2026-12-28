fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src");
        println!("cargo:rerun-if-changed=build.rs");
        println!("cargo:rerun-if-changed=Cargo.toml");
        println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
        let epoch = match std::env::var("SOURCE_DATE_EPOCH") {
            Ok(value) => value.parse::<u64>().expect("invalid SOURCE_DATE_EPOCH"),
            Err(_) => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        };
        cc::Build::new()
            .define("AM_BUILD_EPOCH", epoch.to_string().as_str())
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

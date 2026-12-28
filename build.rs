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
        println!("cargo:rerun-if-env-changed=AM_KOKORO");
        let mut build = cc::Build::new();
        if std::env::var("AM_KOKORO").as_deref() == Ok("1") {
            println!("cargo:rerun-if-changed=plugins/speech");
            let lib = std::fs::canonicalize(".local/speech/sherpa-onnx-v1.13.8-osx-universal2-shared-lib/lib").expect("Run python3 plugins/speech/prepare.py mac first");
            println!("cargo:rustc-link-search=native={}", lib.display());
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
            println!("cargo:rustc-link-lib=dylib=sherpa-onnx-c-api");
            cc::Build::new().include(".local/speech").file("plugins/speech/kokoro.c").compile("kokoro");
            build.define("AM_KOKORO", "1").include("plugins/speech").file("plugins/speech/Narrator.m");
        }
        build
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

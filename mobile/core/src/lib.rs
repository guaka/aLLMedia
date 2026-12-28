#[path = "../../../src/media.rs"]
mod media;
#[path = "../../../src/guide.rs"]
#[allow(dead_code)]
mod guide;

mod bridge;
mod epub;
mod progress;
#[cfg(feature = "kokoro")]
mod voices;
use std::path::Path;

fn request(op: &str, value: &str, query: &str) -> String {
    std::panic::catch_unwind(|| match op {
        "help" => guide::mobile(value, query),
        "prompt" if !query.contains("<|") && query.len() <= 640 => format!(
            "<|im_start|>system\nYou are aLLMedia's offline phone assistant. Answer briefly in the user's language. Never claim to perform actions. Use these app facts: {}<|im_end|>\n<|im_start|>user\n{query} /no_think<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n", guide::mobile(value,query)),
        #[cfg(feature = "assistant")]
        "installModel" => {
            use sha2::{Digest,Sha256};
            let valid = std::fs::File::open(value).ok().is_some_and(|mut f| {
                let mut sha = Sha256::new();
                std::io::copy(&mut f, &mut sha).is_ok() && format!("{:x}",sha.finalize()) == "ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a"
            });
            if valid && std::fs::rename(value, query).is_ok() { "Model installed".into() }
            else { "Choose the verified Qwen3-0.6B-Q4_K_M.gguf file from Unsloth.".into() }
        }
        #[cfg(feature = "kokoro")]
        "installVoice" => voices::install(Path::new(value), Path::new(query))
            .unwrap_or("Invalid voice pack or insufficient space").into(),
        "categories" => serde_json::json!([
            ["All", ""],
            ["Books", "book"],
            ["Films", "movie"],
            ["TV", "series"],
            ["Music", "music"]
        ])
        .to_string(),
        "resume" => progress::load(Path::new(value))
            .unwrap_or_default()
            .to_string(),
        "save" => progress::save(Path::new(value), query)
            .map(|_| "yes".into())
            .unwrap_or_default(),
        "kind" if !value.starts_with('.') && !value.contains(['/', '\\', '\0']) => {
            media::classify(Path::new(value), "any")
                .unwrap_or_default()
                .into()
        }
        "match" => {
            let title = value.to_lowercase();
            if media::words(query).iter().all(|word| title.contains(word)) {
                "yes".into()
            } else {
                String::new()
            }
        }
        "epub" => epub::read(value).unwrap_or_default(),
        _ => String::new(),
    })
    .unwrap_or_default()
}

#[test]
fn library() {
    for (name, kind) in [
        ("Film.MOV", "movie"),
        ("Show.S03E01.mp4", "series"),
        ("Book.epub", "book"),
        ("Song.flac", "music"),
        ("../x.mp3", ""),
        (".part.mp3", ""),
        ("x.exe", ""),
    ] {
        assert_eq!(request("kind", name, ""), kind);
    }
    assert_eq!(request("match", "Björk – Live", "live BJÖ"), "yes");
    assert_eq!(request("match", "Live", "live studio"), "");
    assert_eq!(request("epub", "missing", ""), "");
}

#[test]
fn reading_order_and_inline_text() {
    use std::{fs::File, io::Write};
    let path = std::env::temp_dir().join(format!("allmedia-{}.epub", std::process::id()));
    let mut zip = zip::ZipWriter::new(File::create_new(&path).unwrap());
    for (name, xml) in [
        (
            "META-INF/container.xml",
            r#"<container><rootfile full-path="Book/content.opf"/></container>"#,
        ),
        (
            "Book/content.opf",
            r#"<package><manifest><item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/></manifest><spine><itemref idref="b"/><itemref idref="a"/></spine></package>"#,
        ),
        ("Book/a.xhtml", "<html><body><p>The end.</p></body></html>"),
        (
            "Book/b.xhtml",
            "<html><body><h1>Chapter 1</h1><p>Hello <i>world</i>!</p></body></html>",
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    drop(zip.finish().unwrap());
    let result = request("epub", path.to_str().unwrap(), "");
    std::fs::remove_file(path).unwrap();
    assert_eq!(result, r#"["Chapter 1","Hello world!","The end."]"#);
}

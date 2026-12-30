#![cfg(unix)]

use media_finder::Library;
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let mut nonce = [0; 16];
        getrandom::getrandom(&mut nonce).unwrap();
        let path =
            std::env::temp_dir().join(format!("allmedia-{:032x}", u128::from_ne_bytes(nonce)));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, data).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn items(library: &Library, kind: &str, text: &str) -> Vec<Value> {
    let query = json!({"kind": kind, "q": text, "ai": false});
    let result = library.query(&query.to_string()).unwrap();
    result["items"].as_array().unwrap().clone()
}

#[test]
fn local_browse_pages_and_validates_streams() {
    use std::io::Read;
    let dir = Folder::new();
    let mut index = Library::local_index();
    for i in 0..101 {
        dir.write(&format!("Track{i:03}.mp3"), b"ID3.........");
    }
    dir.write("Novel.epub", b"PK\x03\x04........");
    dir.write("Paper.pdf", b"%PDF-1.7....");
    dir.write("Invalid.pdf", b"............");
    index.add_paths(&[dir.0.clone()], "any").unwrap();
    assert!(index.browse("unknown", "", 0).is_none());
    assert!(index.browse("any", "\n", 0).is_none());
    assert!(index.browse("any", &"x".repeat(321), 0).is_none());
    let page = index.browse("music", "Track", 0).unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 100);
    assert_eq!(page["more"], true);
    let last = index.browse("music", "Track", 100).unwrap();
    assert_eq!(last["items"].as_array().unwrap().len(), 1);
    assert_eq!(last["more"], false);
    assert!(last["items"][0]["title"]
        .as_str()
        .unwrap()
        .contains("Track100"));
    let cap = |term| {
        index.browse("any", term, 0).unwrap()["items"][0]["media"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    for (term, expected, bytes) in [
        ("Track100", "audio/mpeg", b"ID3........."),
        ("Novel", "application/epub+zip", b"PK\x03\x04........"),
        ("Paper", "application/pdf", b"%PDF-1.7...."),
    ] {
        let (mut file, mime, size) = index.stream(&cap(term)).unwrap();
        assert_eq!((mime, size), (expected, 12));
        let mut content = Vec::new();
        file.read_to_end(&mut content).unwrap();
        assert_eq!(&content, bytes);
    }
    assert!(index.stream(&cap("Invalid")).is_none());
    assert!(index.stream("Paper.pdf").is_none());
}

#[test]
fn startup_folders_and_screen_filter() {
    let dir = Folder::new();
    let file = dir.write("movies/Blue.mp4", b"0000ftypisom");
    dir.write("shows/Blue.mkv", b"\x1a\x45\xdf\xa3........");
    let audio = dir.write("Blue.mp3", b"ID3.........");
    for arg in [
        "bad".to_string(),
        format!("any={}", dir.0.display()),
        format!("movie={}", file.display()),
    ] {
        assert!(Library::load(vec![arg]).is_err());
    }
    let mut lib = Library::load(vec![
        format!("movie={}/movies", dir.0.display()),
        format!("series={}/shows", dir.0.display()),
    ])
    .unwrap();
    assert!(lib.add_audio(&audio).is_some());
    assert!(lib
        .add_audio(&dir.write("wrong.wav", b"ID3........."))
        .is_none());
    assert!(lib.query(&"x".repeat(1025)).is_none());
    let mut plan = media_finder::conversation::Plan::parse("Blue", None);
    plan.kind = "screen".into();
    let result = lib.find(&plan);
    assert_eq!(result["items"].as_array().unwrap().len(), 2);
    assert_eq!(result["items"][0]["kind"], "movie");
    assert_eq!(result["items"][1]["kind"], "series");
}

#[test]
fn media_extensions_must_match_their_headers() {
    use media_finder::{valid_media_header, valid_media_name};
    for (name, header) in [
        ("a.ogg", b"OggS........"),
        ("a.M4A", b"0000ftypM4A "),
        ("a.webm", b"\x1a\x45\xdf\xa3........"),
        ("a.mp3", b"\xff\xe0.........."),
    ] {
        assert!(valid_media_header(name, header));
        assert!(!valid_media_header("other.wav", header));
    }
    assert!(!valid_media_header("missing", b"ID3........."));
    assert!(!valid_media_header("a.mp3", b"............"));
    for name in ["missing", "   .mp3", "x\u{202e}.mp3"] {
        assert!(!valid_media_name("music", name));
    }
}

#[test]
fn overlapping_drops_classify_files_once_and_keep_their_ids() {
    let folder = Folder::new();
    let song = folder.write("Artist/Album/Blue_Sky.FLAC", b"");
    folder.write("Show/Season_02/Pilot.mkv", b"");
    folder.write("Finale.S01E09.MP4", b"");
    folder.write("Feature.mov", b"");
    folder.write("Book.epub", b"");
    folder.write(".hidden/Other.mkv", b"");
    folder.write("Feature.srt", b"");

    let mut library = Library::load(vec![]).unwrap();
    let paths = [folder.0.clone(), song];
    assert_eq!(library.add_paths(&paths, "any").unwrap(), 5);
    let before = items(&library, "any", "");
    assert_eq!(before.len(), 5);
    let tracks = items(&library, "music", "sky ARTIST blue");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0]["detail"], "FLAC");
    assert_eq!(items(&library, "series", "").len(), 2);
    assert_eq!(items(&library, "movie", "")[0]["title"], "Feature");
    assert_eq!(items(&library, "book", "")[0]["title"], "Book");

    assert_eq!(library.add_paths(&paths, "any").unwrap(), 0);
    assert_eq!(items(&library, "any", ""), before);
}

#[test]
fn failed_drop_rolls_back_only_the_new_batch_and_can_be_retried() {
    let folder = Folder::new();
    let mut library = Library::load(vec![]).unwrap();
    let original = folder.write("Original.pdf", b"");
    library.add_paths(&[original], "book").unwrap();
    let before = items(&library, "book", "");
    let paths = [folder.write("First.pdf", b""), folder.0.join("Second.pdf")];

    assert!(library.add_paths(&paths, "book").is_err());
    assert_eq!(items(&library, "book", ""), before);
    folder.write("Second.pdf", b"");
    assert_eq!(library.add_paths(&paths, "book").unwrap(), 2);
    assert_eq!(items(&library, "book", "").len(), 3);
}

#[test]
fn playback_and_copy_recheck_the_header_and_file_identity() {
    let folder = Folder::new();
    let wav = b"RIFF\x24\0\0\0WAVE";
    let path = folder.write("Track.wav", wav);
    let mut library = Library::load(vec![]).unwrap();
    library
        .add_paths(std::slice::from_ref(&path), "music")
        .unwrap();
    let rows = items(&library, "music", "track");
    let id = rows[0]["media"].as_str().unwrap();
    assert_eq!(library.playback_path(id).as_deref(), path.to_str());
    assert!(library.copy_source(id).is_some());

    // Keep the inode but change the content to another recognized format.
    fs::write(&path, b"fLaC12345678").unwrap();
    assert!(library.playback_path(id).is_none());
    assert!(library.copy_source(id).is_none());

    // Restore a valid header on a different inode at the same path.
    let replacement = folder.write("Replacement.wav", wav);
    fs::rename(replacement, &path).unwrap();
    assert!(library.playback_path(id).is_none());
    assert!(library.copy_source(id).is_none());
}

#[test]
fn reader_checks_format_and_rechecks_size_after_indexing() {
    let folder = Folder::new();
    let bytes: &[u8] = b"PK\x03\x04book data";
    let epub = folder.write("Novel.EPUB", bytes);
    let pdf = folder.write("Other.pdf", bytes);
    let mut library = Library::load(vec![]).unwrap();
    library
        .add_paths(&[epub.clone(), pdf.clone()], "book")
        .unwrap();
    let novels = items(&library, "book", "Novel");
    let other = items(&library, "book", "Other");
    let id = novels[0]["media"].as_str().unwrap();
    assert_eq!(library.epub(id).unwrap(), bytes);
    let pdf_id = other[0]["media"].as_str().unwrap();
    assert!(library.epub(pdf_id).is_none());
    assert!(library.pdf(id).is_none());
    assert!(library.pdf(pdf_id).is_none());
    fs::write(pdf, b"%PDF-1.7").unwrap();
    assert_eq!(library.pdf(pdf_id).unwrap(), b"%PDF-1.7");

    fs::File::options()
        .write(true)
        .open(epub)
        .unwrap()
        .set_len(32 * 1024 * 1024 + 1)
        .unwrap();
    assert!(library.epub(id).is_none());
}

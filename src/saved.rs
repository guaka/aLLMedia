//! Persist user-selected media. A completed directory contains one regular file.
//! Its stable content ID is independent of each session's playback capability.
use media_finder::{valid_media_header, valid_media_name, Library};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const LIMIT: u64 = 16 * 1024 * 1024 * 1024;
const KINDS: [&str; 3] = ["music", "movie", "series"];

fn root() -> Option<PathBuf> {
    Some(crate::storage::data_root()?.join("Media"))
}
fn directory(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_dir())
}
fn register(library: &Mutex<Library>, kind: &str, dir: &Path) -> Option<Value> {
    let id = dir.file_name()?.to_str()?;
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) || !directory(dir) {
        return None;
    }
    let mut entries = fs::read_dir(dir).ok()?;
    let path = entries.next()?.ok()?.path();
    if entries.next().is_some() || path.symlink_metadata().ok()?.len() > LIMIT {
        return None;
    }
    library.lock().ok()?.add_saved(&path, kind, id)
}
fn listing(library: &Mutex<Library>, base: &Path) -> Value {
    let mut rows = Vec::new();
    if directory(base) {
        for kind in KINDS {
            let parent = base.join(kind);
            if !directory(&parent) {
                continue;
            }
            for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
                if let Some(item) = register(library, kind, &entry.path()) {
                    rows.push(item)
                }
            }
        }
    }
    rows.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str()));
    Value::Array(rows)
}
pub fn list(library: &Mutex<Library>) -> Value {
    root().map_or_else(|| Value::Array(Vec::new()), |base| listing(library, &base))
}
pub fn copy(library: &Mutex<Library>, cap: &str) -> Option<Value> {
    let (file, name, kind, size) = library.lock().ok()?.copy_source(cap)?;
    save(library, &kind, &name, size, file)
}
pub fn save(
    library: &Mutex<Library>,
    kind: &str,
    name: &str,
    size: u64,
    input: impl Read,
) -> Option<Value> {
    store(library, &root()?, kind, name, size, input)
}
fn store(
    library: &Mutex<Library>,
    base: &Path,
    kind: &str,
    name: &str,
    size: u64,
    mut input: impl Read,
) -> Option<Value> {
    if !(12..=LIMIT).contains(&size) || !valid_media_name(kind, name) {
        return None;
    }
    let mut header = [0; 12];
    input.read_exact(&mut header).ok()?;
    if !valid_media_header(name, &header) {
        return None;
    }
    fs::create_dir_all(base).ok()?;
    if !directory(base) {
        return None;
    }
    let parent = base.join(kind);
    fs::create_dir_all(&parent).ok()?;
    if !directory(&parent) {
        return None;
    }
    let mut nonce = [0u8; 16];
    getrandom::getrandom(&mut nonce).ok()?;
    let stage = parent.join(format!(".{:032x}", u128::from_ne_bytes(nonce)));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&stage).ok()?;
    let published = (|| {
        let mut output = fs::File::create_new(stage.join(name)).ok()?;
        let mut hash = Sha256::new();
        hash.update(kind.as_bytes());
        let mut stream = header.as_slice().chain(input).take(size + 1);
        let mut buffer = [0; 64 * 1024];
        let mut total = 0;
        loop {
            let n = stream.read(&mut buffer).ok()?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > size {
                return None;
            }
            output.write_all(&buffer[..n]).ok()?;
            hash.update(&buffer[..n]);
        }
        if total != size {
            return None;
        }
        output.sync_all().ok()?;
        drop(output);
        let dir = parent.join(format!("{:x}", hash.finalize()));
        // A populated directory cannot be replaced by rename. Concurrent
        // uploads of the same content therefore resolve to the first copy.
        if !dir.exists() && fs::rename(&stage, &dir).is_err() && !directory(&dir) {
            return None;
        }
        register(library, kind, &dir)
    })();
    let _ = fs::remove_dir_all(&stage);
    published
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    const WAV: &[u8] = b"RIFF\x24\0\0\0WAVEfmt audio test payload";
    const MP4: &[u8] = b"\0\0\0\x18ftypisomvideo test payload";
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn temp() -> Temp {
        let mut bytes = [0; 16];
        getrandom::getrandom(&mut bytes).unwrap();
        let base =
            std::env::temp_dir().join(format!("allmedia-{:032x}", u128::from_ne_bytes(bytes)));
        fs::create_dir(&base).unwrap();
        Temp(base)
    }
    fn session() -> Mutex<Library> {
        Mutex::new(Library::load(vec![]).unwrap())
    }
    #[test]
    fn refuses_redirected_storage_and_ambiguous_saved_entries() {
        let base = temp();
        let lib = session();
        let upload = |root: &Path| store(&lib, root, "music", "Blue.wav", WAV.len() as u64, WAV);
        let root = base.0.join("root");
        let other = base.0.join("other");
        fs::create_dir(&other).unwrap();
        symlink(&other, &root).unwrap();
        assert!(upload(&root).is_none());
        fs::remove_file(&root).unwrap();
        fs::create_dir(&root).unwrap();
        symlink(&other, root.join("music")).unwrap();
        assert!(upload(&root).is_none());
        assert_eq!(fs::read_dir(&other).unwrap().count(), 0);
        fs::remove_file(root.join("music")).unwrap();
        // A dangling destination link looks absent but cannot be replaced
        // by a directory. Failed publication must clean up the staged file.
        fs::create_dir(root.join("music")).unwrap();
        let id = Sha256::new().chain_update(b"music").chain_update(WAV).finalize();
        let link = root.join("music").join(format!("{id:x}"));
        symlink(other.join("missing"), &link).unwrap();
        assert!(upload(&root).is_none());
        assert!(link.is_symlink());
        assert_eq!(fs::read_dir(root.join("music")).unwrap().count(), 1);
        fs::remove_file(link).unwrap();
        let saved = upload(&root).unwrap();
        let dir = root.join("music").join(saved["uid"].as_str().unwrap());
        fs::write(dir.join("extra.wav"), WAV).unwrap();
        fs::create_dir(root.join("music/invalid")).unwrap();
        assert_eq!(listing(&lib, &root), serde_json::json!([]));
    }

    #[test]
    fn persisted_media_reopens_with_new_capability() {
        let base = temp();
        let first = session();
        let item = store(
            &first,
            &base.0,
            "music",
            "Artist — Track.wav",
            WAV.len() as u64,
            WAV,
        )
        .unwrap();
        assert_eq!(item["saved"], true);
        assert_eq!(item["uid"].as_str().unwrap().len(), 64);
        let same = store(
            &first,
            &base.0,
            "music",
            "renamed.wav",
            WAV.len() as u64,
            WAV,
        )
        .unwrap();
        assert_eq!(item, same);
        let second = session();
        let rows = listing(&second, &base.0);
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert_eq!(rows[0]["uid"], item["uid"]);
        assert_ne!(rows[0]["media"], item["media"]);
        let lib = second.lock().unwrap();
        assert!(lib.media(item["media"].as_str().unwrap()).is_none());
        let (mut file, name, kind, size) =
            lib.copy_source(rows[0]["media"].as_str().unwrap()).unwrap();
        assert_eq!(name, "Artist — Track.wav");
        assert_eq!(kind, "music");
        assert_eq!(size, WAV.len() as u64);
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, WAV);
        assert_eq!(
            lib.query(r#"{"kind":"music","q":"Artist — Track","ai":false}"#)
                .unwrap()["items"],
            serde_json::json!([])
        );
    }
    #[test]
    fn checked_video_copy_and_conflicting_names() {
        let base = temp();
        let lib = session();
        let source = base.0.join("episode.mp4");
        fs::write(&source, MP4).unwrap();
        let item = lib.lock().unwrap().add_media(&source, "series").unwrap();
        let (input, name, kind, size) = lib
            .lock()
            .unwrap()
            .copy_source(item["media"].as_str().unwrap())
            .unwrap();
        let saved = store(&lib, &base.0, &kind, &name, size, input).unwrap();
        fs::remove_file(source).unwrap();
        let other = store(&lib, &base.0, &kind, &name, size + 1, MP4.chain(&b"2"[..])).unwrap();
        assert_ne!(saved["uid"], other["uid"]);
        assert_eq!(listing(&lib, &base.0).as_array().unwrap().len(), 2);
        let path = base
            .0
            .join(kind)
            .join(saved["uid"].as_str().unwrap())
            .join(name);
        assert_eq!(fs::read(&path).unwrap(), MP4);
        fs::remove_file(&path).unwrap();
        symlink("/dev/null", &path).unwrap();
        assert!(lib
            .lock()
            .unwrap()
            .media(saved["media"].as_str().unwrap())
            .is_none());
        assert_eq!(listing(&lib, &base.0).as_array().unwrap().len(), 1);
    }
    #[test]
    fn bad_uploads_leave_no_files() {
        let base = temp();
        let lib = session();
        let size = WAV.len() as u64;
        for name in [
            "../bad.wav",
            "/bad.wav",
            "dir/bad.wav",
            "bad\\name.wav",
            ".hidden.wav",
            "bad.mp3",
            "evil.exe",
            "evil\u{202e}.wav",
        ] {
            assert!(store(&lib, &base.0, "music", name, size, WAV).is_none());
        }
        for kind in ["movie", "series", "../music", "book"] {
            assert!(store(&lib, &base.0, kind, "song.wav", size, WAV).is_none());
        }
        for bad in [0, size - 1, size + 1, LIMIT + 1] {
            assert!(store(&lib, &base.0, "music", "song.wav", bad, WAV).is_none());
        }
        assert_eq!(fs::read_dir(base.0.join("music")).unwrap().count(), 0);
        assert!(listing(&lib, &base.0).as_array().unwrap().is_empty());
    }
}

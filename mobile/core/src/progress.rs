//! Private, disposable checkpoints. EPUB positions are paragraph indices;
//! audio/video positions are milliseconds. Zero means start over.
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Mutex,
};

static WRITER: Mutex<()> = Mutex::new(());

fn checkpoint(path: &Path) -> Option<PathBuf> {
    Some(path.parent()?.join(".progress").join(path.file_name()?))
}

fn identity(path: &Path) -> Option<[u64; 4]> {
    let m = path.symlink_metadata().ok()?;
    m.is_file()
        .then(|| [m.ino(), m.len(), m.mtime() as u64, m.mtime_nsec() as u64])
}

pub fn load(path: &Path) -> Option<u64> {
    let data = fs::read(checkpoint(path)?).ok()?;
    let (id, position): ([u64; 4], u64) = serde_json::from_slice(&data).ok()?;
    (id == identity(path)?).then_some(position)
}

pub fn save(path: &Path, input: &str) -> Option<()> {
    let position: u64 = input.parse().ok()?;
    let _guard = WRITER.lock().ok()?;
    let dest = checkpoint(path)?;
    if position == 0 {
        return match fs::remove_file(dest) {
            Ok(()) => Some(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Some(()),
            _ => None,
        };
    }
    let data = serde_json::to_vec(&(identity(path)?, position)).ok()?;
    let dir = dest.parent()?;
    fs::create_dir_all(dir).ok()?;
    let temp = dir.join(".pending");
    fs::write(&temp, data).ok()?;
    fs::rename(temp, dest).ok()
}

#[test]
fn checkpoints_survive_reopen_but_not_replacement_or_corruption() {
    let dir = std::env::temp_dir().join(format!("resume-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("book.epub");
    fs::write(&path, "original").unwrap();
    assert_eq!(load(&path), None);
    save(&path, "12").unwrap();
    assert!(save(&path, "-1").is_none());
    assert_eq!(load(&path), Some(12));
    fs::write(&path, "new").unwrap();
    assert_eq!(load(&path), None);
    save(&path, "4").unwrap();
    fs::write(checkpoint(&path).unwrap(), "bad").unwrap();
    assert_eq!(load(&path), None);
    save(&path, "0").unwrap();
    assert!(!checkpoint(&path).unwrap().exists());
    fs::remove_dir_all(dir).unwrap();
}

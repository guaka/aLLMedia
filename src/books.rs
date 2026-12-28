use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const LIMIT: u64 = 32 * 1024 * 1024;

fn valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 9
        && !id.starts_with('0')
        && id.bytes().all(|c| c.is_ascii_digit())
}
fn root() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    if !home.is_absolute() {
        return None;
    }
    Some(home.join(if cfg!(target_os = "macos") {
        "Library/Application Support/aLLMedia/Books"
    } else {
        ".local/share/aLLMedia/Books"
    }))
}
fn entry(base: &Path, id: &str) -> Option<Value> {
    if !valid(id) {
        return None;
    }
    let dir = base.join(id);
    if !dir.symlink_metadata().ok()?.is_dir()
        || !dir.join("book.epub").symlink_metadata().ok()?.is_file()
    {
        return None;
    }
    let mut title = String::new();
    fs::File::open(dir.join("title"))
        .ok()?
        .take(801)
        .read_to_string(&mut title)
        .ok()?;
    if title.len() > 800 {
        return None;
    }
    Some(json!({"pg":id,"kind":"book","title":title,"detail":"EPUB · Project Gutenberg · Saved"}))
}
fn epub(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
        && bytes.get(30..58) == Some(b"mimetypeapplication/epub+zip")
        && bytes.windows(22).any(|s| s == b"META-INF/container.xml")
        && bytes.len() >= 80
        && bytes[bytes.len() - 22..].starts_with(b"PK\x05\x06")
}
fn download(id: &str) -> Option<Vec<u8>> {
    if !valid(id) {
        return None;
    }
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--proto",
            "=https",
            "--max-time",
            "40",
            "--max-filesize",
            &LIMIT.to_string(),
            "--fail",
            "--silent",
            &format!("https://www.gutenberg.org/cache/epub/{id}/pg{id}-images-3.epub"),
        ])
        .env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut data = Vec::new();
    let read = child.stdout.take()?.take(LIMIT + 1).read_to_end(&mut data);
    if !child.wait().ok()?.success() || read.is_err() || data.len() as u64 > LIMIT || !epub(&data) {
        return None;
    }
    Some(data)
}
fn save(base: &Path, id: &str, title: &str) -> Option<Value> {
    if !valid(id) || title.is_empty() || title.len() > 800 || title.chars().any(char::is_control) {
        return None;
    }
    if let Some(item) = entry(base, id) {
        return Some(item);
    }
    let data = download(id)?;
    fs::create_dir_all(base).ok()?;
    let mut nonce = [0u8; 8];
    getrandom::getrandom(&mut nonce).ok()?;
    let stage = base.join(format!(".{:x}", u64::from_ne_bytes(nonce)));
    fs::create_dir(&stage).ok()?;
    let result = fs::write(stage.join("book.epub"), data)
        .and_then(|_| fs::write(stage.join("title"), title))
        .and_then(|_| fs::rename(&stage, base.join(id)));
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    entry(base, id)
}
pub fn handle(route: &str, body: &str) -> Option<Value> {
    let base = root()?;
    let input: Value = serde_json::from_str(body).ok()?;
    if route == "/books" {
        let rows: Vec<_> = fs::read_dir(&base)
            .into_iter()
            .flatten()
            .filter_map(|row| entry(&base, row.ok()?.file_name().to_str()?))
            .collect();
        return Some(Value::Array(rows));
    }
    let id = input["pg"].as_str()?;
    if route == "/download" {
        return save(&base, id, input["title"].as_str()?.trim());
    }
    None
}
pub fn read(body: &str) -> Option<Vec<u8>> {
    let base = root()?;
    let id = serde_json::from_str::<String>(body).ok()?;
    entry(&base, &id)?;
    let mut bytes = Vec::new();
    fs::File::open(base.join(id).join("book.epub"))
        .ok()?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= LIMIT && epub(&bytes)).then_some(bytes)
}
pub fn position(body: &str) -> Option<Value> {
    let input: Value = serde_json::from_str(body).ok()?;
    let key = input["key"].as_str()?;
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let base = root()?;
    fs::create_dir_all(&base).ok()?;
    let db = rusqlite::Connection::open(base.join("reading.sqlite")).ok()?;
    db.execute(
        "CREATE TABLE IF NOT EXISTS progress (id TEXT PRIMARY KEY, position TEXT NOT NULL)",
        [],
    )
    .ok()?;
    if let Some(pos) = input.get("position") {
        if let Some(seconds) = pos.get("seconds") {
            if !(0.0..=604800.0).contains(&seconds.as_f64()?) {
                return None;
            }
        } else if pos["index"].as_u64()? > 5000
            || !(0.0..=1.0).contains(&pos["fraction"].as_f64()?)
            || !(16..=30).contains(&pos["font"].as_u64()?)
            || !matches!(pos["theme"].as_str()?, "Paper" | "Night" | "Sepia")
        {
            return None;
        }
        db.execute(
            "INSERT OR REPLACE INTO progress VALUES (?1,?2)",
            [key, &pos.to_string()],
        )
        .ok()?;
        return Some(json!(true));
    }
    use rusqlite::OptionalExtension;
    let value: Option<String> = db
        .query_row("SELECT position FROM progress WHERE id=?1", [key], |row| {
            row.get(0)
        })
        .optional()
        .ok()?;
    serde_json::from_str(value.as_deref().unwrap_or("null")).ok()
}
#[test]
fn rejects_invalid_input() {
    for id in ["", "../1", "0", "0001", "1?a", "1234567890"] {
        assert!(!valid(id))
    }
    assert!(valid("84"));
    assert!(!epub(b"<html>Error</html>"));
    assert!(!epub(b"PK\x03\x04"));
}

pub use inference::setup_if_missing;
mod inference;
use inference::{words, Kind, Search};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::{fs, path::Path};

const EXAMPLES: &str = include_str!("examples.txt");

pub fn valid_media_name(kind: &str, name: &str) -> bool {
    if name.len() > 255
        || name.starts_with('.')
        || name.contains(['/', '\\', ':'])
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return false;
    }
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    if stem.trim().is_empty() {
        return false;
    }
    matches!(
        (kind, ext.to_ascii_lowercase().as_str()),
        ("music", "wav" | "mp3" | "m4a" | "ogg" | "flac")
            | ("movie" | "series", "mp4" | "webm" | "mov" | "m4v" | "mkv")
    )
}
fn matches_media(ext: &str, mime: &str) -> bool {
    matches!(
        (ext, mime),
        ("wav", "audio/wav")
            | ("mp3", "audio/mpeg")
            | ("m4a", "audio/mp4" | "video/mp4")
            | ("flac", "audio/flac")
            | ("ogg", "audio/ogg")
            | ("mp4" | "mov" | "m4v", "video/mp4")
            | ("mkv" | "webm", "video/webm")
    )
}
pub fn valid_media_header(name: &str, data: &[u8; 12]) -> bool {
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    media_mime(data).is_some_and(|mime| matches_media(&ext.to_ascii_lowercase(), mime))
}
fn media_mime(data: &[u8; 12]) -> Option<&'static str> {
    let mime = if data.starts_with(b"ID3") || matches!(data.as_slice(), [255, 224..=255, ..]) {
        "audio/mpeg"
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WAVE") {
        "audio/wav"
    } else if data.starts_with(b"fLaC") {
        "audio/flac"
    } else if data.starts_with(b"OggS") {
        "audio/ogg"
    } else if data.get(4..8) == Some(b"ftyp") {
        if data.get(8..11) == Some(b"M4A") {
            "audio/mp4"
        } else {
            "video/mp4"
        }
    } else if data.starts_with(&[26, 69, 223, 163]) {
        "video/webm"
    } else {
        return None;
    };
    Some(mime)
}
fn catalog() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE media(kind TEXT,title TEXT,detail TEXT);CREATE TABLE playable(id INTEGER PRIMARY KEY,path TEXT,dev INTEGER,ino INTEGER,cap TEXT UNIQUE);CREATE TABLE saved(id INTEGER PRIMARY KEY, uid TEXT UNIQUE)")
        .unwrap();
    db
}
fn scan(
    db: &Connection,
    dir: &Path,
    kind: &str,
    depth: u8,
    budget: &mut usize,
) -> std::io::Result<()> {
    if depth == 0 {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        if *budget == 0 {
            return Err(std::io::Error::other(
                "Library limit of 50,000 entries reached",
            ));
        }
        *budget -= 1;
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
            || name.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            continue;
        }
        let ty = entry.file_type()?;
        if ty.is_dir() {
            scan(db, &path, kind, depth - 1, budget)?;
            continue;
        }
        if !ty.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let allowed = match kind {
            "book" => &["epub", "pdf"][..],
            "music" => &["flac", "mp3", "ogg", "wav", "m4a"],
            "movie" | "series" => &["mp4", "mkv", "webm", "m4v"],
            _ => &[],
        };
        if allowed.contains(&ext.as_str()) {
            let title = path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .replace(['_', '.'], " ");
            let title = if kind == "music" {
                let folder = dir.file_name().unwrap_or_default().to_string_lossy();
                let artist = if depth < 23 {
                    dir.parent()
                        .and_then(Path::file_name)
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                } else {
                    String::new()
                };
                format!("{artist} {folder} · {title}").trim().to_string()
            } else {
                title
            };
            db.execute(
                "INSERT INTO media VALUES (?,?,?)",
                params![kind, title, ext.to_uppercase()],
            )
            .unwrap();
            #[cfg(unix)]
            if matches!(kind, "music" | "movie" | "series") {
                let meta = entry.metadata()?;
                let mut key = [0u8; 24];
                getrandom::getrandom(&mut key).map_err(std::io::Error::other)?;
                let cap: String = key.iter().map(|b| format!("{b:02x}")).collect();
                if let Some(file) = path.to_str() {
                    db.execute(
                        "INSERT INTO playable VALUES(?,?,?,?,?)",
                        params![
                            db.last_insert_rowid(),
                            file,
                            meta.dev() as i64,
                            meta.ino() as i64,
                            cap
                        ],
                    )
                    .unwrap();
                }
            }
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    q: String,
    ai: bool,
    kind: Kind,
}
fn results(db: &Connection, kind: Kind, title: &str) -> Vec<Value> {
    let k = serde_json::to_value(kind).unwrap();
    let tokens = words(title);
    let mut stmt=db.prepare("SELECT kind,title,detail,playable.cap FROM media LEFT JOIN playable ON media.rowid=playable.id WHERE (?1='any' OR kind=?1) AND media.rowid NOT IN (SELECT id FROM saved) ORDER BY title COLLATE NOCASE").unwrap();
    let rows = stmt
        .query_map([k.as_str().unwrap()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .unwrap();
    rows.flatten()
        .filter(|(_, t, d,_)| {
            let text = format!("{t} {d}").to_lowercase();
            tokens.iter().all(|w| text.contains(w))
        })
        .take(100)
        .map(|(kind, title, detail,id)| json!({"kind":kind,"title":title,"detail":detail,"media":id}))
        .collect()
}
fn local_prompt(q: &str, filter: Kind) -> Search {
    let mut parts: Vec<_> = q.split_whitespace().collect();
    let first = |p: &[&str]| p.first().unwrap_or(&"").to_ascii_lowercase();
    let command = first(&parts);
    if matches!(
        command.as_str(),
        "find" | "show" | "play" | "get" | "search" | "watch" | "read" | "listen"
    ) {
        parts.remove(0);
        while matches!(first(&parts).as_str(), "me" | "for" | "to" | "some") {
            parts.remove(0);
        }
    }
    let skip = usize::from(matches!(first(&parts).as_str(), "a" | "an" | "the"));
    let kind = match first(parts.get(skip..).unwrap_or_default()).as_str() {
        "movie" | "film" => Kind::Movie,
        "book" | "novel" => Kind::Book,
        "album" | "song" | "music" | "track" => Kind::Music,
        "series" | "show" => Kind::Series,
        _ => Kind::Any,
    };
    if kind != Kind::Any && parts.len() > skip + 1 {
        parts.drain(..=skip);
    }
    if parts.is_empty() {
        return Search {
            kind: filter,
            title: q.into(),
        };
    }
    Search {
        kind: if filter == Kind::Any { kind } else { filter },
        title: parts.join(" "),
    }
}

fn search(db: &Connection, input: Query, ready: bool) -> Value {
    let q = input.q.trim();
    let attempted = ready && input.ai && !q.is_empty();
    let suggested = if attempted { inference::infer(q) } else { None };
    let mut used = suggested.is_some();
    let mut plan = suggested.unwrap_or_else(|| Search {
        kind: input.kind,
        title: q.into(),
    });
    if input.kind != Kind::Any {
        plan.kind = input.kind
    }
    let mut items = results(db, plan.kind, &plan.title);
    if items.is_empty() && !q.is_empty() {
        let fallback = local_prompt(q, input.kind);
        let matches = results(db, fallback.kind, &fallback.title);
        if !matches.is_empty() || !used {
            plan = fallback;
            items = matches;
            used = false;
        }
    }
    json!({"items":items,"plan":plan,"used":used,"fallback":attempted&&!used})
}

/// A local session owns its in-memory catalog and exposes only status and search.
pub struct Library {
    db: Connection,
    ready: bool,
    demo: bool,
}
impl Library {
    pub fn load(args: Vec<String>) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let db = catalog();

        let demo = args.is_empty();
        if demo {
            for line in EXAMPLES.lines() {
                db.execute(
                    "INSERT INTO media VALUES (?,?,?)",
                    rusqlite::params_from_iter(line.split('|')),
                )?;
            }
        }
        let mut budget = 50000;
        for arg in args {
            let (kind, root) = arg
                .split_once('=')
                .ok_or("Expected book=PATH, movie=PATH, music=PATH or series=PATH")?;
            if !matches!(kind, "book" | "movie" | "music" | "series")
                || !fs::symlink_metadata(root)?.is_dir()
            {
                return Err("Expected media type and directory".into());
            }
            scan(&db, Path::new(root), kind, 24, &mut budget)?;
        }
        let ready = inference::ready();

        Ok(Self { db, ready, demo })
    }
    #[cfg(not(unix))]
    pub fn media(&self, _: &str) -> Option<(&'static str, fs::File, u64)> {
        None
    }
    #[cfg(unix)]
    pub fn media(&self, body: &str) -> Option<(&'static str, fs::File, u64)> {
        use std::io::Read;
        use std::os::unix::fs::OpenOptionsExt;
        if body.len() != 48 {
            return None;
        }
        let (path, dev, ino): (String, i64, i64) = self
            .db
            .query_row(
                "SELECT path,dev,ino FROM playable WHERE cap=?",
                [body],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .ok()?;
        let mut file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .ok()?;
        let md = file.metadata().ok()?;
        if !md.is_file() || md.dev() as i64 != dev || md.ino() as i64 != ino {
            return None;
        }
        let mut data = [0u8; 12];
        file.read_exact(&mut data).ok()?;
        let mime = media_mime(&data)?;
        Some((mime, file, md.len()))
    }
    pub fn answer(&self, question: &str, context: &str) -> Option<String> {
        if self.ready {
            inference::reply(question, context)
        } else {
            None
        }
    }

    pub fn add_audio(&mut self, path: &Path) -> Option<Value> {
        self.add_media(path, "music")
    }
    pub fn add_media(&mut self, path: &Path, kind: &str) -> Option<Value> {
        self.register_media(path, kind, None)
    }
    /// Saved items are returned by the persistent library listing. Register
    /// their playback capabilities without duplicating them in search results.
    pub fn add_saved(&mut self, path: &Path, kind: &str, uid: &str) -> Option<Value> {
        self.register_media(path, kind, Some(uid))
    }
    #[cfg(not(unix))]
    fn register_media(&mut self, _: &Path, _: &str, _: Option<&str>) -> Option<Value> {
        None
    }
    #[cfg(unix)]
    fn register_media(&mut self, path: &Path, kind: &str, uid: Option<&str>) -> Option<Value> {
        let meta = fs::symlink_metadata(path).ok()?;
        let name = path.file_name()?.to_str()?;
        if !meta.is_file() || !valid_media_name(kind, name) {
            return None;
        }
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        let mut item = json!({"kind":kind,"title":name,"detail":ext.to_ascii_uppercase()});
        if let Some(uid) = uid {
            item["saved"] = json!(true);
            item["uid"] = json!(uid);
            if let Ok(cap)=self.db.query_row("SELECT cap FROM saved JOIN playable USING(id) WHERE uid=?1 AND path=?2 AND dev=?3 AND ino=?4",params![uid,path.to_str()?,meta.dev() as i64,meta.ino() as i64],|r|r.get::<_,String>(0)){
                self.media(&cap)?;
                item["media"]=json!(cap);
                return Some(item)
            }
        }
        let mut random = [0u8; 24];
        getrandom::getrandom(&mut random).ok()?;
        let cap: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let tx = self.db.unchecked_transaction().ok()?;
        tx.execute(
            "INSERT INTO media VALUES (?,?,?)",
            params![kind, name, ext.to_ascii_uppercase()],
        )
        .ok()?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO playable VALUES(?,?,?,?,?)",
            params![
                id,
                path.to_str()?,
                meta.dev() as i64,
                meta.ino() as i64,
                cap
            ],
        )
        .ok()?;
        if let Some(uid) = uid {
            tx.execute("INSERT INTO saved VALUES(?,?)", params![id, uid])
                .ok()?;
        }
        let (mime, _, _) = self.media(&cap)?;
        if !matches_media(&ext, mime) {
            return None;
        }
        tx.commit().ok()?;
        item["media"] = json!(cap);
        Some(item)
    }

    pub fn copy_source(&self, cap: &str) -> Option<(fs::File, String, String, u64)> {
        use std::io::Seek;
        let (mime, mut file, size) = self.media(cap)?;
        let (path, kind): (String, String) = self
            .db
            .query_row(
                "SELECT path,kind FROM playable JOIN media ON playable.id=media.rowid WHERE cap=?",
                [cap],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()?;
        let path = Path::new(&path);
        let name = path.file_name()?.to_str()?;
        if !valid_media_name(&kind, name)
            || !matches_media(&path.extension()?.to_str()?.to_ascii_lowercase(), mime)
        {
            return None;
        }
        file.rewind().ok()?;
        Some((file, name.to_owned(), kind, size))
    }
    pub fn audio(&self, cap: &str) -> Option<(fs::File, String, u64)> {
        let (file, name, kind, size) = self.copy_source(cap)?;
        (kind == "music").then_some((file, name, size))
    }
    pub fn status(&self) -> Value {
        json!({"model":self.ready,"demo":self.demo,"native":cfg!(all(target_os="macos",feature="mac-app"))})
    }
    pub fn query(&self, body: &str) -> Option<Value> {
        if body.len() > 1024 {
            return None;
        }
        let query: Query = serde_json::from_str(&body).ok()?;
        if query.q.len() > 320 || query.q.chars().any(char::is_control) || query.q.contains("<|") {
            return None;
        }
        Some(search(&self.db, query, self.ready))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompts_without_model() {
        let db = catalog();
        for line in EXAMPLES.lines() {
            db.execute(
                "INSERT INTO media VALUES (?,?,?)",
                rusqlite::params_from_iter(line.split('|')),
            )
            .unwrap();
        }
        for (q, k) in [
            ("Find the movie Dune", "movie"),
            ("Show me the book Dune", "book"),
            ("Play the album Blue", "music"),
            ("Find the series Dark", "series"),
        ] {
            let result = search(
                &db,
                Query {
                    q: q.into(),
                    kind: Kind::Any,
                    ai: true,
                },
                false,
            );
            let rows = result["items"].as_array().unwrap();
            assert!(!rows.is_empty());
            assert!(rows.iter().all(|row| row["kind"] == k));
        }
    }
    #[test]
    fn library_without_http() {
        let lib = Library::load(vec![]).unwrap();
        let data = lib
            .query(r#"{"kind":"any","q":"Dune","ai":false}"#)
            .unwrap();
        assert_eq!(data["items"].as_array().unwrap().len(), 2);
        assert!(lib
            .query(r#"{"kind":"any","q":"<|bad","ai":false}"#)
            .is_none());
    }
    #[test]
    fn scan_skips_links_hidden_and_programs() {
        let dir = std::env::temp_dir().join(format!("mf-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for name in ["Dune.epub", "Bad.pdf.exe", ".secret.epub"] {
            fs::write(dir.join(name), []).unwrap()
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("Dune.epub"), dir.join("other.pdf")).unwrap();
        let db = catalog();
        scan(&db, &dir, "book", 2, &mut 10).unwrap();
        assert_eq!(results(&db, Kind::Any, "").len(), 1);
        assert_eq!(results(&db, Kind::Book, "dune").len(), 1);
        assert!(results(&db, Kind::Music, "").is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}

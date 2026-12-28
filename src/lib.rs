mod inference;
mod models;
#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
#[path = "../tests/desktop/bundle.rs"]
mod bundle;
pub mod storage;
use models::Model;
pub mod conversation;
use inference::{words, Kind, Search};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::{fs, path::Path};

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
    db.execute_batch("CREATE TABLE media(kind TEXT,title TEXT,detail TEXT);CREATE TABLE playable(id INTEGER PRIMARY KEY,path TEXT,dev INTEGER,ino INTEGER,cap TEXT UNIQUE);CREATE INDEX source ON playable(path);CREATE TABLE saved(id INTEGER PRIMARY KEY, uid TEXT UNIQUE)")
        .unwrap();
    db
}
fn episode(path: &Path) -> bool {
    let path = path.to_string_lossy().to_ascii_lowercase();
    let digits = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    path.match_indices('s').any(|(i, _)| {
        let rest = &path[i+1..];
        if let Some(number) = rest.strip_prefix("eason") {
            return digits(number.trim_start_matches([' ', '-', '_']));
        }
        digits(rest) && rest.trim_start_matches(|c: char| c.is_ascii_digit())
            .strip_prefix('e').is_some_and(digits)
    })
}

fn scan(db: &Connection, path: &Path, filter: &str, depth: u8, budget: &mut usize) -> std::io::Result<()> {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return Ok(()) };
    if name.starts_with('.') || name.chars().any(|c| {
        c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
    }) {
        return Ok(());
    }
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() && depth > 0 {
        for entry in fs::read_dir(path)? {
            *budget = budget.checked_sub(1).ok_or_else(|| std::io::Error::other(
                "Library limit of 50,000 entries reached"))?;
            scan(db, &entry?.path(), filter, depth - 1, budget)?;
        }
    }
    if !meta.is_file() { return Ok(()); }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let kind = match ext.as_str() {
        "epub" | "pdf" => "book",
        "flac" | "mp3" | "ogg" | "wav" | "m4a" => "music",
        "mp4" | "mkv" | "webm" | "m4v" | "mov" => match filter {
            "series" => "series",
            "any" if episode(path) => "series",
            _ => "movie",
        },
        _ => return Ok(()),
    };
    if filter != "any" && filter != kind { return Ok(()); }
    let Some(file) = path.to_str() else { return Ok(()) };
    if db
        .prepare_cached("SELECT 1 FROM playable WHERE path=?1")
        .and_then(|mut statement| statement.exists([file]))
        .map_err(std::io::Error::other)?
    {
        return Ok(());
    }
    let mut title = path.file_stem().unwrap().to_string_lossy().replace(['_', '.'], " ");
    if (kind == "music" || kind == "series") && depth < 24 {
        let mut folders: Vec<_> = path.ancestors().skip(1).take(usize::from(24-depth).min(2))
            .filter_map(Path::file_name).map(|p| p.to_string_lossy()).collect();
        folders.reverse();
        title = format!("{} · {title}", folders.join(" "));
    }
    db.execute("INSERT INTO media VALUES (?,?,?)", params![kind, title, ext.to_uppercase()])
        .map_err(std::io::Error::other)?;
    #[cfg(unix)]
    {
        let mut key = [0u8; 24];
        getrandom::getrandom(&mut key).map_err(std::io::Error::other)?;
        let cap: String = key.iter().map(|b| format!("{b:02x}")).collect();
        db.execute("INSERT INTO playable VALUES(?,?,?,?,?)",
            params![db.last_insert_rowid(),file,meta.dev() as i64,meta.ino() as i64,cap])
            .map_err(std::io::Error::other)?;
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
    result_page(db, kind, title, 0, 100)
}
fn result_page(db: &Connection, kind: Kind, title: &str, offset: usize, limit: usize) -> Vec<Value> {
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
        .skip(offset)
        .take(limit)
        .map(|(kind, title, detail,id)| json!({"kind":kind,"title":title,"detail":detail,"media":id}))
        .collect()
}
fn local_prompt(q: &str, filter: Kind) -> Search {
    let plan = conversation::Plan::parse(q, None);
    Search {
        kind: if filter == Kind::Any { plan.filter() } else { filter },
        title: plan.term,
    }
}

fn search(db: &Connection, input: Query, model: Option<&Model>) -> Value {
    let q = input.q.trim();
    let attempted = model.is_some() && input.ai && !q.is_empty();
    let suggested = if attempted { model.and_then(|m| inference::infer(m,q)) } else { None };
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

/// The in-memory catalog belongs to a single desktop session.
pub struct Library {
    db: Connection,
    model: Option<&'static Model>,
}
impl Library {
    /// An empty local index with no model selection or online lookups.
    pub fn local_index() -> Self {
        Self { db: catalog(), model: None }
    }

    /// Local-only browsing for headless clients. No model or catalog routing.
    pub fn browse(&self, kind: &str, query: &str, offset: usize) -> Option<Value> {
        if query.len() > 320 || query.chars().any(char::is_control) { return None; }
        let kind: Kind = serde_json::from_value(json!(kind)).ok()?;
        let mut rows = result_page(&self.db, kind, query, offset, 101);
        let more = rows.len() > 100;
        rows.truncate(100);
        Some(json!({"items":rows, "more":more}))
    }

    /// Open the checked descriptor, never a path supplied by a web client.
    #[cfg(unix)]
    pub fn stream(&self, cap: &str) -> Option<(fs::File, &'static str, u64)> {
        use std::io::{Read, Seek};
        let (path, mut file, size) = self.source(cap)?;
        let mut header = [0; 12];
        file.read_exact(&mut header).ok()?;
        let ext = Path::new(&path).extension()?.to_str()?.to_ascii_lowercase();
        let mime = match ext.as_str() {
            "epub" if header.starts_with(b"PK\x03\x04") => "application/epub+zip",
            "pdf" if header.starts_with(b"%PDF-") => "application/pdf",
            _ if valid_media_header(&path, &header) => media_mime(&header)?,
            _ => return None,
        };
        file.rewind().ok()?;
        Some((file, mime, size))
    }
    pub fn load(args: Vec<String>) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let mut library = Self::load_for_desktop(args)?;
        library.model = models::selected();
        Ok(library)
    }

    /// AppKit requests model restoration on a worker after showing the window.
    pub fn load_for_desktop(args: Vec<String>) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let db = catalog();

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
        Ok(Self { db, model: None })
    }
    pub fn add_paths(&mut self, paths: &[std::path::PathBuf], kind: &str) -> std::io::Result<usize> {
        let tx = self.db.transaction().map_err(std::io::Error::other)?;
        let before = tx.total_changes();
        let mut budget = 50000usize.checked_sub(paths.len())
            .ok_or_else(|| std::io::Error::other("Too many files"))?;
        for path in paths {
            scan(&tx, path, kind, 24, &mut budget)?;
        }
        let count = (tx.total_changes() - before) as usize / 2;
        tx.commit().map_err(std::io::Error::other)?;
        Ok(count)
    }

    pub fn find(&self, plan: &conversation::Plan) -> Value {
        let kind = plan.filter();
        let used = self.model.is_some() && !plan.term.is_empty();
        let suggested = self.model.filter(|_| used).and_then(|m| inference::infer(m,&plan.term));
        if let Some(mut search) = suggested {
            if kind != Kind::Any { search.kind = kind; }
            let mut rows = results(&self.db, search.kind, &search.title);
            rows.retain(|row| plan.accepts(row["kind"].as_str().unwrap_or_default()));
            if !rows.is_empty() {
                return json!({"items":rows,"used":true,"modelName":self.model_name()});
            }
        }
        let mut rows = if plan.kind == "screen" {
            let mut videos = results(&self.db, Kind::Movie, &plan.term);
            videos.extend(results(&self.db, Kind::Series, &plan.term));
            videos
        } else {
            results(&self.db, kind, &plan.term)
        };
        rows.truncate(100);
        json!({"items":rows,"used":false,"fallback":used})
    }
    #[cfg(not(unix))]
    pub fn media(&self, _: &str) -> Option<(&'static str, fs::File, u64)> {
        None
    }
    #[cfg(unix)]
    fn source(&self, body: &str) -> Option<(String, fs::File, u64)> {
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
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
            .ok()?;
        let md = file.metadata().ok()?;
        if !md.is_file() || md.dev() as i64 != dev || md.ino() as i64 != ino {
            return None;
        }
        Some((path, file, md.len()))
    }
    #[cfg(unix)]
    pub fn epub(&self, cap: &str) -> Option<Vec<u8>> {
        self.book_bytes(cap, ".epub")
    }
    #[cfg(unix)]
    pub fn pdf(&self, cap: &str) -> Option<Vec<u8>> {
        self.book_bytes(cap, ".pdf").filter(|data| data.starts_with(b"%PDF-"))
    }
    #[cfg(unix)]
    fn book_bytes(&self, cap: &str, suffix: &str) -> Option<Vec<u8>> {
        use std::io::Read;
        let (path, file, size) = self.source(cap)?;
        const LIMIT: u64 = 32 * 1024 * 1024;
        if !path.to_ascii_lowercase().ends_with(suffix) || size > LIMIT { return None; }
        let mut bytes = vec![];
        file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 == size).then_some(bytes)
    }
    #[cfg(unix)]
    pub fn playback_path(&self, cap: &str) -> Option<String> {
        let (path, mut file, _) = self.source(cap)?;
        let mut header = [0; 12];
        std::io::Read::read_exact(&mut file, &mut header).ok()?;
        valid_media_header(&path, &header).then_some(path)
    }
    #[cfg(unix)]
    pub fn media(&self, body: &str) -> Option<(&'static str, fs::File, u64)> {
        use std::io::Read;
        let (_,mut file,size) = self.source(body)?;
        let mut data = [0u8; 12];
        file.read_exact(&mut data).ok()?;
        let mime = media_mime(&data)?;
        Some((mime, file, size))
    }
    pub fn answer(&self, question: &str, context: &str) -> Option<String> {
        inference::reply(self.model?, question, context)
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
        json!({"model":self.model.is_some(),"native":cfg!(target_os="macos")})
    }
    pub fn query(&self, body: &str) -> Option<Value> {
        if body.len() > 1024 {
            return None;
        }
        let query: Query = serde_json::from_str(&body).ok()?;
        if query.q.len() > 320 || query.q.chars().any(char::is_control) || query.q.contains("<|") {
            return None;
        }
        Some(search(&self.db, query, self.model))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_search_combines_movies_and_episodes_without_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let shows = dir.path().join("Shows");
        fs::create_dir(&shows).unwrap();
        fs::write(shows.join("Orion_S01E02.mkv"), []).unwrap();
        fs::write(shows.join("Orion.mp4"), []).unwrap();
        let special = dir.path().join("Orion_special.mov");
        fs::write(&special, []).unwrap();
        let mut library = Library::load_for_desktop(vec![]).unwrap();
        assert_eq!(library.add_paths(&[special], "series").unwrap(), 1);
        assert_eq!(library.add_paths(std::slice::from_ref(&shows), "any").unwrap(), 2);
        assert_eq!(library.add_paths(&[shows], "any").unwrap(), 0);
        let results = library.find(&conversation::Plan::parse("watch Orion", None));
        let items = results["items"].as_array().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0]["kind"], "movie");
        assert!(items[1..].iter().all(|row| row["kind"] == "series"));
        assert!(items.iter().any(|row| row["title"] == "Shows · Orion S01E02"));
    }

    #[test]
    fn scan_respects_entry_budget() {
        let mut library = Library::load_for_desktop(vec![]).unwrap();
        assert!(library.query(&" ".repeat(1025)).is_none());
        let paths = vec![std::path::PathBuf::new(); 50_001];
        assert_eq!(library.add_paths(&paths, "any").unwrap_err().to_string(), "Too many files");
        let dir = tempfile::tempdir().unwrap();
        let db = rusqlite::Connection::open_in_memory().unwrap();
        let path = dir.path().join("library");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("song.wav"), []).unwrap();
        let error = super::scan(&db, &path, "any", 1, &mut 0).unwrap_err();
        assert!(error.to_string().contains("50,000"));
    }

    #[test]
    fn prompts_without_model() {
        let db = catalog();
        db.execute_batch(
            "INSERT INTO media VALUES
                ('movie','Dune','MP4'), ('book','Dune','EPUB'),
                ('music','Blue','WAV'), ('series','Dark','MKV')",
        )
        .unwrap();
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
                None,
            );
            let rows = result["items"].as_array().unwrap();
            assert!(!rows.is_empty());
            assert!(rows.iter().all(|row| row["kind"] == k));
        }
    }
    #[test]
    fn library_starts_empty_without_folders() {
        let lib = Library::load(vec![]).unwrap();
        let data = lib.query(r#"{"kind":"any","q":"","ai":false}"#).unwrap();
        assert_eq!(data["items"], json!([]));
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

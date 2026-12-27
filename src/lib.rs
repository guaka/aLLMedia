mod inference;
use inference::{words, Kind, Search};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs, path::Path};

const EXAMPLES: &str = include_str!("examples.txt");

fn catalog() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE media(kind TEXT,title TEXT,detail TEXT)")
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
            db.execute(
                "INSERT INTO media VALUES (?,?,?)",
                params![kind, title, ext.to_uppercase()],
            )
            .unwrap();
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
    let mut stmt=db.prepare("SELECT kind,title,detail FROM media WHERE ?1='any' OR kind=?1 ORDER BY title COLLATE NOCASE").unwrap();
    let rows = stmt
        .query_map([k.as_str().unwrap()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .unwrap();
    rows.flatten()
        .filter(|(_, t, d)| {
            let text = format!("{t} {d}").to_lowercase();
            tokens.iter().all(|w| text.contains(w))
        })
        .take(100)
        .map(|(kind, title, detail)| json!({"kind":kind,"title":title,"detail":detail}))
        .collect()
}
fn search(db: &Connection, input: Query, ready: bool) -> Value {
    let q = input.q.trim();
    let suggested = if ready && input.ai && !q.is_empty() {
        inference::infer(q)
    } else {
        None
    };
    let used = suggested.is_some();
    let mut plan = suggested.unwrap_or_else(|| Search {
        kind: input.kind,
        title: q.into(),
    });
    if input.kind != Kind::Any {
        plan.kind = input.kind
    }
    let items = results(db, plan.kind, &plan.title);
    json!({"items":items,"plan":plan,"used":used})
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
    pub fn status(&self) -> Value {
        json!({"model":self.ready,"demo":self.demo})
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

mod inference;
use inference::{words, Kind, Search};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs, io::Read, path::Path};
use tiny_http::{Header, Method, Request, Response, Server};

const EXAMPLES: &str = "book|Frankenstein|Mary Shelley
movie|Dune|1984
music|Blue|Joni Mitchell
series|Dark|Season 1 · Episode 1
book|Dune|Frank Herbert
movie|Arrival|2016
music|Kind of Blue|Miles Davis
series|Breaking Bad|Season 2 · Episode 1";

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
fn handle(
    req: &mut Request,
    host: &str,
    token: &str,
    db: &Connection,
    ready: bool,
    demo: bool,
) -> Option<(&'static str, Vec<u8>)> {
    let header = |key: &'static str| {
        req.headers()
            .iter()
            .find(|h| h.field.equiv(key))
            .map(|h| h.value.as_str())
    };
    if header("Host") != Some(host) {
        return None;
    }
    match (req.method(), req.url()) {
        (&Method::Get, "/") => Some((
            "text/html; charset=utf-8",
            include_bytes!("../dist/index.html").to_vec(),
        )),
        (&Method::Get, "/app.js") => {
            Some(("text/javascript", include_bytes!("../dist/app.js").to_vec()))
        }
        (&Method::Get, "/app.css") => {
            Some(("text/css", include_bytes!("../dist/app.css").to_vec()))
        }
        (&Method::Post, path @ ("/search" | "/status")) => {
            // Browsers cannot issue this custom header cross-origin without a successful preflight.
            if header("Origin") != Some(format!("http://{host}").as_str())
                || header("X-Media-Finder") != Some(token)
                || req.body_length()? > 1024
            {
                return None;
            }
            let v = if path == "/status" {
                json!({"model":ready,"demo":demo})
            } else {
                let mut body = String::new();
                req.as_reader().take(1025).read_to_string(&mut body).ok()?;
                let query: Query = serde_json::from_str(&body).ok()?;
                if query.q.len() > 320
                    || query.q.chars().any(char::is_control)
                    || query.q.contains("<|")
                {
                    return None;
                }
                search(db, query, ready)
            };
            Some(("application/json", serde_json::to_vec(&v).ok()?))
        }
        _ => None,
    }
}
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let db = catalog();
    let args: Vec<_> = std::env::args().skip(1).collect();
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
    let server = Server::http("127.0.0.1:0")?;
    let host = server.server_addr().to_string();
    let mut random = [0u8; 32];
    fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let token: String = random.iter().map(|b| format!("{b:02x}")).collect();
    println!("Media Finder  http://{host}/#{token}");
    for mut req in server.incoming_requests() {
        let (status, mime, data) = match handle(&mut req, &host, &token, &db, ready, demo) {
            Some((mime, data)) => (200, mime, data),
            None => (400, "text/plain", vec![]),
        };
        let mut resp = Response::from_data(data).with_status_code(status);
        for (name,value) in [("Content-Type",mime),("Cache-Control","no-store"),("X-Content-Type-Options","nosniff"),("Referrer-Policy","no-referrer"),("Content-Security-Policy","default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")]{
 resp.add_header(Header::from_bytes(name,value).unwrap());
 }
        let _ = req.respond(resp);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_skips_links_hidden_and_programs() {
        let dir = std::env::temp_dir().join(format!("mf-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for name in ["Dune.epub", "Bad.pdf.exe", ".secret.epub"] {
            fs::write(dir.join(name), []).unwrap()
        }
        std::os::unix::fs::symlink(dir.join("Dune.epub"), dir.join("other.pdf")).unwrap();
        let db = catalog();
        scan(&db, &dir, "book", 2, &mut 10).unwrap();
        assert_eq!(results(&db, Kind::Any, "").len(), 1);
        assert_eq!(results(&db, Kind::Book, "dune").len(), 1);
        assert!(results(&db, Kind::Music, "").is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}

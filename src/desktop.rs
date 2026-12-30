//! In-process actions shared by the AppKit controls. The view owns its
//! transient history. File identities and persistent state stay in Rust.
use crate::{books, catalogs, providers::Providers, saved};
use media_finder::{conversation::{self, Plan}, Library};
use serde_json::{json, Value};
use std::{io::{Read, Write}, path::Path, sync::{Arc, Mutex}};

pub struct Desktop {
    pub library: Mutex<Library>,
    saved: Mutex<Vec<Value>>,
    providers: Mutex<(u64, Arc<Providers>)>,
    torrents: crate::torrents::Transfers,
}

fn matches(item: &Value, plan: &Plan) -> bool {
    if !plan.accepts(item["kind"].as_str().unwrap_or_default()) { return false; }
    let title = item["title"].as_str().unwrap_or_default().to_lowercase();
    plan.term.split(|c: char| !c.is_alphanumeric()).all(|s| title.contains(&s.to_lowercase()))
}

fn normalized(s: &str) -> String {
    let lower = s.to_lowercase();
    let bare = lower.rsplit_once('.').filter(|(_,ext)| matches!(*ext, "wav"|"mp3"|"ogg"|"m4a"|"flac"|"mp4"|"webm"|"mov"|"mkv"|"m4v"))
        .map_or(lower.as_str(), |(name,_)| name);
    bare.replace("official music video","").replace("official video","")
        .replace("official audio","").replace("lyrics","")
        .split(|c:char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

fn matching_track<'a>(items: &'a [Value], title: &str) -> Option<&'a Value> {
    let label = normalized(title);
    if label.is_empty() { return None; }
    let mut hits = items.iter().filter(|item| {
        let name = item["title"].as_str().unwrap_or_default();
        item["kind"] == "music" && item["media"].is_string() &&
            (normalized(name) == label || normalized(name.rsplit(" · ").next().unwrap()) == label)
    });
    let unique = hits.next()?;
    hits.next().is_none().then_some(unique)
}

impl Desktop {
    pub fn new(library: Library) -> Self {
        Self {
            library: Mutex::new(library),
            saved: Mutex::new(Vec::new()),
            providers: Mutex::new((0, Arc::new(Providers::load()))),
            torrents: Default::default(),
        }
    }

    fn reload(&self) -> Option<()> {
        let mut rows = saved::list(&self.library).as_array()?.clone();
        rows.extend(books::list()?);
        *self.saved.lock().ok()? = rows;
        Some(())
    }

    fn local(&self, plan: &Plan) -> Option<Value> {
        let mut result = self.library.lock().ok()?.find(plan);
        let mut items: Vec<_> = self.saved.lock().ok()?.iter().filter(|i| matches(i,plan))
            .take(100).cloned().collect();
        items.append(result["items"].as_array_mut()?);
        items.truncate(100);
        // Only a literal match against the user's words may start playback.
        if plan.play {
            let term = plan.term.to_lowercase();
            if let Some(item) = items.iter().find(|i| {
                let allowed = match plan.kind.as_str() {
                    "any" | "music" => i["kind"] == "music",
                    "screen" | "movie" | "series" => i["kind"] == "movie" || i["kind"] == "series",
                    _ => false,
                };
                allowed && i["title"].as_str().is_some_and(|s| s.to_lowercase().contains(&term))
            }) {
                result["play"] = item.clone();
            }
        }
        result["items"] = Value::Array(items);
        Some(result)
    }

    fn export(&self, cap: &str, path: &Path) -> Option<Value> {
        let (file,name,size) = self.library.lock().ok()?.audio(cap)?;
        if path.extension() != Path::new(&name).extension() { return None; }
        let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(path).ok()?;
        if std::io::copy(&mut file.take(size), &mut out).ok()? != size { return None; }
        out.flush().ok()?;
        Some(json!({"ok":true}))
    }

    fn reply(&self, data: &Value) -> Option<Value> {
        let q = data["message"].as_str()?;
        let mut context = data["context"].to_string();
        let mut end = context.len().min(6400);
        while !context.is_char_boundary(end) { end -= 1; }
        context.truncate(end);
        let library = self.library.lock().ok()?;
        let answer = library.answer(q, &context);
        Some(Self::format_reply(data, q, answer, library.model_name()))
    }

    fn format_reply(data: &Value, q: &str, answer: Option<String>, model: Option<&str>) -> Value {
        if let Some(text) = answer {
            return json!({"answer":text, "model":true,"modelName":model});
        }
        let first = &data["context"]["results"][0];
        let text = if matches!(q.to_lowercase().trim_matches(['!','.', '?']), "hi"|"hello"|"hey") {
            "Hi! Tell me a title or artist, or ask me what to play.".to_string()
        } else if let Some(title) = first["title"].as_str() {
            let detail = first["detail"].as_str().filter(|s| !s.is_empty()).map(|s| format!(" — {s}")).unwrap_or_default();
            format!("From the available results, try {title}{detail}.")
        } else {
            "Try “Find Dune” or drop a music folder into the window.".to_string()
        };
        json!({"answer":text})
    }

    pub fn action(&self, data: &Value) -> Option<Value> {
        let plan = || serde_json::from_value::<Plan>(data["plan"].clone()).ok();
        let cap = || data["media"].as_str();
        match data["action"].as_str()? {
            "modelProgress" => Library::model_progress(data["id"].as_str()?),
            action @ ("restoreModel"|"model"|"useModel"|"downloadModel"|"removeModel") =>
                Some(Library::models(&self.library,action,data["id"].as_str().unwrap_or_default())),
            "start" | "add" => {
                let mut added = 0;
                let mut downloads = None;
                if data["action"] == "add" {
                    let paths: Vec<std::path::PathBuf> = serde_json::from_value(data["paths"].clone()).ok()?;
                    added = self.library.lock().ok()?.add_paths(&paths, data["kind"].as_str()?).ok()?;
                } else if let Some(root) = crate::storage::data_root() {
                    // The scanner skips hidden partial transfers, torrent metadata and symlinks.
                    let folder = root.join("Torrents");
                    if folder.is_dir() && self.library.lock().ok()?
                        .add_paths(std::slice::from_ref(&folder), "any").unwrap_or(0) > 0 {
                        downloads = Some(folder);
                    }
                }
                self.reload()?;
                let mut response = self.local(&Plan::parse("",None))?;
                response["added"] = json!(added);
                if let Some(folder) = downloads { response["torrentDownloads"] = json!(folder); }
                response["model"] = self.library.lock().ok()?.status()["model"].clone();
                Some(response)
            }
            "route" => conversation::route(data["message"].as_str()?, plan().as_ref(), data["private"] == true),
            "reply" => self.reply(data),
            "search" => {
                let plan = plan()?;
                let mut result = if plan.plex_only { json!({"items":[]}) } else { self.local(&plan)? };
                result["providers"] = self.providers.lock().ok()?.1.names(&plan);
                Some(result)
            }
            "providerSettings" => Providers::settings(data),
            "plexStatus" => {
                let providers = self.providers.lock().ok()?.1.clone();
                providers.plex_status()
            }
            "archiveSearch" => crate::archive::search(&plan()?),
            "torrentPrepare" => self.torrents.prepare(data),
            "torrentExternal" => self.torrents.external(),
            "torrentRun" => self.torrents.run(data["seed"]==true),
            "torrentStatus" => self.torrents.status(data["stop"]==true),
            "providerSave" => {
                let mut current = self.providers.lock().ok()?;
                let result = Providers::settings(data)?;
                *current = (current.0+1, Arc::new(Providers::load()));
                Some(result)
            }
            "providerConnect" => Providers::connect(data),
            "providerSearch" => {
                let (version, providers) = self.providers.lock().ok()?.clone();
                let mut group = providers.search(data["provider"].as_str()?, &plan()?)?;
                for item in group["items"].as_array_mut()? { item["version"] = json!(version); }
                Some(group)
            }
            "providerPlay" => {
                let (version, providers) = self.providers.lock().ok()?.clone();
                if data["version"] != version { return Some(json!({"stale":true})); }
                providers.play(data)
            }
            "catalog" => {
                let kind = data["kind"].as_str()?;
                let mut group = catalogs::lookup(&plan()?,kind,data)?;
                for item in group["items"].as_array_mut()? {
                    if kind == "music" {
                        if let Some(track) = matching_track(data["local"].as_array()?,item["title"].as_str()?) {
                            item["local"] = track.clone();
                        }
                    } else if kind == "book" && item["pg"].is_string() {
                        if let Some(book) = self.saved.lock().ok()?.iter().find(|b| b["pg"] == item["pg"]) {
                            item["local"] = book.clone();
                        }
                    }
                }
                Some(group)
            }
            "play" => {
                let path = self.library.lock().ok()?.playback_path(cap()?)?;
                Some(json!({"path":path}))
            }
            "save" => {
                let item = saved::copy(&self.library,cap()?)?;
                self.reload()?;
                Some(item)
            }
            "export" => self.export(cap()?, Path::new(data["path"].as_str()?)),
            "download" => {
                let item = books::download_book(data["pg"].as_str()?, data["title"].as_str()?)?;
                self.reload()?;
                Some(item)
            }
            "position" => Some(json!({"value":books::position(data)?})),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_reply_takes_priority_over_greeting() {
        let reply = Desktop::format_reply(&json!({}), "hello", Some("Welcome".into()), Some("Fixture"));
        assert_eq!(reply, json!({"answer":"Welcome","model":true,"modelName":"Fixture"}));
    }

    #[test]
    fn desktop_routes_private_search_and_opens_only_indexed_files() {
        let mut nonce = [0; 8];
        getrandom::getrandom(&mut nonce).unwrap();
        let dir = std::env::temp_dir().join(format!("allmedia-{:016x}", u64::from_ne_bytes(nonce)));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("Silence.wav");
        std::fs::write(&path, b"RIFF\x24\0\0\0WAVE").unwrap();
        let mut library = Library::load(Vec::new()).unwrap();
        library.add_paths(std::slice::from_ref(&path), "any").unwrap();
        let app = Desktop::new(library);

        for private in [false, true] {
            let turn = app.action(&json!({"action":"route","message":"Silence plex","private":private})).unwrap();
            let plan = &turn["plan"];
            let results = app.action(&json!({"action":"search","plan":plan})).unwrap();
            assert_eq!(results["items"], json!([]));
            assert!(app.action(&json!({"action":"archiveSearch","plan":plan})).is_none());
            assert!(results["play"].is_null());
            assert!(app.action(&json!({"action":"catalog","plan":plan,"kind":"music"})).is_none());
            if private {
                assert_eq!(results["providers"], json!([]));
                assert!(app.action(&json!({"action":"providerSearch","plan":plan,"provider":"Plex"})).is_none());
            }
        }

        let turn = app.action(&json!({"action":"route","message":"local: play Silence"})).unwrap();
        let plan = &turn["plan"];
        assert_eq!(plan["private"], true);
        assert!(app.action(&json!({"action":"catalog","plan":plan,"kind":"music"})).is_none());
        let results = app.action(&json!({"action":"search","plan":plan})).unwrap();
        assert_eq!(results["play"]["title"], "Silence");
        let open = json!({"action":"play","media":results["play"]["media"]});
        assert_eq!(app.action(&open).unwrap()["path"], json!(path));
        assert!(app.action(&json!({"action":"play","media":path})).is_none());
        let copy = dir.join("Copy.wav");
        let export = json!({"action":"export","media":open["media"],"path":copy});
        assert!(app.action(&export).is_some());
        assert!(app.action(&export).is_none());
        assert_eq!(std::fs::read(&copy).unwrap(), std::fs::read(&path).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(app.action(&open).is_none());
    }

    #[test]
    fn catalog_titles_cannot_pick_an_ambiguous_track() {
        let mut tracks = vec![json!({"kind":"music","title":"Album · Silence.wav","media":"a"})];
        assert!(matching_track(&tracks,"Silence (Official Audio)").is_some());
        tracks.push(json!({"kind":"music","title":"Silence","media":"b"}));
        assert!(matching_track(&tracks,"Silence").is_none());
    }
}

use crate::{books, desktop::Desktop, storage};
use media_finder::Library;
use serde_json::{json, Value};
use std::{env, fs, os::unix::fs::PermissionsExt, process::Command};

// Keep HOME and provider overrides isolated from parallel tests.
#[test]
fn offline_session() {
    if let Some(home) = env::var_os("ALLMEDIA_SESSION_TEST_HOME") {
        assert_eq!(env::var_os("HOME"), Some(home));
        isolated_session();
        return;
    }
    let mut nonce = [0; 8];
    getrandom::getrandom(&mut nonce).unwrap();
    let home = env::temp_dir().join(format!("allmedia-session-{}", u64::from_ne_bytes(nonce)));
    fs::create_dir(&home).unwrap();
    let result = Command::new(env::current_exe().unwrap())
        .args(["--exact", "session::offline_session"])
        .env("HOME", &home)
        .env("ALLMEDIA_SESSION_TEST_HOME", &home)
        .env("MEDIA_FINDER_KEYWORDS_ONLY", "1")
        .env_remove("PLEX_BASE_URL")
        .env_remove("PLEX_TOKEN")
        .env_remove("MUSIC_ASSISTANT_BASE_URL")
        .env_remove("MUSIC_ASSISTANT_TOKEN")
        .status();
    let ran = home.join("completed").exists();
    fs::remove_dir_all(home).unwrap();
    assert!(result.unwrap().success());
    assert!(ran, "isolated session did not run");
}

fn isolated_session() {
    let app = Desktop::new(Library::load(vec![]).unwrap());
    assert_eq!(
        app.action(&json!({"action":"start"})).unwrap()["items"],
        json!([])
    );
    check_progress(&app);
    check_books(&app);
    check_media(&app);
    check_providers(&app);
    check_replies(&app);
    fs::write(
        std::path::PathBuf::from(env::var_os("HOME").unwrap()).join("completed"),
        [],
    )
    .unwrap();
}

fn check_progress(app: &Desktop) {
    let key = "a".repeat(64);
    let read = json!({"action":"position","key":key});
    assert!(app.action(&read).unwrap()["value"].is_null());
    let write = |pos: Value| app.action(&json!({"action":"position","key":key,"position":pos}));
    for pos in [
        json!({"seconds":604800}),
        json!({"page":0}),
        json!({"index":5000,"fraction":0.75,"font":30,"theme":"Night"}),
    ] {
        assert_eq!(write(pos.clone()), Some(json!({"value":true})));
        assert_eq!(app.action(&read).unwrap()["value"], pos);
    }
    let saved = app.action(&read);
    for pos in [
        json!({"seconds":-0.1}),
        json!({"seconds":604801}),
        json!({"page":4294967296u64}),
        json!({"index":0,"fraction":1.1,"font":20,"theme":"Paper"}),
        json!({"index":0,"fraction":0,"font":15,"theme":"Paper"}),
        json!({"index":0,"fraction":0,"font":20,"theme":"Unknown"}),
    ] {
        assert!(write(pos).is_none());
    }
    assert_eq!(app.action(&read), saved);
    assert!(app
        .action(&json!({"action":"position","key":"z".repeat(64)}))
        .is_none());
}

fn check_books(app: &Desktop) {
    let dir = storage::data_root().unwrap().join("Books/84");
    fs::create_dir(&dir).unwrap();
    // Minimal signature fixture for the Rust preflight, not a readable archive.
    let mut bytes = vec![0; 102];
    bytes[..4].copy_from_slice(b"PK\x03\x04");
    bytes[30..58].copy_from_slice(b"mimetypeapplication/epub+zip");
    bytes[58..80].copy_from_slice(b"META-INF/container.xml");
    bytes[80..84].copy_from_slice(b"PK\x05\x06");
    fs::write(dir.join("book.epub"), &bytes).unwrap();
    fs::write(dir.join("title"), "Frankenstein").unwrap();
    assert_eq!(books::read("84").unwrap(), bytes);
    let start = app.action(&json!({"action":"start"})).unwrap();
    assert_eq!(start["items"][0]["title"], "Frankenstein");
    assert_eq!(start["items"][0]["pg"], "84");
    assert!(books::download_book("84", "bad\ntitle").is_none());
    fs::write(dir.join("book.epub"), &bytes[..80]).unwrap();
    assert!(books::read("84").is_none());
    fs::write(dir.join("title"), "a".repeat(801)).unwrap();
    assert!(books::list().unwrap().is_empty());
}

fn check_media(app: &Desktop) {
    let file = storage::data_root().unwrap().join("Blue.wav");
    fs::write(&file, b"RIFF\x24\0\0\0WAVE").unwrap();
    let added = app
        .action(&json!({"action":"add","kind":"music","paths":[file]}))
        .unwrap();
    assert_eq!(added["added"], 1);
    let saved = app
        .action(&json!({"action":"save","media":added["items"][0]["media"]}))
        .unwrap();
    fs::remove_file(file).unwrap();
    let reopened = Desktop::new(Library::load(vec![]).unwrap());
    let start = reopened.action(&json!({"action":"start"})).unwrap();
    assert_eq!(start["items"][0]["uid"], saved["uid"]);
    assert_ne!(start["items"][0]["media"], saved["media"]);
    let route = reopened
        .action(&json!({"action":"route","message":"local: play blue"}))
        .unwrap();
    let result = reopened
        .action(&json!({"action":"search","plan":route["plan"]}))
        .unwrap();
    assert_eq!(result["play"]["uid"], saved["uid"]);
    assert_eq!(result["providers"], json!([]));
}

fn check_providers(app: &Desktop) {
    let settings = json!({"action":"providerSettings","provider":"Plex"});
    let save =
        json!({"action":"providerSave","provider":"Plex","url":"home.local","token":"fixture"});
    let expected = json!({"url":"http://home.local:32400"});
    assert_eq!(app.action(&save), Some(expected.clone()));
    let path = storage::data_root().unwrap().join("providers.json");
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    assert!(app
        .action(&json!({"action":"providerSave","provider":"Plex","url":"other.local"}))
        .is_none());
    assert_eq!(app.action(&settings), Some(expected));
    let assistant = json!({"action":"providerSave","provider":"Music Assistant","url":"[::1]"});
    assert_eq!(app.action(&assistant).unwrap()["url"], "http://[::1]:8095");
    let search = |private| {
        let route = app
            .action(&json!({"action":"route","message":"play Blue","private":private}))
            .unwrap();
        app.action(&json!({"action":"search","plan":route["plan"]}))
            .unwrap()["providers"]
            .clone()
    };
    assert_eq!(search(false), json!(["Music Assistant", "Plex"]));
    assert_eq!(search(true), json!([]));
    app.action(&json!({"action":"providerSave","provider":"Plex","disconnect":true}))
        .unwrap();
    assert_eq!(search(false), json!(["Music Assistant"]));
    let stale = json!({"action":"providerPlay","provider":"Plex","version":1,"track":"old"});
    assert_eq!(app.action(&stale), Some(json!({"stale":true})));
    assert!(!fs::read_to_string(path).unwrap().contains("fixture"));
}

fn check_replies(app: &Desktop) {
    let reply = |message: &str, results: Value| {
        app.action(&json!({"action":"reply","message":message,"context":{"results":results}}))
            .unwrap()
    };
    assert!(reply("Hello!", json!([]))["answer"]
        .as_str()
        .unwrap()
        .starts_with("Hi!"));
    let rows = json!([{"title":"Blue","detail":"Album"},{"title":"本".repeat(3000)}]);
    assert_eq!(
        reply("What next?", rows)["answer"],
        "From the available results, try Blue — Album."
    );
    assert!(reply("What next?", json!([]))["answer"]
        .as_str()
        .unwrap()
        .contains("folder"));
}

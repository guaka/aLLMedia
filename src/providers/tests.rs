use super::*;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::thread;

pub(super) fn mock(responses: Vec<Value>) -> (Server, thread::JoinHandle<Vec<(String, Value)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        responses
            .into_iter()
            .map(|response| {
                let (mut socket, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&socket);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut headers).unwrap() > 0);
                }
                let length = headers
                    .lines()
                    .find_map(|s| s.strip_prefix("Content-Length: "))
                    .map(|s| s.parse().unwrap())
                    .unwrap_or(0);
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let data = response.to_string();
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{data}",
                    data.len()
                )
                .unwrap();
                (headers, serde_json::from_slice(&body).unwrap_or_default())
            })
            .collect()
    });
    (Server::new(&url, Some("secret".into())).unwrap(), handle)
}

#[test]
fn rejected_login_and_invalid_player_choices() {
    let (server, calls) = mock(vec![
        json!({"success":false}),
        json!({"error_code":401}),
        json!({"error":"offline"}),
    ]);
    let login = json!({"provider":"Music Assistant","username":"fixture","url":server.base});
    assert!(Providers::connect(&login).unwrap()["error"].is_string());
    let assistant = assistant::Assistant(server);
    assert!(assistant.search("Blue").is_none());
    assert!(assistant.play("library://track/4", Some("room")).is_none());
    calls.join().unwrap();
    // The listener has closed; a transport failure must not yield matches.
    assert!(assistant.search("Blue").is_none());
    assert!(assistant.play("bad", None).is_none());
    assert!(assistant.play("library://track/4", Some("")).is_none());
    assert!(Providers::connect(&json!({"provider":"unknown"})).is_none());
    assert!(
        Providers::connect(&json!({"provider":"Plex","url":"file:///bad"})).unwrap()["error"]
            .is_string()
    );
}

// Called only in the temporary HOME created by the desktop session test.
pub(crate) fn check_failed_save() {
    let root = crate::storage::data_root().unwrap();
    assert!(root.join("providers.json").is_dir());
    assert!(Providers::configure(&json!({})).is_none());
    assert!(!root
        .join(format!(".providers-{}", std::process::id()))
        .exists());
}

pub(crate) fn check_desktop_provider(app: &crate::desktop::Desktop) {
    let (server, calls) = mock(vec![
        json!({"MediaContainer":{"Directory":[{"type":"artist"}]}}),
        json!({"MediaContainer":{"Hub":[{"Metadata":[
            {"type":"track","ratingKey":"4","title":"  "},
            {"type":"track","ratingKey":"5","title":"Blue"}
        ]}]}}),
        json!({"MediaContainer":{"Metadata":[{"type":"track",
            "Media":[{"Part":[{"key":"/library/parts/5/music.mp3"}]}]}]}}),
    ]);
    let save =
        json!({"action":"providerSave","provider":"Plex","url":server.base,"token":"fixture"});
    app.action(&save).unwrap();
    assert_eq!(app.action(&json!({"action":"plexStatus"})), Some(json!({"music":true})));
    let plan = Plan::parse("play Blue", None);
    let result = app
        .action(&json!({"action":"providerSearch","provider":"Plex","plan":plan}))
        .unwrap();
    assert_eq!(result["items"].as_array().unwrap().len(), 1);
    let track = &result["items"][0];
    assert_eq!(track["track"], "5");
    let play = json!({"action":"providerPlay","provider":"Plex","track":track["track"],"version":track["version"]});
    let response = app.action(&play).unwrap();
    assert_eq!(
        response["stream"],
        format!(
            "{}/library/parts/5/music.mp3?X-Plex-Token=fixture",
            server.base
        )
    );
    app.action(&json!({"action":"providerSave","provider":"Plex","disconnect":true}))
        .unwrap();
    assert_eq!(app.action(&play), Some(json!({"stale":true})));
    assert_eq!(calls.join().unwrap().len(), 3);
}

#[test]
#[cfg(target_os = "macos")]
fn local_plex_artist() {
    assert!(Command::new("python3")
        .arg("tests/desktop/plex.py")
        .arg(std::env::current_exe().unwrap())
        .status().unwrap().success());
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "requires a configured Plex library and PLEX_TEST_ARTIST; prepares an AVPlayer item without playing"]
fn live_plex_artist() {
    let artist = std::env::var("PLEX_TEST_ARTIST").unwrap();
    let app = crate::desktop::Desktop::new(media_finder::Library::load_for_desktop(vec![]).unwrap());
    assert_eq!(app.action(&json!({"action":"plexStatus"})), Some(json!({"music":true})));
    let query = app.action(&json!({"action":"route","message":format!("{artist} plex")})).unwrap();
    let plan = &query["plan"];
    let search = app.action(&json!({"action":"search","plan":plan})).unwrap();
    assert_eq!(search["providers"], json!(["Plex"]));
    let group = app.action(&json!({"action":"providerSearch","provider":"Plex","plan":plan})).unwrap();
    let items = group["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(items.iter().all(|i| i["detail"].as_str().unwrap().to_lowercase() == artist.to_lowercase()));
    eprintln!("Matched {} artist tracks", items.len());
    let item = &items[0];
    let result = app.action(&json!({"action":"providerPlay","provider":"Plex",
        "track":item["track"],"version":item["version"]})).unwrap();
    // Keep the signed URL off the command line and out of test logs.
    let mut child = Command::new("/usr/bin/swift").arg("tests/desktop/plex.swift")
        .stdin(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    writeln!(child.stdin.take().unwrap(), "{}", result["stream"].as_str().unwrap()).unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn plex_expands_artist_and_album_matches_with_safe_fallback() {
    for (kind, endpoint) in [("artist", "allLeaves"), ("album", "children")] {
        let hubs = json!({"MediaContainer":{"Hub":[{"Metadata":[
            {"type":"track","title":"Loose match","ratingKey":"4"},
            {"type":kind,"title":"Blue","ratingKey":"5"}
        ]}]}});
        let (server, calls) = mock(vec![
            hubs.clone(),
            json!({"MediaContainer":{"Metadata":[{"type":"track","ratingKey":"6","title":"Track","grandparentTitle":"Blue"}]}}),
            hubs, json!({"MediaContainer":{"Metadata":[]}}),
            json!({"MediaContainer":{"Directory":[{"type":"movie"}]}}),
        ]);
        let plex = plex::Plex(server);
        let tracks = plex.search("blue").unwrap();
        assert_eq!(tracks[0].id, "6");
        assert_eq!(tracks[0].artist, "Blue");
        assert_eq!(plex.search("Blue").unwrap()[0].id, "4");
        assert_eq!(plex.music_library(), Some(false));
        let requests = calls.join().unwrap();
        assert!(requests[1].0.starts_with(&format!("GET /library/metadata/5/{endpoint}?")));
    }
}

#[test]
fn empty_results_and_non_track_metadata_cannot_start_playback() {
    let (server, calls) = mock(vec![
        json!({"MediaContainer":{"size":0}}),
        json!({"MediaContainer":{"Metadata":[{"type":"movie"}]}}),
    ]);
    let plex = plex::Plex(server);
    assert!(plex.search("none").unwrap().is_empty());
    assert!(plex.play("9", None).is_none());
    calls.join().unwrap();
}

#[test]
fn assistant_login_checks_queues_and_never_returns_password() {
    let (server, requests) = mock(vec![
        json!({"success":true,"token":"issued"}),
        json!({"result":[]}),
    ]);
    let result = Providers::connect(&json!({"provider":"Music Assistant","url":server.base,
        "username":"user","password":"private password"}))
    .unwrap();
    assert_eq!(result, json!({"url":server.base,"token":"issued"}));
    let calls = requests.join().unwrap();
    assert!(calls[0].0.starts_with("POST /auth/login "));
    assert_eq!(
        calls[0].1["credentials"],
        json!({"username":"user","password":"private password"})
    );
    assert!(calls[1].0.contains("Authorization: Bearer issued"));
    assert_eq!(calls[1].1["command"], "player_queues/all");
}

#[test]
fn connection_checks_reject_unrelated_servers() {
    let (server, requests) = mock(vec![json!({"ok":true}), json!({"ok":true}),
        json!({"MediaContainer":{"Directory":[{"type":"movie"}]}}),
        json!({"MediaContainer":{"Directory":[{"type":"artist"}]}})]);
    for service in ["Plex", "Music Assistant"] {
        assert!(Providers::connect(
            &json!({"provider":service,"token":"example","url":server.base})
        )
        .is_none());
    }
    let result = Providers::connect(&json!({"provider":"Plex","token":"example","url":server.base})).unwrap();
    assert!(result["error"].as_str().unwrap().contains("No music library"));
    let connected = Providers::connect(&json!({"provider":"Plex","token":"example","url":server.base})).unwrap();
    assert_eq!(connected, json!({"url":server.base,"token":"example"}));
    let calls = requests.join().unwrap();
    assert!(calls[0].0.starts_with("GET /library/sections "));
    assert!(calls[0].0.contains("X-Plex-Token: example"));
}

#[test]
fn assistant_search_choose_and_send() {
    let (server, requests) = mock(vec![
        json!({"tracks":[{"name":"Blue","uri":"library://track/4","artists":[{"name":"Artist"}]},
            {"name":"\u{1}","uri":"library://track/9"},
            {"name":"External","uri":"https://other.invalid"}]}),
        json!([{"queue_id":"offline","available":false},{"queue_id":"room","display_name":"Kitchen"}]),
        Value::Null,
    ]);
    let providers = Providers(vec![Box::new(assistant::Assistant(server))]);
    assert_eq!(providers.get("Music Assistant").unwrap().music_library(), None);
    let mut plan = Plan {
        term: "Blue".into(),
        kind: "music".into(),
        ..Plan::default()
    };
    assert_eq!(providers.names(&plan), json!(["Music Assistant"]));
    let scoped = Plan::parse("Blue plex", None);
    assert_eq!(providers.names(&scoped), json!([]));
    assert!(providers.search("Music Assistant", &scoped).is_none());
    plan.private = true;
    assert_eq!(providers.names(&plan), json!([]));
    assert!(providers.search("Music Assistant", &plan).is_none());
    plan.private = false;
    plan.kind = "movie".into();
    assert!(providers.search("Music Assistant", &plan).is_none());
    plan.kind = "any".into();
    let result = providers.search("Music Assistant", &plan).unwrap();
    assert_eq!(result["items"].as_array().unwrap().len(), 1);
    assert!(!result.to_string().contains("secret"));
    let mut play = json!({"provider":"Music Assistant","track":result["items"][0]["track"]});
    let choices = providers.play(&play).unwrap();
    assert_eq!(choices["targets"], json!([{"name":"Kitchen","id":"room"}]));
    play["target"] = json!("room");
    assert_eq!(providers.play(&play).unwrap()["sent"], true);
    let calls = requests.join().unwrap();
    for (headers, _) in &calls {
        assert!(headers.starts_with("POST /api "));
        assert!(headers.contains("Authorization: Bearer secret"));
    }
    assert_eq!(calls[0].1["args"]["search_query"], "Blue");
    assert_eq!(calls[1].1["command"], "player_queues/all");
    assert_eq!(calls[2].1["command"], "player_queues/play_media");
    assert_eq!(
        calls[2].1["args"],
        json!({"queue_id":"room","media":"library://track/4","option":"play"})
    );
}

#[test]
fn plex_resolves_only_server_parts() {
    let metadata = |key: &str| json!({"MediaContainer":{"Metadata":[{"type":"track","Media":[{"Part":[{"key":key}]}]}]}});
    let (server, requests) = mock(vec![
        json!({"MediaContainer":{"Hub":[{"Metadata":[{"type":"track","ratingKey":"7","title":"A & B"},
            {"type":"movie","ratingKey":"8","title":"A & B"}]}]}}),
        metadata("/library/parts/9/10/file.mp3"),
        metadata("/library/parts/9/../../admin"),
    ]);
    let base = server.base.clone();
    let plex = plex::Plex(server);
    let tracks = plex.search("A & B").unwrap();
    assert_eq!(tracks.len(), 1);
    assert!(plex.play("../7", None).is_none());
    let expected = format!("{base}/library/parts/9/10/file.mp3?X-Plex-Token=secret");
    assert!(matches!(plex.play(&tracks[0].id, None), Some(Playback::Stream(url)) if url == expected));
    assert!(plex.play("7", None).is_none());
    let calls = requests.join().unwrap();
    assert!(calls[0].0.contains("query=A%20%26%20B"));
    assert!(calls[1].0.starts_with("GET /library/metadata/7 "));
    assert!(calls
        .iter()
        .all(|(headers, _)| headers.contains("X-Plex-Token: secret")));
}

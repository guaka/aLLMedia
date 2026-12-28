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
    assert_eq!(calls.join().unwrap().len(), 2);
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
    let (server, requests) = mock(vec![json!({"ok":true}), json!({"ok":true})]);
    for service in ["Plex", "Music Assistant"] {
        assert!(Providers::connect(
            &json!({"provider":service,"token":"example","url":server.base})
        )
        .is_none());
    }
    let calls = requests.join().unwrap();
    assert!(calls[0].0.starts_with("GET /library/sections "));
    assert!(calls[0].0.contains("X-Plex-Token: example"));
}

#[test]
fn assistant_search_choose_and_send() {
    let (server, requests) = mock(vec![
        json!({"tracks":[{"name":"Blue","uri":"library://track/4","artists":[{"name":"Artist"}]},
            {"name":"External","uri":"https://other.invalid"}]}),
        json!([{"queue_id":"offline","available":false},{"queue_id":"room","display_name":"Kitchen"}]),
        Value::Null,
    ]);
    let providers = Providers(vec![Box::new(assistant::Assistant(server))]);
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
    let Some(Playback::Stream(url)) = plex.play(&tracks[0].id, None) else {
        panic!()
    };
    assert_eq!(
        url,
        format!("{base}/library/parts/9/10/file.mp3?X-Plex-Token=secret")
    );
    assert!(plex.play("7", None).is_none());
    let calls = requests.join().unwrap();
    assert!(calls[0].0.contains("query=A%20%26%20B"));
    assert!(calls[1].0.starts_with("GET /library/metadata/7 "));
    assert!(calls
        .iter()
        .all(|(headers, _)| headers.contains("X-Plex-Token: secret")));
}

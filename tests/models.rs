use media_finder::Library;
use std::sync::Mutex;

#[test]
fn catalog_is_newest_first() {
    let session = Mutex::new(Library::load(vec![]).unwrap());
    let state = Library::models(&session, "model", "");
    let models = state["models"].as_array().unwrap();
    let expected = [
        ("minicpm5-15b", "MiniCPM5 15B A2.5B", 9116, "2026-12-03"),
        ("lfm3", "LFM3 1.7B", 982, "2026-10-27"),
        ("bolt-e4b", "Nemotron 3.5 Bolt E4B", 5060, "2026-10-23"),
        ("minicpm5-2b", "MiniCPM5 2B", 1660, "2026-09-07"),
        ("lfm25-26b", "LFM 2.5 2.6B", 1674, "2026-08-04"),
        ("lfm25-8b", "LFM 2.5 8B A1B", 5156, "2026-05-28"),
        ("minicpm5-1b", "MiniCPM5 1B", 848, "2026-05-19"),
        ("gemma4-e2b", "Gemma 4 E2B", 3107, "2026-04-02"),
        ("gemma4-e4b", "Gemma 4 E4B", 4977, "2026-04-02"),
        ("lfm25", "LFM 2.5 350M", 229, "2026-03-31"),
        ("qwen35", "Qwen3.5 0.8B", 533, "2026-03-02"),
        ("qwen35-2b", "Qwen3.5 2B", 1281, "2026-03-02"),
        ("qwen35-4b", "Qwen3.5 4B", 2741, "2026-03-02"),
        ("qwen35-9b", "Qwen3.5 9B", 5681, "2026-03-02"),
        ("lfm25-12b", "LFM 2.5 1.2B Instruct", 731, "2026-01-07"),
        ("default", "Qwen3 0.6B", 397, "2025-04-29"),
    ];
    assert_eq!(models.len(), expected.len());
    for pair in models.windows(2) {
        assert!(pair[0]["released"].as_str().unwrap() >= pair[1]["released"].as_str().unwrap());
    }
    for (id, name, mb, released) in expected {
        let model = models.iter().find(|m| m["id"] == id).expect(id);
        assert_eq!(model["name"], name, "{id}");
        assert_eq!(model["mb"], mb, "{id}");
        assert_eq!(model["released"], released, "{id}");
    }
}

#[test]
fn reject_invalid_model_changes() {
    // Even rejected changes can create the Models directory. Isolate HOME per process.
    let Some(home) = std::env::var_os("ALLMEDIA_OFFLINE_TEST_HOME") else {
        let home = std::env::temp_dir().join(format!("allmedia-offline-{}", std::process::id()));
        std::fs::create_dir(&home).unwrap();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "reject_invalid_model_changes"])
            .env("HOME", &home)
            .env("ALLMEDIA_OFFLINE_TEST_HOME", &home)
            .env_remove("MEDIA_FINDER_KEYWORDS_ONLY")
            .status();
        std::fs::remove_dir_all(home).unwrap();
        assert!(result.unwrap().success());
        return;
    };
    assert_eq!(std::env::var_os("HOME").unwrap(), home);
    let session = Mutex::new(Library::load(vec![]).unwrap());
    let state = Library::models(&session, "model", "");
    for (action, id, error) in [
        ("unknown", "lfm25", "Unknown model action."),
        ("downloadModel", "../not-a-model", "Unknown model."),
        ("downloadModel", "https://example.com/model", "Unknown model."),
        ("useModel", "", "Unknown model."),
        ("removeModel", "../lfm25", "Unknown model."),
        ("removeModel", "off", "Unknown model."),
    ] {
        let mut result = Library::models(&session, action, id);
        let error = if state["enabled"] == true { error } else { "Local models are disabled." };
        assert_eq!(result.as_object_mut().unwrap().remove("error").unwrap(), error, "{action} {id}");
        assert_eq!(result, state, "{action} {id}");
    }
}

#[test]
#[ignore = "downloads 229 MB; requires verified local runtime and sandbox"]
fn download_switch_and_remove() {
    // This test must never write to the real model store.
    let home = std::env::temp_dir().join(format!("allmedia-model-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "isolated_model_session"])
        .env("HOME", &home)
        .env("ALLMEDIA_TEST_HOME", &home)
        .status();
    std::fs::remove_dir_all(home).unwrap();
    assert!(result.unwrap().success());
}

#[test]
#[ignore = "only run via download_switch_and_remove"]
fn isolated_model_session() {
    let Ok(home) = std::env::var("ALLMEDIA_TEST_HOME") else {
        return;
    };
    assert_eq!(std::env::var("HOME").unwrap(), home);
    let session = Mutex::new(Library::load(vec![]).unwrap());
    let update = |action, id| Library::models(&session, action, id);
    let state = update("downloadModel", "lfm25");
    assert_eq!(state["active"], "lfm25", "{state}");
    assert!(update("removeModel", "lfm25")["error"].is_string());
    let reopened = Library::load(vec![]).unwrap();
    assert_eq!(reopened.model_name(), Some("LFM 2.5 350M"));
    assert!(reopened.answer("Recommend a book.", "").is_some());
    assert_eq!(update("useModel", "off")["active"], "off");
    assert_eq!(Library::load(vec![]).unwrap().model_name(), None);
    assert!(update("removeModel", "lfm25")["error"].is_null());
    assert!(update("useModel", "lfm25")["error"].is_string());
}

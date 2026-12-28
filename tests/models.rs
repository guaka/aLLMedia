use media_finder::Library;
use std::sync::Mutex;

#[test]
fn list_models_and_reject_unknown_downloads() {
    let session = Mutex::new(Library::load(vec![]).unwrap());
    let state = Library::models(&session, "model", "");
    assert_eq!(state["models"].as_array().unwrap().len(), 4);
    let result = Library::models(&session, "downloadModel", "../not-a-model");
    assert!(result["error"].is_string());
    assert_eq!(result["active"], state["active"]);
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

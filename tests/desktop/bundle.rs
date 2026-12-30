use crate::{conversation::Plan, inference, Library};
use std::{env, fs, process::Command, sync::Mutex};

// Re-exec the test binary in an isolated app layout. Exercise the real sandbox
// and pipe handling with a deterministic helper, without installing a runtime.
#[test]
fn sandboxed_fixture() {
    if let Some(home) = env::var_os("ALLMEDIA_TEST_BUNDLE") {
        assert_eq!(
            inference::root(),
            std::path::Path::new(&home).join("Fixture.app/Contents/Resources")
        );
        assert_eq!(env::var_os("HOME"), Some(home));
        check_model();
        return;
    }
    let mut nonce = [0; 8];
    getrandom::getrandom(&mut nonce).unwrap();
    // The sandbox uses literal paths, so resolve /var to /private/var.
    let home = env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("bundle-{}", u64::from_ne_bytes(nonce)));
    let bundle = home.join("Fixture.app/Contents");
    for sub in ["MacOS", "Helpers", "Resources/scripts", "Resources/.local"] {
        fs::create_dir_all(bundle.join(sub)).unwrap();
    }
    fs::write(bundle.join("Info.plist"), "<plist><dict/></plist>").unwrap();
    fs::write(bundle.join("Resources/scripts/search.gbnf"), "").unwrap();
    fs::write(bundle.join("Resources/.local/model"), "truncated").unwrap();
    let binary = bundle.join("MacOS/test");
    fs::copy(env::current_exe().unwrap(), &binary).unwrap();
    assert!(Command::new("clang")
        .args(["tests/desktop/completion.c", "-o"])
        .arg(bundle.join("Helpers/llama-completion"))
        .status()
        .unwrap()
        .success());
    let mut cmd = Command::new(binary);
    cmd.args(["--exact", "bundle::sandboxed_fixture"])
        .env("HOME", &home)
        .env("ALLMEDIA_TEST_BUNDLE", &home)
        .env_remove("MEDIA_FINDER_KEYWORDS_ONLY");
    let disabled = cmd.env("MEDIA_FINDER_KEYWORDS_ONLY", "1").status().unwrap();
    cmd.env_remove("MEDIA_FINDER_KEYWORDS_ONLY");
    let failed = cmd.env("FIXTURE_MODEL", "").status().unwrap();
    let bad = cmd.env("FIXTURE_MODEL", "bad").status().unwrap();
    let ok = cmd.env("FIXTURE_MODEL", "abc").status().unwrap();
    let ran = home
        .join("Library/Application Support/aLLMedia/Models/selected")
        .exists();
    fs::remove_dir_all(home).unwrap();
    assert!(disabled.success() && failed.success() && bad.success() && ok.success() && ran);
}

fn check_model() {
    let session = Mutex::new(Library::load(vec![]).unwrap());
    let change = |action, id| Library::models(&session, action, id);
    if env::var_os("MEDIA_FINDER_KEYWORDS_ONLY").is_some() {
        assert_eq!(change("model", "")["enabled"], false);
        assert_eq!(
            change("useModel", "fixture")["error"],
            "Local models are disabled."
        );
        return;
    }
    assert!(inference::available());
    assert!(!inference::setup_runtime());
    assert_eq!(
        change("unsupported", "fixture")["error"],
        "Unknown model action."
    );
    assert!(change("useModel", "fixture")["error"].is_string());
    let state = change("downloadModel", "fixture");
    assert_eq!(Library::model_progress("fixture").unwrap()["received"], 0);
    let fixture = env::var("FIXTURE_MODEL").unwrap();
    if fixture.is_empty() {
        assert_eq!(state["active"], "off");
        assert!(state["error"].as_str().unwrap().contains("Download failed"));
        return;
    }
    if fixture == "bad" {
        assert_eq!(state["active"], "off");
        assert!(state["error"]
            .as_str()
            .unwrap()
            .contains("verification failed"));
        return;
    }
    assert_eq!(state["active"], "fixture");
    // Run the same reply and extraction contract as the opt-in model check.
    inference::tests::real_model();
    let cold = Mutex::new(Library::load_for_desktop(vec![]).unwrap());
    assert_eq!(
        Library::models(&cold, "restoreModel", "")["active"],
        "fixture"
    );
    assert!(change("removeModel", "fixture")["error"].is_string());
    assert!(change("useModel", "fixture").get("error").is_none());
    let mut reopened = Library::load(vec![]).unwrap();
    assert_eq!(reopened.model_name(), Some("Fixture"));
    let file = inference::root().join("Blue.wav");
    fs::write(&file, b"RIFF\x24\0\0\0WAVE").unwrap();
    assert_eq!(reopened.find(&Plan::parse("Blue", None))["fallback"], true);
    reopened.add_audio(&file).unwrap();
    let query = reopened
        .query(r#"{"q":"Blue","ai":true,"kind":"any"}"#)
        .unwrap();
    assert_eq!(query["used"], true);
    assert_eq!(query["items"][0]["title"], "Blue.wav");
    let result = reopened.find(&Plan::parse("Blue", None));
    assert_eq!(result["used"], true);
    assert_eq!(result["items"][0]["title"], "Blue.wav");
    assert_eq!(reopened.find(&Plan::parse("Other", None))["fallback"], true);
    assert_eq!(reopened.answer("why", "").as_deref(), Some("Fixture reply"));
    for question in ["", "<|", "hidden-output", "long-output", "failed-run"] {
        assert!(reopened.answer(question, "").is_none());
    }
    assert_eq!(change("useModel", "off")["active"], "off");
    assert!(change("removeModel", "default")["error"].is_string());
    assert!(inference::root().join(".local/model").is_file());
    fs::remove_file(inference::root().join(".local/model")).unwrap();
    assert!(change("useModel", "default")["error"].is_string());
    assert!(change("removeModel", "fixture").get("error").is_none());
    assert!(change("removeModel", "fixture")["error"].is_string());
    let helper = inference::root()
        .with_file_name("Helpers")
        .join("llama-completion");
    fs::remove_file(helper).unwrap();
    let unavailable = change("downloadModel", "fixture");
    assert_eq!(unavailable["active"], "off");
    assert!(unavailable["error"].as_str().unwrap().contains("runtime"));
}

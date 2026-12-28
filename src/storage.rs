use std::path::PathBuf;

pub fn data_root() -> Option<PathBuf> {
    app_directory(
        PathBuf::from(std::env::var_os("HOME")?),
        cfg!(target_os = "macos"),
    )
}

fn app_directory(home: PathBuf, macos: bool) -> Option<PathBuf> {
    if !home.is_absolute() {
        return None;
    }
    Some(home.join(if macos {
        "Library/Application Support/aLLMedia"
    } else {
        ".local/share/aLLMedia"
    }))
}

#[test]
fn platform_data_paths_require_an_absolute_home() {
    assert_eq!(app_directory("relative".into(), true), None);
    assert_eq!(
        app_directory("/home/test".into(), false).unwrap(),
        PathBuf::from("/home/test/.local/share/aLLMedia")
    );
    assert_eq!(
        app_directory("/Users/test".into(), true).unwrap(),
        PathBuf::from("/Users/test/Library/Application Support/aLLMedia")
    );
}

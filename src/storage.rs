use std::path::PathBuf;

pub fn data_root() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    if !home.is_absolute() {
        return None;
    }
    Some(home.join(if cfg!(target_os = "macos") {
        "Library/Application Support/aLLMedia"
    } else {
        ".local/share/aLLMedia"
    }))
}

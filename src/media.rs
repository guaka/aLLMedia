use std::path::Path;

pub fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}
fn episode(path: &Path) -> bool {
    let path = path.to_string_lossy().to_ascii_lowercase();
    let digits = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    path.match_indices('s').any(|(i, _)| {
        let rest = &path[i + 1..];
        if let Some(number) = rest.strip_prefix("eason") {
            return digits(number.trim_start_matches([' ', '-', '_']));
        }
        digits(rest)
            && rest
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .strip_prefix('e')
                .is_some_and(digits)
    })
}

pub fn classify(path: &Path, filter: &str) -> Option<&'static str> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    Some(match ext.as_str() {
        "epub" | "pdf" => "book",
        "flac" | "mp3" | "ogg" | "wav" | "m4a" => "music",
        "mp4" | "mkv" | "webm" | "m4v" | "mov" => match filter {
            "series" => "series",
            "any" if episode(path) => "series",
            _ => "movie",
        },
        _ => return None,
    })
}

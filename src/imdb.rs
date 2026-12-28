// Fixed metadata endpoint. Never forward provider URLs, HTML or credentials.
use serde_json::{json, Value};
use std::io::Read;
fn endpoint(query: &str) -> Option<String> {
    let term = query.trim().to_lowercase();
    if term.is_empty() || term.len() > 640 || term.chars().any(char::is_control) {
        return None;
    }
    let first = term
        .chars()
        .find(|c| c.is_ascii_alphanumeric())
        .unwrap_or('x');
    let slug: String = term
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    Some(format!(
        "https://v3.sg.media-imdb.com/suggestion/{first}/{slug}.json"
    ))
}
fn parse(raw: &[u8]) -> Option<Value> {
    let root: Value = serde_json::from_slice(raw).ok()?;
    let mut items = Vec::new();
    for row in root["d"].as_array()?.iter().take(30) {
        if !matches!(row["qid"].as_str(), Some("movie" | "tvMovie" | "short")) {
            continue;
        }
        let (Some(id), Some(label)) = (row["id"].as_str(), row["l"].as_str()) else {
            continue;
        };
        if !valid_id(id) || label.is_empty() {
            continue;
        }
        items.push(json!({"id":id,"title":label.chars().take(200).collect::<String>(),"year":row["y"].as_u64().filter(|y| (1870..=2200).contains(y)), "cast":row["s"].as_str().unwrap_or("").chars().take(180).collect::<String>()}));
        if items.len() == 8 {
            break;
        }
    }
    Some(Value::Array(items))
}
pub fn valid_id(id: &str) -> bool {
    id.strip_prefix("tt")
        .is_some_and(|s| (7..=12).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))
}
pub fn search(query: &str) -> Option<Value> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--proto",
            "=https",
            "--max-time",
            "5",
            "--max-filesize",
            "524288",
            "--fail",
            "--silent",
            &endpoint(query)?,
        ])
        .env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut raw = Vec::new();
    let read = child.stdout.take()?.take(524289).read_to_end(&mut raw);
    if !child.wait().ok()?.success() || read.is_err() || raw.len() > 524288 {
        return None;
    }
    parse(&raw)
}
#[test]
fn filters() {
    assert!(endpoint("../x?")
        .unwrap()
        .ends_with("/x/%2E%2E%2Fx%3F.json"));
    assert!(!valid_id("tt1234567/evil"));
    let data=parse(br#"{"d":[{"qid":"movie","id":"tt1160419","l":"Dune","y":2021},{"qid":"movie","id":"../x","l":"Bad"},{"qid":"tvSeries","id":"tt1234567","l":"Show"}]}"#).unwrap();
    assert_eq!(data.as_array().unwrap().len(), 1);
}

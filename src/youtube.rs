use serde_json::{json, Value};
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Duration;
use wait_timeout::ChildExt;

fn valid(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

pub fn metadata(id: &str) -> Option<Value> {
    if !valid(id) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let helper = exe.parent()?.parent()?.join("Helpers/yt-dlp");
    let mut child = Command::new(helper)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-cache-dir",
            "--no-playlist",
            "--simulate",
            "--skip-download",
            "--socket-timeout",
            "5",
            "--retries",
            "0",
            "--extractor-retries",
            "0",
            "--print",
            "%(.{channel,duration,availability})j",
            "--",
        ])
        .arg(format!("https://www.youtube.com/watch?v={id}"))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.take(8193).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    });
    let completed = match child.wait_timeout(Duration::from_secs(18)) {
        Ok(Some(status)) => status.success(),
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            false
        }
    };
    if !completed {
        return None;
    }
    let bytes = reader.join().ok()??;
    if bytes.len() > 8192 {
        return None;
    }
    let info: Value = serde_json::from_slice(&bytes).ok()?;
    Some(json!({
        "channel":info["channel"].as_str().map(|s|s.chars().take(120).collect::<String>()),
        "duration":info["duration"].as_f64().filter(|v|*v>0.0 && *v<1e8),
        "availability":info["availability"].as_str().filter(|s|matches!(*s,"public"|"unlisted"|"private"|"needs_auth"|"subscriber_only"|"premium_only"))
    }))
}
#[test]
fn accepts_only_video_ids() {
    assert!(valid("a_b-1234567"));
    for id in ["", "../12345678", "--exec=test", "abc123456789"] {
        assert!(!valid(id))
    }
}

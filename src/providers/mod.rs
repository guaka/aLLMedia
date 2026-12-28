//! Opt-in music providers. Only explicit result selections can start playback.
mod assistant;
mod connect;
mod plex;
#[cfg(test)]
pub(crate) mod tests;

use media_finder::conversation::Plan;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, Stdio};

struct Track {
    id: String,
    title: String,
    artist: String,
}

enum Playback {
    Stream(String),
    Choose(Vec<(String, String)>),
    Sent,
}

trait Provider: Send + Sync {
    fn name(&self) -> &'static str;
    fn music_library(&self) -> Option<bool> { None }
    fn search(&self, term: &str) -> Option<Vec<Track>>;
    fn play(&self, id: &str, target: Option<&str>) -> Option<Playback>;
}

pub struct Providers(Vec<Box<dyn Provider>>);

fn eligible(plan: &Plan) -> bool {
    !plan.private && plan.accepts("music") && (1..=640).contains(&plan.term.len())
}

fn label(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect()
}

impl Providers {
    fn configure(config: &Value) -> Option<Value> {
        use std::os::unix::fs::OpenOptionsExt;
        let root = crate::storage::data_root()?;
        let file = root.join("providers.json");
        if config.is_null() {
            return match std::fs::read(file) {
                Ok(bytes) => serde_json::from_slice::<Value>(&bytes)
                    .ok()
                    .filter(Value::is_object),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(json!({})),
                _ => None,
            };
        }
        config.as_object()?;
        for prefix in ["MUSIC_ASSISTANT", "PLEX"] {
            let url = &config[format!("{prefix}_BASE_URL")];
            let token = &config[format!("{prefix}_TOKEN")];
            if url.is_null() && token.is_null() {
                continue;
            }
            if prefix == "PLEX" && !token.is_string() {
                return None;
            }
            Server::new(url.as_str()?, token.as_str().map(String::from))?;
        }
        std::fs::create_dir_all(&root).ok()?;
        let tmp = root.join(format!(".providers-{}", std::process::id()));
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .ok()?;
        if out
            .write_all(config.to_string().as_bytes())
            .and_then(|_| std::fs::rename(&tmp, file))
            .is_err()
        {
            let _ = std::fs::remove_file(tmp);
            return None;
        }
        Some(json!({"ok":true}))
    }

    pub fn load() -> Self {
        let config = Self::configure(&Value::Null).unwrap_or_default();
        // Keep each credential paired with its origin, even for partial overrides.
        let settings = |prefix: &str| {
            let base = format!("{prefix}_BASE_URL");
            let token = format!("{prefix}_TOKEN");
            if let Ok(url) = std::env::var(&base) {
                return Server::new(&url, std::env::var(token).ok());
            }
            Server::new(
                config[base].as_str()?,
                config[token].as_str().map(String::from),
            )
        };
        let mut providers: Vec<Box<dyn Provider>> = vec![];
        if let Some(server) = settings("MUSIC_ASSISTANT") {
            providers.push(Box::new(assistant::Assistant(server)));
        }
        if let Some(server) = settings("PLEX").filter(|s| s.token.is_some()) {
            providers.push(Box::new(plex::Plex(server)));
        }
        Self(providers)
    }

    pub fn names(&self, plan: &Plan) -> Value {
        if !eligible(plan) {
            return json!([]);
        }
        json!(self.0.iter().map(|p| p.name()).filter(|name| !plan.plex_only || *name == "Plex").collect::<Vec<_>>())
    }

    fn get(&self, name: &str) -> Option<&dyn Provider> {
        self.0.iter().find(|p| p.name() == name).map(Box::as_ref)
    }

    pub fn plex_status(&self) -> Option<Value> {
        Some(json!({"music":self.get("Plex")?.music_library()?}))
    }

    pub fn search(&self, name: &str, plan: &Plan) -> Option<Value> {
        if !eligible(plan) || (plan.plex_only && name != "Plex") {
            return None;
        }
        let items: Vec<_> = self
            .get(name)?
            .search(&plan.term)?
            .into_iter()
            .filter_map(|t| {
                let title = label(&t.title);
                if title.is_empty() {
                    return None;
                }
                Some(json!({"source":name,"kind":"music","track":t.id,
                    "title":title,"detail":label(&t.artist)}))
            })
            .take(10)
            .collect();
        Some(json!({"source":name,"items":items}))
    }

    pub fn play(&self, request: &Value) -> Option<Value> {
        let provider = self.get(request["provider"].as_str()?)?;
        Some(
            match provider.play(request["track"].as_str()?, request["target"].as_str())? {
                Playback::Stream(url) => json!({"stream":url}),
                Playback::Choose(choices) => json!({"targets":choices.into_iter().map(|(id,name)|
                json!({"id":id,"name":label(&name)})).collect::<Vec<_>>()}),
                Playback::Sent => json!({"sent":true}),
            },
        )
    }
}

struct Server {
    base: String,
    token: Option<String>,
}

impl Server {
    fn new(base: &str, token: Option<String>) -> Option<Self> {
        let base = base.trim_end_matches('/');
        let host = base
            .strip_prefix("https://")
            .or_else(|| base.strip_prefix("http://"))?;
        if host.is_empty()
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
            || token.as_ref().is_some_and(|s| {
                s.is_empty() || s.len() > 4096 || !s.bytes().all(|b| b.is_ascii_graphic())
            })
        {
            return None;
        }
        Some(Self {
            base: base.to_owned(),
            token,
        })
    }

    // Send credentials on stdin, never in curl's argument list. No redirects.
    fn request(&self, path: &str, header: &str, body: Option<Value>) -> Option<Value> {
        self.send(path, header, body, &[])
    }

    fn send(&self, path: &str, header: &str, body: Option<Value>, extra: &[&str]) -> Option<Value> {
        const LIMIT: u64 = 4 * 1024 * 1024;
        let mut cmd = Command::new("/usr/bin/curl");
        cmd.env_clear().args([
            "-q",
            "-gsSf",
            "--proto",
            "=http,https",
            "--max-time",
            "12",
            "--max-filesize",
            &LIMIT.to_string(),
            "-H",
            "Accept: application/json",
            "--url",
            &format!("{}{path}", self.base),
        ]);
        cmd.args(extra);
        // Login bodies contain a password. Use stdin for those requests too.
        let login = path == "/auth/login";
        if login {
            cmd.args([
                "-H",
                "Content-Type: application/json",
                "--data-binary",
                "@-",
            ]);
        } else {
            cmd.args(["-H", "@-"]);
        }
        if let Some(data) = body.as_ref().filter(|_| !login) {
            cmd.args([
                "-H",
                "Content-Type: application/json",
                "--data-raw",
                &data.to_string(),
            ]);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut input = child.stdin.take()?;
        if login {
            let _ = serde_json::to_writer(&mut input, &body);
        } else if let Some(token) = &self.token {
            let _ = writeln!(input, "{header}{token}");
        }
        drop(input);
        let mut bytes = vec![];
        let read = child.stdout.take()?.take(LIMIT + 1).read_to_end(&mut bytes);
        if !child.wait().ok()?.success() || read.is_err() || bytes.len() as u64 > LIMIT {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    }
}

//! Only catalog IDs cross the desktop bridge. Downloads never modify the app bundle.
use crate::{inference, storage, Library};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};

pub(crate) struct Model {
    pub id: &'static str,
    name: &'static str,
    description: &'static str,
    bytes: u64,
    digest: &'static str,
    source: &'static str,
}

static MODELS: &[Model] = &[
    Model {
        id: "default",
        name: "Qwen3 0.6B",
        description: "Original assistant for library searches and short replies.",
        bytes: 396705472,
        digest: "ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a",
        source: "unsloth/Qwen3-0.6B-GGUF/resolve/main/Qwen3-0.6B-Q4_K_M.gguf",
    },
    Model {
        id: "lfm25",
        name: "LFM 2.5 350M",
        description: "Smallest download for simple title and artist searches.",
        bytes: 229312224,
        digest: "7e6f72643caafc9a68256686638c4d7916f2cec76d1df478d4c3ddcd95a6aed4",
        source: "LiquidAI/LFM2.5-350M-GGUF/resolve/main/LFM2.5-350M-Q4_K_M.gguf",
    },
    Model {
        id: "qwen35",
        name: "Qwen3.5 0.8B",
        description: "Ask about books, films and music using text.",
        bytes: 532517120,
        digest: "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517",
        source: "unsloth/Qwen3.5-0.8B-GGUF/resolve/main/Qwen3.5-0.8B-Q4_K_M.gguf",
    },
    Model {
        id: "lfm3",
        name: "LFM3 1.7B",
        description: "Try longer conversations and media recommendations.",
        bytes: 982212384,
        digest: "13510b2a6e07aef3aa2dd0ba31ca4e7f3924da8bd902bb7a021fed2cf2ec5017",
        source: "Mungert/LFM3-1.7B-GGUF/resolve/main/LFM3-1.7B-q4_0.gguf",
    },
];

fn directory() -> Option<PathBuf> {
    Some(storage::data_root()?.join("Models"))
}

fn lookup(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

impl Model {
    fn download_path(&self) -> Option<PathBuf> {
        Some(directory()?.join(format!("{}.gguf", self.id)))
    }

    pub fn path(&self) -> Option<PathBuf> {
        if self.id == "default" {
            let original = inference::root().join(".local/model");
            if original.is_file() {
                return Some(original);
            }
        }
        self.download_path()
    }

    fn verified(&self, path: &Path) -> bool {
        let Ok(mut file) = File::open(path) else {
            return false;
        };
        let mut digest = Sha256::new();
        file.metadata()
            .is_ok_and(|s| s.is_file() && s.len() == self.bytes)
            && io::copy(&mut file, &mut digest).ok() == Some(self.bytes)
            && format!("{:x}", digest.finalize()) == self.digest
    }

    fn install(&self) -> Result<(), &'static str> {
        let path = self
            .download_path()
            .ok_or("Missing application data folder.")?;
        let part = path.with_extension(format!("{}.part", std::process::id()));
        let file = File::create_new(&part)
            .map_err(|_| "Cannot create download. Check disk space and permissions.")?;
        let result = Command::new("/usr/bin/curl")
            .args([
                "-q",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "-fsSL",
                "--connect-timeout",
                "15",
                "--max-time",
                "900",
                "--max-filesize",
            ])
            .arg(self.bytes.to_string())
            .arg(format!("https://huggingface.co/{}", self.source))
            .stdout(file)
            .status();
        let outcome = if !result.is_ok_and(|s| s.success()) {
            Err("Download failed. Check your connection and free space, then retry.")
        } else if !self.verified(&part) {
            Err("File verification failed. The download was discarded.")
        } else {
            fs::rename(&part, path).map_err(|_| "Could not save this model.")
        };
        if outcome.is_err() {
            let _ = fs::remove_file(part);
        }
        outcome
    }
}

pub fn selected() -> Option<&'static Model> {
    if !inference::available() {
        return None;
    }
    let choice = directory().and_then(|d| fs::read_to_string(d.join("selected")).ok());
    let model = lookup(choice.as_deref().unwrap_or("default"))?;
    model.verified(&model.path()?).then_some(model)
}

impl Library {
    pub fn model_name(&self) -> Option<&'static str> {
        self.model.map(|m| m.name)
    }

    fn model_list(&self) -> Value {
        let rows: Vec<_> = MODELS
            .iter()
            .map(|m| {
                let path = m.path();
                let installed = path
                    .as_ref()
                    .and_then(|p| p.metadata().ok())
                    .is_some_and(|s| s.is_file() && s.len() == m.bytes);
                json!({"id":m.id,"name":m.name,"detail":m.description,"mb":(m.bytes+500000)/1000000,
                   "installed":installed,"removable":installed && path == m.download_path()})
            })
            .collect();
        json!({"models":rows,"enabled":inference::enabled(),"active":self.model.map_or("off",|m|m.id),
               "name":self.model_name().unwrap_or("Keyword search")})
    }

    pub fn models(session: &Mutex<Self>, action: &str, id: &str) -> Value {
        static CHANGE: Mutex<()> = Mutex::new(());
        let update = || -> Result<(), &'static str> {
            if action == "model" {
                return Ok(());
            }
            let _guard = CHANGE
                .try_lock()
                .map_err(|_| "Another model change is in progress.")?;
            if !inference::enabled() {
                return Err("Local models are disabled.");
            }
            let dir = directory().ok_or("Missing application data folder.")?;
            fs::create_dir_all(&dir).map_err(|_| "Cannot create the Models folder.")?;
            let choice = match (action, id) {
                ("useModel", "off") => None,
                ("removeModel", _) => {
                    let m = lookup(id).ok_or("Unknown model.")?;
                    let library = session.lock().unwrap();
                    if library.model.is_some_and(|a| a.id == id) || m.path() != m.download_path() {
                        return Err("This model cannot be removed.");
                    }
                    return fs::remove_file(m.download_path().unwrap())
                        .map_err(|_| "Could not remove model.");
                }
                ("useModel" | "downloadModel", _) => {
                    let m = lookup(id).ok_or("Unknown model.")?;
                    if action == "downloadModel" {
                        if !inference::available() && !inference::setup_runtime() {
                            return Err("Could not install the verified llama.cpp runtime.");
                        }
                        m.install()?;
                    }
                    if !inference::available() || !m.verified(&m.path().unwrap()) {
                        return Err("Model or runtime verification failed.");
                    }
                    Some(m)
                }
                _ => return Err("Unknown model action."),
            };
            let mut library = session.lock().unwrap();
            let temp = dir.join(format!("selected.{}", std::process::id()));
            File::create_new(&temp)
                .and_then(|mut f| f.write_all(id.as_bytes()))
                .and_then(|_| fs::rename(&temp, dir.join("selected")))
                .map_err(|_| "Could not save the model preference.")?;
            library.model = choice;
            Ok(())
        };
        let result = update();
        let mut state = session.lock().unwrap().model_list();
        if let Err(message) = result {
            state["error"] = json!(message);
        }
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_bounded_and_only_accepts_known_ids() {
        assert!(lookup("../model").is_none());
        assert!(lookup("https://example.com").is_none());
        for m in MODELS {
            assert!(std::ptr::eq(lookup(m.id).unwrap(), m));
            assert!(m.bytes < 1_000_000_000);
            assert_eq!(m.digest.len(), 64);
            assert!(!m.verified(Path::new("Cargo.toml")));
        }
    }
}

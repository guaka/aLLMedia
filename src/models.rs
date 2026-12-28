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
    released: &'static str,
    description: &'static str,
    bytes: u64,
    digest: &'static str,
    source: &'static str,
}

static MODELS: &[Model] = &[
    #[cfg(test)]
    Model {
        id: "fixture", name: "Fixture", released: "2000-01-01", description: "Test model",
        bytes: 3, source: "fixtures/model/resolve/main/fixture.gguf",
        digest: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    },
    Model {
        id: "minicpm5-15b",
        name: "MiniCPM5 15B A2.5B",
        released: "2026-12-03",
        description: "Sparse model · 2.5B active parameters. High memory use.",
        bytes: 9115883936,
        digest: "658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523",
        source: "openbmb/MiniCPM5-15B-A2.5B-GGUF/resolve/main/MiniCPM5-15B-A2.5B-Q4_K_M.gguf",
    },
    Model {
        id: "bolt-e4b",
        name: "Nemotron 3.5 Bolt E4B",
        released: "2026-10-23",
        description: "NVIDIA’s Gemma 4 variant for instruction following.",
        bytes: 5060482240,
        digest: "84ff34f5834b929043f5ae74799e8d562d4056998f6a5923ceb44831e8ad84d6",
        source: "unsloth/NVIDIA-Nemotron-3.5-Bolt-E4B-GGUF/resolve/main/NVIDIA-Nemotron-3.5-Bolt-E4B-UD-Q4_K_XL.gguf",
    },
    Model {
        id: "minicpm5-2b",
        name: "MiniCPM5 2B",
        released: "2026-09-07",
        description: "Compact bilingual chat in Chinese and English.",
        bytes: 1659686400,
        digest: "8bf55bff17df12addafd45052aaeed57f18c331a4644d7bc16af7fbb241adfb8",
        source: "Mungert/MiniCPM5-2B-GGUF/resolve/main/MiniCPM5-2B-q4_k_m.gguf",
    },
    Model {
        id: "minicpm5-1b",
        name: "MiniCPM5 1B",
        released: "2026-05-19",
        description: "The smallest MiniCPM5 option for quick searches.",
        bytes: 847780992,
        digest: "a62d12bccca66b47591a36e0828759202d86263763ab16601cc6ac60960d2cee",
        source: "Mungert/MiniCPM5-1B-GGUF/resolve/main/MiniCPM5-1B-q4_k_m.gguf",
    },
    Model {
        id: "lfm25-26b",
        name: "LFM 2.5 2.6B",
        released: "2026-08-04",
        description: "Try detailed requests with several search criteria.",
        bytes: 1674455040,
        digest: "02a8b7e17487d326e46d68ce0ba24211e1b80a14c4cd0597fa73c1cd697f52ed",
        source: "LiquidAI/LFM2.5-2.6B-GGUF/resolve/main/LFM2.5-2.6B-Q4_K_M.gguf",
    },
    Model {
        id: "lfm25-8b",
        name: "LFM 2.5 8B A1B",
        released: "2026-05-28",
        description: "Mixture of experts with 1B active parameters.",
        bytes: 5155564768,
        digest: "4923ec14f06b968b74d663e5949867d2d9c3bf13a20b8be1a9f9af39989b2bb0",
        source: "LiquidAI/LFM2.5-8B-A1B-GGUF/resolve/main/LFM2.5-8B-A1B-Q4_K_M.gguf",
    },
    Model {
        id: "lfm25-12b",
        name: "LFM 2.5 1.2B Instruct",
        released: "2026-01-07",
        description: "Small instruction model for short requests.",
        bytes: 730895168,
        digest: "b1b3de114215d9507409a662a501a631095a479a419584e8a2ded6304b19b4f5",
        source: "LiquidAI/LFM2.5-1.2B-Instruct-GGUF/resolve/main/LFM2.5-1.2B-Instruct-Q4_K_M.gguf",
    },
    Model {
        id: "gemma4-e2b",
        name: "Gemma 4 E2B",
        released: "2026-04-02",
        description: "Smaller Google model for multilingual conversations.",
        bytes: 3106738272,
        digest: "740185b21d22ceb83a11c3aa62ad5842ef32c70f6096d756bbee85a1e4ec34b8",
        source: "unsloth/gemma-4-E2B-it-GGUF/resolve/main/gemma-4-E2B-it-Q4_K_M.gguf",
    },
    Model {
        id: "gemma4-e4b",
        name: "Gemma 4 E4B",
        released: "2026-04-02",
        description: "Larger Google model for discussing books and films.",
        bytes: 4977171584,
        digest: "85a896a047553e842f25297ee5b031d64ff30147d9c4af17b1e4b394cd1fab87",
        source: "unsloth/gemma-4-E4B-it-GGUF/resolve/main/gemma-4-E4B-it-Q4_K_M.gguf",
    },
    Model {
        id: "qwen35-2b",
        name: "Qwen3.5 2B",
        released: "2026-03-02",
        description: "Multilingual queries with a modest memory footprint.",
        bytes: 1280835840,
        digest: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
        source: "unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf",
    },
    Model {
        id: "qwen35-4b",
        name: "Qwen3.5 4B",
        released: "2026-03-02",
        description: "Try comparing works or refining recommendations.",
        bytes: 2740937888,
        digest: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        source: "unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf",
    },
    Model {
        id: "qwen35-9b",
        name: "Qwen3.5 9B",
        released: "2026-03-02",
        description: "Largest Qwen option here. Replies may take longer.",
        bytes: 5680522464,
        digest: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
        source: "unsloth/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q4_K_M.gguf",
    },
    Model {
        id: "default",
        name: "Qwen3 0.6B",
        released: "2025-04-29",
        description: "Original assistant for library searches and short replies.",
        bytes: 396705472,
        digest: "ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a",
        source: "unsloth/Qwen3-0.6B-GGUF/resolve/main/Qwen3-0.6B-Q4_K_M.gguf",
    },
    Model {
        id: "lfm25",
        name: "LFM 2.5 350M",
        released: "2026-03-31",
        description: "Smallest download for simple title and artist searches.",
        bytes: 229312224,
        digest: "7e6f72643caafc9a68256686638c4d7916f2cec76d1df478d4c3ddcd95a6aed4",
        source: "LiquidAI/LFM2.5-350M-GGUF/resolve/main/LFM2.5-350M-Q4_K_M.gguf",
    },
    Model {
        id: "qwen35",
        name: "Qwen3.5 0.8B",
        released: "2026-03-02",
        description: "Ask about books, films and music using text.",
        bytes: 532517120,
        digest: "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517",
        source: "unsloth/Qwen3.5-0.8B-GGUF/resolve/main/Qwen3.5-0.8B-Q4_K_M.gguf",
    },
    Model {
        id: "lfm3",
        name: "LFM3 1.7B",
        released: "2026-10-27",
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
    pub(crate) fn large(&self) -> bool {
        self.bytes >= 1_000_000_000
    }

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

    fn partial_path(&self) -> Option<PathBuf> {
        Some(self.download_path()?.with_extension(format!("{}.part", std::process::id())))
    }

    fn progress(&self, part: &Path) -> Value {
        let received = fs::metadata(part).map_or(0, |info| info.len().min(self.bytes));
        json!({"received": received, "total": self.bytes})
    }

    fn install(&self) -> Result<(), &'static str> {
        let path = self
            .download_path()
            .ok_or("Missing application data folder.")?;
        let part = self.partial_path().ok_or("Missing application data folder.")?;
        let file = File::create_new(&part)
            .map_err(|_| "Cannot create download. Check disk space and permissions.")?;
        let mut client = Command::new("/usr/bin/curl");
        #[cfg(test)]
        if self.id == "fixture" {
            client = Command::new("/bin/sh");
            client.args(["-c", "test -n \"$FIXTURE_MODEL\" && printf %s \"$FIXTURE_MODEL\""]);
        }
        let result = client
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
                "3600",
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
    fn restore_model(session: &Mutex<Self>, verify: impl FnOnce() -> Option<&'static Model>) {
        // Reading a multi-GB file must not block local searches or library loading.
        let verified = verify();
        session.lock().unwrap().model = verified;
    }

    // Progress is independent of the library lock and the model change lock.
    pub fn model_progress(id: &str) -> Option<Value> {
        let model = lookup(id)?;
        Some(model.progress(&model.partial_path()?))
    }

    pub fn model_name(&self) -> Option<&'static str> {
        self.model.map(|m| m.name)
    }

    fn model_list(&self) -> Value {
        let mut rows: Vec<_> = MODELS
            .iter()
            .map(|m| {
                let path = m.path();
                let installed = path
                    .as_ref()
                    .and_then(|p| p.metadata().ok())
                    .is_some_and(|s| s.is_file() && s.len() == m.bytes);
                json!({"id":m.id,"name":m.name,"released":m.released,"detail":m.description,"mb":(m.bytes+500000)/1000000,
                   "installed":installed,"removable":installed && path == m.download_path()})
            })
            .collect();
        rows.sort_by(|a,b| b["released"].as_str().cmp(&a["released"].as_str()));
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
            if action == "restoreModel" {
                Self::restore_model(session, selected);
                return Ok(());
            }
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
    fn desktop_allows_keyword_search_during_verification() {
        let session = Mutex::new(Library::load_for_desktop(vec![]).unwrap());
        Library::restore_model(&session, || {
            let library = session.try_lock().expect("verification must not lock the library");
            assert!(library.model_name().is_none());
            let result = library.find(&crate::conversation::Plan::parse("local: Dune", None));
            assert_eq!(result["used"], false);
            assert_eq!(result["fallback"], false);
            lookup("lfm3")
        });
        assert_eq!(session.lock().unwrap().model_name(), Some("LFM3 1.7B"));
    }

    #[test]
    fn failed_startup_check_leaves_keyword_search_available() {
        let session = Mutex::new(Library::load_for_desktop(vec![]).unwrap());
        Library::restore_model(&session, || None);
        assert_eq!(session.lock().unwrap().model_list()["active"], "off");
    }
    #[test]
    fn verification_rejects_truncation_and_same_length_corruption() {
        let fixture = Model {
            id: "fixture", name: "Fixture", released: "2026-01-01", description: "",
            bytes: 3, source: "",
            digest: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let mut nonce = [0; 8];
        getrandom::getrandom(&mut nonce).unwrap();
        let dir = std::env::temp_dir().join(format!("model-check-{}", u64::from_ne_bytes(nonce)));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("fixture.gguf");
        assert_eq!(fixture.progress(&path), json!({"received":0,"total":3}));
        assert!(Library::model_progress("../unknown").is_none());
        assert!(!fixture.verified(&path));
        for (contents, valid) in [("abc", true), ("ab", false), ("abd", false), ("abcd", false)] {
            fs::write(&path, contents).unwrap();
            assert_eq!(fixture.progress(&path)["received"], contents.len().min(3));
            assert_eq!(fixture.verified(&path), valid, "{contents}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn catalog_has_distinct_downloads_and_safe_storage_names() {
        let mut sources = std::collections::HashSet::new();
        let mut digests = std::collections::HashSet::new();
        for model in MODELS {
            assert!(sources.insert(model.source));
            assert!(digests.insert(model.digest));
            assert!(!model.id.is_empty());
            assert!(model.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'));
            let parts: Vec<_> = model.source.split('/').collect();
            assert_eq!(parts.len(), 5);
            assert_eq!(&parts[2..4], &["resolve", "main"]);
            assert!(parts.iter().all(|part| !matches!(*part, "" | "." | "..")));
        }
    }
    #[test]
    fn catalog_is_bounded_and_only_accepts_known_ids() {
        assert!(lookup("../model").is_none());
        assert!(lookup("https://example.com").is_none());
        for m in MODELS {
            assert!(std::ptr::eq(lookup(m.id).unwrap(), m));
            assert!((1..10_000_000_000).contains(&m.bytes));
            assert!(m.digest.bytes().all(|c| c.is_ascii_hexdigit()));
            assert!(m.source.ends_with(".gguf"));
            assert_eq!(m.digest.len(), 64);
            assert!(!m.verified(Path::new("Cargo.toml")));
        }
    }
}

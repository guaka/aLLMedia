//! One explicit transfer at a time. Inspection of a magnet never starts a session.
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, Magnet, Session,
    SessionOptions,
};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tokio::time::{sleep, timeout};

const MAX_META: u64 = 4 << 20;
const MAX_TOTAL: u64 = 16 << 30;

enum Source {
    Bytes(Vec<u8>),
    Magnet(String),
}
struct Selection {
    name: String,
    total: u64,
    files: Vec<(usize, PathBuf)>,
}

fn inspect(bytes: &[u8]) -> Option<Selection> {
    if bytes.len() as u64 > MAX_META {
        return None;
    }
    let meta = librqbit::torrent_from_bytes(bytes).ok()?;
    let info = meta.info.data.validate().ok()?;
    let mut total = 0u64;
    let mut files = vec![];
    let mut seen = std::collections::HashSet::new();
    for (index, file) in info.iter_file_details().enumerate() {
        total = total.checked_add(file.len)?;
        if total > MAX_TOTAL || index >= 2048 || file.attrs().symlink || file.symlink_path.is_some()
        {
            return None;
        }
        if file.attrs().padding {
            continue;
        }
        let path = file.filename.to_pathbuf();
        let s = path.to_str()?;
        if s.len() > 800
            || s.split('/').count() > 20
            || s.split('/').any(|p| {
                p.is_empty()
                    || p.starts_with('.')
                    || p.len() > 255
                    || p.contains([':', '\\'])
                    || p.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
            })
            || !seen.insert(s.to_lowercase())
        {
            return None;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if file.len > 0
            && matches!(
                ext.as_str(),
                "mp3"
                    | "ogg"
                    | "wav"
                    | "flac"
                    | "m4a"
                    | "mp4"
                    | "webm"
                    | "mkv"
                    | "mov"
                    | "m4v"
                    | "pdf"
                    | "epub"
            )
        {
            files.push((index, path));
        }
    }
    let name = info
        .name_or_else(|| "Torrent")
        .chars()
        .filter(|c| !c.is_control())
        .take(140)
        .collect();
    Some(Selection { name, total, files })
}

fn magnet(raw: &str) -> Option<String> {
    if raw.len() > 8192 || !raw.starts_with("magnet:?") || raw.chars().any(char::is_control) {
        return None;
    }
    let url = url::Url::parse(raw).ok()?;
    let mut clean = url::Url::parse("magnet:?").ok()?;
    let mut hashes = 0;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "xt" if v.starts_with("urn:btih:") => hashes += 1,
            "tr" if matches!(url::Url::parse(&v).ok()?.scheme(), "https" | "http" | "udp") => {}
            "dn" => {}
            _ => continue,
        }
        clean.query_pairs_mut().append_pair(&k, &v);
    }
    if hashes != 1 {
        return None;
    }
    Magnet::parse(clean.as_str()).ok()?.as_id20()?;
    Some(clean.into())
}

fn root() -> Option<PathBuf> {
    let path = crate::storage::data_root()?.join("Torrents");
    fs::create_dir_all(&path).ok()?;
    fs::symlink_metadata(&path).ok()?.is_dir().then_some(path)
}

// Keep non-media pieces and partial files out of the published folder.
fn publish(dir: &Path, selection: &Selection) -> Option<PathBuf> {
    let out = tempfile::Builder::new()
        .prefix("Media-")
        .tempdir_in(dir.parent()?)
        .ok()?;
    for (_, file) in &selection.files {
        let from = dir.join(file);
        if !fs::symlink_metadata(&from).ok()?.is_file() {
            return None;
        }
        let to = out.path().join(file);
        fs::create_dir_all(to.parent()?).ok()?;
        fs::hard_link(from, to).ok()?;
    }
    Some(out.keep())
}

#[derive(Default)]
pub struct Transfers {
    #[cfg(test)]
    local_peers: Vec<std::net::SocketAddr>,
    pending: Mutex<Option<Source>>,
    progress: Mutex<Value>,
    cancel: AtomicBool,
    busy: AtomicBool,
}

impl Transfers {
    pub fn prepare(&self, data: &Value) -> Option<Value> {
        if self.busy.load(Ordering::Acquire) {
            return None;
        }
        let (source, description) = if let Some(raw) = data["magnet"].as_str() {
            let link = magnet(raw)?;
            let id = Magnet::parse(&link).ok()?.as_id20()?.as_string();
            (
                Source::Magnet(link),
                format!("Magnet · {id}\nFile sizes are unknown until peers provide metadata."),
            )
        } else {
            let (bytes, origin) = if let Some(id) = data["archive"].as_str() {
                crate::archive::torrent(id)?
            } else {
                let path = Path::new(data["path"].as_str()?);
                if !path.is_absolute() || !path.extension()?.eq_ignore_ascii_case("torrent") {
                    return None;
                }
                let file = fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(path)
                    .ok()?;
                if !file.metadata().ok()?.is_file() {
                    return None;
                }
                let mut bytes = vec![];
                file.take(MAX_META + 1).read_to_end(&mut bytes).ok()?;
                (bytes, "Local torrent".into())
            };
            let info = inspect(&bytes)?;
            let description = format!(
                "{origin}\n{} · {} supported files · {:.1} MiB total",
                info.name,
                info.files.len(),
                info.total as f64 / 1048576.
            );
            (Source::Bytes(bytes), description)
        };
        *self.pending.lock().ok()? = Some(source);
        self.cancel.store(false, Ordering::Release);
        self.update(json!({"stage":"Starting…"}));
        Some(json!({"description":description}))
    }

    pub fn external(&self) -> Option<Value> {
        match self.pending.lock().ok()?.take()? {
            Source::Magnet(link) => Some(json!({"magnet":link})),
            Source::Bytes(bytes) => {
                let mut file = tempfile::Builder::new()
                    .prefix("Open-")
                    .suffix(".torrent")
                    .tempfile_in(root()?)
                    .ok()?;
                file.write_all(&bytes).ok()?;
                Some(json!({"path":file.keep().ok()?.1}))
            }
        }
    }

    fn update(&self, value: Value) {
        *self.progress.lock().unwrap() = value;
    }
    pub fn status(&self, stop: bool) -> Option<Value> {
        if stop {
            self.cancel.store(true, Ordering::Release);
        }
        Some(self.progress.lock().ok()?.clone())
    }

    pub fn run(&self, seed: bool) -> Option<Value> {
        let source = self.pending.lock().ok()?.take()?;
        if self.busy.swap(true, Ordering::AcqRel) {
            return None;
        }
        let result = self.download(source, seed);
        self.busy.store(false, Ordering::Release);
        Some(result.unwrap_or_else(||json!({"error":"Transfer failed. Check peers, available space and supported media."})))
    }

    fn download(&self, source: Source, seed: bool) -> Option<Value> {
        let staging = tempfile::Builder::new()
            .prefix(".partial-")
            .tempdir_in(root()?)
            .ok()?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .ok()?;
        runtime.block_on(async {
            let opts = SessionOptions {
                disable_upload: !seed,
                listen: seed.then(Default::default),
                disable_local_service_discovery: true,
                dht: Some(DhtSessionConfig {
                    persistence: None,
                    ..Default::default()
                }),
                peer_limit: Some(40),
                ..Default::default()
            };
            // Test transfers use explicit loopback peers only.
            #[cfg(test)]
            let opts = SessionOptions {
                dht: None,
                disable_trackers: true,
                listen: seed.then(|| librqbit::ListenerOptions {
                    listen_addr: "127.0.0.1:0".parse().unwrap(),
                    ..Default::default()
                }),
                ..opts
            };
            #[cfg(test)]
            let peers = self.local_peers.clone();
            #[cfg(not(test))]
            let peers = vec![];
            let session = Session::new_with_opts(staging.path().to_owned(), opts)
                .await
                .ok()?;
            let result = tokio::select! {
                value=self.receive(&session,staging.path(),source,peers)=>value,
                _=self.stopped()=>Some(json!({"cancelled":true})),
            };
            if seed && result.as_ref().is_some_and(|v| v["folder"].is_string()) {
                self.update(json!({"stage":"Seeding","folder":result.as_ref()?["folder"]}));
                self.stopped().await;
            }
            session.stop().await;
            result
        })
    }

    async fn stopped(&self) {
        while !self.cancel.load(Ordering::Acquire) {
            sleep(Duration::from_millis(200)).await;
        }
    }

    // Only a list-only response contains the metainfo needed to validate
    // paths and sizes before starting the actual transfer.
    fn magnet_bytes(
        response: &AddTorrentResponse,
        peers: &mut Vec<std::net::SocketAddr>,
    ) -> Option<Vec<u8>> {
        let AddTorrentResponse::ListOnly(meta) = response else {
            return None;
        };
        peers.extend(meta.seen_peers.iter().copied());
        Some(meta.torrent_bytes.to_vec())
    }

    fn record_progress(&self, stats: &librqbit::TorrentStats) -> Option<bool> {
        if stats.error.is_some() {
            return None;
        }
        if !stats.finished {
            self.update(json!({"stage":"Downloading","total":stats.total_bytes,"received":stats.progress_bytes}));
        }
        Some(stats.finished)
    }

    async fn receive(
        &self,
        session: &std::sync::Arc<Session>,
        dir: &Path,
        source: Source,
        mut peers: Vec<std::net::SocketAddr>,
    ) -> Option<Value> {
        let folder = dir.to_str()?.to_owned();
        let bytes = match source {
            Source::Bytes(bytes) => bytes,
            Source::Magnet(link) => {
                self.update(json!({"stage":"Finding magnet metadata…"}));
                let opts = AddTorrentOptions {
                    list_only: true,
                    output_folder: Some(folder.clone()),
                    initial_peers: Some(peers.clone()),
                    ..Default::default()
                };
                let response = timeout(
                    Duration::from_secs(120),
                    session.add_torrent(AddTorrent::from_url(link), Some(opts)),
                )
                .await
                .ok()?
                .ok()?;
                Self::magnet_bytes(&response, &mut peers)?
            }
        };
        let selection = inspect(&bytes)?;
        if selection.files.is_empty() {
            return Some(
                json!({"error":"No supported audio, video, PDF or EPUB files in this torrent."}),
            );
        }
        let opts = AddTorrentOptions {
            output_folder: Some(folder),
            initial_peers: Some(peers),
            only_files: Some(selection.files.iter().map(|(i, _)| *i).collect()),
            ..Default::default()
        };
        let handle = session
            .add_torrent(AddTorrent::from_bytes(bytes), Some(opts))
            .await
            .ok()?
            .into_handle()?;
        while !self.record_progress(&handle.stats())? {
            sleep(Duration::from_millis(400)).await;
        }
        Some(json!({"folder":publish(dir,&selection)?}))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    // A single three-byte file, with the standard SHA-1 digest of "abc".
    pub(crate) fn fixture(name: &str) -> Vec<u8> {
        let mut bytes = format!(
            "d4:infod6:lengthi3e4:name{}:{}12:piece lengthi16384e6:pieces20:",
            name.len(),
            name
        )
        .into_bytes();
        bytes.extend_from_slice(
            b"\xa9\x99\x3e\x36\x47\x06\x81\x6a\xba\x3e\x25\x71\x78\x50\xc2\x6c\x9c\xd0\xd8\x9dee",
        );
        bytes
    }

    #[test]
    fn file_attributes_prevent_import_of_links_and_padding() {
        let mut bytes = fixture("example.pdf");
        bytes.splice(8..8, b"4:attr1:p".iter().copied());
        assert!(inspect(&bytes).unwrap().files.is_empty());
        bytes[16] = b'l';
        assert!(inspect(&bytes).is_none());
    }

    #[test]
    fn check_inputs_without_starting_a_swarm() {
        let app = Transfers::default();
        assert!(app.prepare(&json!({"archive":"withdrawn"})).is_none());
        assert!(app.prepare(&json!({"path":"relative.torrent"})).is_none());
        assert!(magnet("not a magnet").is_none());
        assert!(magnet("magnet:?dn=test").is_none());
        assert!(inspect(&vec![0; MAX_META as usize + 1]).is_none());
        let folder = tempfile::Builder::new()
            .suffix(".torrent")
            .tempdir()
            .unwrap();
        assert!(app.prepare(&json!({"path":folder.path()})).is_none());
        fs::create_dir(folder.path().join("example.pdf")).unwrap();
        assert!(publish(folder.path(), &inspect(&fixture("example.pdf")).unwrap()).is_none());
        let hash = "1234567890123456789012345678901234567890";
        assert!(magnet("https://example.org").is_none());
        assert!(magnet("magnet:?xt=urn:btih:bad").is_none());
        let link = format!("magnet:?xt=urn:btih:{hash}&so=1-99999999");
        assert!(app.prepare(&json!({"magnet":link})).is_some());
        assert!(!app.busy.load(Ordering::Acquire));
        assert!(!app.external().unwrap()["magnet"]
            .as_str()
            .unwrap()
            .contains("so="));
        assert!(app.external().is_none());
        for name in ["../bad.mp3", "/bad.mp3", ".hidden.mp3", "bad:sub.mp3"] {
            assert!(inspect(&fixture(name)).is_none());
        }
        assert!(inspect(&fixture("tool.exe")).unwrap().files.is_empty());
        let file = tempfile::Builder::new()
            .suffix(".torrent")
            .tempfile()
            .unwrap();
        fs::write(file.path(), fixture("book.pdf")).unwrap();
        assert!(app.prepare(&json!({"path":file.path()})).is_some());
        app.status(true);
        assert!(app.cancel.load(Ordering::Acquire));
    }

    pub(crate) fn isolated_transfers() {
        let app = Transfers::default();
        let file = root().unwrap().join("unsupported.torrent");
        let request = json!({"path":file});
        let bytes = fixture("tool.exe");
        fs::write(&file, &bytes).unwrap();
        app.prepare(&request).unwrap();
        let opened = app.external().unwrap();
        assert_eq!(fs::read(opened["path"].as_str().unwrap()).unwrap(), bytes);
        app.prepare(&request).unwrap();
        assert!(app.run(false).unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("No supported"));
        fs::write(&file, fixture("track.wav")).unwrap();
        app.prepare(&request).unwrap();
        app.status(true);
        assert_eq!(app.run(false).unwrap()["cancelled"], true);
        // A second process can remove the storage folder after review.
        app.prepare(&request).unwrap();
        let folder = root().unwrap();
        let moved = folder.with_file_name("previous");
        fs::rename(&folder, &moved).unwrap();
        fs::write(&folder, b"blocked").unwrap();
        assert!(app.run(false).unwrap()["error"].is_string());
        fs::remove_file(&folder).unwrap();
        fs::rename(moved, folder).unwrap();
        app.prepare(&request).unwrap();
        app.busy.store(true, Ordering::Release);
        assert!(app.prepare(&request).is_none());
        assert!(app.run(false).is_none());
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap()
            .block_on(loopback(false, true));
    }

    async fn loopback(magnet: bool, seed: bool) {
        let root = tempfile::tempdir().unwrap();
        let source = tempfile::tempdir_in(root.path()).unwrap();
        let dest = tempfile::tempdir_in(root.path()).unwrap();
        let bytes = fixture("example.pdf");
        fs::write(source.path().join("example.pdf"), b"abc").unwrap();
        let options = || SessionOptions {
            disable_trackers: true,
            disable_local_service_discovery: true,
            dht: None,
            ..Default::default()
        };
        let sender = Session::new_with_opts(
            source.path().into(),
            SessionOptions {
                listen: Some(librqbit::ListenerOptions {
                    listen_addr: "127.0.0.1:0".parse().unwrap(),
                    ..Default::default()
                }),
                ..options()
            },
        )
        .await
        .unwrap();
        let added = sender
            .add_torrent(
                AddTorrent::from_bytes(bytes.clone()),
                Some(AddTorrentOptions {
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await
            .unwrap();
        let mut peers = vec![];
        assert!(Transfers::magnet_bytes(&added, &mut peers).is_none());
        assert!(peers.is_empty());
        let seeder = added.into_handle().unwrap();
        timeout(Duration::from_secs(8), seeder.wait_until_completed())
            .await
            .unwrap()
            .unwrap();
        let mut failed = seeder.stats();
        failed.error = Some("disk full".into());
        assert!(Transfers::default().record_progress(&failed).is_none());
        if seed {
            let app = std::sync::Arc::new(Transfers {
                local_peers: vec![sender.listen_addr().unwrap()],
                ..Default::default()
            });
            let path = source.path().join("example.torrent");
            fs::write(&path, bytes).unwrap();
            app.prepare(&json!({"path":path})).unwrap();
            let worker = app.clone();
            let task = tokio::task::spawn_blocking(move || worker.run(true));
            let ready = timeout(Duration::from_secs(15), async {
                while app.status(false).unwrap()["stage"] != "Seeding" {
                    sleep(Duration::from_millis(50)).await;
                }
            })
            .await;
            app.status(true);
            let result = task.await.unwrap().unwrap();
            ready.unwrap();
            let folder = Path::new(result["folder"].as_str().unwrap());
            assert_eq!(fs::read(folder.join("example.pdf")).unwrap(), b"abc");
            sender.stop().await;
            return;
        }
        let receiver = Session::new_with_opts(
            dest.path().into(),
            SessionOptions {
                disable_upload: true,
                ..options()
            },
        )
        .await
        .unwrap();
        let transfers = Transfers::default();
        let input = if magnet {
            let id = librqbit::torrent_from_bytes(&bytes)
                .unwrap()
                .info_hash
                .as_string();
            Source::Magnet(format!("magnet:?xt=urn:btih:{id}"))
        } else {
            Source::Bytes(bytes)
        };
        let result = timeout(
            Duration::from_secs(15),
            transfers.receive(
                &receiver,
                dest.path(),
                input,
                vec![sender.listen_addr().unwrap()],
            ),
        )
        .await
        .unwrap()
        .unwrap();
        let folder = Path::new(result["folder"].as_str().unwrap());
        assert_eq!(fs::read(folder.join("example.pdf")).unwrap(), b"abc");
        tokio::join!(sender.stop(), receiver.stop());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn transfer_between_loopback_peers() {
        loopback(false, false).await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn magnet_between_loopback_peers() {
        loopback(true, false).await;
    }
}

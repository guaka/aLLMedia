//! Catalog responses are display data. Recheck the item and its canonical torrent on selection.
use crate::catalogs::{encode, get};
use media_finder::conversation::Plan;
use serde_json::{json, Value};
use std::{io::Read, time::Duration};

const SOURCE: &str = "Internet Archive";

fn identifier(id: &str) -> bool {
    (1..=100).contains(&id.len())
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn license(row: &Value) -> Option<String> {
    if ["access-restricted-item", "is_dark", "noindex"]
        .iter()
        .any(|k| !matches!(&row[*k], Value::Null | Value::Bool(false)) && row[*k] != "false")
    {
        return None;
    }
    let raw = row["licenseurl"].as_str()?.trim();
    let path = raw
        .strip_prefix("https://creativecommons.org/")
        .or_else(|| raw.strip_prefix("http://creativecommons.org/"))?
        .trim_end_matches('/');
    let parts: Vec<_> = path.split('/').collect();
    match parts.as_slice() {
        ["publicdomain", "zero", "1.0"] => Some("CC0".into()),
        ["publicdomain", "mark", "1.0"] => Some("Public Domain Mark".into()),
        ["licenses", kind, version, rest @ ..]
            if matches!(
                *kind,
                "by" | "by-sa" | "by-nc" | "by-nd" | "by-nc-sa" | "by-nc-nd"
            ) && matches!(*version, "1.0" | "2.0" | "2.5" | "3.0" | "4.0")
                && (rest.is_empty()
                    || matches!(rest,[code] if code.len()==2 && code.bytes().all(|b|b.is_ascii_lowercase()))) =>
        {
            Some(format!("CC {} {version}", kind.to_ascii_uppercase()))
        }
        _ => None,
    }
}

fn query(plan: &Plan) -> Option<String> {
    if plan.private || plan.plex_only || plan.term.len() > 640 {
        return None;
    }
    let kind = match plan.kind.as_str() {
        "music" => "audio",
        "book" => "texts",
        "screen" | "movie" | "series" => "movies",
        "any" => "(movies OR audio OR texts)",
        _ => return None,
    };
    let words = plan
        .term
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if words.is_empty() {
        return None;
    }
    let q=encode(&format!("(title:\"{words}\" OR creator:\"{words}\") AND mediatype:{kind} AND format:\"Archive BitTorrent\" AND licenseurl:*creativecommons.org* AND NOT access-restricted-item:true"));
    Some(format!("https://archive.org/advancedsearch.php?q={q}&fl%5B%5D=identifier&fl%5B%5D=title&fl%5B%5D=licenseurl&fl%5B%5D=mediatype&rows=20&sort%5B%5D=downloads%20desc&output=json"))
}

fn item(row: &Value) -> Option<Value> {
    let id = row["identifier"].as_str()?;
    let title: String = row["title"]
        .as_str()?
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    if !identifier(id) || title.is_empty() {
        return None;
    }
    let media = match row["mediatype"].as_str()? {
        "movies" => "Video",
        "texts" => "Text",
        "audio" => "Audio",
        _ => return None,
    };
    Some(
        json!({"source":SOURCE,"title":title,"detail":format!("{media} · {}",license(row)?),
        "archive":id,"url":format!("https://archive.org/details/{id}")}),
    )
}

pub fn search(plan: &Plan) -> Option<Value> {
    let response: Value = serde_json::from_slice(&get(&query(plan)?, 1 << 20, 10)?).ok()?;
    let items: Vec<_> = response["response"]["docs"]
        .as_array()?
        .iter()
        .filter_map(item)
        .take(8)
        .collect();
    Some(json!({"source":SOURCE,"items":items}))
}

fn verified_file<'a>(id: &str, data: &'a Value) -> Option<(&'a str, String)> {
    let row = &data["metadata"];
    if data["is_dark"] == true || row["identifier"] != id {
        return None;
    }
    let rights = license(row)?;
    let filename = format!("{id}_archive.torrent");
    let file = data["files"].as_array()?.iter().find(|f| {
        f["name"] == filename
            && f["format"] == "Archive BitTorrent"
            && f["source"] == "metadata"
            && f["private"].is_null()
    })?;
    Some((file["btih"].as_str()?, rights))
}

pub fn torrent(id: &str) -> Option<(Vec<u8>, String)> {
    if !identifier(id) {
        return None;
    }
    let data: Value = serde_json::from_slice(&get(
        &format!("https://archive.org/metadata/{id}"),
        4 << 20,
        15,
    )?)
    .ok()?;
    let (expected, rights) = verified_file(id, &data)?;
    let url = format!("https://archive.org/download/{id}/{id}_archive.torrent");
    #[cfg(test)]
    let url = tests::download_url(url, crate::catalogs::LIVE_ARCHIVE.get())?;
    let bytes = download(&url, expected)?;
    Some((bytes, format!("Internet Archive · {id} · {rights}")))
}

fn download(url: &str, expected: &str) -> Option<Vec<u8>> {
    download_with(reqwest::blocking::Client::builder(), url, expected)
}

fn download_with(
    builder: reqwest::blocking::ClientBuilder,
    url: &str,
    expected: &str,
) -> Option<Vec<u8>> {
    let client = builder
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let url = attempt.url();
            if attempt.previous().len() < 4
                && url.scheme() == "https"
                && url.port().is_none()
                && url
                    .host_str()
                    .is_some_and(|h| h == "archive.org" || h.ends_with(".archive.org"))
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .ok()?;
    let response = client.get(url).send().ok()?;
    if !response.status().is_success() {
        return None;
    }
    let mut bytes = Vec::new();
    response.take((4 << 20) + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > 4 << 20
        || librqbit::torrent_from_bytes(&bytes)
            .ok()?
            .info_hash
            .as_string()
            != expected
    {
        return None;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_selection() {
        let mut plan = Plan {
            term: "Blue".into(),
            ..Plan::default()
        };
        for kind in ["music", "movie", "any"] {
            plan.kind = kind.into();
            assert_eq!(
                search(&plan).unwrap()["items"][0]["detail"],
                "Audio · Public Domain Mark"
            );
        }
        plan.kind = "unknown".into();
        assert!(search(&plan).is_none());
        plan.kind = "book".into();
        plan.term = "...".into();
        assert!(search(&plan).is_none());
        assert!(torrent("../invalid").is_none());
        assert!(torrent("missing").is_none());
        let mut data = json!({"metadata":{"identifier":"book","title":"Example","mediatype":"texts",
            "licenseurl":"https://creativecommons.org/licenses/by/4.0/"},
            "files":[{"name":"book_archive.torrent","format":"Archive BitTorrent","source":"metadata","btih":"abc"}]});
        assert_eq!(verified_file("book", &data).unwrap().0, "abc");
        assert_eq!(
            item(&data["metadata"]).unwrap()["detail"],
            "Text · CC BY 4.0"
        );
        data["metadata"]["mediatype"] = json!("software");
        assert!(item(&data["metadata"]).is_none());
        data["metadata"]["title"] = json!(" ");
        assert!(item(&data["metadata"]).is_none());
        data["files"][0]["private"] = json!(true);
        assert!(verified_file("book", &data).is_none());
    }

    use std::{
        io::Write,
        net::{SocketAddr, TcpListener},
    };

    fn serve(status: &'static str, body: Vec<u8>) -> (SocketAddr, std::thread::JoinHandle<()>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut client, _) = server.accept().unwrap();
            let mut buf = [0; 4096];
            assert!(client.read(&mut buf).unwrap() > 0);
            write!(
                client,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )
            .unwrap();
            client.write_all(&body).unwrap();
        });
        (addr, worker)
    }

    #[test]
    fn verify_download_before_use() {
        let bytes = crate::torrents::tests::fixture("track.wav");
        let digest = librqbit::torrent_from_bytes(&bytes)
            .unwrap()
            .info_hash
            .as_string();
        for (status, expected, accepted) in [
            ("200 OK", digest.as_str(), true),
            ("200 OK", "wrong", false),
            (
                "302 Found\r\nLocation: http://example.invalid/",
                digest.as_str(),
                false,
            ),
        ] {
            let (addr, worker) = serve(status, bytes.clone());
            let url = format!("http://{addr}/file");
            assert_eq!(download(&url, expected), accepted.then(|| bytes.clone()));
            worker.join().unwrap();
        }
    }
    thread_local! {
        static FIXTURE: std::cell::Cell<Option<SocketAddr>> = const { std::cell::Cell::new(None) };
    }

    #[test]
    fn follows_archive_https_redirect_but_requires_tls() {
        let target = TcpListener::bind("127.0.0.1:0").unwrap();
        let builder = reqwest::blocking::Client::builder()
            .no_proxy()
            .resolve("fixture.archive.org", target.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut client, _) = target.accept().unwrap();
            let mut record = [0; 1];
            client.read_exact(&mut record).unwrap();
            tx.send(record[0]).unwrap();
        });
        let (addr, redirect) = serve(
            "302 Found\r\nLocation: https://fixture.archive.org/file",
            vec![],
        );
        assert!(download_with(builder, &format!("http://{addr}/file"), "wrong").is_none());
        redirect.join().unwrap();
        // TLS handshake record; a rejected redirect would never reach this listener.
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), 0x16);
    }

    const CANONICAL: &str =
        "https://archive.org/download/BigBuckBunny_328/BigBuckBunny_328_archive.torrent";

    pub(super) fn download_url(url: String, live: bool) -> Option<String> {
        if live {
            return Some(url);
        }
        assert_eq!(url, CANONICAL);
        Some(format!("http://{}/file", FIXTURE.get()?))
    }

    #[test]
    fn offline_archive_metadata() {
        assert_eq!(
            download_url(CANONICAL.into(), true).as_deref(),
            Some(CANONICAL)
        );
        let (addr, worker) = serve("200 OK", crate::torrents::tests::fixture("track.wav"));
        FIXTURE.set(Some(addr));
        live_archive_metadata();
        worker.join().unwrap();
    }

    #[test]
    #[ignore = "live Internet Archive catalog and metainfo only"]
    fn live_archive_metadata() {
        crate::catalogs::LIVE_ARCHIVE.set(FIXTURE.get().is_none());
        let plan = Plan {
            kind: "movie".into(),
            term: "Big Buck Bunny".into(),
            ..Plan::default()
        };
        assert!(!search(&plan).unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty());
        let preview = crate::torrents::Transfers::default()
            .prepare(&json!({"archive":"BigBuckBunny_328"}))
            .unwrap();
        assert!(preview["description"].as_str().unwrap().contains("CC BY"));
    }
    #[test]
    fn public_catalog_only() {
        let mut plan = Plan {
            kind: "book".into(),
            term: "A & B".into(),
            ..Plan::default()
        };
        assert!(query(&plan).unwrap().contains("mediatype%3Atexts"));
        plan.private = true;
        assert!(query(&plan).is_none());
        let mut row = json!({"identifier":"sample","title":"Sample","mediatype":"movies",
            "licenseurl":"http://creativecommons.org/licenses/by/3.0/us/"});
        assert_eq!(item(&row).unwrap()["detail"], "Video · CC BY 3.0");
        assert!(verified_file("sample", &json!({"metadata":row,"files":[]})).is_none());
        for bad in [
            "https://creativecommons.org.example/licenses/by/4.0/",
            "https://creativecommons.org/licenses/fake/4.0/",
            "",
        ] {
            row["licenseurl"] = json!(bad);
            assert!(item(&row).is_none());
        }
        row["licenseurl"] = json!("https://creativecommons.org/publicdomain/zero/1.0/");
        assert_eq!(license(&row).unwrap(), "CC0");
        row["access-restricted-item"] = json!("true");
        assert!(item(&row).is_none());
        assert!(!identifier("../sample"));
    }
}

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
    let client = reqwest::blocking::Client::builder()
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
    let response = client
        .get(format!(
            "https://archive.org/download/{id}/{id}_archive.torrent"
        ))
        .send()
        .ok()?;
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
    Some((bytes, format!("Internet Archive · {id} · {rights}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "live Internet Archive catalog and metainfo only"]
    fn live_archive_metadata() {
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

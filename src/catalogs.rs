//! Fixed, bounded metadata requests. Never open a URL returned by a catalog.
use crate::imdb;
use media_finder::conversation::Plan;
use serde_json::{json, Value};
use std::io::Read;
use std::process::{Command, Stdio};

pub(crate) fn get(url: &str, limit: u64, seconds: u8) -> Option<Vec<u8>> {
    #[cfg(test)]
    if !LIVE_ARCHIVE.get() || !url.starts_with("https://archive.org/") {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/desktop/catalog.sh"));
        return fetch(cmd, url, limit, seconds);
    }
    fetch(Command::new("/usr/bin/curl"), url, limit, seconds)
}

#[cfg(test)]
#[test]
fn curl_rejects_malformed_archive_urls() {
    LIVE_ARCHIVE.set(true);
    // A literal NUL cannot be passed to exec, so no request can leave the host.
    assert!(get("https://archive.org/\0", 128, 1).is_none());
}

#[cfg(test)]
thread_local! {
    // Only the opt-in metadata check can contact Archive, on its own test thread.
    pub(crate) static LIVE_ARCHIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn fetch(mut client: Command, url: &str, limit: u64, seconds: u8) -> Option<Vec<u8>> {
    let mut child = client
        .args(["-q", "--proto", "=https", "--max-time", &seconds.to_string(),
            "--max-filesize", &limit.to_string(), "--fail", "--silent", "--url", url])
        .env_clear().stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped())
        .spawn().ok()?;
    let mut data = Vec::new();
    let read = child.stdout.take()?.take(limit + 1).read_to_end(&mut data);
    if !child.wait().ok()?.success() || read.is_err() || data.len() as u64 > limit {
        return None;
    }
    Some(data)
}

pub(crate) fn encode(s: &str) -> String {
    let mut encoded = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            encoded.push(char::from(b));
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    encoded
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.len() <= 12 && s.bytes().all(|c| c.is_ascii_digit())
}

fn text(v: &Value, limit: usize) -> String {
    match v {
        Value::String(s) => s.trim().chars().filter(|c| !c.is_control()).take(limit).collect(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn details(parts: &[&Value]) -> String {
    parts.iter().map(|v| text(v, 160)).filter(|s| !s.is_empty())
        .collect::<Vec<_>>().join(" · ").chars().take(180).collect()
}

fn parse(source: &str, data: &Value) -> Option<Vec<Value>> {
    let rows = match source {
        "Open Library" => data["docs"].as_array()?,
        "Wikipedia" => data["pages"].as_array()?,
        "YouTube" => data["items"].as_array()?,
        _ => data.as_array()?,
    };
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for row in rows.iter().take(100) {
        let mut item = json!({"source":source});
        let (id, title, detail) = match source {
            "IMDb" => {
                let id = row["id"].as_str().unwrap_or_default();
                if !imdb::valid_id(id) { continue; }
                item["url"] = json!(format!("https://www.imdb.com/title/{id}/"));
                (id.to_owned(), &row["title"], details(&[&row["year"], &row["cast"]]))
            }
            "Open Library" => {
                let Some(id) = row["key"].as_str().and_then(|s| s.strip_prefix("/works/")) else { continue };
                if !id.strip_prefix("OL").and_then(|n| n.strip_suffix('W')).is_some_and(digits) { continue; }
                item["url"] = json!(format!("https://openlibrary.org/works/{id}"));
                if row["ebook_access"] == "public" {
                    if let Some(pg) = row["id_project_gutenberg"].as_array().into_iter()
                        .flatten().filter_map(Value::as_str)
                        .find(|n| digits(n) && !n.starts_with('0') && n.len() <= 9) {
                        item["pg"] = json!(pg);
                    }
                }
                (id.to_owned(), &row["title"], details(&[&row["author_name"][0], &row["first_publish_year"]]))
            }
            "TVmaze" => {
                let show = &row["show"];
                let Some(id) = show["id"].as_u64().filter(|n| *n > 0) else { continue };
                item["url"] = json!(format!("https://www.tvmaze.com/shows/{id}"));
                (id.to_string(), &show["name"], details(&[&json!(text(&show["premiered"], 4)),
                    &show["language"], &show["status"]]))
            }
            "Wikipedia" => {
                let Some(id) = row["id"].as_u64().filter(|n| *n > 0) else { continue };
                let detail = text(&row["description"], 160);
                let label = format!("{} {detail}", text(&row["title"], 200)).to_lowercase();
                if !label.split(|c: char| !c.is_alphanumeric()).any(|s| s=="film")
                    || ["film series","film director","film franchise","filmography","list of ","disambiguation"]
                        .iter().any(|s| label.contains(*s)) { continue; }
                item["url"] = json!(format!("https://en.wikipedia.org/?curid={id}"));
                (id.to_string(), &row["title"], detail)
            }
            "YouTube" => {
                if row["type"] != "stream" { continue; }
                let Some(id) = row["url"].as_str().and_then(|s| s.strip_prefix("/watch?v="))
                    .and_then(|s| s.split('&').next()) else { continue };
                if id.len() != 11 || !id.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)) {
                    continue;
                }
                (id.to_owned(), &row["title"], text(&row["uploaderName"], 120))
            }
            _ => return None,
        };
        let title = text(title, 200);
        if title.is_empty() || !seen.insert(id) { continue; }
        if matches!(source, "IMDb" | "Wikipedia" | "TVmaze") {
            item["watch"] = json!(format!("https://www.justwatch.com/us/search?q={}", encode(&title)));
        }
        item["title"] = json!(title);
        item["detail"] = json!(detail);
        items.push(item);
        if items.len() >= if source == "YouTube" {10} else {8} { break; }
    }
    items.sort_by_key(|i| i["pg"].is_null());
    Some(items)
}

pub fn lookup(plan: &Plan, kind: &str, options: &Value) -> Option<Value> {
    if plan.private || plan.plex_only || !plan.accepts(kind) || plan.term.is_empty() || plan.term.len() > 640 {
        return None;
    }
    let q = encode(&plan.term);
    let (source, url) = match kind {
        "movie" => {
            if options["skipIMDb"] != true {
                if let Some(rows) = imdb::search(&plan.term).and_then(|v| parse("IMDb", &v)) {
                    if !rows.is_empty() || options["skipWikipedia"] == true {
                        return Some(json!({"source":"IMDb","items":rows}));
                    }
                }
            }
            if options["skipWikipedia"] == true { return None; }
            ("Wikipedia", format!("https://en.wikipedia.org/w/rest.php/v1/search/page?q={q}%20film&limit=12"))
        }
        "series" => ("TVmaze",format!("https://api.tvmaze.com/search/shows?q={q}")),
        "book" => ("Open Library",format!("https://openlibrary.org/search.json?q={q}&limit=8&fields=key,title,author_name,first_publish_year,ebook_access,id_project_gutenberg")),
        "music" => ("YouTube",format!("https://pipedapi.ducks.party/search?q={q}&filter=videos")),
        _ => return None,
    };
    let data = serde_json::from_slice(&get(&url, 1048576, 8)?).ok()?;
    Some(json!({"source":source,"items":parse(source,&data)?}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wikipedia_fallback_keeps_films_and_builds_links_from_metadata() {
        assert!(parse("Unknown", &json!([{"title":"Unexpected"}])).is_none());
        let pages = json!({"pages": [
            {"id": 0, "title": "Invalid film"},
            {"id": 1, "title": "Film director"},
            {"id": 2, "title": "A film franchise"},
            {"id": 3, "title": "A novel"},
            {"id": 4, "title": "Café & Tea?", "description": "2021 film",
             "url": "https://example.invalid", "watch": "https://example.invalid"},
            {"id": 4, "title": "Duplicate film"}
        ]});
        let films = parse("Wikipedia", &pages).unwrap();
        assert_eq!(films.len(), 1);
        assert_eq!(films[0]["url"], "https://en.wikipedia.org/?curid=4");
        assert_eq!(
            films[0]["watch"],
            "https://www.justwatch.com/us/search?q=Caf%C3%A9%20%26%20Tea%3F"
        );
    }

    #[test]
    fn music_results_limit_valid_titles_and_discard_provider_actions() {
        let mut rows = vec![
            json!({"type":"ad", "url":"/watch?v=123456789ab", "title":"Ad"}),
            json!({"type":"stream", "url":"/watch?v=123456789a/", "title":"Bad ID"}),
            json!({"type":"stream", "url":"/watch?v=00000000000", "title":"  "}),
        ];
        for i in 0..12 {
            rows.push(json!({
                "type": "stream", "url": format!("/watch?v={i:011}&list=test"),
                "title": format!("Track {i}"), "uploaderName": " Artist\n ",
                "media": "remote", "command": "play"
            }));
        }
        let tracks = parse("YouTube", &json!({"items": rows})).unwrap();
        assert_eq!(tracks.len(), 10);
        assert_eq!(
            tracks[0],
            json!({"source":"YouTube", "title":"Track 0", "detail":"Artist"})
        );
        assert_eq!(tracks[9]["title"], "Track 9");
    }

    #[test]
    fn restrict_catalog_links_and_downloads() {
        assert_eq!(encode("a&b ?"), "a%26b%20%3F");
        let books = parse("Open Library",&json!({"docs":[
            {"key":"/works/OL1W","title":"Borrowable","id_project_gutenberg":["1"]},
            {"key":"/works/OL2W","title":"Public","ebook_access":"public","id_project_gutenberg":["../2","84"]},
            {"key":"/works/OL2/3W","title":"Invalid"}
        ]})).unwrap();
        assert_eq!(books.len(),2);
        assert_eq!(books[0]["pg"],"84");
        assert!(books[1]["pg"].is_null());
        let music = parse("YouTube",&json!({"items":[
            {"type":"stream","title":"A","url":"/watch?v=123456789ab"},
            {"type":"stream","title":"B","url":"/watch?v=123456789ab"},
            {"type":"stream","title":"C","url":"https://bad.example"}
        ]})).unwrap();
        assert_eq!(music.len(),1);
        assert!(music[0].get("url").is_none());
        assert!(lookup(&Plan::parse("local: music Dune",None),"music",&Value::Null).is_none());
    }
}

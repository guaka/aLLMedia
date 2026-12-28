use super::*;
use crate::catalogs::encode;

pub(super) struct Plex(pub(super) Server);

fn numeric(id: &str) -> bool {
    (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn track(row: &Value) -> Option<Track> {
    let id = row["ratingKey"].as_str()?;
    let title = row["title"].as_str()?.trim();
    if row["type"] != "track" || !numeric(id) || title.is_empty() {
        return None;
    }
    Some(Track {
        id: id.into(),
        title: title.into(),
        artist: row["grandparentTitle"].as_str()
            .or_else(|| row["originalTitle"].as_str()).unwrap_or_default().into(),
    })
}

impl Plex {
    fn tracks_for(&self, row: &Value, endpoint: &str) -> Option<Vec<Track>> {
        let id = row["ratingKey"].as_str().filter(|id| numeric(id))?;
        let path = format!("/library/metadata/{id}/{endpoint}?X-Plex-Container-Start=0&X-Plex-Container-Size=10");
        let data = self.0.request(&path, "X-Plex-Token: ", None)?;
        Some(data["MediaContainer"]["Metadata"].as_array()?.iter().filter_map(track).take(10).collect())
    }
}

impl Provider for Plex {
    fn name(&self) -> &'static str {
        "Plex"
    }

    fn music_library(&self) -> Option<bool> {
        let data = self.0.request("/library/sections", "X-Plex-Token: ", None)?;
        let container = &data["MediaContainer"];
        if container["size"] == 0 { return Some(false); }
        Some(container["Directory"].as_array()?.iter().any(|d| d["type"] == "artist"))
    }

    fn search(&self, term: &str) -> Option<Vec<Track>> {
        let path = format!("/hubs/search?query={}&limit=10&type=10", encode(term));
        let data = self.0.request(&path, "X-Plex-Token: ", None)?;
        let container = &data["MediaContainer"];
        if container["size"] == 0 {
            return Some(vec![]);
        }
        let rows: Vec<_> = container["Hub"].as_array()?.iter()
            .filter_map(|hub| hub["Metadata"].as_array()).flatten().collect();
        // Plex may return only loose title matches in the track hub for an artist.
        let title = term.trim().to_lowercase();
        for (kind, endpoint) in [("artist", "allLeaves"), ("album", "children")] {
            if let Some(row) = rows.iter().find(|r| r["type"] == kind &&
                r["title"].as_str().is_some_and(|s| s.trim().to_lowercase() == title)) {
                if let Some(tracks) = self.tracks_for(row, endpoint).filter(|v| !v.is_empty()) {
                    return Some(tracks);
                }
                break;
            }
        }
        Some(rows.into_iter().filter_map(track).collect())
    }

    fn play(&self, id: &str, _: Option<&str>) -> Option<Playback> {
        if !numeric(id) {
            return None;
        }
        let data = self
            .0
            .request(&format!("/library/metadata/{id}"), "X-Plex-Token: ", None)?;
        let item = &data["MediaContainer"]["Metadata"][0];
        if item["type"] != "track" {
            return None;
        }
        let key = item["Media"][0]["Part"][0]["key"].as_str()?;
        let suffix = key.strip_prefix("/library/parts/")?;
        if !suffix.split('/').next().is_some_and(numeric)
            || suffix.contains("..")
            || !suffix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
        {
            return None;
        }
        Some(Playback::Stream(format!(
            "{}{key}?X-Plex-Token={}",
            self.0.base,
            encode(self.0.token.as_ref()?)
        )))
    }
}

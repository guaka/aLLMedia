use super::*;
use crate::catalogs::encode;

pub(super) struct Plex(pub(super) Server);

fn numeric(id: &str) -> bool {
    (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

impl Provider for Plex {
    fn name(&self) -> &'static str {
        "Plex"
    }

    fn search(&self, term: &str) -> Option<Vec<Track>> {
        let path = format!("/hubs/search?query={}&limit=10&type=10", encode(term));
        let data = self.0.request(&path, "X-Plex-Token: ", None)?;
        let container = &data["MediaContainer"];
        if container["size"] == 0 {
            return Some(vec![]);
        }
        Some(
            container["Hub"]
                .as_array()?
                .iter()
                .filter_map(|hub| hub["Metadata"].as_array())
                .flatten()
                .filter_map(|row| {
                    let id = row["ratingKey"].as_str()?;
                    if row["type"] != "track" || !numeric(id) {
                        return None;
                    }
                    Some(Track {
                        id: id.into(),
                        title: row["title"].as_str()?.into(),
                        artist: row["grandparentTitle"]
                            .as_str()
                            .or_else(|| row["originalTitle"].as_str())
                            .unwrap_or_default()
                            .into(),
                    })
                })
                .collect(),
        )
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

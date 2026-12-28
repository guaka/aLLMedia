use super::*;

pub(super) struct Assistant(pub(super) Server);

fn track_uri(uri: &str) -> bool {
    let Some((provider, id)) = uri.split_once("://track/") else {
        return false;
    };
    !provider.is_empty()
        && provider
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        && !id.is_empty()
        && uri.len() <= 1024
        && !id.chars().any(char::is_control)
}

impl Assistant {
    pub(super) fn command(&self, command: &str, args: Value) -> Option<Value> {
        let data = self.0.request(
            "/api",
            "Authorization: Bearer ",
            Some(json!({"message_id":"allmedia","command":command,"args":args})),
        )?;
        if data.get("error_code").is_some() || data.get("error").is_some() {
            return None;
        }
        Some(data.get("result").cloned().unwrap_or(data))
    }
}

impl Provider for Assistant {
    fn name(&self) -> &'static str {
        "Music Assistant"
    }

    fn search(&self, term: &str) -> Option<Vec<Track>> {
        let data = self.command(
            "music/search",
            json!({"search_query":term,"media_types":["track"],"limit":10}),
        )?;
        Some(
            data["tracks"]
                .as_array()?
                .iter()
                .filter_map(|row| {
                    let uri = row["uri"].as_str()?;
                    if !track_uri(uri) || row["available"] == false {
                        return None;
                    }
                    Some(Track {
                        id: uri.into(),
                        title: row["name"].as_str()?.into(),
                        artist: row["artists"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|a| a["name"].as_str())
                            .take(5)
                            .collect::<Vec<_>>()
                            .join(", "),
                    })
                })
                .collect(),
        )
    }

    fn play(&self, id: &str, target: Option<&str>) -> Option<Playback> {
        if !track_uri(id) {
            return None;
        }
        if let Some(queue) = target {
            if queue.is_empty() || queue.len() > 512 {
                return None;
            }
            self.command(
                "player_queues/play_media",
                json!({"queue_id":queue,"media":id,"option":"play"}),
            )?;
            return Some(Playback::Sent);
        }
        let queues = self.command("player_queues/all", json!({}))?;
        Some(Playback::Choose(
            queues
                .as_array()?
                .iter()
                .filter_map(|q| {
                    if q["available"] == false {
                        return None;
                    }
                    let id = q["queue_id"].as_str()?;
                    Some((id.into(), q["display_name"].as_str().unwrap_or(id).into()))
                })
                .collect(),
        ))
    }
}

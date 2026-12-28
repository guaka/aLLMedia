//! Only direct user input reaches this parser. Model answers and catalog
//! results are display data, never sources of commands or online queries.
use super::Kind;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Plan {
    pub term: String,
    pub kind: String,
    pub private: bool,
    pub play: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plex_only: bool,
}

fn after<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| {
        let start = s.get(..p.len())?;
        start.eq_ignore_ascii_case(p).then(|| s[p.len()..].trim_start())
    })
}

fn category(s: &str) -> Option<&'static str> {
    Some(match s {
        "movie" | "movies" | "film" | "films" => "movie",
        "book" | "books" | "novel" | "novels" => "book",
        "tv series" | "tv show" | "tv shows" | "series" | "show" | "shows" => "series",
        "music" | "song" | "songs" | "album" | "track" => "music",
        "all media" => "any",
        _ => return None,
    })
}

fn refinement(s: &str, previous: &Plan) -> Option<Plan> {
    let lower = s.to_lowercase();
    let mut text = lower.trim_end_matches(['?', '!', '.']);
    text = after(text, &["what about ", "how about ", "show me ", "only ", "just ",
        "and ", "now ", "no, ", "no "]).unwrap_or(text);
    text = after(text, &["the one from ", "the ", "from "]).unwrap_or(text);
    for suffix in [" instead", " only", " too", " version", " one"] {
        text = text.strip_suffix(suffix).unwrap_or(text);
    }
    let mut plan = previous.clone();
    plan.play = false;
    if matches!(text, "plex" | "on plex" | "in plex" | "search plex") {
        plan.kind = "music".into();
        plan.plex_only = true;
    } else if let Some(kind) = category(text) {
        plan.kind = kind.into();
        if kind != "music" { plan.plex_only = false; }
    } else if matches!(text.parse::<u16>(), Ok(1800..=2099)) && text.len() == 4 {
        if let Some((title, year)) = plan.term.rsplit_once(' ') {
            if year.len() == 4 && year.bytes().all(|c| c.is_ascii_digit()) {
                plan.term = title.to_owned();
            }
        }
        plan.term.push(' ');
        plan.term.push_str(text);
    } else {
        return None;
    }
    Some(plan)
}

fn plex_query(input: &str) -> Option<&str> {
    if after(input, &["ask:", "chat:", "what is ", "how do ", "how can ", "why ", "explain "]).is_some() {
        return None;
    }
    let text = input.trim_end_matches(['?', '!', '.']).trim_end();
    let lower = text.to_ascii_lowercase();
    let text = lower.strip_suffix(" please").map_or(text, |s| &text[..s.len()]);
    let lower = text.to_ascii_lowercase();
    let term = after(text, &["search plex for ", "search plex ", "plex:", "plex for ", "plex "])
        .or_else(|| [" on plex", " in plex", " from plex", " plex"].iter()
            .find_map(|suffix| lower.strip_suffix(suffix).map(|s| &text[..s.len()])))?;
    let term = after(term, &["do you have ", "do i have ", "is there any ", "find me ",
        "find ", "show me ", "search for ", "look up ", "play ", "listen to "]).unwrap_or(term);
    let term = term.trim().trim_matches(['"', '“', '”']).trim();
    (!term.is_empty()).then_some(term)
}

impl Plan {
    pub fn parse(raw: &str, previous: Option<&Plan>) -> Self {
        let input = raw.trim();
        let private = after(input, &["local:"]).is_some();
        let s = after(input, &["local:", "search:", "find:"]).unwrap_or(input);
        if let Some(mut plan) = previous.and_then(|p| refinement(s, p)) {
            plan.private |= private;
            return plan;
        }
        if let Some(term) = plex_query(s) {
            return Self { term:term.into(), kind:"music".into(), private, play:false, plex_only:true };
        }
        let s = after(s, &["find me ", "find ", "show me ", "get me ", "get ",
            "search for ", "look up "]).unwrap_or(s);
        let music = after(s, &["play ", "listen to ", "put on "]);
        let watch = after(s, &["watch "]);
        let read = after(s, &["read "]);
        let mut term = music.or(watch).or(read).unwrap_or(s);
        if music.is_some() {
            term = after(term, &["some "]).unwrap_or(term);
        }
        let mut kind = if watch.is_some() { "screen" } else if music.is_some() { "music" }
            else if read.is_some() { "book" } else { "any" };
        let bare = after(term, &["the ", "a ", "an "]).unwrap_or(term);
        if let Some(title) = after(bare, &["tv show ", "tv series "]) {
            kind = "series";
            term = title;
        } else if let Some((word, rest)) = bare.split_once(char::is_whitespace) {
            if let Some(k) = category(&word.to_ascii_lowercase()) {
                kind = k;
                term = rest.trim_start();
            }
        }
        let youtube = after(term, &["yt ", "youtube "]).or_else(|| {
            let lower = term.to_ascii_lowercase();
            [" on youtube", " on yt"].iter().find_map(|suffix| {
                lower.strip_suffix(suffix).map(|title| &term[..title.len()])
            })
        });
        if let Some(title) = youtube {
            term = title;
            kind = "music";
        }
        term = term.trim_matches(['"', '“', '”']).trim();
        if term.is_empty() { term = s; }
        let play = music.is_some() || watch.is_some()
            || (kind == "any" && term == s && term.chars().count() >= 3);
        Self { term: term.into(), kind: kind.into(), private, play, plex_only:false }
    }

    pub(crate) fn filter(&self) -> Kind {
        match self.kind.as_str() {
            "movie" => Kind::Movie,
            "series" => Kind::Series,
            "book" => Kind::Book,
            "music" => Kind::Music,
            _ => Kind::Any,
        }
    }

    pub fn accepts(&self, kind: &str) -> bool {
        self.kind == "any" || self.kind == kind
            || (self.kind == "screen" && matches!(kind, "movie" | "series"))
    }
}

fn control(s: &str) -> Option<Value> {
    if matches!(s, "what's playing" | "what is playing" | "now playing" | "what am i listening to") {
        return Some(json!({"command":"playing"}));
    }
    if matches!(s, "play music" | "play some music" | "play the music" | "play a song" |
        "play the song" | "play track" | "play a track" | "play song" | "play the track") {
        return Some(json!({"command":"music"}));
    }
    let (verb, object) = s.split_once(' ').unwrap_or((s, ""));
    let object = object.strip_prefix("the ").unwrap_or(object);
    if matches!(verb, "pause" | "stop" | "resume" | "continue" | "play" | "next" | "previous" | "skip")
        && matches!(object, "" | "music" | "song" | "track" | "one" | "video" | "playback" | "it") {
        return Some(json!({"command":verb}));
    }
    let mut n = after(s, &["play ", "watch ", "listen to "])?;
    n = after(n, &["the "]).unwrap_or(n);
    n = after(n, &["number ", "result "]).unwrap_or(n);
    if let Some((number, suffix)) = n.split_once(' ') {
        if !matches!(suffix, "one" | "result" | "song" | "track") { return None; }
        n = number;
    }
    let index = match n {
        "first" => 1, "second" => 2, "third" => 3, "fourth" => 4, "fifth" => 5,
        "last" => -1,
        _ => n.parse::<u8>().ok().filter(|n| (1..=99).contains(n))? as i32,
    };
    Some(json!({"command":"select", "index":index}))
}

pub fn route(message: &str, previous: Option<&Plan>, only_local: bool) -> Option<Value> {
    let mut text = message.trim();
    if text.is_empty() || text.len() > 640 || text.contains("<|") || text.chars().any(char::is_control) {
        return None;
    }
    while let Some(rest) = after(text, &["please ", "can you ", "could you ", "would you "]) {
        text = rest;
    }
    let explicit = after(text, &["local:", "find:", "search:"]).is_some();
    let refined = previous.and_then(|p| refinement(text, p)).is_some();
    if !explicit && !refined && plex_query(text).is_none() {
        let lower = text.to_lowercase().replace('’', "'");
        let s = lower.trim_end_matches(['.', '?', '!']);
        let s = s.strip_suffix(" please").unwrap_or(s);
        if matches!(s, "help plugins" | "help tts" | "help kokoro" | "plugin help") {
            return Some(json!({"answer":crate::guide::desktop()}));
        }
        if matches!(s, "help" | "commands" | "what can you do" | "how do i use this") {
            return Some(json!({"answer":"Search for a title or artist, ask for a recommendation, or add files. Try “Find the movie Dune”, “the book instead”, “play the second one” or “pause”. Use local: to skip online catalogs."}));
        }
        if let Some(cmd) = control(s) { return Some(cmd); }
        let first = s.split_whitespace().next().unwrap_or("");
        if after(s, &["play ", "watch ", "read ", "listen to ", "put on ", "find ", "search for ",
            "look up ", "show me ", "get me "]).is_none() &&
            (text.ends_with('?') || s.split_whitespace().count() > 9 ||
            after(s, &["ask:", "chat:", "more like ", "something like ", "similar to ", "give me "]).is_some()
            || matches!(first, "hello" | "hi" | "hey" | "thanks" | "help" | "explain" | "recommend" |
                "suggest" | "tell" | "summarize" | "summarise" | "compare" | "describe" | "why" |
                "when" | "who" | "which" | "where" | "how" | "what" | "is" | "are" | "do" | "does" |
                "can" | "could" | "would" | "should" | "did" | "i" | "i'm" | "let's" | "another" |
                "any" | "download" | "delete" | "share" | "send" | "open" | "save" | "add" |
                "shuffle" | "turn" | "repeat" | "make" | "please" | "yes" | "no")) {
            return Some(json!({"chat":true}));
        }
    }
    let mut plan = Plan::parse(text, previous);
    plan.private |= only_local;
    if plan.term.is_empty() { return None; }
    Some(json!({"plan":plan}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plex_scope_and_followups() {
        for input in ["Aphex Twin plex", "Can you search Plex for Aphex Twin?",
                      "Do I have Aphex Twin on Plex?", "plex: Aphex Twin"] {
            let plan = &route(input, None, false).unwrap()["plan"];
            assert_eq!(plan["term"], "Aphex Twin");
            assert_eq!(plan["plex_only"], true);
            assert_eq!(plan["play"], false);
        }
        let previous = Plan::parse("Aphex Twin", None);
        let scoped = Plan::parse("just Plex", Some(&previous));
        assert!(scoped.plex_only && scoped.term == "Aphex Twin");
        assert_eq!(route("Blue plex", None, true).unwrap()["plan"]["private"], true);
        assert_eq!(route("ask: what is Plex?", None, false).unwrap()["chat"], true);
        assert_eq!(route("How do I connect to Plex?", None, false).unwrap()["chat"], true);
    }
    #[test]
    fn one_parser_for_catalogs_and_local_search() {
        for (q, title, kind) in [
            ("Find the TV show Dark", "Dark", "series"),
            ("Play the album Blue", "Blue", "music"),
            ("Put on Blue", "Blue", "music"),
            ("watch Dune", "Dune", "screen"),
            ("read The Odyssey", "The Odyssey", "book"),
        ] {
            let plan = Plan::parse(q, None);
            assert_eq!(plan.term, title);
            assert_eq!(plan.kind, kind);
        }
    }
    #[test]
    fn youtube_play_requests_allow_local_playback() {
        for input in ["play yt Blue", "watch Blue on YouTube", "play Blue on YT", "YouTube Blue"] {
            let plan = Plan::parse(input, None);
            assert_eq!(plan.term, "Blue");
            assert_eq!(plan.kind, "music");
            assert_eq!(plan.play, input != "YouTube Blue");
        }
        assert_eq!(route("play yt Blue", None, true).unwrap()["plan"]["private"], true);
    }
    #[test]
    fn private_followups_and_controls() {
        let previous = Plan::parse("Find Dune 1984", None);
        let next = Plan::parse("Find music Blue", Some(&previous));
        assert_eq!((next.kind.as_str(), next.term.as_str()), ("music", "Blue"));
        assert_eq!(route("from 2021", Some(&previous), false).unwrap()["plan"]["term"], "Dune 2021");
        assert_eq!(route("all media", Some(&previous), false).unwrap()["plan"]["kind"], "any");
        assert_eq!(route("Blue on Plex please", None, false).unwrap()["plan"]["term"], "Blue");
        assert_eq!(route("play 3", None, false).unwrap()["index"], 3);
        let first = Plan::parse("local: Find the movie Dune", None);
        let book = Plan::parse("the book instead", Some(&first));
        let year = Plan::parse("from 1965", Some(&book));
        assert!(year.private && !year.play);
        assert_eq!((year.term.as_str(),year.kind.as_str()), ("Dune 1965", "book"));
        assert_eq!(route("Please play the second one!", None, false).unwrap()["index"], 2);
        assert_eq!(route("search: Help", None, false).unwrap()["plan"]["term"], "Help");
        assert_eq!(route("What’s playing?", None, false).unwrap()["command"], "playing");
        assert_eq!(route("Recommend a novel", None, false).unwrap()["chat"], true);
        assert_eq!(route("Please local: Dark", None, false).unwrap()["plan"]["private"], true);
    }
}

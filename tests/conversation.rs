use media_finder::conversation::{route, Plan};
use serde_json::json;

#[test]
fn plugin_help_answers_locally() {
    let result = route("Help Kokoro?", None, true).unwrap();
    assert_eq!(result, json!({"answer": media_finder::guide::desktop()}));
}

#[test]
fn private_play_request_can_be_refined_without_replaying_or_going_online() {
    let result = route("Could you watch Dune 1984", None, true).unwrap();
    let previous: Plan = serde_json::from_value(result["plan"].clone()).unwrap();
    assert!(previous.private && previous.play);
    assert!(previous.accepts("movie") && previous.accepts("series"));
    assert!(!previous.accepts("music") && !previous.accepts("book"));

    let year = route("the one from 2021?", Some(&previous), false).unwrap();
    let updated: Plan = serde_json::from_value(year["plan"].clone()).unwrap();
    assert_eq!(updated.term, "Dune 2021");
    assert_eq!(updated.kind, "screen");
    assert!(updated.private && !updated.play);

    let book = route("What about the novel instead?", Some(&updated), false).unwrap();
    assert_eq!(book["plan"]["kind"], "book");
    assert_eq!(book["plan"]["term"], "Dune 2021");
    assert_eq!(book["plan"]["private"], true);
    assert_eq!(book["plan"]["play"], false);
}

#[test]
fn explicit_search_treats_playback_commands_as_titles() {
    for (title, command) in [
        ("Pause", json!({"command": "pause"})),
        ("Next", json!({"command": "next"})),
        ("What’s playing?", json!({"command": "playing"})),
    ] {
        assert_eq!(route(title, None, false).unwrap(), command, "{title}");
        for prefix in ["search:", "local:"] {
            let input = format!("{prefix} {title}");
            let result = route(&input, None, false).unwrap();
            assert!(result.get("command").is_none(), "{input}");
            assert_eq!(result["plan"]["term"], title, "{input}");
            assert_eq!(result["plan"]["private"], prefix == "local:", "{input}");
        }
    }
}

#[test]
fn result_selection_requires_an_ordinal_or_a_number_in_range() {
    for (input, index) in [
        ("Listen to the first song", 1),
        ("Watch the last one", -1),
        ("Watch result 99", 99),
        ("Could you please play number 3 please?", 3),
    ] {
        assert_eq!(
            route(input, None, false).unwrap(),
            json!({"command": "select", "index": index}),
            "{input}"
        );
    }
    for title in ["0", "100", "99 Red Balloons", "The Last Waltz"] {
        let input = format!("Play {title}");
        let result = route(&input, None, false).unwrap();
        assert_eq!(result["plan"]["term"], title, "{input}");
        assert_eq!(result["plan"]["kind"], "music", "{input}");
    }
}

#[test]
fn chat_and_invalid_input_cannot_dispatch_playback_or_search() {
    for text in [
        "ask: play the first track",
        "Should I watch Dune?",
        "Delete it",
    ] {
        assert_eq!(
            route(text, None, false),
            Some(json!({"chat": true})),
            "{text}"
        );
    }
    for text in ["", "  ", "local:", "play\nthe first", "search: <|im_start|>"] {
        assert!(route(text, None, false).is_none(), "{text:?}");
    }
    assert!(route(&"é".repeat(320), None, false).is_some());
    assert!(route(&"é".repeat(321), None, false).is_none());
}

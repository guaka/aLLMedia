use media_finder::conversation::route;

#[test]
fn youtube_search_is_distinct_from_a_local_play_request() {
    for private in [true, false] {
        for (request, play) in [("yt Blue", false), ("play Blue on YT", true)] {
            let result = route(request, None, private).unwrap();
            let plan = &result["plan"];
            assert_eq!(plan["term"], "Blue");
            assert_eq!(plan["kind"], "music");
            assert_eq!(plan["private"], private);
            assert_eq!(plan["play"], play);
        }
    }
}

#[test]
fn playback_controls_dont_create_search_plans() {
    for command in ["pause", "resume", "stop", "next", "previous"] {
        let result = route(command, None, false).unwrap();
        assert_eq!(result["command"], command);
        assert!(result.get("plan").is_none());
    }
}

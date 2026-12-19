use super::*;

#[test]
fn current_line_is_the_last_one_that_has_started() {
    let track_lyrics = TrackLyrics::synced_from_lrc("[00:10.00]first\n[00:20.00]second");
    assert_eq!(
        track_lyrics.current_line_index(Duration::from_secs(5)),
        None
    );
    assert_eq!(
        track_lyrics.current_line_index(Duration::from_secs(10)),
        Some(0)
    );
    assert_eq!(
        track_lyrics.current_line_index(Duration::from_secs(25)),
        Some(1)
    );
}

#[test]
fn search_fallback_picks_the_synced_version_closest_in_length() {
    let query = LyricsQuery {
        artist: "Jeff Buckley".to_owned(),
        title: "Mojo Pin".to_owned(),
        album: "Grace".to_owned(),
        duration_secs: 342,
    };
    let candidate_records: Vec<LrclibRecord> = serde_json::from_str(
        r#"[
            {"duration": 400.0, "syncedLyrics": "[00:01.00]live version"},
            {"duration": 343.0, "plainLyrics": "unsynced studio version", "syncedLyrics": null},
            {"duration": 341.0, "syncedLyrics": "[00:01.00]document version"},
            {"duration": 342.0, "syncedLyrics": "[00:01.00]grace version"}
        ]"#,
    )
    .expect("the search results parse");
    let TrackLyrics::Synced(timed_lines) = closest_search_match(candidate_records, &query) else {
        panic!("the closest match has synced lyrics");
    };
    let [only_line] = timed_lines.as_slice() else {
        panic!("the closest match has one line");
    };
    assert_eq!(only_line.starts_at, Duration::from_secs(1));
    assert_eq!(only_line.text, "grace version");
    assert_eq!(
        closest_search_match(Vec::new(), &query),
        TrackLyrics::Missing
    );
}

use super::*;

fn line_texts(track_lyrics: &TrackLyrics) -> Vec<(f64, &str)> {
    let TrackLyrics::Synced(timed_lines) = track_lyrics else {
        return Vec::new();
    };
    timed_lines
        .iter()
        .map(|timed_line| (timed_line.starts_at.as_secs_f64(), timed_line.text.as_str()))
        .collect()
}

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
    assert_eq!(
        line_texts(&closest_search_match(candidate_records, &query)),
        [(1.0, "grace version")]
    );
    assert_eq!(
        closest_search_match(Vec::new(), &query),
        TrackLyrics::Missing
    );
}

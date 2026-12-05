//! Golden vectors for normalisation / similarity / scoring / canonical IDs / candidate index.
//! Expected values are hand-traced from the Swift implementation (and from the Swift unit tests);
//! hashes were computed independently with Python hashlib.
use merge_core::canonical::*;
use merge_core::index::CoreCandidateIndex;
use merge_core::model::*;
use merge_core::scoring::*;
use merge_core::similarity::*;
use merge_core::text::*;

#[test]
fn title_vectors() {
    for (i, o) in [
        ("Test Song", "test song"),
        ("Test Song (Explicit)", "test song"),
        ("Test Song [Radio Edit]", "test song"),
        ("Song Name (feat. Artist B)", "song name"),
        ("Blue (with Sia)", "blue"),
        ("With Confidence", "with confidence"),
        ("Café Del Mar - Remix", "cafe del mar"),
        ("Alive", "a"), // Swift quirk: "live" is removed as a substring
        ("  Spaces   Everywhere  ", "spaces everywhere"),
        ("", ""),
        ("日本語", ""), // non [a-z0-9] characters are dropped
    ] {
        assert_eq!(normalize_title(i), o, "title {i:?}");
    }
}

#[test]
fn artist_vectors() {
    for (i, o) in [
        ("Artist A feat. Artist B", "artist a"),
        ("Artist A & Artist B", "artist a artist b"),
        ("Simon & Garfunkel", "simon garfunkel"),
        ("Felix Jaehn", "felix jaehn"),
        ("X Ambassadors", "x ambassadors"),
        ("Drake x Future", "drake"),
        ("Taft", "taft"),
        ("Earth, Wind & Fire", "earth wind fire"),
        ("Tom and Jerry", "tom jerry"),
        ("Beyoncé", "beyonce"),
        ("Sigur Rós", "sigur ros"),
        ("Łukasz Ø", "ukasz"), // stroke letters are not folded by Foundation (dropped by the ASCII filter)
        ("Mötley Crüe", "motley crue"),
    ] {
        assert_eq!(normalize_artist(i, true), o, "artist {i:?}");
    }
    assert_eq!(normalize_artist("A feat. B", false), "a feat b");
}

#[test]
fn album_vectors() {
    for (i, o) in [
        ("Album Name (Deluxe Edition)", "album name"),
        ("Album Name [2015 Remaster]", "album name"),
        ("Abbey Road 1969", "abbey road"),
        ("1989", ""),
        (
            "Greatest Hits 20th Anniversary Edition 2019",
            "greatest hits 20th",
        ),
        ("Hits12345", "hits12345"),
    ] {
        assert_eq!(normalize_album(i), o, "album {i:?}");
    }
}

#[test]
fn search_query_vectors() {
    assert_eq!(
        search_query_plain("Song (Remastered 2011)", "Band"),
        "Song Band"
    );
    assert_eq!(
        search_query_plain("Song [Live] (Radio)", "Band"),
        "Song Band"
    );
    assert_eq!(search_query_plain("Plain", "Band"), "Plain Band");
    assert_eq!(search_query_plain("Open (paren", "B"), "Open (paren B");
    assert_eq!(search_query_plain("Mixed (a]", "B"), "Mixed B");
}

#[test]
fn similarity_vectors() {
    assert_eq!(similarity("hello", "hello"), 1.0);
    assert_eq!(similarity("HELLO", "hello"), 1.0);
    assert_eq!(similarity("", "x"), 0.0);
    assert_eq!(similarity("abc", "abcd"), 0.75);
    assert!((similarity("kitten", "sitting") - (1.0 - 3.0 / 7.0)).abs() < 1e-15);
    assert!(similarity("hello", "world") <= 0.5);
    // grapheme-cluster length (Swift String.count): "e\u{301}" is one character
    assert_eq!(similarity("e\u{301}x", "e\u{301}"), 0.5);
    // canonical equivalence: precomposed vs decomposed are the same string
    assert_eq!(similarity("caf\u{e9}", "cafe\u{301}"), 1.0);
    assert!((similarity("caf\u{e9} x", "cafe\u{301} y") - 5.0 / 6.0).abs() < 1e-15);
}

#[test]
fn duration_and_isrc() {
    assert_eq!(duration_score(Some(200), Some(200), 5), 1.0);
    assert!((duration_score(Some(200), Some(203), 5) - 0.4).abs() < 1e-15);
    assert_eq!(duration_score(Some(200), Some(206), 5), 0.0);
    assert_eq!(duration_score(None, Some(1), 5), 0.5);
    assert!(matches_within_tolerance(None, Some(1), 5));
    assert!(is_acceptable_difference(Some(0), Some(2), 5, true));
    assert!(!is_acceptable_difference(Some(0), Some(3), 5, true));
    assert!(is_valid_isrc("US-RC1-23-45678"));
    assert!(!is_valid_isrc("usrc12345678"));
    assert!(!is_valid_isrc("USRC1234567"));
}

#[test]
fn canonical_ids_match_python_sha256() {
    assert_eq!(
        canonical_track_id(
            "Test Song",
            "Test Artist",
            Some("Test Album"),
            Some(180),
            None
        ),
        "1d46f624c7fef79378f208ab4bc03dde"
    );
    assert_eq!(
        canonical_track_id(
            "  TEST SONG ",
            "test artist",
            Some("TEST ALBUM"),
            Some(180),
            Some("  ")
        ),
        "1d46f624c7fef79378f208ab4bc03dde"
    );
    assert_eq!(
        canonical_track_id("Title", "Artist", None, None, None),
        "34a33f56a759180503492c1276c8697c"
    );
    assert_eq!(
        canonical_track_id("x", "y", None, Some(1), Some(" usrc1 ")),
        "isrc:USRC1"
    );
    assert_eq!(
        canonical_track_id("Halo", "Beyoncé", Some("I Am..."), Some(261), None),
        "63b941bec1269627dfecfaf2eedda0b9"
    );
    assert_eq!(
        canonical_playlist_id("My Playlist", None),
        "b36f22b9967b2ecee229a9305d49c19e"
    );
    assert_eq!(
        canonical_playlist_id(" My PLAYLIST ", Some("User456")),
        "cd307de0a68f1541fc36390935d10c7f"
    );
}

#[test]
fn rounding_and_conversions() {
    assert_eq!(rounded_duration_seconds(Some(215_999)), Some(216));
    assert_eq!(rounded_duration_seconds(Some(216_000)), Some(216));
    assert_eq!(rounded_duration_seconds(Some(499)), Some(0));
    assert_eq!(rounded_duration_seconds(Some(500)), Some(1));
    assert_eq!(rounded_duration_seconds(None), None);

    let s = CoreSpotifyTrackRef {
        id: "sp1".into(),
        name: "Test Song".into(),
        artist_names: vec![],
        album_name: Some("Test Album".into()),
        duration_ms: Some(180_000),
        is_explicit: Some(true),
        isrc: Some("USRC12345678".into()),
    };
    let t = spotify_track(&s);
    assert_eq!(
        (
            t.artist.as_str(),
            t.availability,
            t.spotify_id.as_deref(),
            t.apple_id.as_deref()
        ),
        ("Unknown Artist", AVAIL_SPOTIFY, Some("sp1"), None)
    );
    assert_eq!(t.id, "isrc:USRC12345678");

    let p = CoreApplePlaylistRef {
        id: "p.1".into(),
        name: "N".into(),
        description: None,
        track_refs: vec![],
    };
    assert_eq!(apple_playlist(&p).id, "apple:p.1");
    let p = CoreApplePlaylistRef { id: "".into(), ..p };
    assert_eq!(apple_playlist(&p).id, canonical_playlist_id("N", None));
    let sp = CoreSpotifyPlaylistRef {
        id: "x".into(),
        name: "My Playlist".into(),
        owner: Some("User456".into()),
        description: None,
        track_refs: vec![s],
    };
    let c = spotify_playlist(&sp);
    assert_eq!(
        (
            c.id.as_str(),
            c.track_ids.len(),
            c.source_spotify_id.as_deref()
        ),
        ("cd307de0a68f1541fc36390935d10c7f", 1, Some("x"))
    );
}

fn trk(
    id: &str,
    title: &str,
    artist: &str,
    album: Option<&str>,
    dur: Option<i64>,
    isrc: Option<&str>,
    avail: u32,
) -> CoreTrack {
    CoreTrack {
        id: id.into(),
        title: title.into(),
        artist: artist.into(),
        album: album.map(Into::into),
        duration_seconds: dur,
        is_explicit: None,
        isrc: isrc.map(Into::into),
        spotify_id: None,
        apple_id: None,
        availability: avail,
    }
}

#[test]
fn scorer_vectors() {
    let sc = Scorer::default();
    let a = trk("a", "Song", "Artist", None, Some(200), None, AVAIL_SPOTIFY);
    let same = trk("b", "Song", "Artist", None, Some(200), None, AVAIL_APPLE);
    let s = sc.score(&a, &same);
    assert_eq!(s.method, CoreMatchMethod::Fuzzy);
    assert!((s.score - 0.925).abs() < 1e-12, "{}", s.score); // .4 + .35 + .5*.15 + .1
    assert!(s.is_auto_match());

    let i1 = trk("a", "Foo", "X", None, Some(1), Some("usrc1"), AVAIL_SPOTIFY);
    let i2 = trk(
        "b",
        "Completely different",
        "Y",
        None,
        Some(500),
        Some("USRC1"),
        AVAIL_APPLE,
    );
    let s = sc.score(&i1, &i2);
    assert_eq!(
        (
            s.method,
            s.score,
            s.components.isrc_bonus,
            s.components.duration_score
        ),
        (CoreMatchMethod::Isrc, 0.95, 0.95, 0.0)
    );

    let far = trk("c", "Zzz Qqq", "Nobody", None, Some(999), None, AVAIL_APPLE);
    assert_eq!(
        sc.make_decision(&a, std::slice::from_ref(&far)),
        CoreMatchDecision::NoMatch
    );
    assert_eq!(sc.make_decision(&a, &[]), CoreMatchDecision::NoMatch);
    match sc.make_decision(&a, &[far, same.clone()]) {
        CoreMatchDecision::Auto { candidate } => assert_eq!(candidate.candidate_id, "b"),
        d => panic!("{d:?}"),
    }
    // ambiguous band: identical text, duration far off -> .4 + .35 + .075 + 0 = 0.825
    let amb = trk("d", "Song", "Artist", None, Some(300), None, AVAIL_APPLE);
    match sc.make_decision(&a, &[amb]) {
        CoreMatchDecision::Ambiguous { candidates } => {
            assert_eq!(candidates.len(), 1);
            assert!((candidates[0].score - 0.825).abs() < 1e-12);
        }
        d => panic!("{d:?}"),
    }
}

#[test]
fn decide_manual_skip_and_rejections() {
    let src = trk("s", "Song", "Artist", None, Some(200), None, AVAIL_SPOTIFY);
    let cand = trk("c1", "Song", "Artist", None, Some(200), None, AVAIL_APPLE);
    let sc = Scorer::default();
    let ctx = CoreMatchContext {
        manual_mapping_target_id: Some("m1".into()),
        manual_mapping_confidence: None,
        skipped: true,
        rejected_candidate_ids: vec![],
    };
    match decide(&sc, &src, std::slice::from_ref(&cand), &ctx) {
        CoreMatchDecision::Auto { candidate } => assert_eq!(
            (
                candidate.candidate_id.as_str(),
                candidate.score,
                candidate.method
            ),
            ("m1", 1.0, CoreMatchMethod::Manual)
        ),
        d => panic!("{d:?}"),
    }
    let ctx = CoreMatchContext {
        skipped: true,
        ..Default::default()
    };
    assert_eq!(
        decide(&sc, &src, std::slice::from_ref(&cand), &ctx),
        CoreMatchDecision::Skipped
    );
    let ctx = CoreMatchContext {
        rejected_candidate_ids: vec!["c1".into()],
        ..Default::default()
    };
    assert_eq!(
        decide(&sc, &src, std::slice::from_ref(&cand), &ctx),
        CoreMatchDecision::NoMatch
    );
    assert!(matches!(
        decide(&sc, &src, &[cand], &CoreMatchContext::default()),
        CoreMatchDecision::Auto { .. }
    ));
}

#[test]
fn candidate_index_isrc_postings_and_ranking() {
    let mut tracks = vec![
        trk(
            "spot-only",
            "Song",
            "Rare Artist",
            None,
            None,
            None,
            AVAIL_SPOTIFY,
        ),
        trk(
            "late-true",
            "Real Song",
            "Rare Artist",
            None,
            None,
            Some("usabc1"),
            AVAIL_APPLE,
        ),
        trk(
            "dup-isrc",
            "Other",
            "Someone",
            None,
            None,
            Some("USABC1"),
            AVAIL_APPLE,
        ),
    ];
    for i in 0..60 {
        tracks.push(trk(
            &format!("n{i}"),
            &format!("Noise {i}"),
            "The Common Band",
            None,
            None,
            None,
            AVAIL_APPLE,
        ));
    }
    tracks.push(trk(
        "true-late",
        "Target Track",
        "The Rare Soloist",
        None,
        None,
        None,
        AVAIL_APPLE,
    ));
    let idx = CoreCandidateIndex::new(tracks, CoreMusicService::AppleMusic, 10, 5);
    assert_eq!(idx.count(), 63, "Spotify-only track excluded");
    assert_eq!(
        idx.track_for_isrc("USABC1".into()).unwrap().id,
        "late-true",
        "first ISRC wins, case-insensitive"
    );
    assert!(idx.track_for_isrc("".into()).is_none());

    let src = trk("s", "x", "x", None, None, Some("usAbc1"), AVAIL_SPOTIFY);
    assert_eq!(
        idx.candidates_for(src)
            .iter()
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>(),
        vec!["late-true"]
    );

    // rare words are used first; "the" (60 postings > threshold 10) is skipped once "rare"/"soloist" matched
    let c = idx.metadata_candidates("Target Track".into(), "The Rare Soloist".into());
    assert_eq!(c[0].id, "true-late");
    assert!(c.len() <= 5);
    assert!(
        c.iter().all(|t| !t.id.starts_with('n')),
        "common-word postings not used: {:?}",
        c.iter().map(|t| &t.id).collect::<Vec<_>>()
    );
    // only a common word -> falls back to that posting list, ranked + truncated to maxCandidates
    let only_common = idx.metadata_candidates("Noise 7".into(), "Common".into());
    assert_eq!(only_common.len(), 5);
    assert_eq!(only_common[0].id, "n7");
    assert!(
        idx.metadata_candidates("x".into(), "zzz unknown".into())
            .is_empty()
    );
}

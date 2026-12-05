//! API clients against recorded fixture responses (no network, no live tokens).
mod common;
use common::*;
use merge_core::apple::CoreAppleClient;
use merge_core::http::*;
use merge_core::spotify::CoreSpotifyClient;
use std::sync::Arc;

fn spotify(t: Arc<Recorded>, sleeps: Arc<dyn Sleeper>) -> CoreSpotifyClient {
    CoreSpotifyClient::with_sleeper(
        t,
        tok("SP_TOKEN"),
        "https://api.spotify.com/v1".into(),
        RetryPolicy {
            max_attempts: 3,
            base_delay: 0.001,
            max_delay: 0.01,
            jitter: 0.0,
        },
        sleeps,
    )
}
fn apple(t: Arc<Recorded>, sleeps: Arc<dyn Sleeper>, user: bool) -> CoreAppleClient {
    CoreAppleClient::with_sleeper(
        t,
        tok("DEV"),
        if user { tok("USER") } else { None },
        "https://api.music.apple.com".into(),
        "us".into(),
        RetryPolicy {
            max_attempts: 3,
            base_delay: 0.001,
            max_delay: 0.01,
            jitter: 0.0,
        },
        sleeps,
    )
}

#[test]
fn spotify_saved_tracks_follow_next_and_skip_local_and_null() {
    let t = Arc::new(Recorded::default());
    t.on("/v1/me/tracks?limit=50", ok("spotify_saved_tracks_p1.json"));
    t.on(
        "/v1/me/tracks?offset=2&limit=2",
        ok("spotify_saved_tracks_p2.json"),
    );
    let tracks = spotify(t.clone(), nosleep()).fetch_saved_tracks().unwrap();
    assert_eq!(tracks.len(), 2, "local file + null track dropped");
    assert_eq!(tracks[0].id, "4uLU6hMCjMI75M1A2tKUQC");
    assert_eq!(tracks[0].isrc.as_deref(), Some("GBARL9300135"));
    assert_eq!(tracks[0].artist_names, vec!["Rick Astley"]);
    assert_eq!(tracks[0].duration_ms, Some(213573));
    assert_eq!(tracks[1].artist_names, vec!["Ed Sheeran", "Other"]);
    assert_eq!(tracks[1].album_name.as_deref(), Some("÷"));
    assert_eq!(tracks[1].is_explicit, Some(true));
    assert_eq!(
        t.urls(),
        vec![
            "https://api.spotify.com/v1/me/tracks?limit=50",
            "https://api.spotify.com/v1/me/tracks?offset=2&limit=2"
        ]
    );
    let reqs = t.requests.lock().unwrap();
    assert!(reqs.iter().all(|(_, h)| {
        h.iter()
            .any(|x| x.name == "Authorization" && x.value == "Bearer SP_TOKEN")
    }));
}

#[test]
fn spotify_playlists_with_tracks_owner_and_empty_description() {
    let t = Arc::new(Recorded::default());
    t.on("/v1/me/playlists?limit=50", ok("spotify_playlists.json"));
    t.on(
        "/v1/playlists/pl1/tracks?limit=100",
        ok("spotify_playlist_pl1_tracks.json"),
    );
    t.on(
        "/v1/playlists/pl2/tracks?limit=100",
        ok("spotify_playlist_pl2_tracks.json"),
    );
    let pls = spotify(t, nosleep()).fetch_playlists().unwrap();
    assert_eq!(pls.len(), 2);
    assert_eq!(pls[0].owner.as_deref(), Some("Ben"));
    assert_eq!(pls[0].description, None, "empty description -> nil");
    assert_eq!(pls[0].track_refs.len(), 1);
    assert_eq!(
        pls[1].owner.as_deref(),
        Some("ben123"),
        "falls back to owner id"
    );
    assert_eq!(pls[1].description.as_deref(), Some("deep work"));
    assert!(pls[1].track_refs.is_empty());
}

#[test]
fn spotify_retries_429_honoring_retry_after_then_succeeds() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/me/tracks?limit=50",
        Reply {
            status: 429,
            body: b"slow down".to_vec(),
            retry_after: Some(2.0),
        },
    );
    t.on(
        "/v1/me/tracks?limit=50",
        Reply {
            status: 503,
            body: vec![],
            retry_after: None,
        },
    );
    t.on("/v1/me/tracks?limit=50", ok("spotify_saved_tracks_p2.json"));
    let s = Arc::new(Sleeps::default());
    let tracks = spotify(t.clone(), s.clone()).fetch_saved_tracks().unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(t.requests.lock().unwrap().len(), 3);
    let sl = s.0.lock().unwrap();
    assert_eq!(sl.len(), 2);
    assert!(sl[0] >= 2.0, "Retry-After beats the 1ms backoff: {sl:?}");
    assert!(sl[1] < 0.1);
}

#[test]
fn spotify_gives_up_after_max_attempts_and_does_not_retry_4xx() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/me/tracks?limit=50",
        Reply {
            status: 500,
            body: b"boom".to_vec(),
            retry_after: None,
        },
    );
    let err = spotify(t.clone(), nosleep())
        .fetch_saved_tracks()
        .unwrap_err();
    assert!(matches!(err, CoreApiError::Http { status: 500, .. }));
    assert_eq!(t.requests.lock().unwrap().len(), 3);

    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/me/tracks?limit=50",
        Reply {
            status: 401,
            body: b"{\"error\":\"expired\"}".to_vec(),
            retry_after: None,
        },
    );
    let err = spotify(t.clone(), nosleep())
        .fetch_saved_tracks()
        .unwrap_err();
    match err {
        CoreApiError::Http {
            status, message, ..
        } => {
            assert_eq!(status, 401);
            assert_eq!(message.as_deref(), Some("{\"error\":\"expired\"}"));
        }
        e => panic!("{e:?}"),
    }
    assert_eq!(t.requests.lock().unwrap().len(), 1, "401 is not retried");
}

#[test]
fn spotify_malformed_json_is_a_decode_error() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/me/tracks?limit=50",
        Reply {
            status: 200,
            body: b"{\"items\": 5}".to_vec(),
            retry_after: None,
        },
    );
    assert!(matches!(
        spotify(t, nosleep()).fetch_saved_tracks(),
        Err(CoreApiError::Decode { .. })
    ));
}

#[test]
fn spotify_search_builds_encoded_query_clamps_limit_and_parses() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/search?q=Halo%20Beyonc%C3%A9&type=track&limit=50",
        ok("spotify_search.json"),
    );
    let r = spotify(t.clone(), nosleep())
        .search("Halo Beyoncé".into(), 500)
        .unwrap();
    assert_eq!(r.len(), 1, "track without id dropped");
    assert_eq!(r[0].isrc.as_deref(), Some("USSM10802978"));
    assert_eq!(
        t.urls()[0],
        "https://api.spotify.com/v1/search?q=Halo%20Beyonc%C3%A9&type=track&limit=50"
    );
}

#[test]
fn spotify_search_without_token_returns_nothing_and_makes_no_request() {
    let t = Arc::new(Recorded::default());
    let c = CoreSpotifyClient::with_sleeper(
        t.clone(),
        None,
        "https://api.spotify.com/v1".into(),
        RetryPolicy::new(3, 0.001),
        nosleep(),
    );
    assert!(c.search("x".into(), 10).unwrap().is_empty());
    assert!(t.requests.lock().unwrap().is_empty());
}

#[test]
fn apple_library_songs_follow_relative_next_prefer_catalog_id() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/me/library/songs?limit=100",
        ok("apple_library_songs_p1.json"),
    );
    t.on(
        "/v1/me/library/songs?offset=2&limit=100",
        ok("apple_library_songs_p2.json"),
    );
    let songs = apple(t.clone(), nosleep(), true)
        .fetch_library_songs()
        .unwrap();
    assert_eq!(songs.len(), 3);
    assert_eq!(songs[0].id, "1445011651", "catalog id preferred");
    assert_eq!(songs[0].is_explicit, Some(false));
    assert_eq!(songs[1].id, "i.BBB", "falls back to library id");
    assert_eq!(songs[1].is_explicit, None, "no contentRating -> nil");
    assert_eq!(songs[2].is_explicit, Some(true));
    assert_eq!(songs[2].duration_ms, Some(100500));
    let reqs = t.requests.lock().unwrap();
    assert_eq!(
        reqs[0].0,
        "https://api.music.apple.com/v1/me/library/songs?limit=100"
    );
    let h = &reqs[1].1;
    assert!(
        h.iter()
            .any(|x| x.name == "Authorization" && x.value == "Bearer DEV")
    );
    assert!(
        h.iter()
            .any(|x| x.name == "Music-User-Token" && x.value == "USER")
    );
}

#[test]
fn apple_playlists_with_tracks() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/me/library/playlists?limit=100",
        ok("apple_library_playlists.json"),
    );
    t.on(
        "/v1/me/library/playlists/p.111/tracks?limit=100",
        ok("apple_playlist_p111_tracks.json"),
    );
    t.on(
        "/v1/me/library/playlists/p.222/tracks?limit=100",
        ok("apple_playlist_p222_tracks.json"),
    );
    let pls = apple(t, nosleep(), true).fetch_playlists().unwrap();
    assert_eq!(pls.len(), 2);
    assert_eq!(pls[0].description.as_deref(), Some("Go hard"));
    assert_eq!(pls[0].track_refs[0].id, "999");
    assert_eq!(pls[1].description, None);
    assert!(pls[1].track_refs.is_empty());
}

#[test]
fn apple_library_without_user_token_requires_auth() {
    let t = Arc::new(Recorded::default());
    let c = apple(t.clone(), nosleep(), false);
    assert!(!c.uses_rest());
    assert_eq!(
        c.fetch_library_songs().unwrap_err(),
        CoreApiError::AuthRequired
    );
    assert!(t.requests.lock().unwrap().is_empty());
}

#[test]
fn apple_library_retries_429() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/me/library/songs?limit=100",
        Reply {
            status: 429,
            body: vec![],
            retry_after: Some(1.0),
        },
    );
    t.on(
        "/v1/me/library/songs?limit=100",
        ok("apple_library_songs_p2.json"),
    );
    let s = Arc::new(Sleeps::default());
    assert_eq!(
        apple(t, s.clone(), true)
            .fetch_library_songs()
            .unwrap()
            .len(),
        1
    );
    assert!(s.0.lock().unwrap()[0] >= 1.0);
}

#[test]
fn apple_search_builds_url_clamps_limit_and_marks_explicit_false() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/catalog/us/search?term=Halo%20Beyonc%C3%A9&types=songs&limit=25",
        ok("apple_search.json"),
    );
    let c = CoreAppleClient::with_sleeper(
        t.clone(),
        tok("DEV"),
        None,
        "https://api.music.apple.com/v1".into(),
        "us".into(),
        RetryPolicy::new(3, 0.001),
        nosleep(),
    );
    let r = c.search("Halo Beyoncé".into(), 99).unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].id, "1445011651");
    assert_eq!(r[0].is_explicit, Some(false));
    assert_eq!(
        r[1].is_explicit,
        Some(false),
        "search maps missing rating to false (unlike library)"
    );
    assert_eq!(
        t.urls()[0],
        "https://api.music.apple.com/v1/catalog/us/search?term=Halo%20Beyonc%C3%A9&types=songs&limit=25"
    );
}

#[test]
fn apple_search_empty_results_and_no_token() {
    let t = Arc::new(Recorded::default());
    t.on(
        "/v1/catalog/us/search?term=a&types=songs&limit=1",
        ok("apple_search_empty.json"),
    );
    let c = CoreAppleClient::with_sleeper(
        t.clone(),
        tok("DEV"),
        None,
        "https://api.music.apple.com/v1".into(),
        "us".into(),
        RetryPolicy::new(3, 0.001),
        nosleep(),
    );
    assert!(c.search("a".into(), 0).unwrap().is_empty());
    let c = CoreAppleClient::with_sleeper(
        t.clone(),
        None,
        None,
        "https://api.music.apple.com/v1".into(),
        "us".into(),
        RetryPolicy::new(3, 0.001),
        nosleep(),
    );
    let before = t.requests.lock().unwrap().len();
    assert!(c.search("a".into(), 5).unwrap().is_empty());
    assert_eq!(t.requests.lock().unwrap().len(), before);
}

//! Port of `Normalizer` (Util/Normalizer.swift): canonical IDs and service-ref -> canonical conversions.
use crate::model::*;
use sha2::{Digest, Sha256};

/// `trimmingCharacters(in: .whitespacesAndNewlines)`
fn trim_all(s: &str) -> &str {
    s.trim()
}

fn hash32(input: &str) -> String {
    let d = Sha256::digest(input.as_bytes());
    let mut hex = String::with_capacity(64);
    for b in d {
        hex.push_str(&format!("{b:02x}"));
    }
    hex.truncate(32);
    hex
}

pub fn rounded_duration_seconds(ms: Option<i64>) -> Option<i64> {
    ms.map(|m| (m + 500) / 1000)
}

pub fn canonical_track_id(
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_seconds: Option<i64>,
    isrc: Option<&str>,
) -> String {
    if let Some(code) = isrc.map(trim_all).filter(|c| !c.is_empty()) {
        return format!("isrc:{}", code.to_uppercase());
    }
    let t = trim_all(&title.to_lowercase()).to_string();
    let a = trim_all(&artist.to_lowercase()).to_string();
    let al = album
        .map(|x| trim_all(&x.to_lowercase()).to_string())
        .unwrap_or_default();
    hash32(&format!("{a}|{t}|{al}|{}", duration_seconds.unwrap_or(0)))
}

pub fn canonical_playlist_id(name: &str, owner: Option<&str>) -> String {
    let n = trim_all(&name.to_lowercase()).to_string();
    let o = owner
        .map(|x| trim_all(&x.to_lowercase()).to_string())
        .unwrap_or_default();
    hash32(&format!("{o}|{n}"))
}

pub fn spotify_track(r: &CoreSpotifyTrackRef) -> CoreTrack {
    let duration = rounded_duration_seconds(r.duration_ms);
    let artist = r
        .artist_names
        .first()
        .cloned()
        .unwrap_or_else(|| "Unknown Artist".into());
    CoreTrack {
        id: canonical_track_id(
            &r.name,
            &artist,
            r.album_name.as_deref(),
            duration,
            r.isrc.as_deref(),
        ),
        title: r.name.clone(),
        artist,
        album: r.album_name.clone(),
        duration_seconds: duration,
        is_explicit: r.is_explicit,
        isrc: r.isrc.clone(),
        spotify_id: Some(r.id.clone()),
        apple_id: None,
        availability: AVAIL_SPOTIFY,
    }
}

pub fn apple_track(r: &CoreAppleTrackRef) -> CoreTrack {
    let duration = rounded_duration_seconds(r.duration_ms);
    CoreTrack {
        id: canonical_track_id(
            &r.name,
            &r.artist_name,
            r.album_name.as_deref(),
            duration,
            r.isrc.as_deref(),
        ),
        title: r.name.clone(),
        artist: r.artist_name.clone(),
        album: r.album_name.clone(),
        duration_seconds: duration,
        is_explicit: r.is_explicit,
        isrc: r.isrc.clone(),
        spotify_id: None,
        apple_id: Some(r.id.clone()),
        availability: AVAIL_APPLE,
    }
}

pub fn spotify_playlist(p: &CoreSpotifyPlaylistRef) -> CoreCanonicalPlaylist {
    CoreCanonicalPlaylist {
        id: canonical_playlist_id(&p.name, p.owner.as_deref()),
        name: p.name.clone(),
        owner: p.owner.clone(),
        description: p.description.clone(),
        track_ids: p.track_refs.iter().map(|t| spotify_track(t).id).collect(),
        source_spotify_id: Some(p.id.clone()),
        source_apple_id: None,
    }
}

pub fn apple_playlist(p: &CoreApplePlaylistRef) -> CoreCanonicalPlaylist {
    let id = if p.id.is_empty() {
        canonical_playlist_id(&p.name, None)
    } else {
        format!("apple:{}", p.id)
    };
    CoreCanonicalPlaylist {
        id,
        name: p.name.clone(),
        owner: None,
        description: p.description.clone(),
        track_ids: p.track_refs.iter().map(|t| apple_track(t).id).collect(),
        source_spotify_id: None,
        source_apple_id: Some(p.id.clone()),
    }
}

#[uniffi::export]
pub fn core_rounded_duration_seconds(duration_ms: Option<i64>) -> Option<i64> {
    rounded_duration_seconds(duration_ms)
}
#[uniffi::export]
pub fn core_canonical_track_id(
    title: String,
    artist: String,
    album: Option<String>,
    duration_seconds: Option<i64>,
    isrc: Option<String>,
) -> String {
    canonical_track_id(
        &title,
        &artist,
        album.as_deref(),
        duration_seconds,
        isrc.as_deref(),
    )
}
#[uniffi::export]
pub fn core_canonical_playlist_id(name: String, owner: Option<String>) -> String {
    canonical_playlist_id(&name, owner.as_deref())
}
#[uniffi::export]
pub fn core_spotify_track_to_canonical(track: CoreSpotifyTrackRef) -> CoreTrack {
    spotify_track(&track)
}
#[uniffi::export]
pub fn core_apple_track_to_canonical(track: CoreAppleTrackRef) -> CoreTrack {
    apple_track(&track)
}
#[uniffi::export]
pub fn core_spotify_playlist_to_canonical(
    playlist: CoreSpotifyPlaylistRef,
) -> CoreCanonicalPlaylist {
    spotify_playlist(&playlist)
}
#[uniffi::export]
pub fn core_apple_playlist_to_canonical(playlist: CoreApplePlaylistRef) -> CoreCanonicalPlaylist {
    apple_playlist(&playlist)
}

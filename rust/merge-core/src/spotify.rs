//! Spotify Web API client (library paging + search); port of SpotifyLibraryServiceImpl / SpotifySearchServiceImpl.
use crate::http::*;
use crate::model::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Deserialize)]
struct Page<T> {
    items: Vec<T>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Artist {
    name: String,
}
#[derive(Deserialize)]
struct Album {
    name: Option<String>,
}
#[derive(Deserialize)]
struct ApiTrack {
    id: Option<String>,
    name: String,
    artists: Vec<Artist>,
    album: Option<Album>,
    duration_ms: Option<i64>,
    explicit: Option<bool>,
    external_ids: Option<HashMap<String, String>>,
    is_local: Option<bool>,
}

impl ApiTrack {
    /// Local files and removed tracks have no ID and can't be migrated.
    fn into_ref(self) -> Option<CoreSpotifyTrackRef> {
        let id = self.id?;
        if self.is_local == Some(true) {
            return None;
        }
        Some(CoreSpotifyTrackRef {
            id,
            name: self.name,
            artist_names: self.artists.into_iter().map(|a| a.name).collect(),
            album_name: self.album.and_then(|a| a.name),
            duration_ms: self.duration_ms,
            is_explicit: self.explicit,
            isrc: self.external_ids.and_then(|m| m.get("isrc").cloned()),
        })
    }
}

#[derive(Deserialize)]
struct Item {
    track: Option<ApiTrack>,
}
#[derive(Deserialize)]
struct Owner {
    display_name: Option<String>,
    id: Option<String>,
}
#[derive(Deserialize)]
struct ApiPlaylist {
    id: String,
    name: String,
    description: Option<String>,
    owner: Option<Owner>,
}

pub fn parse_search(data: &[u8]) -> Result<Vec<CoreSpotifyTrackRef>, CoreApiError> {
    #[derive(Deserialize)]
    struct Tracks {
        items: Vec<ApiTrack>,
    }
    #[derive(Deserialize)]
    struct Resp {
        tracks: Tracks,
    }
    let r: Resp = serde_json::from_slice(data).map_err(decode_err)?;
    Ok(r.tracks
        .items
        .into_iter()
        .filter_map(ApiTrack::into_ref)
        .collect())
}

#[derive(uniffi::Object)]
pub struct CoreSpotifyClient {
    transport: Arc<dyn CoreHttpTransport>,
    token: Option<Arc<dyn CoreTokenProvider>>,
    base_url: String,
    retry: RetryPolicy,
    sleeper: Arc<dyn Sleeper>,
}

impl CoreSpotifyClient {
    pub fn with_sleeper(
        transport: Arc<dyn CoreHttpTransport>,
        token: Option<Arc<dyn CoreTokenProvider>>,
        base_url: String,
        retry: RetryPolicy,
        sleeper: Arc<dyn Sleeper>,
    ) -> Self {
        Self {
            transport,
            token,
            base_url,
            retry,
            sleeper,
        }
    }

    fn auth(&self) -> Result<Vec<CoreHttpHeader>, CoreApiError> {
        let t = self.token.as_ref().ok_or(CoreApiError::AuthRequired)?;
        Ok(vec![header(
            "Authorization",
            format!("Bearer {}", t.token()?),
        )])
    }

    fn paginate<T: for<'de> Deserialize<'de>>(
        &self,
        first: String,
    ) -> Result<Vec<T>, CoreApiError> {
        let mut out = Vec::new();
        let mut next = Some(first);
        while let Some(url) = next {
            let data = self.retry.execute(self.sleeper.as_ref(), || {
                get_checked(&self.transport, &url, self.auth()?)
            })?;
            let page: Page<T> = serde_json::from_slice(&data).map_err(decode_err)?;
            out.extend(page.items);
            next = page.next.filter(|n| url::Url::parse(n).is_ok());
        }
        Ok(out)
    }

    fn url(&self, path: &str, limit: u32) -> String {
        build_url(&self.base_url, path, &[("limit", limit.to_string())])
    }
}

#[uniffi::export]
impl CoreSpotifyClient {
    #[uniffi::constructor]
    pub fn new(
        transport: Arc<dyn CoreHttpTransport>,
        token: Option<Arc<dyn CoreTokenProvider>>,
        base_url: String,
        max_attempts: u32,
        base_delay_secs: f64,
        max_delay_secs: f64,
        jitter_factor: f64,
    ) -> Self {
        Self::with_sleeper(
            transport,
            token,
            base_url,
            RetryPolicy {
                max_attempts,
                base_delay: base_delay_secs,
                max_delay: max_delay_secs,
                jitter: jitter_factor,
            },
            Arc::new(ThreadSleeper),
        )
    }

    pub fn fetch_saved_tracks(&self) -> Result<Vec<CoreSpotifyTrackRef>, CoreApiError> {
        let items: Vec<Item> = self.paginate(self.url("me/tracks", 50))?;
        Ok(items
            .into_iter()
            .filter_map(|i| i.track?.into_ref())
            .collect())
    }

    pub fn fetch_playlist_tracks(
        &self,
        playlist_id: String,
    ) -> Result<Vec<CoreSpotifyTrackRef>, CoreApiError> {
        let items: Vec<Item> =
            self.paginate(self.url(&format!("playlists/{playlist_id}/tracks"), 100))?;
        Ok(items
            .into_iter()
            .filter_map(|i| i.track?.into_ref())
            .collect())
    }

    pub fn fetch_playlists(&self) -> Result<Vec<CoreSpotifyPlaylistRef>, CoreApiError> {
        let playlists: Vec<ApiPlaylist> = self.paginate(self.url("me/playlists", 50))?;
        let mut out = Vec::new();
        for p in playlists {
            let tracks = self.fetch_playlist_tracks(p.id.clone())?;
            out.push(CoreSpotifyPlaylistRef {
                id: p.id,
                name: p.name,
                owner: p.owner.and_then(|o| o.display_name.or(o.id)),
                description: p.description.filter(|d| !d.is_empty()),
                track_refs: tracks,
            });
        }
        Ok(out)
    }

    /// Without a token provider, search returns no results (same as the Swift client).
    pub fn search(
        &self,
        query: String,
        limit: i64,
    ) -> Result<Vec<CoreSpotifyTrackRef>, CoreApiError> {
        if self.token.is_none() {
            return Ok(vec![]);
        }
        let url = build_url(
            &self.base_url,
            "search",
            &[
                ("q", query),
                ("type", "track".into()),
                ("limit", limit.clamp(1, 50).to_string()),
            ],
        );
        let data = get_checked(&self.transport, &url, self.auth()?)?;
        parse_search(&data)
    }
}

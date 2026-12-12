//! Apple Music REST client (library paging + catalog search); port of AppleLibraryServiceImpl (REST path)
//! and AppleSearchServiceImpl. The MusicKit fallback stays in Swift (MusicKit-only API).
use crate::http::*;
use crate::model::*;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct PlayParams {
    #[serde(rename = "catalogId")]
    catalog_id: Option<String>,
}
#[derive(Deserialize)]
struct SongAttrs {
    name: String,
    #[serde(rename = "artistName")]
    artist_name: String,
    #[serde(rename = "albumName")]
    album_name: Option<String>,
    #[serde(rename = "durationInMillis")]
    duration_in_millis: Option<i64>,
    #[serde(rename = "contentRating")]
    content_rating: Option<String>,
    isrc: Option<String>,
    #[serde(rename = "playParams")]
    play_params: Option<PlayParams>,
}
#[derive(Deserialize)]
struct Song {
    id: String,
    attributes: SongAttrs,
}

impl Song {
    /// Library songs: prefer the catalog ID so the same song matches across libraries.
    fn library_ref(self) -> CoreAppleTrackRef {
        let a = self.attributes;
        CoreAppleTrackRef {
            id: a.play_params.and_then(|p| p.catalog_id).unwrap_or(self.id),
            name: a.name,
            artist_name: a.artist_name,
            album_name: a.album_name,
            duration_ms: a.duration_in_millis,
            is_explicit: a.content_rating.map(|r| r == "explicit"),
            isrc: a.isrc,
        }
    }
    fn search_ref(self) -> CoreAppleTrackRef {
        let a = self.attributes;
        CoreAppleTrackRef {
            id: self.id,
            name: a.name,
            artist_name: a.artist_name,
            album_name: a.album_name,
            duration_ms: a.duration_in_millis,
            is_explicit: Some(a.content_rating.as_deref() == Some("explicit")),
            isrc: a.isrc,
        }
    }
}

pub fn parse_search(data: &[u8]) -> Result<Vec<CoreAppleTrackRef>, CoreApiError> {
    #[derive(Deserialize)]
    struct Songs {
        data: Vec<Song>,
    }
    #[derive(Deserialize)]
    struct Results {
        songs: Option<Songs>,
    }
    #[derive(Deserialize)]
    struct Resp {
        results: Results,
    }
    let r: Resp = serde_json::from_slice(data).map_err(decode_err)?;
    Ok(r.results
        .songs
        .map(|s| s.data)
        .unwrap_or_default()
        .into_iter()
        .map(Song::search_ref)
        .collect())
}

#[derive(Deserialize)]
struct Description {
    standard: Option<String>,
}
#[derive(Deserialize)]
struct PlaylistAttrs {
    name: String,
    description: Option<Description>,
}
#[derive(Deserialize)]
struct ApiPlaylist {
    id: String,
    attributes: PlaylistAttrs,
}

#[derive(uniffi::Object)]
pub struct CoreAppleClient {
    transport: Arc<dyn CoreHttpTransport>,
    developer_token: Option<Arc<dyn CoreTokenProvider>>,
    user_token: Option<Arc<dyn CoreTokenProvider>>,
    base_url: String,
    storefront: String,
    retry: RetryPolicy,
    sleeper: Arc<dyn Sleeper>,
}

impl CoreAppleClient {
    #[allow(clippy::too_many_arguments)]
    pub fn with_sleeper(
        transport: Arc<dyn CoreHttpTransport>,
        developer_token: Option<Arc<dyn CoreTokenProvider>>,
        user_token: Option<Arc<dyn CoreTokenProvider>>,
        base_url: String,
        storefront: String,
        retry: RetryPolicy,
        sleeper: Arc<dyn Sleeper>,
    ) -> Self {
        Self {
            transport,
            developer_token,
            user_token,
            base_url,
            storefront,
            retry,
            sleeper,
        }
    }

    fn headers(&self) -> Result<Vec<CoreHttpHeader>, CoreApiError> {
        let (Some(d), Some(u)) = (&self.developer_token, &self.user_token) else {
            return Err(CoreApiError::AuthRequired);
        };
        Ok(vec![
            header("Authorization", format!("Bearer {}", d.token()?)),
            header("Music-User-Token", u.token()?),
        ])
    }

    /// Follows Apple's relative `next` links ("/v1/me/library/songs?offset=100").
    fn paginate<T: for<'de> Deserialize<'de>>(
        &self,
        first_path: &str,
    ) -> Result<Vec<T>, CoreApiError> {
        if self.developer_token.is_none() || self.user_token.is_none() {
            return Err(CoreApiError::AuthRequired);
        }
        let base = url::Url::parse(&self.base_url).map_err(|e| CoreApiError::Decode {
            message: e.to_string(),
        })?;
        let mut out = Vec::new();
        let mut next = Some(first_path.to_string());
        while let Some(path) = next {
            let Ok(url) = base.join(&path) else { break };
            let data = self.retry.execute(self.sleeper.as_ref(), || {
                get_checked(&self.transport, url.as_str(), self.headers()?)
            })?;
            let page: Page<T> = serde_json::from_slice(&data).map_err(decode_err)?;
            out.extend(page.data);
            next = page.next;
        }
        Ok(out)
    }
}

#[uniffi::export]
impl CoreAppleClient {
    #[uniffi::constructor]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        transport: Arc<dyn CoreHttpTransport>,
        developer_token: Option<Arc<dyn CoreTokenProvider>>,
        user_token: Option<Arc<dyn CoreTokenProvider>>,
        base_url: String,
        storefront: String,
        max_attempts: u32,
        base_delay_secs: f64,
        max_delay_secs: f64,
        jitter_factor: f64,
    ) -> Self {
        Self::with_sleeper(
            transport,
            developer_token,
            user_token,
            base_url,
            storefront,
            RetryPolicy {
                max_attempts,
                base_delay: base_delay_secs,
                max_delay: max_delay_secs,
                jitter: jitter_factor,
            },
            Arc::new(ThreadSleeper),
        )
    }

    /// True when both tokens are present (REST path); otherwise Swift falls back to MusicKit.
    pub fn uses_rest(&self) -> bool {
        self.developer_token.is_some() && self.user_token.is_some()
    }

    pub fn fetch_library_songs(&self) -> Result<Vec<CoreAppleTrackRef>, CoreApiError> {
        let songs: Vec<Song> = self.paginate("/v1/me/library/songs?limit=100")?;
        Ok(songs.into_iter().map(Song::library_ref).collect())
    }

    pub fn fetch_playlists(&self) -> Result<Vec<CoreApplePlaylistRef>, CoreApiError> {
        let mut out = Vec::new();
        let playlists: Vec<ApiPlaylist> = self.paginate("/v1/me/library/playlists?limit=100")?;
        for p in playlists {
            let tracks: Vec<Song> = self.paginate(&format!(
                "/v1/me/library/playlists/{}/tracks?limit=100",
                p.id
            ))?;
            out.push(CoreApplePlaylistRef {
                id: p.id,
                name: p.attributes.name,
                description: p.attributes.description.and_then(|d| d.standard),
                track_refs: tracks.into_iter().map(Song::library_ref).collect(),
            });
        }
        Ok(out)
    }

    /// Catalog search; without a developer token returns no results (same as the Swift client).
    pub fn search(
        &self,
        query: String,
        limit: i64,
    ) -> Result<Vec<CoreAppleTrackRef>, CoreApiError> {
        let Some(dev) = &self.developer_token else {
            return Ok(vec![]);
        };
        let url = build_url(
            &self.base_url,
            &format!("catalog/{}/search", self.storefront),
            &[
                ("term", query),
                ("types", "songs".into()),
                ("limit", limit.clamp(1, 25).to_string()),
            ],
        );
        let data = get_checked(
            &self.transport,
            &url,
            vec![header("Authorization", format!("Bearer {}", dev.token()?))],
        )?;
        parse_search(&data)
    }
}

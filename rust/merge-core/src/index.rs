//! Port of `CandidateIndex` (blocking index over the tracks available on one service).
use crate::model::*;
use crate::similarity::similarity;
use crate::text::{normalize_artist, normalize_title};
use std::collections::{BTreeSet, HashMap};

#[derive(uniffi::Object)]
pub struct CoreCandidateIndex {
    target: CoreMusicService,
    tracks: Vec<CoreTrack>,
    titles: Vec<String>,
    artists: Vec<String>,
    by_isrc: HashMap<String, usize>,
    postings: HashMap<String, Vec<usize>>,
    common_word_threshold: usize,
    max_candidates: usize,
}

fn words(artist_norm: &str) -> Vec<String> {
    let mut seen = Vec::<String>::new();
    for w in artist_norm.split(' ').filter(|w| !w.is_empty()) {
        if !seen.iter().any(|s| s == w) {
            seen.push(w.to_string());
        }
    }
    seen
}

#[uniffi::export]
impl CoreCandidateIndex {
    #[uniffi::constructor]
    pub fn new(
        tracks: Vec<CoreTrack>,
        target_service: CoreMusicService,
        common_word_threshold: u32,
        max_candidates: u32,
    ) -> Self {
        let flag = target_service.flag();
        let available: Vec<CoreTrack> = tracks
            .into_iter()
            .filter(|t| t.availability & flag != 0)
            .collect();
        let mut titles = Vec::new();
        let mut artists = Vec::new();
        let mut by_isrc = HashMap::new();
        let mut postings: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, t) in available.iter().enumerate() {
            titles.push(normalize_title(&t.title));
            let a = normalize_artist(&t.artist, true);
            if let Some(code) = t.isrc.as_ref().filter(|c| !c.is_empty()) {
                by_isrc.entry(code.to_uppercase()).or_insert(i);
            }
            for w in words(&a) {
                postings.entry(w).or_default().push(i);
            }
            artists.push(a);
        }
        Self {
            target: target_service,
            tracks: available,
            titles,
            artists,
            by_isrc,
            postings,
            common_word_threshold: common_word_threshold as usize,
            max_candidates: max_candidates as usize,
        }
    }

    pub fn target_service(&self) -> CoreMusicService {
        self.target
    }

    pub fn count(&self) -> u32 {
        self.tracks.len() as u32
    }

    pub fn track_for_isrc(&self, isrc: String) -> Option<CoreTrack> {
        if isrc.is_empty() {
            return None;
        }
        self.by_isrc
            .get(&isrc.to_uppercase())
            .map(|&i| self.tracks[i].clone())
    }

    pub fn candidates_for(&self, source: CoreTrack) -> Vec<CoreTrack> {
        if let Some(hit) = source.isrc.clone().and_then(|c| self.track_for_isrc(c)) {
            return vec![hit];
        }
        self.metadata_candidates(source.title, source.artist)
    }

    pub fn metadata_candidates(&self, title: String, artist: String) -> Vec<CoreTrack> {
        let src_artist = normalize_artist(&artist, true);
        let mut lists: Vec<(&String, &Vec<usize>)> = Vec::new();
        let ws = words(&src_artist);
        for w in &ws {
            if let Some((k, v)) = self.postings.get_key_value(w) {
                lists.push((k, v));
            }
        }
        if lists.is_empty() {
            return vec![];
        }
        lists.sort_by(|a, b| a.1.len().cmp(&b.1.len()).then_with(|| a.0.cmp(b.0)));
        let mut picked = BTreeSet::new();
        for (_, list) in lists {
            if list.len() > self.common_word_threshold && !picked.is_empty() {
                break;
            }
            picked.extend(list.iter().copied());
        }
        let src_title = normalize_title(&title);
        let mut ranked: Vec<(usize, f64)> = picked
            .into_iter()
            .map(|i| {
                let ts = similarity(&src_title, &self.titles[i]);
                let asc = similarity(&src_artist, &self.artists[i]);
                (i, ts * 0.6 + asc * 0.4)
            })
            .collect();
        ranked.sort_by(|a, b| {
            if a.1 != b.1 {
                b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                a.0.cmp(&b.0)
            }
        });
        ranked
            .into_iter()
            .take(self.max_candidates)
            .map(|(i, _)| self.tracks[i].clone())
            .collect()
    }
}

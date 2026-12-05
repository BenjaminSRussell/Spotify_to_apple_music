//! Port of `StringSimilarity` + `DurationMatcher` + `ISRCMatcher`.
use crate::model::{CoreMatchWeights, CoreTrack};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

fn graphemes(s: &str) -> Vec<&str> {
    s.graphemes(true).collect()
}

fn levenshtein(a: &[&str], b: &[&str]) -> usize {
    let (m, n) = (a.len(), b.len());
    let mut prev: Vec<usize> = (0..=n).collect();
    for i in 1..=m {
        let mut cur = vec![i; n + 1];
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[n]
}

/// Case-insensitive normalised-Levenshtein similarity with a containment shortcut (0.0...1.0).
pub fn similarity(a: &str, b: &str) -> f64 {
    // Swift compares Strings/Characters by canonical equivalence, so compare NFC forms.
    let (a, b): (String, String) = (
        a.to_lowercase().nfc().collect(),
        b.to_lowercase().nfc().collect(),
    );
    if a == b {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (ga, gb) = (graphemes(&a), graphemes(&b));
    let (shorter, longer) = (ga.len().min(gb.len()), ga.len().max(gb.len()));
    if a.contains(&b) || b.contains(&a) {
        return shorter as f64 / longer as f64;
    }
    1.0 - (levenshtein(&ga, &gb) as f64 / longer as f64)
}

#[uniffi::export]
pub fn core_similarity(a: String, b: String) -> f64 {
    similarity(&a, &b)
}

pub fn track_similarity(
    t1: &str,
    a1: &str,
    al1: Option<&str>,
    t2: &str,
    a2: &str,
    al2: Option<&str>,
    w: &CoreMatchWeights,
) -> f64 {
    let mut total = similarity(t1, t2) * w.title + similarity(a1, a2) * w.artist;
    if let (Some(x), Some(y)) = (al1, al2) {
        total += similarity(x, y) * w.album;
    }
    total
}

#[uniffi::export]
pub fn core_track_similarity(
    title1: String,
    artist1: String,
    album1: Option<String>,
    title2: String,
    artist2: String,
    album2: Option<String>,
    weights: CoreMatchWeights,
) -> f64 {
    track_similarity(
        &title1,
        &artist1,
        album1.as_deref(),
        &title2,
        &artist2,
        album2.as_deref(),
        &weights,
    )
}

// ---- DurationMatcher ----

pub fn matches_within_tolerance(d1: Option<i64>, d2: Option<i64>, tol: i64) -> bool {
    match (d1, d2) {
        (Some(a), Some(b)) => (a - b).abs() <= tol,
        _ => true,
    }
}

pub fn duration_score(d1: Option<i64>, d2: Option<i64>, tol: i64) -> f64 {
    let (Some(a), Some(b)) = (d1, d2) else {
        return 0.5;
    };
    let diff = (a - b).abs();
    if diff == 0 {
        1.0
    } else if diff <= tol {
        1.0 - (diff as f64 / tol as f64)
    } else {
        0.0
    }
}

pub fn is_acceptable_difference(d1: Option<i64>, d2: Option<i64>, tol: i64, strict: bool) -> bool {
    let (Some(a), Some(b)) = (d1, d2) else {
        return true;
    };
    (a - b).abs() <= if strict { tol / 2 } else { tol }
}

#[uniffi::export]
pub fn core_duration_matches(d1: Option<i64>, d2: Option<i64>, tolerance: i64) -> bool {
    matches_within_tolerance(d1, d2, tolerance)
}
#[uniffi::export]
pub fn core_duration_score(d1: Option<i64>, d2: Option<i64>, tolerance: i64) -> f64 {
    duration_score(d1, d2, tolerance)
}
#[uniffi::export]
pub fn core_duration_difference(d1: Option<i64>, d2: Option<i64>) -> Option<i64> {
    Some((d1? - d2?).abs())
}
#[uniffi::export]
pub fn core_duration_acceptable(
    d1: Option<i64>,
    d2: Option<i64>,
    tolerance: i64,
    strict_mode: bool,
) -> bool {
    is_acceptable_difference(d1, d2, tolerance, strict_mode)
}

// ---- ISRCMatcher ----

pub fn has_matching_isrc(a: &CoreTrack, b: &CoreTrack) -> bool {
    match (&a.isrc, &b.isrc) {
        (Some(x), Some(y)) if !x.is_empty() && !y.is_empty() => {
            x.to_lowercase() == y.to_lowercase()
        }
        _ => false,
    }
}

pub fn is_valid_isrc(isrc: &str) -> bool {
    let cleaned = isrc.replace('-', "");
    cleaned.graphemes(true).count() == 12
        && cleaned.chars().all(|c| c.is_uppercase() || c.is_numeric())
}

#[uniffi::export]
pub fn core_has_matching_isrc(track1: CoreTrack, track2: CoreTrack) -> bool {
    has_matching_isrc(&track1, &track2)
}
#[uniffi::export]
pub fn core_isrc_match_score(track1: CoreTrack, track2: CoreTrack) -> f64 {
    if has_matching_isrc(&track1, &track2) {
        0.95
    } else {
        0.0
    }
}
#[uniffi::export]
pub fn core_is_valid_isrc(isrc: String) -> bool {
    is_valid_isrc(&isrc)
}

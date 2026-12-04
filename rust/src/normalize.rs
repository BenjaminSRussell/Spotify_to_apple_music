//! Port of `TextNormalizer.swift` (`TrackTextNormalizer`).

use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Version markers stripped from titles, in the same order as the Swift code.
const VERSION_PATTERNS: &[&str] = &[
    "radio edit",
    "explicit version",
    "explicit",
    "clean version",
    "clean",
    "album version",
    "single version",
    "acoustic version",
    "acoustic",
    "live version",
    "live",
    "remix",
    // "remastered" must come before "remaster": the Swift order removed "remaster"
    // first and left a stray "ed" in "Song (Remastered)". Deliberate fix.
    "remastered",
    "remaster",
    "instrumental",
];

/// Edition markers stripped from album names, in the same order as the Swift code.
const EDITION_PATTERNS: &[&str] = &[
    "deluxe edition",
    "deluxe",
    "expanded edition",
    "remastered", // before "remaster", see VERSION_PATTERNS
    "remaster",
    "anniversary edition",
    "special edition",
    "limited edition",
    "bonus track edition",
    "explicit version",
    "clean version",
];

const TITLE_MARKERS: &[&str] = &["feat", "ft", "featuring", "with"];
const ARTIST_MARKERS: &[&str] = &["feat", "ft", "featuring", "with", "vs", "x"];

/// The three normalized fields used for fuzzy comparison.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NormalizedTrackKey {
    pub title_key: String,
    pub artist_key: String,
    pub album_key: Option<String>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct TrackTextNormalizer;

impl TrackTextNormalizer {
    pub fn new() -> Self {
        Self
    }

    /// Normalize a track title: strip version markers and anything after a
    /// featured-artist marker (unless the marker is the first word).
    pub fn normalize_title(&self, text: &str) -> String {
        let mut s = normalize(text);
        for pattern in VERSION_PATTERNS {
            s = s.replace(pattern, "");
        }
        s = cut_at_marker(&s, TITLE_MARKERS);
        collapse_and_trim(&s)
    }

    /// Normalize an artist name. With `extract_primary`, everything from a
    /// featured/collaboration marker onward is dropped.
    pub fn normalize_artist(&self, text: &str, extract_primary: bool) -> String {
        let mut s = normalize(text);
        if extract_primary {
            s = cut_at_marker(&s, ARTIST_MARKERS);
        }
        s = s.replace(" and ", " ").replace(" & ", " ").replace(',', "");
        collapse_and_trim(&s)
    }

    /// Normalize an album name: strip edition markers, standalone 4-digit years.
    pub fn normalize_album(&self, text: &str) -> String {
        let mut s = normalize(text);
        for pattern in EDITION_PATTERNS {
            s = s.replace(pattern, "");
        }
        let without_years: Vec<&str> = s
            .split_whitespace()
            .filter(|tok| !(tok.len() == 4 && tok.bytes().all(|b| b.is_ascii_digit())))
            .collect();
        without_years.join(" ")
    }

    pub fn make_key(&self, title: &str, artist: &str, album: Option<&str>) -> NormalizedTrackKey {
        NormalizedTrackKey {
            title_key: self.normalize_title(title),
            artist_key: self.normalize_artist(artist, true),
            album_key: album.map(|a| self.normalize_album(a)),
        }
    }
}

/// Lowercase, strip diacritics, drop every character outside `[a-z0-9\s]`, collapse whitespace.
fn normalize(text: &str) -> String {
    let folded: String = text
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c.is_whitespace())
        .collect();
    collapse_and_trim(&folded)
}

fn collapse_and_trim(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cut `text` before the first word (other than the first) that is a marker.
/// If no marker is found the text is returned unchanged.
fn cut_at_marker(text: &str, markers: &[&str]) -> String {
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    let cut = words
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, w)| markers.contains(*w))
        .map(|(idx, _)| idx);
    match cut {
        Some(idx) => words[..idx].join(" "),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_plain_lowercases() {
        assert_eq!(
            TrackTextNormalizer.normalize_title("Test Song"),
            "test song"
        );
    }

    #[test]
    fn title_strips_parenthetical_explicit_tag() {
        assert_eq!(
            TrackTextNormalizer.normalize_title("Test Song (Explicit)"),
            "test song"
        );
    }

    #[test]
    fn title_strips_bracketed_radio_edit() {
        assert_eq!(
            TrackTextNormalizer.normalize_title("Test Song [Radio Edit]"),
            "test song"
        );
    }

    #[test]
    fn title_cuts_at_featured_marker() {
        assert_eq!(
            TrackTextNormalizer.normalize_title("Song feat. Someone Else"),
            "song"
        );
    }

    #[test]
    fn title_keeps_marker_when_it_is_first_word() {
        assert_eq!(
            TrackTextNormalizer.normalize_title("With Confidence"),
            "with confidence"
        );
    }

    #[test]
    fn diacritics_are_folded() {
        assert_eq!(
            TrackTextNormalizer.normalize_title("Café Déjà Vu"),
            "cafe deja vu"
        );
    }

    #[test]
    fn artist_extracts_primary() {
        let n = TrackTextNormalizer;
        assert_eq!(n.normalize_artist("Drake feat. Rihanna", true), "drake");
        assert_eq!(
            n.normalize_artist("Drake feat. Rihanna", false),
            "drake feat rihanna"
        );
    }

    #[test]
    fn artist_keeps_leading_x_and_taft() {
        let n = TrackTextNormalizer;
        assert_eq!(n.normalize_artist("X Ambassadors", true), "x ambassadors");
        assert_eq!(n.normalize_artist("Felix Jaehn", true), "felix jaehn");
        assert_eq!(n.normalize_artist("Taft", true), "taft");
    }

    #[test]
    fn artist_and_is_collapsed() {
        assert_eq!(
            TrackTextNormalizer.normalize_artist("Simon and Garfunkel", true),
            "simon garfunkel"
        );
    }

    #[test]
    fn album_strips_edition_and_years() {
        let n = TrackTextNormalizer;
        assert_eq!(
            n.normalize_album("Abbey Road (Deluxe Edition)"),
            "abbey road"
        );
        assert_eq!(n.normalize_album("Abbey Road 2015"), "abbey road");
        assert_eq!(n.normalize_album("Room 2015abc"), "room 2015abc");
    }

    #[test]
    fn make_key_fills_all_fields() {
        let key =
            TrackTextNormalizer.make_key("Song (Remastered)", "Artist feat. X", Some("Album 2011"));
        assert_eq!(key.title_key, "song");
        assert_eq!(key.artist_key, "artist");
        assert_eq!(key.album_key.as_deref(), Some("album"));

        let no_album = TrackTextNormalizer.make_key("Song", "Artist", None);
        assert_eq!(no_album.album_key, None);
    }
}

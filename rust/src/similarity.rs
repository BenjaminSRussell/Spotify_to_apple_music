//! Port of `StringSimilarity.swift`.

use crate::scorer::MatchWeights;

/// Fuzzy string similarity in the range 0.0..=1.0.
#[derive(Debug, Default, Clone, Copy)]
pub struct StringSimilarity;

impl StringSimilarity {
    pub fn new() -> Self {
        Self
    }

    /// Fuzzy match entry point. The Swift version falls back to `similarity`
    /// until Fuse-swift is wired in, so this does the same.
    pub fn fuzzy_match(&self, a: &str, b: &str) -> f64 {
        self.similarity(a, b)
    }

    /// Case-insensitive similarity: identical strings score 1.0, containment scores
    /// the length ratio, everything else scores `1 - levenshtein / max_len`.
    pub fn similarity(&self, a: &str, b: &str) -> f64 {
        let a = a.to_lowercase();
        let b = b.to_lowercase();

        if a == b {
            return 1.0;
        }
        if a.is_empty() || b.is_empty() {
            return 0.0;
        }

        if a.contains(&b) || b.contains(&a) {
            let la = a.chars().count();
            let lb = b.chars().count();
            return la.min(lb) as f64 / la.max(lb) as f64;
        }

        let distance = levenshtein(&a, &b);
        let max_len = a.chars().count().max(b.chars().count());
        1.0 - distance as f64 / max_len as f64
    }

    /// Weighted title / artist / (optional) album similarity. Like the Swift code,
    /// the album term only counts when both albums are present, and duration is not
    /// part of this score.
    #[allow(clippy::too_many_arguments)]
    pub fn track_similarity(
        &self,
        title1: &str,
        artist1: &str,
        album1: Option<&str>,
        title2: &str,
        artist2: &str,
        album2: Option<&str>,
        weights: &MatchWeights,
    ) -> f64 {
        let title = self.similarity(title1, title2);
        let artist = self.similarity(artist1, artist2);
        let mut total = title * weights.title + artist * weights.artist;

        if let (Some(a1), Some(a2)) = (album1, album2) {
            total += self.similarity(a1, a2) * weights.album;
        }
        total
    }
}

/// Levenshtein edit distance over Unicode scalar values, using two rolling rows.
pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();

    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];

    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1) // deletion
                .min(cur[j - 1] + 1) // insertion
                .min(prev[j - 1] + cost); // substitution
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_strings_score_one() {
        assert_eq!(StringSimilarity.similarity("hello", "hello"), 1.0);
    }

    #[test]
    fn comparison_is_case_insensitive() {
        assert_eq!(StringSimilarity.similarity("HELLO", "hello"), 1.0);
    }

    #[test]
    fn empty_side_scores_zero() {
        assert_eq!(StringSimilarity.similarity("", "abc"), 0.0);
        assert_eq!(StringSimilarity.similarity("abc", ""), 0.0);
    }

    #[test]
    fn containment_scores_length_ratio() {
        // "song" is contained in "song remix" (10 chars): 4 / 10
        assert!((StringSimilarity.similarity("song", "song remix") - 4.0 / 10.0).abs() < 1e-9);
        assert!((StringSimilarity.similarity("abc", "xabcx") - 3.0 / 5.0).abs() < 1e-9);
    }

    #[test]
    fn different_strings_are_low() {
        assert!(StringSimilarity.similarity("hello", "world") < 0.5);
    }

    #[test]
    fn levenshtein_known_distances() {
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert_eq!(levenshtein("", "abc"), 3);
        assert_eq!(levenshtein("abc", "abc"), 0);
    }

    #[test]
    fn levenshtein_counts_unicode_scalars() {
        assert_eq!(levenshtein("café", "cafe"), 1);
    }

    #[test]
    fn track_similarity_uses_weights_and_optional_album() {
        let w = MatchWeights::default();
        let full = StringSimilarity.track_similarity(
            "Song",
            "Artist",
            Some("Album"),
            "Song",
            "Artist",
            Some("Album"),
            &w,
        );
        assert!((full - 0.9).abs() < 1e-9); // 0.40 + 0.35 + 0.15

        let no_album = StringSimilarity.track_similarity(
            "Song",
            "Artist",
            None,
            "Song",
            "Artist",
            Some("Album"),
            &w,
        );
        assert!((no_album - 0.75).abs() < 1e-9); // album term skipped
    }
}

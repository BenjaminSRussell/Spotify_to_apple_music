//! Port of `ConfidenceScorer.swift` and the match model types from `MatchModels.swift`.

use std::cmp::Ordering;

use crate::duration::DurationMatcher;
use crate::isrc::{IsrcMatcher, ISRC_MATCH_SCORE};
use crate::normalize::TrackTextNormalizer;
use crate::similarity::StringSimilarity;

/// Scores at or above this are accepted automatically.
pub const AUTO_MATCH_THRESHOLD: f64 = 0.85;
/// Scores in `[AMBIGUOUS_THRESHOLD, AUTO_MATCH_THRESHOLD)` wait for a human decision.
pub const AMBIGUOUS_THRESHOLD: f64 = 0.65;
/// Album score used when either side has no album.
pub const NEUTRAL_ALBUM_SCORE: f64 = 0.5;
/// Maximum number of candidates returned in an ambiguous decision.
pub const AMBIGUOUS_LIMIT: usize = 5;

/// Field weights for fuzzy scoring. Defaults sum to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchWeights {
    pub title: f64,
    pub artist: f64,
    pub album: f64,
    pub duration: f64,
}

impl Default for MatchWeights {
    fn default() -> Self {
        Self {
            title: 0.40,
            artist: 0.35,
            album: 0.15,
            duration: 0.10,
        }
    }
}

/// The subset of `CanonicalTrack` the matcher reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_seconds: Option<i64>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchScoreComponents {
    pub title_score: f64,
    pub artist_score: f64,
    pub album_score: f64,
    pub duration_score: f64,
    pub isrc_bonus: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMethod {
    Isrc,
    Fuzzy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchScore {
    pub candidate_id: String,
    pub score: f64,
    pub components: MatchScoreComponents,
    pub method: MatchMethod,
}

impl MatchScore {
    pub fn is_auto_match(&self) -> bool {
        self.score >= AUTO_MATCH_THRESHOLD
    }

    pub fn is_ambiguous(&self) -> bool {
        self.score >= AMBIGUOUS_THRESHOLD && self.score < AUTO_MATCH_THRESHOLD
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    NoMatch,
    Auto(MatchScore),
    Ambiguous(Vec<MatchScore>),
}

#[derive(Debug, Clone)]
pub struct ConfidenceScorer {
    weights: MatchWeights,
    isrc: IsrcMatcher,
    duration: DurationMatcher,
    similarity: StringSimilarity,
    normalizer: TrackTextNormalizer,
}

impl Default for ConfidenceScorer {
    fn default() -> Self {
        Self::new(MatchWeights::default(), 5)
    }
}

impl ConfidenceScorer {
    pub fn new(weights: MatchWeights, duration_tolerance_seconds: i64) -> Self {
        Self {
            weights,
            isrc: IsrcMatcher,
            duration: DurationMatcher::new(duration_tolerance_seconds),
            similarity: StringSimilarity,
            normalizer: TrackTextNormalizer,
        }
    }

    /// Score one candidate. An ISRC match short-circuits to 0.95; otherwise fuzzy
    /// field-weighted scoring is used.
    pub fn score(&self, source: &Track, candidate: &Track) -> MatchScore {
        if self
            .isrc
            .has_matching_isrc(source.isrc.as_deref(), candidate.isrc.as_deref())
        {
            return MatchScore {
                candidate_id: candidate.id.clone(),
                score: ISRC_MATCH_SCORE,
                components: MatchScoreComponents {
                    title_score: 1.0,
                    artist_score: 1.0,
                    album_score: 1.0,
                    duration_score: self
                        .duration
                        .duration_score(source.duration_seconds, candidate.duration_seconds),
                    isrc_bonus: ISRC_MATCH_SCORE,
                },
                method: MatchMethod::Isrc,
            };
        }
        self.score_fuzzy(source, candidate)
    }

    fn score_fuzzy(&self, source: &Track, candidate: &Track) -> MatchScore {
        let s = self
            .normalizer
            .make_key(&source.title, &source.artist, source.album.as_deref());
        let c = self.normalizer.make_key(
            &candidate.title,
            &candidate.artist,
            candidate.album.as_deref(),
        );

        let title_score = self.similarity.similarity(&s.title_key, &c.title_key);
        let artist_score = self.similarity.similarity(&s.artist_key, &c.artist_key);
        let album_score = match (&s.album_key, &c.album_key) {
            (Some(a), Some(b)) => self.similarity.similarity(a, b),
            _ => NEUTRAL_ALBUM_SCORE,
        };
        let duration_score = self
            .duration
            .duration_score(source.duration_seconds, candidate.duration_seconds);

        let score = title_score * self.weights.title
            + artist_score * self.weights.artist
            + album_score * self.weights.album
            + duration_score * self.weights.duration;

        MatchScore {
            candidate_id: candidate.id.clone(),
            score,
            components: MatchScoreComponents {
                title_score,
                artist_score,
                album_score,
                duration_score,
                isrc_bonus: 0.0,
            },
            method: MatchMethod::Fuzzy,
        }
    }

    /// All candidates scored, highest first.
    pub fn score_candidates(&self, source: &Track, candidates: &[Track]) -> Vec<MatchScore> {
        let mut scores: Vec<MatchScore> =
            candidates.iter().map(|c| self.score(source, c)).collect();
        scores.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal));
        scores
    }

    pub fn top_candidates(
        &self,
        source: &Track,
        candidates: &[Track],
        limit: usize,
    ) -> Vec<MatchScore> {
        let mut scores = self.score_candidates(source, candidates);
        scores.truncate(limit);
        scores
    }

    /// Auto-accept the top candidate when it scores >= 0.85. Otherwise return up to
    /// five candidates in the ambiguous band, or `NoMatch`.
    pub fn make_decision(&self, source: &Track, candidates: &[Track]) -> Decision {
        if candidates.is_empty() {
            return Decision::NoMatch;
        }
        let scores = self.score_candidates(source, candidates);
        let Some(top) = scores.first() else {
            return Decision::NoMatch;
        };
        if top.is_auto_match() {
            return Decision::Auto(top.clone());
        }
        let ambiguous: Vec<MatchScore> = scores
            .iter()
            .filter(|s| s.is_ambiguous())
            .take(AMBIGUOUS_LIMIT)
            .cloned()
            .collect();
        if ambiguous.is_empty() {
            Decision::NoMatch
        } else {
            Decision::Ambiguous(ambiguous)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(
        id: &str,
        title: &str,
        artist: &str,
        album: Option<&str>,
        dur: Option<i64>,
        isrc: Option<&str>,
    ) -> Track {
        Track {
            id: id.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.map(str::to_string),
            duration_seconds: dur,
            isrc: isrc.map(str::to_string),
        }
    }

    #[test]
    fn isrc_match_scores_095_with_isrc_method() {
        let scorer = ConfidenceScorer::default();
        let src = track(
            "s",
            "Anything",
            "Nobody",
            None,
            Some(200),
            Some("USRC17607839"),
        );
        let cand = track(
            "c",
            "Totally Different",
            "Other",
            None,
            Some(200),
            Some("usrc17607839"),
        );
        let score = scorer.score(&src, &cand);
        assert_eq!(score.method, MatchMethod::Isrc);
        assert_eq!(score.score, 0.95);
        assert_eq!(score.components.isrc_bonus, 0.95);
        assert_eq!(score.candidate_id, "c");
    }

    #[test]
    fn identical_metadata_without_isrc_is_fuzzy_and_auto() {
        let scorer = ConfidenceScorer::default();
        let src = track(
            "s",
            "Test Song (Explicit)",
            "Test Artist",
            Some("Test Album"),
            Some(180),
            None,
        );
        let cand = track(
            "c",
            "Test Song",
            "Test Artist",
            Some("Test Album"),
            Some(180),
            None,
        );
        let score = scorer.score(&src, &cand);
        assert_eq!(score.method, MatchMethod::Fuzzy);
        assert!((score.score - 1.0).abs() < 1e-9);
        assert!(score.is_auto_match());
    }

    #[test]
    fn missing_album_uses_neutral_score() {
        let scorer = ConfidenceScorer::default();
        let src = track("s", "Song", "Artist", None, Some(180), None);
        let cand = track("c", "Song", "Artist", Some("Album"), Some(180), None);
        let score = scorer.score(&src, &cand);
        assert_eq!(score.components.album_score, NEUTRAL_ALBUM_SCORE);
    }

    #[test]
    fn candidates_are_sorted_descending() {
        let scorer = ConfidenceScorer::default();
        let src = track("s", "Song", "Artist", None, Some(180), None);
        let cands = vec![
            track("bad", "Other", "Nope", None, Some(300), None),
            track("good", "Song", "Artist", None, Some(180), None),
        ];
        let ranked = scorer.score_candidates(&src, &cands);
        assert_eq!(ranked[0].candidate_id, "good");
        assert!(ranked[0].score >= ranked[1].score);
        assert_eq!(scorer.top_candidates(&src, &cands, 1).len(), 1);
    }

    #[test]
    fn decision_no_match_for_empty_or_unrelated() {
        let scorer = ConfidenceScorer::default();
        let src = track("s", "Song", "Artist", None, Some(180), None);
        assert_eq!(scorer.make_decision(&src, &[]), Decision::NoMatch);
        let unrelated = vec![track("x", "zzzz qqqq", "wwww", None, Some(400), None)];
        assert_eq!(scorer.make_decision(&src, &unrelated), Decision::NoMatch);
    }

    #[test]
    fn decision_auto_for_strong_match() {
        let scorer = ConfidenceScorer::default();
        let src = track("s", "Song", "Artist", None, Some(180), None);
        let cands = vec![track("c", "Song", "Artist", None, Some(180), None)];
        match scorer.make_decision(&src, &cands) {
            Decision::Auto(s) => assert_eq!(s.candidate_id, "c"),
            other => panic!("expected auto, got {other:?}"),
        }
    }

    #[test]
    fn decision_ambiguous_band_is_capped_at_five() {
        let scorer = ConfidenceScorer::default();
        let src = track("s", "Song", "Artist", None, Some(180), None);
        // Same title and artist, duration well outside tolerance: score ~0.9 * 0.9 = ambiguous band.
        let cands: Vec<Track> = (0..8)
            .map(|i| track(&format!("c{i}"), "Song", "Artist", None, Some(300), None))
            .collect();
        match scorer.make_decision(&src, &cands) {
            Decision::Ambiguous(list) => {
                assert_eq!(list.len(), AMBIGUOUS_LIMIT);
                assert!(list.iter().all(|s| s.is_ambiguous()));
            }
            other => panic!("expected ambiguous, got {other:?}"),
        }
    }
}

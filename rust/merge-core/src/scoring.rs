//! Port of `ConfidenceScorer`.
use crate::model::*;
use crate::similarity::{duration_score, has_matching_isrc, similarity};
use crate::text::make_key;

#[derive(Debug, Clone, Copy)]
pub struct Scorer {
    pub weights: CoreMatchWeights,
    pub tolerance: i64,
}

impl Default for Scorer {
    fn default() -> Self {
        Self {
            weights: CoreMatchWeights::default(),
            tolerance: 5,
        }
    }
}

impl Scorer {
    pub fn score(&self, source: &CoreTrack, cand: &CoreTrack) -> CoreMatchScore {
        if has_matching_isrc(source, cand) {
            return CoreMatchScore {
                candidate_id: cand.id.clone(),
                score: 0.95,
                components: CoreMatchComponents {
                    title_score: 1.0,
                    artist_score: 1.0,
                    album_score: 1.0,
                    duration_score: duration_score(
                        source.duration_seconds,
                        cand.duration_seconds,
                        self.tolerance,
                    ),
                    isrc_bonus: 0.95,
                },
                method: CoreMatchMethod::Isrc,
            };
        }
        let s = make_key(&source.title, &source.artist, source.album.as_deref());
        let c = make_key(&cand.title, &cand.artist, cand.album.as_deref());
        let title = similarity(&s.title_key, &c.title_key);
        let artist = similarity(&s.artist_key, &c.artist_key);
        let album = match (&s.album_key, &c.album_key) {
            (Some(a), Some(b)) => similarity(a, b),
            _ => 0.5,
        };
        let dur = duration_score(
            source.duration_seconds,
            cand.duration_seconds,
            self.tolerance,
        );
        let w = &self.weights;
        let total = title * w.title + artist * w.artist + album * w.album + dur * w.duration;
        CoreMatchScore {
            candidate_id: cand.id.clone(),
            score: total,
            components: CoreMatchComponents {
                title_score: title,
                artist_score: artist,
                album_score: album,
                duration_score: dur,
                isrc_bonus: 0.0,
            },
            method: CoreMatchMethod::Fuzzy,
        }
    }

    pub fn score_candidates(&self, source: &CoreTrack, cands: &[CoreTrack]) -> Vec<CoreMatchScore> {
        let mut v: Vec<CoreMatchScore> = cands.iter().map(|c| self.score(source, c)).collect();
        v.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        v
    }

    pub fn make_decision(&self, source: &CoreTrack, cands: &[CoreTrack]) -> CoreMatchDecision {
        let scores = self.score_candidates(source, cands);
        let Some(top) = scores.first() else {
            return CoreMatchDecision::NoMatch;
        };
        if top.is_auto_match() {
            return CoreMatchDecision::Auto {
                candidate: top.clone(),
            };
        }
        let amb: Vec<CoreMatchScore> = scores
            .iter()
            .filter(|s| s.is_ambiguous())
            .take(5)
            .cloned()
            .collect();
        if amb.is_empty() {
            CoreMatchDecision::NoMatch
        } else {
            CoreMatchDecision::Ambiguous { candidates: amb }
        }
    }
}

#[derive(uniffi::Object)]
pub struct CoreConfidenceScorer {
    inner: Scorer,
}

#[uniffi::export]
impl CoreConfidenceScorer {
    #[uniffi::constructor]
    pub fn new(weights: CoreMatchWeights, duration_tolerance_seconds: i64) -> Self {
        Self {
            inner: Scorer {
                weights,
                tolerance: duration_tolerance_seconds,
            },
        }
    }
    pub fn score(&self, source: CoreTrack, candidate: CoreTrack) -> CoreMatchScore {
        self.inner.score(&source, &candidate)
    }
    pub fn score_candidates(
        &self,
        source: CoreTrack,
        candidates: Vec<CoreTrack>,
    ) -> Vec<CoreMatchScore> {
        self.inner.score_candidates(&source, &candidates)
    }
    pub fn top_candidates(
        &self,
        source: CoreTrack,
        candidates: Vec<CoreTrack>,
        limit: u32,
    ) -> Vec<CoreMatchScore> {
        let mut v = self.inner.score_candidates(&source, &candidates);
        v.truncate(limit as usize);
        v
    }
    pub fn make_decision(
        &self,
        source: CoreTrack,
        candidates: Vec<CoreTrack>,
    ) -> CoreMatchDecision {
        self.inner.make_decision(&source, &candidates)
    }
}

/// What the Swift stores tell the engine about one source track (manual mapping / exclusions).
#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct CoreMatchContext {
    pub manual_mapping_target_id: Option<String>,
    pub manual_mapping_confidence: Option<f64>,
    pub skipped: bool,
    pub rejected_candidate_ids: Vec<String>,
}

/// `MatchEngine.match(source:index:)` without the store I/O: manual mapping, skip, exclusions, scoring.
pub fn decide(
    scorer: &Scorer,
    source: &CoreTrack,
    candidates: &[CoreTrack],
    ctx: &CoreMatchContext,
) -> CoreMatchDecision {
    if let Some(target) = &ctx.manual_mapping_target_id {
        return CoreMatchDecision::Auto {
            candidate: CoreMatchScore {
                candidate_id: target.clone(),
                score: ctx.manual_mapping_confidence.unwrap_or(1.0),
                components: CoreMatchComponents {
                    title_score: 1.0,
                    artist_score: 1.0,
                    album_score: 1.0,
                    duration_score: 1.0,
                    isrc_bonus: 0.0,
                },
                method: CoreMatchMethod::Manual,
            },
        };
    }
    if ctx.skipped {
        return CoreMatchDecision::Skipped;
    }
    let remaining: Vec<CoreTrack> = candidates
        .iter()
        .filter(|c| !ctx.rejected_candidate_ids.contains(&c.id))
        .cloned()
        .collect();
    if remaining.is_empty() {
        return CoreMatchDecision::NoMatch;
    }
    scorer.make_decision(source, &remaining)
}

#[uniffi::export]
pub fn core_decide_match(
    source: CoreTrack,
    candidates: Vec<CoreTrack>,
    context: CoreMatchContext,
) -> CoreMatchDecision {
    decide(&Scorer::default(), &source, &candidates, &context)
}

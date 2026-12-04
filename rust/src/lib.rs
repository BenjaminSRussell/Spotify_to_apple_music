//! Rust port of the track-matching core from `Sources/MergeCore/Matching`.
//!
//! Modules mirror the Swift types one-to-one:
//! - module `similarity`: `StringSimilarity` (normalized Levenshtein + containment)
//! - module `normalize`: `TrackTextNormalizer` (title / artist / album keys)
//! - module `duration`: `DurationMatcher` (+/- tolerance, linear decay)
//! - module `isrc`: `ISRCMatcher` (exact ISRC match, format check)
//! - module `scorer`: `ConfidenceScorer`, `MatchScore`, and the auto / ambiguous decision

pub mod duration;
pub mod isrc;
pub mod normalize;
pub mod scorer;
pub mod similarity;

pub use duration::DurationMatcher;
pub use isrc::IsrcMatcher;
pub use normalize::{NormalizedTrackKey, TrackTextNormalizer};
pub use scorer::{
    ConfidenceScorer, Decision, MatchMethod, MatchScore, MatchScoreComponents, MatchWeights, Track,
};
pub use similarity::StringSimilarity;

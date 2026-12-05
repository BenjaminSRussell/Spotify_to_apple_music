import Foundation
import MergeRustCore

/// Confidence scoring for track matches (ISRC, fuzzy metadata, duration). Implemented in Rust.
public struct ConfidenceScorer: Sendable {
    private let core: CoreConfidenceScorer

    public init(
        weights: MatchWeights = .default,
        durationToleranceSeconds: Int = 5
    ) {
        self.core = CoreConfidenceScorer(weights: weights.core, durationToleranceSeconds: Int64(durationToleranceSeconds))
    }

    /// Calculate comprehensive match score for two tracks
    public func score(source: CanonicalTrack, candidate: CanonicalTrack) -> MatchScore {
        MatchScore(core: core.score(source: source.core, candidate: candidate.core))
    }

    /// Score multiple candidates and return sorted by confidence (descending)
    public func scoreCandidates(source: CanonicalTrack, candidates: [CanonicalTrack]) -> [MatchScore] {
        core.scoreCandidates(source: source.core, candidates: candidates.map(\.core)).map(MatchScore.init(core:))
    }

    /// Get top N candidates by confidence score
    public func topCandidates(source: CanonicalTrack, candidates: [CanonicalTrack], limit: Int = 5) -> [MatchScore] {
        core.topCandidates(source: source.core, candidates: candidates.map(\.core), limit: UInt32(max(0, limit)))
            .map(MatchScore.init(core:))
    }

    /// Auto-match at 0.85+, ambiguous 0.65-0.85 (top 5), otherwise no match
    public func makeDecision(source: CanonicalTrack, candidates: [CanonicalTrack]) -> MatchDecision {
        MatchDecision(core: core.makeDecision(source: source.core, candidates: candidates.map(\.core)))
    }
}

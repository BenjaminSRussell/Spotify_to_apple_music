import Foundation
import MergeRustCore

/// In-memory blocking index over the tracks available on one target service (#14). Implemented in Rust
/// (`rust/merge-core/src/index.rs`): ISRC lookups are O(1); metadata candidates come from rarest-first
/// artist-word postings and are ranked before truncation.
public struct CandidateIndex: Sendable {
    public let targetService: MusicService
    private let core: CoreCandidateIndex

    /// Postings longer than this are treated as "common" words and skipped when a rarer word matched.
    public let commonWordThreshold: Int
    /// Maximum candidates handed to the full `ConfidenceScorer` after pre-ranking.
    public let maxCandidates: Int

    public init(
        tracks allTracks: [CanonicalTrack],
        targetService: MusicService,
        commonWordThreshold: Int = 500,
        maxCandidates: Int = 50
    ) {
        self.targetService = targetService
        self.commonWordThreshold = commonWordThreshold
        self.maxCandidates = maxCandidates
        self.core = CoreCandidateIndex(
            tracks: allTracks.map(\.core),
            targetService: targetService.core,
            commonWordThreshold: UInt32(max(0, commonWordThreshold)),
            maxCandidates: UInt32(max(0, maxCandidates))
        )
    }

    /// Number of indexed tracks (available on the target service)
    public var count: Int { Int(core.count()) }

    /// Exact ISRC hit on the target service (case-insensitive)
    public func track(forISRC isrc: String) -> CanonicalTrack? {
        core.trackForIsrc(isrc: isrc).map(CanonicalTrack.init(core:))
    }

    /// Candidates for `source`: an ISRC hit alone if there is one, else ranked metadata candidates.
    public func candidates(for source: CanonicalTrack) -> [CanonicalTrack] {
        core.candidatesFor(source: source.core).map(CanonicalTrack.init(core:))
    }

    /// Ranked metadata candidates (at most `maxCandidates`)
    public func metadataCandidates(title: String, artist: String) -> [CanonicalTrack] {
        core.metadataCandidates(title: title, artist: artist).map(CanonicalTrack.init(core:))
    }
}

import Foundation
import MergeRustCore

/// ISRC-based exact matching for tracks. Implemented in Rust.
public struct ISRCMatcher: Sendable {
    public init() {}

    public func hasMatchingISRC(track1: CanonicalTrack, track2: CanonicalTrack) -> Bool {
        coreHasMatchingIsrc(track1: track1.core, track2: track2.core)
    }

    /// 0.95 for an ISRC match, 0.0 otherwise
    public func matchScore(track1: CanonicalTrack, track2: CanonicalTrack) -> Double {
        coreIsrcMatchScore(track1: track1.core, track2: track2.core)
    }

    /// Format: CC-XXX-YY-NNNNN (12 characters)
    public func isValidISRC(_ isrc: String) -> Bool { coreIsValidIsrc(isrc: isrc) }
}

import Foundation
import MergeRustCore

/// String similarity (case-insensitive normalised Levenshtein with a containment shortcut).
/// Implemented in Rust (`rust/merge-core/src/similarity.rs`).
public struct StringSimilarity: Sendable {
    public init() {}

    /// Calculate fuzzy similarity between two strings (0.0 to 1.0)
    public func fuzzyMatch(_ a: String, _ b: String) -> Double { similarity(a, b) }

    /// Calculate simple similarity between two strings (0.0 to 1.0)
    public func similarity(_ a: String, _ b: String) -> Double { coreSimilarity(a: a, b: b) }

    /// Weighted multi-field similarity for track matching
    public func trackSimilarity(
        title1: String, artist1: String, album1: String?,
        title2: String, artist2: String, album2: String?,
        weights: MatchWeights = .default
    ) -> Double {
        coreTrackSimilarity(
            title1: title1, artist1: artist1, album1: album1,
            title2: title2, artist2: artist2, album2: album2,
            weights: weights.core
        )
    }
}

/// Weights for multi-field matching
public struct MatchWeights: Sendable {
    public let title: Double
    public let artist: Double
    public let album: Double
    public let duration: Double

    public init(title: Double, artist: Double, album: Double, duration: Double) {
        self.title = title
        self.artist = artist
        self.album = album
        self.duration = duration
    }

    /// Default weights for track matching
    public static let `default` = MatchWeights(
        title: 0.40,    // 40% weight on title
        artist: 0.35,   // 35% weight on artist
        album: 0.15,    // 15% weight on album
        duration: 0.10  // 10% weight on duration
    )
}

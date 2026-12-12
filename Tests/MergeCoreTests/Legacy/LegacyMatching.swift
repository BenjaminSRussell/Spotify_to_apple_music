// Verbatim copy of the pre-Rust Swift implementation (renamed Legacy*), kept ONLY so parity tests can
// compare it with the Rust core. Do not use from production code.
import Foundation
#if canImport(CryptoKit)
import CryptoKit
#else
import Crypto
#endif
@testable import MergeCore


/// Advanced text normalization utilities for track matching
public struct LegacyTrackTextNormalizer: Sendable {
    public init() {}

    // MARK: - Core Normalization

    /// Normalize text with comprehensive cleaning
    /// - Lowercases
    /// - Removes diacritics (é -> e)
    /// - Removes special characters
    /// - Normalizes whitespace
    /// Cut `text` at the first whole-word marker that is not the first word
    /// (so artists like "X Ambassadors" or "With Confidence" survive).
    private func cutAtMarker(_ text: String, markers: [String]) -> String {
        let words = text.split(separator: " ")
        guard let idx = words.indices.dropFirst().first(where: { markers.contains(String(words[$0])) }) else {
            return text
        }
        return words[..<idx].joined(separator: " ")
    }

    private func normalize(_ text: String) -> String {
        var normalized = text.lowercased()

        // Remove diacritics (é -> e, ñ -> n)
        normalized = normalized.folding(options: .diacriticInsensitive, locale: .current)

        // Remove common punctuation and special characters
        normalized = normalized.replacingOccurrences(of: "[^a-z0-9\\s]", with: "", options: .regularExpression)

        // Collapse multiple spaces into one
        normalized = normalized.replacingOccurrences(of: "\\s+", with: " ", options: .regularExpression)

        // Trim leading/trailing whitespace
        normalized = normalized.trimmingCharacters(in: .whitespaces)

        return normalized
    }

    // MARK: - Track Title Normalization

    /// Normalize a track title for matching
    /// Removes version markers, featured artists, parentheticals
    public func normalizeTitle(_ text: String) -> String {
        var normalized = normalize(text)

        // Remove common version markers
        let versionPatterns = [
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
            "remaster",
            "remastered",
            "instrumental"
        ]

        for pattern in versionPatterns {
            normalized = normalized.replacingOccurrences(of: pattern, with: "")
        }

        // Remove featured artists from title (they should be in artist field)
        normalized = cutAtMarker(normalized, markers: ["feat", "ft", "featuring", "with"])

        // Remove parentheticals and brackets
        normalized = normalized.replacingOccurrences(of: "\\([^)]*\\)", with: "", options: .regularExpression)
        normalized = normalized.replacingOccurrences(of: "\\[[^\\]]*\\]", with: "", options: .regularExpression)

        // Clean up resulting spaces
        normalized = normalized.replacingOccurrences(of: "\\s+", with: " ", options: .regularExpression)
        normalized = normalized.trimmingCharacters(in: .whitespaces)

        return normalized
    }

    // MARK: - Artist Name Normalization

    /// Normalize an artist name for matching
    /// Handles "feat.", "ft.", "&", "and" variations
    /// Extracts primary artist by default
    public func normalizeArtist(_ text: String, extractPrimary: Bool = true) -> String {
        var normalized = normalize(text)

        if extractPrimary {
            // Patterns that indicate featured artists
            // Whole words only: "x " must not cut "Felix Jaehn", "ft " must not cut "Taft".
            // "&" / "and" are kept: they usually name a duo ("Simon & Garfunkel").
            normalized = cutAtMarker(normalized, markers: ["feat", "ft", "featuring", "with", "vs", "x"])
        }

        // Normalize separators
        normalized = normalized.replacingOccurrences(of: " and ", with: " ")
        normalized = normalized.replacingOccurrences(of: " & ", with: " ")
        normalized = normalized.replacingOccurrences(of: ",", with: "")

        // Clean up any resulting extra spaces
        normalized = normalized.replacingOccurrences(of: "\\s+", with: " ", options: .regularExpression)
        normalized = normalized.trimmingCharacters(in: .whitespaces)

        return normalized
    }

    // MARK: - Album Name Normalization

    /// Normalize an album name for matching
    /// Removes edition markers (Deluxe, Remaster, etc.)
    public func normalizeAlbum(_ text: String) -> String {
        var normalized = normalize(text)

        // Remove common edition markers
        let editionPatterns = [
            "deluxe edition",
            "deluxe",
            "expanded edition",
            "remastered",
            "remaster",
            "anniversary edition",
            "special edition",
            "limited edition",
            "bonus track edition",
            "explicit version",
            "clean version"
        ]

        for pattern in editionPatterns {
            normalized = normalized.replacingOccurrences(of: pattern, with: "")
        }

        // Remove parentheticals and brackets (often contain edition info)
        normalized = normalized.replacingOccurrences(of: "\\([^)]*\\)", with: "", options: .regularExpression)
        normalized = normalized.replacingOccurrences(of: "\\[[^\\]]*\\]", with: "", options: .regularExpression)

        // Remove standalone years (e.g., "2015")
        normalized = normalized.replacingOccurrences(of: "\\b\\d{4}\\b", with: "", options: .regularExpression)

        // Clean up resulting spaces
        normalized = normalized.replacingOccurrences(of: "\\s+", with: " ", options: .regularExpression)
        normalized = normalized.trimmingCharacters(in: .whitespaces)

        return normalized
    }

    // MARK: - Composite Key Generation

    /// Create a normalized key from track metadata
    public func makeKey(title: String, artist: String, album: String?) -> NormalizedTrackKey {
        return NormalizedTrackKey(
            titleKey: normalizeTitle(title),
            artistKey: normalizeArtist(artist),
            albumKey: album.map { normalizeAlbum($0) }
        )
    }
}

// import Fuse  // Uncomment when implementing Fuse-swift

/// Wrapper for fuzzy string similarity algorithms
/// Uses Fuse-swift for fuzzy matching when available
public struct LegacyStringSimilarity: Sendable {
    public init() {}

    // MARK: - Fuzzy Matching

    /// Calculate fuzzy similarity between two strings (0.0 to 1.0)
    /// Uses Fuse-swift algorithm when available, fallback to Levenshtein
    public func fuzzyMatch(_ a: String, _ b: String) -> Double {
        // TODO: Implement using Fuse-swift
        //
        // let fuse = Fuse(threshold: 0.4)
        // let results = fuse.search(b, in: [a])
        //
        // if let result = results.first {
        //     return 1.0 - result.score  // Fuse returns distance, we want similarity
        // }
        //
        // return 0.0

        // Fallback to simple similarity for now
        return similarity(a, b)
    }

    /// Calculate simple similarity between two strings (0.0 to 1.0)
    /// Uses normalized Levenshtein distance
    public func similarity(_ a: String, _ b: String) -> Double {
        // Case-insensitive: "HELLO" and "hello" are the same title.
        let a = a.lowercased()
        let b = b.lowercased()
        if a == b {
            return 1.0
        }

        if a.isEmpty || b.isEmpty {
            return 0.0
        }

        // Check for containment
        if a.contains(b) || b.contains(a) {
            let shorter = min(a.count, b.count)
            let longer = max(a.count, b.count)
            return Double(shorter) / Double(longer)
        }

        // Levenshtein distance
        let distance = levenshteinDistance(a, b)
        let maxLength = max(a.count, b.count)

        return 1.0 - (Double(distance) / Double(maxLength))
    }

    // MARK: - Distance Calculations

    /// Calculate Levenshtein distance between two strings
    private func levenshteinDistance(_ str1: String, _ str2: String) -> Int {
        let str1Array = Array(str1)
        let str2Array = Array(str2)

        let m = str1Array.count
        let n = str2Array.count

        // Create distance matrix
        var matrix = Array(repeating: Array(repeating: 0, count: n + 1), count: m + 1)

        // Initialize first column and row
        for i in 0...m {
            matrix[i][0] = i
        }

        for j in 0...n {
            matrix[0][j] = j
        }

        // Fill in the matrix
        for i in 1...m {
            for j in 1...n {
                let cost = str1Array[i - 1] == str2Array[j - 1] ? 0 : 1
                matrix[i][j] = min(
                    matrix[i - 1][j] + 1,      // deletion
                    matrix[i][j - 1] + 1,      // insertion
                    matrix[i - 1][j - 1] + cost // substitution
                )
            }
        }

        return matrix[m][n]
    }

    // MARK: - Multi-field Matching

    /// Calculate weighted multi-field similarity for track matching
    /// Combines title, artist, and optional album scores
    public func trackSimilarity(
        title1: String, artist1: String, album1: String?,
        title2: String, artist2: String, album2: String?,
        weights: MatchWeights = .default
    ) -> Double {
        let titleScore = similarity(title1, title2)
        let artistScore = similarity(artist1, artist2)

        var totalScore = titleScore * weights.title + artistScore * weights.artist

        if let album1 = album1, let album2 = album2 {
            let albumScore = similarity(album1, album2)
            totalScore += albumScore * weights.album
        }

        return totalScore
    }
}



/// Duration-based matching and filtering
/// Compares track durations with tolerance for small differences
public struct LegacyDurationMatcher: Sendable {
    /// Default tolerance in seconds (±5 seconds)
    public static let defaultToleranceSeconds: Int = 5

    private let toleranceSeconds: Int

    public init(toleranceSeconds: Int = LegacyDurationMatcher.defaultToleranceSeconds) {
        self.toleranceSeconds = toleranceSeconds
    }

    // MARK: - Duration Matching

    /// Check if two durations match within tolerance
    public func matchesWithinTolerance(duration1: Int?, duration2: Int?) -> Bool {
        guard let d1 = duration1, let d2 = duration2 else {
            // If either duration is missing, can't filter by duration
            return true
        }

        let difference = abs(d1 - d2)
        return difference <= toleranceSeconds
    }

    /// Calculate duration match score (0.0 to 1.0)
    /// Perfect match: 1.0
    /// Within tolerance: linear decay
    /// Outside tolerance: 0.0
    public func durationScore(duration1: Int?, duration2: Int?) -> Double {
        guard let d1 = duration1, let d2 = duration2 else {
            // Missing duration: neutral score
            return 0.5
        }

        let difference = abs(d1 - d2)

        if difference == 0 {
            return 1.0
        }

        if difference <= toleranceSeconds {
            // Linear decay within tolerance
            return 1.0 - (Double(difference) / Double(toleranceSeconds))
        }

        // Outside tolerance
        return 0.0
    }

    /// Get duration difference in seconds
    public func durationDifference(duration1: Int?, duration2: Int?) -> Int? {
        guard let d1 = duration1, let d2 = duration2 else {
            return nil
        }

        return abs(d1 - d2)
    }

    /// Check if duration difference is acceptable for matching
    /// Stricter than matchesWithinTolerance for high-confidence matches
    public func isAcceptableDifference(duration1: Int?, duration2: Int?, strictMode: Bool = false) -> Bool {
        guard let d1 = duration1, let d2 = duration2 else {
            return true
        }

        let tolerance = strictMode ? (toleranceSeconds / 2) : toleranceSeconds
        let difference = abs(d1 - d2)

        return difference <= tolerance
    }
}


/// ISRC-based exact matching for tracks
/// ISRC (International Standard Recording Code) is a unique identifier for recordings
public struct LegacyISRCMatcher: Sendable {
    public init() {}

    /// Check if two tracks have matching ISRCs
    /// Returns true if both have ISRCs and they match
    public func hasMatchingISRC(track1: CanonicalTrack, track2: CanonicalTrack) -> Bool {
        guard let isrc1 = track1.isrc, !isrc1.isEmpty else {
            return false
        }

        guard let isrc2 = track2.isrc, !isrc2.isEmpty else {
            return false
        }

        // ISRCs should match exactly (case-insensitive)
        return isrc1.lowercased() == isrc2.lowercased()
    }

    /// Get ISRC match score
    /// Returns 0.95 for ISRC match, 0.0 otherwise
    /// ISRC is not 1.0 because metadata might still differ (e.g., different versions)
    public func matchScore(track1: CanonicalTrack, track2: CanonicalTrack) -> Double {
        return hasMatchingISRC(track1: track1, track2: track2) ? 0.95 : 0.0
    }

    /// Check if an ISRC is valid format
    /// Format: CC-XXX-YY-NNNNN (12 characters)
    public func isValidISRC(_ isrc: String) -> Bool {
        let cleaned = isrc.replacingOccurrences(of: "-", with: "")
        return cleaned.count == 12 && cleaned.allSatisfy { $0.isUppercase || $0.isNumber }
    }
}


/// Confidence scoring system for track matches
/// Combines multiple signals into a single confidence score
public struct LegacyConfidenceScorer: Sendable {
    private let weights: MatchWeights
    private let isrcMatcher: LegacyISRCMatcher
    private let durationMatcher: LegacyDurationMatcher
    private let similarity: LegacyStringSimilarity
    private let normalizer: LegacyTrackTextNormalizer

    public init(
        weights: MatchWeights = .default,
        durationToleranceSeconds: Int = 5
    ) {
        self.weights = weights
        self.isrcMatcher = LegacyISRCMatcher()
        self.durationMatcher = LegacyDurationMatcher(toleranceSeconds: durationToleranceSeconds)
        self.similarity = LegacyStringSimilarity()
        self.normalizer = LegacyTrackTextNormalizer()
    }

    // MARK: - Scoring

    /// Calculate comprehensive match score for two tracks
    public func score(source: CanonicalTrack, candidate: CanonicalTrack) -> MatchScore {
        // Check for ISRC match first (highest confidence)
        let isrcBonus = isrcMatcher.matchScore(track1: source, track2: candidate)

        if isrcBonus > 0 {
            // ISRC match found - high confidence
            let components = MatchScoreComponents(
                titleScore: 1.0,
                artistScore: 1.0,
                albumScore: 1.0,
                durationScore: durationMatcher.durationScore(
                    duration1: source.durationSeconds,
                    duration2: candidate.durationSeconds
                ),
                isrcBonus: isrcBonus
            )

            return MatchScore(
                candidateID: candidate.id.value,
                score: 0.95,  // ISRC match is very high confidence
                components: components,
                method: .isrc
            )
        }

        // No ISRC match - use fuzzy matching
        return scoreFuzzyMatch(source: source, candidate: candidate)
    }

    /// Calculate fuzzy match score using metadata
    private func scoreFuzzyMatch(source: CanonicalTrack, candidate: CanonicalTrack) -> MatchScore {
        // Normalize all fields
        let sourceNorm = normalizer.makeKey(
            title: source.title,
            artist: source.artist,
            album: source.album
        )

        let candidateNorm = normalizer.makeKey(
            title: candidate.title,
            artist: candidate.artist,
            album: candidate.album
        )

        // Calculate individual component scores
        let titleScore = similarity.similarity(sourceNorm.titleKey, candidateNorm.titleKey)
        let artistScore = similarity.similarity(sourceNorm.artistKey, candidateNorm.artistKey)

        let albumScore: Double
        if let sourceAlbum = sourceNorm.albumKey, let candidateAlbum = candidateNorm.albumKey {
            albumScore = similarity.similarity(sourceAlbum, candidateAlbum)
        } else {
            albumScore = 0.5  // Neutral if album missing
        }

        let durationScore = durationMatcher.durationScore(
            duration1: source.durationSeconds,
            duration2: candidate.durationSeconds
        )

        // Calculate weighted total
        let totalScore = (
            titleScore * weights.title +
            artistScore * weights.artist +
            albumScore * weights.album +
            durationScore * weights.duration
        )

        let components = MatchScoreComponents(
            titleScore: titleScore,
            artistScore: artistScore,
            albumScore: albumScore,
            durationScore: durationScore,
            isrcBonus: 0.0
        )

        return MatchScore(
            candidateID: candidate.id.value,
            score: totalScore,
            components: components,
            method: .fuzzy
        )
    }

    // MARK: - Batch Scoring

    /// Score multiple candidates and return sorted by confidence
    public func scoreCandidates(
        source: CanonicalTrack,
        candidates: [CanonicalTrack]
    ) -> [MatchScore] {
        let scores = candidates.map { candidate in
            score(source: source, candidate: candidate)
        }

        // Sort by score descending
        return scores.sorted { $0.score > $1.score }
    }

    /// Get top N candidates by confidence score
    public func topCandidates(
        source: CanonicalTrack,
        candidates: [CanonicalTrack],
        limit: Int = 5
    ) -> [MatchScore] {
        let sorted = scoreCandidates(source: source, candidates: candidates)
        return Array(sorted.prefix(limit))
    }

    // MARK: - Decision Making

    /// Make match decision based on scores
    public func makeDecision(
        source: CanonicalTrack,
        candidates: [CanonicalTrack]
    ) -> MatchDecision {
        if candidates.isEmpty {
            return .noMatch
        }

        let scores = scoreCandidates(source: source, candidates: candidates)

        guard let topScore = scores.first else {
            return .noMatch
        }

        // Auto-match threshold: 0.85+
        if topScore.isAutoMatch {
            return .auto(candidate: topScore)
        }

        // Ambiguous range: 0.65-0.85, return top candidates
        let ambiguousCandidates = scores.filter { $0.isAmbiguous }
        if !ambiguousCandidates.isEmpty {
            return .ambiguous(candidates: Array(ambiguousCandidates.prefix(5)))
        }

        // Below threshold
        return .noMatch
    }
}


/// In-memory blocking index over the tracks available on one target service (#14).
///
/// Built once per batch from a single `fetchAll()`, then used for every source track.
/// - ISRC lookups are O(1) (keys uppercased).
/// - Metadata candidates come from normalized artist-word postings. The **rarest** words are
///   used first, and very common words ("the", "lil", "dj", "artist") are only used when nothing
///   rarer matched. The result does not depend on table order.
/// - Candidates are **ranked** with a cheap title/artist pre-score before truncation, so the true
///   match is never cut off just because it was inserted late.
public struct LegacyCandidateIndex: Sendable {
    public let targetService: MusicService
    private let tracks: [CanonicalTrack]
    private let normalizedTitles: [String]
    private let normalizedArtists: [String]
    private let byISRC: [String: Int]
    private let postings: [String: [Int]]
    private let normalizer = LegacyTrackTextNormalizer()
    private let similarity = LegacyStringSimilarity()

    /// Postings longer than this are treated as "common" words and skipped when a rarer word matched.
    public let commonWordThreshold: Int
    /// Maximum candidates handed to the full `LegacyConfidenceScorer` after pre-ranking.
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

        let normalizer = LegacyTrackTextNormalizer()
        let available = allTracks.filter { $0.availability.contains(targetService) }
        var titles: [String] = []
        var artists: [String] = []
        var isrc: [String: Int] = [:]
        var postings: [String: [Int]] = [:]
        titles.reserveCapacity(available.count)
        artists.reserveCapacity(available.count)

        for (i, track) in available.enumerated() {
            titles.append(normalizer.normalizeTitle(track.title))
            let artist = normalizer.normalizeArtist(track.artist)
            artists.append(artist)
            if let code = track.isrc, !code.isEmpty, isrc[code.uppercased()] == nil {
                isrc[code.uppercased()] = i
            }
            for word in Set(artist.split(separator: " ").map(String.init)) {
                postings[word, default: []].append(i)
            }
        }

        self.tracks = available
        self.normalizedTitles = titles
        self.normalizedArtists = artists
        self.byISRC = isrc
        self.postings = postings
    }

    /// Number of indexed tracks (available on the target service)
    public var count: Int { tracks.count }

    /// Exact ISRC hit on the target service (case-insensitive)
    public func track(forISRC isrc: String) -> CanonicalTrack? {
        guard !isrc.isEmpty, let i = byISRC[isrc.uppercased()] else { return nil }
        return tracks[i]
    }

    /// Candidates for `source`: an ISRC hit alone if there is one, else ranked metadata candidates.
    public func candidates(for source: CanonicalTrack) -> [CanonicalTrack] {
        if let code = source.isrc, let hit = track(forISRC: code) {
            return [hit]
        }
        return metadataCandidates(title: source.title, artist: source.artist)
    }

    /// Ranked metadata candidates (at most `maxCandidates`)
    public func metadataCandidates(title: String, artist: String) -> [CanonicalTrack] {
        let sourceArtist = normalizer.normalizeArtist(artist)
        let words = Set(sourceArtist.split(separator: " ").map(String.init))
        let lists = words.compactMap { postings[$0] }.sorted { $0.count < $1.count }
        guard !lists.isEmpty else { return [] }

        var picked = Set<Int>()
        for list in lists {
            if list.count > commonWordThreshold && !picked.isEmpty { break }
            picked.formUnion(list)
        }

        let sourceTitle = normalizer.normalizeTitle(title)
        let ranked = picked.map { i -> (Int, Double) in
            let titleScore = similarity.similarity(sourceTitle, normalizedTitles[i])
            let artistScore = similarity.similarity(sourceArtist, normalizedArtists[i])
            return (i, titleScore * 0.6 + artistScore * 0.4)
        }
        // Deterministic: score desc, then index (insertion order) as the tie-break.
        .sorted { $0.1 != $1.1 ? $0.1 > $1.1 : $0.0 < $1.0 }

        return ranked.prefix(maxCandidates).map { tracks[$0.0] }
    }
}


/// Utilities for normalizing and converting service-specific models to canonical models
public struct LegacyNormalizer {

    // MARK: - Canonical ID Generation

    /// Round millisecond durations to nearest second so 215999 vs 216000 do not split (#13).
    public static func roundedDurationSeconds(durationMs: Int?) -> Int? {
        guard let ms = durationMs else { return nil }
        return (ms + 500) / 1000
    }

    /// Generate a stable canonical track ID from normalized metadata.
    /// Prefer ISRC when present (`isrc:<CODE>`); otherwise hash metadata with rounded duration.
    public static func generateCanonicalTrackID(
        title: String,
        artist: String,
        album: String?,
        durationSeconds: Int?,
        isrc: String? = nil
    ) -> CanonicalTrackID {
        if let isrc = isrc?.trimmingCharacters(in: .whitespacesAndNewlines), !isrc.isEmpty {
            let normalizedISRC = isrc.uppercased()
            return CanonicalTrackID(value: "isrc:\(normalizedISRC)")
        }

        let normalizedTitle = title.lowercased().trimmingCharacters(in: .whitespacesAndNewlines)
        let normalizedArtist = artist.lowercased().trimmingCharacters(in: .whitespacesAndNewlines)
        let normalizedAlbum = album?.lowercased().trimmingCharacters(in: .whitespacesAndNewlines) ?? ""

        let hashInput = "\(normalizedArtist)|\(normalizedTitle)|\(normalizedAlbum)|\(durationSeconds ?? 0)"
        let hash = SHA256.hash(data: Data(hashInput.utf8))
        let hashString = hash.compactMap { String(format: "%02x", $0) }.joined()
        return CanonicalTrackID(value: String(hashString.prefix(32)))
    }

    /// Generate a stable canonical playlist ID
    public static func generateCanonicalPlaylistID(
        name: String,
        owner: String?
    ) -> CanonicalPlaylistID {
        let normalizedName = name.lowercased().trimmingCharacters(in: .whitespacesAndNewlines)
        let normalizedOwner = owner?.lowercased().trimmingCharacters(in: .whitespacesAndNewlines) ?? ""

        let hashInput = "\(normalizedOwner)|\(normalizedName)"
        let hash = SHA256.hash(data: Data(hashInput.utf8))
        let hashString = hash.compactMap { String(format: "%02x", $0) }.joined()

        return CanonicalPlaylistID(value: String(hashString.prefix(32)))
    }

    // MARK: - Spotify → Canonical

    /// Convert Spotify track reference to canonical track
    public static func toCanonical(spotifyTrack: SpotifyTrackRef) -> CanonicalTrack {
        let duration = roundedDurationSeconds(durationMs: spotifyTrack.durationMs)
        let id = generateCanonicalTrackID(
            title: spotifyTrack.name,
            artist: spotifyTrack.artistNames.first ?? "Unknown Artist",
            album: spotifyTrack.albumName,
            durationSeconds: duration,
            isrc: spotifyTrack.isrc
        )

        return CanonicalTrack(
            id: id,
            title: spotifyTrack.name,
            artist: spotifyTrack.artistNames.first ?? "Unknown Artist",
            album: spotifyTrack.albumName,
            durationSeconds: duration,
            isExplicit: spotifyTrack.isExplicit,
            isrc: spotifyTrack.isrc,
            spotifyID: spotifyTrack.id,
            appleID: nil,
            availability: [.spotify]
        )
    }

    /// Convert Spotify playlist reference to canonical playlist
    public static func toCanonical(spotifyPlaylist: SpotifyPlaylistRef) -> CanonicalPlaylist {
        let id = generateCanonicalPlaylistID(
            name: spotifyPlaylist.name,
            owner: spotifyPlaylist.owner
        )

        // Convert track refs to canonical tracks and extract IDs
        let canonicalTracks = spotifyPlaylist.trackRefs.map { toCanonical(spotifyTrack: $0) }

        return CanonicalPlaylist(
            id: id,
            name: spotifyPlaylist.name,
            owner: spotifyPlaylist.owner,
            description: spotifyPlaylist.description,
            trackIDs: canonicalTracks.map { $0.id },
            sourceSpotifyID: spotifyPlaylist.id,
            sourceAppleID: nil
        )
    }

    // MARK: - Apple Music → Canonical

    /// Convert Apple Music track reference to canonical track
    public static func toCanonical(appleTrack: AppleTrackRef) -> CanonicalTrack {
        let duration = roundedDurationSeconds(durationMs: appleTrack.durationMs)
        let id = generateCanonicalTrackID(
            title: appleTrack.name,
            artist: appleTrack.artistName,
            album: appleTrack.albumName,
            durationSeconds: duration,
            isrc: appleTrack.isrc
        )

        return CanonicalTrack(
            id: id,
            title: appleTrack.name,
            artist: appleTrack.artistName,
            album: appleTrack.albumName,
            durationSeconds: duration,
            isExplicit: appleTrack.isExplicit,
            isrc: appleTrack.isrc,
            spotifyID: nil,
            appleID: appleTrack.id,
            availability: [.appleMusic]
        )
    }

    /// Convert Apple Music playlist reference to canonical playlist
    public static func toCanonical(applePlaylist: ApplePlaylistRef) -> CanonicalPlaylist {
        // Prefer stable Apple library playlist ID so same-name playlists do not collide (#13).
        let id: CanonicalPlaylistID
        if !applePlaylist.id.isEmpty {
            id = CanonicalPlaylistID(value: "apple:\(applePlaylist.id)")
        } else {
            id = generateCanonicalPlaylistID(
                name: applePlaylist.name,
                owner: nil
            )
        }

        // Convert track refs to canonical tracks and extract IDs
        let canonicalTracks = applePlaylist.trackRefs.map { toCanonical(appleTrack: $0) }

        return CanonicalPlaylist(
            id: id,
            name: applePlaylist.name,
            owner: nil,
            description: applePlaylist.description,
            trackIDs: canonicalTracks.map { $0.id },
            sourceSpotifyID: nil,
            sourceAppleID: applePlaylist.id
        )
    }

    // MARK: - Batch Conversions

    /// Convert array of Spotify tracks and return both canonical tracks and playlist tracks separately
    public static func toCanonical(spotifyTracks: [SpotifyTrackRef]) -> [CanonicalTrack] {
        return spotifyTracks.map { toCanonical(spotifyTrack: $0) }
    }

    /// Convert array of Apple tracks
    public static func toCanonical(appleTracks: [AppleTrackRef]) -> [CanonicalTrack] {
        return appleTracks.map { toCanonical(appleTrack: $0) }
    }

    /// Extract all unique tracks from a Spotify playlist (including tracks from trackRefs)
    public static func extractTracksFromPlaylist(spotifyPlaylist: SpotifyPlaylistRef) -> [CanonicalTrack] {
        return spotifyPlaylist.trackRefs.map { toCanonical(spotifyTrack: $0) }
    }

    /// Extract all unique tracks from an Apple Music playlist
    public static func extractTracksFromPlaylist(applePlaylist: ApplePlaylistRef) -> [CanonicalTrack] {
        return applePlaylist.trackRefs.map { toCanonical(appleTrack: $0) }
    }
}

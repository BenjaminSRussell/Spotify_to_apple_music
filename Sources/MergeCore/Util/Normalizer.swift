import Foundation
import MergeRustCore

/// Canonical ID generation and service-model -> canonical-model conversion. Implemented in Rust
/// (`rust/merge-core/src/canonical.rs`); IDs are byte-identical to the previous Swift implementation.
public struct Normalizer {

    // MARK: - Canonical ID Generation

    /// Round millisecond durations to nearest second so 215999 vs 216000 do not split (#13).
    public static func roundedDurationSeconds(durationMs: Int?) -> Int? {
        coreRoundedDurationSeconds(durationMs: durationMs.map { Int64($0) }).map { Int($0) }
    }

    /// Stable canonical track ID: `isrc:<CODE>` when an ISRC is present, else a hash of normalized metadata.
    public static func generateCanonicalTrackID(
        title: String,
        artist: String,
        album: String?,
        durationSeconds: Int?,
        isrc: String? = nil
    ) -> CanonicalTrackID {
        CanonicalTrackID(value: coreCanonicalTrackId(
            title: title, artist: artist, album: album,
            durationSeconds: durationSeconds.map { Int64($0) }, isrc: isrc
        ))
    }

    /// Generate a stable canonical playlist ID
    public static func generateCanonicalPlaylistID(name: String, owner: String?) -> CanonicalPlaylistID {
        CanonicalPlaylistID(value: coreCanonicalPlaylistId(name: name, owner: owner))
    }

    // MARK: - Spotify → Canonical

    public static func toCanonical(spotifyTrack: SpotifyTrackRef) -> CanonicalTrack {
        CanonicalTrack(core: coreSpotifyTrackToCanonical(track: spotifyTrack.core))
    }

    public static func toCanonical(spotifyPlaylist: SpotifyPlaylistRef) -> CanonicalPlaylist {
        CanonicalPlaylist(core: coreSpotifyPlaylistToCanonical(playlist: spotifyPlaylist.core))
    }

    // MARK: - Apple Music → Canonical

    public static func toCanonical(appleTrack: AppleTrackRef) -> CanonicalTrack {
        CanonicalTrack(core: coreAppleTrackToCanonical(track: appleTrack.core))
    }

    public static func toCanonical(applePlaylist: ApplePlaylistRef) -> CanonicalPlaylist {
        CanonicalPlaylist(core: coreApplePlaylistToCanonical(playlist: applePlaylist.core))
    }

    // MARK: - Batch Conversions

    public static func toCanonical(spotifyTracks: [SpotifyTrackRef]) -> [CanonicalTrack] {
        spotifyTracks.map { toCanonical(spotifyTrack: $0) }
    }

    public static func toCanonical(appleTracks: [AppleTrackRef]) -> [CanonicalTrack] {
        appleTracks.map { toCanonical(appleTrack: $0) }
    }

    public static func extractTracksFromPlaylist(spotifyPlaylist: SpotifyPlaylistRef) -> [CanonicalTrack] {
        spotifyPlaylist.trackRefs.map { toCanonical(spotifyTrack: $0) }
    }

    public static func extractTracksFromPlaylist(applePlaylist: ApplePlaylistRef) -> [CanonicalTrack] {
        applePlaylist.trackRefs.map { toCanonical(appleTrack: $0) }
    }
}

import Foundation
import MergeRustCore

/// Text normalization for track matching. Implemented in Rust (`rust/merge-core/src/text.rs`);
/// the original Swift version is kept in `Tests/MergeCoreTests/Legacy` for parity tests.
public struct TrackTextNormalizer: Sendable {
    public init() {}

    /// Normalize a track title: removes version markers, featured artists and parentheticals
    public func normalizeTitle(_ text: String) -> String { coreNormalizeTitle(text: text) }

    /// Normalize an artist name; extracts the primary artist by default
    public func normalizeArtist(_ text: String, extractPrimary: Bool = true) -> String {
        coreNormalizeArtist(text: text, extractPrimary: extractPrimary)
    }

    /// Normalize an album name: removes edition markers and standalone years
    public func normalizeAlbum(_ text: String) -> String { coreNormalizeAlbum(text: text) }

    /// Create a normalized key from track metadata
    public func makeKey(title: String, artist: String, album: String?) -> NormalizedTrackKey {
        let key = coreMakeKey(title: title, artist: artist, album: album)
        return NormalizedTrackKey(titleKey: key.titleKey, artistKey: key.artistKey, albumKey: key.albumKey)
    }
}

import Foundation
import MergeRustCore
#if canImport(MusicKit)
import MusicKit
#endif

public protocol AppleLibraryService: Sendable {
    func fetchLibrarySongs() async throws -> [AppleTrackRef]
    func fetchPlaylists() async throws -> [ApplePlaylistRef]
}

/// Apple Music library reader (#6).
///
/// Uses the Apple Music REST API (`/v1/me/library/...`, paginated by `next`) when a developer
/// token and a Music User Token are available. Otherwise, on macOS 14+, it falls back to
/// MusicKit's `MusicLibraryRequest` after `MusicAuthorization` is granted.
public final class AppleLibraryServiceImpl: AppleLibraryService {
    private let transport: HTTPTransport
    private let developerToken: TokenProvider?
    private let userToken: TokenProvider?
    private let baseURL: URL
    private let retryPolicy: RetryPolicy

    public init(
        transport: HTTPTransport = URLSessionTransport(),
        developerToken: TokenProvider? = nil,
        userToken: TokenProvider? = nil,
        baseURL: URL = URL(string: "https://api.music.apple.com")!,
        retryPolicy: RetryPolicy = RetryPolicy(maxAttempts: 5, baseDelay: 1.0),
        credentials: CredentialStore = CredentialStores.platformDefault(),
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) {
        self.transport = transport
        self.baseURL = baseURL
        self.retryPolicy = retryPolicy
        if let developerToken {
            self.developerToken = developerToken
        } else if let token = environment["APPLE_MUSIC_DEVELOPER_TOKEN"], !token.isEmpty {
            self.developerToken = { token }
        } else {
            self.developerToken = nil
        }
        if let userToken {
            self.userToken = userToken
        } else if let stored = (try? credentials.load(for: .appleMusic))?.accessToken {
            self.userToken = { stored }
        } else {
            self.userToken = nil
        }
    }

    private var usesREST: Bool { developerToken != nil && userToken != nil }

    public func fetchLibrarySongs() async throws -> [AppleTrackRef] {
        if usesREST {
            return try await call { try $0.fetchLibrarySongs().map(AppleTrackRef.init(core:)) }
        }
        #if canImport(MusicKit)
        if #available(macOS 14.0, iOS 16.0, *) {
            return try await MusicKitLibrary.songs()
        }
        #endif
        throw MergeError.authRequired(service: .appleMusic)
    }

    public func fetchPlaylists() async throws -> [ApplePlaylistRef] {
        if usesREST {
            return try await call { try $0.fetchPlaylists().map(ApplePlaylistRef.init(core:)) }
        }
        #if canImport(MusicKit)
        if #available(macOS 14.0, iOS 16.0, *) {
            return try await MusicKitLibrary.playlists()
        }
        #endif
        throw MergeError.authRequired(service: .appleMusic)
    }

    /// Paging (relative `next` links), JSON decoding and retry run in Rust (`rust/merge-core/src/apple.rs`).
    /// A fresh Rust client (and error slot) per call keeps concurrent calls independent.
    private func call<T: Sendable>(_ body: @escaping @Sendable (CoreAppleClient) throws -> T) async throws -> T {
        guard let developerToken, let userToken else { throw MergeError.authRequired(service: .appleMusic) }
        let slot = ErrorSlot()
        let client = CoreAppleClient(
            transport: TransportAdapter(transport, slot: slot),
            developerToken: TokenAdapter(developerToken, slot: slot),
            userToken: TokenAdapter(userToken, slot: slot),
            baseUrl: baseURL.absoluteString,
            storefront: "us",
            maxAttempts: UInt32(retryPolicy.maxAttempts),
            baseDelaySecs: retryPolicy.baseDelay,
            maxDelaySecs: retryPolicy.maxDelay,
            jitterFactor: retryPolicy.jitterFactor
        )
        do {
            return try await runRust { try body(client) }
        } catch {
            throw mapCoreError(error, slot: slot, service: .appleMusic)
        }
    }
}

#if canImport(MusicKit)
/// Native MusicKit library access (macOS 14+), used when no REST tokens are configured.
@available(macOS 14.0, iOS 16.0, *)
enum MusicKitLibrary {
    static func songs() async throws -> [AppleTrackRef] {
        guard MusicAuthorization.currentStatus == .authorized else { throw MergeError.authRequired(service: .appleMusic) }
        var request = MusicLibraryRequest<Song>()
        request.limit = 100
        var batch: MusicItemCollection<Song>? = try await request.response().items
        var result: [AppleTrackRef] = []
        while let current = batch {
            result += current.map(ref(for:))
            batch = current.hasNextBatch ? try await current.nextBatch() : nil
        }
        return result
    }

    static func playlists() async throws -> [ApplePlaylistRef] {
        guard MusicAuthorization.currentStatus == .authorized else { throw MergeError.authRequired(service: .appleMusic) }
        let request = MusicLibraryRequest<Playlist>()
        var result: [ApplePlaylistRef] = []
        for playlist in try await request.response().items {
            let detailed = try await playlist.with([.tracks])
            let tracks = (detailed.tracks ?? []).map { track in
                AppleTrackRef(
                    id: track.id.rawValue,
                    name: track.title,
                    artistName: track.artistName,
                    albumName: track.albumTitle,
                    durationMs: track.duration.map { Int($0 * 1000) },
                    isExplicit: track.contentRating.map { $0 == .explicit },
                    isrc: track.isrc
                )
            }
            result.append(ApplePlaylistRef(
                id: playlist.id.rawValue,
                name: playlist.name,
                description: playlist.standardDescription,
                trackRefs: tracks
            ))
        }
        return result
    }

    private static func ref(for song: Song) -> AppleTrackRef {
        AppleTrackRef(
            id: song.id.rawValue,
            name: song.title,
            artistName: song.artistName,
            albumName: song.albumTitle,
            durationMs: song.duration.map { Int($0 * 1000) },
            isExplicit: song.contentRating.map { $0 == .explicit },
            isrc: song.isrc
        )
    }
}
#endif

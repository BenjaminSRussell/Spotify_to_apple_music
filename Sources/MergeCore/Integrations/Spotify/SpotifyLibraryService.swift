import Foundation
import MergeRustCore

/// Protocol for Spotify library operations
public protocol SpotifyLibraryService: Sendable {
    func fetchSavedTracks() async throws -> [SpotifyTrackRef]
    func fetchPlaylists() async throws -> [SpotifyPlaylistRef]
    func fetchPlaylistTracks(playlistID: String) async throws -> [SpotifyTrackRef]
}

/// Spotify Web API library reader with `next`-link pagination and 429 backoff (#6).
/// Paging, JSON decoding and retry run in Rust (`rust/merge-core/src/spotify.rs`); HTTP and tokens are
/// supplied from Swift (`HTTPTransport`, `TokenProvider`) so tests can replay recorded responses.
public final class SpotifyLibraryServiceImpl: SpotifyLibraryService {
    private let transport: HTTPTransport
    private let token: TokenProvider
    private let baseURL: URL
    private let retryPolicy: RetryPolicy

    public init(
        transport: HTTPTransport = URLSessionTransport(),
        token: TokenProvider? = nil,
        baseURL: URL = URL(string: "https://api.spotify.com/v1")!,
        retryPolicy: RetryPolicy = RetryPolicy(maxAttempts: 5, baseDelay: 1.0)
    ) {
        self.transport = transport
        // Default: tokens from the Keychain, refreshed on demand.
        let auth = SpotifyAuthServiceImpl(transport: transport)
        self.token = token ?? { try await auth.validAccessToken() }
        self.baseURL = baseURL
        self.retryPolicy = retryPolicy
    }

    public func fetchSavedTracks() async throws -> [SpotifyTrackRef] {
        try await call { try $0.fetchSavedTracks().map(SpotifyTrackRef.init(core:)) }
    }

    public func fetchPlaylists() async throws -> [SpotifyPlaylistRef] {
        try await call { try $0.fetchPlaylists().map(SpotifyPlaylistRef.init(core:)) }
    }

    public func fetchPlaylistTracks(playlistID: String) async throws -> [SpotifyTrackRef] {
        try await call { try $0.fetchPlaylistTracks(playlistId: playlistID).map(SpotifyTrackRef.init(core:)) }
    }

    /// A fresh Rust client (and error slot) per call keeps concurrent calls independent.
    private func call<T: Sendable>(_ body: @escaping @Sendable (CoreSpotifyClient) throws -> T) async throws -> T {
        let slot = ErrorSlot()
        let client = CoreSpotifyClient(
            transport: TransportAdapter(transport, slot: slot),
            token: TokenAdapter(token, slot: slot),
            baseUrl: baseURL.absoluteString,
            maxAttempts: UInt32(retryPolicy.maxAttempts),
            baseDelaySecs: retryPolicy.baseDelay,
            maxDelaySecs: retryPolicy.maxDelay,
            jitterFactor: retryPolicy.jitterFactor
        )
        do {
            return try await runRust { try body(client) }
        } catch {
            throw mapCoreError(error, slot: slot, service: .spotify)
        }
    }
}

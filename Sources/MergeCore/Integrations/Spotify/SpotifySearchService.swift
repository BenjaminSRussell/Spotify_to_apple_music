import Foundation
import MergeRustCore

/// Protocol for Spotify search operations
public protocol SpotifySearchService: Sendable {
    func search(query: String, limit: Int) async throws -> [SpotifyTrackRef]
}

/// Spotify Web API track search (`GET /v1/search?type=track`) (#7). Implemented in Rust.
public final class SpotifySearchServiceImpl: SpotifySearchService {
    private let transport: HTTPTransport
    private let token: TokenProvider?
    private let baseURL: URL

    /// - Parameter token: OAuth access token provider. Without one, search returns no results.
    public init(
        transport: HTTPTransport = URLSessionTransport(),
        token: TokenProvider? = nil,
        baseURL: URL = URL(string: "https://api.spotify.com/v1")!
    ) {
        self.transport = transport
        self.token = token
        self.baseURL = baseURL
    }

    public func search(query: String, limit: Int = 10) async throws -> [SpotifyTrackRef] {
        guard let token else {
            Log.debug("Spotify search skipped: no access token configured")
            return []
        }
        let slot = ErrorSlot()
        let client = CoreSpotifyClient(
            transport: TransportAdapter(transport, slot: slot),
            token: TokenAdapter(token, slot: slot),
            baseUrl: baseURL.absoluteString,
            maxAttempts: 1, baseDelaySecs: 0, maxDelaySecs: 0, jitterFactor: 0
        )
        do {
            return try await runRust { try client.search(query: query, limit: Int64(limit)).map(SpotifyTrackRef.init(core:)) }
        } catch {
            throw mapCoreError(error, slot: slot, service: .spotify)
        }
    }
}

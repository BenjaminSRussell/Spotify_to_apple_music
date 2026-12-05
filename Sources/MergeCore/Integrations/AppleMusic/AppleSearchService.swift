import Foundation
import MergeRustCore

/// Protocol for Apple Music search operations
public protocol AppleSearchService: Sendable {
    func search(query: String, limit: Int) async throws -> [AppleTrackRef]
}

/// Apple Music API catalog search (`GET /v1/catalog/{storefront}/search?types=songs`) (#7). Implemented in Rust.
public final class AppleSearchServiceImpl: AppleSearchService {
    private let transport: HTTPTransport
    private let developerToken: TokenProvider?
    private let storefront: String
    private let baseURL: URL

    /// - Parameters:
    ///   - developerToken: Apple Music developer token (JWT). Without one, search returns no results.
    ///   - storefront: Catalog storefront, e.g. "us".
    public init(
        transport: HTTPTransport = URLSessionTransport(),
        developerToken: TokenProvider? = nil,
        storefront: String = "us",
        baseURL: URL = URL(string: "https://api.music.apple.com/v1")!
    ) {
        self.transport = transport
        self.developerToken = developerToken
        self.storefront = storefront
        self.baseURL = baseURL
    }

    public func search(query: String, limit: Int = 10) async throws -> [AppleTrackRef] {
        guard let developerToken else {
            Log.debug("Apple Music search skipped: no developer token configured")
            return []
        }
        let slot = ErrorSlot()
        let client = CoreAppleClient(
            transport: TransportAdapter(transport, slot: slot),
            developerToken: TokenAdapter(developerToken, slot: slot),
            userToken: nil,
            baseUrl: baseURL.absoluteString,
            storefront: storefront,
            maxAttempts: 1, baseDelaySecs: 0, maxDelaySecs: 0, jitterFactor: 0
        )
        do {
            return try await runRust { try client.search(query: query, limit: Int64(limit)).map(AppleTrackRef.init(core:)) }
        } catch {
            throw mapCoreError(error, slot: slot, service: .appleMusic)
        }
    }
}

// Verbatim copy of the pre-Rust Swift implementation (renamed Legacy*), kept ONLY so parity tests can
// compare it with the Rust core. Do not use from production code.
import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
@testable import MergeCore


/// Spotify Web API library reader with `next`-link pagination and 429 backoff (#6).
public final class LegacySpotifyLibraryServiceImpl: SpotifyLibraryService {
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
        struct Item: Decodable { let track: LegacySpotifyAPITrack? }
        let items: [Item] = try await paginate(url("me/tracks", limit: 50))
        return items.compactMap { $0.track?.ref }
    }

    public func fetchPlaylists() async throws -> [SpotifyPlaylistRef] {
        struct Playlist: Decodable {
            struct Owner: Decodable { let display_name: String?; let id: String? }
            let id: String
            let name: String
            let description: String?
            let owner: Owner?
        }
        let playlists: [Playlist] = try await paginate(url("me/playlists", limit: 50))
        var result: [SpotifyPlaylistRef] = []
        for playlist in playlists {
            let tracks = try await fetchPlaylistTracks(playlistID: playlist.id)
            result.append(SpotifyPlaylistRef(
                id: playlist.id,
                name: playlist.name,
                owner: playlist.owner?.display_name ?? playlist.owner?.id,
                description: playlist.description.flatMap { $0.isEmpty ? nil : $0 },
                trackRefs: tracks
            ))
        }
        return result
    }

    public func fetchPlaylistTracks(playlistID: String) async throws -> [SpotifyTrackRef] {
        struct Item: Decodable { let track: LegacySpotifyAPITrack? }
        let items: [Item] = try await paginate(url("playlists/\(playlistID)/tracks", limit: 100))
        return items.compactMap { $0.track?.ref }
    }

    // MARK: - Paging

    private func url(_ path: String, limit: Int) -> URL {
        var components = URLComponents(url: baseURL.appendingPathComponent(path), resolvingAgainstBaseURL: false)!
        components.queryItems = [URLQueryItem(name: "limit", value: String(limit))]
        return components.url!
    }

    private func paginate<Item: Decodable>(_ first: URL) async throws -> [Item] {
        var items: [Item] = []
        var next: URL? = first
        while let url = next {
            let transport = self.transport
            let token = self.token
            let data = try await retryPolicy.execute(
                operation: { try await transport.getJSON(url, headers: ["Authorization": "Bearer \(try await token())"]) },
                shouldRetry: { RetryPolicy.isRetryableError($0) }
            )
            let page = try JSONDecoder().decode(LegacySpotifyPage<Item>.self, from: data)
            items += page.items
            next = page.next.flatMap(URL.init(string:))
        }
        return items
    }
}

/// Paging object (`items` + absolute `next` URL).
struct LegacySpotifyPage<Item: Decodable>: Decodable {
    let items: [Item]
    let next: String?
}

/// Track object as returned by the Spotify Web API.
struct LegacySpotifyAPITrack: Decodable {
    struct Artist: Decodable { let name: String }
    struct Album: Decodable { let name: String? }
    let id: String?
    let name: String
    let artists: [Artist]
    let album: Album?
    let duration_ms: Int?
    let explicit: Bool?
    let external_ids: [String: String]?
    let is_local: Bool?

    /// Local files and removed tracks have no ID and can't be migrated.
    var ref: SpotifyTrackRef? {
        guard let id, is_local != true else { return nil }
        return SpotifyTrackRef(
            id: id,
            name: name,
            artistNames: artists.map(\.name),
            albumName: album?.name,
            durationMs: duration_ms,
            isExplicit: explicit,
            isrc: external_ids?["isrc"]
        )
    }
}


/// Spotify Web API track search (`GET /v1/search?type=track`) (#7).
public final class LegacySpotifySearchServiceImpl: SpotifySearchService {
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
        var components = URLComponents(url: baseURL.appendingPathComponent("search"), resolvingAgainstBaseURL: false)!
        components.queryItems = [
            URLQueryItem(name: "q", value: query),
            URLQueryItem(name: "type", value: "track"),
            URLQueryItem(name: "limit", value: String(min(max(limit, 1), 50)))
        ]
        let data = try await transport.getJSON(components.url!, headers: ["Authorization": "Bearer \(try await token())"])
        return try Self.parse(data)
    }

    static func parse(_ data: Data) throws -> [SpotifyTrackRef] {
        struct Response: Decodable {
            struct Tracks: Decodable { let items: [LegacySpotifyAPITrack] }
            let tracks: Tracks
        }
        return try JSONDecoder().decode(Response.self, from: data).tracks.items.compactMap(\.ref)
    }
}


/// Apple Music library reader (#6).
///
/// Uses the Apple Music REST API (`/v1/me/library/...`, paginated by `next`) when a developer
/// token and a Music User Token are available. Otherwise, on macOS 14+, it falls back to
/// MusicKit's `MusicLibraryRequest` after `MusicAuthorization` is granted.
public final class LegacyAppleLibraryServiceImpl: AppleLibraryService {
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
            let songs: [LegacyAppleAPISong] = try await paginate("/v1/me/library/songs?limit=100")
            return songs.map(\.ref)
        }
                throw MergeError.authRequired(service: .appleMusic)
    }

    public func fetchPlaylists() async throws -> [ApplePlaylistRef] {
        if usesREST {
            struct Playlist: Decodable {
                struct Attributes: Decodable {
                    struct Description: Decodable { let standard: String? }
                    let name: String
                    let description: Description?
                }
                let id: String
                let attributes: Attributes
            }
            var result: [ApplePlaylistRef] = []
            for playlist in try await paginate("/v1/me/library/playlists?limit=100") as [Playlist] {
                let tracks: [LegacyAppleAPISong] = try await paginate("/v1/me/library/playlists/\(playlist.id)/tracks?limit=100")
                result.append(ApplePlaylistRef(
                    id: playlist.id,
                    name: playlist.attributes.name,
                    description: playlist.attributes.description?.standard,
                    trackRefs: tracks.map(\.ref)
                ))
            }
            return result
        }
                throw MergeError.authRequired(service: .appleMusic)
    }

    /// Follows Apple's relative `next` links ("/v1/me/library/songs?offset=100").
    private func paginate<Item: Decodable>(_ firstPath: String) async throws -> [Item] {
        guard let developerToken, let userToken else { throw MergeError.authRequired(service: .appleMusic) }
        var items: [Item] = []
        var nextPath: String? = firstPath
        while let path = nextPath, let url = URL(string: path, relativeTo: baseURL)?.absoluteURL {
            let transport = self.transport
            let data = try await retryPolicy.execute(
                operation: {
                    try await transport.getJSON(url, headers: [
                        "Authorization": "Bearer \(try await developerToken())",
                        "Music-User-Token": try await userToken()
                    ])
                },
                shouldRetry: { RetryPolicy.isRetryableError($0) }
            )
            let page = try JSONDecoder().decode(LegacyApplePage<Item>.self, from: data)
            items += page.data
            nextPath = page.next
        }
        return items
    }
}

struct LegacyApplePage<Item: Decodable>: Decodable {
    let data: [Item]
    let next: String?
}

/// Library song resource from the Apple Music API.
struct LegacyAppleAPISong: Decodable {
    struct Attributes: Decodable {
        struct PlayParams: Decodable { let catalogId: String? }
        let name: String
        let artistName: String
        let albumName: String?
        let durationInMillis: Int?
        let contentRating: String?
        let isrc: String?
        let playParams: PlayParams?
    }
    let id: String
    let attributes: Attributes

    var ref: AppleTrackRef {
        AppleTrackRef(
            // Prefer the catalog ID so the same song matches across libraries.
            id: attributes.playParams?.catalogId ?? id,
            name: attributes.name,
            artistName: attributes.artistName,
            albumName: attributes.albumName,
            durationMs: attributes.durationInMillis,
            isExplicit: attributes.contentRating.map { $0 == "explicit" },
            isrc: attributes.isrc
        )
    }
}



/// Apple Music API catalog search (`GET /v1/catalog/{storefront}/search?types=songs`) (#7).
public final class LegacyAppleSearchServiceImpl: AppleSearchService {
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
        let path = baseURL.appendingPathComponent("catalog").appendingPathComponent(storefront).appendingPathComponent("search")
        var components = URLComponents(url: path, resolvingAgainstBaseURL: false)!
        components.queryItems = [
            URLQueryItem(name: "term", value: query),
            URLQueryItem(name: "types", value: "songs"),
            URLQueryItem(name: "limit", value: String(min(max(limit, 1), 25)))
        ]
        let data = try await transport.getJSON(components.url!, headers: ["Authorization": "Bearer \(try await developerToken())"])
        return try Self.parse(data)
    }

    static func parse(_ data: Data) throws -> [AppleTrackRef] {
        struct Response: Decodable {
            struct Results: Decodable { let songs: Songs? }
            struct Songs: Decodable { let data: [Song] }
            struct Song: Decodable {
                struct Attributes: Decodable {
                    let name: String
                    let artistName: String
                    let albumName: String?
                    let durationInMillis: Int?
                    let contentRating: String?
                    let isrc: String?
                }
                let id: String
                let attributes: Attributes
            }
            let results: Results
        }
        return (try JSONDecoder().decode(Response.self, from: data).results.songs?.data ?? []).map {
            AppleTrackRef(
                id: $0.id,
                name: $0.attributes.name,
                artistName: $0.attributes.artistName,
                albumName: $0.attributes.albumName,
                durationMs: $0.attributes.durationInMillis,
                isExplicit: $0.attributes.contentRating == "explicit",
                isrc: $0.attributes.isrc
            )
        }
    }
}

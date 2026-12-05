import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import MergeRustCore

// Glue between the Swift domain types and the Rust core (`rust/merge-core`, UniFFI bindings).
// Logic lives in Rust; this file only converts values and bridges HTTP / token callbacks.

// MARK: - Value conversions

extension MusicService {
    var core: CoreMusicService { self == .spotify ? .spotify : .appleMusic }
}

extension CanonicalTrack {
    init(core t: CoreTrack) {
        self.init(
            id: CanonicalTrackID(value: t.id),
            title: t.title,
            artist: t.artist,
            album: t.album,
            durationSeconds: t.durationSeconds.map { Int($0) },
            isExplicit: t.isExplicit,
            isrc: t.isrc,
            spotifyID: t.spotifyId,
            appleID: t.appleId,
            availability: AvailabilityFlags(rawValue: Int(t.availability))
        )
    }

    var core: CoreTrack {
        CoreTrack(
            id: id.value,
            title: title,
            artist: artist,
            album: album,
            durationSeconds: durationSeconds.map { Int64($0) },
            isExplicit: isExplicit,
            isrc: isrc,
            spotifyId: spotifyID,
            appleId: appleID,
            availability: UInt32(truncatingIfNeeded: availability.rawValue)
        )
    }
}

extension MatchWeights {
    var core: CoreMatchWeights { CoreMatchWeights(title: title, artist: artist, album: album, duration: duration) }
}

extension MatchMethod {
    init(core m: CoreMatchMethod) {
        switch m {
        case .isrc: self = .isrc
        case .exactMetadata: self = .exactMetadata
        case .fuzzy: self = .fuzzy
        case .manual: self = .manual
        case .fingerprint: self = .fingerprint
        }
    }
}

extension MatchScore {
    init(core s: CoreMatchScore) {
        self.init(
            candidateID: s.candidateId,
            score: s.score,
            components: MatchScoreComponents(
                titleScore: s.components.titleScore,
                artistScore: s.components.artistScore,
                albumScore: s.components.albumScore,
                durationScore: s.components.durationScore,
                isrcBonus: s.components.isrcBonus
            ),
            method: MatchMethod(core: s.method)
        )
    }
}

extension MatchDecision {
    init(core d: CoreMatchDecision) {
        switch d {
        case .auto(let candidate): self = .auto(candidate: MatchScore(core: candidate))
        case .ambiguous(let candidates): self = .ambiguous(candidates: candidates.map(MatchScore.init(core:)))
        case .noMatch: self = .noMatch
        case .skipped: self = .skipped
        }
    }
}

extension SpotifyTrackRef {
    init(core r: CoreSpotifyTrackRef) {
        self.init(id: r.id, name: r.name, artistNames: r.artistNames, albumName: r.albumName,
                  durationMs: r.durationMs.map { Int($0) }, isExplicit: r.isExplicit, isrc: r.isrc)
    }
    var core: CoreSpotifyTrackRef {
        CoreSpotifyTrackRef(id: id, name: name, artistNames: artistNames, albumName: albumName,
                            durationMs: durationMs.map { Int64($0) }, isExplicit: isExplicit, isrc: isrc)
    }
}

extension AppleTrackRef {
    init(core r: CoreAppleTrackRef) {
        self.init(id: r.id, name: r.name, artistName: r.artistName, albumName: r.albumName,
                  durationMs: r.durationMs.map { Int($0) }, isExplicit: r.isExplicit, isrc: r.isrc)
    }
    var core: CoreAppleTrackRef {
        CoreAppleTrackRef(id: id, name: name, artistName: artistName, albumName: albumName,
                          durationMs: durationMs.map { Int64($0) }, isExplicit: isExplicit, isrc: isrc)
    }
}

extension SpotifyPlaylistRef {
    init(core p: CoreSpotifyPlaylistRef) {
        self.init(id: p.id, name: p.name, owner: p.owner, description: p.description,
                  trackRefs: p.trackRefs.map(SpotifyTrackRef.init(core:)))
    }
    var core: CoreSpotifyPlaylistRef {
        CoreSpotifyPlaylistRef(id: id, name: name, owner: owner, description: description, trackRefs: trackRefs.map(\.core))
    }
}

extension ApplePlaylistRef {
    init(core p: CoreApplePlaylistRef) {
        self.init(id: p.id, name: p.name, description: p.description, trackRefs: p.trackRefs.map(AppleTrackRef.init(core:)))
    }
    var core: CoreApplePlaylistRef {
        CoreApplePlaylistRef(id: id, name: name, description: description, trackRefs: trackRefs.map(\.core))
    }
}

extension CanonicalPlaylist {
    init(core p: CoreCanonicalPlaylist) {
        self.init(id: CanonicalPlaylistID(value: p.id), name: p.name, owner: p.owner, description: p.description,
                  trackIDs: p.trackIds.map { CanonicalTrackID(value: $0) },
                  sourceSpotifyID: p.sourceSpotifyId, sourceAppleID: p.sourceAppleId)
    }
}

// MARK: - HTTP / token bridging

/// The response body could not be decoded (Rust side: `CoreApiError.Decode`).
public struct ResponseDecodingError: Error, LocalizedError {
    public let message: String
    public var errorDescription: String? { "Unexpected API response: \(message)" }
}

/// Remembers the original Swift error behind a `CoreApiError.Transport` / `.Token`, so callers still see
/// e.g. `URLError` or `MergeError.authRequired` exactly as before the Rust conversion.
final class ErrorSlot: @unchecked Sendable {
    private let lock = NSLock()
    private var error: Error?
    func set(_ e: Error) { lock.lock(); error = e; lock.unlock() }
    func take() -> Error? { lock.lock(); defer { lock.unlock() }; let e = error; error = nil; return e }
}

private final class ResultBox<T>: @unchecked Sendable {
    var value: Result<T, Error>?
}

/// Runs an async operation to completion from a synchronous (Rust callback) context.
private func blocking<T: Sendable>(_ operation: @escaping @Sendable () async throws -> T) -> Result<T, Error> {
    let semaphore = DispatchSemaphore(value: 0)
    let box = ResultBox<T>()
    Task.detached {
        do { box.value = .success(try await operation()) } catch { box.value = .failure(error) }
        semaphore.signal()
    }
    semaphore.wait()
    return box.value!
}

/// Runs synchronous Rust work off the Swift concurrency pool (the Rust callbacks block on async Swift work).
func runRust<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async throws -> T {
    try await withCheckedThrowingContinuation { continuation in
        DispatchQueue.global(qos: .userInitiated).async {
            do { continuation.resume(returning: try work()) } catch { continuation.resume(throwing: error) }
        }
    }
}

final class TransportAdapter: CoreHttpTransport, @unchecked Sendable {
    private let inner: HTTPTransport
    private let slot: ErrorSlot
    init(_ inner: HTTPTransport, slot: ErrorSlot) { self.inner = inner; self.slot = slot }

    func get(url: String, headers: [CoreHttpHeader]) throws -> CoreHttpResponse {
        guard let parsed = URL(string: url) else {
            throw CoreApiError.Transport(message: "invalid URL \(url)", retryable: false)
        }
        var request = URLRequest(url: parsed)
        for header in headers { request.setValue(header.value, forHTTPHeaderField: header.name) }
        let inner = self.inner
        let outgoing = request
        switch blocking({ try await inner.send(outgoing) }) {
        case .success(let (data, response)):
            let retryAfter = response.value(forHTTPHeaderField: "Retry-After").flatMap(TimeInterval.init)
            return CoreHttpResponse(status: UInt16(clamping: response.statusCode), retryAfter: retryAfter, body: data)
        case .failure(let error):
            slot.set(error)
            throw CoreApiError.Transport(message: "\(error)", retryable: RetryPolicy.isRetryableError(error))
        }
    }
}

final class TokenAdapter: CoreTokenProvider, @unchecked Sendable {
    private let provider: TokenProvider
    private let slot: ErrorSlot
    init(_ provider: @escaping TokenProvider, slot: ErrorSlot) { self.provider = provider; self.slot = slot }

    func token() throws -> String {
        let provider = self.provider
        switch blocking({ try await provider() }) {
        case .success(let token): return token
        case .failure(let error):
            slot.set(error)
            throw CoreApiError.Token(message: "\(error)")
        }
    }
}

/// Maps Rust API errors onto the errors the Swift clients threw before the conversion.
func mapCoreError(_ error: Error, slot: ErrorSlot, service: MusicService) -> Error {
    guard let core = error as? CoreApiError else { return error }
    switch core {
    case .Http(let status, let message, let retryAfter):
        return HTTPError(statusCode: Int(status), message: message, retryAfter: retryAfter)
    case .Transport(let message, _), .Token(let message):
        return slot.take() ?? MergeError.networkError(service: service, underlying: ResponseDecodingError(message: message))
    case .Decode(let message):
        return ResponseDecodingError(message: message)
    case .AuthRequired:
        return MergeError.authRequired(service: service)
    }
}

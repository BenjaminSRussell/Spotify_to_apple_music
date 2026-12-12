import XCTest
@testable import MergeCore
import MergeRustCore

/// Parity: the pre-Rust Swift implementation (`Legacy*`, verbatim copies) vs the Rust-backed production types,
/// on the same inputs. Known/intentional differences are listed in README ("Rust core").
final class RustParityTests: XCTestCase {
    private static let strings: [String] = [
        "", " ", "Test Song", "Test Song (Explicit)", "Test Song [Radio Edit]", "Song Name (feat. Artist B)",
        "Blue (with Sia)", "With Confidence", "Café Del Mar - Remix", "Alive", "  Spaces   Everywhere  ",
        "Artist A feat. Artist B", "Artist A & Artist B", "Simon & Garfunkel", "Felix Jaehn", "X Ambassadors",
        "Drake x Future", "Taft", "Earth, Wind & Fire", "Tom and Jerry", "Beyoncé", "Sigur Rós", "Mötley Crüe",
        "Album Name (Deluxe Edition)", "Album Name [2015 Remaster]", "Abbey Road 1969", "1989",
        "Greatest Hits 20th Anniversary Edition 2019", "Hits12345", "HELLO", "hello", "世界", "Ünïcödé Ñame",
        "The Weeknd", "A$AP Rocky", "P!nk", "Guns N' Roses", "Live at Wembley (Live)", "Remastered Remaster",
        "Ø Artist", "Łukasz", "Tab\tSeparated", "Line\nBreak", "Song - Single Version", "feat", "ft Someone",
        "Zażółć gęślą jaźń", "Crème Brûlée (Acoustic Version)", "e\u{301}clair", "ﬁne", "İstanbul", "Straße"
    ]

    private let legacyNorm = LegacyTrackTextNormalizer()
    private let norm = TrackTextNormalizer()

    func testNormalizersMatchLegacy() {
        for s in Self.strings {
            XCTAssertEqual(norm.normalizeTitle(s), legacyNorm.normalizeTitle(s), "title \(s.debugDescription)")
            XCTAssertEqual(norm.normalizeArtist(s), legacyNorm.normalizeArtist(s), "artist \(s.debugDescription)")
            XCTAssertEqual(norm.normalizeArtist(s, extractPrimary: false), legacyNorm.normalizeArtist(s, extractPrimary: false), "artist-all \(s.debugDescription)")
            XCTAssertEqual(norm.normalizeAlbum(s), legacyNorm.normalizeAlbum(s), "album \(s.debugDescription)")
            XCTAssertEqual(norm.makeKey(title: s, artist: s, album: s), legacyNorm.makeKey(title: s, artist: s, album: s))
            XCTAssertEqual(norm.makeKey(title: s, artist: s, album: nil), legacyNorm.makeKey(title: s, artist: s, album: nil))
        }
    }

    func testSimilarityMatchesLegacy() {
        let legacy = LegacyStringSimilarity(), rust = StringSimilarity()
        for a in Self.strings { for b in Self.strings {
            XCTAssertEqual(rust.similarity(a, b), legacy.similarity(a, b), accuracy: 1e-12, "\(a.debugDescription) ~ \(b.debugDescription)")
        } }
        let w = MatchWeights(title: 0.5, artist: 0.3, album: 0.2, duration: 0)
        XCTAssertEqual(rust.trackSimilarity(title1: "a", artist1: "b", album1: "c", title2: "a", artist2: "bb", album2: "d", weights: w),
                       legacy.trackSimilarity(title1: "a", artist1: "b", album1: "c", title2: "a", artist2: "bb", album2: "d", weights: w), accuracy: 1e-12)
    }

    func testDurationAndISRCMatchLegacy() {
        let values: [Int?] = [nil, 0, 1, 99, 100, 103, 105, 106, 200, 1000]
        for tol in [0, 1, 5, 10] {
            let legacy = LegacyDurationMatcher(toleranceSeconds: tol), rust = DurationMatcher(toleranceSeconds: tol)
            for a in values { for b in values {
                XCTAssertEqual(rust.matchesWithinTolerance(duration1: a, duration2: b), legacy.matchesWithinTolerance(duration1: a, duration2: b))
                XCTAssertEqual(rust.durationScore(duration1: a, duration2: b), legacy.durationScore(duration1: a, duration2: b), accuracy: 1e-12)
                XCTAssertEqual(rust.durationDifference(duration1: a, duration2: b), legacy.durationDifference(duration1: a, duration2: b))
                for strict in [false, true] {
                    XCTAssertEqual(rust.isAcceptableDifference(duration1: a, duration2: b, strictMode: strict), legacy.isAcceptableDifference(duration1: a, duration2: b, strictMode: strict))
                }
            } }
        }
        for code in ["US-RC1-23-45678", "USRC12345678", "usrc12345678", "USRC1234567", "", "US-RC1-23-4567é"] {
            XCTAssertEqual(ISRCMatcher().isValidISRC(code), LegacyISRCMatcher().isValidISRC(code), code)
        }
    }

    private func tracks() -> [CanonicalTrack] {
        var result: [CanonicalTrack] = []
        let isrcs: [String?] = [nil, "USRC1", "usrc1", "", "GBXYZ"]
        for (i, s) in Self.strings.enumerated() {
            let other = Self.strings[(i * 7 + 3) % Self.strings.count]
            result.append(CanonicalTrack(
                id: CanonicalTrackID(value: "t\(i)"), title: s, artist: other,
                album: i % 3 == 0 ? nil : other, durationSeconds: i % 4 == 0 ? nil : 180 + (i % 9),
                isrc: isrcs[i % isrcs.count], spotifyID: "sp\(i)", appleID: "ap\(i)",
                availability: i % 2 == 0 ? [.spotify] : [.appleMusic]
            ))
        }
        return result
    }

    private func describe(_ d: MatchDecision) -> String {
        switch d {
        case .auto(let c): return "auto \(c.candidateID) \(c.score) \(c.method)"
        case .ambiguous(let cs): return "ambiguous " + cs.map { "\($0.candidateID) \($0.score)" }.joined(separator: ",")
        case .noMatch: return "noMatch"
        case .skipped: return "skipped"
        }
    }

    func testConfidenceScorerMatchesLegacy() {
        let all = tracks()
        for weights in [MatchWeights.default, MatchWeights(title: 0.5, artist: 0.25, album: 0.15, duration: 0.1)] {
            let legacy = LegacyConfidenceScorer(weights: weights, durationToleranceSeconds: 5)
            let rust = ConfidenceScorer(weights: weights, durationToleranceSeconds: 5)
            for (i, source) in all.enumerated() {
                let cands = Array(all[(i % 5)..<min(all.count, (i % 5) + 12)])
                for c in cands {
                    let a = rust.score(source: source, candidate: c), b = legacy.score(source: source, candidate: c)
                    XCTAssertEqual(a.score, b.score, accuracy: 1e-12)
                    XCTAssertEqual(a.method, b.method)
                    XCTAssertEqual(a.components.albumScore, b.components.albumScore, accuracy: 1e-12)
                    XCTAssertEqual(a.components.durationScore, b.components.durationScore, accuracy: 1e-12)
                }
                XCTAssertEqual(describe(rust.makeDecision(source: source, candidates: cands)), describe(legacy.makeDecision(source: source, candidates: cands)), "source \(i)")
                XCTAssertEqual(rust.topCandidates(source: source, candidates: cands, limit: 3).map(\.candidateID),
                               legacy.topCandidates(source: source, candidates: cands, limit: 3).map(\.candidateID))
            }
        }
    }

    func testCandidateIndexMatchesLegacy() {
        var all = tracks()
        for i in 0..<120 { // a large common-word posting list to exercise the rarest-first rule
            all.append(CanonicalTrack(id: CanonicalTrackID(value: "n\(i)"), title: "Noise \(i)", artist: "The Common Band \(i % 4)",
                                      durationSeconds: 200, isrc: nil, availability: [.appleMusic]))
        }
        for (threshold, maxC) in [(500, 50), (10, 5), (3, 2)] {
            let legacy = LegacyCandidateIndex(tracks: all, targetService: .appleMusic, commonWordThreshold: threshold, maxCandidates: maxC)
            let rust = CandidateIndex(tracks: all, targetService: .appleMusic, commonWordThreshold: threshold, maxCandidates: maxC)
            XCTAssertEqual(rust.count, legacy.count)
            for source in all {
                XCTAssertEqual(rust.candidates(for: source).map(\.id.value), legacy.candidates(for: source).map(\.id.value), "\(source.title) @\(threshold)")
            }
            XCTAssertEqual(rust.track(forISRC: "usrc1")?.id, legacy.track(forISRC: "usrc1")?.id)
            XCTAssertEqual(rust.metadataCandidates(title: "Noise 7", artist: "Common").map(\.id.value),
                           legacy.metadataCandidates(title: "Noise 7", artist: "Common").map(\.id.value))
        }
    }

    func testCanonicalIDsAndConversionsMatchLegacy() {
        for s in Self.strings {
            XCTAssertEqual(Normalizer.generateCanonicalTrackID(title: s, artist: s, album: s, durationSeconds: 100).value,
                           LegacyNormalizer.generateCanonicalTrackID(title: s, artist: s, album: s, durationSeconds: 100).value, s)
            XCTAssertEqual(Normalizer.generateCanonicalPlaylistID(name: s, owner: s).value, LegacyNormalizer.generateCanonicalPlaylistID(name: s, owner: s).value)
            XCTAssertEqual(Normalizer.generateCanonicalPlaylistID(name: s, owner: nil).value, LegacyNormalizer.generateCanonicalPlaylistID(name: s, owner: nil).value)
        }
        for ms in [nil, 0, 499, 500, 999, 1000, 215_999, 216_000, 216_500] as [Int?] {
            XCTAssertEqual(Normalizer.roundedDurationSeconds(durationMs: ms), LegacyNormalizer.roundedDurationSeconds(durationMs: ms))
        }
        for isrc in [nil, "", "  ", " usrc1 ", "USRC1"] as [String?] {
            XCTAssertEqual(Normalizer.generateCanonicalTrackID(title: "t", artist: "a", album: nil, durationSeconds: nil, isrc: isrc).value,
                           LegacyNormalizer.generateCanonicalTrackID(title: "t", artist: "a", album: nil, durationSeconds: nil, isrc: isrc).value)
        }
        let st = SpotifyTrackRef(id: "s1", name: "N", artistNames: [], albumName: "Al", durationMs: 215_999, isExplicit: true, isrc: nil)
        let at = AppleTrackRef(id: "a1", name: "N", artistName: "Ar", albumName: nil, durationMs: 1, isExplicit: nil, isrc: "x")
        for (r, l) in [(Normalizer.toCanonical(spotifyTrack: st), LegacyNormalizer.toCanonical(spotifyTrack: st)),
                       (Normalizer.toCanonical(appleTrack: at), LegacyNormalizer.toCanonical(appleTrack: at))] {
            XCTAssertEqual(r.id, l.id); XCTAssertEqual(r.title, l.title); XCTAssertEqual(r.artist, l.artist); XCTAssertEqual(r.album, l.album)
            XCTAssertEqual(r.durationSeconds, l.durationSeconds); XCTAssertEqual(r.isExplicit, l.isExplicit); XCTAssertEqual(r.isrc, l.isrc)
            XCTAssertEqual(r.spotifyID, l.spotifyID); XCTAssertEqual(r.appleID, l.appleID); XCTAssertEqual(r.availability.rawValue, l.availability.rawValue)
        }
        let sp = SpotifyPlaylistRef(id: "p", name: "P", owner: "o", description: "d", trackRefs: [st])
        let ap = ApplePlaylistRef(id: "pl.1", name: "A", description: nil, trackRefs: [at])
        let ap2 = ApplePlaylistRef(id: "", name: "A", description: nil, trackRefs: [])
        for (r, l) in [(Normalizer.toCanonical(spotifyPlaylist: sp), LegacyNormalizer.toCanonical(spotifyPlaylist: sp)),
                       (Normalizer.toCanonical(applePlaylist: ap), LegacyNormalizer.toCanonical(applePlaylist: ap)),
                       (Normalizer.toCanonical(applePlaylist: ap2), LegacyNormalizer.toCanonical(applePlaylist: ap2))] {
            XCTAssertEqual(r.id, l.id); XCTAssertEqual(r.name, l.name); XCTAssertEqual(r.owner, l.owner); XCTAssertEqual(r.description, l.description)
            XCTAssertEqual(r.trackIDs, l.trackIDs); XCTAssertEqual(r.sourceSpotifyID, l.sourceSpotifyID); XCTAssertEqual(r.sourceAppleID, l.sourceAppleID)
        }
    }

    func testSearchQueryMatchesLegacyRegex() {
        for (t, a) in [("Heroes (Live) [2017 Remaster]", "David Bowie"), ("Plain", "X"), ("Open (paren", "B"), ("Mixed (a]", "B"), ("  (lead)", "B"), ("a  [b]  c", "")] {
            let legacy = t.replacingOccurrences(of: #"\s*[\(\[][^\)\]]*[\)\]]"#, with: "", options: .regularExpression)
            XCTAssertEqual(SearchQuery.plain(title: t, artist: a), "\(legacy) \(a)".trimmingCharacters(in: .whitespaces), t)
        }
    }

    // MARK: - API clients: Legacy vs Rust against the same recorded fixtures

    private let fastRetry = RetryPolicy(maxAttempts: 3, baseDelay: 0.001, maxDelay: 0.01, jitterFactor: 0)

    private func recordedSpotify() -> RecordedTransport {
        let t = RecordedTransport()
        t.on("/v1/me/tracks?limit=50",
             .init(status: 429, body: "{}", headers: ["Retry-After": "0"]),
             .init(body: """
                {"items":[{"track":\(track("t1", "One", isrc: "US1"))},{"track":\(track(nil, "Local", local: true))},{"track":null}],
                 "next":"https://api.spotify.com/v1/me/tracks?offset=50&limit=50"}
                """))
        t.on("/v1/me/tracks?offset=50&limit=50", .init(body: #"{"items":[{"track":\#(track("t2", "Two"))}],"next":null}"#))
        t.on("/v1/me/playlists?limit=50", .init(body: #"{"items":[{"id":"pl1","name":"Mix","description":"","owner":{"display_name":null,"id":"ben"}}],"next":null}"#))
        t.on("/v1/playlists/pl1/tracks?limit=100", .init(body: #"{"items":[{"track":\#(track("t3", "Three"))}],"next":null}"#))
        t.on("/v1/search?q=Halo%20Beyonc%C3%A9&type=track&limit=50", .init(body: #"{"tracks":{"items":[\#(track("s1", "Halo", isrc: "US9")),\#(track(nil, "Gone"))]}}"#))
        return t
    }

    func testSpotifyClientsMatchLegacy() async throws {
        let (t1, t2) = (recordedSpotify(), recordedSpotify())
        let legacy = LegacySpotifyLibraryServiceImpl(transport: t1, token: { "AT" }, retryPolicy: fastRetry)
        let rust = SpotifyLibraryServiceImpl(transport: t2, token: { "AT" }, retryPolicy: fastRetry)
        let a = try await legacy.fetchSavedTracks(), b = try await rust.fetchSavedTracks()
        XCTAssertEqual(b.map(\.id), a.map(\.id)); XCTAssertEqual(b.map(\.isrc), a.map(\.isrc)); XCTAssertEqual(b.map(\.artistNames), a.map(\.artistNames))
        XCTAssertEqual(b.map(\.durationMs), a.map(\.durationMs)); XCTAssertEqual(b.map(\.albumName), a.map(\.albumName))
        let pa = try await legacy.fetchPlaylists(), pb = try await rust.fetchPlaylists()
        XCTAssertEqual(pb.map(\.owner), pa.map(\.owner)); XCTAssertEqual(pb.map(\.description), pa.map(\.description))
        XCTAssertEqual(pb.flatMap { $0.trackRefs.map(\.id) }, pa.flatMap { $0.trackRefs.map(\.id) })
        let sa = try await LegacySpotifySearchServiceImpl(transport: t1, token: { "AT" }).search(query: "Halo Beyoncé", limit: 500)
        let sb = try await SpotifySearchServiceImpl(transport: t2, token: { "AT" }).search(query: "Halo Beyoncé", limit: 500)
        XCTAssertEqual(sb.map(\.id), sa.map(\.id)); XCTAssertEqual(sb.map(\.isrc), sa.map(\.isrc))
        XCTAssertEqual(t2.requests.map { $0.url!.absoluteString }, t1.requests.map { $0.url!.absoluteString }, "same URLs requested")
        XCTAssertEqual(t2.requests.map { $0.value(forHTTPHeaderField: "Authorization") }, t1.requests.map { $0.value(forHTTPHeaderField: "Authorization") })
        let noToken = try await SpotifySearchServiceImpl(transport: t2).search(query: "x", limit: 1)
        XCTAssertTrue(noToken.isEmpty)
    }

    func testSpotifyErrorsMatchLegacy() async {
        let make = { () -> RecordedTransport in
            let t = RecordedTransport()
            t.on("/v1/me/tracks?limit=50", .init(status: 401, body: #"{"error":"expired"}"#, headers: ["Retry-After": "7"]))
            return t
        }
        let (t1, t2) = (make(), make())
        var errA: HTTPError?, errB: HTTPError?
        do { _ = try await LegacySpotifyLibraryServiceImpl(transport: t1, token: { "AT" }, retryPolicy: fastRetry).fetchSavedTracks() } catch { errA = error as? HTTPError }
        do { _ = try await SpotifyLibraryServiceImpl(transport: t2, token: { "AT" }, retryPolicy: fastRetry).fetchSavedTracks() } catch { errB = error as? HTTPError }
        XCTAssertEqual(errB?.statusCode, 401); XCTAssertEqual(errB?.statusCode, errA?.statusCode)
        XCTAssertEqual(errB?.message, errA?.message); XCTAssertEqual(errB?.retryAfter, errA?.retryAfter)
        XCTAssertEqual(t2.requestCount, t1.requestCount, "401 not retried by either")

        struct Boom: Error {}
        do { _ = try await SpotifyLibraryServiceImpl(transport: RecordedTransport(), token: { throw Boom() }, retryPolicy: fastRetry).fetchSavedTracks(); XCTFail("expected Boom") }
        catch { XCTAssertTrue(error is Boom, "token provider errors pass through unchanged: \(error)") }

        let bad = RecordedTransport(); bad.on("/v1/me/tracks?limit=50", .init(body: #"{"items": 5}"#))
        do { _ = try await SpotifyLibraryServiceImpl(transport: bad, token: { "AT" }, retryPolicy: fastRetry).fetchSavedTracks(); XCTFail("expected decode error") }
        catch { XCTAssertTrue(error is ResponseDecodingError, "\(error)") }
    }

    private func recordedApple() -> RecordedTransport {
        let t = RecordedTransport()
        t.on("/v1/me/library/songs?limit=100", .init(body: #"{"data":[{"id":"i.1","attributes":{"name":"A","artistName":"Q","contentRating":"explicit","playParams":{"catalogId":"111"}}}],"next":"/v1/me/library/songs?offset=100"}"#))
        t.on("/v1/me/library/songs?offset=100", .init(body: #"{"data":[{"id":"i.2","attributes":{"name":"B","artistName":"Q","durationInMillis":1000}}]}"#))
        t.on("/v1/me/library/playlists?limit=100", .init(body: #"{"data":[{"id":"p.1","attributes":{"name":"Mix","description":{"standard":"desc"}}},{"id":"p.2","attributes":{"name":"Empty"}}]}"#))
        t.on("/v1/me/library/playlists/p.1/tracks?limit=100", .init(body: #"{"data":[{"id":"i.9","attributes":{"name":"S","artistName":"X","isrc":"US1"}}]}"#))
        t.on("/v1/me/library/playlists/p.2/tracks?limit=100", .init(body: #"{"data":[]}"#))
        t.on("/v1/catalog/us/search?term=Halo&types=songs&limit=25", .init(body: #"{"results":{"songs":{"data":[{"id":"1","attributes":{"name":"Halo","artistName":"B","contentRating":"clean"}},{"id":"2","attributes":{"name":"Plain","artistName":"X"}}]}}}"#))
        return t
    }

    func testAppleClientsMatchLegacy() async throws {
        let (t1, t2) = (recordedApple(), recordedApple())
        let legacy = LegacyAppleLibraryServiceImpl(transport: t1, developerToken: { "DEV" }, userToken: { "USER" }, retryPolicy: fastRetry, credentials: InMemoryCredentialStore(), environment: [:])
        let rust = AppleLibraryServiceImpl(transport: t2, developerToken: { "DEV" }, userToken: { "USER" }, retryPolicy: fastRetry, credentials: InMemoryCredentialStore(), environment: [:])
        let a = try await legacy.fetchLibrarySongs(), b = try await rust.fetchLibrarySongs()
        XCTAssertEqual(b.map(\.id), a.map(\.id)); XCTAssertEqual(b.map(\.isExplicit), a.map(\.isExplicit)); XCTAssertEqual(b.map(\.durationMs), a.map(\.durationMs))
        let pa = try await legacy.fetchPlaylists(), pb = try await rust.fetchPlaylists()
        XCTAssertEqual(pb.map(\.id), pa.map(\.id)); XCTAssertEqual(pb.map(\.description), pa.map(\.description))
        XCTAssertEqual(pb.flatMap { $0.trackRefs.map(\.id) }, pa.flatMap { $0.trackRefs.map(\.id) })
        let sa = try await LegacyAppleSearchServiceImpl(transport: t1, developerToken: { "DEV" }).search(query: "Halo", limit: 99)
        let sb = try await AppleSearchServiceImpl(transport: t2, developerToken: { "DEV" }).search(query: "Halo", limit: 99)
        XCTAssertEqual(sb.map(\.id), sa.map(\.id)); XCTAssertEqual(sb.map(\.isExplicit), sa.map(\.isExplicit))
        XCTAssertEqual(t2.requests.map { $0.url!.absoluteString }, t1.requests.map { $0.url!.absoluteString })
        XCTAssertEqual(t2.requests.compactMap { $0.value(forHTTPHeaderField: "Music-User-Token") }, t1.requests.compactMap { $0.value(forHTTPHeaderField: "Music-User-Token") })
    }

    // MARK: - Engine decision parity (manual / skip / exclusions)

    func testMatchEngineDecisionHelper() {
        let src = tracks()[2], cand = tracks()[3]
        let manual = coreDecideMatch(source: src.core, candidates: [], context: CoreMatchContext(manualMappingTargetId: "m", manualMappingConfidence: nil, skipped: true, rejectedCandidateIds: []))
        if case .auto(let c) = MatchDecision(core: manual) { XCTAssertEqual(c.candidateID, "m"); XCTAssertEqual(c.score, 1.0); XCTAssertEqual(c.method, .manual) } else { XCTFail() }
        let skipped = coreDecideMatch(source: src.core, candidates: [cand.core], context: CoreMatchContext(manualMappingTargetId: nil, manualMappingConfidence: nil, skipped: true, rejectedCandidateIds: []))
        if case .skipped = MatchDecision(core: skipped) {} else { XCTFail() }
        let rejected = coreDecideMatch(source: src.core, candidates: [cand.core], context: CoreMatchContext(manualMappingTargetId: nil, manualMappingConfidence: nil, skipped: false, rejectedCandidateIds: [cand.id.value]))
        if case .noMatch = MatchDecision(core: rejected) {} else { XCTFail() }
    }
}

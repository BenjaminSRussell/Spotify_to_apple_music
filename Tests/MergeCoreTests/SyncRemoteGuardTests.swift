import XCTest
@testable import MergeCore

/// Review M1: a live `sync` through the default, record-only `LocalStoreSyncRemote` used to
/// "succeed" without any Spotify / Apple Music call and set `.appleMusic` in the track's
/// availability, so later diffs skipped the track for good. It must now fail and change nothing.
final class SyncRemoteGuardTests: XCTestCase {
    private var db: DatabaseProvider!
    private var trackStore: TrackStoreImpl!
    private var playlistStore: PlaylistStoreImpl!
    private var runStore: SyncRunStoreImpl!

    override func setUp() async throws {
        db = try DatabaseProvider.inMemory()
        trackStore = TrackStoreImpl(dbQueue: db.dbQueue)
        playlistStore = PlaylistStoreImpl(dbQueue: db.dbQueue)
        runStore = SyncRunStoreImpl(dbQueue: db.dbQueue)
        try await trackStore.save(CanonicalTrack(
            id: CanonicalTrackID(value: "t1"),
            title: "Only On Spotify",
            artist: "Some Artist",
            spotifyID: "sp-t1",
            availability: .spotify
        ))
    }

    /// Coordinator built the way `merge-cli sync` builds it: no remote, so the local default.
    private func defaultCoordinator() -> SyncCoordinator {
        SyncCoordinator(
            trackStore: trackStore,
            playlistStore: playlistStore,
            outcomeStore: nil,
            syncRunStore: runStore,
            checkpointStore: SyncCheckpointStoreImpl(dbQueue: db.dbQueue),
            syncStateStore: PlaylistSyncStateStoreImpl(dbQueue: db.dbQueue),
            mappingStore: MappingStoreImpl(dbQueue: db.dbQueue)
        )
    }

    func testLiveSyncWithOnlyLocalRemoteFailsAndDoesNotMarkTracksSynced() async throws {
        let sync = defaultCoordinator()
        let planned = try await sync.computeDiff(direction: .spotifyToApple)
        XCTAssertEqual(planned.trackOps.count, 1, "precondition: the Spotify-only track needs adding to Apple Music")

        do {
            let result = try await sync.performSync(direction: .spotifyToApple)
            XCTFail("live sync with no service remote reported success: \(result.successCount) op(s) 'applied' locally")
        } catch {
            // Before the fix this path was unreachable; the type is checked by name so the test
            // compiles against the old code and fails there on the XCTFail above.
            XCTAssertTrue(String(describing: error).contains("recordOnlyRemote"), "unexpected error: \(error)")
        }

        let track = try await trackStore.fetch(id: CanonicalTrackID(value: "t1"))
        XCTAssertEqual(track?.availability, .spotify, "track must not be marked as on Apple Music")
        let runs = try await runStore.fetchAll()
        XCTAssertTrue(runs.isEmpty, "no sync run is recorded for a refused sync")
        let replanned = try await sync.computeDiff(direction: .spotifyToApple)
        XCTAssertEqual(replanned.trackOps.count, 1, "a later sync still sees the track as missing")
    }

    func testDryRunWithLocalRemoteStillPreviews() async throws {
        let result = try await defaultCoordinator().performSync(direction: .spotifyToApple, dryRun: true)
        XCTAssertEqual(result.failureCount, 0)
        XCTAssertEqual(result.successCount, 1)
        let track = try await trackStore.fetch(id: CanonicalTrackID(value: "t1"))
        XCTAssertEqual(track?.availability, .spotify)
    }

    func testLiveSyncCallsTheConfiguredServiceRemote() async throws {
        let remote = RecordingRemote()
        let sync = SyncCoordinator(
            trackStore: trackStore,
            playlistStore: playlistStore,
            outcomeStore: nil,
            syncRunStore: runStore,
            checkpointStore: SyncCheckpointStoreImpl(dbQueue: db.dbQueue),
            syncStateStore: PlaylistSyncStateStoreImpl(dbQueue: db.dbQueue),
            mappingStore: MappingStoreImpl(dbQueue: db.dbQueue),
            remote: remote
        )
        let result = try await sync.performSync(direction: .spotifyToApple)
        XCTAssertEqual(result.successCount, 1)
        let calls = await remote.calls
        XCTAssertEqual(calls, ["addTrackToApple:t1"], "a live sync goes through the service remote")
    }
}

/// Stand-in for a real service client (not record-only).
private actor CallBox {
    var calls: [String] = []
    func add(_ key: String) { calls.append(key) }
}

private struct RecordingRemote: SyncRemote {
    let box = CallBox()
    var isRateLimited: Bool { false }
    var calls: [String] { get async { await box.calls } }
    func apply(_ operation: SyncOperation) async throws { await box.add(operation.checkpointKey) }
}

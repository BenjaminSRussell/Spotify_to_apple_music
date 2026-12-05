# Spotify ↔ Apple Music Migration Tool

A comprehensive Swift-based tool for migrating music libraries between Spotify and Apple Music, featuring intelligent track matching, fuzzy text matching, and a native macOS UI.

## Features

- 🎵 **Bidirectional Sync** - Spotify → Apple Music, Apple Music → Spotify, or both
- 🔍 **Intelligent Matching** - Multi-stage matching pipeline with ISRC, fuzzy text, and duration matching
- 📊 **Library Management** - Import, track, and sync your entire music library
- 🖥️ **Native macOS UI** - Beautiful SwiftUI interface for visual library management
- ⚡ **CLI Support** - Full-featured command-line interface for automation
- 🗄️ **Local Database** - SQLite storage with GRDB for fast, offline operations
- 🎯 **Confidence Scoring** - Automatic matching with configurable thresholds
- 📋 **Playlist Support** - Migrate playlists with track ordering preserved

## Rust core (UniFFI)

Matching, normalisation, canonical IDs and the Spotify / Apple Music REST clients live in
[`rust/merge-core`](rust/merge-core) and are exposed to Swift with [UniFFI](https://mozilla.github.io/uniffi-rs/).
Swift keeps the SwiftUI app, GRDB persistence, Keychain/OAuth (PKCE) and the MusicKit-only calls; HTTP I/O and
token supply are injected from Swift (`CoreHttpTransport` / `CoreTokenProvider` callbacks), so the clients run
against recorded fixtures in tests (no live tokens).

```
rust/merge-core            text.rs similarity.rs scoring.rs index.rs canonical.rs http.rs spotify.rs apple.rs
rust/uniffi-bindgen        generates the Swift bindings
Tools/build_rust_core.sh   builds libmerge_core.a + bindings (git-ignored outputs) - run before swift build/test
Sources/merge_coreFFI      C target (generated header)       Sources/MergeRustCore   generated Swift bindings
Sources/MergeCore/Rust     value conversions + transport/token adapters (RustBridge.swift)
Tests/MergeCoreTests/Legacy  the original Swift implementation, kept only for parity tests
```

```bash
cargo test --workspace                 # golden vectors + API clients vs recorded fixtures (rust/merge-core/tests)
Tools/build_rust_core.sh && swift test # Swift suite incl. RustParityTests (Legacy Swift vs Rust, same inputs)
```

Known differences from the previous Swift code: query strings are RFC 3986 percent-encoded (`&`/`+` inside a search
term are now encoded); a malformed response throws `ResponseDecodingError` instead of `DecodingError`. Text comparison
uses NFC-normalised strings (Swift compares by canonical equivalence); stroke letters (`ø ł`) are not folded, exactly
like Foundation. `RustParityTests` (Legacy Swift vs Rust) runs on macOS and Linux CI and caught both of these.

## Architecture

### Project Structure

```
SpotifyAppleMerge/
├── Sources/
│   ├── MergeCore/              # Core business logic library
│   │   ├── Domain/              # Domain models (tracks, playlists, diffs)
│   │   ├── Persistence/         # GRDB database layer
│   │   ├── Integrations/        # Spotify & Apple Music API clients
│   │   ├── Matching/            # Matching engine & algorithms
│   │   ├── Sync/                # Sync & diff computation
│   │   └── UI/                  # CLI match resolver
│   ├── MergeCLI/               # Command-line interface
│   └── MergeApp/               # macOS SwiftUI application
│       ├── Views/              # SwiftUI views
│       └── ViewModels/         # State management
├── Tests/
│   └── MergeCoreTests/
│       ├── TestFixtures.swift    # Sample data for testing
│       ├── DiffComputerTests.swift # Diff entrypoint: differing vs identical libraries
│       └── EndToEndTests.swift   # Comprehensive integration tests
└── docs/                       # Detailed documentation
```

### Diff entrypoint

**`DiffComputer` (`Sources/MergeCore/Sync/DiffComputer.swift`) is the only library diff API.** `SyncCoordinator` and the tests both call `computeLibraryDiff(sourceTracks:sourcePlaylists:targetPlaylists:targetService:)`.
- Tracks already available on the target produce no op. Missing tracks are matched first; only tracks with no match get an `addTrackTo…` op.
- Playlists missing on the target produce a `create…Playlist` op.
- Playlists that exist on both are compared with the known target copy (`targetPlaylists`, matched by canonical ID or target-service ID), and `update…PlaylistMembers` is emitted only when the members or their order differ. If the target contents aren't known, an update is emitted.

Identical libraries produce an empty diff. The old `LibraryDiffEngine` stub always returned an empty diff even when libraries differed, so it has been removed (#16).

### Technology Stack

- **Language**: Swift 5.7+
- **Platform**: macOS 13+
- **Database**: SQLite with GRDB 7.0+
- **UI**: SwiftUI (macOS app)
- **CLI**: Swift Argument Parser 1.5+
- **APIs**: 
  - SpotifyAPI 3.0+
  - MusadoraKit 4.0+ (Apple Music)
- **Matching**: FuzzyMatchingSwift, Fuse-swift

## Installation

### Prerequisites

- macOS 13+ (Ventura or later)
- Xcode 14.0+ (for building)
- Swift 5.7+

### Build from Source

```bash
# Clone the repository
git clone https://github.com/BenjaminSRussell/Spotify_to_apple_music.git
cd Spotify_to_apple_music

# Build all targets
swift build

# Run tests
swift test

# Run CLI
swift run merge-cli --help

# Run macOS app
swift run MergeApp
```

## Usage

### Command-Line Interface (CLI)

#### 1. Import Libraries

```bash
# Import from Spotify
swift run merge-cli import --spotify

# Import from Apple Music
swift run merge-cli import --apple

# Import from both
swift run merge-cli import --spotify --apple
```

#### 2. Preview Changes (Diff)

```bash
# See what would change for Spotify → Apple Music
swift run merge-cli diff --direction spotify-to-apple

# See what would change for Apple Music → Spotify
swift run merge-cli diff --direction apple-to-spotify

# See bidirectional changes
swift run merge-cli diff --direction bidirectional
```

Example output:
```
📊 Library Diff Summary
═══════════════════════
Direction: spotify-to-apple

Track Operations: 245
  - Add to Apple Music: 245

Playlist Operations: 12
  - Create in Apple Music: 10
  - Update in Apple Music: 2

Total Operations: 257
═══════════════════════
```

#### Resolve ambiguous matches (#7, #10)

Tracks that score in the ambiguous band (0.65–0.85) wait for a human decision. The CLI and the
app's **Match Resolution** screen share one backend (`MatchResolutionService`), and every
decision is saved in the database:

| Action | CLI input | Saved as | Effect on future syncs |
| --- | --- | --- | --- |
| Choose a candidate | `N` | `manual_mappings` | Matched at Stage 0; fuzzy matching is skipped |
| Reject a candidate ("Not This") | `xN` | `match_exclusions` (reject) | That candidate is never offered again for the track |
| Skip the track | `s` | `match_exclusions` (skip) | The track is never matched, added, or prompted |
| Decide later | Enter | nothing | Asked again next time |

```bash
swift run merge-cli resolve --direction spotify-to-apple          # interactive
swift run merge-cli resolve --direction bidirectional --list      # just list pending tracks
```

When API credentials are configured, tracks with no local candidates are looked up in the
target catalog first: `SpotifySearchServiceImpl` uses `GET /v1/search` and
`AppleSearchServiceImpl` uses `GET /v1/catalog/{storefront}/search`. Hits are stored as
target-service tracks, so they can be offered and mapped. Both clients go through an
injectable `HTTPTransport`, and the tests use recorded JSON fixtures, so CI needs no live
credentials. A 429 surfaces as `HTTPError` with `Retry-After`, so it follows the sync retry
policy. In the app, candidate rows show title, artist, album and score, with VoiceOver labels
such as "Heroes by David Bowie, album Stage, 78 percent confidence".

#### 3. Execute Sync

```bash
# Dry run (preview only, no changes)
swift run merge-cli sync --direction spotify-to-apple --dry-run

# Actual sync
swift run merge-cli sync --direction spotify-to-apple

# Custom confidence threshold (default: 0.85)
swift run merge-cli sync --direction spotify-to-apple --auto-threshold 0.90
```

#### Resume, cancel, and rollback (#8, #12)

Every sync gets a run ID. Each operation is checkpointed as it is applied (`sync_checkpoints`),
remote calls go through the rate limiter, and HTTP 429/5xx responses are retried with
exponential backoff (a `Retry-After` header is honoured, capped at 5 minutes).

```bash
# Ctrl-C during a sync cancels cooperatively: in-flight calls finish, no new calls start,
# and the run is saved as "cancelled".
swift run merge-cli sync --direction spotify-to-apple

# Continue the most recent cancelled/failed run (or pass --run-id). Operations already
# applied are skipped; failed ones are retried.
swift run merge-cli resume
swift run merge-cli resume --run-id <RUN_ID>

# Undo the playlist membership changes a run made (previous members are stored per update).
swift run merge-cli rollback --run-id <RUN_ID>
```

**Partial state after a failure.** Operations that finished before the failure stay applied
and checkpointed as `done`; the failing ones are checkpointed as `failed` with the error, and
the run is marked `failed`. Playlist member updates are full replacements, so re-applying one
on resume is safe. The sync summary prints the exact `resume` / `rollback` commands.

**Incremental sync.** After a playlist is written, the digest of its member list is stored
per service (`playlist_sync_state`). The next diff drops playlists whose members have not
changed, so a second sync of an unchanged library performs no writes; a changed playlist
produces a single member update rather than a re-create.

In the macOS app, the Sync screen shows the current playlist (name, "Playlist N of M") and
operation counts, has a **Cancel Sync** button (Esc), offers **Resume Sync** for cancelled or
partially failed runs, and posts VoiceOver announcements when a new playlist starts and when
the sync finishes or is cancelled.

#### 4. Export Match Metrics (#9)

Every match decision made during a diff or sync is stored in `match_outcomes`, tagged with the sync run's ID. Dry runs are recorded too. Export them for threshold tuning:

```bash
swift run merge-cli export-metrics --out report.csv            # app database
swift run merge-cli export-metrics --out report.csv --db ./db.sqlite --buckets 20
```

This writes two files:

| File | One row per | Columns |
|---|---|---|
| `report.csv` | sync run (plus `dry_run` runs and `(none)` for matches outside a run) | `run_id, started_at, completed_at, direction, status, operations, successes, failures, duration_seconds, matches, auto, ambiguous, no_match, auto_rate, mean_top_score` |
| `report.histogram.csv` | run × decision × confidence bucket (`--buckets` equal-width bins over [0, 1]; empty buckets included) | `run_id, decision, bucket_lower, bucket_upper, count` |

An empty database gives header-only files and exit 0. Parquet isn't written natively; convert the CSV with `python -c "import pandas as p; p.read_csv('report.csv').to_parquet('report.parquet')"`.

### macOS Application

```bash
# Launch the native macOS app
swift run MergeApp
```

#### App Features

- **Library Tab** - View all tracks with search, filtering, and statistics
- **Sync Tab** - Visual sync interface with progress tracking
- **Matches Tab** - Interactive resolution for ambiguous matches
- **Settings Tab** - Configure matching parameters and service connections

## Matching Engine

### Multi-Stage Pipeline

```
Source Track
    ↓
Stage 0: Manual Mappings
    ↓ (if no manual mapping)
Stage 1: ISRC Exact Match
    ↓ (if no ISRC or no match)
Stage 2: Metadata Search (fuzzy candidates)
    ↓
Stage 3: Confidence Scoring
    ↓
Decision: Auto (≥0.85) | Ambiguous (0.65-0.85) | No Match (<0.65)
```

### Matching Strategies

1. **ISRC Matching** (Highest Confidence)
   - Exact match via International Standard Recording Code
   - Confidence: 0.95

2. **Fuzzy Text Matching**
   - Normalized title, artist, album comparison
   - Levenshtein distance algorithm
   - Weighted scoring (Title: 40%, Artist: 35%, Album: 15%, Duration: 10%)

3. **Duration Filtering**
   - ±5 seconds tolerance (configurable)
   - Prevents mismatches with similar names

### Text Normalization

The system applies comprehensive normalization:

- **Diacritics removal**: é → e, ñ → n
- **Case insensitive**: All lowercase
- **Parentheticals removed**: "(Live)", "(Remaster)", "(Explicit)"
- **Featured artists normalized**: "feat.", "ft.", "&" → standardized
- **Edition markers removed**: "Deluxe", "Anniversary", etc.

Examples:
```
"Hotel California (2013 Remaster)" → "hotel california"
"The Kid LAROI feat. Justin Bieber" → "the kid laroi"
"Led Zeppelin IV (Deluxe Edition)" → "led zeppelin iv"
```

## Testing

### Run All Tests

```bash
swift test
```

### End-to-End Integration Tests

Comprehensive tests with realistic sample data:

```bash
# Run specific test
swift test --filter EndToEndTests
```

The test suite includes:
- ✅ Full workflow (Import → Match → Diff → Sync)
- ✅ ISRC matching validation
- ✅ Fuzzy matching with variations
- ✅ Ambiguous match detection
- ✅ Text normalization edge cases
- ✅ Performance benchmarks

### Sample Data

Test fixtures include 12 tracks covering:
- Perfect ISRC matches (Bohemian Rhapsody, Hotel California)
- Fuzzy matches with album variations
- Ambiguous matches (multiple versions)
- Featuring artist variations
- Exclusive tracks (platform-specific)
- Live versions

See `Tests/MergeCoreTests/TestFixtures.swift` for full dataset.

## Security: OAuth credentials (#11)

- **OAuth tokens live in the macOS Keychain, never in plaintext files.** `KeychainCredentialStore` (`Sources/MergeCore/Security/CredentialStore.swift`) stores one generic-password item per service:
  - service `com.benjaminsrussell.SpotifyAppleMerge.oauth`, account `spotify` / `appleMusic`;
  - JSON-encoded tokens, `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`, so items are not synced to iCloud and not restorable to another device.
- There is no file-backed `CredentialStore`. Tests inject `InMemoryCredentialStore`. On non-Apple platforms the default is in-memory, so tokens last only for the process.
- Token values are never logged. Use `OAuthTokens.redactedDescription`.
- **Reset procedure.** Use either of these:
  - `merge-cli auth status` shows which services have tokens (never the values);
  - `merge-cli auth reset [--service spotify|apple-music|all]` deletes them, and the next import asks you to sign in again.
  - Or open Keychain Access and delete the items named "SpotifyAppleMerge … OAuth".
- Apple Music authorization is granted to the app by MusicKit and managed by macOS (System Settings › Privacy & Security › Media & Apple Music). The app doesn't store an Apple Music user token itself.

## Database

### Schema

The app uses SQLite with GRDB for persistent storage:

```sql
-- Canonical tracks (service-agnostic)
canonical_tracks (id, title, artist, album, duration, isrc, ...)

-- Playlists
canonical_playlists (id, name, owner, description, ...)
playlist_tracks (playlist_id, track_id, position)

-- Manual mappings (user overrides)
manual_mappings (id, canonical_track_id, source_service, target_service, ...)

-- Sync history
sync_runs (id, direction, status, operations_count, ...)
```

### Location

```
~/Library/Application Support/SpotifyAppleMerge/db.sqlite
```

## Configuration

### Settings (macOS App)

- **Auto-match Threshold**: 0.50 - 1.00 (default: 0.85)
- **Duration Tolerance**: 0-15 seconds (default: ±5s)
- **Enable ISRC Matching**: On/Off
- **Enable Fuzzy Matching**: On/Off

Settings persist across launches via `@AppStorage`.

## Performance

### Benchmarks

- **Matching Speed**: ~100-200 tracks/second
- **Database Operations**: Sub-millisecond queries
- **ISRC Lookup**: O(1) with indexing
- **Fuzzy Matching**: O(n*m) where n=candidates, m=fields

### Optimizations

- In-memory caching for repeated lookups
- Candidate pre-filtering (max 50 candidates per track)
- Batch database operations
- Async/await for concurrency

## API Integration (#6)

Both services are wired end to end: OAuth/authorization, then paginated library reads, then
`ImportCoordinator`, then `merge-cli import`. All HTTP goes through `HTTPTransport`, and the
tests replay recorded JSON responses (`APIIntegrationTests`), so CI never needs live credentials.
Tokens are kept only in the macOS Keychain via `CredentialStore` (#11), never in files or logs.

### Spotify setup

1. Create an app at <https://developer.spotify.com/dashboard>.
2. Add the redirect URI `http://127.0.0.1:8888/callback`, or set your own in `SPOTIFY_REDIRECT_URI`.
3. Export the client ID. No client secret is needed, because the app uses Authorization Code + PKCE.

```bash
export SPOTIFY_CLIENT_ID=<your client id>
swift run merge-cli auth login --spotify           # open the printed URL, then paste the redirect URL back
swift run merge-cli import --spotify --dry-run     # fetch and show what would be imported; writes nothing
swift run merge-cli import --spotify               # populate canonical_tracks and playlists
```

Scopes: `user-library-read`, `playlist-read-private`, `playlist-read-collaborative`. Access
tokens are refreshed automatically when they expire (`SpotifyAuthServiceImpl.validAccessToken()`).
Saved tracks and playlists follow Spotify's `next` links. Local files and removed tracks are
skipped. 429/5xx responses are retried with backoff and honour `Retry-After`.

### Apple Music setup

There are two ways to read the library:

- **MusicKit (macOS 14+)**: `merge-cli auth login --apple` calls `MusicAuthorization.request()`.
  The library is then read with `MusicLibraryRequest`. This needs an app or bundle with the
  MusicKit capability enabled in App Store Connect; a bare command-line binary may be refused by
  the system.
- **Apple Music API (any platform, including CI)**: create a MusicKit key in App Store Connect,
  generate a developer token (JWT), and get a Music User Token for your account. Then:

```bash
export APPLE_MUSIC_DEVELOPER_TOKEN=<developer JWT>
export APPLE_MUSIC_USER_TOKEN=<music user token>
swift run merge-cli auth login --apple             # stores the user token in the Keychain
swift run merge-cli import --apple --dry-run
swift run merge-cli import --apple
```

The REST path reads `/v1/me/library/songs` and `/v1/me/library/playlists` (with their tracks),
following Apple's relative `next` links. It prefers catalog IDs, so the same song lines up
across libraries.

## Roadmap

### Phase 7: Hardening & Polish (Next)

- [x] Real Spotify OAuth implementation (#6)
- [x] Real Apple Music MusicKit integration (#6)
- [x] Retry logic with exponential backoff (#8)
- [x] Rate limiting and throttling (#8)
- [ ] Parallel execution for performance
- [ ] Incremental sync (change detection)
- [ ] Conflict resolution strategies
- [ ] Error recovery and rollback

### Future Enhancements

- [ ] Audio fingerprinting (ChromaSwift)
- [ ] Machine learning for confidence tuning
- [ ] iOS companion app
- [ ] Web interface
- [ ] Playlist collaborative editing
- [ ] Export to CSV/JSON
- [ ] Statistics and analytics

## Troubleshooting

### Common Issues

**Database locked errors:**
```bash
# Clear the database
rm ~/Library/Application\ Support/SpotifyAppleMerge/db.sqlite
```

**Build errors:**
```bash
# Clean and rebuild
swift package clean
swift package resolve
swift build
```

**Test failures:**
```bash
# Run with verbose output
swift test --verbose
```

## Contributing

Contributions are welcome! Please follow these guidelines:

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

### Development Setup

```bash
# Install dependencies
swift package resolve

# Run tests in watch mode
swift test --watch

# Format code (if using SwiftFormat)
swiftformat .
```

## License

This project is licensed under the MIT License - see the LICENSE file for details.

## Acknowledgments

- [SpotifyAPI](https://github.com/Peter-Schorn/SpotifyAPI) - Spotify Web API client
- [MusadoraKit](https://github.com/rryam/MusadoraKit) - Apple Music API wrapper
- [GRDB](https://github.com/groue/GRDB.swift) - SQLite toolkit
- [Swift Argument Parser](https://github.com/apple/swift-argument-parser) - CLI framework

## Contact

- **Author**: Benjamin S Russell
- **Repository**: https://github.com/BenjaminSRussell/Spotify_to_apple_music
- **Issues**: https://github.com/BenjaminSRussell/Spotify_to_apple_music/issues

---

**Built with ❤️ using Swift and SwiftUI**

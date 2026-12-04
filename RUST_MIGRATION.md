# Rust Migration Plan

## Current stack

The repo is a Swift package (about 11,800 lines of Swift across 71 files, plus docs and one CI workflow).

- **MergeCore**: domain models, GRDB/SQLite persistence, Spotify and Apple Music API clients, matching engine, sync and diff computation, and the credential store.
- **MergeCLI**: a Swift Argument Parser command-line front end.
- **MergeApp**: a SwiftUI macOS app (views and view models).
- Tests live in `Tests/MergeCoreTests` and run with `swift test`.

The matching engine in `Sources/MergeCore/Matching` is pure computation over in-memory values. It has no I/O, no UI, and no platform types beyond `String` and `Foundation`. That makes it the cleanest piece to port.

## What converts to Rust, and why

Phase 1 (this branch) ports the matching engine's pure logic to a standalone crate in `rust/`:

| Swift source | Rust module | Notes |
| --- | --- | --- |
| `StringSimilarity.swift` | `similarity.rs` | Normalized Levenshtein on Unicode scalars, containment ratio, weighted track similarity. |
| `TextNormalizer.swift` | `normalize.rs` | Title, artist, and album key generation. Diacritic folding uses NFD from `unicode-normalization`. |
| `DurationMatcher.swift` | `duration.rs` | Tolerance checks and linear decay. |
| `ISRCMatcher.swift` | `isrc.rs` | Case-insensitive ISRC equality and format validation. |
| `ConfidenceScorer.swift` + `MatchModels.swift` (score types) | `scorer.rs` | Fuzzy and ISRC scoring, sorting, top-N, and the auto (>= 0.85) and ambiguous (0.65 to 0.85) decision. |

Why Rust here: this is the CPU-bound hot path. Every unmatched track is scored against every candidate, so the matching cost grows with library size times candidate count. Pure functions with no UI or framework dependencies port cleanly and can run anywhere, including Linux CI, WASM, or a future FFI boundary.

## What stays in Swift, and why

- **SwiftUI views and view models (MergeApp)**: no Rust benefit. Keep them in Swift. If Rust is needed later, expose the crate through UniFFI and call it from Swift.
- **GRDB persistence and migrations**: GRDB is a mature, tested SQLite layer tied to the app's schema history. Porting it would mean rewriting migrations with no performance gain at this data size. A later phase could move it to `rusqlite` or `sqlx` if a Rust CLI needs to share the database.
- **Spotify and Apple Music clients (OAuth PKCE, MusicKit, REST)**: these depend on platform auth (Keychain via `CredentialStore`, Apple's MusicKit framework for Apple Music). MusicKit is Swift-only. Spotify REST could move to `reqwest` in a later phase.
- **Sync, diff, and ImportCoordinator**: these orchestrate persistence and network calls. Port them after the persistence and client layers have a Rust home.
- **CLI (MergeCLI)**: works today. A Rust CLI using `clap` is a reasonable later step once the library and storage decisions are made.

## Crate choices

- `unicode-normalization` for NFD-based diacritic folding in `normalize.rs`. Chosen because the Swift code relied on Foundation's `folding(options: .diacriticInsensitive)`, and this crate gives the same decomposition without pulling in ICU.
- No other runtime dependencies. Levenshtein is hand-written (two rolling rows) to keep the crate small and dependency-free. `strsim` would also work if a maintained dependency is preferred.
- Planned for later phases: `reqwest` (HTTP clients), `serde` / `serde_json` (API payloads), `clap` (CLI), `rusqlite` or `sqlx` (persistence), `tokio` (async I/O), `thiserror` / `anyhow` (errors).

## Phased plan

- **Phase 1 (this branch, `rust-conversion`)**: the `rust/` crate ports the matching core. 35 unit tests mirror the Swift matching tests. The Swift code is unchanged.
- **Phase 2**: add a Rust equivalent of `MatchEngine` and `CandidateIndex` (indexing for fast candidate lookup), then build a differential test that feeds the same fixtures to the Swift and Rust scorers and asserts identical scores.
- **Phase 3**: port the domain models and diff computation (`DiffComputer`) to Rust, with `serde` for fixtures.
- **Phase 4**: persistence. Choose between a Rust store (`rusqlite`) and keeping GRDB, based on whether a non-Swift consumer needs the database.
- **Phase 5**: service clients (`reqwest`) and a Rust CLI (`clap`). Keep MusicKit-dependent Apple Music calls in Swift, or call through a UniFFI boundary.
- **Phase 6**: decide whether the SwiftUI app stays as-is. The likely answer is yes.

## Build and test

```bash
cd rust
cargo build
cargo test        # 35 unit tests
cargo clippy --all-targets
```

The Swift package is unaffected: `swift build` and `swift test` run as before.

## Behavioral notes and deliberate differences

These are places where the Rust port does not match the Swift code exactly. Each one is a decision that should be reviewed.

1. **"Remastered" ordering (fixed).** The Swift version lists `remaster` before `remastered`. Removing `remaster` first leaves a stray `ed`, so `Song (Remastered)` normalizes to `song ed`. The Rust port removes `remastered` first, so it normalizes to `song`. This changes match scores for remastered titles and albums.
2. **Parenthetical and bracket removal is a no-op (not ported).** `normalize()` already strips every character outside `[a-z0-9\s]`, which removes `(`, `)`, `[`, and `]` before the parenthetical regexes run. The Rust port keeps the same effective behavior and does not repeat those dead regex steps.
3. **Substring version markers (kept as in Swift).** Version and edition markers are removed as substrings, not whole words. For example, `live` also matches inside `delivery`. This is probably unintended and should be fixed with word boundaries in a later phase. It is kept here so Phase 1 mirrors the original behavior.
4. **Character counting.** Swift `String.count` counts grapheme clusters. Rust `chars().count()` counts Unicode scalars. The two can differ for combining sequences and emoji. Affects only the Levenshtein length and containment ratio on such inputs.
5. **ISRC format check.** `is_valid_isrc` accepts ASCII uppercase letters and digits only. The Swift `isUppercase` and `isNumber` checks also accept non-ASCII characters.

## Risks

- **Score drift.** Any change to normalization or scoring changes which tracks auto-match. The differential test in Phase 2 is the guard against this. Until it exists, the Rust scores are checked only against the expected values in the unit tests.
- **Fuse-swift not wired.** `StringSimilarity.fuzzyMatch` falls back to plain similarity in both implementations, so the Fuse dependency is still a future decision.
- **Unicode edge cases.** Lowercasing and NFD folding follow Unicode rules in both languages, but Foundation's `folding` and Rust's `unicode-normalization` may differ on rare scripts. Add fixtures when real data shows a mismatch.
- **Scope.** The Rust crate is a library only. It is not yet wired into the Swift app or CLI, so it has no effect on users until a later phase connects it.

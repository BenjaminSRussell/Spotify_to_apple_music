//! Rust core of Spotify_to_apple_music: text normalisation, similarity, track matching,
//! canonical IDs and the Spotify / Apple Music API clients. Exposed to Swift through UniFFI.
//! Swift keeps the UI, persistence (GRDB), OAuth/Keychain and MusicKit-only calls; HTTP I/O and
//! token supply are injected through the `Core*` callback interfaces so the clients run against
//! recorded fixtures in tests (no live tokens).

pub mod apple;
pub mod canonical;
pub mod http;
pub mod index;
pub mod model;
pub mod scoring;
pub mod similarity;
pub mod spotify;
pub mod text;

uniffi::setup_scaffolding!();

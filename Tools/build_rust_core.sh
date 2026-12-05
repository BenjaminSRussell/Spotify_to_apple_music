#!/usr/bin/env bash
# Builds the Rust core and generates the UniFFI Swift bindings.
# Outputs (git-ignored): .build-rust/lib/libmerge_core.a, Sources/MergeRustCore/merge_core.swift,
# Sources/merge_coreFFI/include/merge_coreFFI.h (+ module.modulemap). Run before `swift build` / `swift test`.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p merge_core --release
case "$(uname)" in Darwin) DYLIB=libmerge_core.dylib ;; MINGW*|MSYS*|CYGWIN*) DYLIB=merge_core.dll ;; *) DYLIB=libmerge_core.so ;; esac
mkdir -p .build-rust/lib .build-rust/gen Sources/MergeRustCore Sources/merge_coreFFI/include
cp target/release/libmerge_core.a .build-rust/lib/ 2>/dev/null || cp target/release/merge_core.lib .build-rust/lib/
cargo run -q -p uniffi-bindgen -- generate --library "target/release/$DYLIB" \
  --language swift --out-dir .build-rust/gen
cp .build-rust/gen/merge_core.swift Sources/MergeRustCore/
cp .build-rust/gen/merge_coreFFI.h Sources/merge_coreFFI/include/
echo "Rust core ready."

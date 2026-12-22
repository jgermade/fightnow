#!/usr/bin/env bash
# Builds the web prototype in target/web. It needs the Rust target wasm32-unknown-unknown.
#
# Usage: tools/build_web.sh, then for example: python3 -m http.server -d target/web
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build --quiet --release -p fightnow-web --target wasm32-unknown-unknown
mkdir -p target/web
cp crates/web/index.html target/wasm32-unknown-unknown/release/fightnow_web.wasm target/web/

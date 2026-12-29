#!/usr/bin/env bash
# Builds the web prototype in dist/web. It needs the Rust target wasm32-unknown-unknown.
#
# Usage: tools/build_web.sh, then for example: python3 -m http.server -d dist/web
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build --quiet --locked --release -p fightnow-web --target wasm32-unknown-unknown
mkdir -p dist/web
cp LICENSE LICENSE-{ymfm,cps2crypt}.txt crates/web/{index.html,sound.js} \
  target/wasm32-unknown-unknown/release/fightnow_web.wasm dist/web/

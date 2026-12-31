#!/usr/bin/env bash
# Puts the web version of dist/web together with crates/web/engine, as an engine for launchers: dist/engine/fightnow/ and
# dist/engine/fightnow.tar.gz. It needs tools/build_web.sh before.
#
# Usage: tools/build_engine.sh [VERSION]    (without the v)
set -euo pipefail

cd "$(dirname "$0")/.."
engine=dist/engine/fightnow
[[ -f dist/web/fightnow_web.wasm ]] || { echo "dist/web is missing: run tools/build_web.sh first" >&2; exit 1; }
rm -rf dist/engine
mkdir -p "$engine"
cp -R dist/web/. crates/web/engine/. "$engine/"
if [[ -n ${1:-} ]]; then
  sed "s/0\.0\.0-dev/$1/" crates/web/engine/fightnow.sdk.js > "$engine/fightnow.sdk.js"
  grep -q "version = \"$1\"" "$engine/fightnow.sdk.js"
fi
tar -czf dist/engine/fightnow.tar.gz -C dist/engine fightnow

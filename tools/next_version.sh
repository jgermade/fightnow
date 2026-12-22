#!/usr/bin/env bash
# Reads git tags from standard input and prints the version that follows the highest one.
# Tags that are not like v1.2.3 are ignored. Without any, it starts from v0.0.0.
#
# Usage: git tag | tools/next_version.sh major|minor|patch
set -euo pipefail

last=$(grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n 1 || true)
IFS=. read -r major minor patch <<< "${last:-v0.0.0}"
major=${major#v}
case ${1:-} in
  major) echo "v$((major + 1)).0.0" ;;
  minor) echo "v$major.$((minor + 1)).0" ;;
  patch) echo "v$major.$minor.$((patch + 1))" ;;
  *) echo "usage: git tag | tools/next_version.sh major|minor|patch" >&2; exit 2 ;;
esac

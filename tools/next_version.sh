#!/usr/bin/env bash
# Reads git tags from standard input and prints the version that follows the highest one.
# Only tags like v1.2.3 count. Without any, it starts from v0.0.0.
# With "pre" it prints the next pre-release of that version: v1.2.4-rc.1, v1.2.4-rc.2...
#
# Usage: git tag | tools/next_version.sh major|minor|patch [pre]
set -euo pipefail

tags=$(cat)
last=$(grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' <<< "$tags" | sort -V | tail -n 1 || true)
IFS=. read -r major minor patch <<< "${last:-v0.0.0}"
major=${major#v}
case "${1:-} ${2:-}" in
  "major " | "major pre") next=v$((major + 1)).0.0 ;;
  "minor " | "minor pre") next=v$major.$((minor + 1)).0 ;;
  "patch " | "patch pre") next=v$major.$minor.$((patch + 1)) ;;
  *) echo "usage: git tag | tools/next_version.sh major|minor|patch [pre]" >&2; exit 2 ;;
esac
if [[ ${2:-} == pre ]]; then
  candidate=$(grep -E "^${next//./\\.}-rc\.[0-9]+$" <<< "$tags" | sort -V | tail -n 1 || true)
  candidate=${candidate##*.}
  next=$next-rc.$((${candidate:-0} + 1))
fi
echo "$next"

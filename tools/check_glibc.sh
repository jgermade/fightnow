#!/usr/bin/env bash
# Checks that programs for Linux start on systems with this glibc or a newer one.
#
# Usage: tools/check_glibc.sh VERSION PROGRAM...
set -euo pipefail

newest=$1
shift
for program in "$@"; do
  needs=$(objdump -T "$program" | grep -oE 'GLIBC_[0-9.]+' | sed 's/GLIBC_//' | sort -Vu | tail -1)
  [[ -n $needs ]] || { echo "$program: it does not say which glibc it needs" >&2; exit 1; }
  if [[ $(printf '%s\n' "$needs" "$newest" | sort -V | tail -1) != "$newest" ]]; then
    echo "$program needs glibc $needs, newer than $newest" >&2
    exit 1
  fi
  echo "$program needs glibc $needs"
done

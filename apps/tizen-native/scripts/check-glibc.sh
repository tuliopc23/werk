#!/usr/bin/env bash
set -euo pipefail

SO_PATH="${1:-target/armv7-unknown-linux-gnueabi/release/libwerk_tizen.so}"
if [[ ! -f "$SO_PATH" ]]; then
  echo "ERROR: shared library not found at $SO_PATH" >&2
  exit 1
fi

# A C++ library the TV may lack must not be needed.
if strings "$SO_PATH" | grep -qE '^_Z(St|NSt)'; then
  echo "ERROR: $SO_PATH wants the C++ standard library" >&2
  exit 1
fi

READELF=""
if command -v readelf >/dev/null 2>&1; then
  READELF="readelf -V"
elif command -v llvm-readelf >/dev/null 2>&1; then
  READELF="llvm-readelf --version-info"
elif command -v greadelf >/dev/null 2>&1; then
  READELF="greadelf -V"
else
  # Fallback: inspect version strings directly via strings/objdump
  echo "WARN: readelf not found; scanning ELF strings for GLIBC_2.* versions"
  BAD=$(strings "$SO_PATH" | grep -E '^GLIBC_2\.(2[5-9]|[3-9][0-9])' | sort -u || true)
  if [[ -n "$BAD" ]]; then
    echo "ERROR: Found disallowed GLIBC > 2.24 symbols:" >&2
    echo "$BAD" >&2
    exit 1
  fi
  echo "OK (strings fallback): zero GLIBC_>2.24 symbols in $SO_PATH"
  exit 0
fi

BAD=$($READELF "$SO_PATH" | grep -oE 'GLIBC_2\.(2[5-9]|[3-9][0-9])' | sort -u || true)
if [[ -n "$BAD" ]]; then
  echo "ERROR: Found disallowed GLIBC > 2.24 symbols in $SO_PATH:" >&2
  echo "$BAD" >&2
  exit 1
fi

echo "OK ($READELF): zero GLIBC_>2.24 symbols in $SO_PATH"

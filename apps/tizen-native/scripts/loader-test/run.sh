#!/bin/sh
# Loads the ARM library with the app's own loader in an ARM Linux container,
# and runs its threaded self-check. Needs Docker; build the library first.
set -eu
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
dotnet build -c Release -o "$out" --artifacts-path "$out/build" >/dev/null
cp ../../target/armv7-unknown-linux-gnueabi/release/libwerk_tizen.so "$out/"
docker run --rm --platform linux/arm/v7 -v "$out:/t" mcr.microsoft.com/dotnet/runtime:8.0-bookworm-slim-arm32v7 sh -c '
  apt-get update -qq >/dev/null && apt-get install -y -qq libfontconfig1 >/dev/null 2>&1
  DOTNET_EnableWriteXorExecute=0 dotnet /t/Harness.dll /t/libwerk_tizen.so'

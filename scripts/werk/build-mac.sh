#!/usr/bin/env bash
# The Mac desktop app, for this Mac's CPU, as a zipped Werk.app signed ad hoc.
# Needs Rust and Xcode's command line tools.
#   scripts/werk/build-mac.sh <version>
source "$(dirname "$0")/lib.sh"
version=${1:?usage: build-mac.sh <version>}
[ "$(uname)" = Darwin ] || { echo "Run this on a Mac." >&2; exit 1; }
need cargo
cd "$repo"
pnpm -F @aiostreams/web build:standalone
arch=$(uname -m)
./packages/desktop/scripts/fetch-libs-macos.sh "$arch"
stage=$(mktemp -d)
(
  cd packages/desktop
  # The build's version is the first `version =` in Cargo.toml; it is put back after.
  cp Cargo.toml "$stage/Cargo.toml.orig"
  trap 'cp "$stage/Cargo.toml.orig" Cargo.toml' EXIT
  perl -0pi -e "s/^version = \"[^\"]*\"/version = \"$version\"/m" Cargo.toml
  cargo build --release
)
./packages/desktop/scripts/make-app-macos.sh "$version" "$stage"
codesign --force --deep --sign - "$stage/Werk.app"
codesign --verify --deep --strict "$stage/Werk.app"
name="werk-desktop-macos-$arch.zip"
rm -f "$release_dir/$name"
ditto -c -k --keepParent "$stage/Werk.app" "$release_dir/$name"
ls -la "$release_dir/$name"

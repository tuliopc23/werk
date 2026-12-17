#!/usr/bin/env bash
# LG webOS and Samsung Tizen packages, current and 2020 (legacy) builds.
# Set TIZEN_PROFILE to a Tizen Studio certificate profile to sign the .wgt
# files; without it they are unsigned and the TV's installer signs them.
#   scripts/werk/build-tv.sh
source "$(dirname "$0")/lib.sh"
cd "$repo"
version=$(node -p 'require("./packages/smart-tv/package.json").version')
export APP_VERSION=$version
pnpm -F @aiostreams/web build:standalone
pnpm -F @aiostreams/web build:legacy
cd packages/smart-tv
rm -rf out
node scripts/build.mjs webos
node scripts/build.mjs webos --legacy
node scripts/build.mjs tizen
node scripts/build.mjs tizen --legacy
cp out/*.ipk "$release_dir/werk-webos-$version.ipk"
cp out/legacy/*.ipk "$release_dir/werk-webos-legacy-$version.ipk"
cp out/Werk.wgt "$release_dir/werk-tizen-$version.wgt"
cp out/Werk-legacy.wgt "$release_dir/werk-tizen-legacy-$version.wgt"
ls -la "$release_dir"/werk-webos-* "$release_dir"/werk-tizen-*

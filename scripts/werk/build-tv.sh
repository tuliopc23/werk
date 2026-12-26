#!/usr/bin/env bash
# LG webOS and Samsung Tizen packages, for TVs from 2023 on.
# Set TIZEN_PROFILE to a Tizen Studio certificate profile to sign the .wgt;
# without it, it is unsigned and the TV's installer signs it.
#   scripts/werk/build-tv.sh
source "$(dirname "$0")/lib.sh"
cd "$repo"
version=$(node -p 'require("./packages/smart-tv/package.json").version')
export APP_VERSION=$version
TV_BUILD=true pnpm -F @aiostreams/web build:standalone
cd packages/smart-tv
rm -rf out
node scripts/build.mjs webos
node scripts/build.mjs tizen
cp out/*.ipk "$release_dir/werk-webos-$version.ipk"
cp out/Werk.wgt "$release_dir/werk-tizen-$version.wgt"
ls -la "$release_dir/werk-webos-$version.ipk" "$release_dir/werk-tizen-$version.wgt"

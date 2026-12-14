#!/usr/bin/env bash
# Signed release APKs for phones and Android TV, one per CPU type.
# Needs the Android SDK and NDK, Rust with cargo-ndk and cargo-about, and the
# release key in these variables:
#   ANDROID_KEYSTORE=/path/to/release.keystore ANDROID_KEYSTORE_PASSWORD=...
#   ANDROID_KEY_ALIAS=... ANDROID_KEY_PASSWORD=...
#   scripts/werk/build-android.sh <version>
source "$(dirname "$0")/lib.sh"
version=${1:?usage: build-android.sh <version>}
: "${ANDROID_KEYSTORE:?set ANDROID_KEYSTORE to the release keystore}"
need cargo-ndk
need jq
cd "$repo"
pnpm -F @aiostreams/web build:standalone
cd packages/android
# Minutes since 2024, so every build counts past the one before.
code=$(( ($(date -u +%s) - 1704067200) / 60 ))
./gradlew --no-configuration-cache :app:assembleRelease \
  -Pwerk.version="$version" -Pwerk.versionCode="$code"
apks='{}'
for abi in arm64-v8a armeabi-v7a x86_64; do
  name="werk-android-$abi.apk"
  cp "app/build/outputs/apk/release/app-$abi-release.apk" "$release_dir/$name"
  size=$(wc -c <"$release_dir/$name" | tr -d ' ')
  sum=$( (sha256sum "$release_dir/$name" 2>/dev/null || shasum -a 256 "$release_dir/$name") | cut -d' ' -f1)
  apks=$(jq --arg abi "$abi" --arg name "$name" --arg sha256 "$sum" --argjson size "$size" \
    '.[$abi] = {name: $name, sha256: $sha256, size: $size}' <<<"$apks")
done
jq -n --arg version "$version" --argjson code "$code" --argjson apks "$apks" \
  '{version: $version, versionCode: $code, apks: $apks}' >"$release_dir/update.json"
cat "$release_dir/update.json"

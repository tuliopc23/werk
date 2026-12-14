#!/usr/bin/env bash
# Uploads what the build scripts made to a GitHub release on tuliopc23/werk.
# Makes the release as a draft if it doesn't exist; publish it on GitHub when
# it looks right. Files with the same name are replaced.
#   gh auth login             # once
#   scripts/werk/release.sh <tag> [files...]   # default: everything in out/werk-release
source "$(dirname "$0")/lib.sh"
need gh
tag=${1:?usage: release.sh <tag> [files...]}
shift
repo_name=tuliopc23/werk
files=("$@")
[ ${#files[@]} -gt 0 ] || files=("$release_dir"/*)
[ -e "${files[0]}" ] || { echo "Nothing to upload in $release_dir." >&2; exit 1; }
printf 'Will upload to %s, release %s:\n' "$repo_name" "$tag"
printf '  %s\n' "${files[@]##*/}"
read -r -p "Go ahead? [y/N] " answer
[ "$answer" = y ] || { echo "Nothing uploaded."; exit 0; }
if ! gh release view "$tag" -R "$repo_name" >/dev/null 2>&1; then
  gh release create "$tag" -R "$repo_name" --draft --title "Werk $tag" --notes "Werk $tag"
fi
gh release upload "$tag" -R "$repo_name" --clobber "${files[@]}"
gh release view "$tag" -R "$repo_name" --json url -q .url

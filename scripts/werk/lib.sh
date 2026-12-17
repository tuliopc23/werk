# Shared by the Werk build scripts. Sourced, not run.
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
# Every build lands here; out/ is ignored by git.
release_dir="$repo/out/werk-release"
mkdir -p "$release_dir"
need() { command -v "$1" >/dev/null || { echo "Needs $1 on the PATH." >&2; exit 1; }; }
node_major=$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)
if [ "$node_major" -lt 24 ]; then
  echo "Needs Node 24 or newer (found $(node -v 2>/dev/null || echo none))." >&2
  exit 1
fi
need pnpm

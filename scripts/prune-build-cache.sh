#!/bin/sh
# Drop Cargo incremental/debug artefacts when target/ exceeds ORB_BUILD_CACHE_MAX_GB (default 3).
# Safe to run after cargo test/build. ORB_BUILD_CACHE_MAX_GB=0 skips.
set -eu

MAX_GB="${ORB_BUILD_CACHE_MAX_GB:-3}"
if [ "$MAX_GB" = "0" ]; then
  echo "prune-build-cache: disabled (ORB_BUILD_CACHE_MAX_GB=0)"
  exit 0
fi

ROOT="${1:-}"
if [ -z "$ROOT" ]; then
  ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
fi
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"

if [ ! -d "$TARGET" ]; then
  echo "prune-build-cache: no $TARGET"
  exit 0
fi

kb() {
  du -sk "$1" 2>/dev/null | awk '{print $1}'
}

MAX_KB=$((MAX_GB * 1024 * 1024))
SIZE_KB="$(kb "$TARGET")"
if [ "$SIZE_KB" -le "$MAX_KB" ]; then
  echo "prune-build-cache: ${SIZE_KB}K under ${MAX_GB}G cap"
  exit 0
fi

echo "prune-build-cache: ${SIZE_KB}K over ${MAX_GB}G — trimming $TARGET"

rm -rf "$TARGET/tmp"
for prof in "$TARGET"/*; do
  [ -d "$prof/incremental" ] && rm -rf "$prof/incremental"
done

SIZE_KB="$(kb "$TARGET")"
if [ "$SIZE_KB" -gt "$MAX_KB" ] && [ -d "$TARGET/debug" ]; then
  echo "prune-build-cache: still ${SIZE_KB}K — removing target/debug"
  rm -rf "$TARGET/debug"
fi

SIZE_KB="$(kb "$TARGET")"
if [ "$SIZE_KB" -gt "$MAX_KB" ]; then
  echo "prune-build-cache: still ${SIZE_KB}K — cargo-clean equivalent"
  rm -rf "$TARGET"
fi

if [ -d "$TARGET" ]; then
  echo "prune-build-cache: now $(kb "$TARGET")K"
else
  echo "prune-build-cache: target/ removed"
fi

#!/usr/bin/env bash
# Publish one official release to the public GitHub mirror.
# Development history stays on GitLab (origin); GitHub gets main + tag only.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

REMOTE_GITLAB="${ORBITEUS_GITLAB_REMOTE:-origin}"
REMOTE_GITHUB="${ORBITEUS_GITHUB_REMOTE:-github}"
GH_REPO="${ORBITEUS_GITHUB_REPO:-}"

usage() {
  cat <<'EOF'
Usage: ./scripts/publish_github.sh <tag> [--notes-file PATH]

  <tag>          SemVer tag already on GitLab, e.g. v2.0.0-rc.1
  --notes-file   Optional release notes (default: gh --generate-notes)

Requires: git, gh (GitHub CLI), clean working tree.
ORBITEUS_GITHUB_REPO (owner/name) is required for gh release create.
EOF
}

TAG=""
NOTES_FILE=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help) usage; exit 0 ;;
    --notes-file) NOTES_FILE="${2:?}"; shift 2 ;;
    v*) TAG="$1"; shift ;;
    *) echo "Unknown arg: $1" >&2; usage; exit 1 ;;
  esac
done

if [[ -z "$TAG" ]]; then
  usage
  exit 1
fi

if [[ -n "$(git status --porcelain)" ]]; then
  echo "error: working tree not clean — commit or stash before publishing." >&2
  exit 1
fi

git fetch "$REMOTE_GITLAB" --tags
if git remote get-url "$REMOTE_GITHUB" >/dev/null 2>&1; then
  git fetch "$REMOTE_GITHUB"
fi

if ! git rev-parse "$TAG^{commit}" >/dev/null 2>&1; then
  echo "error: tag $TAG not found locally; create and push it on GitLab first." >&2
  exit 1
fi

COMMIT="$(git rev-parse "$TAG^{commit}")"
echo "Publishing $TAG ($COMMIT) to $REMOTE_GITHUB …"

git push "$REMOTE_GITHUB" "${COMMIT}:refs/heads/main"
git push "$REMOTE_GITHUB" "$TAG"

if command -v gh >/dev/null 2>&1 && [[ -n "$GH_REPO" ]]; then
  if gh release view "$TAG" --repo "$GH_REPO" >/dev/null 2>&1; then
    echo "GitHub Release $TAG already exists — skipping gh release create."
  else
    RELEASE_ARGS=(release create "$TAG" --repo "$GH_REPO" --title "Orbiteus $TAG")
    if [[ "$TAG" == *alpha* || "$TAG" == *rc* ]]; then
      RELEASE_ARGS+=(--prerelease)
    fi
    if [[ -n "$NOTES_FILE" && -f "$NOTES_FILE" ]]; then
      RELEASE_ARGS+=(--notes-file "$NOTES_FILE")
    else
      RELEASE_ARGS+=(--generate-notes)
    fi
    gh "${RELEASE_ARGS[@]}"
  fi
else
  echo "warning: gh not installed or ORBITEUS_GITHUB_REPO unset — tag was pushed."
fi

echo "Done. Public main and tag $TAG are on GitHub."

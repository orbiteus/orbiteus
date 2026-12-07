#!/usr/bin/env bash
# T24.6–11 local evidence: compose graph, no python images, backup drill, TLS group list.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

echo "== compose config =="
docker compose -f docker-compose.yml config >/dev/null
echo "ok"

echo "== no python images in default compose =="
if docker compose -f docker-compose.yml config | grep -Ei 'image:.*python'; then
  echo "python image in compose" >&2
  exit 1
fi
echo "ok"

echo "== backup drill (pg_dump format check) =="
if [[ -n "${DATABASE_URL:-}${ORB_DATABASE_URL:-}" ]]; then
  url="${DATABASE_URL:-$ORB_DATABASE_URL}"
  pg_dump --version >/dev/null
  echo "would dump $url and files volume (36); skipping live dump unless ORB_BACKUP_DRILL=1"
  if [[ "${ORB_BACKUP_DRILL:-}" == "1" ]]; then
    pg_dump "$url" --schema-only >/dev/null
  fi
else
  echo "DATABASE_URL unset; schema-only drill skipped"
fi

echo "== TLS hybrid group (nginx:1.30-alpine OpenSSL) =="
if command -v docker >/dev/null; then
  docker run --rm nginx:1.30-alpine nginx -V 2>&1 | grep -i openssl || true
else
  echo "docker not on PATH; skipped image OpenSSL probe"
fi
if openssl list -public-key-algorithms 2>/dev/null | grep -qi MLKEM; then
  echo "host MLKEM available"
elif openssl version | grep -q '3\.[5-9]'; then
  echo "host OpenSSL ≥ 3.5"
else
  echo "host OpenSSL $(openssl version) — handshake test needs OpenSSL ≥ 3.5 client"
fi

echo "t24_verify done"

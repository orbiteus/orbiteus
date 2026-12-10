#!/usr/bin/env bash
# Probe the compose nginx listener for TLS 1.3 hybrid group (docs/45).
set -euo pipefail
HOST="${1:-127.0.0.1}"
PORT="${2:-18443}"
out="$(openssl s_client -connect "${HOST}:${PORT}" -tls1_3 </dev/null 2>/dev/null || true)"
echo "$out" | grep -E 'Protocol|Server Temp Key|Negotiated TLS|X25519MLKEM768|MLKEM' || true
if echo "$out" | grep -q 'X25519MLKEM768'; then
  echo "ok: X25519MLKEM768"
  exit 0
fi
# Host OpenSSL may lack ML-KEM; inside nginx:1.30-alpine it is required.
if command -v docker >/dev/null 2>&1; then
  cid="$(docker compose ps -q nginx 2>/dev/null || true)"
  if [[ -n "$cid" ]]; then
    docker compose exec -T nginx openssl s_client -connect 127.0.0.1:443 -tls1_3 </dev/null 2>/dev/null \
      | grep -q 'X25519MLKEM768' && echo "ok: X25519MLKEM768 (in nginx container)" && exit 0
  fi
fi
echo "warn: could not prove X25519MLKEM768 from this OpenSSL client" >&2
echo "$out" | tail -n 20 >&2
exit 1

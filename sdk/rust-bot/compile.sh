#!/usr/bin/env bash
set -euo pipefail

SERVER_URL="${ARENA_SERVER:-__ARENA_SERVER_URL__}"
SRC_FILE="src/lib.rs"
OUT_FILE="my_bot.wasm"

if [[ "${1:-}" == "--local" ]]; then
  echo "[AI ARENA] Using local Rust toolchain..."
  cargo build --target wasm32-unknown-unknown --release
  cp "target/wasm32-unknown-unknown/release/ai_arena_rust_bot.wasm" "$OUT_FILE"
  echo "[OK] Compiled locally: $OUT_FILE"
  exit 0
fi

if [[ ! -f "$SRC_FILE" ]]; then
  echo "[ERROR] Source file not found: $SRC_FILE" >&2
  exit 1
fi

echo "[AI ARENA] Cloud compiling $SRC_FILE via $SERVER_URL/api/compile ..."
HTTP_CODE=$(curl -sS -w "%{http_code}" -X POST --data-binary "@$SRC_FILE" "$SERVER_URL/api/compile" -o "$OUT_FILE.tmp")

if [[ "$HTTP_CODE" == "200" ]]; then
  mv "$OUT_FILE.tmp" "$OUT_FILE"
  echo "[OK] Cloud compile + sandbox check passed! Output: $OUT_FILE"
  exit 0
else
  echo "[FAIL] Compile failed (HTTP $HTTP_CODE):" >&2
  cat "$OUT_FILE.tmp" >&2
  echo "" >&2
  rm -f "$OUT_FILE.tmp"
  exit 1
fi

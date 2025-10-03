#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")"/.. && pwd)"
NODE_LOG_DIR="$ROOT_DIR/logs"
NODE_LOG_FILE="$NODE_LOG_DIR/solochain-node.log"
CLI_LOG_FILE="$NODE_LOG_DIR/dummy_lite_client.log"
BASE_PATH="$ROOT_DIR/.localchain"

mkdir -p "$NODE_LOG_DIR" "$BASE_PATH"

pushd "$ROOT_DIR" >/dev/null

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo is required to build the node; please install Rust first." >&2
  exit 1
fi

if ! command -v node >/dev/null 2>&1; then
  echo "node (>= 18) is required to run the dummy lite client." >&2
  exit 1
fi

echo "[1/3] Building solochain-template-node (metadata check)"
cargo check -p solochain-template-node >/dev/null

echo "[2/3] Starting node with dummy lite RPC (logs -> $NODE_LOG_FILE)"
RUST_LOG=info \
  cargo run -- --dev \
  --base-path "$BASE_PATH" \
  --rpc-port 62542 \
  --rpc-cors all \
  --no-mdns \
  --no-telemetry \
  --no-prometheus \
  --unsafe-rpc-external \
  --validator --alice \
  -l txpool=debug \
  >"$NODE_LOG_FILE" 2>&1 &
NODE_PID=$!
trap 'kill "$NODE_PID" >/dev/null 2>&1 || true' EXIT

for attempt in {1..30}; do
  if nc -z 127.0.0.1 62542 >/dev/null 2>&1; then
    break
  fi
  sleep 1
  if ! kill -0 "$NODE_PID" >/dev/null 2>&1; then
    echo "Node process exited unexpectedly; see $NODE_LOG_FILE" >&2
    exit 1
  fi
  if [[ $attempt -eq 30 ]]; then
    echo "Timed out waiting for node RPC port 62542" >&2
    exit 1
  fi
done

sleep 2

echo "[3/3] Running dummy lite client (logs -> $CLI_LOG_FILE)"
node "$ROOT_DIR/scripts/dummy_lite_client.mjs" --rpc-url http://127.0.0.1:62542 | tee "$CLI_LOG_FILE"

echo "✔ Dummy lite RPC smoke test finished"
echo "  - Node log:    $NODE_LOG_FILE"
echo "  - Client log:  $CLI_LOG_FILE"

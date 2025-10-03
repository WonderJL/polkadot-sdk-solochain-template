# Transaction Testing Workflow

This guide documents the minimal workflow we used to exercise the transaction
watcher logic against the modified solochain template node. It can be shared as
part of the repository documentation.

## Overview

- Adds a dummy JSON-RPC method `userStorage_upsertUserData_lite` that signs a
  `remark` extrinsic with the dev `//Alice` key, submits it to the local pool,
  and waits (up to 12 seconds) for in-block and finalized status updates.
- Enables the Trinity `frontend_mocker` CLI to reproduce the watcher path
  without the full Trinity runtime or pallets.

## Prerequisites

- Rust toolchain (nightly not required) and `cargo` in `PATH`.
- Node.js ≥ 18 with global `node` available (uses built-in `fetch`).
- `nc` (netcat) available for readiness checks (installed by default on macOS).
- macOS paths shown below; adapt if your workspace differs.

## 1. Build and Run the Node

```bash
cd /Users/j.leung/workspace/code/blockchain/polkadot/polkadot-sdk-solochain-template

# Build the node with the new RPC (first run may take several minutes)
cargo check -p solochain-template-node

# Start the development node with the RPC on port 62542
RUST_LOG=info cargo run -- --dev \
  --base-path .localchain \
  --rpc-port 62542 \
  --rpc-cors all \
  --no-mdns --no-telemetry --no-prometheus \
  --unsafe-rpc-external --validator --alice \
  -l txpool=debug | tee /tmp/solochain-node.log
```

The node logs include which blocks were imported and will report the RPC server
deployed on `http://127.0.0.1:62542`.

## 2. Send a Dummy RPC Request

From another terminal tab in the same repository:

```bash
cd /Users/j.leung/workspace/code/blockchain/polkadot/polkadot-sdk-solochain-template
node scripts/dummy_lite_client.mjs --rpc-url http://127.0.0.1:62542
```

The script prints the JSON-RPC payload, HTTP status, and parsed result. The node runs with the same base-path and RPC exposure flags used by the Trinity integration harness (validator mode, RPC CORS/open ports), so response timings should match that environment. Look for
`in_block` and `finalized` hashes in the response; they should appear within
roughly 12 seconds once the transaction is included and finalized.

## 3. Inspect Node Logs (Optional)

While the CLI runs, the node prints block import activity, including the dummy
remark extrinsic. Tail the log to confirm `InBlock`/`Finalized` status:

```bash
tail -f /tmp/solochain-node.log
```

## 4. Cleanup

Stop the node when finished:

```bash
pkill -f solochain-template-node
```

## 5. Standalone Smoke Test Script

To automate the workflow, run the helper script from the repo root:

```bash
./scripts/run_dummy_lite_smoke.sh
```

What it does:

- verifies `cargo` and `node` are available,
- performs a lightweight `cargo check`,
- starts the node with the dummy RPC and waits for the RPC port,
- issues the dummy request via `scripts/dummy_lite_client.mjs`,
- stores logs in `logs/solochain-node.log` (node) and
  `logs/dummy_lite_client.log` (client), then shuts the node down.

Inspect logs afterwards:

```bash
# Node log (block production + status stream)
less logs/solochain-node.log
# Client log (JSON-RPC payload/response)
less logs/dummy_lite_client.log
```

Search for `InBlock` / `Finalized` in the node log and `dummy-cid-` in the
client log to confirm the complete extrinsic lifecycle.

## Notes

- The dummy RPC uses the dev keyring; do **not** expose this configuration to
  production networks.
- If you need the command to run longer than 12 seconds, adjust the timeout in
  `node/src/rpc/dummy_lite.rs` (`Duration::from_secs(12)`).
- The RPC returns a simplified structure; extend it if additional fields are
  needed for downstream automation or dashboards.
